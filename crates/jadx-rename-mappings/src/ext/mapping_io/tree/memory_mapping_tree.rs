// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/tree/MemoryMappingTree.java
//! `public final class MemoryMappingTree implements VisitableMappingTree` (PORTING.md resolved
//! question 19n): the in-memory mapping tree, populated through its `MappingVisitor` side
//! (merging into existing entries, queueing "pending" classes/members while the incoming source
//! namespace is one of the tree's destination namespaces) and replayed with `accept`.
//!
//! Entries live in stable arenas, one per `MappedElementKind` (`ClassEntry`, `FieldEntry`,
//! `MethodEntry`, `MethodArgEntry`, `MethodVarEntry`); an arena index stands for the Java entry
//! object for the tree's lifetime (merged-away and pending entries simply stay unreachable). The
//! Java `LinkedHashMap`s (`classesBySrcName`, `ClassEntry.fields` / `methods`) are
//! `java::util::LinkedHashMap`s of arena ids, so the views and `accept` see input order exactly as
//! the library does. A member's `MemberKey` is always `(srcName, srcDesc)` in 0.8.0 (every
//! `setKey` / `setSrcName` / `setSrcDescInternal` keeps them together), so it is derived instead of
//! stored; keys of the class maps never have a null name (a pending member only enters a class map
//! once its source name is known).
//!
//! Not ported (unreached by jadx, whose only constructor call is `new MemoryMappingTree()`):
//! `indexByDstNames` (always false: `classesByDstNames` and `ClassEntry.setDstNameInternal`'s index
//! upkeep), `setHierarchyInfoProvider` / `propagateNames` (`hierarchyInfo` always null), the copy
//! constructor `MemoryMappingTree(MappingTree)`, the tree-API mutators of `MappingTree` other than
//! `setSrcNamespace` / `setDstNamespaces` (`addClass`, `removeClass`, metadata accessors, the
//! element mutators; see `tree/mapping_tree.rs`), `toString`s other than the ones that reach
//! exception texts. The entry copy constructors (`Entry(tree, ElementMapping src, int
//! srcNsEquivalent)` and subclasses) are ported for the only source they get in that subset:
//! another entry of the same tree.

use jadx_java::java::exceptions::{
	throw, ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION, ILLEGAL_ARGUMENT_EXCEPTION, NULL_POINTER_EXCEPTION,
	UNSUPPORTED_OPERATION_EXCEPTION,
};
use jadx_java::java::fmt::collection_to_string;
use jadx_java::java::util::{HashMap, HashSet, LinkedHashMap};
use jadx_java::java::{JList, JResult, JStr, JStrBuilder, JavaThrowable};

use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::tree::mapping_tree_view::{
	ClassMappingView, MappingTreeView, MemoryMappingTreeEntries, MethodMappingView, NULL_NAMESPACE_ID, SRC_NAMESPACE_ID,
};
use crate::ext::mapping_io::tree::visit_order::VisitOrder;

/// `ClassEntry.FLAG_HAS_ANY_FIELD_DESC`
const FLAG_HAS_ANY_FIELD_DESC: u8 = 1;
/// `ClassEntry.FLAG_MISSES_ANY_FIELD_DESC`
const FLAG_MISSES_ANY_FIELD_DESC: u8 = 2;
/// `ClassEntry.FLAG_HAS_ANY_METHOD_DESC`
const FLAG_HAS_ANY_METHOD_DESC: u8 = 4;
/// `ClassEntry.FLAG_MISSES_ANY_METHOD_DESC`
const FLAG_MISSES_ANY_METHOD_DESC: u8 = 8;

/// `MemberKey(name, desc)` (name never null inside a class map, see module docs).
type MemberKey = (JStr, Option<JStr>);

/// `GlobalMemberKey(owner, name, desc, isField)`; `owner` compared by identity (= class id).
type GlobalMemberKey = (usize, JStr, Option<JStr>, bool);

fn npe() -> ! {
	throw(JavaThrowable::without_message(&NULL_POINTER_EXCEPTION))
}

fn aioobe(index: i32, len: usize) -> ! {
	throw(JavaThrowable::new(
		&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION,
		format!("Index {} out of bounds for length {}", index, len),
	))
}

fn uoe(msg: impl Into<JStr>) -> ! {
	throw(JavaThrowable::new(&UNSUPPORTED_OPERATION_EXCEPTION, msg))
}

fn iae(msg: impl Into<JStr>) -> ! {
	throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, msg))
}

/// `String.valueOf(Object)` for a nullable string.
fn str_of(v: Option<&JStr>) -> String {
	v.map_or_else(|| "null".to_string(), |v| v.to_string())
}

/// `AbstractCollection.toString()`.
fn list_to_string(l: &[JStr]) -> JStr {
	collection_to_string(l.iter(), |e: &JStr| e.clone())
}

/// `List.indexOf(Object)`
fn index_of(list: &[JStr], o: &JStr) -> i32 {
	list.iter().position(|e| e == o).map_or(-1, |i| i as i32)
}

/// `isValidDescriptor(String descriptor, boolean possiblyMethod)`
fn is_valid_descriptor(descriptor: Option<&JStr>, possibly_method: bool) -> bool {
	match descriptor {
		None => false,
		Some(d) => !(possibly_method && d.ends_with(&JStr::from(")"))),
	}
}

/// `Entry<T>`'s state.
#[derive(Clone)]
struct Entry {
	/// `missingSrcNameAllowed` = `getKind().level > METHOD.level`.
	missing_src_name_allowed: bool,
	src_name: Option<JStr>,
	dst_names: Vec<Option<JStr>>,
	comment: Option<JStr>,
}

impl Entry {
	/// `Entry(MemoryMappingTree tree, String srcName)`
	fn new(kind: MappedElementKind, dst_count: usize, src_name: Option<JStr>) -> Entry {
		Entry {
			missing_src_name_allowed: kind.level() > MappedElementKind::Method.level(),
			src_name,
			dst_names: vec![None; dst_count],
			comment: None,
		}
	}

	/// `assertSrcNamePresent()`
	fn assert_src_name_present(&self) {
		if self.src_name.is_none() {
			uoe("Attempted illegal interaction with a pending entry still missing its tree-side source name");
		}
	}

	/// `getSrcName()`
	fn get_src_name(&self) -> Option<&JStr> {
		if !self.missing_src_name_allowed {
			self.assert_src_name_present();
		}
		self.src_name.as_ref()
	}

	/// `getSrcName()` of a class/field/method entry (never null once it returns).
	fn src_name_checked(&self) -> &JStr {
		self.assert_src_name_present();
		self.src_name.as_ref().unwrap()
	}

	/// `setSrcName(String name)` (`Entry`'s body; `MemberEntry`'s key update is implicit).
	fn set_src_name(&mut self, name: Option<JStr>) {
		if !self.missing_src_name_allowed && name.is_none() {
			uoe("Source name cannot be null");
		}
		self.src_name = name;
	}

	/// `getDstName(int namespace)`: `dstNames[namespace]`.
	fn get_dst_name(&self, namespace: i32) -> Option<&JStr> {
		if namespace < 0 || namespace as usize >= self.dst_names.len() {
			aioobe(namespace, self.dst_names.len());
		}
		self.dst_names[namespace as usize].as_ref()
	}

	/// `setDstNameInternal(String name, int namespace)`: `dstNames[namespace] = name`.
	fn set_dst_name_internal(&mut self, name: Option<JStr>, namespace: i32) {
		if namespace < 0 || namespace as usize >= self.dst_names.len() {
			aioobe(namespace, self.dst_names.len());
		}
		self.dst_names[namespace as usize] = name;
	}

	/// `resizeDstNames(int newSize)`: `Arrays.copyOf`.
	fn resize_dst_names(&mut self, new_size: usize) {
		self.dst_names.resize(new_size, None);
	}

	/// `updateDstNames(int[] map)`
	fn update_dst_names(&mut self, map: &[i32]) {
		let mut new_dst_names = vec![None; map.len()];
		for (i, &src) in map.iter().enumerate() {
			if src >= 0 {
				new_dst_names[i] = self.get_dst_name(src).cloned();
			}
		}
		self.dst_names = new_dst_names;
	}

	/// `Entry.copyFrom(T o, boolean replace)` (dst names and comment of `o`).
	fn copy_from(&mut self, o_dst_names: &[Option<JStr>], o_comment: Option<&JStr>, replace: bool) {
		for i in 0..self.dst_names.len() {
			if i >= o_dst_names.len() {
				aioobe(i as i32, o_dst_names.len());
			}
			if o_dst_names[i].is_some() && (replace || self.dst_names[i].is_none()) {
				self.dst_names[i] = o_dst_names[i].clone();
			}
		}
		if let Some(c) = o_comment {
			if replace || self.comment.is_none() {
				self.comment = Some(c.clone());
			}
		}
	}
}

/// `ClassEntry`
#[derive(Clone)]
struct ClassEntry {
	e: Entry,
	fields: Option<LinkedHashMap<MemberKey, usize>>,
	methods: Option<LinkedHashMap<MemberKey, usize>>,
	flags: u8,
}

/// `FieldEntry` / `MethodEntry` (`args` / `vars` stay null for fields).
#[derive(Clone)]
struct MemberEntry {
	e: Entry,
	owner: usize,
	src_desc: Option<JStr>,
	args: Option<Vec<usize>>,
	vars: Option<Vec<usize>>,
}

/// `MethodArgEntry`
#[derive(Clone)]
struct MethodArgEntry {
	e: Entry,
	method: usize,
	arg_position: i32,
	lv_index: i32,
}

/// `MethodVarEntry`
#[derive(Clone)]
struct MethodVarEntry {
	e: Entry,
	method: usize,
	lvt_row_index: i32,
	lv_index: i32,
	start_op_idx: i32,
	end_op_idx: i32,
}

/// `MetadataEntryImpl`
#[derive(Clone)]
struct MetadataEntry {
	key: JStr,
	value: Option<JStr>,
}

/// How `accept` orders children: input order (`createByInputOrder`: no comparators, fields and
/// args first) or a `VisitOrder` applied to `MappingTreeView` handles of a snapshot of the tree
/// (the comparators are `Comparator<…MappingView>`s; the snapshot shares this tree's arena ids).
enum Order<'o> {
	Input,
	Sorted(&'o VisitOrder, MappingTreeView),
}

