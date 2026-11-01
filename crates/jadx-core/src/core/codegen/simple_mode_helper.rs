// Ported from jadx-core/src/main/java/jadx/core/codegen/SimpleModeHelper.java

//! Java `public class SimpleModeHelper` — value type (`TYPES.tsv`), holding the method ID and two
//! `java.util.BitSet`s indexed by block id (`OWNERSHIP.tsv`).
//!
//! JAVA: `java.util.BitSet` is not in the shared core yet; this file uses
//! `crate::java::util::BitSet` with `new_int` / `set_int` / `get_int` (JDK overloads
//! `BitSet(int)`, `set(int)`, `get(int)`), as the other ported users (`BlockSet`, `BlockUtils`) do.

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::if_node::IfNode;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::insn_node::InsnNodeKind;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::visitors::blocks::block_processor;
use crate::core::dex::visitors::blocks::block_splitter;
use crate::core::utils::block_utils;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, InsnId, MethodId};
use crate::java::util::BitSet;
use crate::java::JList;

pub struct SimpleModeHelper {
	mth: MethodId,

	start_label: BitSet,
	end_goto: BitSet,
}

impl SimpleModeHelper {
	pub fn new(cx: &Ctx<'_>, mth: MethodId) -> SimpleModeHelper {
		let start_label = block_utils::new_blocks_bit_set(cx, mth);
		let end_goto = block_utils::new_blocks_bit_set(cx, mth);
		SimpleModeHelper { mth, start_label, end_goto }
	}

