// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/blocks/BlockProcessor.java

//! Java `public class BlockProcessor extends AbstractVisitor`.
//!
//! Conventions (PORTING.md v2.2):
//! - `BlockNode` / `InsnNode` / `InsnArg` / `LoopInfo` / `ExceptionHandler` / `TryCatchBlockAttr`
//!   are body-scope arena objects (`BlockId`, `InsnId`, `ArgId`, `LoopId`, `HandlerId`,
//!   `TryBlockId`); every function takes `cx` first and `mth: MethodId` stays a parameter.
//! - Java `==` on blocks/insns/loops is ID equality.
//! - Java for-each loops over block lists: each loop below either never changes the iterated list
//!   or returns right after the first change, so it iterates a snapshot (noted per loop).
//! - `Set<BlockNode>` is `java_util::HashSet<BlockId>` / `LinkedHashSet<BlockId>` as in Java.

use std::sync::LazyLock;

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::{create_string, AttrTypeKey};
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::code_features_attr::{self, CodeFeature};
use crate::core::dex::attributes::nodes::loop_info::LoopInfo;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::literal_arg::LiteralArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::edge::Edge;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::trycatch::exc_handler_attr::ExcHandlerAttr;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::trycatch::try_catch_block_attr::TryCatchBlockAttr;
use crate::core::dex::visitors::blocks::block_exception_handler;
use crate::core::dex::visitors::blocks::block_splitter;
use crate::core::dex::visitors::blocks::block_splitter::connect;
use crate::core::dex::visitors::blocks::dominator_tree;
use crate::core::dex::visitors::blocks::fix_multi_entry_loops;
use crate::core::dex::visitors::blocks::post_dominator_tree;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::utils::block_utils;
use crate::core::utils::block_utils::LiveWalk;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{ArgId, AttrRef, BlockId, ClassId, HandlerId, InsnId, LoopId, MethodId, TryBlockId};
use crate::java::util::{HashMap, HashSet, LinkedHashSet};
use crate::java::object::{self, JavaObject, ObjectIdentity};
use crate::java::{JResult, JStr, JStrBuilder};
use crate::jthrow;

// Java `private static final Logger LOG`: the tracing backend; no per-class state.

/// Java `private static final boolean DEBUG_MODS = false;`
const DEBUG_MODS: bool = false;

/// Java `public class BlockProcessor extends AbstractVisitor`.
///
/// Value class (TYPES.tsv scope `value`, identity equality): no fields, no `PartialEq`.
pub struct BlockProcessor;

crate::java_object!(BlockProcessor, "jadx.core.dex.visitors.blocks.BlockProcessor");

impl Default for BlockProcessor {
	fn default() -> Self {
		BlockProcessor::new()
	}
}

impl BlockProcessor {
	/// Implicit default constructor.
	pub fn new() -> BlockProcessor {
		BlockProcessor
	}

