// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/maker/SwitchRegionMaker.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::loop_info::LoopInfo;
use crate::core::dex::attributes::nodes::region_ref_attr::RegionRefAttr;
use crate::core::dex::instructions::args::arg_type;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::switch_insn::{SwitchInsn, SwitchKey};
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::i_region;
use crate::core::dex::nodes::insn_container::InsnContainer;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::regions::region::Region;
use crate::core::dex::regions::switch_region::SwitchRegion;
use crate::core::dex::visitors::regions::abstract_region_visitor::AbstractRegionVisitor;
use crate::core::dex::visitors::regions::depth_region_traversal;
use crate::core::dex::visitors::regions::i_region_visitor::IRegionVisitor;
use crate::core::dex::visitors::regions::maker::region_maker::RegionMaker;
use crate::core::utils::block_utils;
use crate::core::utils::blocks::block_set::BlockSet;
use crate::core::utils::list_utils;
use crate::core::utils::region_utils;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, InsnContainerId, InsnId, LoopId, MethodId, RegionId, Shared};
// JAVA: java.util.BitSet — needs crate::java::util::BitSet (not yet in the shared core; same
// assumption as block_utils.rs / empty_bit_set.rs).
use crate::java::util::{BitSet, LinkedHashMap};
use crate::java::exceptions::{throw, UNSUPPORTED_OPERATION_EXCEPTION};
use crate::java::{JList, JStr, JStrBuilder, JavaThrowable};

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(SwitchRegionMaker.class);
// (logging goes through `tracing`).

/// Java `public final class SwitchRegionMaker`.
///
/// OWNERSHIP.tsv: `mth: MethodId` (root), `regionMaker: RegionMaker` (value, borrowed). The
/// `RegionMaker` creates this object (`new SwitchRegionMaker(mth, this)`) and shares itself with
/// it, so it is held as a mutable borrow for the lifetime of this object (same shape as
/// `SynchronizedRegionMaker`).
pub struct SwitchRegionMaker<'a> {
	mth: MethodId,
	region_maker: &'a mut RegionMaker,
}

