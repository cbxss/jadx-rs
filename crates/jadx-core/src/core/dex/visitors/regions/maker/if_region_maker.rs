// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/maker/IfRegionMaker.java

use crate::core::consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::edge_insn_attr::EdgeInsnAttr;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::if_node::IfNode;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::i_region;
use crate::core::dex::nodes::insn_container::InsnContainer;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::regions::conditions::condition_region::ConditionRegion;
use crate::core::dex::regions::conditions::if_condition::{self, Mode};
use crate::core::dex::regions::conditions::if_info::{self, IfInfo};
use crate::core::dex::regions::conditions::if_region::IfRegion;
use crate::core::dex::regions::loops::loop_region::LoopRegion;
use crate::core::dex::regions::region::Region;
use crate::core::dex::trycatch::exc_handler_attr::ExcHandlerAttr;
use crate::core::dex::trycatch::try_catch_block_attr::TryCatchBlockAttr;
use crate::core::dex::visitors::regions::maker::region_maker::RegionMaker;
use crate::core::utils::block_utils;
use crate::core::utils::block_utils::{
	bit_set_to_blocks, bit_set_to_one_block, follow_empty_path_block_node_boolean, get_bottom_block_list_boolean,
	get_path_cross_method_node_block_node_block_node, is_equal_paths, is_equal_return_blocks, is_path_exists_block_node_block_node,
	new_blocks_bit_set, CleanReach,
};
use crate::core::utils::blocks::block_set::BlockSet;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, CondId, HandlerId, InsnContainerId, InsnId, LoopId, MethodId, RegionId, TryBlockId};
// JAVA: java.util.BitSet — needs crate::java::util::BitSet (not yet in the shared core; same
// gap as block_utils.rs / switch_region_maker.rs). checkForTernaryInCondition compares dom
// frontiers with `==`, which must follow Java `BitSet.equals` (logical bits only, ignoring word
// capacity).
use crate::java::util::{BitSet, HashSet};
use crate::jthrow;

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(IfRegionMaker.class);
// (logging goes through `tracing`).

/// Java `final class IfRegionMaker`.
///
/// OWNERSHIP.tsv: `mth: MethodId` (root), `regionMaker: RegionMaker` (value, borrowed). The
/// `RegionMaker` creates this object (`new IfRegionMaker(mth, this)`) and shares itself with it,
/// so it is held as a mutable borrow for the lifetime of this object (same shape as
/// `SwitchRegionMaker` / `SynchronizedRegionMaker`).
pub struct IfRegionMaker<'a> {
	mth: MethodId,
	region_maker: &'a mut RegionMaker,
}