/// `net.fabricmc.mappingio.tree.MemoryMappingTree` (see module docs).
#[derive(Clone)]
pub struct MemoryMappingTree {
	in_visit_pass: bool,
	src_namespace: Option<JStr>,
	dst_namespaces: JList<JStr>,
	metadata: Vec<MetadataEntry>,
	classes_by_src_name: LinkedHashMap<JStr, usize>,
	classes: Vec<ClassEntry>,
	fields: Vec<MemberEntry>,
	methods: Vec<MemberEntry>,
	args: Vec<MethodArgEntry>,
	vars: Vec<MethodVarEntry>,
	/// `int srcNsMap` (Java field default 0 until the first `visitNamespaces` / `reset`).
	src_ns_map: i32,
	dst_name_map: Option<Vec<i32>>,
	current_entry: Option<(MappedElementKind, usize)>,
	current_class: Option<usize>,
	current_method: Option<usize>,
	pending_classes: Option<HashMap<JStr, usize>>,
	/// JAVA-NONDET: `HashMap<GlobalMemberKey, MemberEntry<?>>` hashed with the owner's identity
	/// hash code, so `visitEnd` adds pending members in a per-run order; here: queueing order.
	pending_members: Option<LinkedHashMap<GlobalMemberKey, (bool, usize)>>,
}

impl Default for MemoryMappingTree {
	fn default() -> Self {
		MemoryMappingTree::new()
	}
}

impl MemoryMappingTree {
	/// `MemoryMappingTree()` = `this(false)` (`indexByDstNames = false`).
	pub fn new() -> MemoryMappingTree {
		MemoryMappingTree {
			in_visit_pass: false,
			src_namespace: None,
			dst_namespaces: JList::empty_list(),
			metadata: Vec::new(),
			classes_by_src_name: LinkedHashMap::default(),
			classes: Vec::new(),
			fields: Vec::new(),
			methods: Vec::new(),
			args: Vec::new(),
			vars: Vec::new(),
			src_ns_map: 0,
			dst_name_map: None,
			current_entry: None,
			current_class: None,
			current_method: None,
			pending_classes: None,
			pending_members: None,
		}
	}

	/// `@Nullable String getSrcNamespace()`
	pub fn get_src_namespace(&self) -> Option<&JStr> {
		self.src_namespace.as_ref()
	}

	/// `String setSrcNamespace(String namespace)` — returns the previous value.
	pub fn set_src_namespace(&mut self, namespace: JStr) -> Option<JStr> {
		self.assert_not_in_visit_pass();
		if self.dst_namespaces.contains(&namespace) {
			uoe(format!(
				"Can't use name \"{}\" for the source namespace, as it's already in use by one of the destination namespaces {}. If a source namespace shuffle was the desired outcome, please resort to a {} instead; {} doesn't support this operation natively yet.",
				namespace,
				list_to_string(&self.dst_namespaces),
				"MappingSourceNsSwitch",
				"MemoryMappingTree"
			));
		}
		std::mem::replace(&mut self.src_namespace, Some(namespace))
	}

	/// `List<String> getDstNamespaces()` (never null in 0.8.0: initially `Collections.emptyList()`).
	pub fn get_dst_namespaces(&self) -> &JList<JStr> {
		&self.dst_namespaces
	}

	/// `List<String> setDstNamespaces(List<String> namespaces)` — returns the previous list.
	pub fn set_dst_namespaces(&mut self, namespaces: JList<JStr>) -> JList<JStr> {
		self.assert_not_in_visit_pass();
		if !self.classes_by_src_name.is_empty() {
			let new_size = namespaces.len();
			let mut name_map = vec![0i32; new_size];
			let mut processed_namespaces: HashSet<JStr> = HashSet::with_capacity(new_size);
			let mut duplicate_namespaces: HashSet<JStr> = HashSet::with_capacity(new_size);
			for (i, new_ns) in namespaces.iter().enumerate() {
				if Some(new_ns) == self.src_namespace.as_ref() {
					uoe(format!(
						"Can't use name \"{}\" for destination namespace {}, as it's already in use by the source namespace. If a source namespace shuffle was the desired outcome, please resort to a {} instead; {} doesn't support this operation natively yet.",
						new_ns, i, "MappingSourceNsSwitch", "MemoryMappingTree"
					));
				}
				name_map[i] = index_of(&self.dst_namespaces, new_ns);
				if processed_namespaces.contains(new_ns) {
					duplicate_namespaces.add(new_ns.clone());
				}
				processed_namespaces.add(new_ns.clone());
			}
			if !duplicate_namespaces.is_empty() {
				iae(format!(
					"Duplicate destination namespace names: {}",
					collection_to_string(duplicate_namespaces.iter(), |e: &JStr| e.clone())
				));
			}
			let mut use_resize = true;
			for (i, &src) in name_map.iter().enumerate() {
				if src != i as i32 && (src >= 0 || i >= self.dst_namespaces.len()) {
					use_resize = false;
					break;
				}
			}
			if use_resize {
				self.resize_dst_names(new_size);
			} else {
				self.update_dst_names(&name_map);
			}
		}
		std::mem::replace(&mut self.dst_namespaces, namespaces)
	}

	/// `default void accept(MappingVisitor visitor)` = `accept(visitor, VisitOrder.createByInputOrder())`.
	pub fn accept_mapping_visitor(&self, visitor: &mut dyn MappingVisitor) -> JResult<()> {
		self.accept_impl(visitor, &Order::Input)
	}

	/// `void accept(MappingVisitor visitor, VisitOrder order)`
	pub fn accept_mapping_visitor_visit_order(&self, visitor: &mut dyn MappingVisitor, order: &VisitOrder) -> JResult<()> {
		let snapshot = MappingTreeView::new(self.clone());
		self.accept_impl(visitor, &Order::Sorted(order, snapshot))
	}

	// ---- tree-level helpers (MappingTreeView defaults as MemoryMappingTree inherits them) ----

	/// `assertNotInVisitPass()`
	fn assert_not_in_visit_pass(&self) {
		if self.in_visit_pass {
			uoe("Attempted illegal tree interaction via tree-API during an ongoing visitation pass");
		}
	}

	/// `default int getNamespaceId(String namespace)` (`namespace.equals(..)`: NPE when null).
	fn get_namespace_id(&self, namespace: Option<&JStr>) -> i32 {
		let Some(namespace) = namespace else { npe() };
		if Some(namespace) == self.src_namespace.as_ref() {
			return SRC_NAMESPACE_ID;
		}
		let ret = index_of(&self.dst_namespaces, namespace);
		if ret < 0 {
			NULL_NAMESPACE_ID
		} else {
			ret
		}
	}

	/// `getClass(String name, int namespace)` (`indexByDstNames` off: the interface default).
	fn get_class_ns(&self, name: &JStr, namespace: i32) -> Option<usize> {
		if namespace < 0 {
			return self.classes_by_src_name.get(name).copied();
		}
		self.classes_by_src_name
			.values()
			.copied()
			.find(|&cls| self.classes[cls].e.get_dst_name(namespace) == Some(name))
	}

	/// `default String mapClassName(String name, int srcNamespace, int dstNamespace)`
	fn map_class_name(&self, name: &JStr, src_namespace: i32, dst_namespace: i32) -> JStr {
		if src_namespace != dst_namespace {
			if let Some(cls) = self.get_class_ns(name, src_namespace) {
				// cls.getName(dstNamespace)
				let e = &self.classes[cls].e;
				let ret = if dst_namespace < 0 { Some(e.src_name_checked()) } else { e.get_dst_name(dst_namespace) };
				if let Some(ret) = ret {
					return ret.clone();
				}
			}
		}
		name.clone()
	}

	/// `default String mapDesc(CharSequence desc, int srcNamespace, int dstNamespace)`
	fn map_desc(&self, desc: &JStr, src_namespace: i32, dst_namespace: i32) -> JStr {
		let start = 0;
		let end = desc.len_utf16() as i32;
		if src_namespace == dst_namespace {
			return desc.substring(start, end);
		}
		let mut ret: Option<JStrBuilder> = None;
		let mut copy_offset = start;
		let mut offset = start;
		while offset < end {
			let c = desc.char_at(offset);
			offset += 1;
			if c == b'L' as u16 {
				let mut id_end = offset; // exclusive
				while id_end < end {
					if desc.char_at(id_end) == b';' as u16 {
						break;
					}
					id_end += 1;
				}
				if id_end >= end {
					iae(format!("invalid descriptor: {}", desc.substring(start, end)));
				}
				let cls = desc.substring(offset, id_end);
				let mapped_cls = self.map_class_name(&cls, src_namespace, dst_namespace);
				if mapped_cls != cls {
					let b = ret.get_or_insert_with(JStrBuilder::new);
					b.append(&desc.substring(copy_offset, offset));
					b.append(&mapped_cls);
					copy_offset = id_end;
				}
				offset = id_end + 1;
			}
		}
		match ret {
			None => desc.substring(start, end),
			Some(mut b) => {
				b.append(&desc.substring(copy_offset, end));
				b.build()
			}
		}
	}

	fn entry(&self, kind: MappedElementKind, id: usize) -> &Entry {
		match kind {
			MappedElementKind::Class => &self.classes[id].e,
			MappedElementKind::Field => &self.fields[id].e,
			MappedElementKind::Method => &self.methods[id].e,
			MappedElementKind::MethodArg => &self.args[id].e,
			MappedElementKind::MethodVar => &self.vars[id].e,
		}
	}

	fn entry_mut(&mut self, kind: MappedElementKind, id: usize) -> &mut Entry {
		match kind {
			MappedElementKind::Class => &mut self.classes[id].e,
			MappedElementKind::Field => &mut self.fields[id].e,
			MappedElementKind::Method => &mut self.methods[id].e,
			MappedElementKind::MethodArg => &mut self.args[id].e,
			MappedElementKind::MethodVar => &mut self.vars[id].e,
		}
	}

	fn member(&self, is_field: bool, id: usize) -> &MemberEntry {
		if is_field {
			&self.fields[id]
		} else {
			&self.methods[id]
		}
	}