	/// Java `@Override public void visit(MethodNode mth)` (OVERLOADS.tsv: `visit_method_node`).
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
		if MethodNode::is_no_code(cx.root, mth)
			|| MethodNode::get_basic_blocks(cx, mth)
				.expect("NPE: MethodNode.getBasicBlocks() is null")
				.is_empty()
		{
			return;
		}
		process_blocks_tree(cx, mth);
	}

	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	pub fn get_name(&self) -> JStr {
		// abstract_visitor::get_name(self) = JStr::from(self.java_simple_name())
		JStr::from(self.java_simple_name())
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl IDexTreeVisitor for BlockProcessor {
	fn get_name(&self) -> JStr {
		BlockProcessor::get_name(self)
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// no op implementation
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Java `visit(MethodNode)`: delegates to the inherent override above (declares no checked
	/// exception).
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		BlockProcessor::visit_method_node(self, cx, mth);
		Ok(())
	}
}

/// Snapshot of `mth.getBasicBlocks()` (NPE if null, like Java's dereference).
fn basic_blocks(cx: &Ctx<'_>, mth: MethodId) -> Vec<BlockId> {
	live_blocks(cx, mth).to_vec()
}

/// The live `mth.getBasicBlocks()` list (NPE if null), for `LiveWalk` index loops whose body
/// doesn't change the list (24f C1; each site says why).
fn live_blocks<'a>(cx: &'a Ctx<'_>, mth: MethodId) -> &'a [BlockId] {
	MethodNode::get_basic_blocks(cx, mth).expect("NPE: MethodNode.getBasicBlocks() is null")
}

/// Java `a.copyAttributesFrom(b)` for two blocks of the current body (`AttrNode.copyAttributesFrom`
/// clones the attribute handles).
fn copy_block_attributes_from(cx: &mut Ctx<'_>, dst: BlockId, src: BlockId) {
	let (dst_node, src_node) = cx.body_mut().blocks.get2_mut(dst, src);
	dst_node.copy_attributes_from_attr_node(&src_node.attr_node);
}

/// Java `private static void processBlocksTree(MethodNode mth)`.
fn process_blocks_tree(cx: &mut Ctx<'_>, mth: MethodId) {
	remove_unreachable_blocks(cx, mth);

	compute_dominators(cx, mth);
	if independent_block_tree_mod(cx, mth) {
		check_for_unreachable_blocks(cx, mth);
		compute_dominators(cx, mth);
	}
	if fix_multi_entry_loops::process(cx, mth) {
		compute_dominators(cx, mth);
	}
	update_clean_successors(cx, mth);

	let blocks_count: i32 = MethodNode::get_basic_blocks(cx, mth)
		.expect("NPE: MethodNode.getBasicBlocks() is null")
		.len() as i32;
	let mod_limit: i32 = std::cmp::max(100, blocks_count);
	if DEBUG_MODS {
		// JAVA: mth.addAttr(new DebugModAttr());
		unreachable!("DEBUG-only (DEBUG_MODS = false): BlockProcessor.java:69");
	}
	let mut i: i32 = 0;
	while modify_blocks_tree(cx, mth) {
		compute_dominators(cx, mth);
		let old_i = i;
		i = i.wrapping_add(1);
		if old_i > mod_limit {
			let mut msg = JStrBuilder::new();
			msg.append_str("CFG modification limit reached, blocks count: ");
			msg.append_str(&blocks_count.to_string());
			NotificationAttrNode::add_warn(&mut *cx.root, mth, msg.build());
			break;
		}
	}
	if DEBUG_MODS && i != 0 {
		// JAVA: String stats = "CFG modifications count: " + i
		// JAVA: 		+ ", blocks count: " + blocksCount + '\n'
		// JAVA: 		+ mth.get(DebugModAttr.TYPE).formatStats() + '\n';
		// JAVA: mth.addDebugComment(stats);
		// JAVA: LOG.debug("Method: {}\n{}", mth, stats);
		// JAVA: mth.remove(DebugModAttr.TYPE);
		unreachable!("DEBUG-only (DEBUG_MODS = false): BlockProcessor.java:80");
	}
	check_for_unreachable_blocks(cx, mth);

	dominator_tree::compute_dominance_frontier(cx, mth);
	register_loops(cx, mth);
	process_nested_loops(cx, mth);

	post_dominator_tree::compute(cx, mth);

	update_clean_successors(cx, mth);
}

/// Recalculate all additional info attached to blocks:
///
/// <pre>
/// - dominators
/// - dominance frontier
/// - post dominators (only if {@link AFlag#COMPUTE_POST_DOM} added to method)
/// - loops and nested loop info
/// </pre>
/// <p>
/// This method should be called after changing a block tree in custom passes added before
/// {@link BlockFinisher}.
///
/// Java `public static void updateBlocksData(MethodNode mth)`.
pub fn update_blocks_data(cx: &mut Ctx<'_>, mth: MethodId) {
	let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
	clear_blocks_state(cx, mth);
	dominator_tree::compute(cx, mth);
	mark_loops(cx, mth);

	dominator_tree::compute_dominance_frontier(cx, mth);
	register_loops(cx, mth);
	process_nested_loops(cx, mth);

	post_dominator_tree::compute(cx, mth);

	update_clean_successors(cx, mth);
}

/// Java `static void updateCleanSuccessors(MethodNode mth)`.
pub(crate) fn update_clean_successors(cx: &mut Ctx<'_>, mth: MethodId) {
	let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
	// forEach over the block list: updateCleanSuccessors doesn't change the list
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		BlockNode::update_clean_successors(cx, block);
	}
}

/// Java `private static void checkForUnreachableBlocks(MethodNode mth)`.
fn check_for_unreachable_blocks(cx: &mut Ctx<'_>, mth: MethodId) {
	loop {
		let mut fixed = false;
		// the list changes only right before `break`
		let mut w = LiveWalk::new();
		while let Some(block) = w.next(live_blocks(cx, mth)) {
			if BlockNode::get_predecessors(cx, block).is_empty() && Some(block) != MethodNode::get_enter_block(cx, mth) {
				// Sometimes a split cross block will have all it's predecessors moved elsewhere after it's been
				// created. This is usually detected at the time of it's creation, but in certain edge cases it
				// is difficult to do so. In those cases it will be cleanly removed here, along with the associated
				// bottom splitter.
				if cx.body().blocks[block].contains_i_jadx_attr_type(&a_type::EXC_SPLIT_CROSS)
					&& fix_unreachable_split_cross(cx, mth, block)
				{
					let mut msg = JStrBuilder::new();
					msg.append_str("Removed unreachable split cross block ");
					msg.append(&BlockNode::to_jstring(cx, block));
					cx.root.arenas.methods[mth].notification_attr_node.add_info_comment(msg.build());
					fixed = true;
					break;
				}
				let block_str = BlockNode::to_jstring(cx, block);
				jthrow!(JADX_RUNTIME_EXCEPTION, "Unreachable block: {}", block_str);
			}
		}
		if !fixed {
			break;
		}
	}
}

/// Attempts to remove an unreachable synthetic split cross block that has been added previously,
/// along with the associated bottom splitter.
///
/// @param mth        the method containing the unreachable block
/// @param splitCross the unreachable block
/// @return true if the operation was successful, false if a precondition was not satisfied and no
///         changes were made.
///
/// Java `private static boolean fixUnreachableSplitCross(MethodNode mth, BlockNode splitCross)`.
fn fix_unreachable_split_cross(cx: &mut Ctx<'_>, mth: MethodId, split_cross: BlockId) -> bool {
	let mut bottom_splitter: Option<BlockId> = None;
	for &succ in BlockNode::get_successors(cx, split_cross) {
		if cx.body().blocks[succ].contains_a_flag(AFlag::EXC_BOTTOM_SPLITTER) {
			bottom_splitter = Some(succ);
			break;
		}
	}
	let bottom_splitter = match bottom_splitter {
		Some(b) if BlockNode::get_predecessors(cx, b).len() == 1 => b,
		_ => return false,
	};
	// order: java HashSet bucket order (iterated into `removeFromMethod`'s list), so it stays a HashSet.
	let mut remove_set: HashSet<BlockId> = HashSet::new();
	remove_set.add(bottom_splitter);
	remove_set.add(split_cross);
	let to_remove: Vec<BlockId> = remove_set.iter().copied().collect();
	remove_from_method(cx, &to_remove, mth);
	true
}

/// Java `private static boolean deduplicateBlockInsns(MethodNode mth, BlockNode block)`.
fn deduplicate_block_insns(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId) -> bool {
	if cx.body().blocks[block].contains_a_flag(AFlag::LOOP_START)
		|| cx.body().blocks[block].contains_a_flag(AFlag::LOOP_END)
	{
		// search for same instruction at end of all predecessors blocks
		// snapshot: the predecessor list is not changed below (only instruction lists)
		let predecessors: Vec<BlockId> = BlockNode::get_predecessors(cx, block).to_vec();
		let preds_count = predecessors.len();
		if preds_count > 1 {
			let last_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(block)));
			if let Some(last_insn) = last_insn {
				if InsnNode::get_type(cx, last_insn) == InsnType::IF {
					return false;
				}
			}
			if block_utils::check_first_insn(cx, BlockRef::BlockNode(block), |cx, insn| {
				cx.body().insns[insn].contains_i_jadx_attr_type(&a_type::EXC_HANDLER)
			}) {
				return false;
			}
			// TODO: implement insn extraction into separate block for partial predecessors
			let same_insn_count = get_same_last_insn_count(cx, &predecessors);
			if same_insn_count > 0 {
				// Java passes a subList view; insertAtStart copies it before changing any list.
				let insns: Vec<InsnId> = get_last_insns(cx, predecessors[0], same_insn_count).to_vec();
				insert_at_start(cx, block, &insns);
				for &pred in predecessors.iter() {
					// getLastInsns(pred, sameInsnCount).clear()
					let instructions = BlockNode::get_instructions_mut(cx, pred);
					let size = instructions.len();
					// subList(size - sameInsnCount, size).clear()
					for i in (size - same_insn_count as usize..size).rev() {
						instructions.remove_at(i);
					}
				}
				let mut msg = JStrBuilder::new();
				msg.append_str("Move duplicate insns, count: ");
				msg.append_str(&same_insn_count.to_string());
				msg.append_str(" to block ");
				msg.append(&BlockNode::to_jstring(cx, block));
				cx.root.arenas.methods[mth].notification_attr_node.add_debug_comment(msg.build());
				return true;
			}
		}
	}
	false
}

