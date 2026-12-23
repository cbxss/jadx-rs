// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/usage/UsageInfo.java

use std::cmp::Ordering;

use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::api::usage::i_usage_info_data::IUsageInfoData;
use crate::api::usage::i_usage_info_visitor::IUsageInfoVisitor;
use crate::core::clsp::clsp_class::ClspClass;
use crate::core::clsp::clsp_class_source::ClspClassSource;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::usage::use_lists::{UseLists, UsePairs};
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::{ClassId, ClassInfoId, FieldId, FieldInfoId, IdVec, MethodId, MethodInfoId, Shared};
use crate::java::util::FxHashMap;
use crate::java::{JList, JStr};
use crate::jthrow;

/// The adding half of Java `public class UsageInfo implements IUsageInfoData` (`clsUse`,
/// `methodUse`, `fieldUse`, `unresolvedMethodUse`); `build` gives the `UsageInfo` that is applied.
///
/// Java keeps every relation in a `UseSet` (`Map<K, Set<V>>`, keyed by the nodes' `equals`) and
/// sorts the sets in `apply`. Only the sorted lists leave this object, so the relations are kept as
/// ID pairs and grouped, sorted and freed of repeats once (`use_lists.rs`). Nodes that are `equals`
/// but not the same object (two methods or fields with the same signature in one class of a
/// damaged file) count as one, and the one added first stays, as in Java's maps.
///
/// Classes are scanned one after another, so a use that was already added for the current method
/// or class is found with one array read (`*_seen_by`), and what a use of a method, field or type
/// implies for classes is worked out once per method, field or type.
pub struct UsageInfoBuilder {
	// JAVA: private final UseSet<ClassNode, ClassNode> clsDeps = new UseSet<>();
	cls_deps: UsePairs,
	// JAVA: private final UseSet<ClassNode, ClassNode> clsUsage = new UseSet<>();
	cls_usage: UsePairs,
	// JAVA: private final UseSet<ClassNode, MethodNode> clsUseInMth = new UseSet<>();
	cls_use_in_mth: UsePairs,
	// JAVA: private final UseSet<FieldNode, MethodNode> fieldUsage = new UseSet<>();
	field_usage: UsePairs,
	// MethodNodeA -> Set of MethodNodes that MethodNodeA is called from
	mth_usage: UsePairs,
	// MethodNodeA -> Set of MethodNodes that MethodNodeA calls
	mth_uses: UsePairs,
	// MethodNodeA -> Set of MethodInfos for methods that MethodNodeA calls that cannot be resolved
	unresolved_mth_usage: UsePairs,
	// JAVA: private final Map<MethodNode, Boolean> selfCalls = new HashMap<>();
	self_calls: Vec<MethodId>,

	/// The last class / method that was added as a user of this class, method, field or method info.
	cls_seen_by_cls: IdVec<ClassId, Option<ClassId>>,
	cls_seen_by_mth: IdVec<ClassId, Option<MethodId>>,
	mth_seen_by: IdVec<MethodId, Option<MethodId>>,
	field_seen_by: IdVec<FieldId, Option<MethodId>>,
	unresolved_seen_by: IdVec<MethodInfoId, Option<MethodId>>,

	/// Classes implied by a use of the method (return type, arguments) or field (type).
	mth_classes: IdVec<MethodId, Option<ClassList>>,
	field_classes: IdVec<FieldId, Option<ClassList>>,
	class_lists: Vec<ClassId>,
}

/// A range of `UsageInfoBuilder.class_lists`.
#[derive(Clone, Copy)]
pub struct ClassList {
	start: u32,
	end: u32,
}