	fn member_mut(&mut self, is_field: bool, id: usize) -> &mut MemberEntry {
		if is_field {
			&mut self.fields[id]
		} else {
			&mut self.methods[id]
		}
	}

	/// `MemberEntry.getKey()` (asserts the source name is present).
	fn member_key(&self, is_field: bool, id: usize) -> MemberKey {
		let m = self.member(is_field, id);
		(m.e.src_name_checked().clone(), m.src_desc.clone())
	}

	fn member_map(&self, is_field: bool, cls: usize) -> Option<&LinkedHashMap<MemberKey, usize>> {
		let c = &self.classes[cls];
		if is_field {
			c.fields.as_ref()
		} else {
			c.methods.as_ref()
		}
	}

	fn member_map_mut(&mut self, is_field: bool, cls: usize) -> Option<&mut LinkedHashMap<MemberKey, usize>> {
		let c = &mut self.classes[cls];
		if is_field {
			c.fields.as_mut()
		} else {
			c.methods.as_mut()
		}
	}

	/// `(flagHasAny, flagMissesAny)` of the field or method map.
	fn member_flags(is_field: bool) -> (u8, u8) {
		if is_field {
			(FLAG_HAS_ANY_FIELD_DESC, FLAG_MISSES_ANY_FIELD_DESC)
		} else {
			(FLAG_HAS_ANY_METHOD_DESC, FLAG_MISSES_ANY_METHOD_DESC)
		}
	}

	/// The loops of `resizeDstNames` / `updateDstNames`: every reachable entry, classes in input
	/// order, each followed by its fields, then its methods with their args and vars.
	fn for_each_reachable_entry(&mut self, mut f: impl FnMut(&mut Entry)) {
		let class_ids: Vec<usize> = self.classes_by_src_name.values().copied().collect();
		for cls in class_ids {
			f(&mut self.classes[cls].e);
			for field in self.class_field_ids(cls) {
				f(&mut self.fields[field].e);
			}
			for method in self.class_method_ids(cls) {
				f(&mut self.methods[method].e);
				for arg in self.method_arg_ids(method) {
					f(&mut self.args[arg].e);
				}
				for var in self.method_var_ids(method) {
					f(&mut self.vars[var].e);
				}
			}
		}
	}

	/// `resizeDstNames(int newSize)`
	fn resize_dst_names(&mut self, new_size: usize) {
		self.for_each_reachable_entry(|e| e.resize_dst_names(new_size));
	}

	/// `updateDstNames(int[] nameMap)`
	fn update_dst_names(&mut self, name_map: &[i32]) {
		self.for_each_reachable_entry(|e| e.update_dst_names(name_map));
	}

	// ---- entry construction ----

	/// `new ClassEntry(this, srcName)`
	fn new_class(&mut self, src_name: Option<JStr>) -> usize {
		let e = Entry::new(MappedElementKind::Class, self.dst_namespaces.len(), src_name);
		self.classes.push(ClassEntry { e, fields: None, methods: None, flags: 0 });
		self.classes.len() - 1
	}

	/// `new FieldEntry(owner, srcName, srcDesc)` / `new MethodEntry(owner, srcName, srcDesc)`
	fn new_member(&mut self, is_field: bool, owner: usize, src_name: Option<JStr>, src_desc: Option<JStr>) -> usize {
		let kind = if is_field { MappedElementKind::Field } else { MappedElementKind::Method };
		let e = Entry::new(kind, self.dst_namespaces.len(), src_name);
		let m = MemberEntry { e, owner, src_desc, args: None, vars: None };
		if is_field {
			self.fields.push(m);
			self.fields.len() - 1
		} else {
			self.methods.push(m);
			self.methods.len() - 1
		}
	}

	/// `new MethodArgEntry(method, argPosition, lvIndex, srcName)`
	fn new_arg(&mut self, method: usize, arg_position: i32, lv_index: i32, src_name: Option<JStr>) -> usize {
		let e = Entry::new(MappedElementKind::MethodArg, self.dst_namespaces.len(), src_name);
		self.args.push(MethodArgEntry { e, method, arg_position, lv_index });
		self.args.len() - 1
	}

	/// `new MethodVarEntry(method, lvtRowIndex, lvIndex, startOpIdx, endOpIdx, srcName)`
	fn new_var(
		&mut self,
		method: usize,
		lvt_row_index: i32,
		lv_index: i32,
		start_op_idx: i32,
		end_op_idx: i32,
		src_name: Option<JStr>,
	) -> usize {
		let e = Entry::new(MappedElementKind::MethodVar, self.dst_namespaces.len(), src_name);
		self.vars.push(MethodVarEntry { e, method, lvt_row_index, lv_index, start_op_idx, end_op_idx });
		self.vars.len() - 1
	}

	/// `getSrcNsEquivalent(ElementMapping mapping)` for a mapping of this tree.
	fn get_src_ns_equivalent(&self) -> i32 {
		let ret = self.get_namespace_id(self.src_namespace.as_ref());
		if ret == NULL_NAMESPACE_ID {
			uoe("can't find source namespace in referenced mapping tree");
		}
		ret
	}

	/// `Entry(MemoryMappingTree tree, ElementMapping src, int srcNsEquivalent)` with `src` an
	/// entry of this tree: the new entry's base state.
	fn copy_entry_base(&self, kind: MappedElementKind, src_id: usize, src_ns_equivalent: i32) -> Entry {
		let src = self.entry(kind, src_id);
		// src.getName(srcNsEquivalent)
		let name = if src_ns_equivalent < 0 {
			src.get_src_name().cloned()
		} else {
			src.get_dst_name(src_ns_equivalent).cloned()
		};
		let mut e = Entry::new(kind, self.dst_namespaces.len(), name);
		for i in 0..e.dst_names.len() {
			let dst_ns_equivalent = self.get_namespace_id(Some(&self.dst_namespaces[i]));
			if dst_ns_equivalent != NULL_NAMESPACE_ID {
				e.set_dst_name_internal(src.get_dst_name(dst_ns_equivalent).cloned(), i as i32);
			}
		}
		e.comment = src.comment.clone();
		e
	}

	/// `new FieldEntry(owner, field, srcNsEquivalent)` / `new MethodEntry(owner, method, srcNsEquivalent)`
	fn copy_member(&mut self, is_field: bool, owner: usize, src: usize) -> usize {
		let src_ns_equivalent = self.get_src_ns_equivalent();
		let kind = if is_field { MappedElementKind::Field } else { MappedElementKind::Method };
		let e = self.copy_entry_base(kind, src, src_ns_equivalent);
		// src.getDesc(srcNsEquivalent)
		let src_desc = match self.member(is_field, src).src_desc.clone() {
			Some(d) if src_ns_equivalent >= 0 => Some(self.map_desc(&d, SRC_NAMESPACE_ID, src_ns_equivalent)),
			d => d,
		};
		let id = self.new_member(is_field, owner, None, src_desc);
		self.member_mut(is_field, id).e = e;
		if !is_field {
			for arg in self.method_arg_ids(src) {
				self.add_arg_internal(id, arg);
			}
			for var in self.method_var_ids(src) {
				self.add_var_internal(id, var);
			}
		}
		id
	}

	// ---- ClassEntry ----

	/// `ClassEntry.getMember(srcName, srcDesc, map, flags, flagHasAny, flagMissesAny)`
	/// (`getField(String, String)` / `getMethod(String, String)`).
	fn get_member(&self, is_field: bool, cls: usize, src_name: &JStr, src_desc: Option<&JStr>) -> Option<usize> {
		let map = self.member_map(is_field, cls)?;
		let (flag_has_any, flag_misses_any) = Self::member_flags(is_field);
		let flags = self.classes[cls].flags;
		let has_any_desc = (flags & flag_has_any) != 0;
		let missed_any_desc = (flags & flag_misses_any) != 0;
		let name_of = |id: usize| self.member(is_field, id).e.src_name_checked();
		let desc_of = |id: usize| self.member(is_field, id).src_desc.as_ref();
		let Some(src_desc) = src_desc else {
			if missed_any_desc {
				if let Some(&ret) = map.get(&(src_name.clone(), None)) {
					return Some(ret);
				}
			}
			if has_any_desc {
				return map.values().copied().find(|&id| name_of(id) == src_name);
			}
			return None;
		};
		if src_desc.ends_with(&JStr::from(")")) {
			if missed_any_desc {
				if let Some(&ret) = map.get(&(src_name.clone(), Some(src_desc.clone()))) {
					return Some(ret);
				}
				if let Some(&ret) = map.get(&(src_name.clone(), None)) {
					return Some(ret);
				}
			}
			if has_any_desc {
				for &id in map.values() {
					if name_of(id) == src_name {
						// entry.srcDesc.startsWith(srcDesc)
						let Some(d) = desc_of(id) else { npe() };
						if d.starts_with(src_desc) {
							return Some(id);
						}
					}
				}
			}
			return None;
		}
		if has_any_desc {
			if let Some(&ret) = map.get(&(src_name.clone(), Some(src_desc.clone()))) {
				return Some(ret);
			}
		}
		if missed_any_desc {
			if let Some(&ret) = map.get(&(src_name.clone(), None)) {
				return Some(ret);
			}
			if src_desc.index_of_char(b')' as u16) >= 0 {
				for &id in map.values() {
					if name_of(id) == src_name {
						// srcDesc.startsWith(entry.srcDesc)
						let Some(d) = desc_of(id) else { npe() };
						if src_desc.starts_with(d) {
							return Some(id);
						}
					}
				}
			}
		}
		None
	}

	/// `ClassMappingView.getField/getMethod(String name, @Nullable String desc, int namespace)`
	/// (the interface defaults `ClassEntry` inherits).
	fn get_member_ns(&self, is_field: bool, cls: usize, name: &JStr, desc: Option<&JStr>, namespace: i32) -> Option<usize> {
		if namespace < 0 {
			return self.get_member(is_field, cls, name, desc);
		}
		let ids = if is_field { self.class_field_ids(cls) } else { self.class_method_ids(cls) };
		for id in ids {
			let m = self.member(is_field, id);
			if m.e.get_dst_name(namespace) != Some(name) {
				continue;
			}
			let Some(desc) = desc else { return Some(id) };
			// m.getDesc(namespace)
			let Some(m_desc) = m.src_desc.as_ref().map(|d| self.map_desc(d, SRC_NAMESPACE_ID, namespace)) else {
				return Some(id);
			};
			if *desc == m_desc || (!is_field && desc.ends_with(&JStr::from(")")) && m_desc.starts_with(desc)) {
				return Some(id);
			}
		}
		None
	}