/// Java `private static List<InsnNode> getLastInsns(BlockNode blockNode, int sameInsnCount)`:
/// `instructions.subList(size - sameInsnCount, size)` (read view; the caller's `clear()` on the view
/// is done in place by the caller).
fn get_last_insns<'a>(cx: &'a Ctx<'_>, block_node: BlockId, same_insn_count: i32) -> &'a [InsnId] {
	let instructions: &[InsnId] = BlockNode::get_instructions(cx, block_node);
	let size = instructions.len();
	&instructions[size - same_insn_count as usize..size]
}

/// Java `private static void insertAtStart(BlockNode block, List<InsnNode> insns)`.
fn insert_at_start(cx: &mut Ctx<'_>, block: BlockId, insns: &[InsnId]) {
	let block_insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();

	let mut new_insn_list: Vec<InsnId> = Vec::with_capacity(insns.len() + block_insns.len());
	new_insn_list.extend_from_slice(insns);
	new_insn_list.extend_from_slice(&block_insns);

	let block_insns = BlockNode::get_instructions_mut(cx, block);
	block_insns.clear();
	block_insns.add_all(new_insn_list);
}

/// Java `private static int getSameLastInsnCount(List<BlockNode> predecessors)`.
fn get_same_last_insn_count(cx: &Ctx<'_>, predecessors: &[BlockId]) -> i32 {
	let mut same_insn_count: i32 = 0;
	loop {
		let mut insn: Option<InsnId> = None;
		for &pred in predecessors {
			let cur_insn = get_insns_from_end(cx, pred, same_insn_count);
			let Some(cur_insn) = cur_insn else {
				return same_insn_count;
			};
			match insn {
				None => insn = Some(cur_insn),
				Some(insn) => {
					if !is_same(cx, insn, cur_insn) {
						return same_insn_count;
					}
				}
			}
		}
		same_insn_count = same_insn_count.wrapping_add(1);
	}
}

/// Java `private static boolean isSame(InsnNode insn, InsnNode curInsn)`.
fn is_same(cx: &Ctx<'_>, insn: InsnId, cur_insn: InsnId) -> bool {
	is_insns_equals(cx, insn, cur_insn) && InsnNode::can_reorder(cx, insn)
}

/// Java `private static boolean isInsnsEquals(InsnNode insn, InsnNode otherInsn)`.
fn is_insns_equals(cx: &Ctx<'_>, insn: InsnId, other_insn: InsnId) -> bool {
	if insn == other_insn {
		return true;
	}
	if InsnNode::is_same(cx, insn, other_insn)
		&& same_args(cx, InsnNode::get_result(cx, insn), InsnNode::get_result(cx, other_insn))
	{
		let args_count = InsnNode::get_args_count(cx, insn);
		for i in 0..args_count {
			if !same_args(cx, Some(InsnNode::get_arg(cx, insn, i)), Some(InsnNode::get_arg(cx, other_insn, i))) {
				return false;
			}
		}
		return true;
	}
	false
}

/// Java `private static boolean sameArgs(@Nullable InsnArg arg, @Nullable InsnArg otherArg)`.
fn same_args(cx: &Ctx<'_>, arg: Option<ArgId>, other_arg: Option<ArgId>) -> bool {
	if arg == other_arg {
		return true;
	}
	let (Some(arg), Some(other_arg)) = (arg, other_arg) else {
		return false;
	};
	// arg.getClass().equals(otherArg.getClass())
	if std::mem::discriminant(&cx.body().args[arg].kind) == std::mem::discriminant(&cx.body().args[other_arg].kind) {
		if InsnArg::is_register(cx, arg) {
			return RegisterArg::get_reg_num(cx, arg) == RegisterArg::get_reg_num(cx, other_arg);
		}
		if InsnArg::is_literal(cx, arg) {
			return LiteralArg::get_literal(cx, arg) == LiteralArg::get_literal(cx, other_arg);
		}
		let arg_str = InsnArg::to_jstring(cx, arg);
		let other_str = InsnArg::to_jstring(cx, other_arg);
		jthrow!(JADX_RUNTIME_EXCEPTION, "Unexpected InsnArg types: {} and {}", arg_str, other_str);
	}
	false
}

/// Java `private static InsnNode getInsnsFromEnd(BlockNode block, int number)`.
fn get_insns_from_end(cx: &Ctx<'_>, block: BlockId, number: i32) -> Option<InsnId> {
	let instructions: &[InsnId] = BlockNode::get_instructions(cx, block);
	let insn_count = instructions.len() as i32;
	if insn_count <= number {
		return None;
	}
	Some(instructions[(insn_count - number - 1) as usize])
}

/// Java `private static void computeDominators(MethodNode mth)`.
fn compute_dominators(cx: &mut Ctx<'_>, mth: MethodId) {
	clear_blocks_state(cx, mth);
	dominator_tree::compute(cx, mth);
	mark_loops(cx, mth);
}

/// Java `private static void markLoops(MethodNode mth)`.
fn mark_loops(cx: &mut Ctx<'_>, mth: MethodId) {
	// forEach over blocks and successors: adding flags/attributes doesn't change either list
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		// Every successor that dominates its predecessor is a header of a loop,
		// block -> successor is a back edge.
		let mut sw = LiveWalk::new();
		while let Some(successor) = sw.next(BlockNode::get_successors(cx, block)) {
			if BlockNode::get_doms(cx, block).get_int(BlockNode::get_id(cx, successor)) || block == successor {
				cx.body_mut().blocks[successor].add_a_flag(AFlag::LOOP_START);
				cx.body_mut().blocks[block].add_a_flag(AFlag::LOOP_END);

				// order: java HashSet bucket order (`LoopInfo.loopBlocks` is iterated by its users).
				let loop_blocks: HashSet<BlockId> = block_utils::get_all_paths_blocks(cx, successor, block);
				let loop_: LoopId = cx.body_mut().rare_mut().loops.alloc(LoopInfo::new(successor, block, loop_blocks));
				cx.body_mut().blocks[successor].add_attr_i_jadx_attr_type_t(&a_type::LOOP, loop_);
				cx.body_mut().blocks[block].add_attr_i_jadx_attr_type_t(&a_type::LOOP, loop_);
			}
		}
	}
}

/// Java `block.getAll(AType.LOOP)` as a snapshot of the element IDs (empty list when absent).
fn block_loops(cx: &Ctx<'_>, block: BlockId) -> Vec<LoopId> {
	match cx.body().blocks[block].get_all::<LoopId>(&a_type::LOOP) {
		Some(list) => list.get_ref().get_list().to_vec(),
		None => Vec::new(),
	}
}

