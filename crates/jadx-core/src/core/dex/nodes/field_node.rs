// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/FieldNode.java

//! Java `public class FieldNode extends NotificationAttrNode implements ICodeNode, IFieldInfoRef`.
//!
//! TYPES.tsv: scope `root`, Rust type `FieldId` (arena node in `root.arenas.fields`). Every field is
//! root scope (OWNERSHIP.tsv), so members are associated functions taking `root` + `this: FieldId`
//! (PORTING.md "Calling convention"). `IFieldInfoRef` is the closed-sum enum `FieldInfoRef`
//! (`i_field_info_ref.rs`), whose `FieldNode` arm reads `field_info` directly; the inherent
//! `get_field_info` below is the Java override.

use jadx_input_api::api::plugins::input::data::i_field_data::IFieldData;

use crate::api::data::i_rename_node::IRenameNode;
use crate::api::java_field::JavaField;
use crate::api::metadata::i_code_annotation::AnnType;
use crate::core::dex::attributes::attr_node::forward_attribute_node;
use crate::core::dex::attributes::attribute_storage;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
use crate::core::dex::info::access_info::{AFType, AccessInfo};
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::field_info::{self, FieldInfo};
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_code_node::ICodeNode;
use crate::core::dex::nodes::i_dex_node::IDexNode;
use crate::core::dex::nodes::i_usage_info_node::IUsageInfoNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::list_utils;
use crate::ir::context::Attr;
use crate::ir::{AttrRef, ClassId, FieldId, FieldInfoId, MethodId};
use crate::java::{JList, JStr, JStrBuilder};

/// Java `public class FieldNode extends NotificationAttrNode implements ICodeNode, IFieldInfoRef`.
pub struct FieldNode {
	/// Java `extends NotificationAttrNode` (embedded base).
	pub notification_attr_node: NotificationAttrNode,

	/// Java `private final ClassNode parentClass;`
	pub(crate) parent_class: ClassId,
	/// Java `private final FieldInfo fieldInfo;`
	pub(crate) field_info: FieldInfoId,
	/// Java `private AccessInfo accFlags;`
	pub(crate) acc_flags: AccessInfo,

	/// Java `private ArgType type;`
	pub(crate) type_: ArgType,

	/// Java `private List<MethodNode> useIn = Collections.emptyList();`.
	pub(crate) use_in: JList<MethodId>,

	/// Java `private JavaField javaNode;` (null until `setJavaNode`; boxed, only API users set
	/// it, PORTING.md 25 L4).
	pub(crate) java_node: Option<Box<JavaField>>,
}

const _: () = assert!(std::mem::size_of::<FieldNode>() == 80);

/// Java `public static FieldNode build(ClassNode cls, IFieldData fieldData)`.
/// The new node is allocated in `root.arenas.fields` (Java `new`).
pub fn build(root: &mut RootNode, cls: ClassId, field_data: &dyn IFieldData) -> FieldId {
	// JAVA: FieldInfo.fromRef(cls.root(), fieldData)
	let field_info = field_info::from_ref(root, field_data);
	let field_node = FieldNode::new(root, cls, field_info, field_data.get_access_flags());
	let field_node = root.arenas.fields.alloc(field_node);
	// JAVA: fieldNode.addAttrs(fieldData.getAttributes()) — input-API attrs re-viewed as core `Attr`.
	let attrs: Vec<AttrRef<dyn Attr>> =
		field_data.get_attributes().iter().cloned().map(attribute_storage::from_input_attr).collect();
	root.arenas.fields[field_node].add_attrs(&attrs);
	field_node
}

impl FieldNode {
	/// Java `public FieldNode(ClassNode cls, FieldInfo fieldInfo, int accessFlags)`.
	/// Returns the node value; the caller allocates it in `root.arenas.fields` (Java `new`).
	pub fn new(root: &RootNode, cls: ClassId, field_info: FieldInfoId, access_flags: i32) -> FieldNode {
		let parent_class = cls;
		let type_ = FieldInfo::get_type(root, field_info);
		let acc_flags = AccessInfo::new(access_flags, AFType::FIELD);
		FieldNode {
			notification_attr_node: NotificationAttrNode::new(),
			parent_class,
			field_info,
			acc_flags,
			type_,
			// JAVA: Collections.emptyList()
			use_in: JList::empty_list(),
			java_node: None,
		}
	}

	/// Java `public void unload()`.
	pub fn unload(root: &mut RootNode, this: FieldId) {
		root.arenas.fields[this].notification_attr_node.line_attr_node.attr_node.unload_attributes();
	}

	/// Java `public void updateType(ArgType type)`.
	pub fn update_type(root: &mut RootNode, this: FieldId, type_: ArgType) {
		root.arenas.fields[this].type_ = type_;
	}