	pub fn prepare_blocks(&mut self, cx: &mut Ctx<'_>) -> JList<BlockId> {
		self.remove_empty_blocks(cx);
		let mut blocks_list: JList<BlockId> = self.get_sorted_blocks(cx);
		{
			let mth = self.mth;
			let cx_ref: &Ctx<'_> = cx;
			blocks_list.remove_if(|&b| {
				Self::block_equals_opt(cx_ref, b, MethodNode::get_enter_block(cx_ref, mth))
					|| Self::block_equals_opt(cx_ref, b, MethodNode::get_exit_block(cx_ref, mth))
			});
		}
		self.unbind_exception_handlers(cx);
		if blocks_list.is_empty() {
			return JList::empty_list();
		}
		// @Nullable
		let mut prev: Option<BlockId> = None;
		let blocks_count: i32 = blocks_list.len() as i32;
		let mut i: i32 = 0;
		while i < blocks_count {
			let block: BlockId = blocks_list[i as usize];
			let next_block: Option<BlockId> =
				if i.wrapping_add(1) == blocks_count { None } else { Some(blocks_list[i.wrapping_add(1) as usize]) };
			let preds_count: i32 = BlockNode::get_predecessors(cx, block).len() as i32;
			if preds_count > 1 {
				self.start_label.set_int(BlockNode::get_id(cx, block));
			} else if preds_count == 1 && prev.is_some() {
				let prev_b = prev.expect("checked above");
				let pred0 = BlockNode::get_predecessors(cx, block)[0];
				if !BlockNode::java_equals(cx, prev_b, pred0) {
					if !cx.body().blocks[block].contains_a_flag(AFlag::EXC_BOTTOM_SPLITTER) {
						self.start_label.set_int(BlockNode::get_id(cx, block));
					}
					if BlockNode::get_successors(cx, prev_b).len() == 1 && !MethodNode::is_pre_exit_block(cx, self.mth, prev_b) {
						self.end_goto.set_int(BlockNode::get_id(cx, prev_b));
					}
				}
			}
			let last_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(block)));
			if let Some(last_insn) = last_insn {
				// `lastInsn instanceof TargetInsnNode`: subclasses GotoNode, SwitchInsn, JsrNode, IfNode
				let is_target_insn = matches!(
					cx.body().insns[last_insn].kind,
					InsnNodeKind::GotoNode(..) | InsnNodeKind::IfNode(..) | InsnNodeKind::SwitchInsn(..) | InsnNodeKind::JsrNode(..)
				);
				if is_target_insn {
					self.process_target_insn(cx, block, last_insn, next_block);
				}
			}
			if cx.body().blocks[block].contains_i_jadx_attr_type(&a_type::EXC_HANDLER) {
				self.start_label.set_int(BlockNode::get_id(cx, block));
			}
			if next_block.is_none() && !MethodNode::is_pre_exit_block(cx, self.mth, block) {
				self.end_goto.set_int(BlockNode::get_id(cx, block));
			}
			prev = Some(block);
			i = i.wrapping_add(1);
		}
		if MethodNode::is_void_return(cx.root, self.mth) {
			let last: i32 = (blocks_list.len() as i32).wrapping_sub(1);
			if cx.body().blocks[blocks_list[last as usize]].contains_a_flag(AFlag::RETURN) {
				// remove trailing return
				blocks_list.remove_at(last as usize);
			}
		}
		blocks_list
	}

	/// `b.equals(other)` where `other` may be null (`BlockNode.equals(null)` is false).
	fn block_equals_opt(cx: &Ctx<'_>, b: BlockId, other: Option<BlockId>) -> bool {
		match other {
			Some(o) => BlockNode::java_equals(cx, b, o),
			None => false,
		}
	}

	fn remove_empty_blocks(&mut self, cx: &mut Ctx<'_>) {
		// The loop body changes block connections and flags, never `mth.getBasicBlocks()` itself
		// (`removeMarkedBlocks` runs after the loop), so iterating a snapshot matches Java.
		let basic_blocks: Vec<BlockId> =
			MethodNode::get_basic_blocks(cx, self.mth).expect("NPE: mth.getBasicBlocks()").to_vec();
		for block in basic_blocks {
			if BlockNode::get_instructions(cx, block).is_empty()
				&& BlockNode::get_predecessors(cx, block).len() > 0
				&& BlockNode::get_successors(cx, block).len() == 1
			{
				let successor: BlockId = BlockNode::get_successors(cx, block)[0];
				// `predecessors` is a live view of `block.getPredecessors()`: re-read after each call
				block_splitter::remove_connection(cx, block, successor);
				if BlockNode::get_predecessors(cx, block).len() == 1 {
					let pred0 = BlockNode::get_predecessors(cx, block)[0];
					block_splitter::replace_connection(cx, pred0, block, successor);
				} else {
					let preds_copy: Vec<BlockId> = BlockNode::get_predecessors(cx, block).to_vec();
					for pred in preds_copy {
						block_splitter::replace_connection(cx, pred, block, successor);
					}
				}
				cx.body_mut().blocks[block].add_a_flag(AFlag::REMOVE);
			}
		}
		block_processor::remove_marked_blocks(cx, self.mth);
	}

	fn unbind_exception_handlers(&mut self, cx: &mut Ctx<'_>) {
		if MethodNode::is_no_exception_handlers(cx, self.mth) {
			return;
		}
		// the loop body only changes block predecessor/successor lists, never the handlers list
		let handlers = MethodNode::get_exception_handlers(cx, self.mth).to_vec();
		for handler in handlers {
			let handler_block: Option<BlockId> = ExceptionHandler::get_handler_block(cx, handler);
			if let Some(handler_block) = handler_block {
				block_splitter::remove_predecessors(cx, handler_block);
			}
		}
	}

	fn process_target_insn(&mut self, cx: &mut Ctx<'_>, block: BlockId, last_insn: InsnId, next: Option<BlockId>) {
		if matches!(cx.body().insns[last_insn].kind, InsnNodeKind::IfNode(..)) {
			let if_insn: InsnId = last_insn;
			let then_block: Option<BlockId> = IfNode::get_then_block(cx, if_insn);
			// Objects.equals(next, thenBlock)
			let eq = match (next, then_block) {
				(None, None) => true,
				(Some(n), Some(t)) => BlockNode::java_equals(cx, n, t),
				_ => false,
			};
			if eq {
				IfNode::invert_condition(cx, if_insn);
				let new_then = IfNode::get_then_block(cx, if_insn).expect("NPE: ifInsn.getThenBlock()");
				self.start_label.set_int(BlockNode::get_id(cx, new_then));
			} else {
				let then_block = then_block.expect("NPE: thenBlock");
				self.start_label.set_int(BlockNode::get_id(cx, then_block));
			}
			IfNode::normalize(cx, if_insn);
		} else {
			let successors: Vec<BlockId> = BlockNode::get_successors(cx, block).to_vec();
			for successor in successors {
				self.start_label.set_int(BlockNode::get_id(cx, successor));
			}
		}
	}

	pub fn is_need_start_label(&self, cx: &Ctx<'_>, block: BlockId) -> bool {
		self.start_label.get_int(BlockNode::get_id(cx, block))
	}

	pub fn is_need_end_goto(&self, cx: &Ctx<'_>, block: BlockId) -> bool {
		self.end_goto.get_int(BlockNode::get_id(cx, block))
	}

	// DFS sort blocks to reduce goto count
	fn get_sorted_blocks(&self, cx: &Ctx<'_>) -> JList<BlockId> {
		let mut list: JList<BlockId> = JList::with_capacity(
			MethodNode::get_basic_blocks(cx, self.mth).expect("NPE: mth.getBasicBlocks()").len(),
		);
		block_utils::visit_dfs_method_node_consumer(cx, self.mth, |_cx, b| list.add(b));
		list
	}
}