	/// `ClassEntry.addFieldInternal(FieldMapping)` / `addMethodInternal(MethodMapping)`
	fn add_member_internal(&mut self, is_field: bool, cls: usize, member: usize) -> usize {
		let entry = if self.member(is_field, member).owner == cls {
			member
		} else {
			self.copy_member(is_field, cls, member)
		};
		let c = &mut self.classes[cls];
		let map = if is_field { &mut c.fields } else { &mut c.methods };
		if map.is_none() {
			*map = Some(LinkedHashMap::default());
		}
		self.add_member(is_field, cls, entry)
	}

	/// `ClassEntry.addMember(T entry, Map<MemberKey, T> map, int flagHasAny, int flagMissesAny)`
	fn add_member(&mut self, is_field: bool, cls: usize, mut entry: usize) -> usize {
		let (flag_has_any, flag_misses_any) = Self::member_flags(is_field);
		let key = self.member_key(is_field, entry);
		let map = self.member_map_mut(is_field, cls).unwrap();
		if let Some(&ret2) = map.get(&key) {
			self.member_copy_from(is_field, ret2, entry, true);
			return ret2;
		}
		map.insert(key.clone(), entry);
		let entry_desc = self.member(is_field, entry).src_desc.clone();
		if is_valid_descriptor(entry_desc.as_ref(), true) {
			self.classes[cls].flags |= flag_has_any;
			if (self.classes[cls].flags & flag_misses_any) != 0 {
				let map = self.member_map_mut(is_field, cls).unwrap();
				if let Some(ret) = map.shift_remove(&(key.0.clone(), None)) {
					self.member_mut(is_field, ret).src_desc = entry_desc;
					// map.put(ret.getKey(), ret): takes over `entry`'s slot
					self.member_map_mut(is_field, cls).unwrap().insert(key, ret);
					self.member_copy_from(is_field, ret, entry, true);
					entry = ret;
				}
			}
			return entry;
		}
		if (self.classes[cls].flags & flag_has_any) != 0 {
			let values: Vec<usize> = self.member_map(is_field, cls).unwrap().values().copied().collect();
			for prev_entry in values {
				if prev_entry != entry && *self.member(is_field, prev_entry).e.src_name_checked() == key.0 {
					let matches = match entry_desc.as_ref() {
						None => true,
						// prevEntry.srcDesc.startsWith(entry.srcDesc)
						Some(d) => match self.member(is_field, prev_entry).src_desc.as_ref() {
							Some(pd) => pd.starts_with(d),
							None => npe(),
						},
					};
					if matches {
						self.member_map_mut(is_field, cls).unwrap().shift_remove(&key);
						self.member_copy_from(is_field, prev_entry, entry, true);
						return prev_entry;
					}
				}
			}
		}
		self.classes[cls].flags |= flag_misses_any;
		entry
	}

	/// `ClassEntry.copyFrom(ClassEntry o, boolean replace)`
	fn class_copy_from(&mut self, this: usize, o: usize, replace: bool) {
		let (o_dst, o_comment) = (self.classes[o].e.dst_names.clone(), self.classes[o].e.comment.clone());
		self.classes[this].e.copy_from(&o_dst, o_comment.as_ref(), replace);
		for is_field in [true, false] {
			let Some(o_map) = self.member_map(is_field, o) else { continue };
			let o_members: Vec<usize> = o_map.values().copied().collect();
			let (flag_has_any, _) = Self::member_flags(is_field);
			for o_member in o_members {
				let o_name = self.member(is_field, o_member).e.src_name_checked().clone();
				let o_desc = self.member(is_field, o_member).src_desc.clone();
				match self.get_member(is_field, this, &o_name, o_desc.as_ref()) {
					None => {
						self.add_member_internal(is_field, this, o_member);
					}
					Some(member) => {
						if o_desc.is_some() && self.member(is_field, member).src_desc.is_none() {
							let old_key = self.member_key(is_field, member);
							self.member_map_mut(is_field, this).unwrap().shift_remove(&old_key);
							self.member_mut(is_field, member).src_desc = o_desc.clone();
							let new_key = (o_name.clone(), o_desc.clone());
							self.member_map_mut(is_field, this).unwrap().insert(new_key, member);
							self.classes[this].flags |= flag_has_any;
						}
						self.member_copy_from(is_field, member, o_member, replace);
					}
				}
			}
		}
	}

	// ---- MemberEntry ----

	/// `FieldEntry.copyFrom` (= `Entry.copyFrom`) / `MethodEntry.copyFrom(MethodEntry o, boolean replace)`
	fn member_copy_from(&mut self, is_field: bool, this: usize, o: usize, replace: bool) {
		let (o_dst, o_comment) = {
			let m = self.member(is_field, o);
			(m.e.dst_names.clone(), m.e.comment.clone())
		};
		self.member_mut(is_field, this).e.copy_from(&o_dst, o_comment.as_ref(), replace);
		if is_field {
			return;
		}
		if self.methods[o].args.is_some() {
			for o_arg in self.method_arg_ids(o) {
				let a = &self.args[o_arg];
				let (pos, lv, name) = (a.arg_position, a.lv_index, a.e.src_name.clone());
				match self.get_arg(this, pos, lv, name.as_ref()) {
					None => {
						self.add_arg_internal(this, o_arg);
					}
					Some(arg) => self.arg_copy_from(arg, o_arg, replace),
				}
			}
		}
		if self.methods[o].vars.is_some() {
			for o_var in self.method_var_ids(o) {
				let v = &self.vars[o_var];
				let (lvt, lv, start, end, name) =
					(v.lvt_row_index, v.lv_index, v.start_op_idx, v.end_op_idx, v.e.src_name.clone());
				match self.get_var(this, lvt, lv, start, end, name.as_ref()) {
					None => {
						self.add_var_internal(this, o_var);
					}
					Some(var) => self.var_copy_from(var, o_var, replace),
				}
			}
		}
	}

	/// `FieldEntry.toString()` = `"%s;;%s"` / `MethodEntry.toString()` = `"%s%s"`.
	fn member_to_string(&self, is_field: bool, id: usize) -> String {
		let m = self.member(is_field, id);
		if is_field {
			format!("{};;{}", str_of(m.e.src_name.as_ref()), str_of(m.src_desc.as_ref()))
		} else {
			format!("{}{}", str_of(m.e.src_name.as_ref()), str_of(m.src_desc.as_ref()))
		}
	}

	/// `FieldEntry.setSrcDescInternal` / `MethodEntry.setSrcDescInternal(@Nullable String desc)`
	fn set_src_desc_internal(&mut self, is_field: bool, id: usize, desc: Option<JStr>) {
		if desc == self.member(is_field, id).src_desc {
			return;
		}
		let new_key: MemberKey = (self.member(is_field, id).e.src_name_checked().clone(), desc.clone());
		let owner = self.member(is_field, id).owner;
		if let Some(map) = self.member_map(is_field, owner) {
			if map.contains_key(&new_key) {
				iae(format!(
					"conflicting name+desc after changing desc to {} for {}",
					str_of(desc.as_ref()),
					self.member_to_string(is_field, id)
				));
			}
			// this.owner.fields.remove(getKey()) — may drop another entry with the same key
			let old_key = self.member_key(is_field, id);
			self.member_map_mut(is_field, owner).unwrap().shift_remove(&old_key);
		}
		self.member_mut(is_field, id).src_desc = desc.clone();
		if let Some(map) = self.member_map_mut(is_field, owner) {
			map.insert(new_key, id);
		}
		let flag = if is_field {
			if desc.is_some() {
				FLAG_HAS_ANY_FIELD_DESC
			} else {
				FLAG_MISSES_ANY_FIELD_DESC
			}
		} else if is_valid_descriptor(desc.as_ref(), true) {
			FLAG_HAS_ANY_METHOD_DESC
		} else {
			FLAG_MISSES_ANY_METHOD_DESC
		};
		self.classes[owner].flags |= flag;
	}

	// ---- MethodEntry ----

	/// `MethodEntry.getArg(int argPosition, int lvIndex, @Nullable String srcName)`
	fn get_arg(&self, mth: usize, arg_position: i32, lv_index: i32, src_name: Option<&JStr>) -> Option<usize> {
		let args = self.methods[mth].args.as_ref()?;
		if arg_position >= 0 || lv_index >= 0 {
			for &id in args {
				let entry = &self.args[id];
				if ((arg_position >= 0 && entry.arg_position == arg_position) || (lv_index >= 0 && entry.lv_index == lv_index))
					&& (src_name.is_none() || entry.e.src_name.is_none() || src_name == entry.e.src_name.as_ref())
				{
					return Some(id);
				}
			}
		}
		if let Some(src_name) = src_name {
			for &id in args {
				let entry = &self.args[id];
				if Some(src_name) == entry.e.src_name.as_ref()
					&& (arg_position < 0 || entry.arg_position < 0)
					&& (lv_index < 0 || entry.lv_index < 0)
				{
					return Some(id);
				}
			}
		}
		None
	}

	/// `MethodEntry.addArgInternal(MethodArgMapping arg)` (returns `entry`, as Java does, even
	/// when it was merged into an existing argument).
	fn add_arg_internal(&mut self, mth: usize, arg: usize) -> usize {
		let entry = if self.args[arg].method == mth {
			arg
		} else {
			let src_ns_equivalent = self.get_src_ns_equivalent();
			let e = self.copy_entry_base(MappedElementKind::MethodArg, arg, src_ns_equivalent);
			let (pos, lv) = (self.args[arg].arg_position, self.args[arg].lv_index);
			let id = self.new_arg(mth, pos, lv, None);
			self.args[id].e = e;
			id
		};
		let a = &self.args[arg];
		let (pos, lv, name) = (a.arg_position, a.lv_index, a.e.src_name.clone());
		match self.get_arg(mth, pos, lv, name.as_ref()) {
			None => self.methods[mth].args.get_or_insert_with(Vec::new).push(entry),
			Some(prev) => self.arg_copy_from(prev, entry, true),
		}
		entry
	}