impl<'a> IfRegionMaker<'a> {
	/// Java `IfRegionMaker(MethodNode mth, RegionMaker regionMaker)` (package-private).
	pub(crate) fn new(mth: MethodId, region_maker: &'a mut RegionMaker) -> IfRegionMaker<'a> {
		IfRegionMaker { mth, region_maker }
	}

	/// Java `@Nullable BlockNode process(IRegion currentRegion, BlockNode block, IfNode ifnode, RegionStack stack)`.
	///
	/// The Java `stack` parameter is always `regionMaker.stack` (the only call site,
	/// `RegionMaker.traverse`, passes its own field), so it is not a separate parameter here: it is
	/// re-fetched from the region maker at each use (`get_stack_mut()`), which is the same object.
	pub(crate) fn process(&mut self, cx: &mut Ctx<'_>, current_region: RegionId, block: BlockId, ifnode: InsnId) -> Option<BlockId> {
		if cx.body().blocks[block].attr_node.contains_a_flag(AFlag::ADDED_TO_REGION) {
			// block already included in other 'if' region
			return IfNode::get_then_block(cx, ifnode);
		}
		let current_if: Option<IfInfo> = make_if_info(cx, self.mth, block);
		let Some(mut current_if) = current_if else {
			return None;
		};
		// Ok = Java non-null result; Err = Java null, handing back the caller's own currentIf.
		match merge_nested_if_nodes(cx, current_if) {
			Ok(merged_if) => {
				current_if = merged_if;
			}
			Err(unmerged_if) => {
				current_if = unmerged_if;
				// invert simple condition (compiler often do it)
				// ensure that we only ever invert once, because if multiple regions contain this block
				// we'll change the block after it's already been included in a region, which can cause
				// other regions containing the block to believe the condition has been flipped when it
				// has not, or vice versa.
				if !cx.body().blocks[block].attr_node.contains_a_flag(AFlag::DONT_INVERT) {
					current_if = if_info::invert(cx, current_if);
					cx.body_mut().blocks[block].attr_node.add_a_flag(AFlag::DONT_INVERT);
				}
			}
		}
		// `currentIf` is moved into restructureIf; on its null path Java only calls
		// `info.setOutBlock(..)` before returning, so `currentIf.getMergedBlocks().size()` read
		// afterwards equals the size read here.
		let current_merged_size: i32 = current_if.get_merged_blocks().size();
		let modified_if: Option<IfInfo> = self.restructure_if(cx, block, current_if);
		if let Some(modified_if) = modified_if {
			current_if = modified_if;
		} else {
			if current_merged_size <= 1 {
				return None;
			}
			// JAVA: makeIfInfo may return null here; restructureIf(block, null) then NPEs on
			// info.getThenBlock().
			let remade: IfInfo = make_if_info(cx, self.mth, block).expect("NPE: info.getThenBlock()");
			let restructured: Option<IfInfo> = self.restructure_if(cx, block, remade);
			match restructured {
				Some(restructured) => current_if = restructured,
				None => {
					// all attempts failed
					return None;
				}
			}
		}
		confirm_merge(cx, &mut current_if);

		let if_region: RegionId = IfRegion::new(cx, current_region);
		ConditionRegion::update_condition_if_info(cx, if_region, &current_if);
		i_region::get_sub_blocks_mut(cx, current_region).add(Container::AbstractRegion(if_region));

		let out_block: Option<BlockId> = current_if.get_out_block();
		self.region_maker.get_stack_mut().push(if_region);
		self.region_maker.get_stack_mut().add_exit(out_block);

		let then_block: Option<BlockId> = current_if.get_then_block();
		match then_block {
			None => {
				// empty then block, not normal, but maybe correct
				let then_region: RegionId = Region::new(cx, if_region);
				IfRegion::set_then_region(cx, if_region, Some(Container::AbstractRegion(then_region)));
			}
			Some(then_block) => {
				let then_region: RegionId = self.region_maker.make_region(cx, then_block);
				IfRegion::set_then_region(cx, if_region, Some(Container::AbstractRegion(then_region)));
			}
		}
		let else_block: Option<BlockId> = current_if.get_else_block();
		match else_block {
			Some(else_block) if !self.region_maker.get_stack_mut().contains_exit(else_block) => {
				let else_region: RegionId = self.region_maker.make_region(cx, else_block);
				IfRegion::set_else_region(cx, if_region, Some(Container::AbstractRegion(else_region)));
			}
			_ => {
				// elseBlock == null || stack.containsExit(elseBlock)
				IfRegion::set_else_region(cx, if_region, None);
			}
		}

		// insert edge insns in new 'else' branch
		if IfRegion::get_else_region(cx, if_region).is_none() {
			if let Some(out_block) = out_block {
				// Java `outBlock.getAll(AType.EDGE_INSN)`: empty list when the attribute is absent.
				// Snapshot of the elements (the attribute guard is not held across calls).
				// Elements are `EdgeInsnAttr` values (same element type as EdgeInsnAttr.addEdgeInsn stores).
				let edge_insn_attrs: Vec<EdgeInsnAttr> =
					match cx.body().blocks[out_block].attr_node.get_all::<EdgeInsnAttr>(&a_type::EDGE_INSN) {
						Some(list) => list.get_ref().get_list().iter().cloned().collect(),
						None => Vec::new(),
					};
				if !edge_insn_attrs.is_empty() {
					let mut instructions: Vec<InsnId> = Vec::new();
					for edge_insn_attr in edge_insn_attrs.iter() {
						let (edge_end, edge_start, edge_insn): (BlockId, BlockId, InsnId) =
							(edge_insn_attr.get_end(), edge_insn_attr.get_start(), edge_insn_attr.get_insn());
						if BlockNode::java_equals(cx, edge_end, out_block) {
							let start: BlockId = follow_empty_path_block_node_boolean(cx, edge_start, true);
							if current_if.get_merged_blocks().contains(cx, start) {
								instructions.push(edge_insn);
							}
						}
					}

					if !instructions.is_empty() {
						let else_region: RegionId = Region::new(cx, if_region);
						let new_block: InsnContainerId = InsnContainer::new_list(cx, instructions);
						Region::add_i_container(cx, else_region, Container::InsnContainer(new_block));
						IfRegion::set_else_region(cx, if_region, Some(Container::AbstractRegion(else_region)));
					}
				}
			}
		}

		self.region_maker.get_stack_mut().pop();
		out_block
	}

	/// Java `@NotNull IfInfo buildIfInfo(LoopRegion loopRegion)`.
	pub(crate) fn build_if_info(&mut self, cx: &mut Ctx<'_>, loop_region: RegionId) -> IfInfo {
		// JAVA: makeIfInfo(mth, null) returns null (getLastInsn(null) == null); a null condInfo
		// then NPEs in searchNestedIf -> mergeNestedIfNodes.
		let header: Option<BlockId> = LoopRegion::get_header(cx, loop_region);
		let cond_info: Option<IfInfo> = match header {
			Some(header) => make_if_info(cx, self.mth, header),
			None => None,
		};
		let mut cond_info: IfInfo = search_nested_if(cx, cond_info.expect("NPE: currentIf.getThenBlock()"));
		confirm_merge(cx, &mut cond_info);
		cond_info
	}

	/// Java `IfInfo restructureIf(BlockNode block, IfInfo info)`.
	fn restructure_if(&mut self, cx: &mut Ctx<'_>, block: BlockId, info: IfInfo) -> Option<IfInfo> {
		let mut info: IfInfo = info;
		let then_block: Option<BlockId> = info.get_then_block();
		let else_block: Option<BlockId> = info.get_else_block();

		if objects_equals(cx, then_block, else_block) {
			let mut if_info: IfInfo = IfInfo::new_if_info_block_node_block_node(info, None, None);
			if_info.set_out_block(then_block);
			return Some(if_info);
		}

		// select 'then', 'else' and 'exit' blocks
		if cx.body().blocks[then_block.expect("NPE: thenBlock.contains()")].attr_node.contains_a_flag(AFlag::RETURN)
			&& cx.body().blocks[else_block.expect("NPE: elseBlock.contains()")].attr_node.contains_a_flag(AFlag::RETURN)
		{
			info.set_out_block(None);
			return Some(info);
		}
		// init outblock, which will be used in isBadBranchBlock to compare with branch block
		let out: Option<BlockId> = find_out_block(cx, self.mth, then_block, else_block);
		info.set_out_block(out);

		let bad_then: bool = is_bad_branch_block(cx, &info, then_block.expect("NPE: block.contains()"));
		let bad_else: bool = is_bad_branch_block(cx, &info, else_block.expect("NPE: block.contains()"));
		if bad_then && bad_else {
			if consts::DEBUG_RESTRUCTURE {
				// JAVA: LOG.debug("Stop processing blocks after 'if': {}, method: {}", info.getMergedBlocks(), mth);
				unreachable!("DEBUG-only (DEBUG_RESTRUCTURE = false): IfRegionMaker.java:197");
			}
			return None;
		}
		if bad_else {
			info = IfInfo::new_if_info_block_node_block_node(info, then_block, None);
			info.set_out_block(else_block);
		} else if bad_then {
			info = if_info::invert(cx, info);
			info = IfInfo::new_if_info_block_node_block_node(info, else_block, None);
			info.set_out_block(then_block);
		}

		// getPathCross may not find outBlock (e.g. one branch has return, outBlock definitely is
		// null), so should check further
		if info.get_out_block().is_none() {
			let scope_out_block_then: Option<BlockId> = self.find_scope_out_block(cx, info.get_then_block());
			let scope_out_block_else: Option<BlockId> = self.find_scope_out_block(cx, info.get_else_block());
			if scope_out_block_then.is_none() && scope_out_block_else.is_some() {
				info.set_out_block(scope_out_block_else);
			} else if scope_out_block_then.is_some() && scope_out_block_else.is_none() {
				info.set_out_block(scope_out_block_then);
			} else if scope_out_block_then.is_some() && scope_out_block_then == scope_out_block_else {
				info.set_out_block(scope_out_block_then);
			}
		}

		if block_utils::is_back_edge(cx, block, info.get_out_block()) {
			info.set_out_block(None);
		}
		Some(info)
	}

	/// if startBlock is in a (try) scope, find the scope end as outBlock
	///
	/// Java `private @Nullable BlockNode findScopeOutBlock(BlockNode startBlock)`.
	fn find_scope_out_block(&self, cx: &Ctx<'_>, start_block: Option<BlockId>) -> Option<BlockId> {
		let Some(start_block) = start_block else {
			return None;
		};
		let dom_frontiers = bit_set_to_blocks(cx, self.mth, BlockNode::get_dom_frontier(cx, start_block));
		let mut scope_out_block: Option<BlockId> = None;

		// find handler from domFrontier(could be scope end), if domFrontier is handler
		// and its topSplitter dominates branch block, then branch should end
		for &dom_frontier in dom_frontiers.iter() {
			let handler = cx.body().blocks[dom_frontier].attr_node.get::<ExcHandlerAttr>(&a_type::EXC_HANDLER);
			let Some(handler) = handler else {
				continue;
			};
			let (try_block, handler_id): (TryBlockId, HandlerId) = {
				let h = handler.get_ref();
				(h.get_try_block(cx).expect("NPE: handler.getTryBlock()"), h.get_handler())
			};
			let top_splitter: Option<BlockId> = TryCatchBlockAttr::get_top_splitter(cx, try_block);
			if BlockNode::is_dominator(cx, start_block, top_splitter.expect("NPE: block.getId()")) {
				scope_out_block = block_utils::get_try_and_handler_cross_block(cx, self.mth, handler_id);
				break;
			}
		}
		if let Some(scope_out_block) = scope_out_block {
			// check if out block still inside scope limited by 'exit' blocks
			let exits: Vec<BlockId> = self.region_maker.get_stack().get_exits().iter().copied().collect();
			for exit in exits {
				if is_path_exists_block_node_block_node(cx, exit, scope_out_block) {
					return None;
				}
			}
		}
		scope_out_block
	}
}

/// Java `Objects.equals(a, b)` on two nullable `BlockNode`s (`BlockNode.equals` compares `cid`).
fn objects_equals(cx: &Ctx<'_>, a: Option<BlockId>, b: Option<BlockId>) -> bool {
	match (a, b) {
		(None, None) => true,
		(Some(a), Some(b)) => a == b || BlockNode::java_equals(cx, a, b),
		_ => false,
	}
}

/// Java `@Nullable static IfInfo makeIfInfo(MethodNode mth, BlockNode ifBlock)`.
pub(crate) fn make_if_info(cx: &mut Ctx<'_>, mth: MethodId, if_block: BlockId) -> Option<IfInfo> {
	let last_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(if_block)));
	let last_insn: InsnId = match last_insn {
		Some(last_insn) if InsnNode::get_type(cx, last_insn) == InsnType::IF => last_insn,
		_ => return None,
	};
	// (IfNode) lastInsn: same InsnId, IfNode accessors match on the kind.
	let if_node: InsnId = last_insn;
	let condition: CondId = if_condition::from_if_node(cx, if_node);
	let then_block: Option<BlockId> = IfNode::get_then_block(cx, if_node);
	let else_block: Option<BlockId> = IfNode::get_else_block(cx, if_node);
	// IfNode then/else are set by initBlocks before region making (rule 14a).
	let mut info: IfInfo = IfInfo::new_method_node_if_condition_block_node_block_node(
		cx,
		mth,
		condition,
		then_block.expect("NPE: IfRegionMaker.java:162: ifNode.getThenBlock()"),
		else_block.expect("NPE: IfRegionMaker.java:162: ifNode.getElseBlock()"),
	);
	info.get_merged_blocks_mut().add(cx, if_block);
	Some(info)
}

