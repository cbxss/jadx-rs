// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/blocks/DominatorTree.java

//! Build dominator tree based on the algorithm described in paper:
//! Cooper, Keith D.; Harvey, Timothy J; Kennedy, Ken (2001).
//! "A Simple, Fast Dominance Algorithm"
//! http://www.hipersoft.rice.edu/grads/publications/dom14.pdf
//!
//! Java `public class DominatorTree` (static members only) → free functions.
//! `BlockNode[] doms` (null-initialized array) → `Vec<Option<BlockId>>`.

use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::utils::block_utils;
use crate::core::utils::block_utils::LiveWalk;
use crate::core::utils::empty_bit_set;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::arena::Arena;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, MethodId};
// JAVA: java.util.BitSet — needs crate::java::util::BitSet (not yet in the shared core; same gap
// as empty_bit_set.rs / block_set.rs).
use crate::java::util::BitSet;
use crate::java::lang::aget;
use crate::java::JList;

/// Java `public static void compute(MethodNode mth)`.
pub fn compute(cx: &mut Ctx<'_>, mth: MethodId) {
	let sorted = sort_blocks(cx, mth);
	let doms = build(cx, &sorted, |cx, b| BlockNode::get_predecessors(cx, b));
	apply(cx, &sorted, &doms);
}

