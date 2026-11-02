// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/tree/MappingTreeView.java
//! `public interface MappingTreeView` and its nested element interfaces (`ElementMappingView`,
//! `ClassMappingView`, `MemberMappingView`, `FieldMappingView`, `MethodMappingView`,
//! `MethodArgMappingView`, `MethodVarMappingView`), as handles (PORTING.md resolved question 19n).
//!
//! The only implementor jadx ever sees is `MemoryMappingTree` (`LoadMappingsPass` publishes its
//! `VisitableMappingTree t = new MemoryMappingTree()` as the plugin's `MappingTreeView`), so the
//! tree view is a newtype over `Shared<MemoryMappingTree>` (Clone = reference copy, `ptr_eq` =
//! Java `==`) and every element view is a (tree, stable entry id) pair whose `PartialEq` is entry
//! identity (Java `==` on the `MemoryMappingTree.*Entry` objects).
//!
//! Abstract methods are answered by `MemoryMappingTree` through [`MemoryMappingTreeEntries`]
//! (entry storage and `ClassEntry.getMember` live there, since the visitor side uses them too);
//! the interface `default` bodies (`getName`, `getDesc`, `getDstDesc`, the namespace-indexed
//! lookups, `mapClassName`, `mapDesc`, ...) are ported here from the 0.8.0 jar (`javap -c -p`).
//!
//! Overloads are named by OwnershipGen's rule (`getClass(String)` → `get_class_string`,
//! `getField(String, String)` → `get_field_string_string`, ...). Java `@Nullable String` →
//! `Option<JStr>`. Arg/var source names are nullable in 0.8.0 (`Entry.missingSrcNameAllowed` for
//! levels above METHOD), so `MethodArgMappingView` / `MethodVarMappingView::get_src_name` return
//! `Option<JStr>`; class/field/method source names are never null once an entry is in the tree
//! (a pending entry throws `UnsupportedOperationException`, as `Entry.assertSrcNamePresent`).
//!
//! Not ported (unreached by jadx): `getMetadata`, `MethodMappingView.getArg` / `getVar`.

use jadx_java::java::exceptions::{
	throw, ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION, ILLEGAL_ARGUMENT_EXCEPTION, INDEX_OUT_OF_BOUNDS_EXCEPTION,
	UNSUPPORTED_OPERATION_EXCEPTION,
};
use jadx_java::java::{JList, JResult, JStr, JStrBuilder, JavaThrowable};
use jadx_java::shared::Shared;

use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::tree::memory_mapping_tree::MemoryMappingTree;
use crate::ext::mapping_io::tree::visit_order::VisitOrder;

/// `MappingTreeView.SRC_NAMESPACE_ID`
pub const SRC_NAMESPACE_ID: i32 = -1;
/// `MappingTreeView.MIN_NAMESPACE_ID`
pub const MIN_NAMESPACE_ID: i32 = -1;
/// `MappingTreeView.NULL_NAMESPACE_ID`
pub const NULL_NAMESPACE_ID: i32 = -2;

/// Entry-level read access the views need from `MemoryMappingTree` (implemented in
/// `tree/memory_mapping_tree.rs`). Entry ids are stable arena indices, one id space per
/// `MappedElementKind` (class, field, method, arg, var); an id keeps naming the same Java entry
/// object for the tree's lifetime (merges keep the surviving entry's id).
pub(crate) trait MemoryMappingTreeEntries {
	/// `classesBySrcName.values()` — input order (LinkedHashMap).
	fn class_ids(&self) -> Vec<usize>;
	/// `classesBySrcName.get(srcName)` (`MemoryMappingTree.getClass(String)`).
	fn class_id_by_src_name(&self, src_name: &JStr) -> Option<usize>;
	/// `ClassEntry.getFields()` — LinkedHashMap value order; empty when `fields == null`.
	fn class_field_ids(&self, cls: usize) -> Vec<usize>;
	/// `ClassEntry.getMethods()` — LinkedHashMap value order; empty when `methods == null`.
	fn class_method_ids(&self, cls: usize) -> Vec<usize>;
	/// `ClassEntry.getField(srcName, srcDesc)` (`getMember` with the field flags).
	fn class_get_field(&self, cls: usize, src_name: &JStr, src_desc: Option<&JStr>) -> Option<usize>;
	/// `ClassEntry.getMethod(srcName, srcDesc)` (`getMember` with the method flags).
	fn class_get_method(&self, cls: usize, src_name: &JStr, src_desc: Option<&JStr>) -> Option<usize>;
	/// `MemberEntry.owner` (class id) of a `Field` / `Method` entry.
	fn member_owner(&self, kind: MappedElementKind, id: usize) -> usize;
	/// `MemberEntry.srcDesc` of a `Field` / `Method` entry.
	fn member_src_desc(&self, kind: MappedElementKind, id: usize) -> Option<&JStr>;
	/// `MethodEntry.getArgs()` — insertion order; empty when `args == null`.
	fn method_arg_ids(&self, mth: usize) -> Vec<usize>;
	/// `MethodEntry.getVars()` — insertion order; empty when `vars == null`.
	fn method_var_ids(&self, mth: usize) -> Vec<usize>;
	/// `MethodArgEntry.method` / `MethodVarEntry.method` (method id) of a `MethodArg` / `MethodVar` entry.
	fn arg_var_method(&self, kind: MappedElementKind, id: usize) -> usize;
	/// `Entry.srcName` without the pending-entry check (`getSrcNameUnchecked`).
	fn entry_src_name(&self, kind: MappedElementKind, id: usize) -> Option<&JStr>;
	/// `Entry.dstNames` (the array as stored: its length is what `getDstName` bounds-checks against).
	fn entry_dst_names(&self, kind: MappedElementKind, id: usize) -> &[Option<JStr>];
	/// `Entry.comment`.
	fn entry_comment(&self, kind: MappedElementKind, id: usize) -> Option<&JStr>;
	/// `MethodArgEntry.argPosition`.
	fn arg_position(&self, id: usize) -> i32;
	/// `MethodArgEntry.lvIndex`.
	fn arg_lv_index(&self, id: usize) -> i32;
	/// `MethodVarEntry.lvtRowIndex`.
	fn var_lvt_row_index(&self, id: usize) -> i32;
	/// `MethodVarEntry.lvIndex`.
	fn var_lv_index(&self, id: usize) -> i32;
	/// `MethodVarEntry.startOpIdx`.
	fn var_start_op_idx(&self, id: usize) -> i32;
	/// `MethodVarEntry.endOpIdx`.
	fn var_end_op_idx(&self, id: usize) -> i32;
}

