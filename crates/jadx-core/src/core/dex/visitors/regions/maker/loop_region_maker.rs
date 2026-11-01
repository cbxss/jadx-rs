// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/maker/LoopRegionMaker.java

use std::collections::VecDeque;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::edge_insn_attr::{self, EdgeInsnAttr};
use crate::core::dex::attributes::nodes::loop_info::LoopInfo;
use crate::core::dex::attributes::nodes::loop_label_attr::LoopLabelAttr;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::edge::Edge;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::i_region;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::regions::conditions::condition_region::ConditionRegion;
use crate::core::dex::regions::conditions::if_info::{self, IfInfo};
use crate::core::dex::regions::loops::loop_region::LoopRegion;
use crate::core::dex::regions::region::Region;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::visitors::regions::maker::if_region_maker::{self, IfRegionMaker};
use crate::core::dex::visitors::regions::maker::region_maker::RegionMaker;
use crate::core::utils::block_utils;
use crate::core::utils::block_utils::{follow_empty_path_block_node, follow_empty_path_block_node_boolean, get_next_block, is_path_exists_block_node_block_node};
use crate::core::utils::blocks::block_set::BlockSet;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::list_utils;
use crate::core::utils::region_utils;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, BlockId, HandlerId, InsnId, LoopId, MethodId, RegionId, Shared};
use crate::java::util::HashSet;
use crate::java::JList;
use crate::jthrow;

/*
 * Definitions:
 * main loop body - the set of nodes that form a loop in the control flow graph e.g. they can all
 * reach the loop start and are all reachable from the loop start
 * loop exit edge - an edge with a source in the main loop body and a target outside the main loop
 * body
 * outblock - the first node after the entire loop has finished that should be regioned next
 * header block - an IF node that implements the loop condition
 * crossing - a block that is reachable from two different source nodes and represents where control
 * flow paths from the two blocks cross
 * exit block/node - an overloaded term. May mean the source or target of an exit edge, or a route
 * to exit the overall region e.g. the outblock
 */

/// Java `final class LoopRegionMaker` (package-private).
///
/// OWNERSHIP.tsv: `mth: MethodId`, `regionMaker: RegionMaker`, `ifMaker: IfRegionMaker` (value).
/// Java's `RegionMaker` creates this object and shares itself with it (a reference cycle), so the
/// region maker is held as a mutable borrow for the lifetime of this object (same shape as
/// `SwitchRegionMaker` / `SynchronizedRegionMaker`). Java's `ifMaker` is `regionMaker.ifMaker`,
/// an `IfRegionMaker(mth, regionMaker)` with no other state; since it also borrows the region
/// maker, it is re-created on demand (`if_maker()`) instead of being stored: same behavior.
pub(crate) struct LoopRegionMaker<'a> {
	mth: MethodId,
	region_maker: &'a mut RegionMaker,
}

/// Java `block.getAll(AType.LOOP)` (empty list when absent).
fn block_get_all_loops(cx: &Ctx<'_>, block: BlockId) -> Vec<LoopId> {
	match cx.body().blocks[block].get_all::<LoopId>(&a_type::LOOP) {
		Some(attr) => attr.get().get_list().to_vec(),
		None => Vec::new(),
	}
}

/// Java `block.getAll(AType.EDGE_INSN)` (empty list when absent).
fn block_get_all_edge_insns(cx: &Ctx<'_>, block: BlockId) -> Vec<EdgeInsnAttr> {
	match cx.body().blocks[block].get_all::<EdgeInsnAttr>(&a_type::EDGE_INSN) {
		Some(attr) => attr.get().get_list().to_vec(),
		None => Vec::new(),
	}
}

/// Java `List<BlockNode>.contains(block)` (`BlockNode.equals`).
fn list_contains_block(cx: &Ctx<'_>, list: &[BlockId], block: BlockId) -> bool {
	list.iter().any(|&b| BlockNode::java_equals(cx, block, b))
}

impl<'a> LoopRegionMaker<'a> {
	/// Java `LoopRegionMaker(MethodNode mth, RegionMaker regionMaker, IfRegionMaker ifMaker)`.
	/// The `ifMaker` argument is not stored (see the struct doc).
	pub(crate) fn new(mth: MethodId, region_maker: &'a mut RegionMaker) -> LoopRegionMaker<'a> {
		LoopRegionMaker { mth, region_maker }
	}

	/// Java field `ifMaker` (== `regionMaker.ifMaker`, stateless besides `mth`/`regionMaker`).
	fn if_maker(&mut self) -> IfRegionMaker<'_> {
		IfRegionMaker::new(self.mth, &mut *self.region_maker)
	}