/// Java `private static void registerLoops(MethodNode mth)`.
fn register_loops(cx: &mut Ctx<'_>, mth: MethodId) {
	MethodNode::reset_loops(cx, mth);
	// registerLoop doesn't change the block list or the LOOP attribute lists
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		if cx.body().blocks[block].contains_a_flag(AFlag::LOOP_START) {
			for loop_ in block_loops(cx, block) {
				MethodNode::register_loop(cx, mth, loop_);
			}
		}
	}
}

/// Java `Set.containsAll` on two `Set<BlockNode>` (`LoopInfo.loopBlocks`).
fn contains_all(set: &HashSet<BlockId>, other: &HashSet<BlockId>) -> bool {
	other.iter().all(|b| set.contains(b))
}

/// Java `private static void processNestedLoops(MethodNode mth)`.
fn process_nested_loops(cx: &mut Ctx<'_>, mth: MethodId) {
	if MethodNode::get_loops_count(cx, mth) == 0 {
		return;
	}
	// setParentLoop doesn't change the loops list
	let loops: Vec<LoopId> = MethodNode::get_loops(cx, mth).to_vec();
	for &out_loop in loops.iter() {
		for &inner_loop in loops.iter() {
			if out_loop == inner_loop {
				continue;
			}
			if contains_all(LoopInfo::get_loop_blocks(cx, out_loop), LoopInfo::get_loop_blocks(cx, inner_loop)) {
				let parent_loop: Option<LoopId> = LoopInfo::get_parent_loop(cx, inner_loop);
				if let Some(parent_loop) = parent_loop {
					if contains_all(LoopInfo::get_loop_blocks(cx, parent_loop), LoopInfo::get_loop_blocks(cx, out_loop)) {
						LoopInfo::set_parent_loop(cx, out_loop, Some(parent_loop));
						LoopInfo::set_parent_loop(cx, inner_loop, Some(out_loop));
					} else {
						LoopInfo::set_parent_loop(cx, parent_loop, Some(out_loop));
					}
				} else {
					LoopInfo::set_parent_loop(cx, inner_loop, Some(out_loop));
				}
			}
		}
	}
}

/// Java `private static boolean modifyBlocksTree(MethodNode mth)`.
fn modify_blocks_tree(cx: &mut Ctx<'_>, mth: MethodId) -> bool {
	// checkLoops changes the block list only when it returns true
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		if check_loops(cx, mth, block) {
			return true;
		}
	}
	if merge_const_return(cx, mth) {
		return true;
	}
	if code_features_attr::contains(cx.root, mth, CodeFeature::SWITCH) {
		// duplicateSimpleMoveBlock changes the block list only when it returns true
		let mut w = LiveWalk::new();
		while let Some(basic_block) = w.next(live_blocks(cx, mth)) {
			if duplicate_simple_move_block(cx, mth, basic_block) {
				return true;
			}
		}
	}
	split_exit_blocks(cx, mth)
}

/// Java `private static boolean mergeConstReturn(MethodNode mth)`.
fn merge_const_return(cx: &mut Ctx<'_>, mth: MethodId) -> bool {
	if MethodNode::is_void_return(cx.root, mth) {
		return false;
	}
	let mut changed = false;
	let pre_exit_blocks: Vec<BlockId> = MethodNode::get_pre_exit_blocks(cx, mth).to_vec();
	for ret_block in pre_exit_blocks {
		let pred: Option<BlockId> = utils::get_one_list(Some(BlockNode::get_predecessors(cx, ret_block))).copied();
		if let Some(pred) = pred {
			let const_insn: Option<InsnId> =
				utils::get_one_list(Some(BlockNode::get_instructions(cx, pred))).copied();
			if let Some(const_insn) = const_insn {
				if InsnNode::is_const_insn(cx, const_insn) {
					let const_arg = InsnNode::get_result(cx, const_insn);
					let return_insn: Option<InsnId> =
						block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(ret_block)));
					if let Some(return_insn) = return_insn {
						if InsnNode::get_type(cx, return_insn) == InsnType::RETURN {
							let ret_arg = InsnNode::get_arg(cx, return_insn, 0);
							let const_arg = const_arg.expect("NPE: constInsn.getResult() is null");
							if RegisterArg::same_reg(cx, const_arg, ret_arg) {
								merge_const_and_return_blocks(cx, mth, ret_block, pred);
								changed = true;
							}
						}
					}
				}
			}
		}
	}
	if changed {
		remove_marked_blocks(cx, mth);
		if DEBUG_MODS {
			// JAVA: mth.get(DebugModAttr.TYPE).addEvent("Merge const return");
			unreachable!("DEBUG-only (DEBUG_MODS = false): BlockProcessor.java:396");
		}
	}
	changed
}

/// Java `private static void mergeConstAndReturnBlocks(MethodNode mth, BlockNode retBlock, BlockNode pred)`.
fn merge_const_and_return_blocks(cx: &mut Ctx<'_>, mth: MethodId, ret_block: BlockId, pred: BlockId) {
	let ret_insns: Vec<InsnId> = BlockNode::get_instructions(cx, ret_block).to_vec();
	BlockNode::get_instructions_mut(cx, pred).add_all(ret_insns);
	copy_block_attributes_from(cx, pred, ret_block);
	block_splitter::remove_connection(cx, pred, ret_block);
	BlockNode::get_instructions_mut(cx, ret_block).clear();
	cx.body_mut().blocks[ret_block].add_a_flag(AFlag::REMOVE);
	let exit_block: BlockId = MethodNode::get_exit_block(cx, mth).expect("NPE: MethodNode.getExitBlock() is null");
	block_splitter::remove_connection(cx, ret_block, exit_block);
	block_splitter::connect(cx, pred, exit_block);
	BlockNode::update_clean_successors(cx, pred);
}

/// Java `private static boolean independentBlockTreeMod(MethodNode mth)`.
fn independent_block_tree_mod(cx: &mut Ctx<'_>, mth: MethodId) -> bool {
	let mut changed = false;
	// deduplicateBlockInsns doesn't change the block list
	let mut w = LiveWalk::new();
	while let Some(basic_block) = w.next(live_blocks(cx, mth)) {
		if deduplicate_block_insns(cx, mth, basic_block) {
			changed = true;
		}
	}
	if block_exception_handler::process(cx, mth) {
		changed = true;
	}
	// Java iterates the same (live) list object again, after BlockExceptionHandler.process;
	// removeEmptyBlock doesn't change the block list.
	let mut w = LiveWalk::new();
	while let Some(basic_block) = w.next(live_blocks(cx, mth)) {
		if block_splitter::remove_empty_block(cx, basic_block) {
			changed = true;
		}
	}
	if block_splitter::remove_empty_detached_blocks(cx, mth) {
		changed = true;
	}
	changed
}

