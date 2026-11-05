// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/blocks/BlockSplitter.java

use std::collections::VecDeque;
use std::sync::LazyLock;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::attr_list::AttrList;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::jump_info::JumpInfo;
use crate::core::dex::attributes::nodes::tmp_edge_attr::TmpEdgeAttr;
use crate::core::dex::instructions::args::insn_arg::InsnArgKind;
use crate::core::dex::instructions::if_node::IfNode;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::target_insn_node::TargetInsnNode;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::trycatch::catch_attr::CatchAttr;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::visitors::abstract_visitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::utils::block_utils;
use crate::core::utils::block_utils::LiveWalk;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{AttrRef, BlockId, ClassId, HandlerId, InsnId, MethodId, Shared};
use crate::java::util::{EnumSet, HashMap, LinkedHashSet};
use crate::java::{JList, JResult, JStr, JavaObject};
use crate::jthrow;

/// Java:
/// ```java
/// public class BlockSplitter extends AbstractVisitor
/// ```
///
/// Value class (TYPES.tsv scope `value`, identity equality): no fields. Static methods are module
/// free functions; the inherited `AbstractVisitor` members delegate to `abstract_visitor`.
pub struct BlockSplitter;

crate::java_object!(BlockSplitter, "jadx.core.dex.visitors.blocks.BlockSplitter");

/// Java `private static final Set<InsnType> SEPARATE_INSNS = EnumSet.of(...)`.
/// Leave these instructions alone in the block node
static SEPARATE_INSNS: LazyLock<EnumSet<InsnType>> = LazyLock::new(|| {
	let mut s = EnumSet::none_of();
	s.add(InsnType::RETURN);
	s.add(InsnType::IF);
	s.add(InsnType::SWITCH);
	s.add(InsnType::MONITOR_ENTER);
	s.add(InsnType::MONITOR_EXIT);
	s.add(InsnType::THROW);
	s.add(InsnType::MOVE_EXCEPTION);
	s
});

/// Java `public static boolean isSeparate(InsnType insnType)`.
pub fn is_separate(insn_type: InsnType) -> bool {
	SEPARATE_INSNS.contains(insn_type)
}

/// Java `private static final Set<InsnType> SPLIT_WITHOUT_CONNECT = EnumSet.of(...)`.
/// Split without connecting to the next block
static SPLIT_WITHOUT_CONNECT: LazyLock<EnumSet<InsnType>> = LazyLock::new(|| {
	let mut s = EnumSet::none_of();
	s.add(InsnType::RETURN);
	s.add(InsnType::THROW);
	s.add(InsnType::GOTO);
	s.add(InsnType::IF);
	s.add(InsnType::SWITCH);
	s.add(InsnType::JAVA_JSR);
	s.add(InsnType::JAVA_RET);
	s
});

impl BlockSplitter {
	/// Implicit default constructor.
	pub fn new() -> BlockSplitter {
		BlockSplitter
	}

	/// Java `@Override public void visit(MethodNode mth)` (OVERLOADS.tsv: `visit_method_node`).
	/// The Java override declares no checked exception; the trait impl wraps it in `Ok`.
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		if MethodNode::is_no_code(cx.root, mth) {
			return;
		}
		let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
		MethodNode::init_basic_blocks(cx, mth);
		let blocks_map: HashMap<i32, BlockId> = split_basic_blocks(cx, mth);
		setup_connections_from_jumps(cx, mth, &blocks_map);
		init_blocks_in_target_nodes(cx, mth);

		expand_move_multi(cx, mth);
		if cx.root.arenas.methods[mth].contains_a_flag(AFlag::RESOLVE_JAVA_JSR) {
			crate::core::dex::visitors::blocks::resolve_java_jsr::process(cx, mth);
		}

		remove_jump_attr(cx, mth);
		remove_insns(cx, mth);
		remove_empty_detached_blocks(cx, mth);
		// mth.getBasicBlocks().removeIf(BlockSplitter::removeEmptyBlock):
		// ArrayList.removeIf evaluates the predicate for every element in order before removing;
		// removeEmptyBlock never changes the method block list, so the results are computed first.
		let mut to_remove: Vec<bool> = Vec::with_capacity(live_blocks(cx, mth).len());
		let mut w = LiveWalk::new();
		while let Some(block) = w.next(live_blocks(cx, mth)) {
			to_remove.push(remove_empty_block(cx, block));
		}
		remove_by_flags(MethodNode::get_basic_blocks_mut(cx, mth).expect("NPE: mth.getBasicBlocks()"), &to_remove);