impl<'a> SwitchRegionMaker<'a> {
	/// Java `SwitchRegionMaker(MethodNode mth, RegionMaker regionMaker)` (package-private).
	pub(crate) fn new(mth: MethodId, region_maker: &'a mut RegionMaker) -> SwitchRegionMaker<'a> {
		SwitchRegionMaker { mth, region_maker }
	}

	/// Java `BlockNode process(IRegion currentRegion, BlockNode block, SwitchInsn insn, RegionStack stack)`.
	///
	/// The Java `stack` parameter is always `regionMaker.stack` (the only call site,
	/// `RegionMaker.traverse`, passes its own field), so it is not a separate parameter here: it is
	/// re-fetched from the region maker at each use (`get_stack_mut()`), which is the same object.
	pub(crate) fn process(&mut self, cx: &mut Ctx<'_>, current_region: RegionId, block: BlockId, insn: InsnId) -> Option<BlockId> {
		// map case blocks to keys
		let len: i32 = SwitchInsn::get_targets(cx, insn).len() as i32;
		let mut blocks_map: LinkedHashMap<BlockId, Vec<SwitchKey>> = LinkedHashMap::with_capacity(len as usize);
		let target_blocks_arr: Vec<BlockId> =
			SwitchInsn::get_target_blocks(cx, insn).expect("NPE: insn.getTargetBlocks()").to_vec();
		for i in 0..len {
			let key: SwitchKey = SwitchInsn::get_key(cx, insn, i);
			let keys: &mut Vec<SwitchKey> = blocks_map.entry(target_blocks_arr[i as usize]).or_insert_with(|| Vec::with_capacity(2));
			keys.push(key);
		}
		let def_case: Option<BlockId> = SwitchInsn::get_def_target_block(cx, insn);
		if let Some(def_case) = def_case {
			let keys: &mut Vec<SwitchKey> = blocks_map.entry(def_case).or_insert_with(|| Vec::with_capacity(1));
			keys.push(SwitchKey::Default);
		}

		let sw: RegionId = SwitchRegion::new(cx, current_region, block);
		cx.body_mut().insns[insn].add_attr_i_jadx_attribute(Shared::new(RegionRefAttr::new(sw)).upcast(|a| a as _));
		i_region::get_sub_blocks_mut(cx, current_region).add(Container::AbstractRegion(sw));
		self.region_maker.get_stack_mut().push(sw);

		let out: Option<BlockId> = self.calc_switch_out(cx, block, insn);
		self.region_maker.get_stack_mut().add_exit(out);

		{
			jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.SwitchRegionMaker", "process", "SwitchRegionMaker.java", 75; "addCases");
			self.add_cases(cx, sw, out, blocks_map);
		}
		self.remove_empty_cases(cx, insn, sw, def_case, out);

		self.region_maker.get_stack_mut().pop();
		out
	}

	/// Java `private void addCases(SwitchRegion sw, @Nullable BlockNode out, RegionStack stack,
	/// Map<BlockNode, List<Object>> blocksMap)`.
	fn add_cases(
		&mut self,
		cx: &mut Ctx<'_>,
		sw: RegionId,
		out: Option<BlockId>,
		mut blocks_map: LinkedHashMap<BlockId, Vec<SwitchKey>>,
	) {
		// Values may be Java null (`getOneIntersectionBlock` is @Nullable), so `Option`.
		let mut fall_through_cases: LinkedHashMap<BlockId, Option<BlockId>> = LinkedHashMap::new();
		if let Some(out) = out {
			// detect fallthrough cases
			let keys: Vec<BlockId> = blocks_map.keys().copied().collect();
			let mut case_blocks: BitSet = block_utils::blocks_to_bit_set(cx, self.mth, &keys);
			case_blocks.clear_int(BlockNode::get_pos(cx, out));
			let header: BlockId = SwitchRegion::get_header(cx, sw);
			let successors: Vec<BlockId> = BlockNode::get_successors(cx, header).to_vec();
			for &successor in successors.iter() {
				let df: BitSet = BlockNode::get_dom_frontier(cx, successor).expect("NPE: successor.getDomFrontier()").clone();
				if df.intersects(&case_blocks) {
					let fall_through_block: Option<BlockId> = self.get_one_intersection_block(cx, out, &case_blocks, &df);
					fall_through_cases.insert(successor, fall_through_block);
				}
			}
			// check fallthrough cases order
			if !fall_through_cases.is_empty() && self.is_bad_cases_order(cx, &blocks_map, &fall_through_cases) {
				let new_blocks_map: LinkedHashMap<BlockId, Vec<SwitchKey>> =
					self.re_order_switch_cases(cx, &blocks_map, &fall_through_cases);
				if self.is_bad_cases_order(cx, &new_blocks_map, &fall_through_cases) {
					MethodNode::add_warn_comment_string(
						&mut *cx.root,
						self.mth,
						JStr::from("Can't fix incorrect switch cases order, some code will duplicate"),
					);
					fall_through_cases.clear();
				} else {
					blocks_map = new_blocks_map;
				}
			}
		}
		for (case_block, keys_list) in blocks_map.into_iter() {
			let case_region: RegionId;
			if self.region_maker.get_stack_mut().contains_exit(case_block) {
				let parent: RegionId = self.region_maker.get_stack_mut().peek_region().expect("NPE: stack.peekRegion()");
				case_region = Region::new(cx, parent);
			} else {
				let next: Option<BlockId> = fall_through_cases.get(&case_block).copied().flatten();
				self.region_maker.get_stack_mut().add_exit(next);
				case_region = {
					jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.SwitchRegionMaker", "addCases", "SwitchRegionMaker.java", 127; "makeRegion");
					self.region_maker.make_region(cx, case_block)
				};
				self.region_maker.get_stack_mut().remove_exit(next);
				if let Some(next) = next {
					cx.body_mut().blocks[next].add_a_flag(AFlag::FALL_THROUGH);
					cx.body_mut().regions[case_region].add_a_flag(AFlag::FALL_THROUGH);
				}
			}
			SwitchRegion::add_case(cx, sw, keys_list, Container::AbstractRegion(case_region));
		}
	}

	/// Java `@Nullable private BlockNode getOneIntersectionBlock(BlockNode out, BitSet caseBlocks,
	/// BitSet fallThroughSet)`.
	fn get_one_intersection_block(&self, cx: &Ctx<'_>, out: BlockId, case_blocks: &BitSet, fall_through_set: &BitSet) -> Option<BlockId> {
		let mut case_exits: BitSet = block_utils::copy_blocks_bit_set(cx, self.mth, fall_through_set);
		case_exits.clear_int(BlockNode::get_pos(cx, out));
		case_exits.and(case_blocks);
		block_utils::bit_set_to_one_block(cx, self.mth, Some(&case_exits))
	}

	/// Java `private @Nullable BlockNode calcSwitchOut(BlockNode block, SwitchInsn insn, RegionStack stack)`.
	fn calc_switch_out(&mut self, cx: &mut Ctx<'_>, block: BlockId, insn: InsnId) -> Option<BlockId> {
		// union of case blocks dominance frontier
		// works if no fallthrough cases and no returns inside switch
		let mut outs: BitSet = block_utils::new_blocks_bit_set(cx, self.mth);
		let clean_successors: Vec<BlockId> = BlockNode::get_clean_successors(cx, block).to_vec();
		for &s in clean_successors.iter() {
			if cx.body().blocks[s].contains_a_flag(AFlag::LOOP_END) {
				// loop end dom frontier is loop start, ignore it
				continue;
			}
			outs.or(BlockNode::get_dom_frontier(cx, s).expect("NPE: s.getDomFrontier()"));
		}
		outs.clear_int(BlockNode::get_id(cx, block));
		let exit_block: BlockId = MethodNode::get_exit_block(cx, self.mth).expect("NPE: mth.getExitBlock()");
		outs.clear_int(BlockNode::get_id(cx, exit_block));

		let mut out: Option<BlockId> = None;
		if outs.cardinality() == 1 {
			// single exit
			out = block_utils::bit_set_to_one_block(cx, self.mth, Some(&outs));
		} else {
			// several switch exits
			// possible 'return', 'continue' or fallthrough in one of the cases
			let lp: Option<LoopId> = MethodNode::get_loop_for_block(cx, self.mth, block);
			if let Some(lp) = lp {
				let loop_start: BlockId = LoopInfo::get_start(cx, lp);
				outs.and_not(BlockNode::get_post_doms(cx, loop_start));
				let loop_end_for_doms: BlockId = LoopInfo::get_end(cx, lp);
				outs.and_not(BlockNode::get_post_doms(cx, loop_end_for_doms));
				let loop_end: BlockId = LoopInfo::get_end(cx, lp);
				if outs.cardinality() == 2 && outs.get_int(BlockNode::get_id(cx, loop_end)) {
					// insert 'continue' for cases lead to loop end
					// expect only 2 exits: loop end and switch out
					let mut out_list: JList<BlockId> = block_utils::bit_set_to_blocks(cx, self.mth, Some(&outs));
					// Java `outList.remove(loopEnd)`: List.remove(Object) by BlockNode.equals.
					out_list.remove_first(|&b| BlockNode::java_equals(cx, loop_end, b));
					let possible_out: Option<BlockId> = utils::get_one_list(Some(&out_list[..])).copied();
					if let Some(possible_out) = possible_out {
						if self.insert_continue_in_switch(cx, block, possible_out, loop_end) {
							outs.clear_int(BlockNode::get_id(cx, loop_end));
							out = Some(possible_out);
						}
					}
				}
				if outs.is_empty() {
					// all exits inside switch, keep inside to exit from loop
					return MethodNode::get_exit_block(cx, self.mth);
				}
			}
			if out.is_none() {
				let im_post_dom: Option<BlockId> = BlockNode::get_i_post_dom(cx, block);
				let im_post_dom_id: i32 = BlockNode::get_id(cx, im_post_dom.expect("NPE: block.getIPostDom()"));
				if outs.get_int(im_post_dom_id) {
					out = im_post_dom;
				} else {
					outs.and_not(BlockNode::get_post_doms(cx, block));
					out = block_utils::bit_set_to_one_block(cx, self.mth, Some(&outs));
				}
			}
		}
		if let Some(o) = out {
			if MethodNode::is_pre_exit_block(cx, self.mth, o) {
				// include 'return' or 'throw' in case blocks
				out = MethodNode::get_exit_block(cx, self.mth);
			}
		}
		let im_post_dom: Option<BlockId> = BlockNode::get_i_post_dom(cx, block);
		if out.is_none() && im_post_dom == MethodNode::get_exit_block(cx, self.mth) {
			// all exits inside switch
			// check if all returns are equals and should be treated as single out block
			return Some(self.all_same_returns(cx));
		}
		// Java `block.getCleanSuccessors().contains(imPostDom)`: List.contains by BlockNode.equals;
		// `contains(null)` is false, so a null imPostDom short-circuits before the NPE in the third operand.
		if im_post_dom == SwitchInsn::get_def_target_block(cx, insn)
			&& im_post_dom.is_some_and(|ipd| {
				BlockNode::get_clean_successors(cx, block).iter().any(|&s| BlockNode::java_equals(cx, ipd, s))
			}) && BlockNode::get_dom_frontier(cx, block)
			.expect("NPE: block.getDomFrontier()")
			.get_int(BlockNode::get_id(cx, im_post_dom.expect("NPE: imPostDom")))
		{
			// add exit to stop on empty 'default' block
			self.region_maker.get_stack_mut().add_exit(im_post_dom);
		}
		if out.is_none() {
			let mut msg = JStrBuilder::new();
			msg.append_str("Failed to find 'out' block for switch in ");
			msg.append(&BlockNode::to_jstring(cx, block));
			msg.append_str(". Please report as an issue.");
			MethodNode::add_warn_comment_string(&mut *cx.root, self.mth, msg.build());
			// fallback option; should work in most cases
			out = BlockNode::get_i_post_dom(cx, block);
		}
		if let Some(o) = out {
			if self.region_maker.is_processed(cx, o) {
				// 'out' block already processed, prevent endless loop
				// in this case it might be that 'out' is the LOOP_START of a loop and occurs before 'block'
				// just try the immediate post dominator as a fallback
				let mut msg = JStrBuilder::new();
				msg.append_str("Switch 'out' block ");
				msg.append(&BlockNode::to_jstring(cx, o));
				msg.append_str(" for ");
				msg.append(&BlockNode::to_jstring(cx, block));
				msg.append_str(" already processed. Defaulting to fallback option.");
				MethodNode::add_warn_comment_string(&mut *cx.root, self.mth, msg.build());
				out = BlockNode::get_i_post_dom(cx, block);
			}
		}
		out
	}

	/// Java `private BlockNode allSameReturns(RegionStack stack)`.
	fn all_same_returns(&mut self, cx: &mut Ctx<'_>) -> BlockId {
		let exit_block: BlockId = MethodNode::get_exit_block(cx, self.mth).expect("NPE: mth.getExitBlock()");
		let preds: Vec<BlockId> = BlockNode::get_predecessors(cx, exit_block).to_vec();
		let count: i32 = preds.len() as i32;
		if count == 1 {
			return preds[0];
		}
		if MethodNode::get_return_type(&*cx.root, self.mth).same(&arg_type::VOID) {
			for &pred in preds.iter() {
				let insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(pred)));
				match insn {
					Some(insn) if InsnNode::get_type(cx, insn) == InsnType::RETURN => {}
					_ => return exit_block,
				}
			}
		} else {
			let mut return_args: Vec<ArgId> = Vec::new();
			for &pred in preds.iter() {
				let insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(pred)));
				let insn: InsnId = match insn {
					Some(insn) if InsnNode::get_type(cx, insn) == InsnType::RETURN => insn,
					_ => return exit_block,
				};
				return_args.push(InsnNode::get_arg(cx, insn, 0));
			}
			let first_arg: ArgId = return_args[0];
			if InsnArg::is_register(cx, first_arg) {
				let reg: ArgId = first_arg;
				for i in 1..count {
					let arg: ArgId = return_args[i as usize];
					if !InsnArg::is_register(cx, arg) || !RegisterArg::same_code_var(cx, arg, reg) {
						return exit_block;
					}
				}
			} else {
				for i in 1..count {
					let arg: ArgId = return_args[i as usize];
					if !InsnArg::java_equals(cx, arg, first_arg) {
						return exit_block;
					}
				}
			}
		}
		// confirmed
		self.region_maker.get_stack_mut().add_exits(preds.iter().copied());
		// ignore other returns
		for i in 1..count {
			let block: BlockId = preds[i as usize];
			cx.body_mut().blocks[block].add_a_flag(AFlag::REMOVE);
			cx.body_mut().blocks[block].add_a_flag(AFlag::ADDED_TO_REGION);
		}
		preds[0]
	}

	/// Remove empty case blocks:
	/// 1. single 'default' case
	/// 2. filler cases if switch is 'packed' and 'default' case is empty
	///
	/// Java `private void removeEmptyCases(SwitchInsn insn, SwitchRegion sw, BlockNode defCase,
	/// BlockNode outBlock)`; both block parameters may be null (no default case / no out block).
	fn remove_empty_cases(&self, cx: &mut Ctx<'_>, insn: InsnId, sw: RegionId, def_case: Option<BlockId>, out_block: Option<BlockId>) {
		let default_case_is_empty: bool;
		if def_case.is_none() {
			default_case_is_empty = true;
		} else {
			let cxr: &Ctx<'_> = cx;
			default_case_is_empty = SwitchRegion::get_cases(cxr, sw).iter().any(|c| {
				c.get_keys().iter().any(|k| matches!(k, SwitchKey::Default)) && self.can_remove(cxr, c.get_container(), out_block)
			});
		}
		if default_case_is_empty {
			// Java `new ArrayList<>(sw.getCases())`: iterate a snapshot; `sw.getCases().remove(caseInfo)`
			// removes that same object (CaseInfo has identity equality) from the live list, whose
			// index is the snapshot index minus the number of cases removed so far.
			let cases: Vec<(Container, bool)> = SwitchRegion::get_cases(cx, sw)
				.iter()
				.map(|c| (c.get_container(), c.get_keys().iter().any(|k| matches!(k, SwitchKey::Default))))
				.collect();
			let mut removed: usize = 0;
			for (i, &(container, has_default_key)) in cases.iter().enumerate() {
				if self.can_remove(cx, container, out_block) {
					if has_default_key || SwitchInsn::is_packed(cx, insn) {
						// Remove case and mark all blocks as don't generate
						region_utils::add_to_all(cx, self.mth, container, AFlag::DONT_GENERATE);
						SwitchRegion::get_cases_mut(cx, sw).remove_at(i - removed);
						removed += 1;
					}
				}
			}
		}
	}

	/// Check container is empty and all paths through container are empty up until outBlock
	///
	/// Java `private boolean canRemove(IContainer container, BlockNode outBlock)`.
	fn can_remove(&self, cx: &Ctx<'_>, container: Container, out_block: Option<BlockId>) -> bool {
		if region_utils::is_empty(cx, Some(container)) {
			if let Container::BlockNode(block) = container {
				// Base case - empty path from block node to outBlock
				return Some(block_utils::follow_empty_path_block_node(cx, block)) == out_block;
			} else if let Container::AbstractRegion(region) = container {
				// Recursive case - every subBlock can be removed
				let sub_blocks: JList<Container> = i_region::get_sub_blocks(cx, region);
				for &sub_block in sub_blocks.iter() {
					if !self.can_remove(cx, sub_block, out_block) {
						return false;
					}
				}
				return true;
			}
			tracing::debug!("Unexpected container type in switch");
		}
		false
	}

	/// Java `private boolean isBadCasesOrder(Map<BlockNode, List<Object>> blocksMap,
	/// Map<BlockNode, BlockNode> fallThroughCases)`.
	fn is_bad_cases_order(
		&self,
		cx: &Ctx<'_>,
		blocks_map: &LinkedHashMap<BlockId, Vec<SwitchKey>>,
		fall_through_cases: &LinkedHashMap<BlockId, Option<BlockId>>,
	) -> bool {
		let mut next_case_block: Option<BlockId> = None;
		for &case_block in blocks_map.keys() {
			if let Some(next) = next_case_block {
				if !BlockNode::java_equals(cx, case_block, next) {
					return true;
				}
			}
			next_case_block = fall_through_cases.get(&case_block).copied().flatten();
		}
		next_case_block.is_some()
	}

	/// Java `private Map<BlockNode, List<Object>> reOrderSwitchCases(Map<BlockNode, List<Object>>
	/// blocksMap, Map<BlockNode, BlockNode> fallThroughCases)`.
	///
	/// Java puts the same `List<Object>` objects into the new map; nobody mutates them before
	/// `addCase` stores one of the two maps' lists, so cloning the key lists is equivalent.
	fn re_order_switch_cases(
		&self,
		cx: &Ctx<'_>,
		blocks_map: &LinkedHashMap<BlockId, Vec<SwitchKey>>,
		fall_through_cases: &LinkedHashMap<BlockId, Option<BlockId>>,
	) -> LinkedHashMap<BlockId, Vec<SwitchKey>> {
		let mut list: JList<BlockId> = JList::with_capacity(blocks_map.len());
		list.add_all(blocks_map.keys().copied());
		// JAVA: `list.sort(..)` is TimSort; this comparator is not a total order (most pairs
		// compare 0, not transitive), so the resulting order is algorithm-dependent.
		// `JList::sort_by` is a step-for-step TimSort port, so the order matches Java.
		list.sort_by(|&a, &b| {
			let next_a: Option<BlockId> = fall_through_cases.get(&a).copied().flatten();
			if let Some(next_a) = next_a {
				if BlockNode::java_equals(cx, b, next_a) {
					return std::cmp::Ordering::Less;
				}
			} else if let Some(next_b) = fall_through_cases.get(&b).copied().flatten() {
				// Java `a.equals(fallThroughCases.get(b))`: equals(null) is false.
				if BlockNode::java_equals(cx, a, next_b) {
					return std::cmp::Ordering::Greater;
				}
			}
			std::cmp::Ordering::Equal
		});

		let mut new_blocks_map: LinkedHashMap<BlockId, Vec<SwitchKey>> = LinkedHashMap::with_capacity(blocks_map.len());
		for &key in list.iter() {
			new_blocks_map.insert(key, blocks_map.get(&key).expect("NPE: blocksMap.get(key)").clone());
		}
		new_blocks_map
	}

	/// Java `private boolean insertContinueInSwitch(BlockNode switchBlock, BlockNode switchOut,
	/// BlockNode loopEnd)`.
	fn insert_continue_in_switch(&self, cx: &mut Ctx<'_>, switch_block: BlockId, switch_out: BlockId, loop_end: BlockId) -> bool {
		let mut inserted: bool = false;
		let clean_successors: Vec<BlockId> = BlockNode::get_clean_successors(cx, switch_block).to_vec();
		for &case_block in clean_successors.iter() {
			let loop_end_id: i32 = BlockNode::get_id(cx, loop_end);
			if BlockNode::get_dom_frontier(cx, case_block).expect("NPE: caseBlock.getDomFrontier()").get_int(loop_end_id)
				&& case_block != switch_out
			{
				// search predecessor of loop end on path from this successor
				// JAVA: `new HashSet<>(..)` is lookup-only here (never iterated), so a plain std set
				// keyed by block identity (BlockNode.equals is identity-equivalent per body) is exact.
				let mut list: std::collections::HashSet<BlockId> = std::collections::HashSet::new();
				for b in block_utils::collect_blocks_dominated_by(cx, self.mth, case_block, case_block).into_iter() {
					list.insert(b);
				}
				if list.contains(&switch_out) || BlockNode::get_predecessors(cx, switch_out).iter().any(|p| list.contains(p)) {
					// 'continue' not needed
				} else {
					let loop_end_preds: Vec<BlockId> = BlockNode::get_predecessors(cx, loop_end).to_vec();
					for &p in loop_end_preds.iter() {
						if list.contains(&p) || p == case_block {
							if BlockNode::is_synthetic(cx, p) {
								let continue_insn: InsnId = InsnNode::new_insn_type_int(cx, InsnType::CONTINUE, 0);
								BlockNode::get_instructions_mut(cx, p).add(continue_insn);
								inserted = true;
							}
							break;
						}
					}
				}
			}
		}
		inserted
	}
}