	/// Java `@Override public FieldInfo getFieldInfo()`.
	pub fn get_field_info(root: &RootNode, this: FieldId) -> FieldInfoId {
		root.arenas.fields[this].field_info
	}

	/// Java `@Override public AccessInfo getAccessFlags()`.
	pub fn get_access_flags(root: &RootNode, this: FieldId) -> AccessInfo {
		root.arenas.fields[this].acc_flags.clone()
	}

	/// Java `@Override public void setAccessFlags(AccessInfo accFlags)`.
	pub fn set_access_flags(root: &mut RootNode, this: FieldId, acc_flags: AccessInfo) {
		root.arenas.fields[this].acc_flags = acc_flags;
	}

	/// Java `public boolean isStatic()`.
	pub fn is_static(root: &RootNode, this: FieldId) -> bool {
		root.arenas.fields[this].acc_flags.is_static()
	}

	/// Java `public boolean isInstance()`.
	pub fn is_instance(root: &RootNode, this: FieldId) -> bool {
		!root.arenas.fields[this].acc_flags.is_static()
	}

	/// Java `public String getName()`.
	pub fn get_name(root: &RootNode, this: FieldId) -> JStr {
		FieldInfo::get_name(root, root.arenas.fields[this].field_info)
	}

	/// Java `public String getAlias()`.
	pub fn get_alias(root: &RootNode, this: FieldId) -> JStr {
		FieldInfo::get_alias(root, root.arenas.fields[this].field_info)
	}

	/// Java `@Override public void rename(String alias)`.
	/// Java `getAlias()`, nullable (see `FieldInfo::get_alias_nullable`).
	pub fn get_alias_nullable(root: &RootNode, this: FieldId) -> Option<JStr> {
		FieldInfo::get_alias_nullable(root, root.arenas.fields[this].field_info)
	}

	/// `alias` may be null (Java stores it as is).
	pub fn rename(root: &mut RootNode, this: FieldId, alias: impl Into<Option<JStr>>) {
		let field_info = root.arenas.fields[this].field_info;
		FieldInfo::set_alias(root, field_info, alias);
	}

	/// Java `public ArgType getType()`.
	pub fn get_type(root: &RootNode, this: FieldId) -> ArgType {
		root.arenas.fields[this].type_.clone()
	}

	/// Java `@Override public ClassNode getDeclaringClass()`.
	pub fn get_declaring_class(root: &RootNode, this: FieldId) -> ClassId {
		root.arenas.fields[this].parent_class
	}

	/// Java `public ClassNode getParentClass()`.
	pub fn get_parent_class(root: &RootNode, this: FieldId) -> ClassId {
		root.arenas.fields[this].parent_class
	}

	/// Java `public ClassNode getTopParentClass()`.
	pub fn get_top_parent_class(root: &RootNode, this: FieldId) -> ClassId {
		ClassNode::get_top_parent_class(root, root.arenas.fields[this].parent_class)
	}

	/// Java `public List<MethodNode> getUseIn()`.
	pub fn get_use_in(root: &RootNode, this: FieldId) -> &[MethodId] {
		&root.arenas.fields[this].use_in
	}

	/// Java `public void setUseIn(List<MethodNode> useIn)`.
	pub fn set_use_in(root: &mut RootNode, this: FieldId, use_in: impl Into<JList<MethodId>>) {
		root.arenas.fields[this].use_in = use_in.into();
	}

	/// Java `public synchronized void addUseIn(MethodNode mth)`.
	pub fn add_use_in(root: &mut RootNode, this: FieldId, mth: MethodId) {
		// JAVA: synchronized(this)
		let f = &mut root.arenas.fields[this];
		let use_in: JList<MethodId> = std::mem::take(&mut f.use_in);
		f.use_in = list_utils::safe_add(use_in, mth);
	}

	/// Java `@Override public String typeName()`.
	pub fn type_name(_root: &RootNode, _this: FieldId) -> JStr {
		JStr::from("field")
	}

	/// Java `@Override public String getInputFileName()`.
	pub fn get_input_file_name(root: &RootNode, this: FieldId) -> Option<JStr> {
		ClassNode::get_input_file_name(root, root.arenas.fields[this].parent_class)
	}