	/// Java `BlockNode process(IRegion curRegion, LoopInfo loop, RegionStack stack)`.
	///
	/// The Java `stack` parameter is always `regionMaker.stack` (the only call sites,
	/// `RegionMaker.traverse`, pass their own field), so it is re-fetched from the region maker
	/// at each use (`get_stack_mut()`), which is the same object.
	pub(crate) fn process(&mut self, cx: &mut Ctx<'_>, cur_region: RegionId, loop_: LoopId) -> Option<BlockId> {
		let loop_start: BlockId = LoopInfo::get_start(cx, loop_);
		let mut exit_blocks_set: HashSet<BlockId> = LoopInfo::get_exit_nodes(cx, loop_);

		// set exit blocks scan order priority
		// this can help if loop has several exits (after using 'break' or 'return' in loop)
		let mut exit_blocks: JList<BlockId> = JList::with_capacity(exit_blocks_set.len());
		let next_start: Option<BlockId> = get_next_block(cx, loop_start);
		if let Some(next_start) = next_start {
			if exit_blocks_set.remove(&next_start) {
				exit_blocks.add(next_start);
			}
		}
		if exit_blocks_set.remove(&loop_start) {
			exit_blocks.add(loop_start);
		}
		let loop_end: BlockId = LoopInfo::get_end(cx, loop_);
		if exit_blocks_set.remove(&loop_end) {
			exit_blocks.add(loop_end);
		}
		exit_blocks.add_all(exit_blocks_set.iter().copied());

		let loop_region: Option<RegionId> = {
			jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.LoopRegionMaker", "process", "LoopRegionMaker.java", 80; "makeLoopRegion");
			self.make_loop_region(cx, cur_region, loop_, &exit_blocks)
		};
		let loop_region: RegionId = match loop_region {
			None => {
				let exit: Option<BlockId> = {
					jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.LoopRegionMaker", "process", "LoopRegionMaker.java", 82; "makeEndlessLoop");
					self.make_endless_loop(cx, cur_region, loop_, loop_start)
				};
				insert_continue(cx, loop_);
				return exit;
			}
			Some(r) => r,
		};
		i_region::get_sub_blocks_mut(cx, cur_region).add(Container::AbstractRegion(loop_region));
		let outer_region: Option<RegionId> = self.region_maker.get_stack_mut().peek_region();
		self.region_maker.get_stack_mut().push(loop_region);

		let mut cond_info: IfInfo = self.if_maker().build_if_info(cx, loop_region);
		let then_in_loop: bool = match cond_info.get_then_block() {
			Some(then_block) => LoopInfo::get_loop_blocks(cx, loop_).contains(&then_block),
			None => false,
		};
		if !then_in_loop {
			// invert loop condition if 'then' points to exit
			cond_info = if_info::invert(cx, cond_info);
		}
		ConditionRegion::update_condition_if_info(cx, loop_region, &cond_info);
		// prevent if's merge with loop condition
		cond_info.get_merged_blocks().for_each(cx, |cx, b| cx.body_mut().blocks[b].add_a_flag(AFlag::ADDED_TO_REGION));
		let merged_list: JList<BlockId> = cond_info.get_merged_blocks().to_list(cx);
		{
			let cx_ro: &Ctx<'_> = &*cx;
			exit_blocks.remove_if(|&b| list_contains_block(cx_ro, &merged_list, b));
		}

		if !exit_blocks.is_empty() {
			// Blocks associated with the loop condition
			let loop_condition_blocks: Vec<BlockId> = ConditionRegion::get_condition_blocks(cx, loop_region).to_vec();

			let exit_edges: JList<Edge> = LoopInfo::get_exit_edges(cx, loop_);
			for exit_edge in exit_edges.iter() {
				// An exit edge from the loop condition blocks
				let exit_source: BlockId = exit_edge.get_source();

				if list_contains_block(cx, &loop_condition_blocks, exit_source) {
					let out_block: BlockId = follow_empty_path_block_node(cx, exit_edge.get_target());

					let preds: Vec<BlockId> = BlockNode::get_predecessors(cx, out_block).to_vec();
					for &pred in preds.iter() {
						// Restarting search through exit edges from the beginning ("top")
						let exit_edges_top: JList<Edge> = LoopInfo::get_exit_edges(cx, loop_);
						for exit_edge_top in exit_edges_top.iter() {
							if !list_contains_block(cx, &loop_condition_blocks, exit_edge_top.get_source()) {
								if is_path_exists_block_node_block_node(cx, exit_edge_top.get_target(), pred)
									|| exit_edge_top.get_target() == out_block
								{
									self.insert_loop_break(
										cx,
										loop_,
										out_block,
										exit_edge_top.get_source(),
										&Edge::new_block_node_block_node(pred, out_block),
									);
								}
							}
						}
					}

					// Exit edge found - no need to check further regardless of break outcome
					break;
				}
			}
		}

		let mut out: Option<BlockId>;
		if LoopRegion::is_condition_at_end(cx, loop_region) {
			let then_block: Option<BlockId> = cond_info.get_then_block();
			out = if then_block == Some(LoopInfo::get_end(cx, loop_)) || then_block == Some(loop_start) {
				cond_info.get_else_block()
			} else {
				then_block
			};
			out = Some(block_utils::follow_empty_path_block_node(cx, out.expect("NPE: LoopRegionMaker.java:135: BlockUtils.followEmptyPath(out)")));
			cx.body_mut().blocks[loop_start].remove_i_jadx_attr_type(&a_type::LOOP);
			let loop_end: BlockId = LoopInfo::get_end(cx, loop_);
			cx.body_mut().blocks[loop_end].add_a_flag(AFlag::ADDED_TO_REGION);
			self.region_maker.get_stack_mut().add_exit(Some(loop_end));
			self.region_maker.clear_block_processed_state(cx, loop_start);
			let body: RegionId = {
				jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.LoopRegionMaker", "process", "LoopRegionMaker.java", 140; "makeRegion");
				self.region_maker.make_region(cx, loop_start)
			};
			LoopRegion::set_body(cx, loop_region, body);
			cx.body_mut().blocks[loop_start].add_attr_i_jadx_attr_type_t(&a_type::LOOP, loop_);
			let loop_end: BlockId = LoopInfo::get_end(cx, loop_);
			cx.body_mut().blocks[loop_end].remove_a_flag(AFlag::ADDED_TO_REGION);
		} else {
			out = cond_info.get_else_block(); // Following Jadx convention, this must be the next synthetic block, not actual (theoretical) out
											  // block
			if let (Some(outer_region), Some(out_block)) = (outer_region, out) {
				if cx.body().blocks[out_block].contains_a_flag(AFlag::LOOP_START)
					&& !block_get_all_loops(cx, out_block).contains(&loop_)
					&& region_utils::is_region_contains_block(cx, Container::AbstractRegion(outer_region), out_block)
				{
					// exit to already processed outer loop
					out = None;
				}
			}
			self.region_maker.get_stack_mut().add_exit(out);
			let loop_body: Option<BlockId> = cond_info.get_then_block();
			let body: RegionId;
			let is_empty_body: bool = match loop_body {
				Some(loop_body) => BlockNode::java_equals(cx, loop_body, loop_start),
				None => false,
			};
			if is_empty_body {
				// empty loop body
				body = Region::new(cx, loop_region);
			} else {
				// Java: makeRegion does Objects.requireNonNull(startBlock)
				jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.LoopRegionMaker", "process", "LoopRegionMaker.java", 162; "makeRegion");
				body = self.region_maker.make_region(cx, loop_body.expect("NPE: LoopRegionMaker.java:162: regionMaker.makeRegion(loopBody)"));
			}
			// add blocks from loop start to first condition block
			let condition_block: BlockId = cond_info.get_first_if_block(cx);
			if loop_start != condition_block {
				let mut blocks: HashSet<BlockId> = block_utils::get_all_paths_blocks(cx, loop_start, condition_block);
				blocks.remove(&condition_block);
				let blocks_list: Vec<BlockId> = blocks.iter().copied().collect();
				for &block in blocks_list.iter() {
					if BlockNode::get_instructions(cx, block).is_empty()
						&& !cx.body().blocks[block].contains_a_flag(AFlag::ADDED_TO_REGION)
						&& !region_utils::is_region_contains_block(cx, Container::AbstractRegion(body), block)
					{
						Region::add_i_container(cx, body, Container::BlockNode(block));
					}
				}
			}
			LoopRegion::set_body(cx, loop_region, body);
		}
		self.region_maker.get_stack_mut().pop();
		insert_continue(cx, loop_);
		out
	}