		add_temp_connections_for_exc_handlers(cx, mth, &blocks_map);
		setup_exit_connections(cx, mth);

		MethodNode::update_block_positions(cx, mth);
		MethodNode::unload_insn_arr(cx, mth);
	}

	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	/// PORTING.md: `abstract_visitor::get_name(self)` = `JStr::from(self.java_simple_name())`.
	pub fn get_name(&self) -> JStr {
		abstract_visitor::get_name(self)
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		abstract_visitor::to_jstring(self)
	}
}

impl Default for BlockSplitter {
	fn default() -> Self {
		BlockSplitter::new()
	}
}

impl IDexTreeVisitor for BlockSplitter {
	fn get_name(&self) -> JStr {
		BlockSplitter::get_name(self)
	}

	/// Inherited `AbstractVisitor.init(RootNode)`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		abstract_visitor::init(root)
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		abstract_visitor::visit_class_node(cx, cls)
	}

	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		BlockSplitter::visit_method_node(self, cx, mth);
		Ok(())
	}
}

// ---- local helpers (list access on live owner lists) ----

/// Snapshot of `mth.getBasicBlocks()` for for-each loops whose body never changes that list.
fn basic_blocks(cx: &Ctx<'_>, mth: MethodId) -> Vec<BlockId> {
	live_blocks(cx, mth).to_vec()
}

/// The live `mth.getBasicBlocks()` list, for `LiveWalk` index loops whose body doesn't change
/// it (24f C1; each site says why).
fn live_blocks<'a>(cx: &'a Ctx<'_>, mth: MethodId) -> &'a [BlockId] {
	MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()")
}

/// `ArrayList.removeIf` with predicate results computed beforehand (one flag per element, in order).
fn remove_by_flags<T>(list: &mut JList<T>, flags: &[bool]) -> bool {
	let mut k: usize = 0;
	list.remove_if(|_| {
		let hit = flags[k];
		k += 1;
		hit
	})
}

/// Java `List<BlockNode>.contains(o)` (uses `BlockNode.equals`).
fn list_contains(cx: &Ctx<'_>, list: &[BlockId], o: BlockId) -> bool {
	list.iter().any(|&b| BlockNode::java_equals(cx, o, b))
}

/// Java `owner.getSuccessors().remove(o)` (`List.remove(Object)`, `BlockNode.equals`).
fn successors_remove(cx: &mut Ctx<'_>, owner: BlockId, o: BlockId) -> bool {
	let idx = BlockNode::get_successors(cx, owner).iter().position(|&b| BlockNode::java_equals(cx, o, b));
	match idx {
		Some(i) => {
			BlockNode::get_successors_mut(cx, owner).remove_at(i);
			true
		}
		None => false,
	}
}

/// Java `owner.getPredecessors().remove(o)` (`List.remove(Object)`, `BlockNode.equals`).
fn predecessors_remove(cx: &mut Ctx<'_>, owner: BlockId, o: BlockId) -> bool {
	let idx = BlockNode::get_predecessors(cx, owner).iter().position(|&b| BlockNode::java_equals(cx, o, b));
	match idx {
		Some(i) => {
			BlockNode::get_predecessors_mut(cx, owner).remove_at(i);
			true
		}
		None => false,
	}
}

/// Java `insn.getAll(AType.JUMP)` read out as `JumpInfo` values (`Collections.emptyList()` → empty).
fn get_jumps(cx: &Ctx<'_>, insn: InsnId) -> Vec<JumpInfo> {
	let list: Option<AttrRef<AttrList<JumpInfo>>> = cx.body().insns[insn].get_all::<JumpInfo>(&a_type::JUMP);
	match list {
		Some(list) => list.get_ref().get_list().to_vec(),
		None => Vec::new(),
	}
}

/// Java `x instanceof TargetInsnNode`.
fn is_target_insn_node(cx: &Ctx<'_>, insn: InsnId) -> bool {
	matches!(
		cx.body().insns[insn].kind,
		InsnNodeKind::GotoNode(_) | InsnNodeKind::IfNode(_) | InsnNodeKind::SwitchInsn(_) | InsnNodeKind::JsrNode(_)
	)
}

