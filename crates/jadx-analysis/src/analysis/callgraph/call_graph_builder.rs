// Ported from jadx-commons/jadx-analysis/src/main/java/jadx/analysis/callgraph/CallGraphBuilder.java

use jadx_core::api::jadx_decompiler::JadxDecompiler;
use jadx_core::core::dex::info::class_info::ClassInfo;
use jadx_core::core::dex::info::method_info::MethodInfo;
use jadx_core::core::dex::nodes::class_node::ClassNode;
use jadx_core::core::dex::nodes::method_node::MethodNode;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::ir::{ClassInfoId, IdVec, MethodId, MethodInfoId, Shared};
use jadx_core::java::{JList, JStr};

use crate::analysis::callgraph::api::i_call_graph::ICallGraph;
use crate::analysis::callgraph::api::i_call_graph_builder::ICallGraphBuilder;
use crate::analysis::callgraph::api::i_call_graph_edge::ICallGraphEdge;
use crate::analysis::callgraph::api::i_call_graph_node::ICallGraphNode;
use crate::analysis::callgraph::call_graph::CallGraph;
use crate::analysis::callgraph::call_graph_edge::CallGraphEdge;
use crate::analysis::callgraph::call_graph_node::CallGraphNode;

/// Java `Map<MethodInfo, CallGraphNode> nodes = new HashMap<>()`: lookup only (`computeIfAbsent`,
/// never iterated), keyed by `MethodInfo.equals`, which is identity for the interned
/// `MethodInfo` objects (`InfoStorage.putMethod`), so a dense table by `MethodInfoId` is the same
/// map.
type NodesMap = IdVec<MethodInfoId, Option<Shared<dyn ICallGraphNode>>>;

/// Java `class CallGraphBuilder implements ICallGraphBuilder`.
pub(crate) struct CallGraphBuilder<'a> {
	/// Java `private final JadxDecompiler decompiler;`
	decompiler: &'a JadxDecompiler,
	/// Java `private boolean resolvedOnly = false;`
	resolved_only: bool,
	/// Java `private @Nullable String pkgFilter;`
	pkg_filter: Option<JStr>,
}

impl<'a> CallGraphBuilder<'a> {
	/// Java `public CallGraphBuilder(JadxDecompiler decompiler)`.
	pub(crate) fn new(decompiler: &'a JadxDecompiler) -> CallGraphBuilder<'a> {
		CallGraphBuilder { decompiler, resolved_only: false, pkg_filter: None }
	}

	/// Java `private List<ICallGraphEdge> collectEdges()`.
	fn collect_edges(&self) -> JList<Box<dyn ICallGraphEdge>> {
		// JAVA: AtomicInteger nodeId = new AtomicInteger();
		let mut node_id: i32 = 0;
		let mut nodes: NodesMap = IdVec::new();
		let mut edges: JList<Box<dyn ICallGraphEdge>> = JList::new();

		let root: &RootNode = self.decompiler.get_root();
		for &cls in root.get_classes_boolean(true).iter() {
			if self.ignore_pkg(root, ClassNode::get_class_info(root, cls)) {
				continue;
			}
			for &mth in ClassNode::get_methods(root, cls) {
				let this_node =
					get_call_graph_node_method_node_map_atomic_integer(root, mth, &mut nodes, &mut node_id);
				for &use_ in MethodNode::get_use_in(root, mth) {
					if self.ignore_pkg(root, ClassNode::get_class_info(root, MethodNode::get_declaring_class(root, use_))) {
						continue;
					}
					let use_in_node =
						get_call_graph_node_method_node_map_atomic_integer(root, use_, &mut nodes, &mut node_id);
					edges.add(Box::new(CallGraphEdge::new(use_in_node, this_node.clone())));
				}
				if !self.resolved_only {
					for &used in MethodNode::get_unresolved_used(root, mth) {
						if self.ignore_pkg(root, MethodInfo::get_decl_class(root, used)) {
							continue;
						}
						let used_node =
							get_call_graph_node_method_info_map_atomic_integer(used, &mut nodes, &mut node_id);
						edges.add(Box::new(CallGraphEdge::new(this_node.clone(), used_node)));
					}
				}
			}
		}
		edges
	}

	/// Java `private boolean ignorePkg(ClassInfo cls)`.
	fn ignore_pkg(&self, root: &RootNode, cls: ClassInfoId) -> bool {
		let Some(pkg_filter) = &self.pkg_filter else {
			return false;
		};
		!ClassInfo::get_full_name(root, cls).starts_with(pkg_filter)
	}
}

impl ICallGraphBuilder for CallGraphBuilder<'_> {
	fn resolved_only(&mut self, resolved: bool) -> &mut dyn ICallGraphBuilder {
		self.resolved_only = resolved;
		self
	}

	fn include_packages(&mut self, pkg_filter: &JStr) -> &mut dyn ICallGraphBuilder {
		self.pkg_filter =
			Some(if pkg_filter.ends_with(&JStr::from(".")) { pkg_filter.clone() } else { pkg_filter.concat(&JStr::from(".")) });
		self
	}

	fn build(&self) -> Box<dyn ICallGraph> {
		Box::new(CallGraph::new(self.decompiler.get_args_handle(), self.collect_edges()))
	}
}

/// `nodeId.incrementAndGet()`.
fn increment_and_get(node_id: &mut i32) -> i32 {
	*node_id = node_id.wrapping_add(1);
	*node_id
}

/// Java `private static CallGraphNode getCallGraphNode(MethodNode mth, Map<MethodInfo, CallGraphNode> nodes, AtomicInteger nodeId)`.
fn get_call_graph_node_method_node_map_atomic_integer(
	root: &RootNode,
	mth: MethodId,
	nodes: &mut NodesMap,
	node_id: &mut i32,
) -> Shared<dyn ICallGraphNode> {
	nodes
		.get_or_insert_with(MethodNode::get_method_info(root, mth), || {
			Shared::new(CallGraphNode::new_int_method_node(root, increment_and_get(node_id), mth)).upcast(|a| a as _)
		})
		.clone()
}

/// Java `private static CallGraphNode getCallGraphNode(MethodInfo mth, Map<MethodInfo, CallGraphNode> nodes, AtomicInteger nodeId)`.
fn get_call_graph_node_method_info_map_atomic_integer(
	mth: MethodInfoId,
	nodes: &mut NodesMap,
	node_id: &mut i32,
) -> Shared<dyn ICallGraphNode> {
	nodes
		.get_or_insert_with(mth, || {
			Shared::new(CallGraphNode::new_int_method_info(increment_and_get(node_id), mth)).upcast(|a| a as _)
		})
		.clone()
}
