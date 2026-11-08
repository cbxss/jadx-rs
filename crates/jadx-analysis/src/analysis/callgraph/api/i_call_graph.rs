// Ported from jadx-commons/jadx-analysis/src/main/java/jadx/analysis/callgraph/api/ICallGraph.java

use std::path::Path;

use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::java::JList;

use crate::analysis::callgraph::api::i_call_graph_edge::ICallGraphEdge;

/// Java `public interface ICallGraph` (TYPES.tsv: implementor `CallGraph`).
///
/// The writers render `MethodInfo.getRawFullId()` of each node, which reads root data, so they
/// take `root` (PORTING.md "Calling convention": root-scope reads take `root: &RootNode`).
pub trait ICallGraph {
	/// Java `List<ICallGraphEdge> edges()` (the internal list, live view).
	fn edges(&self) -> &JList<Box<dyn ICallGraphEdge>>;

	/// Java `void writeDot(Path path)`.
	fn write_dot(&self, root: &RootNode, path: &Path);

	/// Java `void writeJson(Path path)`.
	fn write_json(&self, root: &RootNode, path: &Path);
}
