// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/ClassNode.java

//! Java `public class ClassNode extends NotificationAttrNode implements ILoadable, ICodeNode,
//! IPackageUpdate, Comparable<ClassNode>`.
//!
//! TYPES.tsv: scope `root`, Rust type `ClassId` (arena node in `root.arenas.classes`). Every field
//! is root scope (OWNERSHIP.tsv), so members reading only root data are associated functions taking
//! `root` + `this: ClassId` (PORTING.md "Calling convention"). Members that load/unload method
//! bodies (`load`, `unload`, `deepUnload`, `unloadCode`) or run the decompilation pipeline
//! (`decompile*`, `getCode`, `reloadCode`) take `cx`: the class's unit is `cx.unit`.
//!
//! The Java `root` field is the `root` parameter (OWNERSHIP.tsv `/*&RootNode param*/`).
//!
//! Constructors need the node's own ID (`PackageNode.getForClass(root, pkg, this)`,
//! `FieldNode.build(this, ..)`), so they predict the ID of the next arena slot, run the Java
//! constructor body around the allocation, and return the `ClassId` (Java `new`).
//!
//! `deepUnload` → `load(clsData, true)` builds new Method/Field nodes; per `DIVERGENCES.md` the
//! fresh nodes are moved into the old `MethodId`/`FieldId` slots (`reuse_*_slots` below), paired by
//! their interned `FieldInfo`/`MethodInfo`.

use std::any::Any;
use std::cell::RefCell;
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};

use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;
use jadx_input_api::api::plugins::input::data::attributes::types::annotation_default_attr::AnnotationDefaultAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::annotation_default_class_attr::AnnotationDefaultClassAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::inner_classes_attr::InnerClassesAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::source_file_attr::SourceFileAttr;
use jadx_input_api::api::plugins::input::data::i_class_data::IClassData;
use jadx_input_api::api::plugins::input::data::i_field_data::IFieldData;
use jadx_input_api::api::plugins::input::data::i_method_data::IMethodData;
use jadx_input_api::api::plugins::input::data::impl_::list_consumer::ListConsumer;

use crate::api::data::i_rename_node::IRenameNode;
use crate::api::decompilation_mode::DecompilationMode;
use crate::api::i_code_cache::ICodeCache;
use crate::api::i_code_info::{self, ICodeInfo};
use crate::api::i_code_writer::ICodeWriter;
use crate::api::impl_::simple_code_info::SimpleCodeInfo;
use crate::api::impl_::simple_code_writer::SimpleCodeWriter;
use crate::api::java_class::JavaClass;
use crate::api::metadata::annotations::node_declare_ref::NodeDeclareRef;
use crate::api::metadata::annotations::var_ref::VarRef;
use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::api::metadata::i_code_metadata::ICodeMetadata;
use crate::api::metadata::impl_::code_metadata_storage::CodeMetadataStorage;
use crate::api::usage::i_usage_info_cache::IUsageInfoCache;
use crate::api::usage::i_usage_info_data::IUsageInfoData;
use crate::core::consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::attr_node::forward_attribute_node;
use crate::core::dex::attributes::attribute_storage;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::attributes::nodes::inlined_attr::InlinedAttr;
use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
use crate::core::dex::info::access_info::{AFType, AccessInfo};
use crate::core::dex::info::class_info::{self, ClassInfo};
use crate::core::dex::info::const_storage::ConstStorage;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::nodes::field_node::{self, FieldNode};
use crate::core::dex::nodes::i_code_node::ICodeNode;
use crate::core::dex::nodes::i_dex_node::IDexNode;
use crate::core::dex::nodes::i_field_info_ref::FieldInfoRef;
use crate::core::dex::nodes::i_loadable::ILoadable;
use crate::core::dex::nodes::i_package_update::IPackageUpdate;
use crate::core::dex::nodes::i_usage_info_node::IUsageInfoNode;
use crate::core::dex::nodes::load_stage::LoadStage;
use crate::core::dex::nodes::method_node::{self, MethodNode};
use crate::core::dex::nodes::package_node;
use crate::core::dex::nodes::process_state::ProcessState;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::nodes::utils::type_utils::TypeUtils;
use crate::core::process_class::ProcessClass;
use crate::core::utils::exceptions::jadx_runtime_exception::{self, JADX_RUNTIME_EXCEPTION};
use crate::core::utils::list_utils;
use crate::core::utils::utils;
use crate::ir::arena::ArenaId;
use crate::ir::context::{Attr, Ctx, JavaToStringRoot};
use crate::ir::{ArgId, AttrRef, ClassId, ClassInfoId, FieldId, FieldInfoId, MethodId, MethodInfoId, PackageId, Shared};
use crate::java::exceptions::{java_try, throw, JavaThrowable, EXCEPTION, STACK_OVERFLOW_ERROR};
use crate::java::util::LinkedHashSet;
use crate::java::{JList, JStr, JStrBuilder, JavaBoxed, JavaHash};

// Java `private static final Logger LOG`: tracing backend, no per-class state.

// Java `private static final Object DECOMPILE_WITH_MODE_SYNC = new Object();`: monitor only
// (single-threaded port, PORTING.md "synchronized").

/// Element of a Java `Set<ClassNode>` (`getInnerAndInlinedClassesRecursive` fills a
/// `LinkedHashSet<ClassNode>`), keyed by `ClassNode.equals` / `hashCode` (PORTING.md "XKey").
/// Java's `equals`: same node, else `clsInfo.equals(other.clsInfo)` = same `ClassInfo` or equal
/// `ClassInfo.type`; `hashCode` = `clsInfo.hashCode()` (`type.hashCode()`). `clsInfo` and its `type`
/// are final, so the key never changes while held.
#[derive(Clone)]
pub struct ClassNodeKey {
	pub id: ClassId,
	cls_info: ClassInfoId,
	type_: ArgType,
	hash: i32,
}

impl ClassNodeKey {
	pub fn of(root: &RootNode, id: ClassId) -> ClassNodeKey {
		let cls_info = root.arenas.classes[id].cls_info;
		ClassNodeKey {
			id,
			cls_info,
			type_: ClassInfo::get_type(root, cls_info).clone(),
			hash: ClassInfo::java_hash(root, cls_info),
		}
	}
}

impl PartialEq for ClassNodeKey {
	fn eq(&self, other: &ClassNodeKey) -> bool {
		if self.id == other.id {
			return true;
		}
		if self.cls_info == other.cls_info {
			return true;
		}
		self.type_ == other.type_
	}
}

impl Eq for ClassNodeKey {}

impl JavaHash for ClassNodeKey {
	fn java_hash(&self) -> i32 {
		self.hash
	}
}

/// `LinkedHashSet` (indexmap) needs std `Hash`; it hashes the Java `hashCode`, consistent with
/// `PartialEq` above.
impl Hash for ClassNodeKey {
	fn hash<H: Hasher>(&self, state: &mut H) {
		state.write_i32(self.hash);
	}
}

/// Java `public class ClassNode extends NotificationAttrNode ...`.
pub struct ClassNode {
	/// Java `extends NotificationAttrNode` (embedded base).
	pub notification_attr_node: NotificationAttrNode,

	// Java `private final RootNode root;`: the `root` parameter (OWNERSHIP.tsv).
	/// Java `private final IClassData clsData;` (null for classes created by jadx).
	pub(crate) cls_data: Option<Shared<dyn IClassData>>,

	/// Java `private final ClassInfo clsInfo;`
	pub(crate) cls_info: ClassInfoId,
	/// Java `private PackageNode packageNode;`
	pub(crate) package_node: PackageId,
	/// Java `private AccessInfo accessFlags;`
	pub(crate) access_flags: Option<AccessInfo>,
	/// Java `private ArgType superClass;`
	pub(crate) super_class: Option<ArgType>,
	/// Java `private List<ArgType> interfaces;`
	pub(crate) interfaces: Option<JList<ArgType>>,
	/// Java `private List<ArgType> generics = Collections.emptyList();`
	pub(crate) generics: JList<ArgType>,
	/// Java `private String inputFileName;`
	pub(crate) input_file_name: Option<JStr>,

	/// Java `private List<MethodNode> methods;`
	pub(crate) methods: Option<JList<MethodId>>,
	/// Java `private List<FieldNode> fields;`
	pub(crate) fields: JList<FieldId>,
	/// Java `private List<ClassNode> innerClasses = Collections.emptyList();`
	pub(crate) inner_classes: JList<ClassId>,

	/// Java `private List<ClassNode> inlinedClasses = Collections.emptyList();`
	pub(crate) inlined_classes: JList<ClassId>,

	// store smali
	/// Java `private String smali;`
	pub(crate) smali: Option<JStr>,
	// store parent for inner classes or 'this' otherwise
	/// Java `private ClassNode parentClass = this;`
	pub(crate) parent_class: ClassId,

	/// Java `private volatile ProcessState state = ProcessState.NOT_LOADED;`
	pub(crate) state: ProcessState,
	/// Java `private LoadStage loadStage = LoadStage.NONE;`
	pub(crate) load_stage: LoadStage,

	/// Top level classes used in this class (only for top level classes, empty for inners)
	pub(crate) dependencies: JList<ClassId>,
	/// Top level classes needed for code generation stage
	pub(crate) codegen_deps: JList<ClassId>,
	/// Classes which uses this class
	pub(crate) use_in: JList<ClassId>,
	/// Methods which uses this class (by instructions only, definition is excluded)
	pub(crate) use_in_mth: JList<MethodId>,

	// cache maps
	/// Java `private Map<MethodInfo, MethodNode> mthInfoMap = Collections.emptyMap();`
	/// Lookup-only (only `searchMethod` reads it, never iterated), so Java's iteration order
	/// doesn't matter and a plain map is used. `MethodInfo` is interned (`InfoStorage`), so
	/// `MethodInfoId` equality is `MethodInfo.equals`.

	/// Java `private JavaClass javaNode;`
	pub(crate) java_node: Option<JavaClass>,
}