impl UsageInfoBuilder {
	pub fn new() -> UsageInfoBuilder {
		UsageInfoBuilder {
			cls_deps: UsePairs::default(),
			cls_usage: UsePairs::default(),
			cls_use_in_mth: UsePairs::default(),
			field_usage: UsePairs::default(),
			mth_usage: UsePairs::default(),
			mth_uses: UsePairs::default(),
			unresolved_mth_usage: UsePairs::default(),
			self_calls: Vec::new(),
			cls_seen_by_cls: IdVec::new(),
			cls_seen_by_mth: IdVec::new(),
			mth_seen_by: IdVec::new(),
			field_seen_by: IdVec::new(),
			unresolved_seen_by: IdVec::new(),
			mth_classes: IdVec::new(),
			field_classes: IdVec::new(),
			class_lists: Vec::new(),
		}
	}

	/// Java `public void clsUse(ClassNode cls, ArgType useType)`.
	///
	/// `useType` is `Option`: `UsageInfoVisitor` passes `cls.getSuperClass()`, which is null for
	/// `java.lang.Object` (OWNERSHIP.tsv `ClassNode.superClass` `Option<ArgType>`).
	pub fn cls_use_class_node_arg_type(&mut self, root: &mut RootNode, cls: ClassId, use_type: Option<&ArgType>) {
		process_type(root, use_type, &mut |root, dep_cls| self.cls_use_class_node_class_node(root, cls, dep_cls));
	}

	/// Java `public void clsUse(MethodNode mth, ArgType useType)`.
	pub fn cls_use_method_node_arg_type(&mut self, root: &mut RootNode, mth: MethodId, use_type: Option<&ArgType>) {
		process_type(root, use_type, &mut |root, dep_cls| self.cls_use_method_node_class_node(root, mth, dep_cls));
	}

	/// Java `public void clsUse(ICodeNode node, ArgType useType)`.
	///
	/// `ICodeNode` implementors are `ClassNode`, `MethodNode`, `FieldNode`; the node is passed as
	/// the closed-sum `CodeNodeRef` and the Java casts become variant matches.
	pub fn cls_use_i_code_node_arg_type(&mut self, root: &mut RootNode, node: &CodeNodeRef, use_type: Option<&ArgType>) {
		match node {
			CodeNodeRef::Class(cls) => self.cls_use_class_node_arg_type(root, *cls, use_type),
			CodeNodeRef::Method(mth) => self.cls_use_method_node_arg_type(root, *mth, use_type),
			CodeNodeRef::Field(fld) => {
				let fld_cls: ClassId = FieldNode::get_parent_class(root, *fld);
				self.cls_use_class_node_arg_type(root, fld_cls, use_type);
			}
			CodeNodeRef::Pkg(_) | CodeNodeRef::Var(_) => {
				jthrow!(JADX_RUNTIME_EXCEPTION, "Unexpected use type: {}", node.get_ann_type().name());
			}
		}
	}

	/// Java `public void clsUse(MethodNode mth, ClassNode useCls)`.
	pub fn cls_use_method_node_class_node(&mut self, root: &RootNode, mth: MethodId, use_cls: ClassId) {
		if self.cls_seen_by_mth.insert(use_cls, mth) == Some(mth) {
			return;
		}
		let parent_class: ClassId = MethodNode::get_parent_class(root, mth);
		self.cls_use_class_node_class_node(root, parent_class, use_cls);
		if parent_class != use_cls {
			// exclude class usage in self methods
			self.cls_use_in_mth.add(use_cls.0, mth.0);
		}
	}

	/// Java `public void clsUse(ClassNode cls, ClassNode depCls)`.
	pub fn cls_use_class_node_class_node(&mut self, root: &RootNode, cls: ClassId, dep_cls: ClassId) {
		if self.cls_seen_by_cls.insert(dep_cls, cls) == Some(cls) {
			return;
		}
		let top_parent_class: ClassId = ClassNode::get_top_parent_class(root, cls);
		let dep_top: ClassId = ClassNode::get_top_parent_class(root, dep_cls);
		// JAVA: `UseSet.add` ignores `obj == use`.
		if top_parent_class != dep_top {
			self.cls_deps.add(top_parent_class.0, dep_top.0);
		}
		if dep_cls != cls {
			self.cls_usage.add(dep_cls.0, cls.0);
		}
		if dep_cls != top_parent_class && cls != top_parent_class {
			self.cls_usage.add(dep_cls.0, top_parent_class.0);
		}
	}

