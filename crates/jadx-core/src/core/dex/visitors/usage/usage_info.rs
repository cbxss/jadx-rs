// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/usage/UsageInfo.java

use std::cmp::Ordering;
use std::sync::OnceLock;

use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::api::usage::i_usage_info_data::IUsageInfoData;
use crate::api::usage::i_usage_info_visitor::IUsageInfoVisitor;
use crate::core::clsp::clsp_class::ClspClass;
use crate::core::clsp::clsp_class_source::ClspClassSource;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::nodes::class_node::{ClassNode, ClassNodeKey};
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::{MethodNode, MethodNodeKey};
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::usage::use_set::{IdUseSet, UseSet};
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::utils;
use crate::core::utils::utils::not_empty_collection;
use crate::ir::{ClassId, ClassInfoId, FieldId, FieldInfoId, MethodId, MethodInfoId, Shared};
use crate::java::util::{FxBuildHasher, HashMap, HashSet};
use crate::java::{JList, JStr, JavaHash};
use crate::jthrow;

/// Java `public class UsageInfo implements IUsageInfoData`.
///
/// TYPES.tsv: scope `value`, equality `identity`. The `root` field is `/*&RootNode param*/`
/// (OWNERSHIP.tsv), so every member that read `root` takes it as a parameter.
///
/// Keys and elements of the Java `UseSet`s and the keys of `selfCalls` are Java `HashMap`/`HashSet`
/// entries keyed by `ClassNode`/`MethodNode`/`FieldNode`/`MethodInfo` `equals`/`hashCode`
/// (deterministic `ClassInfo`/`MethodInfo`/`FieldInfo` hashes). The use sets are collected as
/// `IdUseSet`s keyed by bare arena IDs (fast path), which record enough (ID-deduplicated adds in
/// sequence order) to rebuild the exact Java `UseSet`s of XKey structs (PORTING.md "XKey"), so
/// dedup, the Java iteration order of `visit` (reaching `apply` setter order and
/// `visitUsageData` callback order) and the input order of `sortedList` all match Java; see
/// `visit_sorted`. Output is unchanged (no DIVERGENCES.md entry).
pub struct UsageInfo {
	// JAVA: private final RootNode root;  — /*&RootNode param*/ (OWNERSHIP.tsv)

	// JAVA: private final UseSet<ClassNode, ClassNode> clsDeps = new UseSet<>();
	cls_deps: IdUseSet<ClassId, ClassId>,
	// JAVA: private final UseSet<ClassNode, ClassNode> clsUsage = new UseSet<>();
	cls_usage: IdUseSet<ClassId, ClassId>,
	// JAVA: private final UseSet<ClassNode, MethodNode> clsUseInMth = new UseSet<>();
	cls_use_in_mth: IdUseSet<ClassId, MethodId>,
	// JAVA: private final UseSet<FieldNode, MethodNode> fieldUsage = new UseSet<>();
	field_usage: IdUseSet<FieldId, MethodId>,
	// MethodNodeA -> Set of MethodNodes that MethodNodeA is called from
	mth_usage: IdUseSet<MethodId, MethodId>,
	// MethodNodeA -> Set of MethodNodes that MethodNodeA calls
	mth_uses: IdUseSet<MethodId, MethodId>,
	// MethodNodeA -> Set of MethodInfos for methods that MethodNodeA calls that cannot be resolved
	unresolved_mth_usage: IdUseSet<MethodId, MethodInfoId>,
	// JAVA: private final Map<MethodNode, Boolean> selfCalls = new HashMap<>();
	self_calls: HashMap<MethodNodeKey, bool>,

	/// Not Java: the exact Java `UseSet`s, rebuilt on first need (`java_sets`).
	java_sets: OnceLock<JavaUseSets>,
}