	/// `MethodEntry.getVar(int lvtRowIndex, int lvIndex, int startOpIdx, int endOpIdx, @Nullable String srcName)`
	fn get_var(
		&self,
		mth: usize,
		lvt_row_index: i32,
		lv_index: i32,
		start_op_idx: i32,
		end_op_idx: i32,
		src_name: Option<&JStr>,
	) -> Option<usize> {
		let vars = self.methods[mth].vars.as_ref()?;
		if lvt_row_index >= 0 {
			let mut has_missing = false;
			for &id in vars {
				let entry = &self.vars[id];
				if entry.lvt_row_index == lvt_row_index {
					return Some(id);
				}
				if entry.lvt_row_index < 0 {
					has_missing = true;
				}
			}
			if !has_missing {
				return None;
			}
		}
		if lv_index >= 0 {
			let mut has_missing = false;
			let mut best_match: Option<usize> = None;
			for &id in vars {
				let entry = &self.vars[id];
				if lvt_row_index >= 0 && entry.lvt_row_index >= 0 && lvt_row_index != entry.lvt_row_index {
					continue;
				}
				if !(src_name.is_none() || entry.e.src_name.is_none() || src_name == entry.e.src_name.as_ref()) {
					continue;
				}
				if entry.lv_index == lv_index {
					if start_op_idx >= 0 && end_op_idx >= 0 && entry.start_op_idx >= 0 && entry.end_op_idx >= 0 {
						if start_op_idx < entry.end_op_idx && end_op_idx > entry.start_op_idx {
							return Some(id);
						}
					} else if (end_op_idx < 0 || entry.start_op_idx < 0 || end_op_idx > entry.start_op_idx)
						&& (entry.end_op_idx < 0 || start_op_idx < 0 || entry.end_op_idx > start_op_idx)
					{
						if start_op_idx < 0 || start_op_idx == entry.start_op_idx {
							return Some(id);
						}
						let better = match best_match {
							None => true,
							Some(b) => {
								entry.start_op_idx >= 0
									&& (entry.start_op_idx - start_op_idx).abs()
										< (self.vars[b].start_op_idx - start_op_idx).abs()
							}
						};
						if better {
							best_match = Some(id);
						}
					}
				} else if entry.lv_index < 0 {
					has_missing = true;
				}
			}
			if !has_missing || best_match.is_some() {
				return best_match;
			}
		}
		if let Some(src_name) = src_name {
			for &id in vars {
				let entry = &self.vars[id];
				if Some(src_name) == entry.e.src_name.as_ref()
					&& (lvt_row_index < 0 || entry.lvt_row_index < 0)
					&& (lv_index < 0 || entry.lv_index < 0)
				{
					return Some(id);
				}
			}
		}
		None
	}

	/// `MethodEntry.addVarInternal(MethodVarMapping var)` (returns `entry`, as Java does).
	fn add_var_internal(&mut self, mth: usize, var: usize) -> usize {
		let entry = if self.vars[var].method == mth {
			var
		} else {
			let src_ns_equivalent = self.get_src_ns_equivalent();
			let e = self.copy_entry_base(MappedElementKind::MethodVar, var, src_ns_equivalent);
			let v = &self.vars[var];
			let (lvt, lv, start, end) = (v.lvt_row_index, v.lv_index, v.start_op_idx, v.end_op_idx);
			let id = self.new_var(mth, lvt, lv, start, end, None);
			self.vars[id].e = e;
			id
		};
		let v = &self.vars[var];
		let (lvt, lv, start, end, name) = (v.lvt_row_index, v.lv_index, v.start_op_idx, v.end_op_idx, v.e.src_name.clone());
		match self.get_var(mth, lvt, lv, start, end, name.as_ref()) {
			None => self.methods[mth].vars.get_or_insert_with(Vec::new).push(entry),
			Some(prev) => self.var_copy_from(prev, entry, true),
		}
		entry
	}

	// ---- MethodArgEntry / MethodVarEntry ----

	/// `MethodArgEntry.copyFrom(MethodArgEntry o, boolean replace)`
	fn arg_copy_from(&mut self, this: usize, o: usize, replace: bool) {
		let oa = self.args[o].clone();
		let a = &mut self.args[this];
		if oa.arg_position >= 0 && (replace || a.arg_position < 0) {
			a.arg_position = oa.arg_position;
		}
		if oa.lv_index >= 0 && (replace || a.lv_index < 0) {
			a.lv_index = oa.lv_index;
		}
		if oa.e.src_name.is_some() && (replace || a.e.src_name.is_none()) {
			a.e.set_src_name(oa.e.src_name.clone());
		}
		a.e.copy_from(&oa.e.dst_names, oa.e.comment.as_ref(), replace);
	}

	/// `MethodVarEntry.copyFrom(MethodVarEntry o, boolean replace)`
	fn var_copy_from(&mut self, this: usize, o: usize, replace: bool) {
		let ov = self.vars[o].clone();
		let v = &mut self.vars[this];
		if ov.lvt_row_index >= 0 && (replace || v.lvt_row_index < 0) {
			v.lvt_row_index = ov.lvt_row_index;
		}
		if ov.lv_index >= 0 && ov.start_op_idx >= 0 && (replace || v.lv_index < 0 || v.start_op_idx < 0) {
			v.lv_index = ov.lv_index;
			v.start_op_idx = ov.start_op_idx;
			v.end_op_idx = ov.end_op_idx;
		}
		if ov.e.src_name.is_some() && (replace || v.e.src_name.is_none()) {
			v.e.set_src_name(ov.e.src_name.clone());
		}
		v.e.copy_from(&ov.e.dst_names, ov.e.comment.as_ref(), replace);
	}

	// ---- pending entries ----

	/// `queuePendingClass(String name)`
	fn queue_pending_class(&mut self, name: &JStr) -> usize {
		if self.pending_classes.is_none() {
			self.pending_classes = Some(HashMap::new());
		}
		let cls = match self.pending_classes.as_ref().unwrap().get(name) {
			Some(&cls) => cls,
			None => {
				let cls = self.new_class(None);
				self.pending_classes.as_mut().unwrap().insert(name.clone(), cls);
				cls
			}
		};
		let ns = self.src_ns_map;
		self.classes[cls].e.set_dst_name_internal(Some(name.clone()), ns);
		cls
	}

	/// `queuePendingMember(String name, @Nullable String desc, boolean isField)`
	fn queue_pending_member(&mut self, name: &JStr, desc: Option<&JStr>, is_field: bool) -> usize {
		if self.pending_members.is_none() {
			self.pending_members = Some(LinkedHashMap::default());
		}
		let Some(current_class) = self.current_class else { npe() };
		let key: GlobalMemberKey = (current_class, name.clone(), desc.cloned(), is_field);
		let member = match self.pending_members.as_ref().unwrap().get(&key) {
			Some(&(_, member)) => member,
			None => {
				let member = self.new_member(is_field, current_class, None, desc.cloned());
				self.pending_members.as_mut().unwrap().insert(key, (is_field, member));
				member
			}
		};
		let ns = self.src_ns_map;
		self.member_mut(is_field, member).e.set_dst_name_internal(Some(name.clone()), ns);
		member
	}

	/// `addPendingClass(ClassEntry cls)`
	fn add_pending_class(&mut self, cls: usize) {
		let Some(src_name) = self.classes[cls].e.src_name.clone() else { return };
		match self.classes_by_src_name.get(&src_name) {
			None => {
				self.classes_by_src_name.insert(src_name, cls);
			}
			Some(&existing) => self.class_copy_from(existing, cls, true),
		}
	}

	/// `addPendingMember(MemberEntry<?> member)`
	fn add_pending_member(&mut self, is_field: bool, member: usize) {
		let old_owner = self.member(is_field, member).owner;
		let Some(src_name) = self.member(is_field, member).e.src_name.clone() else { return };
		let Some(owner_name) = self.classes[old_owner].e.src_name.clone() else { return };
		let Some(&owner) = self.classes_by_src_name.get(&owner_name) else { npe() };
		self.member_mut(is_field, member).owner = owner;
		let dst_desc = self.member(is_field, member).src_desc.clone();
		let src_desc = match dst_desc {
			Some(d) if is_valid_descriptor(Some(&d), !is_field) => Some(self.map_desc(&d, self.src_ns_map, SRC_NAMESPACE_ID)),
			_ => None,
		};
		self.set_src_desc_internal(is_field, member, src_desc.clone());
		match self.get_member(is_field, owner, &src_name, src_desc.as_ref()) {
			None => {
				self.add_member_internal(is_field, owner, member);
			}
			Some(existing) => self.member_copy_from(is_field, existing, member, true),
		}
	}

	// ---- accept ----

	/// `accept(MappingVisitor visitor, VisitOrder order)`'s body.
	fn accept_impl(&self, visitor: &mut dyn MappingVisitor, order: &Order<'_>) -> JResult<()> {
		loop {
			if visitor.visit_header()? {
				// JAVA: a null srcNamespace is forwarded as is; the Rust visitor signature takes
				// `&JStr` (unreached by jadx: every tree it replays has had its namespaces visited).
				let Some(src_namespace) = self.src_namespace.as_ref() else { npe() };
				visitor.visit_namespaces(src_namespace, &self.dst_namespaces)?;
				if visitor.get_flags().contains(MappingFlag::NeedsMetadataUniqueness) {
					// last entry per key wins, kept in input order (ArrayDeque.addFirst from the end)
					let mut unique_metadata: Vec<&MetadataEntry> = Vec::new();
					let mut added_keys: HashSet<JStr> = HashSet::new();
					for entry in self.metadata.iter().rev() {
						if !added_keys.contains(&entry.key) {
							added_keys.add(entry.key.clone());
							unique_metadata.push(entry);
						}
					}
					for entry in unique_metadata.into_iter().rev() {
						visitor.visit_metadata(&entry.key, entry.value.as_ref())?;
					}
				} else {
					for entry in &self.metadata {
						visitor.visit_metadata(&entry.key, entry.value.as_ref())?;
					}
				}
			}
			if visitor.visit_content()? {
				let flags = visitor.get_flags();
				let supply_field_dst_descs = flags.contains(MappingFlag::NeedsDstFieldDesc);
				let supply_method_dst_descs = flags.contains(MappingFlag::NeedsDstMethodDesc);
				match order {
					Order::Input => {
						for cls in self.class_ids() {
							self.accept_class(visitor, order, cls, None, supply_field_dst_descs, supply_method_dst_descs)?;
						}
					}
					Order::Sorted(o, view) => {
						for cls_view in o.sort_classes(view.get_classes()) {
							let cls = self.classes_by_src_name[&cls_view.get_src_name()];
							self.accept_class(
								visitor,
								order,
								cls,
								Some(&cls_view),
								supply_field_dst_descs,
								supply_method_dst_descs,
							)?;
						}
					}
				}
			}
			if visitor.visit_end()? {
				return Ok(());
			}
		}
	}