	/// Select loop exit and construct LoopRegion
	fn make_loop_region(&mut self, cx: &mut Ctx<'_>, cur_region: RegionId, loop_: LoopId, exit_blocks: &[BlockId]) -> Option<RegionId> {
		for &block in exit_blocks.iter() {
			// Ignore blocks that lead to exception handlers
			if cx.body().blocks[block].contains_i_jadx_attr_type(&a_type::EXC_HANDLER) {
				continue;
			}
			// Ignore blocks that do not branch based on an if statement
			let last_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(block)));
			match last_insn {
				None => continue,
				Some(last_insn) => {
					if InsnNode::get_type(cx, last_insn) != InsnType::IF {
						continue;
					}
				}
			}
			// Skip any nested if statements
			let loops: Vec<LoopId> = block_get_all_loops(cx, block);
			if !loops.is_empty() && loops[0] != loop_ {
				// skip nested loop condition
				continue;
			}
			let exit_at_loop_end: bool = is_exit_at_loop_end(cx, block, loop_);

			let loop_region: RegionId = LoopRegion::new(cx, cur_region, loop_, Some(block), exit_at_loop_end);

			let mut found: bool;
			let loop_start: BlockId = LoopInfo::get_start(cx, loop_);
			if block == loop_start || exit_at_loop_end || block_utils::is_empty_simple_path(cx, loop_start, block) {
				found = true;
			} else if list_contains_block(cx, BlockNode::get_predecessors(cx, block), loop_start) {
				LoopRegion::set_pre_condition(cx, loop_region, loop_start);
				// if we can't merge pre-condition this is not correct header
				found = LoopRegion::check_pre_condition(cx, loop_region);
			} else {
				found = false;
			}
			if found {
				let list: JList<LoopId> = MethodNode::get_all_loops_for_block(cx, self.mth, block);
				if list.len() >= 2 {
					// bad condition if successors going out of all loops
					let mut all_outer: bool = true;
					let clean_successors: Vec<BlockId> = BlockNode::get_clean_successors(cx, block).to_vec();
					for &outer_block in clean_successors.iter() {
						let mut out_loop_list: JList<LoopId> = MethodNode::get_all_loops_for_block(cx, self.mth, outer_block);
						out_loop_list.remove_first(|l| *l == loop_);
						if !out_loop_list.is_empty() {
							// goes to outer loop
							all_outer = false;
							break;
						}
					}
					if all_outer {
						found = false;
					}
				}
			}
			if found && !{
				jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.LoopRegionMaker", "makeLoopRegion", "LoopRegionMaker.java", 237; "checkLoopExits");
				self.check_loop_exits(cx, loop_, block)
			} {
				found = false;
			}
			if found {
				return Some(loop_region);
			}
		}
		// no exit found => endless loop
		None
	}
}

/// Java `private static boolean isExitAtLoopEnd(BlockNode exit, LoopInfo loop)`.
fn is_exit_at_loop_end(cx: &Ctx<'_>, exit: BlockId, loop_: LoopId) -> bool {
	let loop_end: BlockId = LoopInfo::get_end(cx, loop_);
	if exit == loop_end {
		return true;
	}
	let loop_start: BlockId = LoopInfo::get_start(cx, loop_);
	if BlockNode::get_instructions(cx, loop_start).is_empty()
		&& list_utils::is_single_element(BlockNode::get_successors(cx, loop_start), &exit)
	{
		return false;
	}
	BlockNode::get_instructions(cx, loop_end).is_empty() && list_utils::is_single_element(BlockNode::get_predecessors(cx, loop_end), &exit)
}