	/// Add method usage: {@code useMth} occurrence found in {@code mth} code
	pub fn method_use(&mut self, root: &mut RootNode, mth: MethodId, use_mth: MethodId) {
		if self.mth_seen_by.insert(use_mth, mth) == Some(mth) {
			return;
		}
		self.cls_use_method_node_class_node(root, mth, MethodNode::get_parent_class(root, use_mth));
		if mth == use_mth {
			self.self_calls.push(mth);
		} else {
			self.mth_usage.add(use_mth.0, mth.0); // useMth is used in mth
			self.mth_uses.add(mth.0, use_mth.0); // mth uses useMth
		}
		// implicit usage
		let classes: ClassList = match self.mth_classes.get(use_mth).copied() {
			Some(classes) => classes,
			None => {
				let use_mth_info: MethodInfoId = MethodNode::get_method_info(root, use_mth);
				let mut types: Vec<ArgType> = vec![MethodNode::get_return_type(root, use_mth)];
				types.extend_from_slice(MethodInfo::get_arguments_types(root, use_mth_info));
				let classes = self.collect_classes(root, &types);
				self.mth_classes.insert(use_mth, classes);
				classes
			}
		};
		self.cls_use_list(root, mth, classes);
	}

	/// Add method usage: {@code useMth} occurrence found in {@code mth} code
	pub fn unresolved_method_use(&mut self, root: &RootNode, mth: MethodId, use_mth: MethodInfoId) {
		if self.unresolved_seen_by.insert(use_mth, mth) == Some(mth) {
			return;
		}
		if MethodInfo::raw_full_id_equals(root, use_mth, "java.lang.Object.<init>()V") {
			// ignore default object constructor (called in every constructor)
			return;
		}
		self.unresolved_mth_usage.add(mth.0, use_mth.0);
	}

	/// Java `public void fieldUse(MethodNode mth, FieldNode useFld)`.
	pub fn field_use_method_node_field_node(&mut self, root: &mut RootNode, mth: MethodId, use_fld: FieldId) {
		if self.field_seen_by.insert(use_fld, mth) == Some(mth) {
			return;
		}
		self.cls_use_method_node_class_node(root, mth, FieldNode::get_parent_class(root, use_fld));
		self.field_usage.add(use_fld.0, mth.0);
		// implicit usage
		let classes: ClassList = match self.field_classes.get(use_fld).copied() {
			Some(classes) => classes,
			None => {
				let fld_type: ArgType = FieldNode::get_type(root, use_fld);
				let classes = self.collect_classes(root, &[fld_type]);
				self.field_classes.insert(use_fld, classes);
				classes
			}
		};
		self.cls_use_list(root, mth, classes);
	}

	/// Java `public void fieldUse(ICodeNode node, FieldInfo useFld)`.
	pub fn field_use_i_code_node_field_info(&mut self, root: &mut RootNode, node: &CodeNodeRef, use_fld: FieldInfoId) {
		let fld: Option<FieldId> = root.resolve_field(use_fld);
		let fld: FieldId = match fld {
			None => return,
			Some(f) => f,
		};
		match node.get_ann_type() {
			AnnType::CLASS => {
				// TODO: support "field in class" usage?
				// now use field parent class for "class in class" usage
				let cls: ClassId = match node {
					CodeNodeRef::Class(c) => *c,
					_ => panic!("ClassCastException: ICodeNode -> ClassNode"),
				};
				let fld_parent: ClassId = FieldNode::get_parent_class(root, fld);
				self.cls_use_class_node_class_node(root, cls, fld_parent);
			}
			AnnType::METHOD => {
				let mth: MethodId = match node {
					CodeNodeRef::Method(m) => *m,
					_ => panic!("ClassCastException: ICodeNode -> MethodNode"),
				};
				self.field_use_method_node_field_node(root, mth, fld);
			}
			_ => {}
		}
	}

