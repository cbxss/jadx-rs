// Ported from jadx-core/src/main/java/jadx/api/JavaField.java

use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::java_class::JavaClass;
use crate::api::java_node::JavaNode;
use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::info::access_info::AccessInfo;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::instructions::args::arg_type::{try_to_resolve_class_alias_root_node_arg_type, ArgType};
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::{FieldId, MethodId, Shared};
use crate::java::{JList, JStr, JStrBuilder};

/// Java `public final class JavaField implements JavaNode`.
///
/// TYPES.tsv: value scope, `java` equality. `field` is a root arena node (`FieldId`), so every
/// member reading it takes `root`. `equals` / `hashCode` / `toString` delegate to `FieldNode`,
/// which reads the root: they are `java_equals`, `java_hash` and `to_jstring` taking `root`.
#[derive(Clone)]
pub struct JavaField {
	field: FieldId,
	parent: JavaClass,
}

impl JavaField {
	/// Java `JavaField(JavaClass cls, FieldNode f)` (package-private).
	pub(crate) fn new(cls: JavaClass, f: FieldId) -> JavaField {
		JavaField { field: f, parent: cls }
	}

	// getName / getFullName: see `impl JavaNode for JavaField` below.

	/// Java `String getRawName()`.
	pub fn get_raw_name(&self, root: &RootNode) -> JStr {
		FieldNode::get_name(root, self.field)
	}

	// getDeclaringClass / getTopParentClass: see `impl JavaNode for JavaField` below.

	/// Java `AccessInfo getAccessFlags()`. TYPES.tsv: `AccessInfo` is value scope (immutable;
	/// `FieldNode.getAccessFlags` returns a clone).
	pub fn get_access_flags(&self, root: &RootNode) -> AccessInfo {
		FieldNode::get_access_flags(root, self.field)
	}

	/// Java `ArgType getType()`. `ArgType.tryToResolveClassAlias` may intern a `ClassInfo`
	/// (`ClassInfo.fromName`), so it takes `&mut RootNode`. `field.root()` is `root`.
	pub fn get_type(&self, root: &mut RootNode) -> ArgType {
		let field_type = FieldNode::get_type(root, self.field);
		try_to_resolve_class_alias_root_node_arg_type(root, &field_type)
	}

	// getDefPos / getUseIn / removeAlias / isOwnCodeAnnotation / getCodeNodeRef: see
	// `impl JavaNode for JavaField` below.

	/// Java `@ApiStatus.Internal FieldNode getFieldNode()`. Internal API. Not Stable!
	pub fn get_field_node(&self) -> FieldId {
		self.field
	}

	/// Java `int hashCode()`.
	pub fn java_hash(&self, root: &RootNode) -> i32 {
		FieldNode::java_hash(root, self.field)
	}

	/// Java `boolean equals(Object o)`. `o instanceof JavaField` is the parameter type; no Java
	/// caller passes null or another type.
	pub fn java_equals(&self, root: &RootNode, o: &JavaField) -> bool {
		std::ptr::eq(self, o) || FieldNode::java_equals(root, self.field, o.field)
	}

	/// Java `String toString()`.
	pub fn to_jstring(&self, root: &RootNode) -> JStr {
		FieldNode::to_jstring(root, self.field)
	}
}

impl JavaNode for JavaField {
	/// Java `ICodeNodeRef getCodeNodeRef()`.
	fn get_code_node_ref(&self) -> CodeNodeRef {
		CodeNodeRef::Field(self.field)
	}

	/// Java `String getName()`. Never null for a field.
	fn get_name(&self, root: &RootNode) -> Option<JStr> {
		Some(FieldNode::get_alias(root, self.field))
	}

	/// Java `String getFullName()`.
	fn get_full_name(&self, root: &RootNode) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&self.parent.get_full_name(root));
		sb.append_char('.' as u16);
		sb.append(&self.get_name(root).expect("NPE: JavaField.getName"));
		sb.build()
	}

	/// Java `JavaClass getDeclaringClass()`.
	fn get_declaring_class(&self) -> Option<&JavaClass> {
		Some(&self.parent)
	}

	/// Java `JavaClass getTopParentClass()`.
	fn get_top_parent_class(&self, root: &mut RootNode) -> Option<JavaClass> {
		// Inherent `JavaClass::get_top_parent_class(&mut RootNode) -> JavaClass`.
		Some(self.parent.get_top_parent_class(root))
	}

	/// Java `int getDefPos()`.
	fn get_def_pos(&self, root: &RootNode) -> i32 {
		root.arenas.fields[self.field].get_def_position()
	}

	/// Java `List<JavaNode> getUseIn()`.
	fn get_use_in(&self, root: &mut RootNode) -> JList<Box<dyn JavaNode>> {
		let decl_cls: &JavaClass = self.get_declaring_class().expect("NPE: JavaField.getDeclaringClass");
		let use_in: &[MethodId] = FieldNode::get_use_in(root, self.field);
		// Java passes `List<MethodNode>` as `Collection<? extends ICodeNodeRef>`.
		let nodes_list: Vec<CodeNodeRef> = use_in.iter().map(|m| CodeNodeRef::Method(*m)).collect();
		// JAVA: return declCls.getRootDecompiler().convertNodes(field.getUseIn());
		JadxDecompiler::convert_nodes(&decl_cls.get_root_decompiler(), root, &nodes_list)
	}

	/// Java `void removeAlias()`.
	fn remove_alias(&self, root: &mut RootNode) {
		let field_info = FieldNode::get_field_info(root, self.field);
		FieldInfo::remove_alias(root, field_info);
	}

	/// Java `boolean isOwnCodeAnnotation(ICodeAnnotation ann)`.
	fn is_own_code_annotation(&self, root: &RootNode, ann: &Shared<dyn ICodeAnnotation>) -> bool {
		let ann_type = ann.get().get_ann_type();
		if ann_type == AnnType::FIELD {
			// ann.equals(field): an annotation of type FIELD is an ICodeNodeRef (FieldNode).
			return match ann.downcast::<CodeNodeRef>(|a| a as &dyn std::any::Any) {
				Some(node_ref) => {
					let node_ref = node_ref.get().clone();
					node_ref.java_equals(root, &CodeNodeRef::Field(self.field))
				}
				// JAVA: a non-FieldNode annotation's equals(field) is false
				None => false,
			};
		}
		false
	}
}