// ---- ported members ----

/// Java `private static Map<Integer, BlockNode> splitBasicBlocks(MethodNode mth)`.
fn split_basic_blocks(cx: &mut Ctx<'_>, mth: MethodId) -> HashMap<i32, BlockId> {
	let enter_block: BlockId = start_new_block(cx, mth, -1);
	cx.body_mut().blocks[enter_block].add_a_flag(AFlag::MTH_ENTER_BLOCK);
	MethodNode::set_enter_block(cx, mth, enter_block);

	let exit_block: BlockId = start_new_block(cx, mth, -1);
	cx.body_mut().blocks[exit_block].add_a_flag(AFlag::MTH_EXIT_BLOCK);
	MethodNode::set_exit_block(cx, mth, exit_block);

	let mut blocks_map: HashMap<i32, BlockId> = HashMap::new();
	let mut cur_block: BlockId = enter_block;
	let mut prev_insn: Option<InsnId> = None;
	let insns: Vec<Option<InsnId>> =
		MethodNode::get_instructions(cx, mth).expect("NPE: mth.getInstructions()").to_vec();
	for insn in insns {
		let Some(insn) = insn else {
			continue;
		};
		if InsnNode::get_type(cx, insn) == InsnType::NOP && cx.body().insns[insn].is_attr_storage_empty() {
			continue;
		}
		let insn_offset: i32 = InsnNode::get_offset(cx, insn);
		match prev_insn {
			None => {
				// first block after method enter block
				cur_block = connect_new_block(cx, mth, cur_block, insn_offset);
			}
			Some(prev) => {
				let prev_type: InsnType = InsnNode::get_type(cx, prev);
				if SPLIT_WITHOUT_CONNECT.contains(prev_type) {
					cur_block = start_new_block(cx, mth, insn_offset);
				} else if is_separate(prev_type)
					|| is_separate(InsnNode::get_type(cx, insn))
					|| cx.body().insns[insn].contains_a_flag(AFlag::TRY_ENTER)
					|| cx.body().insns[prev].contains_a_flag(AFlag::TRY_LEAVE)
					|| cx.body().insns[insn].contains_i_jadx_attr_type(&a_type::EXC_HANDLER)
					|| is_split_by_jump(cx, prev, insn)
					|| is_do_while(cx, &blocks_map, cur_block, insn)
				{
					cur_block = connect_new_block(cx, mth, cur_block, insn_offset);
				}
			}
		}
		blocks_map.insert(insn_offset, cur_block);
		BlockNode::get_instructions_mut(cx, cur_block).add(insn);
		prev_insn = Some(insn);
	}
	blocks_map
}

/// Java `private static void initBlocksInTargetNodes(MethodNode mth)`.
/// Init 'then' and 'else' blocks for 'if' instruction.
fn init_blocks_in_target_nodes(cx: &mut Ctx<'_>, mth: MethodId) {
	// JAVA: mth.getBasicBlocks().forEach(..) — initBlocks does not change the block list.
	// the loop body doesn't change the block list (no blocks added or removed)
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		let last_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(block)));
		if let Some(last_insn) = last_insn {
			if is_target_insn_node(cx, last_insn) {
				TargetInsnNode::init_blocks(cx, last_insn, block);
			}
		}
	}
}

/// Java `static BlockNode connectNewBlock(MethodNode mth, BlockNode block, int offset)`.
pub(crate) fn connect_new_block(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId, offset: i32) -> BlockId {
	let new_block: BlockId = start_new_block(cx, mth, offset);
	connect(cx, block, new_block);
	new_block
}

/// Java `static BlockNode startNewBlock(MethodNode mth, int offset)`.
pub(crate) fn start_new_block(cx: &mut Ctx<'_>, mth: MethodId, offset: i32) -> BlockId {
	let cid: i32 = MethodNode::get_next_block_c_id(cx, mth);
	let pos: i32 = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").len() as i32;
	let block: BlockId = BlockNode::new(cx, cid, pos, offset);
	MethodNode::get_basic_blocks_mut(cx, mth).expect("NPE: mth.getBasicBlocks()").add(block);
	block
}