/// `net.fabricmc.mappingio.tree.MappingTreeView` (see module docs).
#[derive(Clone)]
pub struct MappingTreeView(Shared<MemoryMappingTree>);

impl MappingTreeView {
	/// The upcast at `return mappingTree;` (a `MemoryMappingTree` published as a view).
	pub fn new(tree: MemoryMappingTree) -> MappingTreeView {
		MappingTreeView(Shared::new(tree))
	}

	/// Java `==` between two tree references.
	pub fn ptr_eq(&self, other: &MappingTreeView) -> bool {
		self.0.ptr_eq(&other.0)
	}

	/// `@Nullable String getSrcNamespace()`
	pub fn get_src_namespace(&self) -> Option<JStr> {
		self.0.get_ref().get_src_namespace().cloned()
	}

	/// `List<String> getDstNamespaces()` (never null for `MemoryMappingTree` in 0.8.0).
	pub fn get_dst_namespaces(&self) -> JList<JStr> {
		self.0.get_ref().get_dst_namespaces().clone()
	}

	/// `default int getMaxNamespaceId()` = `getDstNamespaces().size()`.
	pub fn get_max_namespace_id(&self) -> i32 {
		self.0.get_ref().get_dst_namespaces().len() as i32
	}

	/// `default int getMinNamespaceId()` = `MIN_NAMESPACE_ID`.
	pub fn get_min_namespace_id(&self) -> i32 {
		MIN_NAMESPACE_ID
	}

	/// `default int getNamespaceId(String namespace)`
	pub fn get_namespace_id(&self, namespace: &JStr) -> i32 {
		let tree = self.0.get_ref();
		// namespace.equals(getSrcNamespace())
		if tree.get_src_namespace() == Some(namespace) {
			return SRC_NAMESPACE_ID;
		}
		match tree.get_dst_namespaces().iter().position(|ns| ns == namespace) {
			Some(ret) => ret as i32,
			None => NULL_NAMESPACE_ID,
		}
	}

	/// `default String getNamespaceName(int id)`: `id < 0 ? getSrcNamespace() : getDstNamespaces().get(id)`.
	///
	/// JAVA: an out-of-range `id` throws the dst-namespace list's own `IndexOutOfBoundsException`,
	/// whose text depends on the list class the reader handed to `visitNamespaces`
	/// (`SingletonList`: "Index: 1, Size: 1"); this always uses the `ArrayList` /
	/// `Objects.checkIndex` text.
	pub fn get_namespace_name(&self, id: i32) -> Option<JStr> {
		if id < 0 {
			return self.get_src_namespace();
		}
		let tree = self.0.get_ref();
		let dst = tree.get_dst_namespaces();
		match dst.get(id as usize) {
			Some(ns) => Some(ns.clone()),
			None => throw(JavaThrowable::new(
				&INDEX_OUT_OF_BOUNDS_EXCEPTION,
				format!("Index {} out of bounds for length {}", id, dst.len()),
			)),
		}
	}

	/// `Collection<? extends ClassMappingView> getClasses()` — input order.
	pub fn get_classes(&self) -> Vec<ClassMappingView> {
		let ids = self.0.get_ref().class_ids();
		ids.into_iter().map(|id| ClassMappingView { tree: self.clone(), id }).collect()
	}

	/// `@Nullable ClassMappingView getClass(String srcName)`
	pub fn get_class_string(&self, src_name: &JStr) -> Option<ClassMappingView> {
		let id = self.0.get_ref().class_id_by_src_name(src_name)?;
		Some(ClassMappingView { tree: self.clone(), id })
	}

	/// `default @Nullable ClassMappingView getClass(String name, int namespace)`
	/// (`MemoryMappingTree` overrides it only for `indexByDstNames`, which `new()` leaves off).
	pub fn get_class_string_int(&self, name: &JStr, namespace: i32) -> Option<ClassMappingView> {
		if namespace < 0 {
			return self.get_class_string(name);
		}
		self.get_classes().into_iter().find(|cls| cls.get_dst_name(namespace).as_ref() == Some(name))
	}

	/// `default @Nullable FieldMappingView getField(String srcClsName, String srcName, @Nullable String srcDesc)`
	pub fn get_field_string_string_string(
		&self,
		src_cls_name: &JStr,
		src_name: &JStr,
		src_desc: Option<&JStr>,
	) -> Option<FieldMappingView> {
		let owner = self.get_class_string(src_cls_name)?;
		owner.get_field_string_string(src_name, src_desc)
	}

