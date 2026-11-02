// Ported from jadx-plugins/jadx-rename-mappings/src/main/java/jadx/plugins/mappings/load/ApplyMappingsPass.java

use jadx_core::api::data::i_code_data::ICodeData;
use jadx_core::api::plugins::pass::impl_::ordered_jadx_pass_info::OrderedJadxPassInfo;
use jadx_core::api::plugins::pass::jadx_pass::JadxPass;
use jadx_core::api::plugins::pass::jadx_pass_info::JadxPassInfo;
use jadx_core::api::plugins::pass::types::jadx_pass_type::JadxPassType;
use jadx_core::api::plugins::pass::types::jadx_prepare_pass::{JadxPreparePass, TYPE};
use jadx_core::core::codegen::type_gen;
use jadx_core::core::dex::info::class_info::ClassInfo;
use jadx_core::core::dex::info::field_info::FieldInfo;
use jadx_core::core::dex::info::method_info::MethodInfo;
use jadx_core::core::dex::nodes::class_node::ClassNode;
use jadx_core::core::dex::nodes::field_node::FieldNode;
use jadx_core::core::dex::nodes::i_code_data_update_listener::ICodeDataUpdateListener;
use jadx_core::core::dex::nodes::method_node::MethodNode;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::ir::{ClassId, FieldId, MethodId, Shared};
use jadx_java::java::JStr;

use crate::ext::mapping_io::tree::mapping_tree_view::{
	ClassMappingView, FieldMappingView, MappingTreeView, MethodMappingView,
};
use crate::plugins::mappings::rename_mappings_data::RenameMappingsData;

/// Java `public class ApplyMappingsPass implements JadxPreparePass` (no fields).
#[derive(Default)]
pub struct ApplyMappingsPass;

jadx_java::java_object!(ApplyMappingsPass, "jadx.plugins.mappings.load.ApplyMappingsPass");

impl ApplyMappingsPass {
	/// Java implicit default constructor.
	pub fn new() -> ApplyMappingsPass {
		ApplyMappingsPass
	}
}

impl JadxPass for ApplyMappingsPass {
	/// Java `getInfo()`: a new `OrderedJadxPassInfo` on every call.
	fn get_info(&self) -> Shared<dyn JadxPassInfo> {
		let mut info = OrderedJadxPassInfo::new_string_string(
			JStr::from("ApplyMappings"),
			JStr::from("Apply mappings to classes, fields and methods"),
		);
		info.after(JStr::from("LoadMappings"));
		info.before(JStr::from("RenameVisitor"));
		Shared::new(info).upcast(|a| a as _)
	}

	/// Java default `JadxPreparePass.getPassType()`: `return TYPE;`.
	fn get_pass_type(&self) -> JadxPassType {
		TYPE.clone()
	}

	/// Java cast `(JadxPreparePass) p` (`RootNode.mergePasses`).
	// JAVA: the `as_any` closure of `Shared::downcast` is never called (the type is recorded at
	// `Shared::new`), and `dyn JadxPass` has no `Any` supertrait, so a dummy `&()` stands in.
	fn as_prepare_pass(&self, this: &Shared<dyn JadxPass>) -> Option<Shared<dyn JadxPreparePass>> {
		this.downcast::<ApplyMappingsPass>(|_| &()).map(|s| s.upcast(|a| a as _))
	}
}

impl JadxPreparePass for ApplyMappingsPass {
	/// Java `public void init(RootNode root)`.
	fn init(&mut self, root: &mut RootNode) {
		let data = RenameMappingsData::get_data(root);
		let Some(data) = data else {
			return;
		};
		let mapping_tree: MappingTreeView = data.get_ref().get_mappings();
		process(root, &mapping_tree);
		// root.registerCodeDataUpdateListener(codeData -> process(root, mappingTree));
		root.register_code_data_update_listener(Box::new(ProcessListener { mapping_tree }));
	}
}

/// The listener object Java creates for the lambda `codeData -> process(root, mappingTree)`.
/// The captured `root` is passed to `updated` instead (see `ICodeDataUpdateListener`); Java also
/// captures `this`, but `process` reads no instance state.
struct ProcessListener {
	mapping_tree: MappingTreeView,
}

impl ICodeDataUpdateListener for ProcessListener {
	// JAVA: the lambda ignores `codeData`.
	fn updated(&mut self, root: &mut RootNode, _code_data: Option<Shared<dyn ICodeData>>) {
		process(root, &self.mapping_tree);
	}
}