/// `DIVERGENCES.md` (`ClassNode.deepUnload` → `load(clsData, true)`): the freshly built nodes are
/// moved into the old slots so holders of the old IDs see the fresh node. Java pairs nothing (it
/// makes new objects); here each new node takes the slot of the not-yet-paired old node with the
/// same interned `FieldInfo` (ID equality = the same member). A new node with no old twin keeps its
/// own new slot (Java's behavior: a new object). The result keeps the new list's order.
fn reuse_field_slots(root: &mut RootNode, old: &[FieldId], new: JList<FieldId>) -> JList<FieldId> {
	let mut used: Vec<bool> = vec![false; old.len()];
	let mut result: JList<FieldId> = JList::with_capacity(new.len());
	for n in new.into_items() {
		let info = FieldNode::get_field_info(root, n);
		let pos = (0..old.len()).find(|&i| !used[i] && FieldNode::get_field_info(root, old[i]) == info);
		match pos {
			Some(i) => {
				used[i] = true;
				let o = old[i];
				if o != n {
					let (a, b) = root.arenas.fields.get2_mut(o, n);
					std::mem::swap(a, b);
				}
				result.add(o);
			}
			None => result.add(n),
		}
	}
	result
}

/// Method twin of `reuse_field_slots` (paired by interned `MethodInfo`).
fn reuse_method_slots(root: &mut RootNode, old: &[MethodId], new: JList<MethodId>) -> JList<MethodId> {
	let mut used: Vec<bool> = vec![false; old.len()];
	let mut result: JList<MethodId> = JList::with_capacity(new.len());
	for n in new.into_items() {
		let info = MethodNode::get_method_info(root, n);
		let pos = (0..old.len()).find(|&i| !used[i] && MethodNode::get_method_info(root, old[i]) == info);
		match pos {
			Some(i) => {
				used[i] = true;
				let o = old[i];
				if o != n {
					let (a, b) = root.arenas.methods.get2_mut(o, n);
					std::mem::swap(a, b);
				}
				result.add(o);
			}
			None => result.add(n),
		}
	}
	result
}

impl ClassNode {
	/// Java `public ClassNode(RootNode root, IClassData cls)`.
	/// Allocates the node in `root.arenas.classes` (Java `new`) and returns its ID. `IClassData` is
	/// an identity interface passed as a `Shared` handle (callers pass their handle).
	pub fn new_root_node_i_class_data(root: &mut RootNode, cls: Shared<dyn IClassData>) -> ClassId {
		// The constructor hands `this` out before the object exists in the arena: the ID is the
		// next slot, allocated below before anything reads the node.
		let this = ClassId::from_index(root.arenas.classes.len());
		// PORTING.md §32 D1: the temporary type is handed over (`from_type_owned`).
		let cls_info = class_info::from_type_owned(root, arg_type::object(&cls.get_ref().get_type()));
		let pkg = ClassInfo::get_package(root, cls_info);
		let package_node = package_node::get_for_class(root, &pkg, this);
		let cls_data: Shared<dyn IClassData> = cls.get_ref().copy();
		let id = root.arenas.classes.alloc(ClassNode {
			notification_attr_node: NotificationAttrNode::new(),
			cls_data: Some(cls_data.clone()),
			cls_info,
			package_node,
			access_flags: None,
			super_class: None,
			interfaces: None,
			generics: JList::empty_list(),
			input_file_name: None,
			methods: None,
			// JAVA: `fields` is null until `load` assigns it (OWNERSHIP.tsv: non-null, constructor
			// always assigns); nothing reads it before that.
			fields: JList::new(),
			inner_classes: JList::empty_list(),
			inlined_classes: JList::empty_list(),
			smali: None,
			parent_class: this,
			state: ProcessState::NOT_LOADED,
			load_stage: LoadStage::NONE,
			dependencies: JList::empty_list(),
			codegen_deps: JList::empty_list(),
			use_in: JList::empty_list(),
			use_in_mth: JList::empty_list(),
			java_node: None,
		});
		assert_eq!(id, this, "ClassNode slot prediction");
		ClassNode::load_i_class_data_boolean(root, this, &cls_data, false);
		this
	}

	/// Java `private void load(IClassData cls, boolean reloading)`.
	/// Each read of `cls` takes its own shared guard (`IClassData` methods are `&self`), so callees
	/// that reach this class's `clsData` again (`restoreUsageData`, ...) are not blocked.
	fn load_i_class_data_boolean(root: &mut RootNode, this: ClassId, cls: &Shared<dyn IClassData>, reloading: bool) {
		let r = java_try(|| {
			// JAVA: addAttrs(cls.getAttributes());
			let attrs: Vec<AttrRef<dyn Attr>> =
				cls.get_ref().get_attributes().iter().cloned().map(attribute_storage::from_input_attr).collect();
			root.arenas.classes[this].add_attrs(&attrs);
			let access_flags = AccessInfo::new(ClassNode::get_access_flags_i_class_data(root, this, &*cls.get_ref()), AFType::CLASS);
			root.arenas.classes[this].access_flags = Some(access_flags);
			let mut super_class = ClassNode::check_super_type(root, this, &*cls.get_ref());
			let mut interfaces = utils::collection_map(&cls.get_ref().get_interfaces_types(), |t| arg_type::object(t));
			// PORTING.md §32 D1: one shared copy of each class name (the types are new objects).
			if let Some(t) = super_class.as_mut() {
				root.get_info_storage_mut().dedup_arg_type(t);
			}
			root.get_info_storage_mut().dedup_arg_types(interfaces.elements_in_place());
			root.arenas.classes[this].super_class = super_class;
			root.arenas.classes[this].interfaces = Some(interfaces);
			let input_file_name = cls.get_ref().get_input_file_name();
			ClassNode::set_input_file_name(root, this, input_file_name);

			// Both consumers build nodes into `root` while `visitFieldsAndMethods` drives them.
			let (new_fields, new_methods) = {
				let root_cell: RefCell<&mut RootNode> = RefCell::new(&mut *root);
				let mut fields_consumer: ListConsumer<'_, Shared<dyn IFieldData>, FieldId> =
					ListConsumer::new(Box::new(|fld: Shared<dyn IFieldData>| {
						field_node::build(&mut **root_cell.borrow_mut(), this, &*fld.get())
					}));
				let mut methods_consumer: ListConsumer<'_, Shared<dyn IMethodData>, MethodId> =
					ListConsumer::new(Box::new(|mth: Shared<dyn IMethodData>| {
						method_node::build(&mut **root_cell.borrow_mut(), this, &*mth.get())
					}));
				cls.get_ref().visit_fields_and_methods(&mut fields_consumer, &mut methods_consumer);
				(fields_consumer.into_result(), methods_consumer.into_result())
			};
			let (fields, methods) = if reloading {
				let old_fields: Vec<FieldId> = root.arenas.classes[this].fields.to_vec();
				let old_methods: Vec<MethodId> =
					root.arenas.classes[this].methods.as_deref().map(|m| m.to_vec()).unwrap_or_default();
				(
					reuse_field_slots(root, &old_fields, new_fields),
					reuse_method_slots(root, &old_methods, new_methods),
				)
			} else {
				(new_fields, new_methods)
			};
			root.arenas.classes[this].fields = fields;
			root.arenas.classes[this].methods = Some(methods);
			if reloading {
				ClassNode::restore_usage_data(root, this);
			}
			let fields: Vec<FieldId> = root.arenas.classes[this].fields.to_vec();
			ClassNode::init_static_values(root, this, &fields);
			process_attributes(root, this);
			process_special_classes(root, this);
			// Java `buildCache()` (fills `mthInfoMap`): not kept in this port, see `search_method`.

			// TODO: implement module attribute parsing
			let is_module_info = root.arenas.classes[this]
				.access_flags
				.as_ref()
				.expect("NPE: ClassNode.accessFlags is null")
				.is_module_info();
			if is_module_info {
				root.arenas.classes[this].notification_attr_node.add_warn_comment_string(JStr::from("Modules not supported yet"));
			}
			Ok(())
		});
		match r {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let cls_info = root.arenas.classes[this].cls_info;
				let mut msg = JStrBuilder::new();
				msg.append_str("Error decode class: ");
				msg.append(&ClassInfo::to_jstring(root, cls_info));
				throw(jadx_runtime_exception::new_string_throwable(Some(msg.build()), Some(e)));
			}
			Err(e) => throw(e),
		}
	}

	/// Java `private void restoreUsageData()`.
	fn restore_usage_data(root: &mut RootNode, this: ClassId) {
		let usage_info_cache: Shared<dyn IUsageInfoCache> = root.get_args().get_usage_info_cache();
		let usage_info_data: Option<Shared<dyn IUsageInfoData>> = usage_info_cache.get().get(root);
		if let Some(usage_info_data) = usage_info_data {
			usage_info_data.get().apply_for_class(root, this);
		} else {
			tracing::warn!("Can't restore usage data for class: {}", ClassNode::to_jstring(root, this).to_string_lossy());
		}
	}

	/// Java `private ArgType checkSuperType(IClassData cls)`.
	fn check_super_type(root: &RootNode, this: ClassId, cls: &dyn IClassData) -> Option<ArgType> {
		let super_type = cls.get_super_type();
		match super_type {
			None => {
				let cls_info = root.arenas.classes[this].cls_info;
				if ClassInfo::get_type(root, cls_info).get_object() == JStr::from(consts::CLASS_OBJECT) {
					// java.lang.Object don't have super class
					return None;
				}
				if root.arenas.classes[this]
					.access_flags
					.as_ref()
					.expect("NPE: ClassNode.accessFlags is null")
					.is_module_info()
				{
					// module-info also don't have super class
					return None;
				}
				let mut msg = JStrBuilder::new();
				msg.append_str("No super class in ");
				msg.append(&ClassInfo::get_type(root, cls_info).to_jstring());
				throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
			}
			Some(super_type) => Some(arg_type::object(&super_type)),
		}
	}

	/// Java `public void updateGenericClsData(List<ArgType> generics, ArgType superClass, List<ArgType> interfaces)`.
	pub fn update_generic_cls_data(
		root: &mut RootNode,
		this: ClassId,
		generics: JList<ArgType>,
		super_class: Option<ArgType>,
		interfaces: JList<ArgType>,
	) {
		let c = &mut root.arenas.classes[this];
		c.generics = generics;
		c.super_class = super_class;
		c.interfaces = Some(interfaces);
	}
}

/// Java `private static void processSpecialClasses(ClassNode cls)`.
fn process_special_classes(root: &mut RootNode, cls: ClassId) {
	if ClassNode::get_name(root, cls) == JStr::from("package-info")
		&& ClassNode::get_fields(root, cls).is_empty()
		&& ClassNode::get_methods(root, cls).is_empty()
	{
		root.arenas.classes[cls].add_a_flag(AFlag::PACKAGE_INFO);
		root.arenas.classes[cls].add_a_flag(AFlag::DONT_RENAME);
	}
}