impl<'a> LoopRegionMaker<'a> {

	/*
	 * Check that the exits suggested by treating mainExitBlock as the header block
	 * are consistent with a loop condition
	 */
	fn check_loop_exits(&mut self, cx: &mut Ctx<'_>, loop_: LoopId, main_exit_block: BlockId) -> bool {
		let exit_edges: JList<Edge> = LoopInfo::get_exit_edges(cx, loop_);
		if exit_edges.len() < 2 {
			return true;
		}
		// If the header selected does not have an exit edge, raise an exception
		let main_edge_opt: Option<&Edge> = exit_edges.iter().find(|edge| edge.get_source() == main_exit_block);
		let main_exit_edge: &Edge = match main_edge_opt {
			None => {
				jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.LoopRegionMaker", "checkLoopExits", "LoopRegionMaker.java", 272; throws);
				jthrow!(JADX_RUNTIME_EXCEPTION, "Not found exit edge by exit block: {}", BlockNode::to_jstring(cx, main_exit_block))
			}
			Some(e) => e,
		};

		let main_out_block: BlockId = main_exit_edge.get_target();

		let first_work_after_main_exit_block: BlockId = block_utils::follow_empty_path_block_node(cx, main_out_block);
		let first_instructions: &[InsnId] = BlockNode::get_instructions(cx, first_work_after_main_exit_block);

		// If there is a direct path to a return from the header, all exits are inside the loop
		if first_instructions.len() == 1 && InsnNode::get_type(cx, first_instructions[0]) == InsnType::RETURN {
			return true;
		}

		// Otherwise the exit must lead to a valid out block
		self.valid_out_block(cx, first_work_after_main_exit_block, loop_)
	}

	/*
	 * An out block is valid if every exit path passes through it or doesn't cross any other exit path
	 * (permitting one block of duplication)
	 * @param outblock The proposed region exit block
	 * @param exitEdges All edges leaving a section at the start of the region e.g. edges leaving a loop
	 * body
	 */
	fn valid_out_block(&mut self, cx: &mut Ctx<'_>, out_block: BlockId, loop_: LoopId) -> bool {
		/*
		 * Not permitted:
		 * - An edge which cannot reach outblock, but does cross with another exit path
		 * --- This crossing could be on a path that never reaches outblock
		 * --- This crossing could be after outblock
		 * - An edge which can reach outblock, but has another crossing with an exit path
		 * --- This crossing could be before outblock
		 * --- This crossing could be after outblock
		 * --- This crossing could be on a branch that does not reach outblock
		 * Permitted:
		 * - If any of these inconsistent crossings occur at or near the method exit
		 * - If the node can reach the outblock but has no crossing there because it dominates the outnode
		 * - A number of other edge cases
		 */
		// Java: `loop.getExitEdges()` returns a new list each call; the queue owns its edges.
		let exit_edges: JList<Edge> = LoopInfo::get_exit_edges(cx, loop_);
		let mut edges_to_check: VecDeque<Edge> = exit_edges.into_iter().collect();

		while !edges_to_check.is_empty() {
			// Java: Queue.remove() (NoSuchElementException on empty; guarded above)
			let exit_edge: Edge = edges_to_check.pop_front().expect("NoSuchElementException");
			let exit_block: BlockId = exit_edge.get_target();

			// Get the dominance frontier of exitEdge.getTarget() only along paths through exitEdge

			let dominance_frontier: JList<BlockId>;
			if !exit_edge.is_synthetic() {
				let df = block_utils::get_dom_frontier_through_edge(cx, &exit_edge);
				dominance_frontier = block_utils::bit_set_to_blocks(cx, self.mth, df.as_ref());
			} else {
				dominance_frontier =
					block_utils::bit_set_to_blocks(cx, self.mth, BlockNode::get_dom_frontier(cx, exit_edge.get_target()));
			}

			if BlockNode::is_dominator(cx, out_block, exit_block) || out_block == exit_block {
				// Accept if the loop exit block is a dominator of the suggested out block
				continue;
			}

			for &crossing in dominance_frontier.iter() {
				if crossing == out_block {
					// Accept if the crossing is at the outblock
					continue;
				}
				if block_utils::is_exit_block_method_node_block_node(cx, self.mth, crossing) {
					// Accept if the crossing is at the method end
					continue;
				}

				// Find the first block after the crossing with instructions
				let mut first_instruction_block: BlockId = crossing;
				let c_insns_empty: bool = BlockNode::get_instructions(cx, crossing).is_empty();
				if c_insns_empty {
					first_instruction_block = block_utils::follow_empty_path_block_node(cx, crossing);
				}

				// Return false if the crossing doesn't satisfy any relevant edge case
				if !(self.via_valid_unclean_successor(cx, exit_block, crossing, loop_)
					|| self.no_work_before_end(cx, first_instruction_block, out_block)
					|| self.one_block_of_work_before_end(cx, first_instruction_block, out_block)
					|| self.is_nested_if_cross(cx, crossing, &mut edges_to_check)
					|| self.is_outer_outblock(cx, crossing, loop_))
				{
					return false;
				}
			}
		}
		true
	}

