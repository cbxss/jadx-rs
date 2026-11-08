// Ported from jadx-commons/jadx-analysis/src/main/java/jadx/analysis/callgraph/api/ICallGraphEdge.java

use jadx_core::core::dex::attributes::i_attribute_node::IAttributeNode;
use jadx_core::ir::context::JavaToStringRoot;
use jadx_core::ir::Shared;

use crate::analysis::callgraph::api::i_call_graph_node::ICallGraphNode;

/// Java `public interface ICallGraphEdge` (TYPES.tsv: implementor `CallGraphEdge`).
///
/// `JavaToStringRoot` supertrait: `CallGraphEdge.toString()` prints its nodes (root data).
pub trait ICallGraphEdge: JavaToStringRoot {
	/// Java `ICallGraphNode from()` (the shared node handle).
	fn from(&self) -> &Shared<dyn ICallGraphNode>;

	/// Java `ICallGraphNode to()` (the shared node handle).
	fn to(&self) -> &Shared<dyn ICallGraphNode>;

	/// Java `boolean isResolved()`.
	fn is_resolved(&self) -> bool;

	/// Java `IAttributeNode attributes()` (read access).
	fn attributes(&self) -> &dyn IAttributeNode;

	/// `&mut` twin of `attributes` (Java callers mutate the returned node).
	fn attributes_mut(&mut self) -> &mut dyn IAttributeNode;
}