/// Java `private static void processAttributes(ClassNode cls)`.
fn process_attributes(root: &mut RootNode, cls: ClassId) {
	// move AnnotationDefault from cls to methods (dex specific)
	let def_attr: Option<AttrRef<AnnotationDefaultClassAttr>> =
		root.arenas.classes[cls].get::<AnnotationDefaultClassAttr>(&jadx_attr_type::ANNOTATION_DEFAULT_CLASS);
	if let Some(def_attr) = def_attr {
		root.arenas.classes[cls].remove_i_jadx_attr_type(&jadx_attr_type::ANNOTATION_DEFAULT_CLASS);
		// The entries are read from the attribute's map in its iteration order; the map is not
		// modified by the loop body.
		let entries: Vec<(JStr, EncodedValue)> =
			def_attr.get().get_values().iter().map(|(k, v)| (k.clone(), v.clone())).collect();
		for (key, value) in entries {
			let mth = ClassNode::search_method_by_short_name(root, cls, &key);
			if let Some(mth) = mth {
				let attr: AttrRef<dyn Attr> = Shared::new(AnnotationDefaultAttr::new(value)).upcast(|a| a as _);
				root.arenas.methods[mth].add_attr_i_jadx_attribute(attr);
			} else {
				let mut msg = JStrBuilder::new();
				msg.append_str("Method from annotation default annotation not found: ");
				msg.append(&key);
				root.arenas.classes[cls].notification_attr_node.add_warn_comment_string(msg.build());
			}
		}
	}

	// check source file attribute
	if !ClassNode::check_source_filename_attr(root, cls) {
		root.arenas.classes[cls].remove_i_jadx_attr_type(&jadx_attr_type::SOURCE_FILE);
	}
}

impl ClassNode {
	/// Java `private int getAccessFlags(IClassData cls)`.
	fn get_access_flags_i_class_data(root: &RootNode, this: ClassId, cls: &dyn IClassData) -> i32 {
		let inner_classes_attr: Option<AttrRef<InnerClassesAttr>> =
			root.arenas.classes[this].get::<InnerClassesAttr>(&jadx_attr_type::INNER_CLASSES);
		if let Some(inner_classes_attr) = inner_classes_attr {
			let attr = inner_classes_attr.get();
			let inner_cls_info = attr.get_map().get(&Some(cls.get_type()));
			if let Some(inner_cls_info) = inner_cls_info {
				return inner_cls_info.get_access_flags();
			}
		}
		cls.get_access_flags()
	}
}

/// Java `public static ClassNode addSyntheticClass(RootNode root, String name, int accessFlags)`.
pub fn add_synthetic_class_root_node_string_int(root: &mut RootNode, name: &JStr, access_flags: i32) -> ClassId {
	let cls_info = class_info::from_name(root, name);
	let exist_cls: Option<ClassId> = root.resolve_class_class_info(cls_info);
	if exist_cls.is_some() {
		let mut msg = JStrBuilder::new();
		msg.append_str("Class already exist: ");
		msg.append(name);
		throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
	}
	add_synthetic_class_root_node_class_info_int(root, cls_info, access_flags)
}

/// Java `public static ClassNode addSyntheticClass(RootNode root, ClassInfo clsInfo, int accessFlags)`.
pub fn add_synthetic_class_root_node_class_info_int(root: &mut RootNode, cls_info: ClassInfoId, access_flags: i32) -> ClassId {
	let cls = ClassNode::new_root_node_class_info_int(root, cls_info, access_flags);
	root.arenas.classes[cls].add_a_flag(AFlag::SYNTHETIC);
	ClassNode::set_input_file_name(root, cls, JStr::from("synthetic"));
	ClassNode::set_state(root, cls, ProcessState::PROCESS_COMPLETE);
	root.add_class_node(cls);
	cls
}

impl ClassNode {
	/// Create empty class
	/// Java `private ClassNode(RootNode root, ClassInfo clsInfo, int accessFlags)`.
	/// Allocates the node in `root.arenas.classes` (Java `new`) and returns its ID.
	fn new_root_node_class_info_int(root: &mut RootNode, cls_info: ClassInfoId, access_flags: i32) -> ClassId {
		let this = ClassId::from_index(root.arenas.classes.len());
		let pkg = ClassInfo::get_package(root, cls_info);
		let package_node = package_node::get_for_class(root, &pkg, this);
		let id = root.arenas.classes.alloc(ClassNode {
			notification_attr_node: NotificationAttrNode::new(),
			cls_data: None,
			cls_info,
			package_node,
			access_flags: Some(AccessInfo::new(access_flags, AFType::CLASS)),
			super_class: None,
			interfaces: Some(JList::new()),
			generics: JList::empty_list(),
			input_file_name: None,
			methods: Some(JList::new()),
			fields: JList::new(),
			inner_classes: JList::empty_list(),
			inlined_classes: JList::empty_list(),
			smali: None,
			parent_class: this,
			state: ProcessState::NOT_LOADED,
			load_stage: LoadStage::NONE,
			dependencies: JList::empty_list(),
			codegen_deps: JList::empty_list(),
			use_in: JList::empty_list(),
			use_in_mth: JList::empty_list(),
			java_node: None,
		});
		assert_eq!(id, this, "ClassNode slot prediction");
		this
	}

	/// Java `private void initStaticValues(List<FieldNode> fields)`.
	fn init_static_values(root: &mut RootNode, _this: ClassId, fields: &[FieldId]) {
		if fields.is_empty() {
			return;
		}
		// bytecode can omit field initialization to 0 (of any type)
		// add explicit init to all static final fields
		// incorrect initializations will be removed if assign found in class init
		for &fld in fields {
			let acc_flags = FieldNode::get_access_flags(root, fld);
			if acc_flags.is_static()
				&& acc_flags.is_final()
				&& root.arenas.fields[fld].get::<EncodedValue>(&jadx_attr_type::CONSTANT_VALUE).is_none()
			{
				let attr: AttrRef<dyn Attr> = Shared::new(EncodedValue::null()).upcast(|a| a as _);
				root.arenas.fields[fld].add_attr_i_jadx_attribute(attr);
			}
		}
	}

	/// Java `private boolean checkSourceFilenameAttr()`.
	fn check_source_filename_attr(root: &RootNode, this: ClassId) -> bool {
		let source_file_attr: Option<AttrRef<SourceFileAttr>> =
			root.arenas.classes[this].get::<SourceFileAttr>(&jadx_attr_type::SOURCE_FILE);
		let source_file_attr = match source_file_attr {
			None => return true,
			Some(a) => a,
		};
		// Java `fileName.endsWith(".java")` (ClassNode.java:269) NPEs when fileName is null.
		let mut file_name: JStr = source_file_attr
			.get()
			.get_file_name()
			.expect("NPE: ClassNode.java:269: fileName.endsWith")
			.clone();
		if file_name.ends_with(&JStr::from(".java")) {
			file_name = file_name.substring(0, (file_name.len_utf16() as i32).wrapping_sub(5));
		}
		if file_name.is_empty() || file_name == JStr::from("SourceFile") {
			return false;
		}
		// JAVA: `clsInfo != null` always true — OWNERSHIP.tsv ClassNode.clsInfo non-null
		{
			let cls_info = root.arenas.classes[this].cls_info;
			let name = ClassInfo::get_short_name(root, cls_info);
			if file_name == name {
				return false;
			}
			let mut parent_cls: Option<ClassInfoId> = ClassInfo::get_parent_class(root, cls_info);
			while let Some(p) = parent_cls {
				let parent_name = ClassInfo::get_short_name(root, p);
				if parent_name == file_name || parent_name.starts_with(&file_name.concat(&JStr::from("$"))) {
					return false;
				}
				parent_cls = ClassInfo::get_parent_class(root, p);
			}
			let dollar = JStr::from("$");
			if file_name.contains(&dollar) && file_name.ends_with(&dollar.concat(&name)) {
				return false;
			}
			if name.contains(&dollar) && name.starts_with(&file_name) {
				return false;
			}
		}
		true
	}

	/// Java `public boolean checkProcessed()`.
	pub fn check_processed(root: &RootNode, this: ClassId) -> bool {
		let top = ClassNode::get_top_parent_class(root, this);
		ClassNode::get_state(root, top).is_process_complete()
	}

	/// Java `public void ensureProcessed()`.
	pub fn ensure_processed(root: &RootNode, this: ClassId) {
		if !ClassNode::check_processed(root, this) {
			let top_parent_class = ClassNode::get_top_parent_class(root, this);
			let mut sb = JStrBuilder::new();
			sb.append_str("Expected class to be processed at this point,");
			sb.append_str(" class: ");
			sb.append(&ClassNode::to_jstring(root, top_parent_class));
			sb.append_str(", state: ");
			sb.append(&ClassNode::get_state(root, top_parent_class).to_jstring());
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
		}
	}

	/// Java `public ICodeInfo decompile()`.
	pub fn decompile(cx: &mut Ctx<'_>, this: ClassId) -> Shared<dyn ICodeInfo> {
		ClassNode::decompile_boolean(cx, this, true)
	}

	/// WARNING: Slow operation! Use with caution!
	/// Java `public ICodeInfo decompileWithMode(DecompilationMode mode)`.
	pub fn decompile_with_mode(cx: &mut Ctx<'_>, this: ClassId, mode: DecompilationMode) -> Shared<dyn ICodeInfo> {
		match mode {
			DecompilationMode::AUTO | DecompilationMode::RESTRUCTURE => ClassNode::decompile_boolean(cx, this, true),

			DecompilationMode::SIMPLE | DecompilationMode::FALLBACK => {
				// JAVA: synchronized (DECOMPILE_WITH_MODE_SYNC)
				let r = java_try(|| {
					ClassNode::unload(cx, this);
					// JAVA: root.getProcessClasses().forceGenerateCodeForMode(this, mode)
					let code: Option<Shared<dyn ICodeInfo>> = ProcessClass::force_generate_code_for_mode(cx, this, mode);
					Ok(utils::get_or_else(code, i_code_info::empty()))
				});
				// finally
				ClassNode::unload(cx, this);
				match r {
					Ok(code) => code,
					Err(e) => throw(e),
				}
			} // JAVA: `default: throw new JadxRuntimeException("Unknown mode: " + mode)` unreachable —
			  // the four DecompilationMode constants are matched above.
		}
	}

