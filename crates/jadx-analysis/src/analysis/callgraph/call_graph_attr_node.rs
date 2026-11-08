// Ported from jadx-commons/jadx-analysis/src/main/java/jadx/analysis/callgraph/CallGraphAttrNode.java

use jadx_core::core::dex::attributes::attr_node::AttrNode;

/// Java `class CallGraphAttrNode extends AttrNode` (no members of its own): the embedded base,
/// with `IAttributeNode` forwarded to it (PORTING.md "Java → Rust patterns", `AttrNode` subclasses).
pub(crate) struct CallGraphAttrNode {
	pub(crate) attr_node: AttrNode,
}

impl CallGraphAttrNode {
	/// Java implicit constructor.
	pub(crate) fn new() -> CallGraphAttrNode {
		CallGraphAttrNode { attr_node: AttrNode::new() }
	}
}

jadx_core::forward_attribute_node!(CallGraphAttrNode, attr_node);