/// Java `static IfInfo searchNestedIf(IfInfo info)`.
pub(crate) fn search_nested_if(cx: &mut Ctx<'_>, info: IfInfo) -> IfInfo {
	match merge_nested_if_nodes(cx, info) {
		Ok(next) => next,
		Err(info) => info,
	}
}

/// Java `static @Nullable BlockNode findOutBlock(MethodNode mth, BlockNode thenBlock, BlockNode elseBlock)`.
pub(crate) fn find_out_block(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	then_block: Option<BlockId>,
	else_block: Option<BlockId>,
) -> Option<BlockId> {
	if then_block == else_block {
		return then_block;
	}
	let (Some(then_block), Some(else_block)) = (then_block, else_block) else {
		return None;
	};

	let mut then_dom_frontier: BitSet = new_blocks_bit_set(cx, mth);
	then_dom_frontier.or(BlockNode::get_dom_frontier(cx, then_block).expect("NPE: thenBlock.getDomFrontier()"));
	then_dom_frontier.set_int(BlockNode::get_pos(cx, then_block));

	let mut else_dom_frontier: BitSet = new_blocks_bit_set(cx, mth);
	else_dom_frontier.or(BlockNode::get_dom_frontier(cx, else_block).expect("NPE: elseBlock.getDomFrontier()"));
	else_dom_frontier.set_int(BlockNode::get_pos(cx, else_block));

	let mut intersection: BitSet = new_blocks_bit_set(cx, mth);
	intersection.or(&then_dom_frontier);
	intersection.and(&else_dom_frontier);

	let exit_block: BlockId = MethodNode::get_exit_block(cx, mth).expect("NPE: mth.getExitBlock()");
	intersection.clear_int(BlockNode::get_pos(cx, exit_block));
	let one_block: Option<BlockId> = bit_set_to_one_block(cx, mth, Some(&intersection));

	// Attempt one: there's a unique block in the intersection of dom frontiers, and no path from
	// then->else or else->then
	if one_block.is_some() {
		return one_block;
	}

	let mut union: BitSet = new_blocks_bit_set(cx, mth);
	union.or(BlockNode::get_dom_frontier(cx, then_block).expect("NPE: thenBlock.getDomFrontier()"));
	union.or(BlockNode::get_dom_frontier(cx, else_block).expect("NPE: elseBlock.getDomFrontier()"));
	let exit_block: BlockId = MethodNode::get_exit_block(cx, mth).expect("NPE: mth.getExitBlock()");
	union.clear_int(BlockNode::get_pos(cx, exit_block));

	// Attempt two: look for a suitable block in the union.
	let mut candidates: BitSet = new_blocks_bit_set(cx, mth);
	let union_blocks = bit_set_to_blocks(cx, mth, Some(&union));
	// Not Java (PORTING.md 29 H1): the `isPathExists(thenBlock, pred)` /
	// `isPathExists(elseBlock, pred)` queries of the loop below are answered from one clean
	// reachability set per branch, built here only when some candidate will query (>1 pred).
	// The loop reads `cx` only, so the CFG is the same for every query.
	let reach = if union_blocks.iter().any(|&c| BlockNode::get_predecessors(cx, c).len() >= 2) {
		Some((CleanReach::new(cx, then_block), CleanReach::new(cx, else_block)))
	} else {
		None
	};
	for &candidate in union_blocks.iter() {
		if is_candidate_for_out_block(cx, mth, then_block, else_block, candidate, reach.as_ref()) {
			candidates.set_int(BlockNode::get_pos(cx, candidate));
		}
	}

	let candidate_blocks = bit_set_to_blocks(cx, mth, Some(&candidates));
	let bottom: Option<BlockId> = get_bottom_block_list_boolean(cx, &candidate_blocks, true);
	if bottom.is_some() {
		return bottom;
	}

	// Attempt three: fallback to path cross again
	get_path_cross_method_node_block_node_block_node(cx, mth, Some(then_block), Some(else_block))
}