	/// `default @Nullable FieldMappingView getField(String clsName, String name, @Nullable String desc, int namespace)`
	pub fn get_field_string_string_string_int(
		&self,
		cls_name: &JStr,
		name: &JStr,
		desc: Option<&JStr>,
		namespace: i32,
	) -> Option<FieldMappingView> {
		let owner = self.get_class_string_int(cls_name, namespace)?;
		owner.get_field_string_string_int(name, desc, namespace)
	}

	/// `default @Nullable MethodMappingView getMethod(String srcClsName, String srcName, @Nullable String srcDesc)`
	pub fn get_method_string_string_string(
		&self,
		src_cls_name: &JStr,
		src_name: &JStr,
		src_desc: Option<&JStr>,
	) -> Option<MethodMappingView> {
		let owner = self.get_class_string(src_cls_name)?;
		owner.get_method_string_string(src_name, src_desc)
	}

	/// `default @Nullable MethodMappingView getMethod(String clsName, String name, @Nullable String desc, int namespace)`
	pub fn get_method_string_string_string_int(
		&self,
		cls_name: &JStr,
		name: &JStr,
		desc: Option<&JStr>,
		namespace: i32,
	) -> Option<MethodMappingView> {
		let owner = self.get_class_string_int(cls_name, namespace)?;
		owner.get_method_string_string_int(name, desc, namespace)
	}

	/// `default void accept(MappingVisitor visitor) throws IOException` = input order.
	pub fn accept_mapping_visitor(&self, visitor: &mut dyn MappingVisitor) -> JResult<()> {
		self.0.get_ref().accept_mapping_visitor(visitor)
	}

	/// `void accept(MappingVisitor visitor, VisitOrder order) throws IOException`
	pub fn accept_mapping_visitor_visit_order(&self, visitor: &mut dyn MappingVisitor, order: &VisitOrder) -> JResult<()> {
		self.0.get_ref().accept_mapping_visitor_visit_order(visitor, order)
	}

	/// `default String mapClassName(String name, int namespace)` = `mapClassName(name, SRC_NAMESPACE_ID, namespace)`.
	pub fn map_class_name_string_int(&self, name: &JStr, namespace: i32) -> JStr {
		self.map_class_name_string_int_int(name, SRC_NAMESPACE_ID, namespace)
	}

	/// `default String mapClassName(String name, int srcNamespace, int dstNamespace)`
	/// (the `assert name.indexOf('.') < 0` is a JVM assertion, disabled by default).
	pub fn map_class_name_string_int_int(&self, name: &JStr, src_namespace: i32, dst_namespace: i32) -> JStr {
		if src_namespace != dst_namespace {
			if let Some(cls) = self.get_class_string_int(name, src_namespace) {
				if let Some(ret) = cls.get_name_int(dst_namespace) {
					return ret;
				}
			}
		}
		name.clone()
	}

	/// `default String mapDesc(CharSequence desc, int namespace)`
	pub fn map_desc_char_sequence_int(&self, desc: &JStr, namespace: i32) -> JStr {
		self.map_desc_char_sequence_int_int_int_int(desc, 0, desc.len_utf16() as i32, SRC_NAMESPACE_ID, namespace)
	}

	/// `default String mapDesc(CharSequence desc, int srcNamespace, int dstNamespace)`
	pub fn map_desc_char_sequence_int_int(&self, desc: &JStr, src_namespace: i32, dst_namespace: i32) -> JStr {
		self.map_desc_char_sequence_int_int_int_int(desc, 0, desc.len_utf16() as i32, src_namespace, dst_namespace)
	}

	/// `default String mapDesc(CharSequence desc, int start, int end, int namespace)`
	pub fn map_desc_char_sequence_int_int_int(&self, desc: &JStr, start: i32, end: i32, namespace: i32) -> JStr {
		self.map_desc_char_sequence_int_int_int_int(desc, start, end, SRC_NAMESPACE_ID, namespace)
	}

	/// `default String mapDesc(CharSequence desc, int start, int end, int srcNamespace, int dstNamespace)`
	pub fn map_desc_char_sequence_int_int_int_int(
		&self,
		desc: &JStr,
		start: i32,
		end: i32,
		src_namespace: i32,
		dst_namespace: i32,
	) -> JStr {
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
					throw(JavaThrowable::new(
						&ILLEGAL_ARGUMENT_EXCEPTION,
						format!("invalid descriptor: {}", desc.substring(start, end)),
					));
				}
				let cls = desc.substring(offset, id_end);
				let mapped_cls = self.map_class_name_string_int_int(&cls, src_namespace, dst_namespace);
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
}

/// `Entry.getDstName(int namespace)`: `return dstNames[namespace];`
fn dst_name(tree: &MappingTreeView, kind: MappedElementKind, id: usize, namespace: i32) -> Option<JStr> {
	let t = tree.0.get_ref();
	let names = t.entry_dst_names(kind, id);
	if namespace < 0 || namespace as usize >= names.len() {
		throw(JavaThrowable::new(
			&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION,
			format!("Index {} out of bounds for length {}", namespace, names.len()),
		));
	}
	names[namespace as usize].clone()
}