/// Java `public static void connect(BlockNode from, BlockNode to)`.
pub fn connect(cx: &mut Ctx<'_>, from: BlockId, to: BlockId) {
	if !list_contains(cx, BlockNode::get_successors(cx, from), to) {
		BlockNode::get_successors_mut(cx, from).add(to);
	}
	if !list_contains(cx, BlockNode::get_predecessors(cx, to), from) {
		BlockNode::get_predecessors_mut(cx, to).add(from);
	}
}

/// Java `public static void removeConnection(BlockNode from, BlockNode to)`.
pub fn remove_connection(cx: &mut Ctx<'_>, from: BlockId, to: BlockId) {
	successors_remove(cx, from, to);
	predecessors_remove(cx, to, from);
}

/// Java `public static void removePredecessors(BlockNode block)`.
pub fn remove_predecessors(cx: &mut Ctx<'_>, block: BlockId) {
	// JAVA: for-each over block.getPredecessors(); the body only changes successors lists
	// (also for a self-loop pred), so the live list is walked.
	let mut w = LiveWalk::new();
	while let Some(pred) = w.next(BlockNode::get_predecessors(cx, block)) {
		successors_remove(cx, pred, block);
	}
	BlockNode::get_predecessors_mut(cx, block).clear();
}

/// Java `public static void replaceConnection(BlockNode source, BlockNode oldDest, BlockNode newDest)`.
pub fn replace_connection(cx: &mut Ctx<'_>, source: BlockId, old_dest: BlockId, new_dest: BlockId) {
	remove_connection(cx, source, old_dest);
	connect(cx, source, new_dest);
	replace_target(cx, source, old_dest, new_dest);
}

/// Java `public static BlockNode insertBlockBetween(MethodNode mth, BlockNode source, BlockNode target)`.
pub fn insert_block_between(cx: &mut Ctx<'_>, mth: MethodId, source: BlockId, target: BlockId) -> BlockId {
	let start_offset: i32 = BlockNode::get_start_offset(cx, target);
	let new_block: BlockId = start_new_block(cx, mth, start_offset);
	cx.body_mut().blocks[new_block].add_a_flag(AFlag::SYNTHETIC);
	remove_connection(cx, source, target);
	connect(cx, source, new_block);
	connect(cx, new_block, target);
	replace_target(cx, source, target, new_block);
	BlockNode::update_clean_successors(cx, source);
	BlockNode::update_clean_successors(cx, new_block);
	new_block
}

/// Java `static BlockNode blockSplitTop(MethodNode mth, BlockNode block)`.
pub(crate) fn block_split_top(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId) -> BlockId {
	let start_offset: i32 = BlockNode::get_start_offset(cx, block);
	let new_block: BlockId = start_new_block(cx, mth, start_offset);
	// new ArrayList<>(block.getPredecessors())
	let preds: Vec<BlockId> = BlockNode::get_predecessors(cx, block).to_vec();
	for pred in preds {
		replace_connection(cx, pred, block, new_block);
		BlockNode::update_clean_successors(cx, pred);
	}
	connect(cx, new_block, block);
	BlockNode::update_clean_successors(cx, new_block);
	new_block
}

/// Java `static void copyBlockData(BlockNode from, BlockNode to)`.
pub(crate) fn copy_block_data(cx: &mut Ctx<'_>, from: BlockId, to: BlockId) {
	// JAVA: for-each over from.getInstructions() while adding to to.getInstructions(); every caller
	// passes a freshly created `to`, so the iterated list is not modified.
	let mut w = LiveWalk::new();
	while let Some(insn) = w.next(BlockNode::get_instructions(cx, from)) {
		let copy: InsnId = InsnNode::copy_without_ssa(cx, insn);
		BlockNode::get_instructions_mut(cx, to).add(copy);
	}
	// to.copyAttributesFrom(from): from != to at every call site (see above).
	let (dst, src) = cx.body_mut().blocks.get2_mut(to, from);
	dst.attr_node.copy_attributes_from_attr_node(&src.attr_node);
}