	/*
	 * @param exitBlock the target of an exit edge
	 * @param crossing the crossing block between exitBlock and a possible outblock
	 * @param loop the loop
	 */
	fn via_valid_unclean_successor(&self, cx: &Ctx<'_>, exit_block: BlockId, crossing: BlockId, loop_: LoopId) -> bool {
		// Return true if the path from exitBlock is to an exception handler or via a backwards loop edge
		// with continue

		if is_path_exists_block_node_block_node(cx, exit_block, crossing) {
			// This case does not apply if there is a path via clean successors
			return false;
		}

		// If to a loop start check if the backwards edge has a branch without a valid continue
		if cx.body().blocks[crossing].contains_a_flag(AFlag::LOOP_START) {
			// Note: This loop start cannot be for the internal loop else exitEdge would not leave the loop

			// Find the outer loop containing the loop start
			let mut parent: Option<LoopId> = LoopInfo::get_parent_loop(cx, loop_);
			let mut outer_loop: Option<LoopId> = None;
			while let Some(p) = parent {
				if LoopInfo::get_start(cx, p) == crossing {
					outer_loop = Some(p);
					break;
				}
				parent = LoopInfo::get_parent_loop(cx, p);
			}

			if let Some(outer_loop) = outer_loop {
				let loop_end: BlockId = LoopInfo::get_end(cx, outer_loop);
				let predecessors: Vec<BlockId> = BlockNode::get_predecessors(cx, loop_end).to_vec();
				if predecessors.len() > 1 {
					let outer_exit_nodes: HashSet<BlockId> = LoopInfo::get_exit_nodes(cx, outer_loop);
					for &predecessor in predecessors.iter() {
						// Do not accept if a predecessor to the loop end reachable from the exit would not have a
						// continue inserted
						if block_utils::is_path_exists_block_node_block_node(cx, exit_block, predecessor)
							&& !can_insert_continue(cx, predecessor, &predecessors, loop_end, &outer_exit_nodes)
						{
							return false;
						}
					}
				} else {
					// Do not accept if no continues would be placed
					return false;
				}
			}
		}

		// Accept if all branches have a valid continue or if not to a loop start (to an exception handler)
		true
	}

	/*
	 * @param firstInstructionBlock the first block containing instructions off the main loop body
	 * @param outBlock a possible outblock of the loop
	 */
	fn no_work_before_end(&self, cx: &Ctx<'_>, first_instruction_block: BlockId, out_block: BlockId) -> bool {
		// Return true if there is no work between the crossing and an exit block
		block_utils::is_exit_block_method_node_block_node(cx, self.mth, first_instruction_block) || first_instruction_block == out_block
	}

	/*
	 * @param firstInstructionBlock the first block containing instructions off the main loop body
	 * @param outBlock a possible outblock of the loop
	 */
	fn one_block_of_work_before_end(&self, cx: &Ctx<'_>, first_instruction_block: BlockId, out_block: BlockId) -> bool {
		// Return true if down every path there is no more than one block of work between the crossing and
		// an exit block
		let clean_successors: &[BlockId] = BlockNode::get_clean_successors(cx, first_instruction_block);
		if clean_successors.is_empty() {
			return false;
		}
		for &clean_successor in clean_successors.iter() {
			let next_instruction_block: BlockId = block_utils::follow_empty_path_block_node(cx, clean_successor);
			if !block_utils::is_exit_block_method_node_block_node(cx, self.mth, next_instruction_block)
				&& next_instruction_block != out_block
			{
				return false;
			}
		}
		true
	}

	/*
	 * @param crossing the block that may be the joint block of a merged if
	 * @param edgesToCheck the list of edges that will be processed to add to
	 */
	fn is_nested_if_cross(&mut self, cx: &mut Ctx<'_>, crossing: BlockId, edges_to_check: &mut VecDeque<Edge>) -> bool {
		// Return true if the crossing is due to merged control flow after a nested if
		// Add the edges out of the crossing to be investigated

		// If the crossing is the branch of a merged if, all predecessors will be synthetic up to the if
		// statements, and the first if statement will dominate the crossing
		let predecessors: Vec<BlockId> = BlockNode::get_predecessors(cx, crossing).to_vec();

		// Find a predecessor that dominates all other predecessors
		let mut possible_first_if: BlockId = block_utils::follow_empty_path_block_node_boolean(cx, predecessors[0], true);
		for &predecessor in predecessors.iter() {
			// Follow the predecessor up to the first node with instructions
			let possible_if: BlockId = follow_empty_path_block_node_boolean(cx, predecessor, true);
			if BlockNode::is_dominator(cx, crossing, possible_if) {
				possible_first_if = possible_if;
			}
		}

		// This case does not apply if a merged if cannot be made
		let current_if: Option<IfInfo> = if_region_maker::make_if_info(cx, self.mth, possible_first_if);
		let current_if: IfInfo = match current_if {
			None => return false,
			Some(i) => i,
		};

		// `Err(_)` is Java's `return null` (currentIf is not used afterwards).
		let merged_if: Result<IfInfo, IfInfo> = if_region_maker::merge_nested_if_nodes(cx, current_if);
		let merged_if: IfInfo = match merged_if {
			Err(_) => return false,
			Ok(i) => i,
		};

		// Note: work will be repeated for large merged ifs. Results could be cached to improve performance
		// Accept if following every predecessor path from the crossing reaches a merged if node
		let merged_blocks: &BlockSet = merged_if.get_merged_blocks();
		for &predecessor in predecessors.iter() {
			let possible_if: BlockId = follow_empty_path_block_node_boolean(cx, predecessor, true);
			if !merged_blocks.contains(cx, possible_if) {
				return false;
			}
		}

		// If this crossing is the result of merged ifs, check the next crossing after this one
		let place_holder_edge: Edge = Edge::new_block_node_block_node_boolean(crossing, crossing, true);
		if !edges_to_check.iter().any(|e| place_holder_edge.java_equals(cx, e)) {
			edges_to_check.push_back(place_holder_edge);
		}

		true
	}