/// Java `static boolean isCandidateForOutBlock(MethodNode mth, BlockNode thenBlock, BlockNode elseBlock, BlockNode candidate)`.
pub(crate) fn is_candidate_for_out_block(
	cx: &Ctx<'_>,
	mth: MethodId,
	then_block: BlockId,
	else_block: BlockId,
	candidate: BlockId,
	// Not Java (PORTING.md 29 H1): reachability of (thenBlock, elseBlock), `None` for the plain
	// `isPathExists` calls.
	reach: Option<&(CleanReach<'_>, CleanReach<'_>)>,
) -> bool {
	// a candidate block requires:
	// - >1 predecessor
	// - each predecessor has a clean path from elseBlock or thenBlock, and there exist predecessors
	// covering both cases
	// - inside the union of the two dom frontiers

	if BlockNode::get_predecessors(cx, candidate).len() < 2 {
		return false; // block has only one pred, and so can't be the outblock
	}

	let mut coverage_then_preds: BitSet = new_blocks_bit_set(cx, mth);
	let mut coverage_else_preds: BitSet = new_blocks_bit_set(cx, mth);

	if candidate == else_block {
		coverage_else_preds.set_int(BlockNode::get_pos(cx, candidate));
	}
	if candidate == then_block {
		coverage_then_preds.set_int(BlockNode::get_pos(cx, candidate));
	}

	let preds: Vec<BlockId> = BlockNode::get_predecessors(cx, candidate).to_vec();
	let path_exists = |cx: &Ctx<'_>, branch: Option<&CleanReach<'_>>, start: BlockId, end: BlockId| match branch {
		Some(r) => r.is_path_exists(cx, end),
		None => is_path_exists_block_node_block_node(cx, start, end),
	};
	for pred in preds {
		if path_exists(cx, reach.map(|r| &r.0), then_block, pred) {
			coverage_then_preds.set_int(BlockNode::get_pos(cx, pred));
		}

		if path_exists(cx, reach.map(|r| &r.1), else_block, pred) {
			coverage_else_preds.set_int(BlockNode::get_pos(cx, pred));
		}
	}
	if coverage_else_preds.cardinality() == 0 || coverage_then_preds.cardinality() == 0 {
		return false; // block has no path to both the then and else blocks
	}

	let coverage_else_pred: Option<BlockId> = bit_set_to_one_block(cx, mth, Some(&coverage_else_preds));
	let coverage_then_pred: Option<BlockId> = bit_set_to_one_block(cx, mth, Some(&coverage_then_preds));
	if coverage_else_pred.is_some() && coverage_else_pred == coverage_then_pred {
		return false; // the only paths from else and then go through the same block
	}

	true
}