/// `Entry.getSrcName()` for class/field/method entries (`missingSrcNameAllowed == false`).
fn checked_src_name(tree: &MappingTreeView, kind: MappedElementKind, id: usize) -> JStr {
	match tree.0.get_ref().entry_src_name(kind, id) {
		Some(name) => name.clone(),
		// assertSrcNamePresent()
		None => throw(JavaThrowable::new(
			&UNSUPPORTED_OPERATION_EXCEPTION,
			"Attempted illegal interaction with a pending entry still missing its tree-side source name",
		)),
	}
}

/// Members shared by every element view (`ElementMappingView`).
macro_rules! element_view {
	($ty:ident, $kind:expr) => {
		impl $ty {
			/// `MappingTreeView getTree()`
			pub fn get_tree(&self) -> MappingTreeView {
				self.tree.clone()
			}

			/// `@Nullable String getDstName(int namespace)` (`ArrayIndexOutOfBoundsException` out of range).
			pub fn get_dst_name(&self, namespace: i32) -> Option<JStr> {
				dst_name(&self.tree, $kind, self.id, namespace)
			}

			/// `@Nullable String getComment()`
			pub fn get_comment(&self) -> Option<JStr> {
				self.tree.0.get_ref().entry_comment($kind, self.id).cloned()
			}

			/// `default @Nullable String getName(String namespace)`
			pub fn get_name_string(&self, namespace: &JStr) -> Option<JStr> {
				let ns_id = self.tree.get_namespace_id(namespace);
				if ns_id == NULL_NAMESPACE_ID {
					return None;
				}
				self.get_name_int(ns_id)
			}
		}

		/// Entry identity (Java `==`).
		impl PartialEq for $ty {
			fn eq(&self, other: &Self) -> bool {
				self.id == other.id && self.tree.ptr_eq(&other.tree)
			}
		}

		impl Eq for $ty {}

		impl std::fmt::Debug for $ty {
			fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
				f.debug_struct(stringify!($ty)).field("id", &self.id).finish()
			}
		}
	};
}

/// Members of the class, field and method views (non-null source name).
macro_rules! named_view {
	($ty:ident, $kind:expr) => {
		impl $ty {
			/// `String getSrcName()`
			pub fn get_src_name(&self) -> JStr {
				checked_src_name(&self.tree, $kind, self.id)
			}

			/// `default @Nullable String getName(int namespace)`
			pub fn get_name_int(&self, namespace: i32) -> Option<JStr> {
				if namespace < 0 {
					return Some(self.get_src_name());
				}
				self.get_dst_name(namespace)
			}
		}
	};
}

/// Members shared by field and method views (`MemberMappingView`).
macro_rules! member_view {
	($ty:ident, $kind:expr) => {
		impl $ty {
			/// `ClassMappingView getOwner()`
			pub fn get_owner(&self) -> ClassMappingView {
				let id = self.tree.0.get_ref().member_owner($kind, self.id);
				ClassMappingView { tree: self.tree.clone(), id }
			}

			/// `@Nullable String getSrcDesc()`
			pub fn get_src_desc(&self) -> Option<JStr> {
				self.tree.0.get_ref().member_src_desc($kind, self.id).cloned()
			}

			/// `default @Nullable String getDstDesc(int namespace)`
			pub fn get_dst_desc(&self, namespace: i32) -> Option<JStr> {
				let src_desc = self.get_src_desc()?;
				Some(self.tree.map_desc_char_sequence_int(&src_desc, namespace))
			}

			/// `default @Nullable String getDesc(int namespace)`
			pub fn get_desc_int(&self, namespace: i32) -> Option<JStr> {
				match self.get_src_desc() {
					Some(src_desc) if namespace >= 0 => Some(self.tree.map_desc_char_sequence_int(&src_desc, namespace)),
					src_desc => src_desc,
				}
			}

			/// `default @Nullable String getDesc(String namespace)`
			pub fn get_desc_string(&self, namespace: &JStr) -> Option<JStr> {
				let ns_id = self.tree.get_namespace_id(namespace);
				if ns_id == NULL_NAMESPACE_ID {
					return None;
				}
				self.get_desc_int(ns_id)
			}
		}
	};
}

/// Members shared by arg and var views (nullable source name, owning method).
macro_rules! local_view {
	($ty:ident, $kind:expr) => {
		impl $ty {
			/// `String getSrcName()` — null allowed for args/vars in 0.8.0.
			pub fn get_src_name(&self) -> Option<JStr> {
				self.tree.0.get_ref().entry_src_name($kind, self.id).cloned()
			}

			/// `default @Nullable String getName(int namespace)`
			pub fn get_name_int(&self, namespace: i32) -> Option<JStr> {
				if namespace < 0 {
					return self.get_src_name();
				}
				self.get_dst_name(namespace)
			}

			/// `MethodMappingView getMethod()`
			pub fn get_method(&self) -> MethodMappingView {
				let id = self.tree.0.get_ref().arg_var_method($kind, self.id);
				MethodMappingView { tree: self.tree.clone(), id }
			}
		}
	};
}

/// `MappingTreeView.ClassMappingView` (a `MemoryMappingTree.ClassEntry`).
#[derive(Clone)]
pub struct ClassMappingView {
	tree: MappingTreeView,
	id: usize,
}

element_view!(ClassMappingView, MappedElementKind::Class);
named_view!(ClassMappingView, MappedElementKind::Class);

impl ClassMappingView {
	/// `Collection<? extends FieldMappingView> getFields()`
	pub fn get_fields(&self) -> Vec<FieldMappingView> {
		let ids = self.tree.0.get_ref().class_field_ids(self.id);
		ids.into_iter().map(|id| FieldMappingView { tree: self.tree.clone(), id }).collect()
	}