	/*
	 * @param crossing the block that may be an outblock for a parent loop
	 * @param loop the inner loop currently being considered
	 */
	fn is_outer_outblock(&self, cx: &Ctx<'_>, crossing: BlockId, loop_: LoopId) -> bool {
		// Return true if the crossing is the outblock for an outer loop and is jumped to using a labelled
		// break

		let edge_insns: Vec<EdgeInsnAttr> = block_get_all_edge_insns(cx, crossing);
		for edge_insn in edge_insns.iter() {
			let insn: InsnId = edge_insn.get_insn();
			// If there is a break edge instruction
			if InsnNode::get_type(cx, insn) == InsnType::BREAK {
				let loops_broken_from: Vec<LoopId> = cx.body().insns[insn]
					.get_all::<LoopId>(&a_type::LOOP)
					.expect("NPE: LoopRegionMaker.java:510: insn.get(AType.LOOP).getList()")
					.get()
					.get_list()
					.to_vec();
				for &loop_broken_from in loops_broken_from.iter() {
					// If it is for a parent of the current loop
					if LoopInfo::has_parent(cx, loop_, loop_broken_from) {
						let target: BlockId = edge_insn.get_end();
						// If it points at the crossing
						if target == crossing {
							// Accept if the crossing block is already the target of a break instruction from a parent loop
							return true;
						}
					}
				}
			}
		}
		false
	}

	/// Java `private BlockNode makeEndlessLoop(IRegion curRegion, RegionStack stack, LoopInfo loop,
	/// BlockNode loopStart)`; `stack` is `regionMaker.stack` (see `process`).
	fn make_endless_loop(&mut self, cx: &mut Ctx<'_>, cur_region: RegionId, loop_: LoopId, loop_start: BlockId) -> Option<BlockId> {
		let loop_region: RegionId = LoopRegion::new(cx, cur_region, loop_, None, false);
		i_region::get_sub_blocks_mut(cx, cur_region).add(Container::AbstractRegion(loop_region));

		cx.body_mut().blocks[loop_start].remove_i_jadx_attr_type(&a_type::LOOP);
		self.region_maker.clear_block_processed_state(cx, loop_start);
		self.region_maker.get_stack_mut().push(loop_region);

		let mut out: Option<BlockId> = None;
		// insert 'break' for exits
		let exit_edges: JList<Edge> = LoopInfo::get_exit_edges(cx, loop_);
		if exit_edges.len() == 1 {
			let exit_edge: &Edge = &exit_edges[0];
			let exit: BlockId = exit_edge.get_target();
			if self.insert_loop_break(cx, loop_, exit, exit_edge.get_source(), exit_edge) {
				let next_block: Option<BlockId> = get_next_block(cx, exit);
				if let Some(next_block) = next_block {
					self.region_maker.get_stack_mut().add_exit(Some(next_block));
					out = Some(next_block);
				}
			}
		} else {
			'loop0: for exit_edge in exit_edges.iter() {
				let exit: BlockId = exit_edge.get_target();
				let df = block_utils::get_dom_frontier_through_edge(cx, exit_edge);
				let mut blocks: JList<BlockId> = block_utils::bit_set_to_blocks(cx, self.mth, df.as_ref());

				// Only select the method exit if there is no other valid outblock
				let method_exit: Option<BlockId> = MethodNode::get_exit_block(cx, self.mth);
				if let Some(method_exit) = method_exit {
					if list_contains_block(cx, &blocks, method_exit) {
						{
							let cx_ro: &Ctx<'_> = &*cx;
							blocks.remove_first(|&b| BlockNode::java_equals(cx_ro, method_exit, b));
						}
						blocks.add(method_exit);
					}
				}
				// JAVA: `blocks.contains(null)` is false when the method exit block is null.
				for &block in blocks.iter() {
					if block_utils::is_path_exists_block_node_block_node(cx, exit, block) {
						if self.valid_out_block(cx, block, loop_) {
							out = Some(block);
							break 'loop0;
						}
					} else if cx.body().blocks[block].contains_a_flag(AFlag::LOOP_START) {
						// Special case if there is no joining control flow before an outer loop back edge
						if self.valid_out_block(cx, exit, loop_) {
							out = Some(exit);
							break 'loop0;
						}
					}
				}
			}

			// Add breaks
			self.region_maker.get_stack_mut().add_exit(out);
			if let Some(out_block) = out {
				if out != MethodNode::get_exit_block(cx, self.mth) {
					// Add a break on every incoming edge where the predecessor is reachable from the loop
					let predecessors: Vec<BlockId> = BlockNode::get_predecessors(cx, out_block).to_vec();
					for &predecessor in predecessors.iter() {
						let loop_exit_edges: JList<Edge> = LoopInfo::get_exit_edges(cx, loop_);
						for exit_edge in loop_exit_edges.iter() {
							let target: BlockId = exit_edge.get_target();
							if block_utils::is_path_exists_block_node_block_node(cx, exit_edge.get_target(), predecessor)
								|| target == out_block
							{
								self.insert_loop_break(
									cx,
									loop_,
									out_block,
									exit_edge.get_source(),
									&Edge::new_block_node_block_node(predecessor, out_block),
								);
							}
						}
					}
				}
			}
		}