/// Java `private static boolean isBadBranchBlock(IfInfo info, BlockNode block)`.
fn is_bad_branch_block(cx: &Ctx<'_>, info: &IfInfo, block: BlockId) -> bool {
	// check if block at end of loop edge
	if cx.body().blocks[block].attr_node.contains_a_flag(AFlag::LOOP_START) && BlockNode::get_predecessors(cx, block).len() == 1 {
		let pred: BlockId = BlockNode::get_predecessors(cx, block)[0];
		if cx.body().blocks[pred].attr_node.contains_a_flag(AFlag::LOOP_END) {
			// Java `getAll(AType.LOOP)`: empty list when the attribute is absent.
			let start_loops: Vec<LoopId> = match cx.body().blocks[block].attr_node.get_all::<LoopId>(&a_type::LOOP) {
				Some(attr) => attr.get_ref().get_list().iter().copied().collect(),
				None => Vec::new(),
			};
			let end_loops: Vec<LoopId> = match cx.body().blocks[pred].attr_node.get_all::<LoopId>(&a_type::LOOP) {
				Some(attr) => attr.get_ref().get_list().iter().copied().collect(),
				None => Vec::new(),
			};
			// search for same loop
			for &start_loop in start_loops.iter() {
				for &end_loop in end_loops.iter() {
					if start_loop == end_loop {
						return true;
					}
				}
			}
		}
	}
	// if branch block itself is outblock
	if let Some(out_block) = info.get_out_block() {
		return block == out_block;
	}
	!all_paths_from_if(cx, block, info)
}

/// Java `private static boolean allPathsFromIf(BlockNode block, IfInfo info)`.
fn all_paths_from_if(cx: &Ctx<'_>, block: BlockId, info: &IfInfo) -> bool {
	let preds: Vec<BlockId> = BlockNode::get_predecessors(cx, block).to_vec();
	let if_blocks: &BlockSet = info.get_merged_blocks();
	for pred in preds {
		if cx.body().blocks[pred].attr_node.contains_a_flag(AFlag::LOOP_END) {
			// ignore loop back edge
			continue;
		}
		let top: BlockId = block_utils::skip_synthetic_predecessor(cx, pred);
		if !if_blocks.contains(cx, top) {
			return false;
		}
	}
	true
}

/// Java `static IfInfo mergeNestedIfNodes(IfInfo currentIf)`.
///
/// Takes `currentIf` by value (IfInfo is moved, never cloned). `Ok(x)` is Java's non-null
/// `return x` (`return currentIf;` → `Ok(current_if)`, the same object); `Err(current_if)` is
/// Java's `return null`, handing the caller back its own (possibly mutated) `currentIf`.
pub(crate) fn merge_nested_if_nodes(cx: &mut Ctx<'_>, current_if: IfInfo) -> Result<IfInfo, IfInfo> {
	let mut current_if: IfInfo = current_if;
	let cur_then: Option<BlockId> = current_if.get_then_block();
	let cur_else: Option<BlockId> = current_if.get_else_block();
	if cur_then == cur_else {
		return Err(current_if);
	}
	if block_utils::is_follow_back_edge(cx, cur_then) || block_utils::is_follow_back_edge(cx, cur_else) {
		return Err(current_if);
	}
	let follow_then_branch: bool;
	let next_if: Option<IfInfo> = get_next_if(cx, &current_if, cur_then);
	let mut next_if: IfInfo = if let Some(next_if) = next_if {
		follow_then_branch = true;
		next_if
	} else {
		let next_if: Option<IfInfo> = get_next_if(cx, &current_if, cur_else);
		if let Some(next_if) = next_if {
			follow_then_branch = false;
			next_if
		} else {
			return Err(current_if);
		}
	};

	let assign_inline_needed: bool = !next_if.get_force_inline_insns().is_empty();
	if assign_inline_needed {
		let merged_blocks = current_if.get_merged_blocks().to_list(cx);
		for &merged_block in merged_blocks.iter() {
			if cx.body().blocks[merged_block].attr_node.contains_a_flag(AFlag::LOOP_START) {
				// don't inline assigns into loop condition
				return Ok(current_if);
			}
		}
	}

	if is_inversion_needed(cx, &current_if, &next_if) {
		// invert current node for match pattern
		next_if = if_info::invert(cx, next_if);
	}
	let then_path_same: bool = is_equal_paths(cx, cur_then, next_if.get_then_block());
	let else_path_same: bool = is_equal_paths(cx, cur_else, next_if.get_else_block());
	if !then_path_same && !else_path_same {
		// complex condition, run additional checks
		if check_condition_branches(cx, cur_then, cur_else) || check_condition_branches(cx, cur_else, cur_then) {
			return Err(current_if);
		}
		let other_branch_block: Option<BlockId> = if follow_then_branch { cur_else } else { cur_then };
		let other_branch_block: BlockId =
			block_utils::follow_empty_path_block_node(cx, other_branch_block.expect("NPE: followEmptyPath(null)"));
		let first_if_block: BlockId = next_if.get_first_if_block(cx);
		if !is_path_exists_block_node_block_node(cx, first_if_block, other_branch_block) {
			return match check_for_ternary_in_condition(cx, &current_if) {
				Some(ternary_if) => Ok(ternary_if),
				None => Err(current_if),
			};
		}

		// this is nested conditions with different mode (i.e (a && b) || c),
		// search next condition for merge, get null if failed
		match merge_nested_if_nodes(cx, next_if) {
			Ok(tmp_if) => {
				next_if = tmp_if;
				if is_inversion_needed(cx, &current_if, &next_if) {
					next_if = if_info::invert(cx, next_if);
				}
				if !can_merge(cx, &current_if, &next_if, follow_then_branch) {
					return Ok(current_if);
				}
			}
			Err(_) => {
				return Ok(current_if);
			}
		}
	} else {
		if assign_inline_needed {
			let same_outs: bool = (then_path_same && !follow_then_branch) || (else_path_same && follow_then_branch);
			if !same_outs {
				// don't inline assigns inside simple condition
				current_if.reset_force_inline_insns();
				return Ok(current_if);
			}
		}
	}

	let result: IfInfo = merge_if_info(cx, &mut current_if, &next_if, follow_then_branch);
	// search next nested if block
	Ok(search_nested_if(cx, result))
}

