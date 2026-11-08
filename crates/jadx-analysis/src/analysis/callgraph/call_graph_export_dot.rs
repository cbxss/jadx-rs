// Ported from jadx-commons/jadx-analysis/src/main/java/jadx/analysis/callgraph/CallGraphExportDot.java

use std::path::Path;

use jadx_core::api::i_code_writer::ICodeWriter;
use jadx_core::api::impl_::simple_code_writer::SimpleCodeWriter;
use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::core::dex::info::method_info::MethodInfo;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::utils::dot_graph_utils;
use jadx_core::core::utils::files::file_utils;
use jadx_core::ir::Shared;
use jadx_core::java::util::HashMap;
use jadx_core::java::{JStr, JavaThrowable};
use jadx_java::java::exceptions::{java_try, throw, IO_EXCEPTION, RUNTIME_EXCEPTION};
use jadx_java::java::file::path::JPath;
use jadx_java::java::nio::files;

use crate::analysis::callgraph::api::i_call_graph::ICallGraph;
use crate::analysis::callgraph::api::i_call_graph_node::ICallGraphNode;

/// Java `public class CallGraphExportDot`.
pub struct CallGraphExportDot<'a> {
	/// Java `private final JadxArgs args;` (the same args object, by handle).
	args: Shared<JadxArgs>,
	/// Java `private final ICallGraph callGraph;`
	call_graph: &'a dyn ICallGraph,
}

impl<'a> CallGraphExportDot<'a> {
	/// Java `public CallGraphExportDot(JadxArgs args, ICallGraph callGraph)`.
	pub fn new(args: Shared<JadxArgs>, call_graph: &'a dyn ICallGraph) -> CallGraphExportDot<'a> {
		CallGraphExportDot { args, call_graph }
	}

	/// Java `public void writeTo(Path path)`.
	pub fn write_to(&self, root: &RootNode, path: &Path) {
		match java_try(|| {
			file_utils::make_dirs_for_file_path(path);
			// JAVA: Files.writeString(path, writeToString(), UTF_8, WRITE, TRUNCATE_EXISTING, CREATE)
			files::write_string(path, &self.write_to_string(root))?;
			Ok(())
		}) {
			Ok(()) => {}
			// catch (IOException e)
			Err(e) if e.is_instance_of(&IO_EXCEPTION) => {
				// JAVA: the DOT writer's message also says "JSON" (copied from CallGraphExportJson).
				let msg = JStr::from("Failed to save JSON file: ").concat(&path.to_jstring());
				throw(JavaThrowable::new(&RUNTIME_EXCEPTION, msg).with_cause(e))
			}
			Err(e) => throw(e),
		}
	}

	/// Java `public String writeToString()`.
	pub fn write_to_string(&self, root: &RootNode) -> JStr {
		// collect nodes
		let mut node_map: HashMap<i32, Node> = HashMap::new();
		for edge in self.call_graph.edges().iter() {
			add_node(root, &*edge.from().get_ref(), &mut node_map);
			add_node(root, &*edge.to().get_ref(), &mut node_map);
		}
		let mut nodes: Vec<&Node> = node_map.values().collect();
		// JAVA: nodes.sort(Comparator.comparingInt(o -> o.id)) (stable)
		nodes.sort_by(|a, b| a.id.cmp(&b.id));

		let mut cw = SimpleCodeWriter::new_jadx_args(&self.args.get_ref());
		cw.add_string(&JStr::from("digraph CallGraph {"));
		for node in nodes {
			cw.start_line();
			add_node_name(&mut cw, node.id);
			cw.add_string(&JStr::from("[shape=record,label=\"{"));
			// JAVA: DotGraphUtils.escape(String) on a field the writer always sets (getRawFullId()).
			cw.add_string(&dot_graph_utils::escape_string(node.method.as_ref().expect("NPE: Node.method")));
			cw.add_string(&JStr::from("}\"];"));
		}
		for edge in self.call_graph.edges().iter() {
			cw.start_line();
			add_node_name(&mut cw, edge.from().get_ref().get_id());
			cw.add_string(&JStr::from(" -> "));
			add_node_name(&mut cw, edge.to().get_ref().get_id());
			cw.add_char(';' as u16);
		}
		cw.start_line_char('}' as u16);
		cw.get_code_str()
	}
}

/// Java `private void addNodeName(ICodeWriter cw, int id)`.
fn add_node_name(cw: &mut dyn ICodeWriter, id: i32) {
	// JAVA: Integer.toString(id)
	cw.add_char('N' as u16).add_string(&JStr::from(id.to_string()));
}

/// Java `private void addNode(ICallGraphNode cgNode, Map<Integer, Node> nodeMap)`.
fn add_node(root: &RootNode, cg_node: &dyn ICallGraphNode, node_map: &mut HashMap<i32, Node>) {
	node_map.compute_if_absent(cg_node.get_id(), |&id| Node {
		id,
		method: Some(MethodInfo::get_raw_full_id(root, cg_node.get_method_info())),
	});
}

/// Java `static final class Node`.
struct Node {
	/// Java `int id;`
	id: i32,
	/// Java `String method;`
	method: Option<JStr>,
}