	/// `Entry.acceptElement(MappingVisitor visitor, @Nullable String[] dstDescs)`
	fn accept_element(
		&self,
		visitor: &mut dyn MappingVisitor,
		kind: MappedElementKind,
		id: usize,
		dst_descs: Option<&[Option<JStr>]>,
	) -> JResult<bool> {
		let e = self.entry(kind, id);
		for (i, dst_name) in e.dst_names.iter().enumerate() {
			if let Some(dst_name) = dst_name {
				visitor.visit_dst_name(kind, i as i32, dst_name)?;
			}
		}
		if let Some(dst_descs) = dst_descs {
			for (i, dst_desc) in dst_descs.iter().enumerate() {
				if let Some(dst_desc) = dst_desc {
					visitor.visit_dst_desc(kind, i as i32, dst_desc)?;
				}
			}
		}
		if !visitor.visit_element_content(kind)? {
			return Ok(false);
		}
		if let Some(comment) = e.comment.as_ref() {
			visitor.visit_comment(kind, comment)?;
		}
		Ok(true)
	}

	/// `MemberEntry.acceptMember(MappingVisitor visitor, boolean supplyDstDescs)`
	fn accept_member(&self, visitor: &mut dyn MappingVisitor, is_field: bool, id: usize, supply_dst_descs: bool) -> JResult<bool> {
		let kind = if is_field { MappedElementKind::Field } else { MappedElementKind::Method };
		let dst_descs: Option<Vec<Option<JStr>>> = match self.member(is_field, id).src_desc.as_ref() {
			// tree.mapDesc(this.srcDesc, i)
			Some(src_desc) if supply_dst_descs => Some(
				(0..self.dst_namespaces.len())
					.map(|i| Some(self.map_desc(src_desc, SRC_NAMESPACE_ID, i as i32)))
					.collect(),
			),
			_ => None,
		};
		self.accept_element(visitor, kind, id, dst_descs.as_deref())
	}

	/// `ClassEntry.accept(MappingVisitor visitor, VisitOrder order, boolean supplyFieldDstDescs, boolean supplyMethodDstDescs)`
	fn accept_class(
		&self,
		visitor: &mut dyn MappingVisitor,
		order: &Order<'_>,
		cls: usize,
		cls_view: Option<&ClassMappingView>,
		supply_field_dst_descs: bool,
		supply_method_dst_descs: bool,
	) -> JResult<()> {
		let c = &self.classes[cls];
		if !(visitor.visit_class(c.e.src_name_checked())? && self.accept_element(visitor, MappedElementKind::Class, cls, None)?) {
			return Ok(());
		}
		let methods_first = match order {
			Order::Input => false,
			Order::Sorted(o, _) => o.is_methods_first() && c.fields.is_some() && c.methods.is_some(),
		};
		// order.sortFields(this.fields.values())
		let accept_fields = |visitor: &mut dyn MappingVisitor| -> JResult<()> {
			let fields: Vec<usize> = match (order, cls_view) {
				(Order::Sorted(o, _), Some(cls_view)) => {
					let map = c.fields.as_ref().unwrap();
					o.sort_fields(cls_view.get_fields())
						.into_iter()
						.map(|v| map[&(v.get_src_name(), v.get_src_desc())])
						.collect()
				}
				_ => self.class_field_ids(cls),
			};
			for field in fields {
				self.accept_field(visitor, field, supply_field_dst_descs)?;
			}
			Ok(())
		};
		if !methods_first && c.fields.is_some() {
			accept_fields(visitor)?;
		}
		if c.methods.is_some() {
			match (order, cls_view) {
				(Order::Sorted(o, _), Some(cls_view)) => {
					let map = c.methods.as_ref().unwrap();
					for mth_view in o.sort_methods(cls_view.get_methods()) {
						let method = map[&(mth_view.get_src_name(), mth_view.get_src_desc())];
						self.accept_method(visitor, order, method, Some(&mth_view), supply_method_dst_descs)?;
					}
				}
				_ => {
					for method in self.class_method_ids(cls) {
						self.accept_method(visitor, order, method, None, supply_method_dst_descs)?;
					}
				}
			}
		}
		if methods_first {
			accept_fields(visitor)?;
		}
		Ok(())
	}

	/// `FieldEntry.accept(MappingVisitor visitor, boolean supplyDstDescs)`
	fn accept_field(&self, visitor: &mut dyn MappingVisitor, field: usize, supply_dst_descs: bool) -> JResult<()> {
		let f = &self.fields[field];
		if visitor.visit_field(f.e.src_name_checked(), f.src_desc.as_ref())? {
			self.accept_member(visitor, true, field, supply_dst_descs)?;
		}
		Ok(())
	}

	/// `MethodEntry.accept(MappingVisitor visitor, VisitOrder order, boolean supplyDstDescs)`
	fn accept_method(
		&self,
		visitor: &mut dyn MappingVisitor,
		order: &Order<'_>,
		method: usize,
		mth_view: Option<&MethodMappingView>,
		supply_dst_descs: bool,
	) -> JResult<()> {
		let m = &self.methods[method];
		if !(visitor.visit_method(m.e.src_name_checked(), m.src_desc.as_ref())?
			&& self.accept_member(visitor, false, method, supply_dst_descs)?)
		{
			return Ok(());
		}
		let (args, vars, vars_first) = match (order, mth_view) {
			(Order::Sorted(o, _), Some(mth_view)) => {
				// handles map back to entries by position in the unsorted list (entry identity)
				let ids = self.method_arg_ids(method);
				let views = mth_view.get_args();
				let args: Vec<usize> = o
					.sort_method_args(views.clone())
					.into_iter()
					.map(|v| ids[views.iter().position(|u| *u == v).unwrap()])
					.collect();
				let ids = self.method_var_ids(method);
				let views = mth_view.get_vars();
				let vars: Vec<usize> = o
					.sort_method_vars(views.clone())
					.into_iter()
					.map(|v| ids[views.iter().position(|u| *u == v).unwrap()])
					.collect();
				(args, vars, o.is_method_vars_first() && m.args.is_some() && m.vars.is_some())
			}
			_ => (self.method_arg_ids(method), self.method_var_ids(method), false),
		};
		if !vars_first {
			for &arg in &args {
				self.accept_arg(visitor, arg)?;
			}
		}
		for var in vars {
			self.accept_var(visitor, var)?;
		}
		if vars_first {
			for &arg in &args {
				self.accept_arg(visitor, arg)?;
			}
		}
		Ok(())
	}

	/// `MethodArgEntry.accept(MappingVisitor visitor)`
	fn accept_arg(&self, visitor: &mut dyn MappingVisitor, arg: usize) -> JResult<()> {
		let a = &self.args[arg];
		if visitor.visit_method_arg(a.arg_position, a.lv_index, a.e.src_name.as_ref())? {
			self.accept_element(visitor, MappedElementKind::MethodArg, arg, None)?;
		}
		Ok(())
	}

	/// `MethodVarEntry.accept(MappingVisitor visitor)`
	fn accept_var(&self, visitor: &mut dyn MappingVisitor, var: usize) -> JResult<()> {
		let v = &self.vars[var];
		if visitor.visit_method_var(v.lvt_row_index, v.lv_index, v.start_op_idx, v.end_op_idx, v.e.src_name.as_ref())? {
			self.accept_element(visitor, MappedElementKind::MethodVar, var, None)?;
		}
		Ok(())
	}
}

impl MappingVisitor for MemoryMappingTree {
	/// `reset()`
	fn reset(&mut self) {
		self.in_visit_pass = false;
		self.src_ns_map = -1;
		self.dst_name_map = None;
		self.current_entry = None;
		self.current_class = None;
		self.current_method = None;
		self.pending_classes = None;
		self.pending_members = None;
	}

