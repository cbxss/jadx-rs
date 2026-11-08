// Ported from jadx-commons/jadx-analysis/src/main/java/jadx/analysis/callgraph/api/ICallGraphNode.java

use jadx_core::core::dex::attributes::i_attribute_node::IAttributeNode;
use jadx_core::ir::context::JavaToStringRoot;
use jadx_core::ir::{MethodId, MethodInfoId};

/// Java `public interface ICallGraphNode` (TYPES.tsv: implementor `CallGraphNode`).
///
/// Nodes are shared by every edge that references them and by the builder's lookup map (Java
/// references), so they are held as `Shared<dyn ICallGraphNode>` handles. `JavaToStringRoot`
/// supertrait: Java callers print nodes with `Object.toString()` (`"Edge from " + edge.from()`),
/// which `CallGraphNode` overrides with `MethodInfo.getFullId()` (reads root data).
pub trait ICallGraphNode: JavaToStringRoot {
	/// Java `int getId()`.
	fn get_id(&self) -> i32;

	/// Java `MethodInfo getMethodInfo()`.
	fn get_method_info(&self) -> MethodInfoId;

	/// Java `@Nullable MethodNode getMethodNode()`.
	fn get_method_node(&self) -> Option<MethodId>;

	/// Java `boolean isResolved()`.
	fn is_resolved(&self) -> bool;

	/// Java `IAttributeNode attributes()` (read access).
	fn attributes(&self) -> &dyn IAttributeNode;

	/// `&mut` twin of `attributes` (Java callers mutate the returned node).
	fn attributes_mut(&mut self) -> &mut dyn IAttributeNode;
}