	/// The classes that `clsUse(mth, type)` visits for `types`, to be used with `cls_use_list`.
	pub fn collect_classes(&mut self, root: &mut RootNode, types: &[ArgType]) -> ClassList {
		let start = self.class_lists.len();
		for type_ in types {
			process_type(root, Some(type_), &mut |_, cls| {
				if !self.class_lists[start..].contains(&cls) {
					self.class_lists.push(cls);
				}
			});
		}
		ClassList { start: start as u32, end: self.class_lists.len() as u32 }
	}

	/// Java `clsUse(mth, type)` for the types that `classes` was collected from.
	pub fn cls_use_list(&mut self, root: &RootNode, mth: MethodId, classes: ClassList) {
		for i in classes.start..classes.end {
			let use_cls: ClassId = self.class_lists[i as usize];
			self.cls_use_method_node_class_node(root, mth, use_cls);
		}
	}

	/// All uses are added.
	pub fn build(mut self, root: &RootNode) -> UsageInfo {
		let same_methods: SameNodes = SameNodes::find(root.arenas.methods.ids().map(|m| (m.0, root.arenas.methods[m].mth_info.0)));
		let same_fields: SameNodes = SameNodes::find(root.arenas.fields.ids().map(|f| (f.0, root.arenas.fields[f].field_info.0)));
		same_fields.use_first_added(&mut self.field_usage);
		same_methods.use_first_added(&mut self.mth_usage);
		same_methods.use_first_added(&mut self.mth_uses);
		same_methods.use_first_added(&mut self.unresolved_mth_usage);

		let cls_ranks: Vec<u32> =
			ranks(root.arenas.classes.len(), |a, b| ClassNode::compare_to(root, ClassId(a), ClassId(b)));
		let mth_ranks: Vec<u32> = method_ranks(root, &cls_ranks);
		let mut unresolved: Vec<u32> = self.unresolved_mth_usage.uses().collect();
		unresolved.sort_unstable();
		unresolved.dedup();
		let mth_info_ranks: FxHashMap<u32, u32> = {
			let r = ranks(unresolved.len(), |a, b| {
				MethodInfo::compare_to(root, MethodInfoId(unresolved[a as usize]), MethodInfoId(unresolved[b as usize]))
			});
			unresolved.iter().copied().zip(r).collect()
		};
		let cls_rank = |c: u32| cls_ranks[c as usize];
		let mth_rank = |m: u32| mth_ranks[m as usize];
		UsageInfo {
			cls_deps: UseLists::build(self.cls_deps, cls_rank),
			cls_usage: UseLists::build(self.cls_usage, cls_rank),
			cls_use_in_mth: UseLists::build(self.cls_use_in_mth, mth_rank),
			field_usage: UseLists::build(self.field_usage, mth_rank),
			mth_usage: UseLists::build(self.mth_usage, mth_rank),
			mth_uses: UseLists::build(self.mth_uses, mth_rank),
			unresolved_mth_usage: UseLists::build(self.unresolved_mth_usage, |m| mth_info_ranks[&m]),
			self_calls: self.self_calls,
			same_methods,
			same_fields,
		}
	}
}