/// Java `private void process(RootNode root, MappingTreeView mappingTree)`. It uses no instance
/// state, so it is a free function the listener can call.
fn process(root: &mut RootNode, mapping_tree: &MappingTreeView) {
	// JAVA: `for (ClassNode cls : root.getClasses())`; renames do not add or remove classes, so a
	// snapshot of the IDs iterates the same elements.
	let classes: Vec<ClassId> = root.get_classes().to_vec();
	for cls in classes {
		// JAVA: `.replace('.', '/')` (char replace; same result as the one-char String replace).
		let cls_raw_name: JStr = ClassInfo::get_raw_name(root, ClassNode::get_class_info(root, cls))
			.replace(&JStr::from("."), &JStr::from("/"));
		let mapping: Option<ClassMappingView> = mapping_tree.get_class_string(&cls_raw_name);
		if let Some(mapping) = mapping {
			process_class(root, cls, &mapping);
		}
	}
}

/// Java `private static void processClass(ClassNode cls, ClassMappingView classMapping)`.
fn process_class(root: &mut RootNode, cls: ClassId, class_mapping: &ClassMappingView) {
	let alias: Option<JStr> = class_mapping.get_dst_name(0);
	if let Some(alias) = alias {
		// JAVA: `alias.replace('/', '.')` (char replace).
		ClassNode::rename(root, cls, alias.replace(&JStr::from("/"), &JStr::from(".")));
	}
	// JAVA: `getComment()` is called twice (null check, then the argument).
	if class_mapping.get_comment().is_some() {
		let comment = class_mapping.get_comment().expect("comment checked non-null above");
		// Java `cls.addCodeComment(String)` (inherited from `NotificationAttrNode`).
		root.arenas.classes[cls].notification_attr_node.add_code_comment_string(comment);
	}
	// JAVA: renaming / commenting does not change the field or method lists, so snapshots of the
	// IDs iterate the same elements.
	let fields: Vec<FieldId> = ClassNode::get_fields(root, cls).to_vec();
	for field in fields {
		let field_info = FieldNode::get_field_info(root, field);
		let signature: JStr = type_gen::signature(&FieldInfo::get_type(root, field_info));
		let field_mapping: Option<FieldMappingView> =
			class_mapping.get_field_string_string(&FieldInfo::get_name(root, field_info), Some(&signature));
		if let Some(field_mapping) = field_mapping {
			process_field(root, field, &field_mapping);
		}
	}
	let methods: Vec<MethodId> = ClassNode::get_methods(root, cls).to_vec();
	for method in methods {
		let method_info = MethodNode::get_method_info(root, method);
		let method_name: JStr = MethodInfo::get_name(root, method_info);
		let method_desc: JStr =
			MethodInfo::get_short_id(root, method_info).substring_from(method_name.len_utf16() as i32);
		let method_mapping: Option<MethodMappingView> =
			class_mapping.get_method_string_string(&method_name, Some(&method_desc));
		if let Some(method_mapping) = method_mapping {
			process_method(root, method, &method_mapping);
		}
	}
}

/// Java `private static void processField(FieldNode field, FieldMappingView fieldMapping)`.
fn process_field(root: &mut RootNode, field: FieldId, field_mapping: &FieldMappingView) {
	let alias: Option<JStr> = field_mapping.get_dst_name(0);
	if let Some(alias) = alias {
		FieldNode::rename(root, field, alias);
	}
	let comment: Option<JStr> = field_mapping.get_comment();
	if let Some(comment) = comment {
		// Java `field.addCodeComment(String)` (inherited from `NotificationAttrNode`).
		root.arenas.fields[field].notification_attr_node.add_code_comment_string(comment);
	}
}

/// Java `private static void processMethod(MethodNode method, MethodMappingView methodMapping)`.
fn process_method(root: &mut RootNode, method: MethodId, method_mapping: &MethodMappingView) {
	let alias: Option<JStr> = method_mapping.get_dst_name(0);
	if let Some(alias) = alias {
		MethodNode::rename(root, method, alias);
	}
	let comment: Option<JStr> = method_mapping.get_comment();
	if let Some(comment) = comment {
		MethodNode::add_code_comment_string(root, method, comment);
	}
	// Method args & vars are handled in CodeMappingsPass
}