		let body: RegionId = {
			jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.LoopRegionMaker", "makeEndlessLoop", "LoopRegionMaker.java", 590; "makeRegion");
			self.region_maker.make_region(cx, loop_start)
		};
		let loop_end: BlockId = LoopInfo::get_end(cx, loop_);
		if !region_utils::is_region_contains_block(cx, Container::AbstractRegion(body), loop_end)
			&& !cx.body().blocks[loop_end].contains_i_jadx_attr_type(&a_type::EXC_HANDLER)
			&& !self.in_exception_handler_blocks(cx, loop_end)
		{
			Region::get_sub_blocks_mut(cx, body).push(Container::BlockNode(loop_end));
		}
		LoopRegion::set_body(cx, loop_region, body);

		if out.is_none() {
			let next: Option<BlockId> = get_next_block(cx, loop_end);
			// JAVA: isRegionContainsBlock(body, null) is false (no sub block is null), so a null
			// `next` yields null either way.
			out = match next {
				Some(next) => {
					if region_utils::is_region_contains_block(cx, Container::AbstractRegion(body), next) {
						None
					} else {
						Some(next)
					}
				}
				None => None,
			};
		}
		self.region_maker.get_stack_mut().pop();
		cx.body_mut().blocks[loop_start].add_attr_i_jadx_attr_type_t(&a_type::LOOP, loop_);
		out
	}

	fn in_exception_handler_blocks(&self, cx: &Ctx<'_>, loop_end: BlockId) -> bool {
		if MethodNode::get_exception_handlers_count(cx, self.mth) == 0 {
			return false;
		}
		let handlers: &[HandlerId] = MethodNode::get_exception_handlers(cx, self.mth);
		for &eh in handlers.iter() {
			if list_contains_block(cx, ExceptionHandler::get_blocks(cx, eh), loop_end) {
				return true;
			}
		}
		false
	}

	fn can_insert_break(&self, cx: &Ctx<'_>, exit: BlockId) -> bool {
		if block_utils::contains_exit_insn(cx, BlockRef::BlockNode(exit)) {
			return false;
		}
		let simple_path: JList<BlockId> = block_utils::build_simple_path(cx, Some(exit));
		if !simple_path.is_empty() {
			let last_block: BlockId = simple_path[simple_path.len() - 1];
			if BlockNode::is_mth_exit_block(cx, last_block)
				|| BlockNode::is_return_block(cx, last_block)
				|| MethodNode::is_pre_exit_block(cx, self.mth, last_block)
			{
				return false;
			}
		}
		// check if there no outer switch (TODO: very expensive check)
		let enter_block: BlockId = MethodNode::get_enter_block(cx, self.mth).expect("NPE: LoopRegionMaker.java:634: mth.getEnterBlock()");
		let paths: HashSet<BlockId> = block_utils::get_all_paths_blocks(cx, enter_block, exit);
		for &block in paths.iter() {
			if block_utils::check_last_insn_type(cx, BlockRef::BlockNode(block), InsnType::SWITCH) {
				return false;
			}
		}
		true
	}

	/*
	 * Insert a break instruction where exitEdge meets loopExit
	 * @param stack the region stack
	 * @param loop the loop being broken out of
	 * @param loopExit the outblock for loop
	 * @param blockOnLoop an exit block on loop through which exitEdge is reachable
	 * @param exitEdge an edge on the path between blockOnLoop and loopExit indicative of the breaking
	 * path
	 */
	/// `stack` is `regionMaker.stack` (see `process`).
	fn insert_loop_break(
		&mut self,
		cx: &mut Ctx<'_>,
		loop_: LoopId,
		loop_exit: BlockId,
		block_on_loop: BlockId,
		exit_edge: &Edge,
	) -> bool {
		let mut exit: Option<BlockId> = Some(exit_edge.get_target());
		// Java `Edge insertEdge`: either the `exitEdge` reference or a new edge.
		let mut insert_edge_is_exit_edge: bool = false;
		let mut new_insert_edge: Option<Edge> = None;
		let mut confirm: bool = false;
		// process special cases:
		// 1. jump to outer loop
		let exit_end: BlockId = block_utils::follow_empty_path_block_node(cx, exit.expect("NPE: LoopRegionMaker.java:658: BlockUtils.followEmptyPath(exit)"));
		let loops: Vec<LoopId> = block_get_all_loops(cx, exit_end);
		for &loop_at_end in loops.iter() {
			if loop_at_end != loop_ && LoopInfo::has_parent(cx, loop_, loop_at_end) {
				insert_edge_is_exit_edge = true;
				confirm = true;
				break;
			}
		}

		if !confirm {
			// Start search from the next edge if the target is simple (e.g. first
			// node after loop exit)
			let cur_exit: BlockId = exit.expect("NPE: LoopRegionMaker.java:671: BlockUtils.followEmptyPath(exit)");
			let is_simple: bool = block_utils::follow_empty_path_block_node(cx, cur_exit) != cur_exit;
			let mut insert_block: Option<BlockId> = if is_simple { None } else { Some(exit_edge.get_source()) };
			let mut visited: BlockSet = BlockSet::new(cx, self.mth);
			loop {
				let cur: BlockId = match exit {
					None => break,
					Some(e) => e,
				};
				if visited.contains(cx, cur) {
					break;
				}
				visited.add(cx, cur);
				if let Some(ib) = insert_block {
					if is_path_exists_block_node_block_node(cx, loop_exit, cur) {
						// found cross
						if self.can_insert_break(cx, ib) {
							new_insert_edge = Some(Edge::new_block_node_block_node(ib, cur));
							confirm = true;
							break;
						}
						return false;
					}
				}
				insert_block = Some(cur);
				let cs: &[BlockId] = BlockNode::get_clean_successors(cx, cur);
				exit = if cs.len() == 1 { Some(cs[0]) } else { None };
			}
		}
		if !confirm {
			return false;
		}
		let break_insn: InsnId = InsnNode::new_insn_type_int(cx, InsnType::BREAK, 0);
		cx.body_mut().insns[break_insn].add_attr_i_jadx_attr_type_t(&a_type::LOOP, loop_);
		{
			let insert_edge: &Edge = if insert_edge_is_exit_edge {
				exit_edge
			} else {
				new_insert_edge.as_ref().expect("NPE: LoopRegionMaker.java:698: EdgeInsnAttr.addEdgeInsn(insertEdge, breakInsn)")
			};
			edge_insn_attr::add_edge_insn_edge_insn_node(cx, insert_edge, break_insn);
		}
		self.region_maker.get_stack_mut().add_exit(exit);
		// add label to 'break' if needed
		self.add_break_label(cx, block_on_loop, exit.expect("NPE: LoopRegionMaker.java:701: addBreakLabel(blockOnLoop, exit, breakInsn)"), break_insn);
		true
	}

	/*
	 * Adds a label to a break instruction if reaching the exit from the loop involves leaving multiple
	 * loops
	 * @param blockOnLoop the exit block on the loop to which breakInsn is currently associated
	 * @param exit the out block of the loop to which breakInsn is currently associated
	 * @param breakInsn a break instruction
	 */
	fn add_break_label(&self, cx: &mut Ctx<'_>, block_on_loop: BlockId, exit: BlockId, break_insn: InsnId) {
		let exit_loop: JList<LoopId> = MethodNode::get_all_loops_for_block(cx, self.mth, exit);
		if !exit_loop.is_empty() {
			return;
		}
		let in_loops: JList<LoopId> = MethodNode::get_all_loops_for_block(cx, self.mth, block_on_loop);
		if in_loops.len() < 2 {
			return;
		}
		// search for parent loop
		let mut parent_loop: Option<LoopId> = None;
		for &loop_ in in_loops.iter() {
			if LoopInfo::get_parent_loop(cx, loop_).is_none() {
				parent_loop = Some(loop_);
				break;
			}
		}
		let parent_loop: LoopId = match parent_loop {
			None => return,
			Some(p) => p,
		};
		if LoopInfo::get_end(cx, parent_loop) != exit && !LoopInfo::get_exit_nodes(cx, parent_loop).contains(&exit) {
			let label_attr: AttrRef<LoopLabelAttr> = Shared::new(LoopLabelAttr::new(parent_loop));
			cx.body_mut().insns[break_insn].add_attr_i_jadx_attribute(label_attr.clone().upcast(|a| a as _));
			let parent_start: BlockId = LoopInfo::get_start(cx, parent_loop);
			cx.body_mut().blocks[parent_start].add_attr_i_jadx_attribute(label_attr.upcast(|a| a as _));
		}
	}
}