/// The Java `UseSet` fields of `UsageInfo`, as Java holds them.
struct JavaUseSets {
	cls_deps: UseSet<ClassNodeKey, ClassNodeKey>,
	cls_usage: UseSet<ClassNodeKey, ClassNodeKey>,
	cls_use_in_mth: UseSet<ClassNodeKey, MethodNodeKey>,
	field_usage: UseSet<FieldNodeKey, MethodNodeKey>,
	mth_usage: UseSet<MethodNodeKey, MethodNodeKey>,
	mth_uses: UseSet<MethodNodeKey, MethodNodeKey>,
	unresolved_mth_usage: UseSet<MethodNodeKey, MethodInfoKey>,
}

/// Memo of `resolve_mth_list` results within one `apply`/`applyForClass`/`visitUsageData` run:
/// `root.resolveDirectMethod(..)` depends only on the method and on root state these runs do not
/// change (raw class map, class method lists, method infos).
type ResolveMemo = std::collections::HashMap<MethodId, MethodId, FxBuildHasher>;

impl UsageInfo {
	/// Java `public UsageInfo(RootNode root)`. The root is a parameter of each member
	/// (`/*&RootNode param*/`), so the constructor stores nothing for it.
	pub fn new(_root: &RootNode) -> UsageInfo {
		UsageInfo {
			cls_deps: IdUseSet::new(),
			cls_usage: IdUseSet::new(),
			cls_use_in_mth: IdUseSet::new(),
			field_usage: IdUseSet::new(),
			mth_usage: IdUseSet::new(),
			mth_uses: IdUseSet::new(),
			unresolved_mth_usage: IdUseSet::new(),
			self_calls: HashMap::new(),
			java_sets: OnceLock::new(),
		}
	}

	/// Java `public void clsUse(ClassNode cls, ArgType useType)`.
	///
	/// `useType` is `Option`: `UsageInfoVisitor` passes `cls.getSuperClass()`, which is null for
	/// `java.lang.Object` (OWNERSHIP.tsv `ClassNode.superClass` `Option<ArgType>`).
	pub fn cls_use_class_node_arg_type(&mut self, root: &mut RootNode, cls: ClassId, use_type: Option<&ArgType>) {
		self.process_type(root, use_type, &mut |this: &mut UsageInfo, root: &RootNode, dep_cls: ClassId| {
			this.cls_use_class_node_class_node(root, cls, dep_cls)
		});
	}

	/// Java `public void clsUse(MethodNode mth, ArgType useType)`.
	pub fn cls_use_method_node_arg_type(&mut self, root: &mut RootNode, mth: MethodId, use_type: Option<&ArgType>) {
		self.process_type(root, use_type, &mut |this: &mut UsageInfo, root: &RootNode, dep_cls: ClassId| {
			this.cls_use_method_node_class_node(root, mth, dep_cls)
		});
	}

	/// Java `public void clsUse(ICodeNode node, ArgType useType)`.
	///
	/// `ICodeNode` implementors are `ClassNode`, `MethodNode`, `FieldNode`; the node is passed as
	/// the closed-sum `CodeNodeRef` and the Java casts become variant matches.
	pub fn cls_use_i_code_node_arg_type(&mut self, root: &mut RootNode, node: &CodeNodeRef, use_type: Option<&ArgType>) {
		let mut consumer: Box<dyn FnMut(&mut UsageInfo, &RootNode, ClassId)>;
		match node.get_ann_type() {
			AnnType::CLASS => {
				let cls: ClassId = match node {
					CodeNodeRef::Class(c) => *c,
					_ => panic!("ClassCastException: ICodeNode -> ClassNode"),
				};
				consumer = Box::new(move |this: &mut UsageInfo, root: &RootNode, dep_cls: ClassId| {
					this.cls_use_class_node_class_node(root, cls, dep_cls)
				});
			}
			AnnType::METHOD => {
				let mth: MethodId = match node {
					CodeNodeRef::Method(m) => *m,
					_ => panic!("ClassCastException: ICodeNode -> MethodNode"),
				};
				consumer = Box::new(move |this: &mut UsageInfo, root: &RootNode, dep_cls: ClassId| {
					this.cls_use_method_node_class_node(root, mth, dep_cls)
				});
			}
			AnnType::FIELD => {
				let fld: FieldId = match node {
					CodeNodeRef::Field(f) => *f,
					_ => panic!("ClassCastException: ICodeNode -> FieldNode"),
				};
				let fld_cls: ClassId = FieldNode::get_parent_class(root, fld);
				consumer = Box::new(move |this: &mut UsageInfo, root: &RootNode, dep_cls: ClassId| {
					this.cls_use_class_node_class_node(root, fld_cls, dep_cls)
				});
			}
			_ => {
				jthrow!(JADX_RUNTIME_EXCEPTION, "Unexpected use type: {}", node.get_ann_type().name());
			}
		}
		self.process_type(root, use_type, &mut *consumer);
	}