/// Java `static List<BlockNode> copyBlocksTree(MethodNode mth, List<BlockNode> blocks)`.
pub(crate) fn copy_blocks_tree(cx: &mut Ctx<'_>, mth: MethodId, blocks: &[BlockId]) -> JList<BlockId> {
	let mut copy_blocks: JList<BlockId> = JList::with_capacity(blocks.len());
	// Map<BlockNode, BlockNode>: keyed by BlockNode.equals/hashCode, i.e. the final `cid`.
	// Lookup only (never iterated).
	let mut map: HashMap<i32, BlockId> = HashMap::new();
	for &block in blocks {
		let start_offset: i32 = BlockNode::get_start_offset(cx, block);
		let new_block: BlockId = start_new_block(cx, mth, start_offset);
		copy_block_data(cx, block, new_block);
		copy_blocks.add(new_block);
		map.insert(BlockNode::get_c_id(cx, block), new_block);
	}
	for &block in blocks {
		let new_block: BlockId = get_new_block(cx, block, &map);
		let successors: Vec<BlockId> = BlockNode::get_successors(cx, block).to_vec();
		for successor in successors {
			let new_successor: BlockId = get_new_block(cx, successor, &map);
			connect(cx, new_block, new_successor);
		}
	}
	copy_blocks
}

/// Java `private static BlockNode getNewBlock(BlockNode block, Map<BlockNode, BlockNode> map)`.
fn get_new_block(cx: &Ctx<'_>, block: BlockId, map: &HashMap<i32, BlockId>) -> BlockId {
	let new_block: Option<BlockId> = map.get(&BlockNode::get_c_id(cx, block)).copied();
	match new_block {
		Some(b) => b,
		None => jthrow!(
			JADX_RUNTIME_EXCEPTION,
			"Copy blocks tree failed. Missing block for connection: {}",
			BlockNode::to_jstring(cx, block)
		),
	}
}

/// Java `static void replaceTarget(BlockNode source, BlockNode oldTarget, BlockNode newTarget)`.
pub(crate) fn replace_target(cx: &mut Ctx<'_>, source: BlockId, old_target: BlockId, new_target: BlockId) {
	let last_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(source)));
	if let Some(last_insn) = last_insn {
		if is_target_insn_node(cx, last_insn) {
			TargetInsnNode::replace_target_block(cx, last_insn, old_target, new_target);
		}
	}
}

/// Java `private static void setupConnectionsFromJumps(MethodNode mth, Map<Integer, BlockNode> blocksMap)`.
fn setup_connections_from_jumps(cx: &mut Ctx<'_>, mth: MethodId, blocks_map: &HashMap<i32, BlockId>) {
	// the loop body doesn't change the block list (no blocks added or removed)
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		// the loop body doesn't change this block's instruction list
		let mut iw = LiveWalk::new();
		while let Some(insn) = iw.next(BlockNode::get_instructions(cx, block)) {
			let jumps: Vec<JumpInfo> = get_jumps(cx, insn);
			for jump in jumps {
				let src_block: BlockId = get_block(jump.get_src(), blocks_map);
				let this_block: BlockId = get_block(jump.get_dest(), blocks_map);
				connect(cx, src_block, this_block);
			}
		}
	}
}

/// Java `private static void addTempConnectionsForExcHandlers(MethodNode mth, Map<Integer, BlockNode> blocksMap)`.
/// Connect exception handlers to the throw block.
/// This temporary connection is necessary to build close to a final dominator tree.
/// Will be used and removed in `jadx.core.dex.visitors.blocks.BlockExceptionHandler`
fn add_temp_connections_for_exc_handlers(cx: &mut Ctx<'_>, mth: MethodId, blocks_map: &HashMap<i32, BlockId>) {
	if MethodNode::is_no_exception_handlers(cx, mth) {
		return;
	}
	// the loop body doesn't change the block list (no blocks added or removed)
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		// the loop body doesn't change this block's instruction list
		let mut iw = LiveWalk::new();
		while let Some(insn) = iw.next(BlockNode::get_instructions(cx, block)) {
			let catch_attr: Option<AttrRef<CatchAttr>> = cx.body().insns[insn].get::<CatchAttr>(&a_type::EXC_CATCH);
			let Some(catch_attr) = catch_attr else {
				continue;
			};
			let handlers: Vec<HandlerId> = catch_attr.get_ref().get_handlers().to_vec();
			for handler in handlers {
				let handler_block: BlockId = get_block(ExceptionHandler::get_handler_offset(cx, handler), blocks_map);
				if !cx.body().blocks[handler_block].contains_i_jadx_attr_type(&a_type::TMP_EDGE) {
					// only the size and first element are read (no copy needed)
					let preds: &[BlockId] = BlockNode::get_predecessors(cx, block);
					if preds.is_empty() {
						jthrow!(
							JADX_RUNTIME_EXCEPTION,
							"Unexpected missing predecessor for block: {}",
							BlockNode::to_jstring(cx, block)
						);
					}
					let start: BlockId = if preds.len() == 1 { preds[0] } else { block };
					if !list_contains(cx, BlockNode::get_successors(cx, start), handler_block) {
						connect(cx, start, handler_block);
						let attr: AttrRef<dyn Attr> = Shared::new(TmpEdgeAttr::new(start)).upcast(|a| a as _);
						cx.body_mut().blocks[handler_block].add_attr_i_jadx_attribute(attr);
					}
				}
			}
		}
	}
}