/// Insert 'break' for all cases in switch region
/// Executed in `jadx.core.dex.visitors.regions.PostProcessRegions` after try/catch wrap to
/// handle all blocks
///
/// Java `public static void insertBreaks(MethodNode mth, SwitchRegion sw)`.
pub fn insert_breaks(cx: &mut Ctx<'_>, mth: MethodId, sw: RegionId) {
	// The loop body never touches `sw.getCases()`, so iterating a snapshot is equivalent.
	let containers: Vec<Container> = SwitchRegion::get_cases(cx, sw).iter().map(|c| c.get_container()).collect();
	for &container in containers.iter() {
		jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.SwitchRegionMaker", "insertBreaks", "SwitchRegionMaker.java", 89; "insertBreaksForCase", "getContainer");
		insert_breaks_for_case(cx, mth, sw, container);
	}
}

/// Anonymous `AbstractRegionVisitor` of `insertBreaksForCase`: overrides `leaveRegion` only
/// (`processBlock` / `enterRegion` keep `AbstractRegionVisitor`'s defaults).
struct InsertBreaksVisitor {
	case_container: Container,
	switch_region: RegionId,
	case_blocks: BlockSet,
}

impl IRegionVisitor for InsertBreaksVisitor {
	fn process_block(&mut self, cx: &mut Ctx<'_>, mth: MethodId, container: BlockRef) {
		AbstractRegionVisitor::process_block(cx, mth, container)
	}