/// Java `private static IfInfo checkForTernaryInCondition(IfInfo currentIf)`.
fn check_for_ternary_in_condition(cx: &mut Ctx<'_>, current_if: &IfInfo) -> Option<IfInfo> {
	let next_then: Option<IfInfo> = get_next_if(cx, current_if, current_if.get_then_block());
	let next_else: Option<IfInfo> = get_next_if(cx, current_if, current_if.get_else_block());
	let (Some(next_then), Some(next_else)) = (next_then, next_else) else {
		return None;
	};
	let dom_frontiers_equal: bool = {
		let then_first: BlockId = next_then.get_first_if_block(cx);
		let else_first: BlockId = next_else.get_first_if_block(cx);
		let then_df: &BitSet = BlockNode::get_dom_frontier(cx, then_first).expect("NPE: getDomFrontier().equals()");
		// BitSet.equals(null) is false
		match BlockNode::get_dom_frontier(cx, else_first) {
			Some(else_df) => then_df == else_df,
			None => false,
		}
	};
	if !dom_frontiers_equal {
		return None;
	}
	let next_then: IfInfo = search_nested_if(cx, next_then);
	let mut next_else: IfInfo = search_nested_if(cx, next_else);
	if next_then.get_then_block() == next_else.get_then_block() && next_then.get_else_block() == next_else.get_else_block() {
		return Some(merge_ternary_conditions(cx, current_if, &next_then, &next_else));
	}
	if next_then.get_then_block() == next_else.get_else_block() && next_then.get_else_block() == next_else.get_then_block() {
		next_else = if_info::invert(cx, next_else);
		return Some(merge_ternary_conditions(cx, current_if, &next_then, &next_else));
	}
	None
}

/// Java `private static IfInfo mergeTernaryConditions(IfInfo currentIf, IfInfo nextThen, IfInfo nextElse)`.
fn merge_ternary_conditions(cx: &mut Ctx<'_>, current_if: &IfInfo, next_then: &IfInfo, next_else: &IfInfo) -> IfInfo {
	let new_condition: CondId =
		if_condition::ternary(cx, current_if.get_condition(), next_then.get_condition(), next_else.get_condition());
	// nextThen comes from makeIfInfo/mergeIfInfo, whose then/else are non-null (rule 14a).
	let mut result: IfInfo = IfInfo::new_method_node_if_condition_block_node_block_node(
		cx,
		current_if.get_mth(),
		new_condition,
		next_then.get_then_block().expect("NPE: IfRegionMaker.java:505: nextThen.getThenBlock()"),
		next_then.get_else_block().expect("NPE: IfRegionMaker.java:505: nextThen.getElseBlock()"),
	);
	result.merge(&[current_if, next_then, next_else]);
	confirm_merge(cx, &mut result);
	result
}

/// Java `private static boolean isInversionNeeded(IfInfo currentIf, IfInfo nextIf)`.
fn is_inversion_needed(cx: &Ctx<'_>, current_if: &IfInfo, next_if: &IfInfo) -> bool {
	is_equal_paths(cx, current_if.get_else_block(), next_if.get_then_block())
		|| is_equal_paths(cx, current_if.get_then_block(), next_if.get_else_block())
}

/// Java `private static boolean canMerge(IfInfo a, IfInfo b, boolean followThenBranch)`.
fn can_merge(cx: &Ctx<'_>, a: &IfInfo, b: &IfInfo, follow_then_branch: bool) -> bool {
	if follow_then_branch {
		is_equal_paths(cx, a.get_else_block(), b.get_else_block())
	} else {
		is_equal_paths(cx, a.get_then_block(), b.get_then_block())
	}
}

