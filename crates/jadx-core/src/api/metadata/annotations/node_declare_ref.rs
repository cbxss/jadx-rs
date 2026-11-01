// Ported from jadx-core/src/main/java/jadx/api/metadata/annotations/NodeDeclareRef.java

use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::context::{Ctx, JavaToString};
use crate::java::{JStr, JStrBuilder};

/// Java `public class NodeDeclareRef implements ICodeAnnotation`.
///
/// Value scope; `node` is the `ICodeNodeRef` (`CodeNodeRef` ref-enum, OWNERSHIP.tsv: final).
/// `defPos` is an `int` field, mutated through `set_def_pos`.
pub struct NodeDeclareRef {
	node: CodeNodeRef,
	def_pos: i32,
}

impl NodeDeclareRef {
	/// Java `public NodeDeclareRef(ICodeNodeRef node)`: `Objects.requireNonNull(node)` — the
	/// reference is never null (non-null field, PORTING.md rule 3), so no check remains.
	pub fn new(node: CodeNodeRef) -> NodeDeclareRef {
		// JAVA: Objects.requireNonNull(node) unreachable — OWNERSHIP.tsv NodeDeclareRef.node non-null
		NodeDeclareRef { node, def_pos: 0 }
	}

	/// Java `getNode()`.
	pub fn get_node(&self) -> &CodeNodeRef {
		&self.node
	}

	/// Java `getDefPos()`.
	pub fn get_def_pos(&self) -> i32 {
		self.def_pos
	}

	/// Java `setDefPos(int defPos)`. Must be called on the instance held in the code metadata map
	/// (through the `Shared<dyn ICodeAnnotation>` handle, downcast + `get_mut`), never on a copy:
	/// Java's `CodeMetadataStorage.processDefinitionAnnotations` mutates the stored value and later
	/// `getDefPos()` readers observe it.
	pub fn set_def_pos(&mut self, def_pos: i32) {
		self.def_pos = def_pos;
	}

	/// Java `hashCode()`: `node.hashCode()`. Needs the root for the node's hash (ClassNode →
	/// ClassInfo, MethodNode → MethodInfo, ...), so it takes `root` and is not the cx-free
	/// `JavaHash` trait.
	pub fn java_hash(&self, root: &RootNode) -> i32 {
		self.node.java_hash(root)
	}

	/// Java `toString()`: `"NodeDeclareRef{" + node + '}'`.
	pub fn to_jstring(&self, root: &RootNode) -> JStr {
		let node_str = self.node.to_jstring(root);
		let mut sb = JStrBuilder::new();
		sb.append_str("NodeDeclareRef{").append(&node_str).append_char('}' as u16);
		sb.build()
	}

	/// Java `equals(Object o)`: `this == o`, then `o instanceof NodeDeclareRef` (the type is
	/// static here, so the instanceof is the caller's concern), then `node.equals(other.node)`,
	/// dispatched per implementor by `CodeNodeRef::java_equals`. `defPos` is not compared.
	/// Takes `root` because the implementors' equality reads the info objects. No `PartialEq`.
	pub fn java_equals(&self, root: &RootNode, o: &NodeDeclareRef) -> bool {
		if std::ptr::eq(self, o) {
			return true;
		}
		self.node.java_equals(root, &o.node)
	}
}

impl ICodeAnnotation for NodeDeclareRef {
	/// Java `getAnnType()`.
	fn get_ann_type(&self) -> AnnType {
		AnnType::DECLARATION
	}

	/// Java `getClass().getName()`.
	fn java_class_name(&self) -> &'static str {
		"jadx.api.metadata.annotations.NodeDeclareRef"
	}
}

impl JavaToString for NodeDeclareRef {
	/// `"" + obj` on a `NodeDeclareRef` → `toString()`.
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(&*cx.root)
	}
}