	fn enter_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool {
		AbstractRegionVisitor::enter_region(cx, mth, region)
	}

	/// Java `@Override public void leaveRegion(MethodNode mth, IRegion region)`.
	fn leave_region(&mut self, cx: &mut Ctx<'_>, _mth: MethodId, region: RegionId) {
		let mut insert_break: bool = false;
		if Container::AbstractRegion(region) == self.case_container {
			// top region
			insert_break = true;
		} else {
			let sub_blocks: JList<Container> = i_region::get_sub_blocks(cx, region);
			let last_container: Option<Container> = list_utils::last(&sub_blocks[..]);
			if let Some(Container::BlockNode(last_block)) = last_container {
				let successors: Vec<BlockId> = BlockNode::get_successors(cx, last_block).to_vec();
				for &successor in successors.iter() {
					if !self.case_blocks.contains(cx, successor) {
						insert_break = true;
						break;
					}
				}
			}
		}
		if insert_break && can_append_break(cx, region) {
			// Java `region.getSubBlocks().add(buildBreakContainer(switchRegion))`: the receiver list is
			// live only for Region / SynchronizedRegion. The argument is evaluated before `add` runs.
			match cx.body().regions[region].kind {
				AbstractRegionKind::Region(..) | AbstractRegionKind::SynchronizedRegion(..) => {
					let break_container: InsnContainerId = build_break_container(cx, self.switch_region);
					i_region::get_sub_blocks_mut(cx, region).add(Container::InsnContainer(break_container));
				}
				AbstractRegionKind::LoopRegion(..) => {
					// JAVA: LoopRegion.getSubBlocks() returns a fresh ArrayList; the add is discarded.
					let _ = build_break_container(cx, self.switch_region);
				}
				AbstractRegionKind::IfRegion(..)
				| AbstractRegionKind::SwitchRegion(..)
				| AbstractRegionKind::TryCatchRegion(..) => {
					// JAVA: getSubBlocks() returns Collections.unmodifiableList; add throws UOE (no message).
					let _ = build_break_container(cx, self.switch_region);
					jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.SwitchRegionMaker$1", "leaveRegion", "SwitchRegionMaker.java", 419; "getSubBlocks", "add", "buildBreakContainer");
					jadx_java::jframe!(module "java.base", "java.util.Collections$UnmodifiableCollection", "add", "Collections.java", 1093; throws);
					throw(JavaThrowable::without_message(&UNSUPPORTED_OPERATION_EXCEPTION));
				}
			}
		}
	}
}