	/// Java `public void clsUse(MethodNode mth, ClassNode useCls)`.
	pub fn cls_use_method_node_class_node(&mut self, root: &RootNode, mth: MethodId, use_cls: ClassId) {
		let parent_class: ClassId = MethodNode::get_parent_class(root, mth);
		self.cls_use_class_node_class_node(root, parent_class, use_cls);
		if parent_class != use_cls {
			// exclude class usage in self methods
			self.cls_use_in_mth.add(use_cls, mth);
		}
	}

	/// Java `public void clsUse(ClassNode cls, ClassNode depCls)`.
	pub fn cls_use_class_node_class_node(&mut self, root: &RootNode, cls: ClassId, dep_cls: ClassId) {
		let top_parent_class: ClassId = ClassNode::get_top_parent_class(root, cls);
		self.cls_deps.add(top_parent_class, ClassNode::get_top_parent_class(root, dep_cls));

		self.cls_usage.add(dep_cls, cls);
		self.cls_usage.add(dep_cls, top_parent_class);
	}

	/// Add method usage: {@code useMth} occurrence found in {@code mth} code
	pub fn method_use(&mut self, root: &mut RootNode, mth: MethodId, use_mth: MethodId) {
		self.cls_use_method_node_class_node(root, mth, MethodNode::get_parent_class(root, use_mth));
		self.mth_usage.add(use_mth, mth); // useMth is used in mth
		self.mth_uses.add(mth, use_mth); // mth uses useMth
		if mth == use_mth {
			self.self_calls.insert(MethodNodeKey::of(root, mth), true);
		}
		// implicit usage
		let ret_type: ArgType = MethodNode::get_return_type(root, use_mth);
		self.cls_use_method_node_arg_type(root, mth, Some(&ret_type));
		let use_mth_info: MethodInfoId = MethodNode::get_method_info(root, use_mth);
		let arg_types: Vec<ArgType> = MethodInfo::get_arguments_types(root, use_mth_info).to_vec();
		for arg_type in arg_types.iter() {
			self.cls_use_method_node_arg_type(root, mth, Some(arg_type));
		}
	}

	/// Add method usage: {@code useMth} occurrence found in {@code mth} code
	pub fn unresolved_method_use(&mut self, root: &RootNode, mth: MethodId, use_mth: MethodInfoId) {
		static OBJECT_INIT_RAW_FULL_ID: std::sync::LazyLock<JStr> =
			std::sync::LazyLock::new(|| JStr::from("java.lang.Object.<init>()V"));
		if MethodInfo::get_raw_full_id(root, use_mth) == *OBJECT_INIT_RAW_FULL_ID {
			// ignore default object constructor (called in every constructor)
			return;
		}
		self.unresolved_mth_usage.add(mth, use_mth);
	}