/// Visit all class nodes found in subtypes of the provided type.
fn process_type(root: &mut RootNode, type_: Option<&ArgType>, consumer: &mut dyn FnMut(&RootNode, ClassId)) {
	let type_: &ArgType = match type_ {
		None => return,
		Some(t) => t,
	};
	if type_.same(&arg_type::OBJECT) {
		return;
	}
	if type_.is_array() {
		let root_element: ArgType = type_.get_array_root_element();
		process_type(root, Some(&root_element), consumer);
		return;
	}
	if type_.is_object() {
		// TODO: support custom handlers via API
		let cls_details = root.get_clsp().get_cls_details(type_);
		if let Some(cls_details) = cls_details {
			if ClspClass::get_source(root, cls_details) == ClspClassSource::APACHE_HTTP_LEGACY_CLIENT {
				root.get_gradle_info_storage_mut().set_use_apache_http_legacy(true);
			}
		}
		let cls_node: Option<ClassId> = root.resolve_class_arg_type(type_);
		if let Some(cls_node) = cls_node {
			consumer(&*root, cls_node);
		}
		if let Some(generic_types) = type_.get_generic_types() {
			for arg_type in generic_types.iter() {
				process_type(root, Some(arg_type), consumer);
			}
		}
		for extend_type in type_.get_extend_types().iter() {
			process_type(root, Some(extend_type), consumer);
		}
		let wildcard_type: Option<ArgType> = type_.get_wildcard_type();
		if let Some(wildcard_type) = wildcard_type {
			process_type(root, Some(&wildcard_type), consumer);
		}
		// TODO: process 'outer' types (check TestOuterGeneric test)
	}
}

/// The position of each of `0..n` in the order `cmp`; equal ones have the same position.
fn ranks(n: usize, cmp: impl Fn(u32, u32) -> Ordering) -> Vec<u32> {
	let mut order: Vec<u32> = (0..n as u32).collect();
	order.sort_by(|a, b| cmp(*a, *b));
	let mut ranks: Vec<u32> = vec![0; n];
	let mut rank: u32 = 0;
	for (i, &id) in order.iter().enumerate() {
		if i > 0 && cmp(order[i - 1], id) != Ordering::Equal {
			rank += 1;
		}
		ranks[id as usize] = rank;
	}
	ranks
}

/// `ranks` of all methods in the order `MethodNode.compareTo`: by class name, then by short ID.
/// The class names are compared through `cls_ranks` (`ClassNode.compareTo` of the classes).
fn method_ranks(root: &RootNode, cls_ranks: &[u32]) -> Vec<u32> {
	let cls_rank = |m: MethodId| -> Option<u32> {
		let node = &root.arenas.methods[m];
		let same_info = MethodInfo::get_decl_class(root, node.mth_info) == root.arenas.classes[node.parent_class].cls_info;
		same_info.then(|| cls_ranks[node.parent_class.0 as usize])
	};
	let by_cls: Vec<Option<u32>> = root.arenas.methods.ids().map(cls_rank).collect();
	ranks(by_cls.len(), |a, b| match (by_cls[a as usize], by_cls[b as usize]) {
		(Some(x), Some(y)) if x != y => x.cmp(&y),
		_ => MethodNode::compare_to(root, MethodId(a), MethodId(b)),
	})
}

/// Methods (or fields) that are not the same node but `equals` in Java: they have the same
/// `MethodInfo` (`FieldInfo`). Only damaged files have them, so this is almost always empty.
struct SameNodes {
	/// Info ID -> its nodes, for infos with more than one node.
	nodes: FxHashMap<u32, Vec<u32>>,
	/// The reverse of `nodes`.
	info: FxHashMap<u32, u32>,
}

impl SameNodes {
	/// `node_infos`: every node with its info.
	fn find(node_infos: impl Iterator<Item = (u32, u32)>) -> SameNodes {
		let mut first: Vec<u32> = Vec::new();
		let mut nodes: FxHashMap<u32, Vec<u32>> = FxHashMap::default();
		for (node, info) in node_infos {
			let i = info as usize;
			if i >= first.len() {
				first.resize(i + 1, u32::MAX);
			}
			if first[i] == u32::MAX {
				first[i] = node;
			} else {
				nodes.entry(info).or_insert_with(|| vec![first[i]]).push(node);
			}
		}
		let info = nodes.iter().flat_map(|(&info, list)| list.iter().map(move |&n| (n, info))).collect();
		SameNodes { nodes, info }
	}

	/// A Java map keeps the key that was added first.
	fn use_first_added(&self, pairs: &mut UsePairs) {
		if self.nodes.is_empty() {
			return;
		}
		let mut first: FxHashMap<u32, u32> = FxHashMap::default();
		pairs.map_keys(|key| match self.info.get(&key) {
			Some(info) => *first.entry(*info).or_insert(key),
			None => key,
		});
	}