/// Java `private static boolean checkConditionBranches(BlockNode from, BlockNode to)`.
fn check_condition_branches(cx: &Ctx<'_>, from: Option<BlockId>, to: Option<BlockId>) -> bool {
	let from: BlockId = from.expect("NPE: from.getCleanSuccessors()");
	let clean_successors: &[BlockId] = BlockNode::get_clean_successors(cx, from);
	// List.contains(to): BlockNode.equals; contains(null) is false
	clean_successors.len() == 1
		&& match to {
			Some(to) => clean_successors.iter().any(|&s| BlockNode::java_equals(cx, to, s)),
			None => false,
		}
}

/// Java `static IfInfo mergeIfInfo(IfInfo first, IfInfo second, boolean followThenBranch)`.
///
/// `first` is `&mut`: `getBranchBlock` adds to `first.getSkipBlocks()`.
pub(crate) fn merge_if_info(cx: &mut Ctx<'_>, first: &mut IfInfo, second: &IfInfo, follow_then_branch: bool) -> IfInfo {
	let mth: MethodId = first.get_mth();
	let then_block: Option<BlockId>;
	let else_block: Option<BlockId>;
	if follow_then_branch {
		then_block = second.get_then_block();
		let first_else: Option<BlockId> = first.get_else_block();
		else_block = get_branch_block(cx, first_else, second.get_else_block(), first.get_skip_blocks_mut(), mth);
	} else {
		let first_then: Option<BlockId> = first.get_then_block();
		then_block = get_branch_block(cx, first_then, second.get_then_block(), first.get_skip_blocks_mut(), mth);
		else_block = second.get_else_block();
	}
	let merge_operation: Mode = if follow_then_branch { Mode::AND } else { Mode::OR };
	let condition: CondId = if_condition::merge(cx, merge_operation, first.get_condition(), second.get_condition());
	// both branches come from non-null makeIfInfo then/else or a getBranchBlock result (rule 14a).
	let mut result: IfInfo = IfInfo::new_method_node_if_condition_block_node_block_node(
		cx,
		mth,
		condition,
		then_block.expect("NPE: IfRegionMaker.java:542: thenBlock"),
		else_block.expect("NPE: IfRegionMaker.java:542: elseBlock"),
	);
	result.merge(&[&*first, second]);
	result
}

/// Java `private static BlockNode getBranchBlock(BlockNode first, BlockNode second, Set<BlockNode> skipBlocks, MethodNode mth)`.
fn get_branch_block(
	cx: &mut Ctx<'_>,
	first: Option<BlockId>,
	second: Option<BlockId>,
	skip_blocks: &mut HashSet<BlockId>,
	mth: MethodId,
) -> Option<BlockId> {
	if first == second {
		return second;
	}
	let first_b: BlockId = first.expect("NPE: first.isReturnBlock()");
	let second_b: BlockId = second.expect("NPE: second.isReturnBlock()");
	if is_equal_return_blocks(cx, first_b, second_b) {
		skip_blocks.add(first_b);
		return second;
	}
	if block_utils::is_duplicate_block_path(cx, first_b, second_b) {
		cx.body_mut().blocks[first_b].attr_node.add_a_flag(AFlag::REMOVE);
		skip_blocks.add(first_b);
		return second;
	}
	let cross: Option<BlockId> = get_path_cross_method_node_block_node_block_node(cx, mth, first, second);
	if let Some(cross) = cross {
		block_utils::visit_blocks_on_path(cx, mth, first_b, cross, |_, b| {
			skip_blocks.add(b);
		});
		block_utils::visit_blocks_on_path(cx, mth, second_b, cross, |_, b| {
			skip_blocks.add(b);
		});
		skip_blocks.remove(&cross);
		return Some(cross);
	}
	let first_skip: BlockId = block_utils::follow_empty_path_block_node(cx, first_b);
	let second_skip: BlockId = block_utils::follow_empty_path_block_node(cx, second_b);
	if BlockNode::java_equals(cx, first_skip, second_skip) || is_equal_return_blocks(cx, first_skip, second_skip) {
		skip_blocks.add(first_b);
		skip_blocks.add(second_b);
		block_utils::visit_blocks_on_empty_path_block_node_consumer(cx, first_b, |_, b| {
			skip_blocks.add(b);
		});
		block_utils::visit_blocks_on_empty_path_block_node_consumer(cx, second_b, |_, b| {
			skip_blocks.add(b);
		});
		return Some(second_skip);
	}
	jthrow!(JADX_RUNTIME_EXCEPTION, "Unexpected merge pattern")
}

/// Java `static void confirmMerge(IfInfo info)`.
pub(crate) fn confirm_merge(cx: &mut Ctx<'_>, info: &mut IfInfo) {
	if info.get_merged_blocks().size() > 1 {
		let merged_blocks = info.get_merged_blocks().to_list(cx);
		for &block in merged_blocks.iter() {
			if block != info.get_first_if_block(cx) {
				cx.body_mut().blocks[block].attr_node.add_a_flag(AFlag::ADDED_TO_REGION);
			}
		}
	}
	if !info.get_skip_blocks().is_empty() {
		let skip_blocks: Vec<BlockId> = info.get_skip_blocks().iter().copied().collect();
		for block in skip_blocks {
			cx.body_mut().blocks[block].attr_node.add_a_flag(AFlag::ADDED_TO_REGION);
		}
		info.get_skip_blocks_mut().clear();
	}
	let force_inline_insns: Vec<InsnId> = info.get_force_inline_insns().to_vec();
	for force_inline_insn in force_inline_insns {
		cx.body_mut().insns[force_inline_insn].line_attr_node.attr_node.add_a_flag(AFlag::FORCE_ASSIGN_INLINE);
	}
}