/// Duplicate block if it contains only one 'move' insn and all predecessors are 'switch' and 'if'.
/// This will help to resolve switch cases order and fallthrough detection
/// because such move blocks can be deduplicated by compiler.
///
/// Java `private static boolean duplicateSimpleMoveBlock(MethodNode mth, BlockNode block)`.
fn duplicate_simple_move_block(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId) -> bool {
	let insns_len = BlockNode::get_instructions(cx, block).len();
	if insns_len == 1 && BlockNode::get_successors(cx, block).len() == 1 {
		let insn: InsnId = BlockNode::get_instructions(cx, block)[0];
		if InsnNode::get_type(cx, insn) == InsnType::MOVE {
			let preds: Vec<BlockId> = BlockNode::get_predecessors(cx, block).to_vec();
			let pred_size = preds.len();
			if pred_size >= 3 && only_switch_and_if_in_last_insns(cx, &preds) {
				// confirmed, duplicate block
				let successor: BlockId = BlockNode::get_successors(cx, block)[0];
				let preds_copy: Vec<BlockId> = preds;
				for i in 1..pred_size {
					let pred = preds_copy[i];
					let new_block: BlockId = block_splitter::start_new_block(cx, mth, -1);
					cx.body_mut().blocks[new_block].add_a_flag(AFlag::SYNTHETIC);
					// copyWithoutSsa doesn't change `block`'s instruction list
					let old_insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
					for old_insn in old_insns {
						let copy_insn: InsnId = InsnNode::copy_without_ssa(cx, old_insn);
						cx.body_mut().insns[copy_insn].add_a_flag(AFlag::SYNTHETIC);
						BlockNode::get_instructions_mut(cx, new_block).add(copy_insn);
					}
					copy_block_attributes_from(cx, new_block, block);
					block_splitter::replace_connection(cx, pred, block, new_block);
					block_splitter::connect(cx, new_block, successor);
				}
				return true;
			}
		}
	}
	false
}

/// Java `private static boolean onlySwitchAndIfInLastInsns(List<BlockNode> preds)`.
fn only_switch_and_if_in_last_insns(cx: &Ctx<'_>, preds: &[BlockId]) -> bool {
	let mut has_switch = false;
	let mut has_if = false;
	for &pred in preds {
		let last_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(pred)));
		let Some(last_insn) = last_insn else {
			return false;
		};
		let insn_type = InsnNode::get_type(cx, last_insn);
		match insn_type {
			InsnType::SWITCH => {
				has_switch = true;
			}
			InsnType::IF => {
				has_if = true;
			}
			_ => return false,
		}
	}
	has_switch && has_if
}

/// Java `private static boolean simplifyLoopEnd(MethodNode mth, LoopInfo loop)`.
fn simplify_loop_end(cx: &mut Ctx<'_>, mth: MethodId, loop_: LoopId) -> bool {
	let loop_end: BlockId = LoopInfo::get_end(cx, loop_);
	if BlockNode::get_successors(cx, loop_end).len() <= 1 {
		return false;
	}
	// make loop end a simple path block
	let new_loop_end: BlockId = block_splitter::start_new_block(cx, mth, -1);
	cx.body_mut().blocks[new_loop_end].add_a_flag(AFlag::SYNTHETIC);
	cx.body_mut().blocks[new_loop_end].add_a_flag(AFlag::LOOP_END);
	let loop_start: BlockId = LoopInfo::get_start(cx, loop_);
	block_splitter::replace_connection(cx, loop_end, loop_start, new_loop_end);
	block_splitter::connect(cx, new_loop_end, loop_start);
	if DEBUG_MODS {
		// JAVA: mth.get(DebugModAttr.TYPE).addEvent("Simplify loop end");
		unreachable!("DEBUG-only (DEBUG_MODS = false): BlockProcessor.java:508");
	}
	true
}

/// Java `private static boolean checkLoops(MethodNode mth, BlockNode block)`.
fn check_loops(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId) -> bool {
	if !cx.body().blocks[block].contains_a_flag(AFlag::LOOP_START) {
		return false;
	}
	// each call below returns true right after changing the graph
	let loops: Vec<LoopId> = block_loops(cx, block);
	let loops_count = loops.len();
	if loops_count == 0 {
		return false;
	}
	for &loop_ in loops.iter() {
		if insert_blocks_for_break(cx, mth, loop_) {
			return true;
		}
	}
	if loops_count > 1 && split_loops(cx, mth, block, &loops) {
		return true;
	}
	if loops_count == 1 {
		let loop_ = loops[0];
		return insert_blocks_for_continue(cx, mth, loop_)
			|| insert_pre_header(cx, mth, loop_)
			|| simplify_loop_end(cx, mth, loop_);
	}
	false
}

/// Insert simple path block before loop header
///
/// Java `private static boolean insertPreHeader(MethodNode mth, LoopInfo loop)`.
fn insert_pre_header(cx: &mut Ctx<'_>, mth: MethodId, loop_: LoopId) -> bool {
	let start: BlockId = LoopInfo::get_start(cx, loop_);
	let preds_count: i32 = (BlockNode::get_predecessors(cx, start).len() as i32).wrapping_sub(1); // don't count back edge
	if preds_count == 1 {
		return false;
	}
	if preds_count == 0 {
		if !cx.body().blocks[start].contains_a_flag(AFlag::MTH_ENTER_BLOCK) {
			let mut msg = JStrBuilder::new();
			msg.append_str("Unexpected block without predecessors: ");
			msg.append(&BlockNode::to_jstring(cx, start));
			cx.root.arenas.methods[mth].notification_attr_node.add_warn_comment_string(msg.build());
		}
		let new_enter_block: BlockId = block_splitter::start_new_block(cx, mth, -1);
		cx.body_mut().blocks[new_enter_block].add_a_flag(AFlag::SYNTHETIC);
		cx.body_mut().blocks[new_enter_block].add_a_flag(AFlag::MTH_ENTER_BLOCK);
		MethodNode::set_enter_block(cx, mth, new_enter_block);
		cx.body_mut().blocks[start].remove_a_flag(AFlag::MTH_ENTER_BLOCK);
		block_splitter::connect(cx, new_enter_block, start);
	} else {
		// multiple predecessors
		let pre_header: BlockId = block_splitter::start_new_block(cx, mth, -1);
		cx.body_mut().blocks[pre_header].add_a_flag(AFlag::SYNTHETIC);
		let loop_end: BlockId = LoopInfo::get_end(cx, loop_);
		let preds: Vec<BlockId> = BlockNode::get_predecessors(cx, start).to_vec();
		for pred in preds {
			if pred != loop_end {
				block_splitter::replace_connection(cx, pred, start, pre_header);
			}
		}
		block_splitter::connect(cx, pre_header, start);
	}
	if DEBUG_MODS {
		// JAVA: mth.get(DebugModAttr.TYPE).addEvent("Insert loop pre header");
		unreachable!("DEBUG-only (DEBUG_MODS = false): BlockProcessor.java:572");
	}
	true
}