	/// Java `map.get(node)`: finds the entry of an equal node.
	fn lookup<'a>(&self, lists: &'a UseLists, node: u32) -> &'a [u32] {
		let list = lists.get(node);
		if !list.is_empty() || self.nodes.is_empty() {
			return list;
		}
		let same = self.info.get(&node).map(|info| &self.nodes[info][..]).unwrap_or(&[]);
		same.iter().map(|&n| lists.get(n)).find(|l| !l.is_empty()).unwrap_or(&[])
	}
}

/// Java `public class UsageInfo implements IUsageInfoData`, with all uses added
/// (`UsageInfoBuilder`): for each relation the lists that Java's `sortedList(set)` returns.
///
/// TYPES.tsv: scope `value`, equality `identity`. The `root` field is `/*&RootNode param*/`
/// (OWNERSHIP.tsv), so every member that read `root` takes it as a parameter.
pub struct UsageInfo {
	cls_deps: UseLists,
	cls_usage: UseLists,
	cls_use_in_mth: UseLists,
	field_usage: UseLists,
	mth_usage: UseLists,
	mth_uses: UseLists,
	unresolved_mth_usage: UseLists,
	self_calls: Vec<MethodId>,
	same_methods: SameNodes,
	same_fields: SameNodes,
}

fn class_list(uses: &[u32]) -> JList<ClassId> {
	JList::from(uses.iter().map(|&c| ClassId(c)).collect::<Vec<ClassId>>())
}

fn method_info_list(uses: &[u32]) -> JList<MethodInfoId> {
	JList::from(uses.iter().map(|&m| MethodInfoId(m)).collect::<Vec<MethodInfoId>>())
}

/// One element of Java `private List<MethodNode> resolveMthList(List<MethodNode> mthNodeList)`.
fn resolve_mth(root: &RootNode, m: MethodId) -> MethodId {
	// `m.getParentClass().getRawName()`, borrowed from the class info instead of cloned.
	let cls_info: ClassInfoId = ClassNode::get_class_info(root, MethodNode::get_parent_class(root, m));
	let raw_name: &JStr = ClassInfo::get_raw_name(root, cls_info);
	let short_id: &JStr = MethodInfo::get_short_id(root, MethodNode::get_method_info(root, m));
	root.resolve_direct_method(raw_name, short_id)
}

/// Java `resolveMthList`.
fn resolve_mth_list(root: &RootNode, uses: &[u32]) -> JList<MethodId> {
	JList::from(uses.iter().map(|&m| resolve_mth(root, MethodId(m))).collect::<Vec<MethodId>>())
}

/// Java `resolveMthList` while the classes don't change: each method is looked up once.
#[derive(Default)]
struct ResolvedMethods {
	resolved: IdVec<MethodId, Option<MethodId>>,
}

impl ResolvedMethods {
	fn list(&mut self, root: &RootNode, uses: &[u32]) -> JList<MethodId> {
		let list: Vec<MethodId> = uses
			.iter()
			.map(|&m| *self.resolved.get_or_insert_with(MethodId(m), || resolve_mth(root, MethodId(m))))
			.collect();
		JList::from(list)
	}
}

