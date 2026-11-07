// Ported from jadx-core/src/main/java/jadx/api/JavaVariable.java

use crate::api::java_class::JavaClass;
use crate::api::java_method::JavaMethod;
use crate::api::java_node::JavaNode;
use crate::api::metadata::annotations::var_node::VarNodeRef;
use crate::api::metadata::annotations::var_ref::VarRef;
use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::dex::instructions::args::arg_type::{try_to_resolve_class_alias_root_node_arg_type, ArgType};
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::Shared;
use crate::java::{JList, JStr, JStrBuilder};

/// Java `public class JavaVariable implements JavaNode`.
///
/// TYPES.tsv: value scope, `java` equality. `varNode` is the detached shared handle
/// `VarNodeRef` (TYPES.tsv `VarNode`), so `removeAlias` mutates the node every alias sees.
/// `equals` / `hashCode` delegate to `VarNode.equals` / `hashCode`, which read the method's
/// `MethodInfo`, so they take `root`.
pub struct JavaVariable {
	mth: JavaMethod,
	var_node: VarNodeRef,
}

impl JavaVariable {
	/// Java `public JavaVariable(JavaMethod mth, VarNode varNode)`.
	pub fn new(mth: JavaMethod, var_node: VarNodeRef) -> JavaVariable {
		JavaVariable { mth, var_node }
	}

	/// Java `JavaMethod getMth()`.
	pub fn get_mth(&self) -> &JavaMethod {
		&self.mth
	}

	/// Java `int getReg()`.
	pub fn get_reg(&self) -> i32 {
		self.var_node.get_reg()
	}

	/// Java `int getSsa()`.
	pub fn get_ssa(&self) -> i32 {
		self.var_node.get_ssa()
	}

	// getName / getCodeNodeRef: see `impl JavaNode for JavaVariable` below.

	/// Java `@ApiStatus.Internal VarNode getVarNode()`.
	pub fn get_var_node(&self) -> &VarNodeRef {
		&self.var_node
	}

	// getFullName: see `impl JavaNode for JavaVariable` below.

	/// Java `ArgType getType()`. `ArgType.tryToResolveClassAlias` may intern a `ClassInfo`, so it
	/// takes `&mut RootNode`; `mth.getMethodNode().root()` is `root`.
	pub fn get_type(&self, root: &mut RootNode) -> ArgType {
		// JAVA: `ArgType.tryToResolveClassAlias(root, null)` NPEs on `type.isGenericType()`
		let var_type = self.var_node.get_type().expect(
			"NullPointerException: Cannot invoke \"jadx.core.dex.instructions.args.ArgType.isGenericType()\" because \"type\" is null",
		);
		try_to_resolve_class_alias_root_node_arg_type(root, &var_type)
	}

	// getDeclaringClass / getTopParentClass / getDefPos / getUseIn / removeAlias /
	// isOwnCodeAnnotation: see `impl JavaNode for JavaVariable` below.

	/// Java `int hashCode()`: `varNode.hashCode()`.
	pub fn java_hash(&self, root: &RootNode) -> i32 {
		CodeNodeRef::Var(self.var_node.clone()).java_hash(root)
	}

	/// Java `boolean equals(Object o)`. `o instanceof JavaVariable` is the parameter type; no Java
	/// caller passes null or another type.
	pub fn java_equals(&self, root: &RootNode, o: &JavaVariable) -> bool {
		if std::ptr::eq(self, o) {
			return true;
		}
		CodeNodeRef::Var(self.var_node.clone()).java_equals(root, &CodeNodeRef::Var(o.var_node.clone()))
	}
}

impl JavaNode for JavaVariable {
	/// Java `ICodeNodeRef getCodeNodeRef()`: returns the `VarNode` itself.
	fn get_code_node_ref(&self) -> CodeNodeRef {
		CodeNodeRef::Var(self.var_node.clone())
	}

	/// Java `@Nullable String getName()`.
	fn get_name(&self, _root: &RootNode) -> Option<JStr> {
		self.var_node.get_name()
	}

	/// Java `String getFullName()`:
	/// `varNode.getType() + " " + varNode.getName() + " (r" + reg + "v" + ssa + ")"`.
	fn get_full_name(&self, _root: &RootNode) -> JStr {
		let mut sb = JStrBuilder::new();
		// `varNode.getType() + " "`: a null type prints "null"
		match self.var_node.get_type() {
			Some(t) => {
				sb.append(&t.to_jstring());
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str(" ");
		// `"" + name`: a nullable String prints "null"
		match self.var_node.get_name() {
			Some(name) => {
				sb.append(&name);
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str(" (r");
		sb.append_str(&self.var_node.get_reg().to_string());
		sb.append_str("v");
		sb.append_str(&self.var_node.get_ssa().to_string());
		sb.append_str(")");
		sb.build()
	}

	/// Java `JavaClass getDeclaringClass()`: `mth.getDeclaringClass()`.
	fn get_declaring_class(&self) -> Option<&JavaClass> {
		self.mth.get_declaring_class()
	}

	/// Java `JavaClass getTopParentClass()`: `mth.getTopParentClass()`.
	fn get_top_parent_class(&self, root: &mut RootNode) -> Option<JavaClass> {
		JavaNode::get_top_parent_class(&self.mth, root)
	}

	/// Java `int getDefPos()`: `varNode.getDefPosition()`.
	fn get_def_pos(&self, _root: &RootNode) -> i32 {
		self.var_node.get_def_position()
	}

	/// Java `List<JavaNode> getUseIn()`: `Collections.singletonList(mth)`.
	fn get_use_in(&self, _root: &mut RootNode) -> JList<Box<dyn JavaNode>> {
		JList::singleton_list(Box::new(self.mth.clone()) as Box<dyn JavaNode>)
	}

	/// Java `void removeAlias()`: `varNode.setName(null)`.
	fn remove_alias(&self, _root: &mut RootNode) {
		self.var_node.set_name(None);
	}

	/// Java `boolean isOwnCodeAnnotation(ICodeAnnotation ann)`.
	fn is_own_code_annotation(&self, root: &RootNode, ann: &Shared<dyn ICodeAnnotation>) -> bool {
		if ann.get().get_ann_type() == AnnType::VAR_REF {
			let var_ref: Shared<VarRef> = ann
				.downcast::<VarRef>(|a| a as &dyn std::any::Any)
				.expect("ClassCastException: ICodeAnnotation cannot be cast to VarRef");
			return var_ref.get().get_ref_pos() == self.get_def_pos(root);
		}
		false
	}
}