	/// `Collection<? extends MethodMappingView> getMethods()`
	pub fn get_methods(&self) -> Vec<MethodMappingView> {
		let ids = self.tree.0.get_ref().class_method_ids(self.id);
		ids.into_iter().map(|id| MethodMappingView { tree: self.tree.clone(), id }).collect()
	}

	/// `@Nullable FieldMappingView getField(String srcName, @Nullable String srcDesc)`
	pub fn get_field_string_string(&self, name: &JStr, desc: Option<&JStr>) -> Option<FieldMappingView> {
		let id = self.tree.0.get_ref().class_get_field(self.id, name, desc)?;
		Some(FieldMappingView { tree: self.tree.clone(), id })
	}

	/// `@Nullable MethodMappingView getMethod(String srcName, @Nullable String srcDesc)`
	pub fn get_method_string_string(&self, name: &JStr, desc: Option<&JStr>) -> Option<MethodMappingView> {
		let id = self.tree.0.get_ref().class_get_method(self.id, name, desc)?;
		Some(MethodMappingView { tree: self.tree.clone(), id })
	}

	/// `default @Nullable FieldMappingView getField(String name, @Nullable String desc, int namespace)`
	pub fn get_field_string_string_int(&self, name: &JStr, desc: Option<&JStr>, namespace: i32) -> Option<FieldMappingView> {
		if namespace < 0 {
			return self.get_field_string_string(name, desc);
		}
		for field in self.get_fields() {
			if field.get_dst_name(namespace).as_ref() != Some(name) {
				continue;
			}
			// desc == null || (mDesc = field.getDesc(namespace)) == null || desc.equals(mDesc)
			let Some(desc) = desc else { return Some(field) };
			match field.get_desc_int(namespace) {
				None => return Some(field),
				Some(m_desc) if *desc == m_desc => return Some(field),
				Some(_) => {}
			}
		}
		None
	}

	/// `default @Nullable MethodMappingView getMethod(String name, @Nullable String desc, int namespace)`
	pub fn get_method_string_string_int(&self, name: &JStr, desc: Option<&JStr>, namespace: i32) -> Option<MethodMappingView> {
		if namespace < 0 {
			return self.get_method_string_string(name, desc);
		}
		for method in self.get_methods() {
			if method.get_dst_name(namespace).as_ref() != Some(name) {
				continue;
			}
			// desc == null || (mDesc = method.getDesc(namespace)) == null || desc.equals(mDesc)
			//   || desc.endsWith(")") && mDesc.startsWith(desc)
			let Some(desc) = desc else { return Some(method) };
			match method.get_desc_int(namespace) {
				None => return Some(method),
				Some(m_desc) => {
					if *desc == m_desc || (desc.ends_with(&JStr::from(")")) && m_desc.starts_with(desc)) {
						return Some(method);
					}
				}
			}
		}
		None
	}
}

/// `MappingTreeView.FieldMappingView` (a `MemoryMappingTree.FieldEntry`).
#[derive(Clone)]
pub struct FieldMappingView {
	tree: MappingTreeView,
	id: usize,
}

element_view!(FieldMappingView, MappedElementKind::Field);
named_view!(FieldMappingView, MappedElementKind::Field);
member_view!(FieldMappingView, MappedElementKind::Field);

/// `MappingTreeView.MethodMappingView` (a `MemoryMappingTree.MethodEntry`).
#[derive(Clone)]
pub struct MethodMappingView {
	tree: MappingTreeView,
	id: usize,
}

element_view!(MethodMappingView, MappedElementKind::Method);
named_view!(MethodMappingView, MappedElementKind::Method);
member_view!(MethodMappingView, MappedElementKind::Method);

impl MethodMappingView {
	/// `Collection<? extends MethodArgMappingView> getArgs()`
	pub fn get_args(&self) -> Vec<MethodArgMappingView> {
		let ids = self.tree.0.get_ref().method_arg_ids(self.id);
		ids.into_iter().map(|id| MethodArgMappingView { tree: self.tree.clone(), id }).collect()
	}

	/// `Collection<? extends MethodVarMappingView> getVars()`
	pub fn get_vars(&self) -> Vec<MethodVarMappingView> {
		let ids = self.tree.0.get_ref().method_var_ids(self.id);
		ids.into_iter().map(|id| MethodVarMappingView { tree: self.tree.clone(), id }).collect()
	}
}

/// `MappingTreeView.MethodArgMappingView` (a `MemoryMappingTree.MethodArgEntry`).
#[derive(Clone)]
pub struct MethodArgMappingView {
	tree: MappingTreeView,
	id: usize,
}

element_view!(MethodArgMappingView, MappedElementKind::MethodArg);
local_view!(MethodArgMappingView, MappedElementKind::MethodArg);

impl MethodArgMappingView {
	/// `int getArgPosition()`
	pub fn get_arg_position(&self) -> i32 {
		self.tree.0.get_ref().arg_position(self.id)
	}

	/// `int getLvIndex()`
	pub fn get_lv_index(&self) -> i32 {
		self.tree.0.get_ref().arg_lv_index(self.id)
	}
}

/// `MappingTreeView.MethodVarMappingView` (a `MemoryMappingTree.MethodVarEntry`).
#[derive(Clone)]
pub struct MethodVarMappingView {
	tree: MappingTreeView,
	id: usize,
}