	/// Java `public void fieldUse(MethodNode mth, FieldNode useFld)`.
	pub fn field_use_method_node_field_node(&mut self, root: &mut RootNode, mth: MethodId, use_fld: FieldId) {
		self.cls_use_method_node_class_node(root, mth, FieldNode::get_parent_class(root, use_fld));
		self.field_usage.add(use_fld, mth);
		// implicit usage
		let fld_type: ArgType = FieldNode::get_type(root, use_fld);
		self.cls_use_method_node_arg_type(root, mth, Some(&fld_type));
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

	/// Visit all class nodes found in subtypes of the provided type.
	///
	/// The Java `Consumer<ClassNode>` lambdas call back into this object and read the root, so the
	/// consumer receives `&mut UsageInfo` and `&RootNode` instead of capturing them.
	fn process_type(
		&mut self,
		root: &mut RootNode,
		type_: Option<&ArgType>,
		consumer: &mut dyn FnMut(&mut UsageInfo, &RootNode, ClassId),
	) {
		let type_: &ArgType = match type_ {
			None => return,
			Some(t) => t,
		};
		if type_.same(&arg_type::OBJECT) {
			return;
		}
		if type_.is_array() {
			let root_element: ArgType = type_.get_array_root_element();
			self.process_type(root, Some(&root_element), consumer);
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
				consumer(self, &*root, cls_node);
			}
			let generic_types: Option<Vec<ArgType>> = type_.get_generic_types().map(|l| l.to_vec());
			if not_empty_collection(generic_types.as_deref()) {
				for arg_type in generic_types.as_deref().unwrap() {
					self.process_type(root, Some(arg_type), consumer);
				}
			}
			let extend_types: JList<ArgType> = type_.get_extend_types();
			if not_empty_collection(Some(&extend_types[..])) {
				for extend_type in extend_types.iter() {
					self.process_type(root, Some(extend_type), consumer);
				}
			}
			let wildcard_type: Option<ArgType> = type_.get_wildcard_type();
			if let Some(wildcard_type) = wildcard_type {
				self.process_type(root, Some(&wildcard_type), consumer);
			}
			// TODO: process 'outer' types (check TestOuterGeneric test)
		}
	}

	/// Java `private List<MethodNode> resolveMthList(List<MethodNode> mthNodeList)`.
	///
	/// `memo` caches the per-method result within one run (see `ResolveMemo`).
	fn resolve_mth_list(&self, root: &RootNode, mth_node_list: &[MethodId], memo: &mut ResolveMemo) -> JList<MethodId> {
		utils::collection_map(mth_node_list, |&m| {
			if let Some(&r) = memo.get(&m) {
				return r;
			}
			let raw_name: JStr = ClassNode::get_raw_name(root, MethodNode::get_parent_class(root, m));
			let short_id: JStr = MethodInfo::get_short_id(root, MethodNode::get_method_info(root, m));
			let r = root.resolve_direct_method(&raw_name, &short_id);
			memo.insert(m, r);
			r
		})
	}

	/// The exact Java `UseSet`s, rebuilt from the ID use sets on first call.
	fn java_sets(&self, root: &RootNode) -> &JavaUseSets {
		self.java_sets.get_or_init(|| {
			let ck = |c: ClassId| ClassNodeKey::of(root, c);
			let mk = |m: MethodId| MethodNodeKey::of(root, m);
			JavaUseSets {
				cls_deps: self.cls_deps.to_java(ck, ck),
				cls_usage: self.cls_usage.to_java(ck, ck),
				cls_use_in_mth: self.cls_use_in_mth.to_java(ck, mk),
				field_usage: self.field_usage.to_java(|f| FieldNodeKey::of(root, f), mk),
				mth_usage: self.mth_usage.to_java(mk, mk),
				mth_uses: self.mth_uses.to_java(mk, mk),
				unresolved_mth_usage: self.unresolved_mth_usage.to_java(mk, |i| MethodInfoKey::of(root, i)),
			}
		})
	}
}

