// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/blocks/PostDominatorTree.java

//! Java `public class PostDominatorTree` (static-only class: no instances, so its one static
//! method is a free function, PORTING.md "Java → Rust patterns").

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::nodes::block_node::{self, BlockNode};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::visitors::blocks::dominator_tree;
use crate::core::utils::block_utils;
use crate::core::utils::empty_bit_set;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, MethodId};
use crate::java::exceptions::{java_try, throw, EXCEPTION, STACK_OVERFLOW_ERROR};
use crate::java::util::BitSet;
use crate::java::{JList, JStr, JStrBuilder};

/// Java `public static void compute(MethodNode mth)`.
pub fn compute(cx: &mut Ctx<'_>, mth: MethodId) {
	if !cx.root.arenas.methods[mth].contains_a_flag(AFlag::COMPUTE_POST_DOM) {
		return;
	}
	let result = java_try(|| {
		let mth_blocks_count: i32 = MethodNode::get_basic_blocks(cx, mth)
			.expect("NPE: mth.getBasicBlocks()")
			.len() as i32;
		// JAVA: new ArrayList<>(mthBlocksCount) — the initial capacity has no observable effect.
		let mut sorted: JList<BlockId> = JList::new();
		block_utils::visit_reverse_dfs(cx, mth, |_cx, block| {
			sorted.add(block);
		});
		// temporary set block positions to match reverse sorted order
		// save old positions for later remapping
		let blocks_count: i32 = sorted.len() as i32;
		let mut pos_mapping: Vec<i32> = vec![0; mth_blocks_count as usize];
		for i in 0..blocks_count {
			pos_mapping[i as usize] = BlockNode::get_pos(cx, sorted[i as usize]);
		}
		block_node::update_block_positions(cx, &sorted);

		let post_doms: Vec<Option<BlockId>> = dominator_tree::build(cx, &sorted, |cx: &Ctx<'_>, b: BlockId| {
			BlockNode::get_successors(cx, b).to_vec()
		});
		let first_block: BlockId = sorted[0];
		BlockNode::set_post_doms(cx, first_block, empty_bit_set::empty());
		BlockNode::set_i_post_dom(cx, first_block, None);
		for i in 1..blocks_count {
			let block: BlockId = sorted[i as usize];
			let i_post_dom: Option<BlockId> = post_doms[i as usize];
			BlockNode::set_i_post_dom(cx, block, i_post_dom);
			let post_dom_bs: BitSet = dominator_tree::collect_doms(
				cx,
				&post_doms,
				i_post_dom.expect("NPE: iPostDom is null"),
			);
			BlockNode::set_post_doms(cx, block, post_dom_bs);
		}
		for i in 1..blocks_count {
			let block: BlockId = sorted[i as usize];
			let mut bs = BitSet::new_int(blocks_count);
			{
				let post_doms_bs: &BitSet = BlockNode::get_post_doms(cx, block);
				post_doms_bs.stream().for_each(|n| {
					bs.set_int(pos_mapping[n as usize]);
				});
			}
			bs.clear_int(pos_mapping[i as usize]);
			BlockNode::set_post_doms(cx, block, bs);
		}
		// check for missing blocks in 'sorted' list
		// can be caused by infinite loops
		let blocks_delta: i32 = mth_blocks_count.wrapping_sub(blocks_count);
		if blocks_delta != 0 {
			let mut insns_count: i32 = 0;
			// JAVA: for (BlockNode block : mth.getBasicBlocks()) — the loop body never changes the list
			let all_blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth)
				.expect("NPE: mth.getBasicBlocks()")
				.to_vec();
			for block in all_blocks {
				// JAVA: `block.getPostDoms() == null` — the field is initialized to EmptyBitSet.EMPTY and
				// every setPostDoms call passes a non-null BitSet, so it is never null (non-Option field
				// in BlockNode); the check is always false.
				let post_doms_is_null: bool = {
					let _ = BlockNode::get_post_doms(cx, block);
					false
				};
				if post_doms_is_null {
					BlockNode::set_post_doms(cx, block, empty_bit_set::empty());
					BlockNode::set_i_post_dom(cx, block, None);
					let insns = BlockNode::get_instructions(cx, block).len() as i32;
					insns_count = insns_count.wrapping_add(insns);
				}
			}
			let mut sb = JStrBuilder::new();
			sb.append_str("Infinite loop detected, blocks: ");
			sb.append_str(&blocks_delta.to_string());
			sb.append_str(", insns: ");
			sb.append_str(&insns_count.to_string());
			let comment: JStr = sb.build();
			MethodNode::add_info_comment(cx.root, mth, comment);
		}
		Ok(())
	});
	match result {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&EXCEPTION) => {
			// show error as a warning because this info not always used
			MethodNode::add_warn_comment_string_throwable(
				cx.root,
				mth,
				JStr::from("Failed to build post-dominance tree"),
				e,
			);
		}
		Err(e) => {
			// JAVA: catch clause does not match, so the exception propagates (Errors are unchecked)
			MethodNode::update_block_positions(cx, mth);
			throw(e);
		}
	}
	// finally: revert block positions change
	MethodNode::update_block_positions(cx, mth);
}