/// Insert additional blocks for possible 'break' insertion
///
/// Java `private static boolean insertBlocksForBreak(MethodNode mth, LoopInfo loop)`.
fn insert_blocks_for_break(cx: &mut Ctx<'_>, mth: MethodId, loop_: LoopId) -> bool {
	let mut change = false;
	// getExitEdges() builds a new list
	let edges: Vec<Edge> = LoopInfo::get_exit_edges(cx, loop_).into_items();
	if !edges.is_empty() {
		for edge in edges.iter() {
			let target: BlockId = edge.get_target();
			let source: BlockId = edge.get_source();
			if !cx.body().blocks[target].contains_a_flag(AFlag::SYNTHETIC)
				&& !cx.body().blocks[source].contains_a_flag(AFlag::SYNTHETIC)
			{
				block_splitter::insert_block_between(cx, mth, source, target);
				change = true;
			}
		}
	}
	if DEBUG_MODS && change {
		// JAVA: mth.get(DebugModAttr.TYPE).addEvent("Insert loop break blocks");
		unreachable!("DEBUG-only (DEBUG_MODS = false): BlockProcessor.java:594");
	}
	change
}

/// Insert additional blocks for possible 'continue' insertion
///
/// Java `private static boolean insertBlocksForContinue(MethodNode mth, LoopInfo loop)`.
fn insert_blocks_for_continue(cx: &mut Ctx<'_>, mth: MethodId, loop_: LoopId) -> bool {
	let loop_end: BlockId = LoopInfo::get_end(cx, loop_);
	let mut change = false;
	if BlockNode::get_predecessors(cx, loop_end).len() > 1 {
		let preds: Vec<BlockId> = BlockNode::get_predecessors(cx, loop_end).to_vec();
		for pred in preds {
			if !cx.body().blocks[pred].contains_a_flag(AFlag::SYNTHETIC) {
				block_splitter::insert_block_between(cx, mth, pred, loop_end);
				change = true;
			}
		}
	}
	if DEBUG_MODS && change {
		// JAVA: mth.get(DebugModAttr.TYPE).addEvent("Insert loop continue block");
		unreachable!("DEBUG-only (DEBUG_MODS = false): BlockProcessor.java:615");
	}
	change
}

/// Java `private static boolean splitLoops(MethodNode mth, BlockNode block, List<LoopInfo> loops)`.
fn split_loops(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId, loops: &[LoopId]) -> bool {
	let mut one_header = true;
	for &loop_ in loops {
		if LoopInfo::get_start(cx, loop_) != block {
			one_header = false;
			break;
		}
	}
	if !one_header {
		return false;
	}
	// several back edges connected to one loop header => make additional block
	let start_offset = BlockNode::get_start_offset(cx, block);
	let new_loop_end: BlockId = block_splitter::start_new_block(cx, mth, start_offset);
	cx.body_mut().blocks[new_loop_end].add_a_flag(AFlag::SYNTHETIC);
	connect(cx, new_loop_end, block);
	for &la in loops {
		let la_end = LoopInfo::get_end(cx, la);
		block_splitter::replace_connection(cx, la_end, block, new_loop_end);
	}
	if DEBUG_MODS {
		// JAVA: mth.get(DebugModAttr.TYPE).addEvent("Split loops");
		unreachable!("DEBUG-only (DEBUG_MODS = false): BlockProcessor.java:639");
	}
	true
}

/// Java `private static boolean splitExitBlocks(MethodNode mth)`.
fn split_exit_blocks(cx: &mut Ctx<'_>, mth: MethodId) -> bool {
	let mut changed = false;
	// splitReturn/splitThrow reconnect predecessors of the pre-exit blocks to new blocks, which are
	// not connected to the exit block here: the exit block's predecessor list doesn't change.
	let pre_exit_blocks: Vec<BlockId> = MethodNode::get_pre_exit_blocks(cx, mth).to_vec();
	for pre_exit_block in pre_exit_blocks {
		if split_return(cx, mth, pre_exit_block) {
			changed = true;
		} else if split_throw(cx, mth, pre_exit_block) {
			changed = true;
		}
	}
	if changed {
		update_exit_block_connections(cx, mth);
		if DEBUG_MODS {
			// JAVA: mth.get(DebugModAttr.TYPE).addEvent("Split exit block");
			unreachable!("DEBUG-only (DEBUG_MODS = false): BlockProcessor.java:656");
		}
	}
	changed
}

/// Java `private static void updateExitBlockConnections(MethodNode mth)`.
fn update_exit_block_connections(cx: &mut Ctx<'_>, mth: MethodId) {
	let exit_block: BlockId = MethodNode::get_exit_block(cx, mth).expect("NPE: MethodNode.getExitBlock() is null");
	block_splitter::remove_predecessors(cx, exit_block);
	// connect doesn't change the block list
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		if block != exit_block
			&& BlockNode::get_successors(cx, block).is_empty()
			&& !cx.body().blocks[block].contains_a_flag(AFlag::REMOVE)
		{
			block_splitter::connect(cx, block, exit_block);
		}
	}
}

/// Splice return block if several predecessors presents
///
/// Java `private static boolean splitReturn(MethodNode mth, BlockNode returnBlock)`.
fn split_return(cx: &mut Ctx<'_>, mth: MethodId, return_block: BlockId) -> bool {
	if cx.body().blocks[return_block].contains_a_flag(AFlag::SYNTHETIC)
		|| cx.body().blocks[return_block].contains_a_flag(AFlag::ORIG_RETURN)
		|| cx.body().blocks[return_block].contains_i_jadx_attr_type(&a_type::EXC_HANDLER)
	{
		return false;
	}
	let preds: Vec<BlockId> = BlockNode::get_predecessors(cx, return_block).to_vec();
	if preds.len() < 2 {
		return false;
	}
	let return_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(return_block)));
	let Some(return_insn) = return_insn else {
		return false;
	};
	if InsnNode::get_args_count(cx, return_insn) == 1
		&& BlockNode::get_instructions(cx, return_block).len() == 1
		&& !is_arg_assign_in_pred(cx, &preds, InsnNode::get_arg(cx, return_insn, 0))
	{
		return false;
	}

	let mut first = true;
	// new ArrayList<>(preds)
	for pred in preds {
		if first {
			cx.body_mut().blocks[return_block].add_a_flag(AFlag::ORIG_RETURN);
			first = false;
		} else {
			let new_ret_block: BlockId = block_splitter::start_new_block(cx, mth, -1);
			cx.body_mut().blocks[new_ret_block].add_a_flag(AFlag::SYNTHETIC);
			cx.body_mut().blocks[new_ret_block].add_a_flag(AFlag::RETURN);
			// copyWithoutSsa doesn't change `returnBlock`'s instruction list
			let old_insns: Vec<InsnId> = BlockNode::get_instructions(cx, return_block).to_vec();
			for old_insn in old_insns {
				let copy_insn: InsnId = InsnNode::copy_without_ssa(cx, old_insn);
				cx.body_mut().insns[copy_insn].add_a_flag(AFlag::SYNTHETIC);
				BlockNode::get_instructions_mut(cx, new_ret_block).add(copy_insn);
			}
			block_splitter::replace_connection(cx, pred, return_block, new_ret_block);
		}
	}
	true
}