/// Java `private static void setupExitConnections(MethodNode mth)`.
fn setup_exit_connections(cx: &mut Ctx<'_>, mth: MethodId) {
	let exit_block: Option<BlockId> = MethodNode::get_exit_block(cx, mth);
	// the loop body doesn't change the block list (no blocks added or removed)
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		if BlockNode::get_successors(cx, block).is_empty() && Some(block) != exit_block {
			connect(cx, block, exit_block.expect("NPE: exitBlock"));
			if block_utils::check_last_insn_type(cx, BlockRef::BlockNode(block), InsnType::RETURN) {
				cx.body_mut().blocks[block].add_a_flag(AFlag::RETURN);
			}
		}
	}
}

/// Java `private static boolean isSplitByJump(InsnNode prevInsn, InsnNode currentInsn)`.
fn is_split_by_jump(cx: &Ctx<'_>, prev_insn: InsnId, current_insn: InsnId) -> bool {
	let p_jumps: Vec<JumpInfo> = get_jumps(cx, prev_insn);
	for jump in p_jumps {
		if jump.get_src() == InsnNode::get_offset(cx, prev_insn) {
			return true;
		}
	}
	let c_jumps: Vec<JumpInfo> = get_jumps(cx, current_insn);
	for jump in c_jumps {
		if jump.get_dest() == InsnNode::get_offset(cx, current_insn) {
			return true;
		}
	}
	false
}

/// Java `private static boolean isDoWhile(Map<Integer, BlockNode> blocksMap, BlockNode curBlock, InsnNode insn)`.
fn is_do_while(cx: &Ctx<'_>, blocks_map: &HashMap<i32, BlockId>, cur_block: BlockId, insn: InsnId) -> bool {
	// split 'do-while' block (last instruction: 'if', target this block)
	if InsnNode::get_type(cx, insn) != InsnType::IF {
		return false;
	}
	// IfNode ifs = (IfNode) insn;
	if !matches!(cx.body().insns[insn].kind, InsnNodeKind::IfNode(_)) {
		panic!("ClassCastException: InsnNode cannot be cast to IfNode");
	}
	// ifs.getTarget(): IfNode overrides GotoNode.getTarget().
	let target_block: Option<BlockId> = blocks_map.get(&IfNode::get_target(cx, insn)).copied();
	target_block == Some(cur_block)
}

/// Java `private static BlockNode getBlock(int offset, Map<Integer, BlockNode> blocksMap)`.
fn get_block(offset: i32, blocks_map: &HashMap<i32, BlockId>) -> BlockId {
	match blocks_map.get(&offset).copied() {
		Some(block) => block,
		None => jthrow!(JADX_RUNTIME_EXCEPTION, "Missing block: {}", offset),
	}
}