	/// Java `@Override public RootNode root()`: the node belongs to the caller's root.
	pub fn root<'a>(root: &'a RootNode, _this: FieldId) -> &'a RootNode {
		// JAVA: parentClass.root()
		root
	}

	/// Java `public JavaField getJavaNode()`.
	pub fn get_java_node(root: &RootNode, this: FieldId) -> Option<&JavaField> {
		root.arenas.fields[this].java_node.as_deref()
	}

	/// Java `public void setJavaNode(JavaField javaNode)`.
	pub fn set_java_node(root: &mut RootNode, this: FieldId, java_node: JavaField) {
		root.arenas.fields[this].java_node = Some(Box::new(java_node));
	}

	/// Java `@Override public AnnType getAnnType()`.
	pub fn get_ann_type(_root: &RootNode, _this: FieldId) -> AnnType {
		AnnType::FIELD
	}

	/// Java `@Override public int hashCode()`.
	pub fn java_hash(root: &RootNode, this: FieldId) -> i32 {
		FieldInfo::java_hash(root, root.arenas.fields[this].field_info)
	}

	/// Java `@Override public boolean equals(Object obj)`.
	pub fn java_equals(root: &RootNode, this: FieldId, obj: FieldId) -> bool {
		if this == obj {
			return true;
		}
		// JAVA: `obj == null || getClass() != obj.getClass()` unreachable — callers pass a
		// FieldNode and FieldNode has no subclasses.
		let other = obj;
		FieldInfo::java_equals(root, root.arenas.fields[this].field_info, root.arenas.fields[other].field_info)
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(root: &RootNode, this: FieldId) -> JStr {
		let f = &root.arenas.fields[this];
		let mut sb = JStrBuilder::new();
		sb.append(&ClassInfo::to_jstring(root, FieldInfo::get_decl_class(root, f.field_info)));
		sb.append_char('.' as u16);
		sb.append(&FieldInfo::get_name(root, f.field_info));
		sb.append_str(" :");
		sb.append(&f.type_.to_jstring());
		sb.build()
	}
}

/// Java `IRenameNode.rename(String)` (via `ICodeNode` -> `IDexNode`).
impl IRenameNode for FieldNode {
	type Id = FieldId;

	fn rename_string(root: &mut RootNode, this: FieldId, new_name: JStr) {
		FieldNode::rename(root, this, new_name);
	}
}

/// Java `IDexNode` overrides; each delegates to the inherent function of the same name above.
impl IDexNode for FieldNode {
	fn type_name(root: &RootNode, this: FieldId) -> JStr {
		FieldNode::type_name(root, this)
	}

	fn root<'a>(root: &'a RootNode, this: FieldId) -> &'a RootNode {
		FieldNode::root(root, this)
	}

	fn get_input_file_name(root: &RootNode, this: FieldId) -> Option<JStr> {
		FieldNode::get_input_file_name(root, this)
	}

	fn to_jstring(root: &RootNode, this: FieldId) -> JStr {
		FieldNode::to_jstring(root, this)
	}
}

/// Java `IUsageInfoNode.getUseIn()` (via `ICodeNode`).
impl IUsageInfoNode for FieldNode {
	type Id = FieldId;
	type UseIn = MethodId;

	fn get_use_in<'a>(root: &'a RootNode, this: FieldId) -> &'a [MethodId] {
		FieldNode::get_use_in(root, this)
	}

	fn get_use_in_mut<'a>(root: &'a mut RootNode, this: FieldId) -> &'a mut JList<MethodId> {
		&mut root.arenas.fields[this].use_in
	}
}

/// Java `ICodeNode` overrides.
impl ICodeNode for FieldNode {
	fn get_declaring_class(root: &RootNode, this: FieldId) -> Option<ClassId> {
		Some(FieldNode::get_declaring_class(root, this))
	}

	fn get_access_flags(root: &RootNode, this: FieldId) -> Option<AccessInfo> {
		Some(FieldNode::get_access_flags(root, this))
	}

	fn set_access_flags(root: &mut RootNode, this: FieldId, new_access_flags: AccessInfo) {
		FieldNode::set_access_flags(root, this, new_access_flags);
	}
}

/// Inherited from `LineAttrNode` (through `NotificationAttrNode`).
impl ILineAttributeNode for FieldNode {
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

// FieldNode extends NotificationAttrNode extends LineAttrNode extends AttrNode: inherits
// AttrNode's IAttributeNode.
forward_attribute_node!(FieldNode, notification_attr_node, line_attr_node, attr_node);

/// Java upcast `FieldNode` -> `AttrNode` (e.g. `RenameReasonAttr.forNode(fld)`), reachable
/// from plugin crates.
impl FieldNode {
	pub fn attr_node(&self) -> &crate::core::dex::attributes::attr_node::AttrNode {
		&self.notification_attr_node.line_attr_node.attr_node
	}

	pub fn attr_node_mut(&mut self) -> &mut crate::core::dex::attributes::attr_node::AttrNode {
		&mut self.notification_attr_node.line_attr_node.attr_node
	}
}