/// Element of a Java `Set<FieldNode>` / key of `Map<FieldNode, ..>` (PORTING.md "XKey").
/// Java `FieldNode.equals`: same node, else `fieldInfo.equals(other.fieldInfo)` = same `FieldInfo`,
/// else equal `name`, `type` and `declClass` (`ClassInfo.equals`: same `ClassInfo` or equal
/// `type`); `hashCode` = `fieldInfo.hashCode()`. All of these are final while keyed.
#[derive(Clone)]
struct FieldNodeKey {
	id: FieldId,
	field_info: FieldInfoId,
	name: JStr,
	type_: ArgType,
	decl_cls_info: ClassInfoId,
	decl_cls_type: ArgType,
	hash: i32,
}

impl FieldNodeKey {
	fn of(root: &RootNode, id: FieldId) -> FieldNodeKey {
		let field_info: FieldInfoId = FieldNode::get_field_info(root, id);
		let decl_cls_info: ClassInfoId = FieldInfo::get_decl_class(root, field_info);
		FieldNodeKey {
			id,
			field_info,
			name: FieldInfo::get_name(root, field_info),
			type_: FieldInfo::get_type(root, field_info),
			decl_cls_info,
			decl_cls_type: ClassInfo::get_type(root, decl_cls_info),
			hash: FieldNode::java_hash(root, id),
		}
	}
}

impl PartialEq for FieldNodeKey {
	fn eq(&self, other: &FieldNodeKey) -> bool {
		if self.id == other.id {
			return true;
		}
		if self.field_info == other.field_info {
			return true;
		}
		self.name == other.name
			&& self.type_ == other.type_
			&& (self.decl_cls_info == other.decl_cls_info || self.decl_cls_type == other.decl_cls_type)
	}
}

impl Eq for FieldNodeKey {}

impl JavaHash for FieldNodeKey {
	fn java_hash(&self) -> i32 {
		self.hash
	}
}

/// Element of a Java `Set<MethodInfo>` (PORTING.md "XKey"). Java `MethodInfo.equals`: same object,
/// else equal `shortId` and `declClass` (`ClassInfo.equals`: same `ClassInfo` or equal `type`);
/// `hashCode` = the cached `hash`. All final.
#[derive(Clone)]
struct MethodInfoKey {
	id: MethodInfoId,
	short_id: JStr,
	decl_cls_info: ClassInfoId,
	decl_cls_type: ArgType,
	hash: i32,
}

impl MethodInfoKey {
	fn of(root: &RootNode, id: MethodInfoId) -> MethodInfoKey {
		let decl_cls_info: ClassInfoId = MethodInfo::get_decl_class(root, id);
		MethodInfoKey {
			id,
			short_id: MethodInfo::get_short_id(root, id),
			decl_cls_info,
			decl_cls_type: ClassInfo::get_type(root, decl_cls_info),
			hash: MethodInfo::java_hash(root, id),
		}
	}
}

impl PartialEq for MethodInfoKey {
	fn eq(&self, other: &MethodInfoKey) -> bool {
		if self.id == other.id {
			return true;
		}
		self.short_id == other.short_id
			&& (self.decl_cls_info == other.decl_cls_info || self.decl_cls_type == other.decl_cls_type)
	}
}

impl Eq for MethodInfoKey {}

impl JavaHash for MethodInfoKey {
	fn java_hash(&self) -> i32 {
		self.hash
	}
}

/// Recovers the arena ID / info ID a key stands for (the node Java holds in the collection).
trait NodeKey {
	type Id: Copy;
	fn node_id(&self) -> Self::Id;
}

impl NodeKey for ClassNodeKey {
	type Id = ClassId;
	fn node_id(&self) -> ClassId {
		self.id
	}
}

impl NodeKey for MethodNodeKey {
	type Id = MethodId;
	fn node_id(&self) -> MethodId {
		self.id
	}
}

impl NodeKey for FieldNodeKey {
	type Id = FieldId;
	fn node_id(&self) -> FieldId {
		self.id
	}
}