	/// `visitNamespaces(String srcNamespace, List<String> dstNamespaces)`
	fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
		self.in_visit_pass = true;
		self.src_ns_map = -1;
		let mut dst_name_map = vec![0i32; dst_namespaces.len()];
		if let Some(tree_src) = self.src_namespace.clone() {
			if *src_namespace != tree_src {
				self.src_ns_map = index_of(&self.dst_namespaces, src_namespace);
				if self.src_ns_map < 0 {
					self.reset();
					iae("can't merge with disassociated src namespace");
				}
			}
			let mut new_dst_namespaces = 0;
			for (i, dst_ns) in dst_namespaces.iter().enumerate() {
				let idx = if *dst_ns == tree_src {
					-1
				} else {
					if dst_ns == src_namespace {
						self.reset();
						iae(format!(
							"namespace \"{}\" is present on both source and destination side simultaneously",
							src_namespace
						));
					}
					let mut idx = index_of(&self.dst_namespaces, dst_ns);
					if idx < 0 {
						if new_dst_namespaces == 0 {
							// new ArrayList(this.dstNamespaces)
							self.dst_namespaces = JList::from(self.dst_namespaces.to_vec());
						}
						idx = self.dst_namespaces.len() as i32;
						self.dst_namespaces.add(dst_ns.clone());
						new_dst_namespaces += 1;
					}
					idx
				};
				dst_name_map[i] = idx;
			}
			self.dst_name_map = Some(dst_name_map);
			if new_dst_namespaces > 0 {
				let new_size = self.dst_namespaces.len();
				self.resize_dst_names(new_size);
			}
			return Ok(());
		}
		self.src_namespace = Some(src_namespace.clone());
		self.dst_namespaces = JList::from(dst_namespaces.to_vec());
		for (i, dst_ns) in dst_namespaces.iter().enumerate() {
			if dst_ns == src_namespace {
				self.reset();
				iae(format!(
					"namespace \"{}\" is present on both source and destination side simultaneously",
					src_namespace
				));
			}
			dst_name_map[i] = i as i32;
		}
		self.dst_name_map = Some(dst_name_map);
		Ok(())
	}

	/// `visitMetadata(String key, @Nullable String value)`
	fn visit_metadata(&mut self, key: &JStr, value: Option<&JStr>) -> JResult<()> {
		self.metadata.push(MetadataEntry { key: key.clone(), value: value.cloned() });
		Ok(())
	}

	/// `visitClass(String srcName)`
	fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
		self.current_method = None;
		let cls = match self.get_class_ns(src_name, self.src_ns_map) {
			Some(cls) => cls,
			None if self.src_ns_map >= 0 => self.queue_pending_class(src_name),
			None => {
				let cls = self.new_class(Some(src_name.clone()));
				self.classes_by_src_name.insert(src_name.clone(), cls);
				cls
			}
		};
		self.current_class = Some(cls);
		self.current_entry = Some((MappedElementKind::Class, cls));
		Ok(true)
	}

	/// `visitField(String srcName, @Nullable String srcDesc)`
	fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		let Some(current_class) = self.current_class else {
			uoe("Tried to visit field before owning class");
		};
		self.current_method = None;
		let field = match self.get_member_ns(true, current_class, src_name, src_desc, self.src_ns_map) {
			None if self.src_ns_map >= 0 => self.queue_pending_member(src_name, src_desc, true),
			None => {
				let f = self.new_member(true, current_class, Some(src_name.clone()), src_desc.cloned());
				self.add_member_internal(true, current_class, f)
			}
			Some(field) => {
				if src_desc.is_some() && self.fields[field].src_desc.is_none() {
					if self.src_ns_map >= 0 {
						let name = self.fields[field].e.src_name_checked().clone();
						let pending = self.queue_pending_member(src_name, src_desc, true);
						self.fields[pending].e.set_src_name(Some(name));
					} else {
						self.set_src_desc_internal(true, field, src_desc.cloned());
					}
				}
				field
			}
		};
		self.current_entry = Some((MappedElementKind::Field, field));
		Ok(true)
	}

	/// `visitMethod(String srcName, @Nullable String srcDesc)`
	fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		let Some(current_class) = self.current_class else {
			uoe("Tried to visit method before owning class");
		};
		let method = match self.get_member_ns(false, current_class, src_name, src_desc, self.src_ns_map) {
			None if self.src_ns_map >= 0 => self.queue_pending_member(src_name, src_desc, false),
			None => {
				let m = self.new_member(false, current_class, Some(src_name.clone()), src_desc.cloned());
				self.add_member_internal(false, current_class, m)
			}
			Some(method) => {
				if is_valid_descriptor(src_desc, true) && !is_valid_descriptor(self.methods[method].src_desc.as_ref(), true) {
					if self.src_ns_map >= 0 {
						let name = self.methods[method].e.src_name_checked().clone();
						let pending = self.queue_pending_member(src_name, src_desc, false);
						self.methods[pending].e.set_src_name(Some(name));
					} else {
						self.set_src_desc_internal(false, method, src_desc.cloned());
					}
				}
				method
			}
		};
		self.current_method = Some(method);
		self.current_entry = Some((MappedElementKind::Method, method));
		Ok(true)
	}

	/// `visitMethodArg(int argPosition, int lvIndex, @Nullable String srcName)`
	fn visit_method_arg(&mut self, arg_position: i32, lv_index: i32, src_name: Option<&JStr>) -> JResult<bool> {
		let Some(current_method) = self.current_method else {
			uoe("Tried to visit method argument before owning method");
		};
		let arg = match self.get_arg(current_method, arg_position, lv_index, src_name) {
			None => {
				let a = self.new_arg(current_method, arg_position, lv_index, src_name.cloned());
				self.add_arg_internal(current_method, a)
			}
			Some(arg) => {
				let a = &mut self.args[arg];
				if arg_position >= 0 && a.arg_position < 0 {
					a.arg_position = arg_position;
				}
				if lv_index >= 0 && a.lv_index < 0 {
					a.lv_index = lv_index;
				}
				if let Some(src_name) = src_name {
					a.e.set_src_name(Some(src_name.clone()));
				}
				arg
			}
		};
		self.current_entry = Some((MappedElementKind::MethodArg, arg));
		Ok(true)
	}

	/// `visitMethodVar(int lvtRowIndex, int lvIndex, int startOpIdx, int endOpIdx, @Nullable String srcName)`
	fn visit_method_var(
		&mut self,
		lvt_row_index: i32,
		lv_index: i32,
		start_op_idx: i32,
		end_op_idx: i32,
		src_name: Option<&JStr>,
	) -> JResult<bool> {
		let Some(current_method) = self.current_method else {
			uoe("Tried to visit method variable before owning method");
		};
		let var = match self.get_var(current_method, lvt_row_index, lv_index, start_op_idx, end_op_idx, src_name) {
			None => {
				let v = self.new_var(current_method, lvt_row_index, lv_index, start_op_idx, end_op_idx, src_name.cloned());
				self.add_var_internal(current_method, v)
			}
			Some(var) => {
				let v = &mut self.vars[var];
				if lvt_row_index >= 0 && v.lvt_row_index < 0 {
					v.lvt_row_index = lvt_row_index;
				}
				if lv_index >= 0 && start_op_idx >= 0 && (v.lv_index < 0 || v.start_op_idx < 0) {
					v.lv_index = lv_index;
					v.start_op_idx = start_op_idx;
					v.end_op_idx = end_op_idx;
				}
				if let Some(src_name) = src_name {
					v.e.set_src_name(Some(src_name.clone()));
				}
				var
			}
		};
		self.current_entry = Some((MappedElementKind::MethodVar, var));
		Ok(true)
	}

	/// `visitEnd()` (`hierarchyInfo` is always null here).
	fn visit_end(&mut self) -> JResult<bool> {
		if let Some(pending_classes) = self.pending_classes.as_ref() {
			// HashMap<String, ClassEntry> iteration order
			let pending: Vec<usize> = pending_classes.values().copied().collect();
			for cls in pending {
				self.add_pending_class(cls);
			}
			self.pending_classes = None;
		}
		if let Some(pending_members) = self.pending_members.as_ref() {
			let pending: Vec<(bool, usize)> = pending_members.values().copied().collect();
			for (is_field, member) in pending {
				self.add_pending_member(is_field, member);
			}
			self.pending_members = None;
		}
		self.reset();
		Ok(true)
	}

	/// `visitDstName(MappedElementKind targetKind, int namespace, String name)`
	fn visit_dst_name(&mut self, _target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()> {
		// namespace = dstNameMap[namespace] (JDK helpful NPE text when no visitNamespaces yet)
		let Some(map) = self.dst_name_map.as_ref() else {
			throw(JavaThrowable::new(
				&NULL_POINTER_EXCEPTION,
				"Cannot load from int array because \"this.dstNameMap\" is null",
			))
		};
		if namespace < 0 || namespace as usize >= map.len() {
			aioobe(namespace, map.len());
		}
		let namespace = map[namespace as usize];
		let Some((kind, id)) = self.current_entry else {
			uoe("Tried to visit mapped name before owner");
		};
		if namespace < 0 {
			let e = self.entry(kind, id);
			if e.src_name.as_ref() == Some(name) {
				return Ok(());
			}
			match kind {
				MappedElementKind::Class | MappedElementKind::Field | MappedElementKind::Method => {
					if e.src_name.is_none() {
						self.entry_mut(kind, id).set_src_name(Some(name.clone()));
						return Ok(());
					}
					uoe(format!("can't change src name for {}", kind.name()));
				}
				MappedElementKind::MethodArg | MappedElementKind::MethodVar => {
					self.entry_mut(kind, id).set_src_name(Some(name.clone()));
					return Ok(());
				}
			}
		}
		self.entry_mut(kind, id).set_dst_name_internal(Some(name.clone()), namespace);
		Ok(())
	}

	/// `visitComment(MappedElementKind targetKind, String comment)`
	fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
		let entry = match target_kind {
			MappedElementKind::Class => self.current_class.map(|c| (MappedElementKind::Class, c)),
			MappedElementKind::Method => self.current_method.map(|m| (MappedElementKind::Method, m)),
			_ => self.current_entry,
		};
		let Some((kind, id)) = entry else {
			uoe("Tried to visit comment before owning target");
		};
		self.entry_mut(kind, id).comment = Some(comment.clone());
		Ok(())
	}
}

impl MemoryMappingTreeEntries for MemoryMappingTree {
	fn class_ids(&self) -> Vec<usize> {
		self.classes_by_src_name.values().copied().collect()
	}

	fn class_id_by_src_name(&self, src_name: &JStr) -> Option<usize> {
		self.classes_by_src_name.get(src_name).copied()
	}

	fn class_field_ids(&self, cls: usize) -> Vec<usize> {
		self.classes[cls].fields.as_ref().map_or_else(Vec::new, |m| m.values().copied().collect())
	}

	fn class_method_ids(&self, cls: usize) -> Vec<usize> {
		self.classes[cls].methods.as_ref().map_or_else(Vec::new, |m| m.values().copied().collect())
	}

	fn class_get_field(&self, cls: usize, src_name: &JStr, src_desc: Option<&JStr>) -> Option<usize> {
		self.get_member(true, cls, src_name, src_desc)
	}

	fn class_get_method(&self, cls: usize, src_name: &JStr, src_desc: Option<&JStr>) -> Option<usize> {
		self.get_member(false, cls, src_name, src_desc)
	}

	fn member_owner(&self, kind: MappedElementKind, id: usize) -> usize {
		self.member(kind == MappedElementKind::Field, id).owner
	}

	fn member_src_desc(&self, kind: MappedElementKind, id: usize) -> Option<&JStr> {
		self.member(kind == MappedElementKind::Field, id).src_desc.as_ref()
	}

	fn method_arg_ids(&self, mth: usize) -> Vec<usize> {
		self.methods[mth].args.clone().unwrap_or_default()
	}

