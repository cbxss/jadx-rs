// Ported from jadx-commons/jadx-analysis/src/main/java/jadx/analysis/callgraph/CallGraphEdge.java

use jadx_core::core::dex::attributes::i_attribute_node::IAttributeNode;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::ir::Shared;
use jadx_core::java::{JStr, JStrBuilder};

use crate::analysis::callgraph::api::i_call_graph_edge::ICallGraphEdge;
use crate::analysis::callgraph::api::i_call_graph_node::ICallGraphNode;
use crate::analysis::callgraph::call_graph_attr_node::CallGraphAttrNode;

/// Java `class CallGraphEdge implements ICallGraphEdge`.
pub(crate) struct CallGraphEdge {
	/// Java `private final ICallGraphNode from;` (shared node, Java reference).
	from: Shared<dyn ICallGraphNode>,
	/// Java `private final ICallGraphNode to;` (shared node, Java reference).
	to: Shared<dyn ICallGraphNode>,
	/// Java `private final CallGraphAttrNode attrNode = new CallGraphAttrNode();`
	attr_node: CallGraphAttrNode,
}

impl CallGraphEdge {
	/// Java `public CallGraphEdge(ICallGraphNode from, ICallGraphNode to)`.
	pub(crate) fn new(from: Shared<dyn ICallGraphNode>, to: Shared<dyn ICallGraphNode>) -> CallGraphEdge {
		CallGraphEdge { from, to, attr_node: CallGraphAttrNode::new() }
	}

	/// Java `@Override public String toString()`:
	/// `"CallGraphEdge{from=" + from + ", to=" + to + '}'`.
	pub(crate) fn to_jstring(&self, root: &RootNode) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("CallGraphEdge{from=");
		sb.append(&self.from.get_ref().java_to_string_root(root));
		sb.append_str(", to=");
		sb.append(&self.to.get_ref().java_to_string_root(root));
		sb.append_char('}' as u16);
		sb.build()
	}
}

jadx_core::java_to_string_root!(CallGraphEdge);

impl ICallGraphEdge for CallGraphEdge {
	fn from(&self) -> &Shared<dyn ICallGraphNode> {
		&self.from
	}

	fn to(&self) -> &Shared<dyn ICallGraphNode> {
		&self.to
	}

	fn is_resolved(&self) -> bool {
		self.to.get_ref().is_resolved()
	}

	fn attributes(&self) -> &dyn IAttributeNode {
		&self.attr_node
	}

	fn attributes_mut(&mut self) -> &mut dyn IAttributeNode {
		&mut self.attr_node
	}
}
