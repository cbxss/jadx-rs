// Ported from jadx-commons/jadx-analysis/src/main/java/jadx/analysis/callgraph/JadxCallGraph.java

//! Java `public class JadxCallGraph` (static methods only → module functions).

use jadx_core::api::jadx_decompiler::JadxDecompiler;

use crate::analysis::callgraph::api::i_call_graph_builder::ICallGraphBuilder;
use crate::analysis::callgraph::call_graph_builder::CallGraphBuilder;

/// Java `public static ICallGraphBuilder builder(JadxDecompiler decompiler)`.
pub fn builder(decompiler: &JadxDecompiler) -> Box<dyn ICallGraphBuilder + '_> {
	Box::new(CallGraphBuilder::new(decompiler))
}