	/// Java `public ICodeInfo getCode()`.
	pub fn get_code(cx: &mut Ctx<'_>, this: ClassId) -> Shared<dyn ICodeInfo> {
		ClassNode::decompile_boolean(cx, this, true)
	}

	/// Java `public ICodeInfo reloadCode()`.
	pub fn reload_code(cx: &mut Ctx<'_>, this: ClassId) -> Shared<dyn ICodeInfo> {
		cx.root.arenas.classes[this].add_a_flag(AFlag::CLASS_DEEP_RELOAD);
		ClassNode::decompile_boolean(cx, this, false)
	}

	/// Java `public void unloadCode()`.
	pub fn unload_code(cx: &mut Ctx<'_>, this: ClassId) {
		if cx.root.arenas.classes[this].state == ProcessState::NOT_LOADED {
			return;
		}
		cx.root.arenas.classes[this].add_a_flag(AFlag::CLASS_UNLOADED);
		ClassNode::unload_from_cache(cx.root, this);
		ClassNode::deep_unload(cx, this);
	}

	/// Java `public void deepUnload()`.
	pub fn deep_unload(cx: &mut Ctx<'_>, this: ClassId) {
		let cls_data = cx.root.arenas.classes[this].cls_data.clone();
		let cls_data = match cls_data {
			None => {
				// manually added class
				return;
			}
			Some(d) => d,
		};
		cx.root.arenas.classes[this].clear_attributes();
		ClassNode::unload(cx, this);
		// JAVA: root().getConstValues().removeForClass(this)
		ConstStorage::remove_for_class(cx.root, this);
		ClassNode::load_i_class_data_boolean(cx.root, this, &cls_data, true);

		let inner_classes: Vec<ClassId> = cx.root.arenas.classes[this].inner_classes.to_vec();
		for inner in inner_classes {
			ClassNode::deep_unload(cx, inner);
		}
	}

	/// Java `public void unloadFromCache()`.
	pub fn unload_from_cache(root: &mut RootNode, this: ClassId) {
		if ClassNode::is_inner(root, this) {
			return;
		}
		let code_cache: Shared<dyn ICodeCache> = root.get_code_cache();
		let raw_name = ClassNode::get_raw_name(root, this);
		code_cache.get().remove(&raw_name);
	}

	/// Java `private synchronized ICodeInfo decompile(boolean searchInCache)`.
	fn decompile_boolean(cx: &mut Ctx<'_>, this: ClassId, search_in_cache: bool) -> Shared<dyn ICodeInfo> {
		// JAVA: synchronized(this)
		if ClassNode::is_inner(cx.root, this) {
			return i_code_info::empty();
		}
		let code_cache: Shared<dyn ICodeCache> = cx.root.get_code_cache();
		let cls_raw_name = ClassNode::get_raw_name(cx.root, this);
		if search_in_cache {
			let code: Shared<dyn ICodeInfo> = code_cache.get().get(&cls_raw_name);
			if !code.ptr_eq(&i_code_info::empty()) {
				return code;
			}
		}
		let code_info = ClassNode::generate_class_code(cx, this);
		if !code_info.ptr_eq(&i_code_info::empty()) {
			code_cache.get().add(&cls_raw_name, code_info.clone());
		}
		code_info
	}

	/// Java `private ICodeInfo generateClassCode()`.
	fn generate_class_code(cx: &mut Ctx<'_>, this: ClassId) -> Shared<dyn ICodeInfo> {
		let r = java_try(|| {
			if consts::DEBUG {
				// JAVA: LOG.debug("Decompiling class: {}", this);
				unreachable!("DEBUG-only (Consts.DEBUG = false): ClassNode.java:403");
			}
			// JAVA: root.getProcessClasses().generateCode(this)
			let code_info: Shared<dyn ICodeInfo> = ProcessClass::generate_code(cx, this);
			process_definition_annotations(cx.root, &code_info);
			Ok(code_info)
		});
		match r {
			Ok(code_info) => code_info,
			Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&EXCEPTION) => {
				ClassNode::add_error(cx.root, this, JStr::from("Code generation failed"), e.clone());
				let code: Shared<dyn ICodeInfo> =
					Shared::new(SimpleCodeInfo::new(utils::get_stack_trace_throwable(&e))).upcast(|a| a as _);
				code
			}
			Err(e) => throw(e),
		}
	}
}

/// Save node definition positions found in code
/// Java `private static void processDefinitionAnnotations(ICodeInfo codeInfo)`.
/// Takes `root` because `ICodeNodeRef.setDefPosition` writes the node's arena slot.
fn process_definition_annotations(root: &mut RootNode, code_info: &Shared<dyn ICodeInfo>) {
	let metadata: Shared<dyn ICodeMetadata> = code_info.get().get_code_metadata();
	// JAVA: Map<Integer, ICodeAnnotation> annotations = codeInfo.getCodeMetadata().getAsMap();
	// (live view of the metadata's map; iterated in the map's order). A non-empty map is always
	// `CodeMetadataStorage.build`'s navMap (reversed comparator), so Java's entrySet() walks keys
	// descending: Rust keys are natural ascending, hence `.rev()` (a node declared twice keeps the
	// smallest position, as in Java).
	let entries: Vec<(i32, Shared<dyn ICodeAnnotation>)> = {
		let md = metadata.get();
		let annotations = md.get_as_map();
		if annotations.is_empty() {
			return;
		}
		annotations.iter().rev().map(|(k, v)| (*k, v.clone())).collect()
	};
	for (key, ann) in entries {
		let ann_type = ann.get().get_ann_type();
		if ann_type == AnnType::DECLARATION {
			let declare_ref: Shared<NodeDeclareRef> = ann
				.downcast::<NodeDeclareRef>(|a| a as &dyn Any)
				.expect("ClassCastException: ICodeAnnotation cannot be cast to NodeDeclareRef");
			let pos = key;
			declare_ref.get().set_def_pos(pos);
			let node = declare_ref.get().get_node().clone();
			node.set_def_position(root, pos);
		}
	}
	// validate var refs
	let root_ref: &RootNode = root;
	// `getAsMap()` returns the live map; `ICodeMetadata` only exposes the read view, so the mutable
	// twin is reached on the concrete class (its only implementor, `CodeMetadataStorage`).
	let storage: Shared<CodeMetadataStorage> = metadata
		.downcast::<CodeMetadataStorage>(|_| unreachable!("Shared::downcast does not call as_any"))
		.expect("ICodeMetadata implementor is not CodeMetadataStorage");
	let mut md = storage.get();
	md.get_as_map_mut().retain(|_, v: &mut Shared<dyn ICodeAnnotation>| {
		let remove = {
			if v.get().get_ann_type() == AnnType::VAR_REF {
				let var_ref: Shared<VarRef> = v
					.downcast::<VarRef>(|a| a as &dyn Any)
					.expect("ClassCastException: ICodeAnnotation cannot be cast to VarRef");
				let var_ref = var_ref.get();
				if var_ref.get_ref_pos() == 0 {
					if tracing::enabled!(tracing::Level::DEBUG) {
						tracing::debug!(
							"Var reference '{}' incorrect (ref pos is zero) and was removed from metadata",
							var_ref.to_jstring(root_ref).to_string_lossy()
						);
					}
					true
				} else {
					false
				}
			} else {
				false
			}
		};
		!remove
	});
}

impl ClassNode {
	/// Java `@Nullable public ICodeInfo getCodeFromCache()`.
	pub fn get_code_from_cache(root: &RootNode, this: ClassId) -> Option<Shared<dyn ICodeInfo>> {
		let code_cache: Shared<dyn ICodeCache> = root.get_code_cache();
		let cls_raw_name = ClassNode::get_raw_name(root, this);
		let code_info: Shared<dyn ICodeInfo> = code_cache.get().get(&cls_raw_name);
		if code_info.ptr_eq(&i_code_info::empty()) {
			return None;
		}
		Some(code_info)
	}

