// Ported from jadx-commons/jadx-analysis/src/main/java/jadx/analysis/callgraph/CallGraph.java

use std::path::Path;

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::ir::Shared;
use jadx_core::java::JList;

use crate::analysis::callgraph::api::i_call_graph::ICallGraph;
use crate::analysis::callgraph::api::i_call_graph_edge::ICallGraphEdge;
use crate::analysis::callgraph::call_graph_export_dot::CallGraphExportDot;
use crate::analysis::callgraph::call_graph_export_json::CallGraphExportJson;

/// Java `class CallGraph implements ICallGraph`.
pub(crate) struct CallGraph {
	/// Java `private final JadxArgs args;` (the decompiler's args object, by handle).
	args: Shared<JadxArgs>,
	/// Java `private final List<ICallGraphEdge> edges;`
	edges: JList<Box<dyn ICallGraphEdge>>,
}

impl CallGraph {
	/// Java `public CallGraph(JadxArgs args, List<ICallGraphEdge> edges)`.
	pub(crate) fn new(args: Shared<JadxArgs>, edges: JList<Box<dyn ICallGraphEdge>>) -> CallGraph {
		CallGraph { args, edges }
	}
}

impl ICallGraph for CallGraph {
	fn edges(&self) -> &JList<Box<dyn ICallGraphEdge>> {
		&self.edges
	}

	fn write_dot(&self, root: &RootNode, path: &Path) {
		CallGraphExportDot::new(self.args.clone(), self).write_to(root, path);
	}

	fn write_json(&self, root: &RootNode, path: &Path) {
		CallGraphExportJson::new(self).write_to(root, path);
	}
}