impl NodeKey for MethodInfoKey {
	type Id = MethodInfoId;
	fn node_id(&self) -> MethodInfoId {
		self.id
	}
}

/// Java `private static <T extends Comparable<T>> List<T> sortedList(Set<T> nodes)`.
///
/// `T.compareTo` on root arena nodes reads the root, so the comparator is passed in
/// (`ClassNode::compare_to`, `MethodNode::compare_to`, `MethodInfo::compare_to`). The list is
/// built in the set's (Java) iteration order, then stably sorted, as `new ArrayList<>(nodes)` +
/// `Collections.sort`.
fn sorted_list<K: NodeKey + JavaHash + Eq>(
	root: &RootNode,
	nodes: &HashSet<K>,
	cmp: fn(&RootNode, K::Id, K::Id) -> Ordering,
) -> JList<K::Id> {
	// JAVA: `nodes == null` unreachable — every caller passes a UseSet value (never null) or the
	// non-null `Collections.emptySet()` default of `getOrDefault`.
	if nodes.is_empty() {
		return JList::empty_list();
	}
	let mut list: JList<K::Id> = JList::from(nodes.iter().map(|k| k.node_id()).collect::<Vec<K::Id>>());
	list.sort_by(|a, b| cmp(root, *a, *b));
	list
}

/// Java `useSet.visit((key, set) -> consumer.accept(key, sortedList(set)))` over the ID use set
/// `set`, with the Java key order and Java `sortedList` results.
///
/// Fast path: the keys are replayed into a Java `HashMap` for its iteration order, and each set's
/// IDs are stably sorted. `sortedList` input order (Java `HashSet` order) only shows when two
/// elements compare equal; Java-`equals` elements also compare equal (`ClassNode`, `MethodNode`
/// and `MethodInfo` `compareTo` compare raw class names and short IDs, which `equals` implies). So
/// a set whose sorted IDs have an equal adjacent pair is rebuilt as the Java `HashSet` (its adds
/// replayed in order) and sorted by `sorted_list`. If two distinct keys are Java-`equals` (Java
/// merged their sets), the whole Java `UseSet` (`java`) is visited instead.
fn visit_sorted<'j, K, V, KK, VK>(
	root: &mut RootNode,
	set: &IdUseSet<K, V>,
	java: impl FnOnce(&RootNode) -> &'j UseSet<KK, VK>,
	kf: impl Fn(&RootNode, K) -> KK,
	vf: impl Fn(&RootNode, V) -> VK,
	cmp: fn(&RootNode, V, V) -> Ordering,
	mut consumer: impl FnMut(&mut RootNode, K, JList<V>),
) where
	K: Copy + Eq + std::hash::Hash + 'static,
	V: Copy + Eq + std::hash::Hash + 'static,
	KK: NodeKey<Id = K> + JavaHash + Eq + 'static,
	VK: NodeKey<Id = V> + JavaHash + Eq + 'static,
{
	let keys: Option<Vec<K>> = {
		let root_ref: &RootNode = root;
		set.keys_in_java_order(|k| kf(root_ref, k))
	};
	let keys: Vec<K> = match keys {
		Some(keys) => keys,
		None => {
			let java_set: &UseSet<KK, VK> = java(root);
			java_set.visit(|k, uses| {
				let list = sorted_list(root, uses, cmp);
				consumer(root, k.node_id(), list);
			});
			return;
		}
	};
	for k in keys {
		let uses = set.get(k).expect("IdUseSet key");
		let list: JList<V> = {
			let root_ref: &RootNode = root;
			let mut ids: Vec<V> = uses.ids().collect();
			ids.sort_by(|a, b| cmp(root_ref, *a, *b));
			if ids.windows(2).any(|w| cmp(root_ref, w[0], w[1]) == Ordering::Equal) {
				let mut java_uses: HashSet<VK> = HashSet::new();
				for v in uses.ids() {
					java_uses.add(vf(root_ref, v));
				}
				sorted_list(root_ref, &java_uses, cmp)
			} else {
				JList::from(ids)
			}
		};
		consumer(root, k, list);
	}
}

