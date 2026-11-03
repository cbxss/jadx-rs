// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/usage/UsageInfo.java

use std::cmp::Ordering;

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
use crate::core::dex::visitors::usage::use_set::UseSet;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::utils;
use crate::core::utils::utils::not_empty_collection;
use crate::ir::{ClassId, ClassInfoId, FieldId, FieldInfoId, MethodId, MethodInfoId, Shared};
use crate::java::util::{HashMap, HashSet};
use crate::java::{JList, JStr, JavaHash};
use crate::jthrow;

/// Java `public class UsageInfo implements IUsageInfoData`.
///
/// TYPES.tsv: scope `value`, equality `identity`. The `root` field is `/*&RootNode param*/`
/// (OWNERSHIP.tsv), so every member that read `root` takes it as a parameter.
///
/// Keys and elements of the Java `UseSet`s and the keys of `selfCalls` are Java `HashMap`/`HashSet`
/// entries keyed by `ClassNode`/`MethodNode`/`FieldNode`/`MethodInfo` `equals`/`hashCode`
/// (deterministic `ClassInfo`/`MethodInfo`/`FieldInfo` hashes), held as XKey structs (PORTING.md
/// "XKey"). The `UseSet`s are the single store (PORTING.md resolved question 21, W11): written by
/// the `*_use` methods in Java's call order and iterated directly, so dedup (including the merge
/// of Java-equal distinct nodes), the iteration order of `visit` (reaching `apply` setter order and
/// `visitUsageData` callback order) and the input order of `sortedList` are Java's.
pub struct UsageInfo {
	// JAVA: private final RootNode root;  — /*&RootNode param*/ (OWNERSHIP.tsv)

	// JAVA: private final UseSet<ClassNode, ClassNode> clsDeps = new UseSet<>();
	cls_deps: UseSet<ClassNodeKey, ClassNodeKey>,
	// JAVA: private final UseSet<ClassNode, ClassNode> clsUsage = new UseSet<>();
	cls_usage: UseSet<ClassNodeKey, ClassNodeKey>,
	// JAVA: private final UseSet<ClassNode, MethodNode> clsUseInMth = new UseSet<>();
	cls_use_in_mth: UseSet<ClassNodeKey, MethodNodeKey>,
	// JAVA: private final UseSet<FieldNode, MethodNode> fieldUsage = new UseSet<>();
	field_usage: UseSet<FieldNodeKey, MethodNodeKey>,
	// MethodNodeA -> Set of MethodNodes that MethodNodeA is called from
	mth_usage: UseSet<MethodNodeKey, MethodNodeKey>,
	// MethodNodeA -> Set of MethodNodes that MethodNodeA calls
	mth_uses: UseSet<MethodNodeKey, MethodNodeKey>,
	// MethodNodeA -> Set of MethodInfos for methods that MethodNodeA calls that cannot be resolved
	unresolved_mth_usage: UseSet<MethodNodeKey, MethodInfoKey>,
	// JAVA: private final Map<MethodNode, Boolean> selfCalls = new HashMap<>();
	self_calls: HashMap<MethodNodeKey, bool>,
}

impl UsageInfo {
	/// Java `public UsageInfo(RootNode root)`. The root is a parameter of each member
	/// (`/*&RootNode param*/`), so the constructor stores nothing for it.
	pub fn new(_root: &RootNode) -> UsageInfo {
		UsageInfo {
			cls_deps: UseSet::new(),
			cls_usage: UseSet::new(),
			cls_use_in_mth: UseSet::new(),
			field_usage: UseSet::new(),
			mth_usage: UseSet::new(),
			mth_uses: UseSet::new(),
			unresolved_mth_usage: UseSet::new(),
			self_calls: HashMap::new(),
		}
	}