/// Java `private static void expandMoveMulti(MethodNode mth)`.
fn expand_move_multi(cx: &mut Ctx<'_>, mth: MethodId) {
	// the loop body doesn't change the block list (no blocks added or removed)
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		// insnsList is the live block.getInstructions(); re-read from the owner each step.
		let mut len: i32 = BlockNode::get_instructions(cx, block).len() as i32;
		let mut i: i32 = 0;
		while i < len {
			let insn: InsnId = BlockNode::get_instructions(cx, block)[i as usize];
			if InsnNode::get_type(cx, insn) == InsnType::MOVE_MULTI {
				let mv_count: i32 = InsnNode::get_args_count(cx, insn) / 2;
				let mut j: i32 = 0;
				while j < mv_count {
					let mv: InsnId = InsnNode::new_insn_type_int(cx, InsnType::MOVE, 1);
					let start_arg: i32 = j.wrapping_mul(2);
					let res_arg = InsnNode::get_arg(cx, insn, start_arg);
					let res_arg = match cx.body().args[res_arg].kind {
						InsnArgKind::RegisterArg(..) => res_arg,
						_ => panic!("ClassCastException: InsnArg cannot be cast to RegisterArg"),
					};
					InsnNode::set_result(cx, mv, Some(res_arg));
					let src_arg = InsnNode::get_arg(cx, insn, start_arg.wrapping_add(1));
					InsnNode::add_arg(cx, mv, src_arg);
					InsnNode::copy_attributes_from_insn_node(cx, mv, insn);
					if j == 0 {
						let offset = InsnNode::get_offset(cx, insn);
						InsnNode::set_offset(cx, mv, offset);
						BlockNode::get_instructions_mut(cx, block).set(i as usize, mv);
					} else {
						BlockNode::get_instructions_mut(cx, block).insert(i.wrapping_add(j) as usize, mv);
					}
					j += 1;
				}
				i = i.wrapping_add(mv_count.wrapping_sub(1));
				len = BlockNode::get_instructions(cx, block).len() as i32;
			}
			i += 1;
		}
	}
}

/// Java `private static void removeJumpAttr(MethodNode mth)`.
fn remove_jump_attr(cx: &mut Ctx<'_>, mth: MethodId) {
	// the loop body doesn't change the block list (no blocks added or removed)
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		// the loop body doesn't change this block's instruction list
		let mut iw = LiveWalk::new();
		while let Some(insn) = iw.next(BlockNode::get_instructions(cx, block)) {
			cx.body_mut().insns[insn].remove_i_jadx_attr_type(&a_type::JUMP);
		}
	}
}

/// Java `private static void removeInsns(MethodNode mth)`.
fn remove_insns(cx: &mut Ctx<'_>, mth: MethodId) {
	// the loop body doesn't change the block list (no blocks added or removed)
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		// block.getInstructions().removeIf(insn -> ..): predicate is read-only; evaluated first.
		let flags: Vec<bool> = BlockNode::get_instructions(cx, block)
			.iter()
			.map(|&insn| {
				if !cx.body().insns[insn].is_attr_storage_empty() {
					return false;
				}
				let insn_type: InsnType = InsnNode::get_type(cx, insn);
				insn_type == InsnType::GOTO || insn_type == InsnType::NOP
			})
			.collect();
		remove_by_flags(BlockNode::get_instructions_mut(cx, block), &flags);
	}
}

/// Java `public static void detachMarkedBlocks(MethodNode mth)`.
pub fn detach_marked_blocks(cx: &mut Ctx<'_>, mth: MethodId) {
	// the loop body doesn't change the block list (no blocks added or removed)
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		if cx.body().blocks[block].contains_a_flag(AFlag::REMOVE) {
			detach_block(cx, block);
		}
	}
}

/// Java `static boolean removeEmptyDetachedBlocks(MethodNode mth)`.
pub(crate) fn remove_empty_detached_blocks(cx: &mut Ctx<'_>, mth: MethodId) -> bool {
	// mth.getBasicBlocks().removeIf(block -> ..): predicate is read-only; evaluated first.
	let flags: Vec<bool> = live_blocks(cx, mth)
		.iter()
		.map(|&block| {
			BlockNode::get_instructions(cx, block).is_empty()
				&& BlockNode::get_predecessors(cx, block).is_empty()
				&& BlockNode::get_successors(cx, block).is_empty()
				&& !cx.body().blocks[block].contains_a_flag(AFlag::MTH_ENTER_BLOCK)
				&& !cx.body().blocks[block].contains_a_flag(AFlag::MTH_EXIT_BLOCK)
		})
		.collect();
	remove_by_flags(MethodNode::get_basic_blocks_mut(cx, mth).expect("NPE: mth.getBasicBlocks()"), &flags)
}