	/// Java `@Override public void load()`.
	pub fn load(cx: &mut Ctx<'_>, this: ClassId) {
		let methods: Vec<MethodId> = ClassNode::get_methods(cx.root, this).to_vec();
		for mth in methods {
			match java_try(|| MethodNode::load(cx, mth)) {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					NotificationAttrNode::add_error(cx.root, mth, JStr::from("Method load error"), e);
				}
				Err(e) => throw(e),
			}
		}
		let inner_classes: Vec<ClassId> = ClassNode::get_inner_classes(cx.root, this).to_vec();
		for inner_cls in inner_classes {
			ClassNode::load(cx, inner_cls);
		}
		ClassNode::set_state(cx.root, this, ProcessState::LOADED);
	}

	/// Java `@Override public void unload()`.
	pub fn unload(cx: &mut Ctx<'_>, this: ClassId) {
		if cx.root.arenas.classes[this].state == ProcessState::NOT_LOADED {
			return;
		}
		// JAVA: synchronized (clsInfo) — decompilation sync
		{
			let methods: Vec<MethodId> = ClassNode::get_methods(cx.root, this).to_vec();
			for m in methods {
				MethodNode::unload(cx, m);
			}
			let inner_classes: Vec<ClassId> = cx.root.arenas.classes[this].inner_classes.to_vec();
			for c in inner_classes {
				ClassNode::unload(cx, c);
			}
			let fields: Vec<FieldId> = cx.root.arenas.classes[this].fields.to_vec();
			for f in fields {
				FieldNode::unload(cx.root, f);
			}
			cx.root.arenas.classes[this].notification_attr_node.line_attr_node.attr_node.unload_attributes();
			ClassNode::set_state(cx.root, this, ProcessState::NOT_LOADED);
			cx.root.arenas.classes[this].load_stage = LoadStage::NONE;
			cx.root.arenas.classes[this].smali = None;
		}
	}

	/// Java `@Nullable public ArgType getSuperClass()`.
	pub fn get_super_class(root: &RootNode, this: ClassId) -> Option<ArgType> {
		root.arenas.classes[this].super_class.clone()
	}

	/// Java `public List<ArgType> getInterfaces()`.
	pub fn get_interfaces(root: &RootNode, this: ClassId) -> &[ArgType] {
		root.arenas.classes[this].interfaces.as_deref().expect("NPE: ClassNode.interfaces is null")
	}

	/// Java `public List<ArgType> getGenericTypeParameters()`.
	pub fn get_generic_type_parameters(root: &RootNode, this: ClassId) -> &[ArgType] {
		&root.arenas.classes[this].generics
	}

	/// Java `public ArgType getType()`.
	pub fn get_type(root: &RootNode, this: ClassId) -> ArgType {
		let c = &root.arenas.classes[this];
		let cls_type = ClassInfo::get_type(root, c.cls_info);
		if !c.generics.is_empty() {
			return arg_type::generic_arg_type_list(cls_type, c.generics.clone());
		}
		cls_type.clone()
	}

	/// Java `public List<MethodNode> getMethods()`.
	pub fn get_methods(root: &RootNode, this: ClassId) -> &[MethodId] {
		root.arenas.classes[this].methods.as_deref().expect("NPE: ClassNode.methods is null")
	}

	/// Java `public List<FieldNode> getFields()`.
	pub fn get_fields(root: &RootNode, this: ClassId) -> &[FieldId] {
		&root.arenas.classes[this].fields
	}

	/// Mutable twin of `get_fields` (Java callers that mutate the returned list).
	pub fn get_fields_mut(root: &mut RootNode, this: ClassId) -> &mut JList<FieldId> {
		&mut root.arenas.classes[this].fields
	}

	/// Java `public void addField(FieldNode fld)`.
	pub fn add_field(root: &mut RootNode, this: ClassId, fld: FieldId) {
		let c = &mut root.arenas.classes[this];
		// JAVA: `fields == null` unreachable — OWNERSHIP.tsv ClassNode.fields non-null
		if c.fields.is_empty() {
			c.fields = JList::with_capacity(1);
		}
		c.fields.add(fld);
	}

	/// Java `public @Nullable IFieldInfoRef getConstField(Object obj)`.
	pub fn get_const_field_object(root: &mut RootNode, this: ClassId, obj: &JavaBoxed) -> Option<FieldInfoRef> {
		ClassNode::get_const_field_object_boolean(root, this, obj, true)
	}

	/// Java `public @Nullable IFieldInfoRef getConstField(Object obj, boolean searchGlobal)`.
	pub fn get_const_field_object_boolean(
		root: &mut RootNode,
		this: ClassId,
		obj: &JavaBoxed,
		search_global: bool,
	) -> Option<FieldInfoRef> {
		// JAVA: root().getConstValues().getConstField(this, obj, searchGlobal)
		ConstStorage::get_const_field(root, this, obj, search_global)
	}

	/// Java `public @Nullable IFieldInfoRef getConstFieldByLiteralArg(LiteralArg arg)`.
	pub fn get_const_field_by_literal_arg(cx: &mut Ctx<'_>, this: ClassId, arg: ArgId) -> Option<FieldInfoRef> {
		// JAVA: root().getConstValues().getConstFieldByLiteralArg(this, arg)
		ConstStorage::get_const_field_by_literal_arg(cx, this, arg)
	}

	/// Java `public FieldNode searchField(FieldInfo field)`.
	pub fn search_field(root: &RootNode, this: ClassId, field: FieldInfoId) -> Option<FieldId> {
		for &f in &root.arenas.classes[this].fields {
			if FieldInfo::java_equals(root, FieldNode::get_field_info(root, f), field) {
				return Some(f);
			}
		}
		None
	}

	/// Java `public FieldNode searchFieldByNameAndType(FieldInfo field)`.
	pub fn search_field_by_name_and_type(root: &RootNode, this: ClassId, field: FieldInfoId) -> Option<FieldId> {
		for &f in &root.arenas.classes[this].fields {
			if FieldInfo::equals_name_and_type(root, FieldNode::get_field_info(root, f), field) {
				return Some(f);
			}
		}
		None
	}

	/// Java `public FieldNode searchFieldByName(String name)`.
	pub fn search_field_by_name(root: &RootNode, this: ClassId, name: &JStr) -> Option<FieldId> {
		for &f in &root.arenas.classes[this].fields {
			if FieldNode::get_name(root, f) == *name {
				return Some(f);
			}
		}
		None
	}

	/// Java `public FieldNode searchFieldByShortId(String shortId)`.
	pub fn search_field_by_short_id(root: &RootNode, this: ClassId, short_id: &JStr) -> Option<FieldId> {
		for &f in &root.arenas.classes[this].fields {
			if FieldInfo::get_short_id(root, FieldNode::get_field_info(root, f)) == *short_id {
				return Some(f);
			}
		}
		None
	}

	/// Java `public MethodNode searchMethod(MethodInfo mth)`.
	pub fn search_method(root: &RootNode, this: ClassId, mth: MethodInfoId) -> Option<MethodId> {
		// Java looks the method up in `mthInfoMap`, filled by `buildCache()` with `HashMap.put` over
		// `methods` (last entry wins). `methods` is assigned only in the constructor and `reload`
		// (ClassNode.java:130/242), immediately before `buildCache()`, and never mutated afterwards,
		// so scanning this class's own `methods` backwards and returning the first match gives the
		// same node without a per-class map. Duplicated classes (same type in two dex files) share
		// every MethodInfoId, so the scan must stay per class.
		let methods = root.arenas.classes[this].methods.as_deref().unwrap_or(&[]);
		methods.iter().rev().copied().find(|&m| MethodNode::get_method_info(root, m) == mth)
	}

	/// Java `public MethodNode searchMethodByShortId(String shortId)`.
	pub fn search_method_by_short_id(root: &RootNode, this: ClassId, short_id: &JStr) -> Option<MethodId> {
		for &m in ClassNode::get_methods(root, this) {
			if *MethodInfo::get_short_id(root, MethodNode::get_method_info(root, m)) == *short_id {
				return Some(m);
			}
		}
		None
	}

	/// Return first method by original short name
	/// Note: methods are not unique by name (class can have several methods with same name but different
	/// signature)
	/// Java `@Nullable public MethodNode searchMethodByShortName(String name)`.
	pub fn search_method_by_short_name(root: &RootNode, this: ClassId, name: &JStr) -> Option<MethodId> {
		for &m in ClassNode::get_methods(root, this) {
			if MethodInfo::get_name(root, MethodNode::get_method_info(root, m)) == *name {
				return Some(m);
			}
		}
		None
	}

	/// Java `@Override public ClassNode getDeclaringClass()`.
	pub fn get_declaring_class(root: &RootNode, this: ClassId) -> Option<ClassId> {
		if ClassNode::is_inner(root, this) {
			Some(root.arenas.classes[this].parent_class)
		} else {
			None
		}
	}

	/// Java `public ClassNode getParentClass()`.
	pub fn get_parent_class(root: &RootNode, this: ClassId) -> ClassId {
		root.arenas.classes[this].parent_class
	}

	/// Java `public void notInner()`.
	pub fn not_inner(root: &mut RootNode, this: ClassId) {
		// Not in Java: the unit holding this class's loaded bodies (see
		// `RootNode::keep_class_unit_on_top_change`).
		let old_unit_top = root.unit_top_class(this);
		let cls_info = root.arenas.classes[this].cls_info;
		ClassInfo::not_inner(root, cls_info);
		root.arenas.classes[this].parent_class = this;
		let new_unit_top = root.unit_top_class(this);
		root.keep_class_unit_on_top_change(old_unit_top, new_unit_top);
	}

	/// Change class name and package (if full name provided)
	/// Leading dot can be used to move to default package.
	/// Package for inner classes can't be changed.
	/// Java `@Override public void rename(String newName)`.
	pub fn rename(root: &mut RootNode, this: ClassId, new_name: JStr) {
		let cls_info = root.arenas.classes[this].cls_info;
		if new_name.index_of_char('.' as u16) == -1 {
			ClassInfo::change_short_name(root, cls_info, Some(&new_name));
			return;
		}
		// full name provided
		let is_inner = ClassInfo::is_inner(root, cls_info);
		let new_cls_info = class_info::from_name_without_cache(root, &new_name, is_inner);
		// change class package
		let new_pkg = ClassInfo::get_package(root, new_cls_info);
		let new_short_name = ClassInfo::get_short_name(root, new_cls_info);
		if ClassInfo::is_inner(root, cls_info) {
			if new_pkg != ClassInfo::get_package(root, cls_info) {
				let mut msg = JStrBuilder::new();
				msg.append_str("Can't change package for inner class: ");
				msg.append(&ClassNode::to_jstring(root, this));
				msg.append_str(" to ");
				msg.append(&new_name);
				ClassNode::add_warn(root, this, msg.build());
			}
			ClassInfo::change_short_name(root, cls_info, Some(&new_short_name));
		} else if ClassNode::change_class_node_package(root, this, &new_pkg) {
			ClassInfo::change_pkg_and_name(root, cls_info, Some(&new_pkg), Some(&new_short_name));
		} else {
			ClassInfo::change_short_name(root, cls_info, Some(&new_short_name));
		}
	}

	/// Java `private boolean changeClassNodePackage(String fullPkg)`.
	fn change_class_node_package(root: &mut RootNode, this: ClassId, full_pkg: &JStr) -> bool {
		let cls_info = root.arenas.classes[this].cls_info;
		if Some(full_pkg.clone()) == ClassInfo::get_alias_pkg(root, cls_info) {
			return false;
		}
		if ClassInfo::is_inner(root, cls_info) {
			let mut msg = JStrBuilder::new();
			msg.append_str("Can't change package for inner class: ");
			msg.append(&ClassInfo::to_jstring(root, cls_info));
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
		}
		let package_node = root.arenas.classes[this].package_node;
		root.remove_cls_from_package(package_node, this);
		let new_package_node = package_node::get_for_class(root, full_pkg, this);
		root.arenas.classes[this].package_node = new_package_node;
		root.sort_packages();
		true
	}

	/// Java `public void removeAlias()`.
	pub fn remove_alias(root: &mut RootNode, this: ClassId) {
		let cls_info = root.arenas.classes[this].cls_info;
		if !ClassInfo::is_inner(root, cls_info) {
			let pkg = ClassInfo::get_package(root, cls_info);
			ClassNode::change_class_node_package(root, this, &pkg);
		}
		ClassInfo::remove_alias(root, cls_info);
	}

	/// Java `@Override public void onParentPackageUpdate(PackageNode updatedPkg)`.
	pub fn on_parent_package_update(root: &mut RootNode, this: ClassId, _updated_pkg: PackageId) {
		let cls_info = root.arenas.classes[this].cls_info;
		if ClassInfo::is_inner(root, cls_info) {
			return;
		}
		let package_node = root.arenas.classes[this].package_node;
		let full_name = root.arenas.packages[package_node].get_alias_pkg_info().get_full_name();
		ClassInfo::change_pkg(root, cls_info, Some(&full_name));
	}

	/// Java `public PackageNode getPackageNode()`.
	pub fn get_package_node(root: &RootNode, this: ClassId) -> PackageId {
		root.arenas.classes[this].package_node
	}

	/// Java `public ClassNode getTopParentClass()`.
	pub fn get_top_parent_class(root: &RootNode, this: ClassId) -> ClassId {
		let parent = ClassNode::get_parent_class(root, this);
		if parent == this {
			this
		} else {
			ClassNode::get_top_parent_class(root, parent)
		}
	}

	/// Java `public void visitParentClasses(Consumer<ClassNode> consumer)`.
	/// The consumer receives `root` (Java consumers read the parent's data).
	pub fn visit_parent_classes(root: &RootNode, this: ClassId, consumer: &mut dyn FnMut(&RootNode, ClassId)) {
		let mut current_cls = this;
		let mut parent_cls = ClassNode::get_parent_class(root, current_cls);
		while parent_cls != current_cls {
			consumer(root, parent_cls);
			current_cls = parent_cls;
			parent_cls = ClassNode::get_parent_class(root, current_cls);
		}
	}

	/// Java `public void visitSuperTypes(BiConsumer<ArgType, ArgType> consumer)`.
	/// The consumer receives `root` (the `TypeUtils` consumer resolves classes while visiting).
	pub fn visit_super_types(
		root: &mut RootNode,
		this: ClassId,
		consumer: &mut dyn FnMut(&mut RootNode, &ArgType, &ArgType),
	) {
		// JAVA: TypeUtils typeUtils = root.getTypeUtils(); (owned by root; reached through `root`)
		let this_type = ClassNode::get_type(root, this);
		let super_class = root.arenas.classes[this].super_class.clone().expect("NPE: ClassNode.superClass is null");
		if super_class != *arg_type::OBJECT {
			consumer(root, &this_type, &super_class);
			TypeUtils::visit_super_types(root, &super_class, consumer);
		}
		let interfaces: Vec<ArgType> = ClassNode::get_interfaces(root, this).to_vec();
		for iface in interfaces {
			consumer(root, &this_type, &iface);
			TypeUtils::visit_super_types(root, &iface, consumer);
		}
	}

	/// Java `public boolean hasNotGeneratedParent()`.
	pub fn has_not_generated_parent(root: &RootNode, this: ClassId) -> bool {
		if root.arenas.classes[this].contains_a_flag(AFlag::DONT_GENERATE) {
			return true;
		}
		let parent = ClassNode::get_parent_class(root, this);
		if parent == this {
			return false;
		}
		ClassNode::has_not_generated_parent(root, parent)
	}

	/// Java `public List<ClassNode> getInnerClasses()`.
	pub fn get_inner_classes(root: &RootNode, this: ClassId) -> &[ClassId] {
		&root.arenas.classes[this].inner_classes
	}

	/// Java `public List<ClassNode> getInlinedClasses()`.
	pub fn get_inlined_classes(root: &RootNode, this: ClassId) -> &[ClassId] {
		&root.arenas.classes[this].inlined_classes
	}

	/// Get all inner and inlined classes recursively
	///
	/// @param resultClassesSet all identified inner and inlined classes are added to this set
	/// Java `public void getInnerAndInlinedClassesRecursive(Set<ClassNode> resultClassesSet)`.
	pub fn get_inner_and_inlined_classes_recursive(
		root: &RootNode,
		this: ClassId,
		result_classes_set: &mut LinkedHashSet<ClassNodeKey>,
	) {
		for &inner_cls in &root.arenas.classes[this].inner_classes {
			if result_classes_set.insert(ClassNodeKey::of(root, inner_cls)) {
				ClassNode::get_inner_and_inlined_classes_recursive(root, inner_cls, result_classes_set);
			}
		}
		for &inlined_cls in &root.arenas.classes[this].inlined_classes {
			if result_classes_set.insert(ClassNodeKey::of(root, inlined_cls)) {
				ClassNode::get_inner_and_inlined_classes_recursive(root, inlined_cls, result_classes_set);
			}
		}
	}

	/// Java `public void getInnerClassesRecursive(Set<ClassNode> resultClassesSet)`.
	pub fn get_inner_classes_recursive(root: &RootNode, this: ClassId, result_classes_set: &mut LinkedHashSet<ClassNodeKey>) {
		for &inner_cls in &root.arenas.classes[this].inner_classes {
			if result_classes_set.insert(ClassNodeKey::of(root, inner_cls)) {
				ClassNode::get_inner_and_inlined_classes_recursive(root, inner_cls, result_classes_set);
			}
		}
	}

	/// Java `public void addInnerClass(ClassNode cls)`.
	pub fn add_inner_class(root: &mut RootNode, this: ClassId, cls: ClassId) {
		let c = &mut root.arenas.classes[this];
		if c.inner_classes.is_empty() {
			c.inner_classes = JList::with_capacity(5);
		}
		c.inner_classes.add(cls);
		root.arenas.classes[cls].parent_class = this;
	}

	/// Java `public void addInlinedClass(ClassNode cls)`.
	pub fn add_inlined_class(root: &mut RootNode, this: ClassId, cls: ClassId) {
		ClassNode::add_inlined_class_keep_units(root, this, cls);
		// Not Java: the unit of `cls` joins the unit of `this` (RootNode::unit_top_class).
		root.link_units(this, cls);
	}

	/// Java `public void addInlinedClass(ClassNode cls)` without the unit link: for an anonymous
	/// class whose loaded bodies stay in the unit of its own outer class (`InsnGen`).
	pub fn add_inlined_class_keep_units(root: &mut RootNode, this: ClassId, cls: ClassId) {
		if root.arenas.classes[this].inlined_classes.is_empty() {
			root.arenas.classes[this].inlined_classes = JList::with_capacity(5);
		}
		let attr: AttrRef<dyn Attr> = Shared::new(InlinedAttr::new(this)).upcast(|a| a as _);
		root.arenas.classes[cls].add_attr_i_jadx_attribute(attr);
		root.arenas.classes[this].inlined_classes.add(cls);
	}

	/// Java `public boolean isEnum()`.
	pub fn is_enum(root: &RootNode, this: ClassId) -> bool {
		ClassNode::get_access_flags(root, this).is_enum()
			&& ClassNode::get_super_class(root, this).is_some()
			&& ClassNode::get_super_class(root, this).expect("NPE: superClass").get_object() == arg_type::ENUM.get_object()
	}

	/// Java `public boolean isAnonymous()`.
	pub fn is_anonymous(root: &RootNode, this: ClassId) -> bool {
		root.arenas.classes[this].contains_i_jadx_attr_type(&a_type::ANONYMOUS_CLASS)
	}

	/// Java `public boolean isSynthetic()`.
	pub fn is_synthetic(root: &RootNode, this: ClassId) -> bool {
		root.arenas.classes[this].contains_a_flag(AFlag::SYNTHETIC)
	}

	/// Java `public boolean isInner()`.
	pub fn is_inner(root: &RootNode, this: ClassId) -> bool {
		root.arenas.classes[this].parent_class != this
	}

	/// Java `public boolean isTopClass()`.
	pub fn is_top_class(root: &RootNode, this: ClassId) -> bool {
		root.arenas.classes[this].parent_class == this
	}

	/// Java `@Nullable public MethodNode getClassInitMth()`.
	pub fn get_class_init_mth(root: &RootNode, this: ClassId) -> Option<MethodId> {
		ClassNode::search_method_by_short_id(root, this, &JStr::from("<clinit>()V"))
	}

	/// Java `@Nullable public MethodNode getDefaultConstructor()`.
	/// Takes `cx` because `MethodNode.isDefaultConstructor` reads the method body.
	pub fn get_default_constructor(cx: &Ctx<'_>, this: ClassId) -> Option<MethodId> {
		for &mth in ClassNode::get_methods(cx.root, this) {
			if MethodNode::is_default_constructor(cx, mth) {
				return Some(mth);
			}
		}
		None
	}

	/// Java `@Override public AccessInfo getAccessFlags()`.
	/// Inherent form for callers that dereference the result (Java NPEs on null there); the
	/// `ICodeNode` impl returns the `Option`.
	pub fn get_access_flags(root: &RootNode, this: ClassId) -> AccessInfo {
		root.arenas.classes[this].access_flags.clone().expect("NPE: ClassNode.accessFlags is null")
	}

	/// Java `@Override public void setAccessFlags(AccessInfo accessFlags)`.
	pub fn set_access_flags(root: &mut RootNode, this: ClassId, access_flags: AccessInfo) {
		root.arenas.classes[this].access_flags = Some(access_flags);
	}

	/// Java `@Override public RootNode root()`: the node belongs to the caller's root.
	pub fn root<'a>(root: &'a RootNode, _this: ClassId) -> &'a RootNode {
		root
	}

	/// Java `@Override public String typeName()`.
	pub fn type_name(_root: &RootNode, _this: ClassId) -> JStr {
		JStr::from("class")
	}

	/// Java `public String getRawName()`.
	pub fn get_raw_name(root: &RootNode, this: ClassId) -> JStr {
		ClassInfo::get_raw_name(root, root.arenas.classes[this].cls_info).clone()
	}

	/// Internal class info (don't use in code generation and external api).
	/// Java `public ClassInfo getClassInfo()`.
	pub fn get_class_info(root: &RootNode, this: ClassId) -> ClassInfoId {
		root.arenas.classes[this].cls_info
	}

	/// Java `public String getName()`.
	pub fn get_name(root: &RootNode, this: ClassId) -> JStr {
		ClassInfo::get_short_name(root, root.arenas.classes[this].cls_info)
	}

	/// Java `public String getAlias()`.
	pub fn get_alias(root: &RootNode, this: ClassId) -> JStr {
		ClassInfo::get_alias_short_name(root, root.arenas.classes[this].cls_info)
	}

	/// Deprecated. Use {@link #getAlias()}
	/// Java `@Deprecated public String getShortName()`.
	pub fn get_short_name(root: &RootNode, this: ClassId) -> JStr {
		ClassInfo::get_alias_short_name(root, root.arenas.classes[this].cls_info)
	}

	/// Java `public String getFullName()`.
	pub fn get_full_name(root: &RootNode, this: ClassId) -> JStr {
		ClassInfo::get_alias_full_name(root, root.arenas.classes[this].cls_info)
	}

	/// Java `public String getPackage()` (`ClassInfo.getAliasPkg()`, nullable in its port).
	pub fn get_package(root: &RootNode, this: ClassId) -> Option<JStr> {
		ClassInfo::get_alias_pkg(root, root.arenas.classes[this].cls_info)
	}

	/// Java `public String getDisassembledCode()`.
	pub fn get_disassembled_code(root: &mut RootNode, this: ClassId) -> JStr {
		if root.arenas.classes[this].smali.is_none() {
			let mut code = SimpleCodeWriter::new_jadx_args(&root.get_args());
			ClassNode::get_disassembled_code_simple_code_writer(root, this, &mut code);
			let mut all_inlined_classes: LinkedHashSet<ClassNodeKey> = LinkedHashSet::default();
			ClassNode::get_inner_and_inlined_classes_recursive(root, this, &mut all_inlined_classes);
			for inner_class in all_inlined_classes.iter().map(|k| k.id) {
				ClassNode::get_disassembled_code_simple_code_writer(root, inner_class, &mut code);
			}
			let smali = code.finish().get().get_code_str();
			root.arenas.classes[this].smali = Some(smali);
		}
		root.arenas.classes[this].smali.clone().expect("smali set above")
	}

	/// Java `protected void getDisassembledCode(SimpleCodeWriter code)`.
	pub fn get_disassembled_code_simple_code_writer(root: &RootNode, this: ClassId, code: &mut SimpleCodeWriter) {
		let cls_data = root.arenas.classes[this].cls_data.clone();
		let cls_data = match cls_data {
			None => {
				// JAVA: String.format("###### Class %s is created by jadx", getFullName())
				let mut line = JStrBuilder::new();
				line.append_str("###### Class ");
				line.append(&ClassNode::get_full_name(root, this));
				line.append_str(" is created by jadx");
				code.start_line_string(&line.build());
				return;
			}
			Some(d) => d,
		};
		// JAVA: String.format("###### Class %s (%s)", getFullName(), getRawName())
		let mut line = JStrBuilder::new();
		line.append_str("###### Class ");
		line.append(&ClassNode::get_full_name(root, this));
		line.append_str(" (");
		line.append(&ClassNode::get_raw_name(root, this));
		line.append_str(")");
		code.start_line_string(&line.build());
		match java_try(|| Ok(cls_data.get().get_disassembled_code())) {
			Ok(s) => {
				code.start_line_string(&s);
			}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				code.start_line_string(&JStr::from("Failed to disassemble class:"));
				code.start_line_string(&utils::get_stack_trace_throwable(&e));
			}
			Err(e) => throw(e),
		}
	}

	/// Low level class data access.
	///
	/// @return null for classes generated by jadx
	/// Java `public @Nullable IClassData getClsData()`.
	pub fn get_cls_data(root: &RootNode, this: ClassId) -> Option<Shared<dyn IClassData>> {
		root.arenas.classes[this].cls_data.clone()
	}

	/// Java `public ProcessState getState()`.
	pub fn get_state(root: &RootNode, this: ClassId) -> ProcessState {
		root.arenas.classes[this].state
	}

	/// Java `public void setState(ProcessState state)`.
	pub fn set_state(root: &mut RootNode, this: ClassId, state: ProcessState) {
		root.arenas.classes[this].state = state;
	}

	/// Java `public LoadStage getLoadStage()`.
	pub fn get_load_stage(root: &RootNode, this: ClassId) -> LoadStage {
		root.arenas.classes[this].load_stage
	}

	/// Java `public void setLoadStage(LoadStage loadStage)`.
	pub fn set_load_stage(root: &mut RootNode, this: ClassId, load_stage: LoadStage) {
		root.arenas.classes[this].load_stage = load_stage;
	}

	/// Java `public void reloadAtCodegenStage()`.
	pub fn reload_at_codegen_stage(root: &mut RootNode, this: ClassId) {
		let top_cls = ClassNode::get_top_parent_class(root, this);
		if ClassNode::get_load_stage(root, top_cls) == LoadStage::CODEGEN_STAGE {
			let mut msg = JStrBuilder::new();
			msg.append_str("Class not yet loaded at codegen stage: ");
			msg.append(&ClassNode::to_jstring(root, top_cls));
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
		}
		root.arenas.classes[top_cls].add_a_flag(AFlag::RELOAD_AT_CODEGEN_STAGE);
	}

	/// Java `public List<ClassNode> getDependencies()`.
	pub fn get_dependencies(root: &RootNode, this: ClassId) -> &[ClassId] {
		&root.arenas.classes[this].dependencies
	}

	/// Java `public void setDependencies(List<ClassNode> dependencies)`.
	pub fn set_dependencies(root: &mut RootNode, this: ClassId, dependencies: JList<ClassId>) {
		root.arenas.classes[this].dependencies = dependencies;
	}

	/// Java `public void removeDependency(ClassNode dep)`.
	pub fn remove_dependency(root: &mut RootNode, this: ClassId, dep: ClassId) {
		// JAVA: `list.remove(dep)` matches by `dep.equals(e)` (ClassNode.equals); the first such
		// element is also the first one with the same ID (an earlier same-ID element would have
		// matched first), so removing that ID by identity removes Java's element.
		let target: ClassId = root.arenas.classes[this]
			.dependencies
			.iter()
			.copied()
			.find(|&d| ClassNode::java_equals(root, dep, d))
			.unwrap_or(dep);
		let deps: JList<ClassId> = std::mem::take(&mut root.arenas.classes[this].dependencies);
		root.arenas.classes[this].dependencies = list_utils::safe_remove_and_trim(deps, &target);
	}

	/// Java `public List<ClassNode> getCodegenDeps()`.
	pub fn get_codegen_deps(root: &RootNode, this: ClassId) -> &[ClassId] {
		&root.arenas.classes[this].codegen_deps
	}

	/// Mutable twin of `get_codegen_deps` (Java callers mutate the returned list:
	/// `ProcessAnonymous` clears, refills and sorts it).
	pub fn get_codegen_deps_mut(root: &mut RootNode, this: ClassId) -> &mut JList<ClassId> {
		&mut root.arenas.classes[this].codegen_deps
	}

	/// Java `public void setCodegenDeps(List<ClassNode> codegenDeps)`.
	pub fn set_codegen_deps(root: &mut RootNode, this: ClassId, codegen_deps: JList<ClassId>) {
		root.arenas.classes[this].codegen_deps = codegen_deps;
	}

	/// Java `public void addCodegenDep(ClassNode dep)`.
	pub fn add_codegen_dep(root: &mut RootNode, this: ClassId, dep: ClassId) {
		// JAVA: codegenDeps.contains(dep) uses ClassNode.equals
		let contains = root.arenas.classes[this].codegen_deps.iter().any(|&d| ClassNode::java_equals(root, dep, d));
		if !contains {
			let deps: JList<ClassId> = std::mem::take(&mut root.arenas.classes[this].codegen_deps);
			root.arenas.classes[this].codegen_deps = list_utils::safe_add(deps, dep);
		}
	}

	/// Java `public int getTotalDepsCount()`.
	pub fn get_total_deps_count(root: &RootNode, this: ClassId) -> i32 {
		let c = &root.arenas.classes[this];
		(c.dependencies.len() as i32).wrapping_add(c.codegen_deps.len() as i32)
	}

	/// Java `public List<ClassNode> getUseIn()`.
	pub fn get_use_in(root: &RootNode, this: ClassId) -> &[ClassId] {
		&root.arenas.classes[this].use_in
	}

	/// Java `public void setUseIn(List<ClassNode> useIn)`.
	pub fn set_use_in(root: &mut RootNode, this: ClassId, use_in: JList<ClassId>) {
		root.arenas.classes[this].use_in = use_in;
	}

	/// Java `public List<MethodNode> getUseInMth()`.
	pub fn get_use_in_mth(root: &RootNode, this: ClassId) -> &[MethodId] {
		&root.arenas.classes[this].use_in_mth
	}

	/// Java `public void setUseInMth(List<MethodNode> useInMth)`.
	pub fn set_use_in_mth(root: &mut RootNode, this: ClassId, use_in_mth: JList<MethodId>) {
		root.arenas.classes[this].use_in_mth = use_in_mth;
	}

	/// Java `@Override public String getInputFileName()`.
	pub fn get_input_file_name(root: &RootNode, this: ClassId) -> Option<JStr> {
		root.arenas.classes[this].input_file_name.clone()
	}

	/// Java `public void setInputFileName(String inputFileName)`.
	pub fn set_input_file_name(root: &mut RootNode, this: ClassId, input_file_name: JStr) {
		root.arenas.classes[this].input_file_name = Some(input_file_name);
	}

	/// Java `public JavaClass getJavaNode()`.
	pub fn get_java_node(root: &RootNode, this: ClassId) -> Option<&JavaClass> {
		root.arenas.classes[this].java_node.as_ref()
	}

	/// Java `public void setJavaNode(JavaClass javaNode)`.
	pub fn set_java_node(root: &mut RootNode, this: ClassId, java_node: JavaClass) {
		root.arenas.classes[this].java_node = Some(java_node);
	}

	/// Java `@Override public AnnType getAnnType()`.
	pub fn get_ann_type(_root: &RootNode, _this: ClassId) -> AnnType {
		AnnType::CLASS
	}

	/// Java `@Override public int hashCode()`.
	pub fn java_hash(root: &RootNode, this: ClassId) -> i32 {
		ClassInfo::java_hash(root, root.arenas.classes[this].cls_info)
	}

	/// Java `@Override public boolean equals(Object o)`.
	pub fn java_equals(root: &RootNode, this: ClassId, o: ClassId) -> bool {
		if this == o {
			return true;
		}
		// JAVA: `o instanceof ClassNode` — callers pass a ClassNode.
		let other = o;
		ClassInfo::java_equals(root, root.arenas.classes[this].cls_info, Some(root.arenas.classes[other].cls_info))
	}

	/// Java `@Override public int compareTo(@NotNull ClassNode o)`.
	pub fn compare_to(root: &RootNode, this: ClassId, o: ClassId) -> Ordering {
		ClassInfo::compare_to(root, root.arenas.classes[this].cls_info, root.arenas.classes[o].cls_info)
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(root: &RootNode, this: ClassId) -> JStr {
		ClassInfo::get_full_name(root, root.arenas.classes[this].cls_info)
	}

	// ---- Inherited `NotificationAttrNode` members, reached through the class's ID ----

	/// Java `NotificationAttrNode.addError(String errStr, Throwable e)` on this class.
	pub fn add_error(root: &mut RootNode, this: ClassId, err_str: JStr, e: JavaThrowable) {
		NotificationAttrNode::add_error(root, this, err_str, e);
	}

	/// Java `NotificationAttrNode.addWarn(String warn)` on this class.
	pub fn add_warn(root: &mut RootNode, this: ClassId, warn: JStr) {
		NotificationAttrNode::add_warn(root, this, warn);
	}

	/// Java `NotificationAttrNode.addWarnComment(String warn)` on this class.
	pub fn add_warn_comment_string(root: &mut RootNode, this: ClassId, warn: JStr) {
		root.arenas.classes[this].notification_attr_node.add_warn_comment_string(warn);
	}

	/// Java `NotificationAttrNode.addWarnComment(String warn, Throwable exc)` on this class.
	/// The base reads `root` while writing the node: the base is moved out of the slot for the call
	/// and put back (no other code runs in between).
	pub fn add_warn_comment_string_throwable(root: &mut RootNode, this: ClassId, warn: JStr, exc: JavaThrowable) {
		let mut base = std::mem::take(&mut root.arenas.classes[this].notification_attr_node);
		base.add_warn_comment_string_throwable(root, warn, exc);
		root.arenas.classes[this].notification_attr_node = base;
	}

	/// Java `NotificationAttrNode.addInfoComment(String commentStr)` on this class.
	pub fn add_info_comment(root: &mut RootNode, this: ClassId, comment_str: JStr) {
		root.arenas.classes[this].notification_attr_node.add_info_comment(comment_str);
	}

	/// Java `NotificationAttrNode.addDebugComment(String commentStr)` on this class.
	pub fn add_debug_comment(root: &mut RootNode, this: ClassId, comment_str: JStr) {
		root.arenas.classes[this].notification_attr_node.add_debug_comment(comment_str);
	}
}