	fn method_var_ids(&self, mth: usize) -> Vec<usize> {
		self.methods[mth].vars.clone().unwrap_or_default()
	}

	fn arg_var_method(&self, kind: MappedElementKind, id: usize) -> usize {
		if kind == MappedElementKind::MethodArg {
			self.args[id].method
		} else {
			self.vars[id].method
		}
	}

	fn entry_src_name(&self, kind: MappedElementKind, id: usize) -> Option<&JStr> {
		self.entry(kind, id).src_name.as_ref()
	}

	fn entry_dst_names(&self, kind: MappedElementKind, id: usize) -> &[Option<JStr>] {
		&self.entry(kind, id).dst_names
	}

	fn entry_comment(&self, kind: MappedElementKind, id: usize) -> Option<&JStr> {
		self.entry(kind, id).comment.as_ref()
	}

	fn arg_position(&self, id: usize) -> i32 {
		self.args[id].arg_position
	}

	fn arg_lv_index(&self, id: usize) -> i32 {
		self.args[id].lv_index
	}

	fn var_lvt_row_index(&self, id: usize) -> i32 {
		self.vars[id].lvt_row_index
	}

	fn var_lv_index(&self, id: usize) -> i32 {
		self.vars[id].lv_index
	}

	fn var_start_op_idx(&self, id: usize) -> i32 {
		self.vars[id].start_op_idx
	}

	fn var_end_op_idx(&self, id: usize) -> i32 {
		self.vars[id].end_op_idx
	}
}

#[cfg(test)]
mod tests {
	//! `testdata/memory_mapping_tree/expected.txt` is the output of
	//! `testdata/memory_mapping_tree/MmtTest.java` run against mapping-io-0.8.0.jar
	//! (`java -cp mapping-io-0.8.0.jar MmtTest.java ops.txt`): `ops.txt` drives a
	//! `MemoryMappingTree` through its visitor side (guards before namespaces, member desc merging,
	//! arg/var matching, out-of-range namespaces, merging from a destination namespace through
	//! pending classes/members, namespace errors) and the namespace setters, and each `dump` replays
	//! the tree with `accept` into a recorder with the listed `MappingFlag`s. The same script is
	//! interpreted here.
	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::util::{EnumSet, JavaEnum};
	use jadx_java::java::{JList, JResult, JStr};

	use super::MemoryMappingTree;
	use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
	use crate::ext::mapping_io::mapping_flag::MappingFlag;
	use crate::ext::mapping_io::mapping_visitor::MappingVisitor;

	fn opt(s: Option<&JStr>) -> String {
		s.map_or_else(|| "null".to_string(), |s| s.to_string())
	}

	fn list(l: &[JStr]) -> String {
		let items: Vec<String> = l.iter().map(|s| s.to_string()).collect();
		format!("[{}]", items.join(", "))
	}

	/// `MmtTest.n`: `-` stands for null.
	fn n(s: &str) -> Option<JStr> {
		if s == "-" { None } else { Some(JStr::from(s)) }
	}

	fn kind(name: &str) -> MappedElementKind {
		*MappedElementKind::VALUES.iter().find(|k| k.name() == name).expect(name)
	}

	fn int(s: &str) -> i32 {
		s.parse().unwrap()
	}

	/// `MmtTest.Rec`
	struct Rec<'o> {
		flags: EnumSet<MappingFlag>,
		out: &'o mut Vec<String>,
	}

	impl Rec<'_> {
		fn p(&mut self, s: String) {
			self.out.push(format!("  {}", s));
		}
	}

	impl MappingVisitor for Rec<'_> {
		fn get_flags(&self) -> EnumSet<MappingFlag> {
			self.flags.clone()
		}
		fn visit_namespaces(&mut self, s: &JStr, d: &[JStr]) -> JResult<()> {
			self.p(format!("visitNamespaces {} {}", s, list(d)));
			Ok(())
		}
		fn visit_metadata(&mut self, k: &JStr, v: Option<&JStr>) -> JResult<()> {
			self.p(format!("visitMetadata {} {}", k, opt(v)));
			Ok(())
		}
		fn visit_class(&mut self, name: &JStr) -> JResult<bool> {
			self.p(format!("visitClass {}", name));
			Ok(true)
		}
		fn visit_field(&mut self, name: &JStr, d: Option<&JStr>) -> JResult<bool> {
			self.p(format!("visitField {} {}", name, opt(d)));
			Ok(true)
		}
		fn visit_method(&mut self, name: &JStr, d: Option<&JStr>) -> JResult<bool> {
			self.p(format!("visitMethod {} {}", name, opt(d)));
			Ok(true)
		}
		fn visit_method_arg(&mut self, a: i32, l: i32, name: Option<&JStr>) -> JResult<bool> {
			self.p(format!("visitMethodArg {} {} {}", a, l, opt(name)));
			Ok(true)
		}
		fn visit_method_var(&mut self, r: i32, l: i32, s: i32, e: i32, name: Option<&JStr>) -> JResult<bool> {
			self.p(format!("visitMethodVar {} {} {} {} {}", r, l, s, e, opt(name)));
			Ok(true)
		}
		fn visit_dst_name(&mut self, k: MappedElementKind, ns: i32, name: &JStr) -> JResult<()> {
			self.p(format!("visitDstName {} {} {}", k.name(), ns, name));
			Ok(())
		}
		fn visit_dst_desc(&mut self, k: MappedElementKind, ns: i32, d: &JStr) -> JResult<()> {
			self.p(format!("visitDstDesc {} {} {}", k.name(), ns, d));
			Ok(())
		}
		fn visit_comment(&mut self, k: MappedElementKind, c: &JStr) -> JResult<()> {
			self.p(format!("visitComment {} {}", k.name(), c));
			Ok(())
		}
	}

	/// One script line (`MmtTest.main`'s switch); `Some(result)` is printed after ` -> `.
	fn op(t: &mut MemoryMappingTree, line: &str, a: &[&str]) -> JResult<Option<String>> {
		let b = |v: JResult<bool>| v.map(|v| Some(v.to_string()));
		match a[0] {
			"header" => b(t.visit_header()),
			"content" => b(t.visit_content()),
			"end" => b(t.visit_end()),
			"reset" => {
				t.reset();
				Ok(None)
			}
			"ns" => {
				let dst: Vec<JStr> = a[2..].iter().map(|s| JStr::from(*s)).collect();
				t.visit_namespaces(&JStr::from(a[1]), &dst).map(|_| None)
			}
			"meta" => t.visit_metadata(&JStr::from(a[1]), n(a[2]).as_ref()).map(|_| None),
			"cls" => b(t.visit_class(&JStr::from(a[1]))),
			"field" => b(t.visit_field(&JStr::from(a[1]), n(a[2]).as_ref())),
			"method" => b(t.visit_method(&JStr::from(a[1]), n(a[2]).as_ref())),
			"arg" => b(t.visit_method_arg(int(a[1]), int(a[2]), n(a[3]).as_ref())),
			"var" => b(t.visit_method_var(int(a[1]), int(a[2]), int(a[3]), int(a[4]), n(a[5]).as_ref())),
			"dst" => t.visit_dst_name(kind(a[1]), int(a[2]), &JStr::from(a[3])).map(|_| None),
			"comment" => {
				let text = &line[a[0].len() + a[1].len() + 2..];
				t.visit_comment(kind(a[1]), &JStr::from(text)).map(|_| None)
			}
			"setsrc" => Ok(Some(opt(t.set_src_namespace(JStr::from(a[1])).as_ref()))),
			"setdst" => {
				let ns: Vec<JStr> = a[1..].iter().map(|s| JStr::from(*s)).collect();
				Ok(Some(list(&t.set_dst_namespaces(JList::from(ns)))))
			}
			_ => panic!("unknown op {}", line),
		}
	}

	fn run(script: &str) -> Vec<String> {
		let mut out = Vec::new();
		let mut t = MemoryMappingTree::new();
		for line in script.lines() {
			if line.is_empty() || line.starts_with('#') {
				continue;
			}
			let a: Vec<&str> = line.split(' ').collect();
			match a[0] {
				"new" => {
					t = MemoryMappingTree::new();
					out.push(line.to_string());
				}
				"dump" => {
					let mut flags = EnumSet::none_of();
					for f in &a[1..] {
						flags.add(*MappingFlag::VALUES.iter().find(|v| v.name() == *f).expect(f));
					}
					out.push(line.to_string());
					let mut rec = Rec { flags, out: &mut out };
					t.accept_mapping_visitor(&mut rec).expect("accept");
				}
				_ => {
					let res = match java_try(|| op(&mut t, line, &a)) {
						Ok(res) => res,
						Err(e) => Some(format!("!{}", e)),
					};
					out.push(match res {
						None => line.to_string(),
						Some(res) => format!("{} -> {}", line, res),
					});
				}
			}
		}
		out
	}

	#[test]
	fn matches_mapping_io_0_8_0() {
		let actual = run(include_str!("testdata/memory_mapping_tree/ops.txt"));
		let expected: Vec<&str> = include_str!("testdata/memory_mapping_tree/expected.txt").lines().collect();
		assert_eq!(actual.join("\n"), expected.join("\n"));
	}

	#[test]
	fn fresh_tree_defaults() {
		let t = MemoryMappingTree::new();
		assert!(t.get_src_namespace().is_none());
		assert!(t.get_dst_namespaces().is_empty());
		assert!(t.get_flags().is_empty());
	}

	#[test]
	fn arena_ids_stay_stable_in_input_order() {
		use crate::ext::mapping_io::tree::mapping_tree_view::MemoryMappingTreeEntries;
		let mut t = MemoryMappingTree::new();
		t.visit_namespaces(&JStr::from("a"), &[JStr::from("b")]).unwrap();
		for name in ["Z", "A", "M", "A"] {
			t.visit_class(&JStr::from(name)).unwrap();
		}
		t.visit_end().unwrap();
		let names: Vec<String> =
			t.class_ids().into_iter().map(|id| opt(t.entry_src_name(MappedElementKind::Class, id))).collect();
		assert_eq!(names, ["Z", "A", "M"]);
		assert_eq!(t.class_id_by_src_name(&JStr::from("M")), Some(2));
	}
}