fn insert_continue(cx: &mut Ctx<'_>, loop_: LoopId) {
	let loop_end: BlockId = LoopInfo::get_end(cx, loop_);
	let predecessors: Vec<BlockId> = BlockNode::get_predecessors(cx, loop_end).to_vec();
	if predecessors.len() <= 1 {
		return;
	}
	let loop_exit_nodes: HashSet<BlockId> = LoopInfo::get_exit_nodes(cx, loop_);
	for &pred in predecessors.iter() {
		if can_insert_continue(cx, pred, &predecessors, loop_end, &loop_exit_nodes) {
			let cont: InsnId = InsnNode::new_insn_type_int(cx, InsnType::CONTINUE, 0);
			BlockNode::get_instructions_mut(cx, pred).add(cont);
		}
	}
}

fn can_insert_continue(
	cx: &Ctx<'_>,
	pred: BlockId,
	predecessors: &[BlockId],
	loop_end: BlockId,
	loop_exit_nodes: &HashSet<BlockId>,
) -> bool {
	if !cx.body().blocks[pred].contains_a_flag(AFlag::SYNTHETIC)
		|| block_utils::check_last_insn_type(cx, BlockRef::BlockNode(pred), InsnType::CONTINUE)
	{
		return false;
	}
	let preds: &[BlockId] = BlockNode::get_predecessors(cx, pred);
	if preds.is_empty() {
		return false;
	}
	let code_pred: BlockId = preds[0];
	if cx.body().blocks[code_pred].contains_a_flag(AFlag::ADDED_TO_REGION) {
		return false;
	}
	if BlockNode::is_dominator(cx, loop_end, code_pred) || loop_exit_nodes.contains(&code_pred) {
		return false;
	}
	if is_dominated_on_blocks(cx, code_pred, predecessors) {
		return false;
	}
	if !block_get_all_edge_insns(cx, pred).is_empty() {
		// if we've already inserted a break, don't also insert a continue in the same spot
		let insns: Vec<EdgeInsnAttr> = block_get_all_edge_insns(cx, pred);
		for insn in insns.iter() {
			if InsnNode::get_type(cx, insn.get_insn()) == InsnType::BREAK {
				return false;
			}
		}
	}
	let mut goto_exit: bool = false;
	for &exit in loop_exit_nodes.iter() {
		if block_utils::is_path_exists_block_node_block_node(cx, code_pred, exit) {
			goto_exit = true;
			break;
		}
	}
	goto_exit
}

fn is_dominated_on_blocks(cx: &Ctx<'_>, dom: BlockId, blocks: &[BlockId]) -> bool {
	for &node in blocks.iter() {
		if !BlockNode::is_dominator(cx, node, dom) {
			return false;
		}
	}
	true
}