/// Java `ClassNode.toString()` for generic stringification (PORTING.md resolved question 11:
/// root IDs implement the root tier by hand).
impl JavaToStringRoot for ClassId {
	fn java_to_string_root(&self, root: &RootNode) -> JStr {
		ClassNode::to_jstring(root, *self)
	}
}

/// A `Set<ClassNode>` element renders as its `ClassNode`.
impl JavaToStringRoot for ClassNodeKey {
	fn java_to_string_root(&self, root: &RootNode) -> JStr {
		ClassNode::to_jstring(root, self.id)
	}
}

/// Java `ILoadable` overrides.
impl ILoadable for ClassNode {
	type Id = ClassId;

	fn load(cx: &mut Ctx<'_>, this: ClassId) -> crate::java::JResult<()> {
		ClassNode::load(cx, this);
		Ok(())
	}

	fn unload(cx: &mut Ctx<'_>, this: ClassId) {
		ClassNode::unload(cx, this);
	}
}

/// Java `IRenameNode.rename(String)` (via `ICodeNode` -> `IDexNode`).
impl IRenameNode for ClassNode {
	type Id = ClassId;

	fn rename_string(root: &mut RootNode, this: ClassId, new_name: JStr) {
		ClassNode::rename(root, this, new_name);
	}
}