impl IUsageInfoData for UsageInfo {
	/// Java `public void apply()`.
	fn apply(&self, root: &mut RootNode) {
		let mut resolved = ResolvedMethods::default();
		for (cls, uses) in self.cls_deps.iter() {
			ClassNode::set_dependencies(root, ClassId(cls), class_list(uses));
		}
		for (cls, uses) in self.cls_usage.iter() {
			ClassNode::set_use_in(root, ClassId(cls), class_list(uses));
		}
		for (cls, uses) in self.cls_use_in_mth.iter() {
			let list = resolved.list(root, uses);
			ClassNode::set_use_in_mth(root, ClassId(cls), list);
		}
		for (field, uses) in self.field_usage.iter() {
			let list = resolved.list(root, uses);
			FieldNode::set_use_in(root, FieldId(field), list);
		}
		for (mth, uses) in self.mth_usage.iter() {
			let list = resolved.list(root, uses);
			MethodNode::set_use_in(root, MethodId(mth), list);
		}
		for (mth, uses) in self.mth_uses.iter() {
			let list = resolved.list(root, uses);
			MethodNode::set_used(root, MethodId(mth), &list);
		}
		for (mth, uses) in self.unresolved_mth_usage.iter() {
			MethodNode::set_unresolved_used(root, MethodId(mth), method_info_list(uses));
		}
		for &mth in self.self_calls.iter() {
			MethodNode::set_calls_self(root, mth, true);
		}
	}

	/// Java `public void applyForClass(ClassNode cls)`.
	fn apply_for_class(&self, root: &mut RootNode, cls: ClassId) {
		ClassNode::set_dependencies(root, cls, class_list(self.cls_deps.get(cls.0)));
		ClassNode::set_use_in(root, cls, class_list(self.cls_usage.get(cls.0)));
		let list = resolve_mth_list(root, self.cls_use_in_mth.get(cls.0));
		ClassNode::set_use_in_mth(root, cls, list);
		let fields: Vec<FieldId> = ClassNode::get_fields(root, cls).to_vec();
		for fld in fields {
			let list = resolve_mth_list(root, self.same_fields.lookup(&self.field_usage, fld.0));
			FieldNode::set_use_in(root, fld, list);
		}
		let methods: Vec<MethodId> = ClassNode::get_methods(root, cls).to_vec();
		for mth in methods {
			let list = resolve_mth_list(root, self.same_methods.lookup(&self.mth_usage, mth.0));
			MethodNode::set_use_in(root, mth, list);
			let list = resolve_mth_list(root, self.same_methods.lookup(&self.mth_uses, mth.0));
			MethodNode::set_used(root, mth, &list);
			let list = method_info_list(self.same_methods.lookup(&self.unresolved_mth_usage, mth.0));
			MethodNode::set_unresolved_used(root, mth, list);
			let calls_self: bool = self.self_calls.iter().any(|&m| m == mth || MethodNode::java_equals(root, m, mth));
			MethodNode::set_calls_self(root, mth, calls_self);
		}
	}

	/// Java `public void visitUsageData(IUsageInfoVisitor visitor)`. Java visits the entries of each
	/// relation in `HashMap` order; here they come in the order the nodes were loaded.
	fn visit_usage_data(&self, root: &RootNode, visitor: Shared<dyn IUsageInfoVisitor>) {
		for (cls, uses) in self.cls_deps.iter() {
			visitor.get().visit_class_deps(ClassId(cls), &class_list(uses));
		}
		for (cls, uses) in self.cls_usage.iter() {
			visitor.get().visit_class_usage(ClassId(cls), &class_list(uses));
		}
		for (cls, uses) in self.cls_use_in_mth.iter() {
			visitor.get().visit_class_use_in_methods(ClassId(cls), &resolve_mth_list(root, uses));
		}
		for (field, uses) in self.field_usage.iter() {
			visitor.get().visit_fields_usage(FieldId(field), &resolve_mth_list(root, uses));
		}
		for (mth, uses) in self.mth_usage.iter() {
			visitor.get().visit_methods_usage(MethodId(mth), &resolve_mth_list(root, uses));
		}
		for (mth, uses) in self.mth_uses.iter() {
			visitor.get().visit_methods_uses(MethodId(mth), &resolve_mth_list(root, uses));
		}
		for (mth, uses) in self.unresolved_mth_usage.iter() {
			visitor.get().visit_unresolved_methods_usage(MethodId(mth), &method_info_list(uses));
		}
		for &mth in self.self_calls.iter() {
			visitor.get().visit_is_self_call(mth, true);
		}
		visitor.get().visit_complete();
	}
}