element_view!(MethodVarMappingView, MappedElementKind::MethodVar);
local_view!(MethodVarMappingView, MappedElementKind::MethodVar);

impl MethodVarMappingView {
	/// `int getLvtRowIndex()`
	pub fn get_lvt_row_index(&self) -> i32 {
		self.tree.0.get_ref().var_lvt_row_index(self.id)
	}

	/// `int getLvIndex()`
	pub fn get_lv_index(&self) -> i32 {
		self.tree.0.get_ref().var_lv_index(self.id)
	}

	/// `int getStartOpIdx()`
	pub fn get_start_op_idx(&self) -> i32 {
		self.tree.0.get_ref().var_start_op_idx(self.id)
	}

	/// `int getEndOpIdx()`
	pub fn get_end_op_idx(&self) -> i32 {
		self.tree.0.get_ref().var_end_op_idx(self.id)
	}
}

#[cfg(test)]
mod tests {
	//! `testdata/mapping_tree_view/expected.txt` is the output of
	//! `testdata/mapping_tree_view/MtvTest.java` run against mapping-io-0.8.0.jar: each `in.*`
	//! fixture read into a `MemoryMappingTree` (Tiny v1/v2, Enigma, ProGuard, SRG, TSRG v2, JOBF)
	//! and dumped through the `MappingTreeView` API — classes/members/args/vars with every
	//! dst name and comment, source-name lookups (`getMember`'s desc matching), the
	//! namespace-indexed defaults, `mapClassName` / `mapDesc`, identity and the exceptions that
	//! out-of-range namespaces throw.
	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::io::BufferedReader;
	use jadx_java::java::{JResult, JStr};

	use super::*;
	use crate::ext::mapping_io::format::mapping_format::MappingFormat;
	use crate::ext::mapping_io::mapping_reader::read_reader_mapping_format_mapping_visitor;

	const INPUTS: &[(&str, &str, &str)] = &[
		("in.tiny2", "TINY_2_FILE", include_str!("testdata/mapping_tree_view/in.tiny2")),
		("in.tiny1", "TINY_FILE", include_str!("testdata/mapping_tree_view/in.tiny1")),
		("in.mapping", "ENIGMA_FILE", include_str!("testdata/mapping_tree_view/in.mapping")),
		("in.txt", "PROGUARD_FILE", include_str!("testdata/mapping_tree_view/in.txt")),
		("in.srg", "SRG_FILE", include_str!("testdata/mapping_tree_view/in.srg")),
		("in.tsrg", "TSRG_2_FILE", include_str!("testdata/mapping_tree_view/in.tsrg")),
		("in.jobf", "JOBF_FILE", include_str!("testdata/mapping_tree_view/in.jobf")),
	];

	fn j(s: &str) -> JStr {
		JStr::from(s)
	}

	/// `String.valueOf` of a nullable string.
	fn s(v: Option<JStr>) -> String {
		v.map_or_else(|| "null".to_string(), |v| v.to_string())
	}

	/// `MtvTest.t`: run, catching `RuntimeException` as `"!" + e`.
	fn t(f: impl FnOnce() -> String) -> String {
		match java_try(|| Ok(f())) {
			Ok(v) => v,
			Err(e) => format!("!{}", e),
		}
	}

	fn el_class(v: Option<ClassMappingView>) -> String {
		v.map_or_else(|| "null".to_string(), |v| format!("class {}", v.get_src_name()))
	}

	fn el_field(v: Option<FieldMappingView>) -> String {
		v.map_or_else(|| "null".to_string(), |v| format!("field {} {}", v.get_src_name(), s(v.get_src_desc())))
	}

	fn el_method(v: Option<MethodMappingView>) -> String {
		v.map_or_else(|| "null".to_string(), |v| format!("method {} {}", v.get_src_name(), s(v.get_src_desc())))
	}

	fn dsts(max: i32, f: impl Fn(i32) -> Option<JStr>) -> String {
		let d: Vec<String> = (0..max).map(|i| s(f(i))).collect();
		format!("[{}]", d.join(", "))
	}

	/// `MtvTest.common`
	macro_rules! common {
		($v:expr, $src:expr, $max:expr) => {
			format!(
				"src={} dst={} comment={} name-1={}",
				$src,
				dsts($max, |i| $v.get_dst_name(i)),
				s($v.get_comment()),
				s($v.get_name_int(-1))
			)
		};
	}

