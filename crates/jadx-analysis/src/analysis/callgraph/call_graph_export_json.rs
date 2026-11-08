// Ported from jadx-commons/jadx-analysis/src/main/java/jadx/analysis/callgraph/CallGraphExportJson.java

use std::path::Path;

use jadx_core::core::dex::info::method_info::MethodInfo;
use jadx_core::core::dex::nodes::root_node;
use jadx_core::core::utils::files::file_utils;
use jadx_core::java::util::HashMap;
use jadx_core::java::{JStr, JavaThrowable};
use jadx_java::java::exceptions::{java_try, throw, IO_EXCEPTION, RUNTIME_EXCEPTION};
use jadx_java::java::ext::gson::{Gson, GsonBuilder, Strictness};
use jadx_java::java::file::path::JPath;
use jadx_java::java::nio::files;
use jadx_java::java::reflect::{JField, Reflect, ToJValue};

use crate::analysis::callgraph::api::i_call_graph::ICallGraph;
use crate::analysis::callgraph::api::i_call_graph_node::ICallGraphNode;

/// Java `public class CallGraphExportJson`.
pub struct CallGraphExportJson<'a> {
	/// Java `private final ICallGraph callGraph;`
	call_graph: &'a dyn ICallGraph,
	/// Java `private final Gson gson;`
	gson: Gson,
}

impl<'a> CallGraphExportJson<'a> {
	/// Java `public CallGraphExportJson(ICallGraph callGraph)`.
	pub fn new(call_graph: &'a dyn ICallGraph) -> CallGraphExportJson<'a> {
		let gson = GsonBuilder::new()
			.disable_jdk_unsafe()
			.disable_inner_class_serialization()
			.set_strictness(Strictness::STRICT)
			// .setPrettyPrinting() // TODO: add option for pretty print?
			.create();
		CallGraphExportJson { call_graph, gson }
	}

	/// Java `public void writeTo(Path path)`.
	pub fn write_to(&self, root: &root_node::RootNode, path: &Path) {
		match java_try(|| {
			file_utils::make_dirs_for_file_path(path);
			// JAVA: Files.writeString(path, writeToString(), UTF_8, WRITE, TRUNCATE_EXISTING, CREATE)
			files::write_string(path, &self.write_to_string(root))?;
			Ok(())
		}) {
			Ok(()) => {}
			// catch (IOException e)
			Err(e) if e.is_instance_of(&IO_EXCEPTION) => {
				let msg = JStr::from("Failed to save JSON file: ").concat(&path.to_jstring());
				throw(JavaThrowable::new(&RUNTIME_EXCEPTION, msg).with_cause(e))
			}
			Err(e) => throw(e),
		}
	}

	/// Java `public String writeToString()`.
	pub fn write_to_string(&self, root: &root_node::RootNode) -> JStr {
		let mut edges: Vec<Edge> = Vec::new();
		let mut node_map: HashMap<i32, Node> = HashMap::new();
		for edge in self.call_graph.edges().iter() {
			let from = edge.from().get_ref();
			let to = edge.to().get_ref();
			add_node(root, &*from, &mut node_map);
			add_node(root, &*to, &mut node_map);
			let json_edge = Edge { from: from.get_id(), to: to.get_id(), resolved: edge.is_resolved() };
			edges.push(json_edge);
		}
		// JAVA: new ArrayList<>(nodeMap.values()) holds the same Node objects (immutable from here).
		let mut nodes: Vec<Node> = node_map.values().cloned().collect();
		// JAVA: nodes.sort(Comparator.comparingInt(o -> o.id)) (stable)
		nodes.sort_by(|a, b| a.id.cmp(&b.id));

		let root_node = RootNode { nodes: Some(nodes), edges: Some(edges) };
		self.gson.to_json(&root_node)
	}
}

/// Java `private void addNode(ICallGraphNode cgNode, Map<Integer, Node> nodeMap)`.
fn add_node(root: &root_node::RootNode, cg_node: &dyn ICallGraphNode, node_map: &mut HashMap<i32, Node>) {
	node_map.compute_if_absent(cg_node.get_id(), |&id| Node {
		id,
		method: Some(MethodInfo::get_raw_full_id(root, cg_node.get_method_info())),
	});
}

/// Java `static final class RootNode` (Gson-serialized).
struct RootNode {
	/// Java `List<Node> nodes;`
	nodes: Option<Vec<Node>>,
	/// Java `List<Edge> edges;`
	edges: Option<Vec<Edge>>,
}

/// Java `static final class Node` (Gson-serialized).
#[derive(Clone)]
struct Node {
	/// Java `int id;`
	id: i32,
	/// Java `String method;`
	method: Option<JStr>,
}

/// Java `static final class Edge` (Gson-serialized).
struct Edge {
	/// Java `int from;`
	from: i32,
	/// Java `int to;`
	to: i32,
	/// Java `boolean resolved;`
	resolved: bool,
}

/// Gson's reflective view (`getDeclaredFields` order).
impl Reflect for RootNode {
	fn get_fields(&self) -> Vec<JField> {
		vec![
			JField { name: "nodes", annotations: &[], value: self.nodes.to_jvalue() },
			JField { name: "edges", annotations: &[], value: self.edges.to_jvalue() },
		]
	}
}

impl Reflect for Node {
	fn get_fields(&self) -> Vec<JField> {
		vec![
			JField { name: "id", annotations: &[], value: self.id.to_jvalue() },
			JField { name: "method", annotations: &[], value: self.method.to_jvalue() },
		]
	}
}

impl Reflect for Edge {
	fn get_fields(&self) -> Vec<JField> {
		vec![
			JField { name: "from", annotations: &[], value: self.from.to_jvalue() },
			JField { name: "to", annotations: &[], value: self.to.to_jvalue() },
			JField { name: "resolved", annotations: &[], value: self.resolved.to_jvalue() },
		]
	}
}