/// Java `IDexNode` overrides; each delegates to the inherent function of the same name above.
impl IDexNode for ClassNode {
	fn type_name(root: &RootNode, this: ClassId) -> JStr {
		ClassNode::type_name(root, this)
	}

	fn root<'a>(root: &'a RootNode, this: ClassId) -> &'a RootNode {
		ClassNode::root(root, this)
	}

	fn get_input_file_name(root: &RootNode, this: ClassId) -> Option<JStr> {
		ClassNode::get_input_file_name(root, this)
	}

	fn to_jstring(root: &RootNode, this: ClassId) -> JStr {
		ClassNode::to_jstring(root, this)
	}
}

/// Java `IUsageInfoNode.getUseIn()` (via `ICodeNode`).
impl IUsageInfoNode for ClassNode {
	type Id = ClassId;
	type UseIn = ClassId;

	fn get_use_in<'a>(root: &'a RootNode, this: ClassId) -> &'a [ClassId] {
		ClassNode::get_use_in(root, this)
	}

	// Guide gap: the `IUsageInfoNode` trait (i_usage_info_node.rs) still declares `&mut Vec`; the
	// field is a `java.util.List` read as `JList` (PORTING.md rule 17e), so the trait needs the same
	// change.
	fn get_use_in_mut<'a>(root: &'a mut RootNode, this: ClassId) -> &'a mut JList<ClassId> {
		&mut root.arenas.classes[this].use_in
	}
}