/// Java `static boolean removeEmptyBlock(BlockNode block)`.
pub(crate) fn remove_empty_block(cx: &mut Ctx<'_>, block: BlockId) -> bool {
	if can_remove_block(cx, block) {
		// JAVA: block.getPredecessors().forEach(..): the body never changes block's predecessors
		// (successor != block and pred != block: canRemoveBlock excludes self loops).
		let preds: Vec<BlockId> = BlockNode::get_predecessors(cx, block).to_vec();
		if BlockNode::get_successors(cx, block).len() == 1 {
			let successor: BlockId = BlockNode::get_successors(cx, block)[0];
			for pred in preds {
				successors_remove(cx, pred, block);
				connect(cx, pred, successor);
				replace_target(cx, pred, block, successor);
				BlockNode::update_clean_successors(cx, pred);
			}
			remove_connection(cx, block, successor);
		} else {
			for pred in preds {
				successors_remove(cx, pred, block);
				BlockNode::update_clean_successors(cx, pred);
			}
		}
		cx.body_mut().blocks[block].add_a_flag(AFlag::REMOVE);
		BlockNode::get_successors_mut(cx, block).clear();
		BlockNode::get_predecessors_mut(cx, block).clear();
		return true;
	}
	false
}

/// Java `private static boolean canRemoveBlock(BlockNode block)`.
fn can_remove_block(cx: &Ctx<'_>, block: BlockId) -> bool {
	BlockNode::get_instructions(cx, block).is_empty()
		&& cx.body().blocks[block].is_attr_storage_empty()
		&& BlockNode::get_successors(cx, block).len() <= 1
		&& !BlockNode::get_predecessors(cx, block).is_empty()
		&& !cx.body().blocks[block].contains_a_flag(AFlag::MTH_ENTER_BLOCK)
		&& !cx.body().blocks[block].contains_a_flag(AFlag::MTH_EXIT_BLOCK)
		&& !list_contains(cx, BlockNode::get_successors(cx, block), block) // no self loop
}

/// Java `static void collectSuccessors(BlockNode startBlock, BlockNode methodEnterBlock, Set<BlockNode> toRemove)`.
/// `toRemove` is the caller's `LinkedHashSet<BlockNode>` (BlockProcessor); `methodEnterBlock` is
/// `mth.getEnterBlock()` (nullable field, OWNERSHIP.tsv `Option<BlockId>`).
pub(crate) fn collect_successors(
	cx: &Ctx<'_>,
	start_block: BlockId,
	method_enter_block: Option<BlockId>,
	to_remove: &mut LinkedHashSet<BlockId>,
) {
	// Deque (ArrayDeque): add = addLast, pop = removeFirst, push = addFirst.
	let mut stack: VecDeque<BlockId> = VecDeque::new();
	stack.push_back(start_block);
	while !stack.is_empty() {
		let block: BlockId = stack.pop_front().expect("NoSuchElementException");
		if !to_remove.contains(&block) {
			to_remove.insert(block);
			for &successor in BlockNode::get_successors(cx, block) {
				if Some(successor) != method_enter_block
					&& BlockNode::get_predecessors(cx, successor).iter().all(|p| to_remove.contains(p))
				{
					stack.push_front(successor);
				}
			}
		}
	}
}

/// Java `static void detachBlock(BlockNode block)`.
pub(crate) fn detach_block(cx: &mut Ctx<'_>, block: BlockId) {
	// the loop changes successors lists only (a self-loop pred: `block`'s own successors), never
	// `block`'s predecessors, so the live list is walked
	let mut w = LiveWalk::new();
	while let Some(pred) = w.next(BlockNode::get_predecessors(cx, block)) {
		successors_remove(cx, pred, block);
		BlockNode::update_clean_successors(cx, pred);
	}
	// Read after the loop above: a self-loop pred removed `block` from its own successors.
	// The loop changes predecessors lists only (a self loop is already gone), so walk live.
	let mut w = LiveWalk::new();
	while let Some(successor) = w.next(BlockNode::get_successors(cx, block)) {
		predecessors_remove(cx, successor, block);
	}
	cx.body_mut().blocks[block].add_a_flag(AFlag::REMOVE);
	BlockNode::get_predecessors_mut(cx, block).clear();
	BlockNode::get_successors_mut(cx, block).clear();
}