impl IUsageInfoData for UsageInfo {
	/// Java `public void apply()`.
	fn apply(&self, root: &mut RootNode) {
		let memo = &mut ResolveMemo::default();
		let ck = |r: &RootNode, c: ClassId| ClassNodeKey::of(r, c);
		let mk = |r: &RootNode, m: MethodId| MethodNodeKey::of(r, m);
		visit_sorted(root, &self.cls_deps, |r| &self.java_sets(r).cls_deps, ck, ck, ClassNode::compare_to, |root, cls, list| {
			ClassNode::set_dependencies(root, cls, list);
		});
		visit_sorted(root, &self.cls_usage, |r| &self.java_sets(r).cls_usage, ck, ck, ClassNode::compare_to, |root, cls, list| {
			ClassNode::set_use_in(root, cls, list);
		});
		visit_sorted(
			root,
			&self.cls_use_in_mth,
			|r| &self.java_sets(r).cls_use_in_mth,
			ck,
			mk,
			MethodNode::compare_to,
			|root, cls, methods| {
				let list = self.resolve_mth_list(root, &methods, memo);
				ClassNode::set_use_in_mth(root, cls, list);
			},
		);
		visit_sorted(
			root,
			&self.field_usage,
			|r| &self.java_sets(r).field_usage,
			|r, f| FieldNodeKey::of(r, f),
			mk,
			MethodNode::compare_to,
			|root, field, methods| {
				let list = self.resolve_mth_list(root, &methods, memo);
				FieldNode::set_use_in(root, field, list.into_items());
			},
		);
		visit_sorted(root, &self.mth_usage, |r| &self.java_sets(r).mth_usage, mk, mk, MethodNode::compare_to, |root, mth, methods| {
			let list = self.resolve_mth_list(root, &methods, memo);
			MethodNode::set_use_in(root, mth, list.into_items());
		});
		visit_sorted(root, &self.mth_uses, |r| &self.java_sets(r).mth_uses, mk, mk, MethodNode::compare_to, |root, mth, methods| {
			let list = self.resolve_mth_list(root, &methods, memo);
			MethodNode::set_used(root, mth, &list);
		});
		visit_sorted(
			root,
			&self.unresolved_mth_usage,
			|r| &self.java_sets(r).unresolved_mth_usage,
			mk,
			|r, i| MethodInfoKey::of(r, i),
			MethodInfo::compare_to,
			|root, mth, list| {
				MethodNode::set_unresolved_used(root, mth, list);
			},
		);
		for (mth, &calls_self) in self.self_calls.iter() {
			MethodNode::set_calls_self(root, mth.id, calls_self);
		}
	}
	/// Java `public void applyForClass(ClassNode cls)`.
	fn apply_for_class(&self, root: &mut RootNode, cls: ClassId) {
		let empty_cls: HashSet<ClassNodeKey> = HashSet::new();
		let empty_mth: HashSet<MethodNodeKey> = HashSet::new();
		let empty_mth_info: HashSet<MethodInfoKey> = HashSet::new();

		let memo = &mut ResolveMemo::default();
		let java_sets: &JavaUseSets = self.java_sets(root);
		let cls_key: ClassNodeKey = ClassNodeKey::of(root, cls);
		let list = sorted_list(root, java_sets.cls_deps.get_or_default(cls_key.clone(), &empty_cls), ClassNode::compare_to);
		ClassNode::set_dependencies(root, cls, list);
		let list = sorted_list(root, java_sets.cls_usage.get_or_default(cls_key.clone(), &empty_cls), ClassNode::compare_to);
		ClassNode::set_use_in(root, cls, list);
		let list = self.resolve_mth_list(root, &sorted_list(root, java_sets.cls_use_in_mth.get_or_default(cls_key, &empty_mth), MethodNode::compare_to), memo);
		ClassNode::set_use_in_mth(root, cls, list);
		let fields: Vec<FieldId> = ClassNode::get_fields(root, cls).to_vec();
		for fld in fields {
			let fld_key: FieldNodeKey = FieldNodeKey::of(root, fld);
			let list = self.resolve_mth_list(root, &sorted_list(root, java_sets.field_usage.get_or_default(fld_key, &empty_mth), MethodNode::compare_to), memo);
			FieldNode::set_use_in(root, fld, list.into_items());
		}
		let methods: Vec<MethodId> = ClassNode::get_methods(root, cls).to_vec();
		for mth in methods {
			let mth_key: MethodNodeKey = MethodNodeKey::of(root, mth);
			let list = self.resolve_mth_list(root, &sorted_list(root, java_sets.mth_usage.get_or_default(mth_key.clone(), &empty_mth), MethodNode::compare_to), memo);
			MethodNode::set_use_in(root, mth, list.into_items());
			let list = self.resolve_mth_list(root, &sorted_list(root, java_sets.mth_uses.get_or_default(mth_key.clone(), &empty_mth), MethodNode::compare_to), memo);
			MethodNode::set_used(root, mth, &list);
			let list = sorted_list(
				root,
				java_sets.unresolved_mth_usage.get_or_default(mth_key.clone(), &empty_mth_info),
				MethodInfo::compare_to,
			);
			MethodNode::set_unresolved_used(root, mth, list);
			MethodNode::set_calls_self(root, mth, self.self_calls.get(&mth_key).copied().unwrap_or(false));
		}
	}