	fn dump(out: &mut Vec<String>, file: &str, format: &str, text: &str) -> JResult<()> {
		let mut mt = MemoryMappingTree::new();
		read_reader_mapping_format_mapping_visitor(
			&mut BufferedReader::from_jstr(&j(text)),
			Some(MappingFormat::value_of(j(format))),
			&mut mt,
		)?;
		let tree = MappingTreeView::new(mt);
		let max = tree.get_max_namespace_id();
		let dst_ns = tree.get_dst_namespaces();
		let first_dst = dst_ns.first().cloned().unwrap_or_else(|| j("x"));
		out.push(format!("== {} {}", file, format));
		let ns_list: Vec<String> = dst_ns.iter().map(|n| n.to_string()).collect();
		out.push(format!(
			"src {} dst [{}] max {} min {}",
			s(tree.get_src_namespace()),
			ns_list.join(", "),
			max,
			tree.get_min_namespace_id()
		));
		for ns in [tree.get_src_namespace().unwrap(), if max > 0 { first_dst.clone() } else { j("x") }, j("bogus")] {
			out.push(format!("nsId {} {}", ns, tree.get_namespace_id(&ns)));
		}
		out.push(format!(
			"nsName -1 {} 0 {}",
			s(tree.get_namespace_name(-1)),
			t(|| s(tree.get_namespace_name(0)))
		));
		for c in tree.get_classes() {
			out.push(format!(
				"class {} name0={} nameNs={} tree={}",
				common!(c, c.get_src_name(), max),
				t(|| s(c.get_name_int(0))),
				t(|| s(c.get_name_string(&first_dst))),
				c.get_tree().ptr_eq(&tree)
			));
			for f in c.get_fields() {
				out.push(format!(
					"  field {} desc={} owner={} desc0={} dstDesc0={} desc-1={}",
					common!(f, f.get_src_name(), max),
					s(f.get_src_desc()),
					f.get_owner().get_src_name(),
					t(|| s(f.get_desc_int(0))),
					t(|| s(f.get_dst_desc(0))),
					s(f.get_desc_int(-1))
				));
			}
			for m in c.get_methods() {
				out.push(format!(
					"  method {} desc={} owner={} desc0={} dstDesc0={}",
					common!(m, m.get_src_name(), max),
					s(m.get_src_desc()),
					m.get_owner().get_src_name(),
					t(|| s(m.get_desc_int(0))),
					t(|| s(m.get_dst_desc(0)))
				));
				for p in m.get_args() {
					out.push(format!(
						"    arg {} {} {} method={}",
						p.get_arg_position(),
						p.get_lv_index(),
						common!(p, s(p.get_src_name()), max),
						p.get_method().get_src_name()
					));
				}
				for v in m.get_vars() {
					out.push(format!(
						"    var {} {} {} {} {} method={}",
						v.get_lvt_row_index(),
						v.get_lv_index(),
						v.get_start_op_idx(),
						v.get_end_op_idx(),
						common!(v, s(v.get_src_name()), max),
						v.get_method().get_src_name()
					));
				}
			}
		}
		let ca = tree.get_class_string(&j("a/A"));
		out.push(format!("getClass a/A {}", el_class(ca.clone())));
		out.push(format!("getClass nope {}", el_class(tree.get_class_string(&j("nope")))));
		out.push(format!("getClass com/x/Alpha@0 {}", t(|| el_class(tree.get_class_string_int(&j("com/x/Alpha"), 0)))));
		out.push(format!("getClass a/A@-1 {}", t(|| el_class(tree.get_class_string_int(&j("a/A"), -1)))));
		out.push(format!("identity {}", ca.as_ref() == tree.get_classes().first()));
		if let Some(ca) = &ca {
			let o = |d: Option<&str>| d.map(j);
			for (n, d) in [("f1", Some("I")), ("f1", None), ("f1", Some("J")), ("f2", None), ("nope", None)] {
				out.push(format!(
					"getField {} {} {}",
					n,
					d.unwrap_or("null"),
					el_field(ca.get_field_string_string(&j(n), o(d).as_ref()))
				));
			}
			for (n, d) in [
				("m1", None),
				("m1", Some("(ILa/B;)")),
				("m1", Some("(ILa/B;)La/A;")),
				("m1", Some("(I)V")),
				("m1", Some("(ILa/B;)La/A;X")),
				("m2", Some("()V")),
				("nope", Some("()V")),
			] {
				out.push(format!(
					"getMethod {} {} {}",
					n,
					d.unwrap_or("null"),
					el_method(ca.get_method_string_string(&j(n), o(d).as_ref()))
				));
			}
			out.push(format!("getField count@0 {}", t(|| el_field(ca.get_field_string_string_int(&j("count"), None, 0)))));
			out.push(format!(
				"getField count@0 I {}",
				t(|| el_field(ca.get_field_string_string_int(&j("count"), Some(&j("I")), 0)))
			));
			out.push(format!("getMethod make@0 {}", t(|| el_method(ca.get_method_string_string_int(&j("make"), None, 0)))));
			out.push(format!(
				"getMethod make@0 (I {}",
				t(|| el_method(ca.get_method_string_string_int(&j("make"), Some(&j("(ILcom/x/Beta;)")), 0)))
			));
			out.push(format!(
				"getMethod make@0 full {}",
				t(|| el_method(ca.get_method_string_string_int(&j("make"), Some(&j("(ILcom/x/Beta;)Lcom/x/Alpha;")), 0)))
			));
			out.push(format!("getMethod m1@-1 {}", t(|| el_method(ca.get_method_string_string_int(&j("m1"), None, -1)))));
			out.push(format!(
				"tree.getField {}",
				t(|| el_field(tree.get_field_string_string_string(&j("a/A"), &j("f1"), None)))
			));
			out.push(format!(
				"tree.getField@0 {}",
				t(|| el_field(tree.get_field_string_string_string_int(&j("com/x/Alpha"), &j("count"), Some(&j("I")), 0)))
			));
			out.push(format!(
				"tree.getMethod {}",
				t(|| el_method(tree.get_method_string_string_string(&j("a/A"), &j("m1"), None)))
			));
			out.push(format!(
				"tree.getMethod@0 {}",
				t(|| el_method(tree.get_method_string_string_string_int(&j("com/x/Alpha"), &j("make"), None, 0)))
			));
			out.push(format!(
				"tree.getMethod nope {}",
				t(|| el_method(tree.get_method_string_string_string(&j("nope"), &j("m1"), None)))
			));
			out.push(format!(
				"member identity {}",
				ca.get_field_string_string(&j("f1"), None) == ca.get_field_string_string(&j("f1"), Some(&j("I")))
			));
			out.push(format!("getDstName -1 {}", t(|| s(ca.get_dst_name(-1)))));
			out.push(format!("getDstName max {}", t(|| s(ca.get_dst_name(max)))));
		}
		if let Some(cc) = tree.get_class_string(&j("a/C")) {
			for (n, d) in [("m3", None), ("m3", Some("(J)V")), ("m3", Some("(J)")), ("m3", Some("(I)")), ("m3", Some("(Z)V"))] {
				out.push(format!(
					"a/C getMethod {} {} {}",
					n,
					d.unwrap_or("null"),
					el_method(cc.get_method_string_string(&j(n), d.map(j).as_ref()))
				));
			}
			out.push(format!(
				"a/C getMethod goLong@0 {}",
				t(|| el_method(cc.get_method_string_string_int(&j("goLong"), None, 0)))
			));
		}
		out.push(format!("mapClassName a/A@0 {}", t(|| tree.map_class_name_string_int(&j("a/A"), 0).to_string())));
		out.push(format!("mapClassName a/A@-1 {}", t(|| tree.map_class_name_string_int(&j("a/A"), -1).to_string())));
		out.push(format!("mapClassName a/Z@0 {}", t(|| tree.map_class_name_string_int(&j("a/Z"), 0).to_string())));
		out.push(format!(
			"mapClassName com/x/Alpha 0->-1 {}",
			t(|| tree.map_class_name_string_int_int(&j("com/x/Alpha"), 0, -1).to_string())
		));
		out.push(format!(
			"mapDesc {}",
			t(|| tree.map_desc_char_sequence_int(&j("(La/A;[La/B;ILa/Z;)La/C;"), 0).to_string())
		));
		out.push(format!(
			"mapDesc range {}",
			t(|| tree.map_desc_char_sequence_int_int_int(&j("XX(La/A;)VYY"), 2, 10, 0).to_string())
		));
		out.push(format!("mapDesc same {}", t(|| tree.map_desc_char_sequence_int_int(&j("La/A;"), 0, 0).to_string())));
		out.push(format!("mapDesc bad {}", t(|| tree.map_desc_char_sequence_int(&j("(La/A"), 0).to_string())));
		Ok(())
	}

