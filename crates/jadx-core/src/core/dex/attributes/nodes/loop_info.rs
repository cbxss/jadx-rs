// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/LoopInfo.java

//! Java `public class LoopInfo`.
//!
//! TYPES.tsv: scope `body`, Rust type `LoopId`, equality `identity`. The object lives in the
//! method body's `loops` arena (`cx.body().rare().loops[id]`); `new LoopInfo(..)` builds the value and the
//! caller allocates it (allocation is storage only). Instance methods are associated functions
//! taking `(cx, this: LoopId)`.

use crate::core::dex::attributes::a_type;
#[allow(unused_imports)]
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::edge::Edge;
use crate::core::utils::block_utils;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::ids::{BlockId, LoopId};
use crate::java::util::HashSet;
use crate::java::{JList, JStr, JStrBuilder};

/// Java `public class LoopInfo`.
pub struct LoopInfo {
	/// Java `private final BlockNode start;`.
	start: BlockId,
	/// Java `private final BlockNode end;`.
	end: BlockId,
	/// Java `private final Set<BlockNode> loopBlocks;` (OWNERSHIP.tsv: `java_util::HashSet<BlockId>`).
	loop_blocks: HashSet<BlockId>,
	/// Java `private int id;`.
	id: i32,
	/// Java `private LoopInfo parentLoop;` (default null).
	parent_loop: Option<LoopId>,
}

impl LoopInfo {
	/// Java `public LoopInfo(BlockNode start, BlockNode end, Set<BlockNode> loopBlocks)`.
	/// The caller-supplied set is stored by reference in Java; here ownership is taken.
	pub fn new(start: BlockId, end: BlockId, loop_blocks: HashSet<BlockId>) -> LoopInfo {
		LoopInfo { start, end, loop_blocks, id: 0, parent_loop: None }
	}

	/// Java `public BlockNode getStart()`.
	pub fn get_start(cx: &Ctx<'_>, this: LoopId) -> BlockId {
		cx.body().rare().loops[this].start
	}

	/// Java `public BlockNode getEnd()`.
	pub fn get_end(cx: &Ctx<'_>, this: LoopId) -> BlockId {
		cx.body().rare().loops[this].end
	}

	/// Java `public Set<BlockNode> getLoopBlocks()` (live internal set).
	pub fn get_loop_blocks<'c>(cx: &'c Ctx<'_>, this: LoopId) -> &'c HashSet<BlockId> {
		&cx.body().rare().loops[this].loop_blocks
	}

	/// Java `public Set<BlockNode> getExitNodes()`.
	///
	/// Return source blocks of exit edges.
	/// Exit nodes belongs to loop (contains in `loopBlocks`)
	pub fn get_exit_nodes(cx: &Ctx<'_>, this: LoopId) -> HashSet<BlockId> {
		let mut nodes: HashSet<BlockId> = HashSet::new();
		let blocks = LoopInfo::get_loop_blocks(cx, this);
		for &block in blocks.iter() {
			// exit: successor node not from this loop, (don't change to getCleanSuccessors)
			for &s in BlockNode::get_successors(cx, block).iter() {
				if !blocks.contains(&s) && !cx.body().blocks[s].attr_node.contains_i_jadx_attr_type(&a_type::EXC_HANDLER) {
					nodes.add(block);
				}
			}
		}
		nodes
	}

	/// Java `public List<Edge> getExitEdges()`.
	///
	/// Return loop exit edges.
	pub fn get_exit_edges(cx: &Ctx<'_>, this: LoopId) -> JList<Edge> {
		let mut edges: JList<Edge> = JList::new();
		let blocks = LoopInfo::get_loop_blocks(cx, this);
		for &block in blocks.iter() {
			for &s in BlockNode::get_successors(cx, block).iter() {
				// don't use clean successors to include loop back edges
				if !blocks.contains(&s) && !block_utils::is_exception_handler_path(cx, s) {
					edges.add(Edge::new_block_node_block_node(block, s));
				}
			}
		}
		edges
	}

	/// Java `public BlockNode getPreHeader()`: `BlockUtils.selectOther(end, start.getPredecessors())`.
	pub fn get_pre_header(cx: &Ctx<'_>, this: LoopId) -> BlockId {
		let end = cx.body().rare().loops[this].end;
		let start = cx.body().rare().loops[this].start;
		block_utils::select_other(cx, end, BlockNode::get_predecessors(cx, start))
	}

	/// Java `public int getId()`.
	pub fn get_id(cx: &Ctx<'_>, this: LoopId) -> i32 {
		cx.body().rare().loops[this].id
	}

	/// Java `public void setId(int id)`.
	pub fn set_id(cx: &mut Ctx<'_>, this: LoopId, id: i32) {
		cx.body_mut().rare_mut().loops[this].id = id;
	}

	/// Java `public LoopInfo getParentLoop()`.
	pub fn get_parent_loop(cx: &Ctx<'_>, this: LoopId) -> Option<LoopId> {
		cx.body().rare().loops[this].parent_loop
	}

	/// Java `public void setParentLoop(LoopInfo parentLoop)`.
	pub fn set_parent_loop(cx: &mut Ctx<'_>, this: LoopId, parent_loop: Option<LoopId>) {
		cx.body_mut().rare_mut().loops[this].parent_loop = parent_loop;
	}

	/// Java `public boolean hasParent(LoopInfo searchLoop)`. `parent == searchLoop` is identity →
	/// `LoopId` equality.
	pub fn has_parent(cx: &Ctx<'_>, this: LoopId, search_loop: LoopId) -> bool {
		let mut parent: Option<LoopId> = cx.body().rare().loops[this].parent_loop;
		loop {
			let p = match parent {
				None => return false,
				Some(p) => p,
			};
			if p == search_loop {
				return true;
			}
			parent = LoopInfo::get_parent_loop(cx, p);
		}
	}

	/// Java `@Override public String toString()`: `"LOOP:" + id + ": " + start + "->" + end`.
	pub fn to_jstring(cx: &Ctx<'_>, this: LoopId) -> JStr {
		let info = &cx.body().rare().loops[this];
		let mut sb = JStrBuilder::new();
		sb.append_str("LOOP:");
		sb.append_str(&info.id.to_string());
		sb.append_str(": ");
		sb.append(&BlockNode::to_jstring(cx, info.start));
		sb.append_str("->");
		sb.append(&BlockNode::to_jstring(cx, info.end));
		sb.build()
	}
}

/// Java `Object.toString()` on a LoopInfo held generically (`AttrList<LoopInfo>`, `"" + obj`).
impl JavaToString for LoopId {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		LoopInfo::to_jstring(cx, *self)
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for LoopInfo {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.start.trace(m);
		self.end.trace(m);
		for b in self.loop_blocks.iter() {
			b.trace(m);
		}
		self.parent_loop.trace(m);
	}
}
