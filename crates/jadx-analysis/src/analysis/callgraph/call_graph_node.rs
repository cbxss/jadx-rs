// Ported from jadx-commons/jadx-analysis/src/main/java/jadx/analysis/callgraph/CallGraphNode.java

use jadx_core::core::dex::attributes::i_attribute_node::IAttributeNode;
use jadx_core::core::dex::info::method_info::MethodInfo;
use jadx_core::core::dex::nodes::method_node::MethodNode;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::ir::{MethodId, MethodInfoId};
use jadx_core::java::JStr;

use crate::analysis::callgraph::api::i_call_graph_node::ICallGraphNode;
use crate::analysis::callgraph::call_graph_attr_node::CallGraphAttrNode;

/// Java `class CallGraphNode implements ICallGraphNode`.
pub(crate) struct CallGraphNode {
	/// Java `private final int id;`
	id: i32,
	/// Java `private final MethodInfo mthInfo;`
	mth_info: MethodInfoId,
	/// Java `private final @Nullable MethodNode mthNode;`
	mth_node: Option<MethodId>,
	/// Java `private final CallGraphAttrNode attrNode;`
	attr_node: CallGraphAttrNode,
}

impl CallGraphNode {
	/// Java `public CallGraphNode(int id, MethodInfo mthInfo)`.
	pub(crate) fn new_int_method_info(id: i32, mth_info: MethodInfoId) -> CallGraphNode {
		CallGraphNode::new_int_method_info_method_node(id, mth_info, None)
	}

	/// Java `public CallGraphNode(int id, MethodNode mthNode)`.
	pub(crate) fn new_int_method_node(root: &RootNode, id: i32, mth_node: MethodId) -> CallGraphNode {
		CallGraphNode::new_int_method_info_method_node(id, MethodNode::get_method_info(root, mth_node), Some(mth_node))
	}

	/// Java `public CallGraphNode(int id, MethodInfo mthInfo, @Nullable MethodNode mthNode)`.
	pub(crate) fn new_int_method_info_method_node(
		id: i32,
		mth_info: MethodInfoId,
		mth_node: Option<MethodId>,
	) -> CallGraphNode {
		CallGraphNode { id, mth_info, mth_node, attr_node: CallGraphAttrNode::new() }
	}

	/// Java `@Override public String toString()`.
	pub(crate) fn to_jstring(&self, root: &RootNode) -> JStr {
		MethodInfo::get_full_id(root, self.mth_info)
	}
}

jadx_core::java_to_string_root!(CallGraphNode);

impl ICallGraphNode for CallGraphNode {
	fn get_id(&self) -> i32 {
		self.id
	}

	fn get_method_info(&self) -> MethodInfoId {
		self.mth_info
	}

	fn get_method_node(&self) -> Option<MethodId> {
		self.mth_node
	}

	fn is_resolved(&self) -> bool {
		self.mth_node.is_some()
	}

	fn attributes(&self) -> &dyn IAttributeNode {
		&self.attr_node
	}

	fn attributes_mut(&mut self) -> &mut dyn IAttributeNode {
		&mut self.attr_node
	}
}