/// Java `private static IfInfo getNextIf(IfInfo info, BlockNode block)`.
fn get_next_if(cx: &mut Ctx<'_>, info: &IfInfo, block: Option<BlockId>) -> Option<IfInfo> {
	if !can_select_next(cx, info, block) {
		return None;
	}
	get_next_if_node_info(cx, info, block)
}

/// Java `private static boolean canSelectNext(IfInfo info, BlockNode block)`.
fn can_select_next(cx: &Ctx<'_>, info: &IfInfo, block: Option<BlockId>) -> bool {
	let block: BlockId = block.expect("NPE: block.getPredecessors()");
	if BlockNode::get_predecessors(cx, block).len() == 1 {
		return true;
	}
	info.get_merged_blocks().contains_all(cx, BlockNode::get_predecessors(cx, block))
}

/// Java `private static IfInfo getNextIfNodeInfo(IfInfo info, BlockNode block)`.
fn get_next_if_node_info(cx: &mut Ctx<'_>, info: &IfInfo, block: Option<BlockId>) -> Option<IfInfo> {
	let Some(block) = block else {
		return None;
	};
	if cx.body().blocks[block].attr_node.contains_i_jadx_attr_type(&a_type::LOOP)
		|| cx.body().blocks[block].attr_node.contains_a_flag(AFlag::ADDED_TO_REGION)
	{
		return None;
	}
	let last_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(block)));
	if let Some(last_insn) = last_insn {
		if InsnNode::get_type(cx, last_insn) == InsnType::IF {
			return make_if_info(cx, info.get_mth(), block);
		}
	}
	let next: Option<BlockId> = get_next_block_in_if_successor_chain(cx, block);
	let Some(next) = next else {
		return None;
	};
	if BlockNode::get_predecessors(cx, next).len() != 1 || cx.body().blocks[next].attr_node.contains_a_flag(AFlag::ADDED_TO_REGION) {
		return None;
	}
	let mut force_inline_insns: Vec<InsnId> = Vec::new();
	if !check_insns_inline(cx, block, next, &mut force_inline_insns) {
		return None;
	}
	let next_info: Option<IfInfo> = make_if_info(cx, info.get_mth(), next);
	let Some(mut next_info) = next_info else {
		return get_next_if_node_info(cx, info, Some(next));
	};
	next_info.add_insns_for_forced_inline(&force_inline_insns);
	Some(next_info)
}

/// Allow singular successor to block or 2 successors where one is a EXC_BOTTOM_SPLITTER
///
/// Java `private static @Nullable BlockNode getNextBlockInIfSuccessorChain(BlockNode block)`.
fn get_next_block_in_if_successor_chain(cx: &Ctx<'_>, block: BlockId) -> Option<BlockId> {
	// skip this block and search in successors chain
	let successors: &[BlockId] = BlockNode::get_successors(cx, block);
	if successors.len() > 2 || successors.is_empty() {
		return None;
	}
	// We might have the next IF and a EXC_BOTTOM_SPLITTER block to delimit a try region
	let first: BlockId = successors[0];
	if successors.len() == 1 {
		return Some(first);
	}
	let second: BlockId = successors[1];
	let first_is_handler_path: bool = cx.body().blocks[first].attr_node.contains_a_flag(AFlag::EXC_BOTTOM_SPLITTER);
	let second_is_handler_path: bool = cx.body().blocks[second].attr_node.contains_a_flag(AFlag::EXC_BOTTOM_SPLITTER);
	if !first_is_handler_path && !second_is_handler_path {
		// unknown case
		return None;
	}
	if first_is_handler_path && second_is_handler_path {
		// unknown case
		return None;
	}
	let candidate: BlockId = if first_is_handler_path { second } else { first };

	// Continue to recurse through blocks as long as none of them have any instructions
	if BlockNode::get_instructions(cx, candidate).is_empty() {
		return get_next_block_in_if_successor_chain(cx, candidate);
	}

	Some(candidate)
}

/// Check that all instructions can be inlined
///
/// Java `private static boolean checkInsnsInline(BlockNode block, BlockNode next, List<InsnNode> forceInlineInsns)`.
fn check_insns_inline(cx: &Ctx<'_>, block: BlockId, next: BlockId, force_inline_insns: &mut Vec<InsnId>) -> bool {
	let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
	if insns.is_empty() {
		return true;
	}
	let mut pass: bool = true;
	for insn in insns {
		let res = InsnNode::get_result(cx, insn);
		let Some(res) = res else {
			return false;
		};
		let s_var = RegisterArg::get_s_var(cx, res).expect("NPE: res.getSVar().getUseList()");
		let use_list = SSAVar::get_use_list(cx, s_var);
		let use_count: i32 = use_list.len() as i32;
		if use_count == 0 {
			// TODO?
			return false;
		}
		let arg = use_list[0];
		let use_place: Option<InsnId> = InsnArg::get_parent_insn(cx, arg);
		// JAVA: blockContains(block, null) compares with == and is false for every insn
		let in_block: bool = match use_place {
			Some(use_place) => block_utils::block_contains(cx, block, use_place),
			None => false,
		};
		let in_next: bool = match use_place {
			Some(use_place) => block_utils::block_contains(cx, next, use_place),
			None => false,
		};
		if !in_block && !in_next {
			return false;
		}
		if use_count > 1 {
			force_inline_insns.push(insn);
		} else {
			// allow only forced assign inline
			pass = false;
		}
	}
	pass
}