/// Java `ICodeNode` overrides.
impl ICodeNode for ClassNode {
	fn get_declaring_class(root: &RootNode, this: ClassId) -> Option<ClassId> {
		ClassNode::get_declaring_class(root, this)
	}

	fn get_access_flags(root: &RootNode, this: ClassId) -> Option<AccessInfo> {
		root.arenas.classes[this].access_flags.clone()
	}

	fn set_access_flags(root: &mut RootNode, this: ClassId, new_access_flags: AccessInfo) {
		ClassNode::set_access_flags(root, this, new_access_flags);
	}
}

/// Java `IPackageUpdate.onParentPackageUpdate`.
impl IPackageUpdate for ClassNode {
	type Id = ClassId;

	fn on_parent_package_update(root: &mut RootNode, this: ClassId, updated_pkg: PackageId) {
		ClassNode::on_parent_package_update(root, this, updated_pkg);
	}
}

/// Inherited from `LineAttrNode` (through `NotificationAttrNode`).
impl ILineAttributeNode for ClassNode {
	fn get_source_line(&self) -> i32 {
		self.notification_attr_node.line_attr_node.get_source_line()
	}

	fn set_source_line(&mut self, source_line: i32) {
		self.notification_attr_node.line_attr_node.set_source_line(source_line);
	}

	fn get_def_position(&self) -> i32 {
		self.notification_attr_node.line_attr_node.get_def_position()
	}

	fn set_def_position(&mut self, pos: i32) {
		self.notification_attr_node.line_attr_node.set_def_position(pos);
	}
}

// ClassNode extends NotificationAttrNode extends LineAttrNode extends AttrNode: inherits
// AttrNode's IAttributeNode.
forward_attribute_node!(ClassNode, notification_attr_node, line_attr_node, attr_node);

/// Java upcast `ClassNode` -> `AttrNode` (e.g. `RenameReasonAttr.forNode(cls)`), reachable
/// from plugin crates (the base-class fields are `pub(crate)`).
impl ClassNode {
	pub fn attr_node(&self) -> &crate::core::dex::attributes::attr_node::AttrNode {
		&self.notification_attr_node.line_attr_node.attr_node
	}

	pub fn attr_node_mut(&mut self) -> &mut crate::core::dex::attributes::attr_node::AttrNode {
		&mut self.notification_attr_node.line_attr_node.attr_node
	}
}


#[cfg(test)]
mod tests {
	use super::*;
	use crate::api::jadx_args::JadxArgs;
	use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
	use crate::core::dex::info::access_info::{AFType, AccessInfo};
	use crate::core::dex::info::method_info;
	use crate::ir::Epoch;

	fn add_method(root: &mut RootNode, cls: ClassId, mth_info: MethodInfoId) -> MethodId {
		let mth = root.arenas.methods.alloc(MethodNode {
			notification_attr_node: NotificationAttrNode::new(),
			mth_info,
			parent_class: cls,
			acc_flags: AccessInfo::new(0, AFType::METHOD),
			code_reader: None,
			insns_count: 0,
			no_code: true,
			regs_count: 0,
			args_start_reg: 0,
			loaded: false,
			ret_type: arg_type::VOID.clone(),
			arg_types: Some(Box::new([])),
			type_parameters: crate::java::thin_vec::ThinVec::new(),
			use_in: JList::empty_list(),
			unresolved_used: crate::java::thin_vec::ThinVec::new(),
			methods_used: crate::core::dex::nodes::method_node::MethodsUsedLog::new(),
			calls_self: false,
			java_node: None,
			body_epoch: Epoch::default(),
		});
		root.arenas.classes[cls].methods.as_mut().expect("methods").add(mth);
		mth
	}

	/// Duplicated classes (same type in two inputs) share ClassInfo and every MethodInfo; each
	/// ClassNode's `search_method` must still return its own node, and the last one on duplicates
	/// within a class (Java `HashMap.put` in `buildCache`).
	#[test]
	fn search_method_per_class_with_duplicates() {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let cls_info = class_info::from_name(&mut root, &JStr::from("a.b.Dup"));
		let first = ClassNode::new_root_node_class_info_int(&mut root, cls_info, 0);
		let second = ClassNode::new_root_node_class_info_int(&mut root, cls_info, 0);
		let foo = method_info::from_details(&mut root, cls_info, JStr::from("foo"), JList::new(), arg_type::VOID.clone());
		let bar = method_info::from_details(&mut root, cls_info, JStr::from("bar"), JList::new(), arg_type::VOID.clone());
		let f1 = add_method(&mut root, first, foo);
		let b1 = add_method(&mut root, first, bar);
		let f2 = add_method(&mut root, second, foo);
		assert_eq!(ClassNode::search_method(&root, first, foo), Some(f1));
		assert_eq!(ClassNode::search_method(&root, first, bar), Some(b1));
		assert_eq!(ClassNode::search_method(&root, second, foo), Some(f2));
		assert_eq!(ClassNode::search_method(&root, second, bar), None);
		let f1b = add_method(&mut root, first, foo);
		assert_eq!(ClassNode::search_method(&root, first, foo), Some(f1b));
	}
}