/// Java `private static boolean splitThrow(MethodNode mth, BlockNode exitBlock)`.
fn split_throw(cx: &mut Ctx<'_>, mth: MethodId, exit_block: BlockId) -> bool {
	if cx.body().blocks[exit_block].contains_a_flag(AFlag::IGNORE_THROW_SPLIT) {
		return false;
	}
	let preds: Vec<BlockId> = BlockNode::get_predecessors(cx, exit_block).to_vec();
	if preds.len() < 2 {
		return false;
	}
	let throw_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(exit_block)));
	let throw_insn: InsnId = match throw_insn {
		Some(t) if InsnNode::get_type(cx, t) == InsnType::THROW => t,
		_ => return false,
	};
	// split only for several exception handlers
	// traverse predecessors to exception handler
	let mut handlers_map: HashMap<BlockId, AttrRef<ExcHandlerAttr>> = HashMap::with_capacity(preds.len());
	// order: never iterated (add/size only); an `IdBitSet` measured neutral here (W14), so it stays.
	let mut handlers: HashSet<BlockId> = HashSet::with_capacity(preds.len());
	// visitPredecessorsUntil doesn't change the predecessor list
	for &pred in preds.iter() {
		block_utils::visit_predecessors_until(cx, mth, pred, |cx, block| {
			let exc_handler_attr: Option<AttrRef<ExcHandlerAttr>> =
				cx.body().blocks[block].get::<ExcHandlerAttr>(&a_type::EXC_HANDLER);
			let Some(exc_handler_attr) = exc_handler_attr else {
				return false;
			};
			let handler: HandlerId = exc_handler_attr.get_ref().get_handler();
			// List<BlockNode>.contains -> BlockNode.equals
			let correct_handler = ExceptionHandler::get_blocks(cx, handler)
				.iter()
				.any(|&b| BlockNode::java_equals(cx, block, b));
			if correct_handler && is_arg_assign_in_pred(cx, &[block], InsnNode::get_arg(cx, throw_insn, 0)) {
				handlers_map.insert(pred, exc_handler_attr.clone());
				handlers.add(block);
			}
			correct_handler
		});
	}
	if handlers.len() == 1 {
		cx.body_mut().blocks[exit_block].add_a_flag(AFlag::IGNORE_THROW_SPLIT);
		return false;
	}

	let mut first = true;
	// new ArrayList<>(preds): re-read, the list is unchanged since `preds` was taken
	let preds_copy: Vec<BlockId> = BlockNode::get_predecessors(cx, exit_block).to_vec();
	for pred in preds_copy {
		if first {
			first = false;
		} else {
			let new_throw_block: BlockId = block_splitter::start_new_block(cx, mth, -1);
			cx.body_mut().blocks[new_throw_block].add_a_flag(AFlag::SYNTHETIC);
			// copyWithoutSsa doesn't change `exitBlock`'s instruction list
			let old_insns: Vec<InsnId> = BlockNode::get_instructions(cx, exit_block).to_vec();
			for old_insn in old_insns {
				let copy_insn: InsnId = InsnNode::copy_without_ssa(cx, old_insn);
				cx.body_mut().insns[copy_insn].add_a_flag(AFlag::SYNTHETIC);
				BlockNode::get_instructions_mut(cx, new_throw_block).add(copy_insn);
			}
			copy_block_attributes_from(cx, new_throw_block, exit_block);
			let exc_handler_attr: Option<AttrRef<ExcHandlerAttr>> = handlers_map.get(&pred).cloned();
			if let Some(exc_handler_attr) = exc_handler_attr {
				let handler: HandlerId = exc_handler_attr.get_ref().get_handler();
				ExceptionHandler::add_block(cx, handler, new_throw_block);
			}
			block_splitter::replace_connection(cx, pred, exit_block, new_throw_block);
		}
	}
	true
}

/// Java `private static boolean isArgAssignInPred(List<BlockNode> preds, InsnArg arg)`.
fn is_arg_assign_in_pred(cx: &Ctx<'_>, preds: &[BlockId], arg: ArgId) -> bool {
	if InsnArg::is_register(cx, arg) {
		let reg_num = RegisterArg::get_reg_num(cx, arg);
		for &pred in preds {
			for &insn_node in BlockNode::get_instructions(cx, pred) {
				let result = InsnNode::get_result(cx, insn_node);
				if let Some(result) = result {
					if RegisterArg::get_reg_num(cx, result) == reg_num {
						return true;
					}
				}
			}
		}
	}
	false
}

/// Java `public static void removeMarkedBlocks(MethodNode mth)`.
pub fn remove_marked_blocks(cx: &mut Ctx<'_>, mth: MethodId) {
	let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
	// ArrayList.removeIf: the predicate runs on every element in order (with its side effects)
	// before anything is removed.
	let blocks: Vec<BlockId> = basic_blocks(cx, mth);
	let mut remove_marks: Vec<bool> = Vec::with_capacity(blocks.len());
	for block in blocks {
		let mut remove = false;
		if cx.body().blocks[block].contains_a_flag(AFlag::REMOVE) {
			if !BlockNode::get_predecessors(cx, block).is_empty() || !BlockNode::get_successors(cx, block).is_empty() {
				tracing::warn!(
					"Block {} not deleted, method: {}",
					BlockNode::to_jstring(cx, block),
					MethodNode::to_jstring(cx.root, mth)
				);
			} else {
				let try_block_attr: Option<TryBlockId> =
					cx.body().blocks[block].get::<TryBlockId>(&a_type::TRY_BLOCK).map(|a| *a.get());
				if let Some(try_block_attr) = try_block_attr {
					TryCatchBlockAttr::remove_block(cx, try_block_attr, block);
				}
				remove = true;
			}
		}
		remove_marks.push(remove);
	}
	let mut marks = remove_marks.into_iter();
	let removed = MethodNode::get_basic_blocks_mut(cx, mth)
		.expect("NPE: MethodNode.getBasicBlocks() is null")
		.remove_if(|_| marks.next().expect("removeIf: block list changed"));
	if removed {
		MethodNode::update_block_positions(cx, mth);
	}
}