/// Add break to every exit edge from 'case' region.
/// 'Break' optimizations (code duplication, unreachable, etc.) will be done at
/// `SwitchBreakVisitor`
///
/// Java `private static void insertBreaksForCase(MethodNode mth, SwitchRegion switchRegion,
/// IContainer caseContainer)`.
fn insert_breaks_for_case(cx: &mut Ctx<'_>, mth: MethodId, switch_region: RegionId, case_container: Container) {
	let mut case_blocks: BlockSet = BlockSet::new(cx, mth);
	region_utils::visit_block_nodes(cx, mth, case_container, |cx, b| case_blocks.add(cx, b));
	let mut visitor = InsertBreaksVisitor { case_container, switch_region, case_blocks };
	jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.SwitchRegionMaker", "insertBreaksForCase", "SwitchRegionMaker.java", 399; "traverse");
	depth_region_traversal::traverse_method_node_i_container_i_region_visitor(cx, mth, case_container, &mut visitor);
}

/// Java `public static boolean canAppendBreak(IRegion region)`.
pub fn can_append_break(cx: &Ctx<'_>, region: RegionId) -> bool {
	!cx.body().regions[region].contains_a_flag(AFlag::FALL_THROUGH)
		&& !region_utils::has_exit_block_i_container(cx, Some(Container::AbstractRegion(region)))
}

/// Java `public static InsnContainer buildBreakContainer(SwitchRegion switchRegion)`.
pub fn build_break_container(cx: &mut Ctx<'_>, switch_region: RegionId) -> InsnContainerId {
	let break_insn: InsnId = InsnNode::new_insn_type_int(cx, InsnType::BREAK, 0);
	cx.body_mut().insns[break_insn].add_a_flag(AFlag::SYNTHETIC);
	cx.body_mut().insns[break_insn].add_attr_i_jadx_attribute(Shared::new(RegionRefAttr::new(switch_region)).upcast(|a| a as _));
	InsnContainer::new_insn_node(cx, break_insn)
}