	#[test]
	fn matches_mapping_io_0_8_0() {
		let mut out = Vec::new();
		for (file, format, text) in INPUTS {
			if let Err(e) = dump(&mut out, file, format, text) {
				panic!("unexpected exception reading {}: {}", file, e);
			}
		}
		let expected: Vec<&str> = include_str!("testdata/mapping_tree_view/expected.txt").lines().collect();
		assert_eq!(out.join("\n"), expected.join("\n"));
	}

	#[test]
	fn handles_share_the_tree() {
		let mut mt = MemoryMappingTree::new();
		read_reader_mapping_format_mapping_visitor(
			&mut BufferedReader::from_jstr(&j(INPUTS[0].2)),
			Some(MappingFormat::Tiny2File),
			&mut mt,
		)
		.unwrap();
		let tree = MappingTreeView::new(mt);
		let copy = tree.clone();
		assert!(copy.ptr_eq(&tree));
		assert!(!MappingTreeView::new(MemoryMappingTree::new()).ptr_eq(&tree));
		let a = tree.get_class_string(&j("a/A")).unwrap();
		let b = tree.get_class_string(&j("a/B")).unwrap();
		assert_ne!(a, b);
		assert_eq!(a, copy.get_classes()[0]);
		let m = a.get_method_string_string(&j("m1"), None).unwrap();
		assert_eq!(m.get_owner(), a);
		let args = m.get_args();
		assert_eq!(args.len(), 2);
		assert_eq!(args[1].get_method(), m);
		assert_eq!(args[1].get_lv_index(), 2);
		assert_eq!(m.get_vars()[1].get_start_op_idx(), 7);
		// views stay usable while nested inside an accept() pass over the same tree
		let mut count = 0;
		struct Counter<'a>(&'a mut i32, MappingTreeView);
		impl MappingVisitor for Counter<'_> {
			fn visit_namespaces(&mut self, _: &JStr, _: &[JStr]) -> JResult<()> {
				Ok(())
			}
			fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
				assert!(self.1.get_class_string(src_name).is_some());
				*self.0 += 1;
				Ok(false)
			}
			fn visit_field(&mut self, _: &JStr, _: Option<&JStr>) -> JResult<bool> {
				Ok(false)
			}
			fn visit_method(&mut self, _: &JStr, _: Option<&JStr>) -> JResult<bool> {
				Ok(false)
			}
			fn visit_method_arg(&mut self, _: i32, _: i32, _: Option<&JStr>) -> JResult<bool> {
				Ok(false)
			}
			fn visit_method_var(&mut self, _: i32, _: i32, _: i32, _: i32, _: Option<&JStr>) -> JResult<bool> {
				Ok(false)
			}
			fn visit_dst_name(&mut self, _: MappedElementKind, _: i32, _: &JStr) -> JResult<()> {
				Ok(())
			}
			fn visit_comment(&mut self, _: MappedElementKind, _: &JStr) -> JResult<()> {
				Ok(())
			}
		}
		tree.accept_mapping_visitor(&mut Counter(&mut count, tree.clone())).unwrap();
		assert_eq!(count, 3);
	}
}