/// Java `private static void removeUnreachableBlocks(MethodNode mth)`.
fn remove_unreachable_blocks(cx: &mut Ctx<'_>, mth: MethodId) {
	let mut to_remove: LinkedHashSet<BlockId> = LinkedHashSet::default();
	// computeUnreachableFromBlock doesn't change the block list
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		compute_unreachable_from_block(cx, &mut to_remove, block, mth);
	}
	let to_remove: Vec<BlockId> = to_remove.iter().copied().collect();
	remove_from_method(cx, &to_remove, mth);
}

/// Java `public static void removeUnreachableBlock(BlockNode blockToRemove, MethodNode mth)`.
pub fn remove_unreachable_block(cx: &mut Ctx<'_>, block_to_remove: BlockId, mth: MethodId) {
	let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
	let mut to_remove: LinkedHashSet<BlockId> = LinkedHashSet::default();
	compute_unreachable_from_block(cx, &mut to_remove, block_to_remove, mth);
	let to_remove: Vec<BlockId> = to_remove.iter().copied().collect();
	remove_from_method(cx, &to_remove, mth);
}

/// Java `private static void computeUnreachableFromBlock(Set<BlockNode> toRemove, BlockNode block, MethodNode mth)`.
fn compute_unreachable_from_block(
	cx: &mut Ctx<'_>,
	to_remove: &mut LinkedHashSet<BlockId>,
	block: BlockId,
	mth: MethodId,
) {
	if BlockNode::get_predecessors(cx, block).is_empty() && Some(block) != MethodNode::get_enter_block(cx, mth) {
		let enter_block = MethodNode::get_enter_block(cx, mth);
		block_splitter::collect_successors(cx, block, enter_block, to_remove);
	}
}

/// Java `private static void removeFromMethod(Set<BlockNode> toRemove, MethodNode mth)`.
/// `to_remove` holds the set's elements in its iteration order.
fn remove_from_method(cx: &mut Ctx<'_>, to_remove: &[BlockId], mth: MethodId) {
	if to_remove.is_empty() {
		return;
	}

	let not_empty_blocks: i64 =
		to_remove.iter().filter(|&&block| !BlockNode::get_instructions(cx, block).is_empty()).count() as i64;
	if not_empty_blocks != 0 {
		let insns_count: i32 = to_remove
			.iter()
			.fold(0i32, |acc, &block| acc.wrapping_add(BlockNode::get_instructions(cx, block).len() as i32));
		let mut msg = JStrBuilder::new();
		msg.append_str("Unreachable blocks removed: ");
		msg.append_str(&not_empty_blocks.to_string());
		msg.append_str(", instructions: ");
		msg.append_str(&insns_count.to_string());
		cx.root.arenas.methods[mth].notification_attr_node.add_warn_comment_string(msg.build());
	}

	for &block in to_remove {
		block_splitter::detach_block(cx, block);
	}
	// removeAll: Set.contains -> BlockNode.equals/hashCode (cid), one-to-one with the ID in a body
	MethodNode::get_basic_blocks_mut(cx, mth)
		.expect("NPE: MethodNode.getBasicBlocks() is null")
		.remove_if(|b| to_remove.contains(b));
	MethodNode::update_block_positions(cx, mth);
}

/// Java `private static void clearBlocksState(MethodNode mth)`.
fn clear_blocks_state(cx: &mut Ctx<'_>, mth: MethodId) {
	// forEach: nothing here changes the block list
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		cx.body_mut().blocks[block].remove_i_jadx_attr_type(&a_type::LOOP);
		cx.body_mut().blocks[block].remove_a_flag(AFlag::LOOP_START);
		cx.body_mut().blocks[block].remove_a_flag(AFlag::LOOP_END);
		// BlockNode.doms is `Option<BitSet>` (overrides.tsv, PORTING.md rule 14b): the setter takes Option
		BlockNode::set_doms(cx, block, None);
		BlockNode::set_i_dom(cx, block, None);
		BlockNode::set_dom_frontier(cx, block, None);
		BlockNode::get_dominates_on_mut(cx, block).clear();
	}
}

/// Java `DebugModAttr.TYPE`: `IJadxAttrType.create("DebugModAttr")`.
static DEBUG_MOD_ATTR_TYPE: LazyLock<AttrTypeKey> = LazyLock::new(|| create_string(JStr::from("DebugModAttr")));

/// Java `private static final class DebugModAttr implements IJadxAttribute`.
struct DebugModAttr {
	/// Java `private final Map<String, Integer> statMap = new HashMap<>();`
	stat_map: HashMap<JStr, i32>,
	/// Non-Java field: identity hash read by the un-overridden `Object.toString()`.
	java_identity: ObjectIdentity,
}

crate::java_object!(DebugModAttr, "jadx.core.dex.visitors.blocks.BlockProcessor$DebugModAttr", identity = java_identity);

impl DebugModAttr {
	/// Implicit constructor (field initializer).
	fn new() -> DebugModAttr {
		DebugModAttr { stat_map: HashMap::new(), java_identity: ObjectIdentity::new() }
	}

	/// Java `public void addEvent(String name)`: `statMap.merge(name, 1, Integer::sum)`.
	fn add_event(&mut self, name: JStr) {
		match self.stat_map.get_mut(&name) {
			Some(v) => *v = v.wrapping_add(1),
			None => {
				self.stat_map.insert(name, 1);
			}
		}
	}

	/// Java `public String formatStats()`: entries in HashMap order, `" " + key + ": " + value`,
	/// joined by `"\n"`.
	fn format_stats(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		for (i, (key, value)) in self.stat_map.iter().enumerate() {
			if i > 0 {
				sb.append_str("\n");
			}
			sb.append_str(" ");
			sb.append(key);
			sb.append_str(": ");
			sb.append_str(&value.to_string());
		}
		sb.build()
	}
}

impl IJadxAttribute for DebugModAttr {
	/// Java `@Override public IJadxAttrType<DebugModAttr> getAttrType()`: `return TYPE;`.
	fn get_attr_type(&self) -> AttrTypeKey {
		*DEBUG_MOD_ATTR_TYPE
	}
}

impl Attr for DebugModAttr {

	fn trace(&self, _m: &mut crate::ir::sweep::Marker) {}
	/// No `toString` / `toAttrString` override: Java's `Object.toString()`.
	fn to_attr_string_cx(&self, _cx: &Ctx<'_>) -> JStr {
		// JAVA-NONDET: Object.toString() prints the identity hash
		object::object_to_string(self)
	}
}