/// Java `private static List<BlockNode> sortBlocks(MethodNode mth)`.
fn sort_blocks(cx: &mut Ctx<'_>, mth: MethodId) -> JList<BlockId> {
	let blocks_count = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").len();
	let mut sorted: JList<BlockId> = JList::with_capacity(blocks_count);
	block_utils::visit_dfs_method_node_consumer(cx, mth, |_cx: &Ctx<'_>, b: BlockId| sorted.add(b));
	if sorted.len() != blocks_count {
		crate::jthrow!(JADX_RUNTIME_EXCEPTION, "Found unreachable blocks");
	}
	// JAVA: `mth.setBasicBlocks(sorted)` aliases `sorted` with the method's block list; neither is
	// mutated afterwards in this class, so a copy is observably the same.
	MethodNode::set_basic_blocks(cx, mth, sorted.clone());
	sorted
}

/// Java `static BlockNode[] build(List<BlockNode> sorted, Function<BlockNode, List<BlockNode>> predFunc)`.
///
/// `predFunc` returns the live list borrowed from `cx` (PORTING.md 24f C1): Java's function
/// returns the block's own list, not a copy, and `build` only reads it.
pub fn build(
	cx: &Ctx<'_>,
	sorted: &[BlockId],
	pred_func: impl for<'c> Fn(&'c Ctx<'_>, BlockId) -> &'c [BlockId],
) -> Vec<Option<BlockId>> {
	let blocks_count = sorted.len();
	let mut doms: Vec<Option<BlockId>> = vec![None; blocks_count];
	doms[0] = Some(sorted[0]);
	// the block arena is borrowed once (`build` only reads; 24g C7)
	let blocks = &cx.body().blocks;
	let mut changed = true;
	while changed {
		changed = false;
		for block_id in 1..blocks_count {
			let b = sorted[block_id];
			let preds = pred_func(cx, b);
			let mut picked_pred: i32 = -1;
			let mut new_i_dom: Option<BlockId> = None;
			for &pred in preds {
				let id = blocks[pred].pos_of();
				// JAVA: `doms[id]` (DominatorTree.java:54), a `BlockNode[]` read; in PostDominatorTree a
				// successor outside `sorted` keeps its old pos, which can be past the array
				if aget(&doms, id).is_some() {
					new_i_dom = Some(pred);
					picked_pred = id;
					break;
				}
			}
			let Some(mut new_i_dom) = new_i_dom else {
				crate::jthrow!(
					JADX_RUNTIME_EXCEPTION,
					"No immediate dominator for block: {}",
					BlockNode::to_jstring(cx, b)
				);
			};
			for &pred_block in preds {
				let pred_id = blocks[pred_block].pos_of();
				if pred_id == picked_pred {
					continue;
				}
				// JAVA: `doms[predId]` (:68), a `BlockNode[]` read
				if aget(&doms, pred_id).is_some() {
					new_i_dom = intersect(blocks, sorted, &doms, pred_block, new_i_dom);
				}
			}
			if doms[block_id] != Some(new_i_dom) {
				doms[block_id] = Some(new_i_dom);
				changed = true;
			}
		}
	}
	doms
}

/// Java `private static BlockNode intersect(List<BlockNode> sorted, BlockNode[] doms, BlockNode b1, BlockNode b2)`.
/// `blocks` is the method's block arena (`b.getId()` is `blocks[b].pos`).
fn intersect(
	blocks: &Arena<BlockId, BlockNode>,
	sorted: &[BlockId],
	doms: &[Option<BlockId>],
	b1: BlockId,
	b2: BlockId,
) -> BlockId {
	let mut f1 = blocks[b1].pos_of();
	let mut f2 = blocks[b2].pos_of();
	while f1 != f2 {
		while f1 > f2 {
			// JAVA: `doms[f1]` / `doms[f2]` (:86, :88), `BlockNode[]` reads
			f1 = blocks[aget(doms, f1).expect("NPE: doms[f1]")].pos_of();
		}
		while f2 > f1 {
			f2 = blocks[aget(doms, f2).expect("NPE: doms[f2]")].pos_of();
		}
	}
	sorted[f1 as usize]
}

/// Java `private static void apply(List<BlockNode> sorted, BlockNode[] doms)`.
fn apply(cx: &mut Ctx<'_>, sorted: &[BlockId], doms: &[Option<BlockId>]) {
	let enter_block = sorted[0];
	BlockNode::set_doms(cx, enter_block, Some(empty_bit_set::empty()));
	BlockNode::set_i_dom(cx, enter_block, None);
	let blocks_count = sorted.len();
	for i in 1..blocks_count {
		let block = sorted[i];
		let idom = doms[i];
		BlockNode::set_i_dom(cx, block, idom);
		let idom = idom.expect("NPE: idom");
		BlockNode::add_dominates_on(cx, idom, block);
		let mut dom_bs = collect_doms(cx, doms, idom);
		dom_bs.clear_int(i as i32);
		BlockNode::set_doms(cx, block, Some(dom_bs));
	}
}

/// Java `static BitSet collectDoms(BlockNode[] doms, BlockNode idom)`.
pub fn collect_doms(cx: &Ctx<'_>, doms: &[Option<BlockId>], idom: BlockId) -> BitSet {
	let mut dom_bs = BitSet::new_int(doms.len() as i32);
	let mut next_i_dom = idom;
	loop {
		let id = BlockNode::get_id(cx, next_i_dom);
		if dom_bs.get_int(id) {
			break;
		}
		dom_bs.set_int(id);
		// JAVA: `BitSet curDoms = nextIDom.getDoms(); if (curDoms != null)` — OWNERSHIP.tsv
		// BlockNode.doms is `Option<BitSet>` (setDoms(null) in BlockProcessor.java:851).
		let cur_doms: Option<&BitSet> = BlockNode::get_doms_nullable(cx, next_i_dom);
		if let Some(cur_doms) = cur_doms {
			// use already collected set
			dom_bs.or(cur_doms);
			break;
		}
		// JAVA: `doms[id]` (:126), a `BlockNode[]` read
		next_i_dom = aget(doms, id).expect("NPE: doms[id]");
	}
	dom_bs
}

/// Java `public static void computeDominanceFrontier(MethodNode mth)`.
pub fn compute_dominance_frontier(cx: &mut Ctx<'_>, mth: MethodId) {
	// Nothing below changes the block list or any predecessors list (only dom frontiers), so the
	// live lists are walked by index instead of copied (24f C1).
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		BlockNode::set_dom_frontier(cx, block, None);
	}
	let blocks_count = live_blocks(cx, mth).len() as i32;
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		if BlockNode::get_predecessors(cx, block).len() >= 2 {
			let idom: Option<BlockId> = BlockNode::get_i_dom(cx, block);
			let mut pw = LiveWalk::new();
			while let Some(pred) = pw.next(BlockNode::get_predecessors(cx, block)) {
				let mut runner: Option<BlockId> = Some(pred);
				while runner != idom {
					let r = runner.expect("NPE: runner");
					add_to_df(cx, r, block, blocks_count);
					runner = BlockNode::get_i_dom(cx, r);
				}
			}
		}
	}
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		let empty = match BlockNode::get_dom_frontier(cx, block) {
			None => true,
			Some(df) => df.is_empty(),
		};
		if empty {
			BlockNode::set_dom_frontier(cx, block, Some(empty_bit_set::empty()));
		}
	}
}

/// `mth.getBasicBlocks()`, live (NPE if null).
fn live_blocks<'a>(cx: &'a Ctx<'_>, mth: MethodId) -> &'a [BlockId] {
	MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()")
}

/// Java `private static void addToDF(BlockNode block, BlockNode dfBlock, int blocksCount)`.
fn add_to_df(cx: &mut Ctx<'_>, block: BlockId, df_block: BlockId, blocks_count: i32) {
	if BlockNode::get_dom_frontier(cx, block).is_none() {
		let df = BitSet::new_int(blocks_count);
		BlockNode::set_dom_frontier(cx, block, Some(df));
	}
	let df_block_id = BlockNode::get_id(cx, df_block);
	BlockNode::get_dom_frontier_mut(cx, block).expect("set above").set_int(df_block_id);
}