	/// Java `public void visitUsageData(IUsageInfoVisitor visitor)`.
	fn visit_usage_data(&self, root: &RootNode, visitor: Shared<dyn IUsageInfoVisitor>) {
		let memo = &mut ResolveMemo::default();
		let java_sets: &JavaUseSets = self.java_sets(root);
		java_sets.cls_deps.visit(|cls, deps| {
			let list = sorted_list(root, deps, ClassNode::compare_to);
			visitor.get().visit_class_deps(cls.id, &list);
		});
		java_sets.cls_usage.visit(|cls, deps| {
			let list = sorted_list(root, deps, ClassNode::compare_to);
			visitor.get().visit_class_usage(cls.id, &list);
		});
		java_sets.cls_use_in_mth.visit(|cls, methods| {
			let list = self.resolve_mth_list(root, &sorted_list(root, methods, MethodNode::compare_to), memo);
			visitor.get().visit_class_use_in_methods(cls.id, &list);
		});
		java_sets.field_usage.visit(|field, methods| {
			let list = self.resolve_mth_list(root, &sorted_list(root, methods, MethodNode::compare_to), memo);
			visitor.get().visit_fields_usage(field.id, &list);
		});
		java_sets.mth_usage.visit(|mth, methods| {
			let list = self.resolve_mth_list(root, &sorted_list(root, methods, MethodNode::compare_to), memo);
			visitor.get().visit_methods_usage(mth.id, &list);
		});
		java_sets.mth_uses.visit(|mth, methods| {
			let list = self.resolve_mth_list(root, &sorted_list(root, methods, MethodNode::compare_to), memo);
			visitor.get().visit_methods_uses(mth.id, &list);
		});
		java_sets.unresolved_mth_usage.visit(|mth, unresolved_methods| {
			let list = sorted_list(root, unresolved_methods, MethodInfo::compare_to);
			visitor.get().visit_unresolved_methods_usage(mth.id, &list);
		});
		for (mth, &self_call) in self.self_calls.iter() {
			visitor.get().visit_is_self_call(mth.id, self_call);
		}
		visitor.get().visit_complete();
	}
}