	/// Java `public void clsUse(ClassNode cls, ArgType useType)`.
	///
	/// `useType` is `Option`: `UsageInfoVisitor` passes `cls.getSuperClass()`, which is null for
	/// `java.lang.Object` (OWNERSHIP.tsv `ClassNode.superClass` `Option<ArgType>`).
	pub fn cls_use_class_node_arg_type(&mut self, root: &mut RootNode, cls: ClassId, use_type: Option<&ArgType>) {
		let cls: ClsKeys = ClsKeys::of(root, cls);
		self.process_type(root, use_type, &mut |this: &mut UsageInfo, root: &RootNode, dep_cls: ClassId| {
			this.cls_use_cls(root, &cls, dep_cls)
		});
	}

	/// Java `public void clsUse(MethodNode mth, ArgType useType)`.
	pub fn cls_use_method_node_arg_type(&mut self, root: &mut RootNode, mth: MethodId, use_type: Option<&ArgType>) {
		let mth: MthKeys = MthKeys::of(root, mth);
		self.cls_use_mth_type(root, &mth, use_type);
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
				let cls: ClsKeys = ClsKeys::of(root, cls);
				consumer = Box::new(move |this: &mut UsageInfo, root: &RootNode, dep_cls: ClassId| {
					this.cls_use_cls(root, &cls, dep_cls)
				});
			}
			AnnType::METHOD => {
				let mth: MethodId = match node {
					CodeNodeRef::Method(m) => *m,
					_ => panic!("ClassCastException: ICodeNode -> MethodNode"),
				};
				let mth: MthKeys = MthKeys::of(root, mth);
				consumer = Box::new(move |this: &mut UsageInfo, root: &RootNode, dep_cls: ClassId| {
					this.cls_use_mth(root, &mth, dep_cls)
				});
			}
			AnnType::FIELD => {
				let fld: FieldId = match node {
					CodeNodeRef::Field(f) => *f,
					_ => panic!("ClassCastException: ICodeNode -> FieldNode"),
				};
				let fld_cls: ClsKeys = ClsKeys::of(root, FieldNode::get_parent_class(root, fld));
				consumer = Box::new(move |this: &mut UsageInfo, root: &RootNode, dep_cls: ClassId| {
					this.cls_use_cls(root, &fld_cls, dep_cls)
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
		let mth: MthKeys = MthKeys::of(root, mth);
		self.cls_use_mth(root, &mth, use_cls);
	}

	/// Java `public void clsUse(ClassNode cls, ClassNode depCls)`.
	pub fn cls_use_class_node_class_node(&mut self, root: &RootNode, cls: ClassId, dep_cls: ClassId) {
		let cls: ClsKeys = ClsKeys::of(root, cls);
		self.cls_use_cls(root, &cls, dep_cls);
	}

	/// Body of Java `clsUse(MethodNode mth, ArgType useType)`, with `mth`'s keys already built.
	fn cls_use_mth_type(&mut self, root: &mut RootNode, mth: &MthKeys, use_type: Option<&ArgType>) {
		self.process_type(root, use_type, &mut |this: &mut UsageInfo, root: &RootNode, dep_cls: ClassId| {
			this.cls_use_mth(root, mth, dep_cls)
		});
	}

	/// Body of Java `clsUse(MethodNode mth, ClassNode useCls)`, with `mth`'s keys already built.
	fn cls_use_mth(&mut self, root: &RootNode, mth: &MthKeys, use_cls: ClassId) {
		let use_cls_key: ClassNodeKey = ClassNodeKey::of(root, use_cls);
		let parent_class: &ClsKeys = &mth.parent;
		self.cls_use_cls_key(root, parent_class, use_cls, &use_cls_key);
		if parent_class.id != use_cls {
			// exclude class usage in self methods
			self.cls_use_in_mth.add(&use_cls_key, &mth.key);
		}
	}

	/// Body of Java `clsUse(ClassNode cls, ClassNode depCls)`, with `cls`'s keys already built.
	fn cls_use_cls(&mut self, root: &RootNode, cls: &ClsKeys, dep_cls: ClassId) {
		let dep_cls_key: ClassNodeKey = ClassNodeKey::of(root, dep_cls);
		self.cls_use_cls_key(root, cls, dep_cls, &dep_cls_key);
	}

	/// Body of Java `clsUse(ClassNode cls, ClassNode depCls)` with both keys built
	/// (`dep_cls_key` is `depCls`'s key).
	fn cls_use_cls_key(&mut self, root: &RootNode, cls: &ClsKeys, dep_cls: ClassId, dep_cls_key: &ClassNodeKey) {
		let top_parent_class: &ClassNodeKey = &cls.top_key;
		let dep_top: ClassId = ClassNode::get_top_parent_class(root, dep_cls);
		if dep_top == dep_cls {
			self.cls_deps.add(top_parent_class, dep_cls_key);
		} else {
			self.cls_deps.add(top_parent_class, &ClassNodeKey::of(root, dep_top));
		}

		self.cls_usage.add(dep_cls_key, &cls.key);
		self.cls_usage.add(dep_cls_key, top_parent_class);
	}

	/// Add method usage: {@code useMth} occurrence found in {@code mth} code
	pub fn method_use(&mut self, root: &mut RootNode, mth: MethodId, use_mth: MethodId) {
		let mth_keys: MthKeys = MthKeys::of(root, mth);
		self.cls_use_mth(root, &mth_keys, MethodNode::get_parent_class(root, use_mth));
		let use_mth_key: MethodNodeKey = MethodNodeKey::of(root, use_mth);
		self.mth_usage.add(&use_mth_key, &mth_keys.key); // useMth is used in mth
		self.mth_uses.add(&mth_keys.key, &use_mth_key); // mth uses useMth
		if mth == use_mth {
			self.self_calls.insert(mth_keys.key.clone(), true);
		}
		// implicit usage
		let ret_type: ArgType = MethodNode::get_return_type(root, use_mth);
		self.cls_use_mth_type(root, &mth_keys, Some(&ret_type));
		let use_mth_info: MethodInfoId = MethodNode::get_method_info(root, use_mth);
		let arg_types: Vec<ArgType> = MethodInfo::get_arguments_types(root, use_mth_info).to_vec();
		for arg_type in arg_types.iter() {
			self.cls_use_mth_type(root, &mth_keys, Some(arg_type));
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
		self.unresolved_mth_usage.add(&MethodNodeKey::of(root, mth), &MethodInfoKey::of(root, use_mth));
	}

	/// Java `public void fieldUse(MethodNode mth, FieldNode useFld)`.
	pub fn field_use_method_node_field_node(&mut self, root: &mut RootNode, mth: MethodId, use_fld: FieldId) {
		let mth_keys: MthKeys = MthKeys::of(root, mth);
		self.cls_use_mth(root, &mth_keys, FieldNode::get_parent_class(root, use_fld));
		self.field_usage.add(&FieldNodeKey::of(root, use_fld), &mth_keys.key);
		// implicit usage
		let fld_type: ArgType = FieldNode::get_type(root, use_fld);
		self.cls_use_mth_type(root, &mth_keys, Some(&fld_type));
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
	fn resolve_mth_list(&self, root: &RootNode, mth_node_list: &[MethodId]) -> JList<MethodId> {
		utils::collection_map(mth_node_list, |&m| {
			// `m.getParentClass().getRawName()`, borrowed from the class info instead of cloned.
			let cls_info: ClassInfoId = ClassNode::get_class_info(root, MethodNode::get_parent_class(root, m));
			let raw_name: &JStr = ClassInfo::get_raw_name(root, cls_info);
			let short_id: &JStr = MethodInfo::get_short_id(root, MethodNode::get_method_info(root, m));
			root.resolve_direct_method(raw_name, short_id)
		})
	}
}

/// The `ClassNode` argument of a `clsUse` call as the use sets see it: the class and its top parent
/// class, as Java `UseSet` keys (Java passes the node references). Built once per public call.
struct ClsKeys {
	id: ClassId,
	key: ClassNodeKey,
	/// `cls.getTopParentClass()`
	top_key: ClassNodeKey,
}

impl ClsKeys {
	fn of(root: &RootNode, cls: ClassId) -> ClsKeys {
		let key: ClassNodeKey = ClassNodeKey::of(root, cls);
		let top: ClassId = ClassNode::get_top_parent_class(root, cls);
		let top_key: ClassNodeKey = if top == cls { key.clone() } else { ClassNodeKey::of(root, top) };
		ClsKeys { id: cls, key, top_key }
	}
}

/// The `MethodNode` argument of a `clsUse`/`methodUse`/`fieldUse` call: the method's key and its
/// parent class's keys (`mth.getParentClass()`). Built once per public call.
struct MthKeys {
	key: MethodNodeKey,
	parent: ClsKeys,
}

impl MthKeys {
	fn of(root: &RootNode, mth: MethodId) -> MthKeys {
		MthKeys { key: MethodNodeKey::of(root, mth), parent: ClsKeys::of(root, MethodNode::get_parent_class(root, mth)) }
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
			decl_cls_type: ClassInfo::get_type(root, decl_cls_info).clone(),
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
			short_id: MethodInfo::get_short_id(root, id).clone(),
			decl_cls_info,
			decl_cls_type: ClassInfo::get_type(root, decl_cls_info).clone(),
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

/// Java `useSet.visit((key, set) -> consumer.accept(key, sortedList(set)))`. The consumer writes
/// into the root's nodes, so it gets `&mut RootNode` and the key's node ID.
fn visit_sorted<KK, VK>(
	root: &mut RootNode,
	set: &UseSet<KK, VK>,
	cmp: fn(&RootNode, VK::Id, VK::Id) -> Ordering,
	mut consumer: impl FnMut(&mut RootNode, KK::Id, JList<VK::Id>),
) where
	KK: NodeKey + JavaHash + Eq + Clone + 'static,
	VK: NodeKey + JavaHash + Eq + Clone + 'static,
{
	set.visit(|k, uses| {
		let list: JList<VK::Id> = sorted_list(root, uses, cmp);
		consumer(root, k.node_id(), list);
	});
}

impl IUsageInfoData for UsageInfo {
	/// Java `public void apply()`.
	fn apply(&self, root: &mut RootNode) {
		visit_sorted(root, &self.cls_deps, ClassNode::compare_to, |root, cls, list| {
			ClassNode::set_dependencies(root, cls, list);
		});
		visit_sorted(root, &self.cls_usage, ClassNode::compare_to, |root, cls, list| {
			ClassNode::set_use_in(root, cls, list);
		});
		visit_sorted(root, &self.cls_use_in_mth, MethodNode::compare_to, |root, cls, methods| {
			let list = self.resolve_mth_list(root, &methods);
			ClassNode::set_use_in_mth(root, cls, list);
		});
		visit_sorted(root, &self.field_usage, MethodNode::compare_to, |root, field, methods| {
			let list = self.resolve_mth_list(root, &methods);
			FieldNode::set_use_in(root, field, list.into_items());
		});
		visit_sorted(root, &self.mth_usage, MethodNode::compare_to, |root, mth, methods| {
			let list = self.resolve_mth_list(root, &methods);
			MethodNode::set_use_in(root, mth, list.into_items());
		});
		visit_sorted(root, &self.mth_uses, MethodNode::compare_to, |root, mth, methods| {
			let list = self.resolve_mth_list(root, &methods);
			MethodNode::set_used(root, mth, &list);
		});
		visit_sorted(root, &self.unresolved_mth_usage, MethodInfo::compare_to, |root, mth, list| {
			MethodNode::set_unresolved_used(root, mth, list);
		});
		for (mth, &calls_self) in self.self_calls.iter() {
			MethodNode::set_calls_self(root, mth.id, calls_self);
		}
	}
	/// Java `public void applyForClass(ClassNode cls)`.
	fn apply_for_class(&self, root: &mut RootNode, cls: ClassId) {
		let empty_cls: HashSet<ClassNodeKey> = HashSet::new();
		let empty_mth: HashSet<MethodNodeKey> = HashSet::new();
		let empty_mth_info: HashSet<MethodInfoKey> = HashSet::new();

		let cls_key: ClassNodeKey = ClassNodeKey::of(root, cls);
		let list = sorted_list(root, self.cls_deps.get_or_default(&cls_key, &empty_cls), ClassNode::compare_to);
		ClassNode::set_dependencies(root, cls, list);
		let list = sorted_list(root, self.cls_usage.get_or_default(&cls_key, &empty_cls), ClassNode::compare_to);
		ClassNode::set_use_in(root, cls, list);
		let list = self.resolve_mth_list(root, &sorted_list(root, self.cls_use_in_mth.get_or_default(&cls_key, &empty_mth), MethodNode::compare_to));
		ClassNode::set_use_in_mth(root, cls, list);
		let fields: Vec<FieldId> = ClassNode::get_fields(root, cls).to_vec();
		for fld in fields {
			let fld_key: FieldNodeKey = FieldNodeKey::of(root, fld);
			let list = self.resolve_mth_list(root, &sorted_list(root, self.field_usage.get_or_default(&fld_key, &empty_mth), MethodNode::compare_to));
			FieldNode::set_use_in(root, fld, list.into_items());
		}
		let methods: Vec<MethodId> = ClassNode::get_methods(root, cls).to_vec();
		for mth in methods {
			let mth_key: MethodNodeKey = MethodNodeKey::of(root, mth);
			let list = self.resolve_mth_list(root, &sorted_list(root, self.mth_usage.get_or_default(&mth_key, &empty_mth), MethodNode::compare_to));
			MethodNode::set_use_in(root, mth, list.into_items());
			let list = self.resolve_mth_list(root, &sorted_list(root, self.mth_uses.get_or_default(&mth_key, &empty_mth), MethodNode::compare_to));
			MethodNode::set_used(root, mth, &list);
			let list = sorted_list(
				root,
				self.unresolved_mth_usage.get_or_default(&mth_key, &empty_mth_info),
				MethodInfo::compare_to,
			);
			MethodNode::set_unresolved_used(root, mth, list);
			MethodNode::set_calls_self(root, mth, self.self_calls.get(&mth_key).copied().unwrap_or(false));
		}
	}

	/// Java `public void visitUsageData(IUsageInfoVisitor visitor)`.
	fn visit_usage_data(&self, root: &RootNode, visitor: Shared<dyn IUsageInfoVisitor>) {
		self.cls_deps.visit(|cls, deps| {
			let list = sorted_list(root, deps, ClassNode::compare_to);
			visitor.get().visit_class_deps(cls.id, &list);
		});
		self.cls_usage.visit(|cls, deps| {
			let list = sorted_list(root, deps, ClassNode::compare_to);
			visitor.get().visit_class_usage(cls.id, &list);
		});
		self.cls_use_in_mth.visit(|cls, methods| {
			let list = self.resolve_mth_list(root, &sorted_list(root, methods, MethodNode::compare_to));
			visitor.get().visit_class_use_in_methods(cls.id, &list);
		});
		self.field_usage.visit(|field, methods| {
			let list = self.resolve_mth_list(root, &sorted_list(root, methods, MethodNode::compare_to));
			visitor.get().visit_fields_usage(field.id, &list);
		});
		self.mth_usage.visit(|mth, methods| {
			let list = self.resolve_mth_list(root, &sorted_list(root, methods, MethodNode::compare_to));
			visitor.get().visit_methods_usage(mth.id, &list);
		});
		self.mth_uses.visit(|mth, methods| {
			let list = self.resolve_mth_list(root, &sorted_list(root, methods, MethodNode::compare_to));
			visitor.get().visit_methods_uses(mth.id, &list);
		});
		self.unresolved_mth_usage.visit(|mth, unresolved_methods| {
			let list = sorted_list(root, unresolved_methods, MethodInfo::compare_to);
			visitor.get().visit_unresolved_methods_usage(mth.id, &list);
		});
		for (mth, &self_call) in self.self_calls.iter() {
			visitor.get().visit_is_self_call(mth.id, self_call);
		}
		visitor.get().visit_complete();
	}
}
