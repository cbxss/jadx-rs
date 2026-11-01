// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/blocks/ResolveJavaJSR.java

use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::visitors::blocks::block_splitter;
use crate::core::utils::block_utils;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::list_utils;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, InsnId, MethodId};
use crate::java::JList;
use crate::jthrow;

/// Java:
/// ```java
/// /**
///  * Duplicate code to resolve java jsr/ret.
///  * JSR (jump subroutine) allows executing the same code from different places.
///  * Used mostly for 'finally' blocks, deprecated in Java 7.
///  */
/// public class ResolveJavaJSR
/// ```
///
/// Value class (TYPES.tsv: no row; static methods only). Static methods are module free functions.
pub struct ResolveJavaJSR;

impl ResolveJavaJSR {
	/// Implicit default constructor.
	pub fn new() -> ResolveJavaJSR {
		ResolveJavaJSR
	}
}

/// Java `public static void process(MethodNode mth)`.
pub fn process(cx: &mut Ctx<'_>, mth: MethodId) {
	let blocks_count: i32 = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").len() as i32;
	let mut k: i32 = 0;
	loop {
		let changed = resolve(cx, mth);
		if !changed {
			break;
		}
		// k++ > blocksCount
		let old_k = k;
		k = k.wrapping_add(1);
		if old_k > blocks_count {
			jthrow!(JADX_RUNTIME_EXCEPTION, "Fail to resolve jsr instructions");
		}
	}
}

/// Java `private static boolean resolve(MethodNode mth)`.
fn resolve(cx: &mut Ctx<'_>, mth: MethodId) -> bool {
	// `blocks` is the live list `mth.getBasicBlocks()`; re-read from its owner every step.
	let blocks_count: usize = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").len();
	// for (BlockNode block : blocks): the body only adds to the list (BlockSplitter.copyBlocksTree),
	// and every size change returns before the iterator's next `hasNext`/`next`, so an index cursor
	// on the live list reproduces Java's iteration (no CME path is reachable).
	let mut i: usize = 0;
	loop {
		let block: BlockId = {
			let blocks = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()");
			if i >= blocks.len() {
				break;
			}
			blocks[i]
		};
		i += 1;
		if block_utils::check_last_insn_type(cx, BlockRef::BlockNode(block), InsnType::JAVA_RET) {
			resolve_for_ret_block(cx, mth, block);
			if blocks_count != MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").len() {
				return true;
			}
		}
	}
	false
}

/// Java `private static void resolveForRetBlock(MethodNode mth, BlockNode retBlock)`.
fn resolve_for_ret_block(cx: &mut Ctx<'_>, mth: MethodId, ret_block: BlockId) {
	block_utils::visit_predecessors_until(cx, mth, ret_block, |cx: &mut Ctx<'_>, start_block: BlockId| -> bool {
		// `preds` is the live list startBlock.getPredecessors(); nothing mutates it before the copy below.
		let preds: Vec<BlockId> = BlockNode::get_predecessors(cx, start_block).to_vec();
		if preds.len() > 1
			&& preds
				.iter()
				.all(|&p| block_utils::check_last_insn_type(cx, BlockRef::BlockNode(p), InsnType::JAVA_JSR))
		{
			let mut jsr_blocks: JList<BlockId> = JList::with_capacity(preds.len());
			jsr_blocks.add_all(preds.iter().copied());
			let dup_blocks = block_utils::collect_all_successors(cx, mth, start_block, false);
			remove_insns(cx, ret_block, start_block, &jsr_blocks);
			process_blocks(cx, mth, ret_block, start_block, &jsr_blocks, &dup_blocks);
			return true;
		}
		false
	});
}

/// Java `private static void removeInsns(BlockNode retBlock, BlockNode startBlock, List<BlockNode> jsrBlocks)`.
fn remove_insns(cx: &mut Ctx<'_>, ret_block: BlockId, start_block: BlockId, jsr_blocks: &[BlockId]) {
	let ret_insn: Option<InsnId> = list_utils::remove_last(BlockNode::get_instructions_mut(cx, ret_block));
	if let Some(ret_insn) = ret_insn {
		if InsnNode::get_type(cx, ret_insn) == InsnType::JAVA_RET {
			let ret_arg = InsnNode::get_arg(cx, ret_insn, 0);
			if InsnArg::is_register(cx, ret_arg) {
				let reg_num: i32 = RegisterArg::get_reg_num(cx, ret_arg);
				let start_insn: Option<InsnId> = block_utils::get_first_insn(cx, Some(BlockRef::BlockNode(start_block)));
				if let Some(start_insn) = start_insn {
					if InsnNode::get_type(cx, start_insn) == InsnType::MOVE
						&& RegisterArg::get_reg_num(
							cx,
							InsnNode::get_result(cx, start_insn).expect("NPE: startInsn.getResult()"),
						) == reg_num
					{
						BlockNode::get_instructions_mut(cx, start_block).remove_at(0);
					}
				}
			}
		}
	}
	for &p in jsr_blocks {
		list_utils::remove_last(BlockNode::get_instructions_mut(cx, p));
	}
}

/// Java `private static void processBlocks(MethodNode mth, BlockNode retBlock, BlockNode startBlock,
/// List<BlockNode> jsrBlocks, List<BlockNode> dupBlocks)`.
fn process_blocks(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	ret_block: BlockId,
	start_block: BlockId,
	jsr_blocks: &[BlockId],
	dup_blocks: &[BlockId],
) {
	let mut first: Option<BlockId> = None;
	for &jsr_block in jsr_blocks {
		if first.is_none() {
			first = Some(jsr_block);
		} else {
			let jsr_succs: Vec<BlockId> = BlockNode::get_successors(cx, jsr_block).to_vec();
			let path_block: BlockId = block_utils::select_other(cx, start_block, &jsr_succs);
			block_splitter::remove_connection(cx, jsr_block, start_block);
			block_splitter::remove_connection(cx, jsr_block, path_block);
			let new_blocks = block_splitter::copy_blocks_tree(cx, mth, dup_blocks);
			// newBlocks.get(dupBlocks.indexOf(x)): indexOf uses BlockNode.equals (cid); -1 → IndexOutOfBoundsException
			let new_start: BlockId = new_blocks[dup_blocks
				.iter()
				.position(|&b| BlockNode::java_equals(cx, b, start_block))
				.expect("IndexOutOfBoundsException: Index -1")];
			let new_ret_block: BlockId = new_blocks[dup_blocks
				.iter()
				.position(|&b| BlockNode::java_equals(cx, b, ret_block))
				.expect("IndexOutOfBoundsException: Index -1")];
			block_splitter::connect(cx, jsr_block, new_start);
			block_splitter::connect(cx, new_ret_block, path_block);
		}
	}
	if let Some(first) = first {
		let first_succs: Vec<BlockId> = BlockNode::get_successors(cx, first).to_vec();
		let path_block: BlockId = block_utils::select_other(cx, start_block, &first_succs);
		block_splitter::remove_connection(cx, first, path_block);
		block_splitter::connect(cx, ret_block, path_block);
	}
}
