// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/blocks/BlockExceptionHandler.java

use std::collections::VecDeque;

use crate::api::plugins::utils::utils;
use crate::core::consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::exc_split_cross_attr::ExcSplitCrossAttr;
use crate::core::dex::attributes::nodes::tmp_edge_attr::TmpEdgeAttr;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg;
use crate::core::dex::instructions::args::named_arg::NamedArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::trycatch::catch_attr::CatchAttr;
use crate::core::dex::trycatch::exc_handler_attr::ExcHandlerAttr;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::trycatch::try_catch_block_attr::TryCatchBlockAttr;
use crate::core::dex::visitors::blocks::block_processor;
use crate::core::dex::visitors::blocks::block_splitter;
use crate::core::dex::visitors::blocks::dominator_tree;
use crate::core::utils::block_utils;
use crate::core::utils::blocks::block_set::BlockSet;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::insn_remover::InsnRemover;
use crate::core::utils::list_utils;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{ArgId, AttrRef, BlockId, ClassInfoId, HandlerId, InsnId, MethodId, TryBlockId};
use crate::java::util::HashMap;
use crate::java;
use crate::java::{JList, JStr, JavaHash};
use crate::jthrow;

// Java `public class BlockExceptionHandler`: only static members, so the class is a namespace and
// every method is a free function in this module.
// `private static final Logger LOG` -> `tracing` (only used under DEBUG_EXC_HANDLERS = false).

// ---------------------------------------------------------------------------------------------
// Local helpers (not Java members)
// ---------------------------------------------------------------------------------------------

/// Key of `Map<ExceptionHandler, List<BlockNode>> blocksByHandler` (a `java.util.HashMap`, iterated
/// into the try-block ids, so Java's bucket order matters -> `java::util::HashMap`).
///
/// `ExceptionHandler.equals` needs `cx` (it compares `catchTypes` with `ClassInfo.equals` and
/// `tryBlock` with `TryCatchBlockAttr.equals`, deep), so Java's equality is evaluated at insert
/// time by `HandlerMapKey::resolve`: a new handler is replaced by the existing key it `equals`
/// (same hash, `ExceptionHandler::java_equals`), exactly the key Java's `computeIfAbsent` finds.
/// After that, keys compare by handler ID. `hash` = `ExceptionHandler.hashCode()`
/// (`Objects.hash(catchTypes, handlerOffset)`), computed at insertion.
/// JAVA: keyed fields mutated later (`tryBlock` set by `TryCatchBlockAttr`'s constructor,
/// `catchTypes` by `mergeMultiCatch`) happen only after the last lookup, so evaluating equality at
/// insert time matches Java.
struct HandlerMapKey {
	handler: HandlerId,
	hash: i32,
}

impl HandlerMapKey {
	/// The key Java's `blocksByHandler.computeIfAbsent(eh, ..)` resolves to: an existing key `k`
	/// with `k.hashCode() == eh.hashCode() && eh.equals(k)`, else `eh` itself.
	fn resolve(cx: &Ctx<'_>, map: &HashMap<HandlerMapKey, JList<BlockId>>, eh: HandlerId) -> HandlerMapKey {
		let hash: i32 = ExceptionHandler::hash_code(cx, eh);
		for k in map.keys() {
			if k.hash == hash && ExceptionHandler::java_equals(cx, eh, k.handler) {
				return HandlerMapKey { handler: k.handler, hash };
			}
		}
		HandlerMapKey { handler: eh, hash }
	}
}

impl PartialEq for HandlerMapKey {
	/// Equality already resolved through `ExceptionHandler.equals` in `resolve`.
	fn eq(&self, other: &HandlerMapKey) -> bool {
		self.handler == other.handler
	}
}

impl Eq for HandlerMapKey {}

impl JavaHash for HandlerMapKey {
	fn java_hash(&self) -> i32 {
		self.hash
	}
}

/// Java `List<ExceptionHandler>.equals(List<ExceptionHandler>)`: same size, pairwise `equals`.
fn handler_lists_equal(cx: &Ctx<'_>, a: &[HandlerId], b: &[HandlerId]) -> bool {
	a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| ExceptionHandler::java_equals(cx, *x, *y))
}

/// Java `List<ExceptionHandler>.contains(o)`: `o.equals(e)` for some element.
fn handlers_contains(cx: &Ctx<'_>, list: &[HandlerId], o: HandlerId) -> bool {
	list.iter().any(|e| ExceptionHandler::java_equals(cx, o, *e))
}

/// Java `List<TryCatchBlockAttr>.remove(Object o)`: removes the first `e` with `o.equals(e)`.
fn try_blocks_remove(cx: &Ctx<'_>, list: &mut JList<TryBlockId>, o: TryBlockId) -> bool {
	list.remove_first(|e| TryCatchBlockAttr::java_equals(cx, o, *e))
}

/// `TryCatchBlockAttr` stored as an attribute (`AType.TRY_BLOCK`): a body-scope object, so the
/// attribute handle holds its ID (same convention as `RegionUtils`).
fn block_get_try_block(cx: &Ctx<'_>, block: BlockId) -> Option<TryBlockId> {
	cx.body().blocks[block].get::<TryBlockId>(&a_type::TRY_BLOCK).map(|a| *a.get_ref())
}

// ---------------------------------------------------------------------------------------------
// Java members, in Java order.
// ---------------------------------------------------------------------------------------------

/// Java `public static boolean process(MethodNode mth)`.
pub fn process(cx: &mut Ctx<'_>, mth: MethodId) -> bool {
	if MethodNode::is_no_exception_handlers(cx, mth) {
		return false;
	}
	block_processor::update_clean_successors(cx, mth);
	dominator_tree::compute_dominance_frontier(cx, mth);

	process_catch_attr(cx, mth);
	init_exc_handlers(cx, mth);

	let try_blocks: JList<TryBlockId> = prepare_try_blocks(cx, mth);
	connect_exc_handlers(cx, mth, &try_blocks);
	// Java stores the `tryBlocks` list itself; it is not modified afterwards.
	cx.root.arenas.methods[mth]
		.notification_attr_node
		.line_attr_node
		.attr_node
		.add_attr_i_jadx_attr_type_list(&a_type::TRY_BLOCKS_LIST, try_blocks.clone());
	// mth.getBasicBlocks().forEach(BlockNode::updateCleanSuccessors): the body doesn't change the list
	let basic_blocks: Vec<BlockId> =
		MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
	for block in basic_blocks {
		BlockNode::update_clean_successors(cx, block);
	}

	let handlers: Vec<HandlerId> = MethodNode::get_exception_handlers(cx, mth).to_vec();
	for eh in handlers {
		remove_monitor_exit_from_exc_handler(cx, mth, eh);
	}
	block_processor::remove_marked_blocks(cx, mth);

	let mut sorted = BlockSet::new(cx, mth);
	block_utils::visit_dfs_method_node_consumer(cx, mth, |c, b| sorted.add(c, b));
	remove_unused_exc_handlers(cx, mth, &try_blocks, &sorted);
	true
}

/// Wrap try blocks with top/bottom splitter and connect them to handler block.
/// Sometimes try block can be handler block itself and should be connected before wrapping.
/// Use queue for postpone try blocks not ready for wrap.
///
/// Java `private static void connectExcHandlers(MethodNode mth, List<TryCatchBlockAttr> tryBlocks)`.
fn connect_exc_handlers(cx: &mut Ctx<'_>, mth: MethodId, try_blocks: &[TryBlockId]) {
	if try_blocks.is_empty() {
		return;
	}
	let limit: i32 = (try_blocks.len() as i32).wrapping_mul(3);
	let mut count: i32 = 0;
	let mut queue: VecDeque<TryBlockId> = try_blocks.iter().copied().collect();
	while !queue.is_empty() {
		let try_block: TryBlockId = queue.pop_front().expect("NoSuchElementException");
		let complete: bool = wrap_blocks_with_try_catch(cx, mth, try_block);
		if !complete {
			queue.push_back(try_block); // return to queue at the end
		}
		let c = count;
		count = count.wrapping_add(1);
		if c > limit {
			jthrow!(JADX_RUNTIME_EXCEPTION, "Try blocks wrapping queue limit reached! Please report as an issue!");
		}
	}
}

/// Java `private static void processCatchAttr(MethodNode mth)`.
fn process_catch_attr(cx: &mut Ctx<'_>, mth: MethodId) {
	let basic_blocks: Vec<BlockId> =
		MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
	for &block in basic_blocks.iter() {
		let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
		for insn in insns {
			if cx.body().insns[insn].contains_i_jadx_attr_type(&a_type::EXC_CATCH)
				&& !InsnNode::can_throw_exception(cx, insn)
			{
				cx.body_mut().insns[insn].remove_i_jadx_attr_type(&a_type::EXC_CATCH);
			}
		}
	}
	// if all instructions in block have same 'catch' attribute -> add this attribute for whole block.
	let basic_blocks: Vec<BlockId> =
		MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
	for block in basic_blocks {
		let common_catch_attr: Option<AttrRef<CatchAttr>> = get_common_catch_attr(cx, block);
		if let Some(common_catch_attr) = common_catch_attr {
			cx.body_mut().blocks[block].add_attr_i_jadx_attribute(common_catch_attr.upcast(|a| a as _));
			let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
			for insn in insns {
				if cx.body().insns[insn].contains_a_flag(AFlag::TRY_ENTER) {
					cx.body_mut().blocks[block].add_a_flag(AFlag::TRY_ENTER);
				}
				if cx.body().insns[insn].contains_a_flag(AFlag::TRY_LEAVE) {
					cx.body_mut().blocks[block].add_a_flag(AFlag::TRY_LEAVE);
				}
			}
		}
	}
}

/// Java `@Nullable private static CatchAttr getCommonCatchAttr(BlockNode block)`.
fn get_common_catch_attr(cx: &Ctx<'_>, block: BlockId) -> Option<AttrRef<CatchAttr>> {
	let mut common_catch_attr: Option<AttrRef<CatchAttr>> = None;
	for &insn in BlockNode::get_instructions(cx, block) {
		let catch_attr: Option<AttrRef<CatchAttr>> = cx.body().insns[insn].get::<CatchAttr>(&a_type::EXC_CATCH);
		if let Some(catch_attr) = catch_attr {
			match &common_catch_attr {
				None => {
					common_catch_attr = Some(catch_attr);
					continue;
				}
				Some(common) => {
					// commonCatchAttr.equals(catchAttr): `this == o` first (also avoids locking the
					// same handle twice), then CatchAttr.equals. Read-only: `get_ref()`.
					let equal = common.ptr_eq(&catch_attr) || common.get_ref().java_equals(cx, &*catch_attr.get_ref());
					if !equal {
						return None;
					}
				}
			}
		}
	}
	common_catch_attr
}

/// Java `private static void initExcHandlers(MethodNode mth)`.
fn init_exc_handlers(cx: &mut Ctx<'_>, mth: MethodId) {
	let blocks_count: usize = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").len();
	for i in 0..blocks_count {
		// will add new blocks to list end
		let block: BlockId = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()")[i];
		let first_insn: Option<InsnId> = block_utils::get_first_insn(cx, Some(BlockRef::BlockNode(block)));
		let Some(first_insn) = first_insn else {
			continue;
		};
		let exc_handler_attr: Option<AttrRef<ExcHandlerAttr>> =
			cx.body().insns[first_insn].get::<ExcHandlerAttr>(&a_type::EXC_HANDLER);
		let Some(exc_handler_attr) = exc_handler_attr else {
			continue;
		};
		cx.body_mut().insns[first_insn].remove_i_jadx_attr_type(&a_type::EXC_HANDLER);
		remove_tmp_connection(cx, block);

		let exc_handler: HandlerId = exc_handler_attr.get_ref().get_handler();
		if BlockNode::get_predecessors(cx, block).is_empty() {
			ExceptionHandler::set_handler_block(cx, exc_handler, block);
			cx.body_mut().blocks[block].add_attr_i_jadx_attribute(exc_handler_attr.clone().upcast(|a| a as _));
			ExceptionHandler::add_block(cx, exc_handler, block);
			let dominated: Vec<BlockId> =
				block_utils::collect_blocks_dominated_by_with_exc_handlers(cx, mth, block, block).iter().copied().collect();
			for b in dominated {
				ExceptionHandler::add_block(cx, exc_handler, b);
			}
		} else {
			// ignore already connected handlers -> make catch empty
			let start_offset: i32 = BlockNode::get_start_offset(cx, block);
			let empty_handler_block: BlockId = block_splitter::start_new_block(cx, mth, start_offset);
			cx.body_mut().blocks[empty_handler_block].add_a_flag(AFlag::SYNTHETIC);
			cx.body_mut().blocks[empty_handler_block]
				.add_attr_i_jadx_attribute(exc_handler_attr.clone().upcast(|a| a as _));
			block_splitter::connect(cx, empty_handler_block, block);
			ExceptionHandler::set_handler_block(cx, exc_handler, empty_handler_block);
			ExceptionHandler::add_block(cx, exc_handler, empty_handler_block);
		}
		fix_move_exception_insn(cx, block, &exc_handler_attr);
	}
}

/// Java `private static void removeTmpConnection(BlockNode block)`.
fn remove_tmp_connection(cx: &mut Ctx<'_>, block: BlockId) {
	let tmp_edge_attr: Option<AttrRef<TmpEdgeAttr>> = cx.body().blocks[block].get::<TmpEdgeAttr>(&a_type::TMP_EDGE);
	if let Some(tmp_edge_attr) = tmp_edge_attr {
		// remove temp connection
		let from: BlockId = tmp_edge_attr.get_ref().get_block();
		block_splitter::remove_connection(cx, from, block);
		cx.body_mut().blocks[block].remove_i_jadx_attr_type(&a_type::TMP_EDGE);
	}
}

/// Java `private static List<TryCatchBlockAttr> prepareTryBlocks(MethodNode mth)`.
fn prepare_try_blocks(cx: &mut Ctx<'_>, mth: MethodId) -> JList<TryBlockId> {
	let mut blocks_by_handler: HashMap<HandlerMapKey, JList<BlockId>> = HashMap::new();
	let basic_blocks: Vec<BlockId> =
		MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
	for block in basic_blocks {
		let catch_attr: Option<AttrRef<CatchAttr>> = cx.body().blocks[block].get::<CatchAttr>(&a_type::EXC_CATCH);
		if let Some(catch_attr) = catch_attr {
			let handlers: Vec<HandlerId> = catch_attr.get_ref().get_handlers().to_vec();
			for eh in handlers {
				let key = HandlerMapKey::resolve(cx, &blocks_by_handler, eh);
				blocks_by_handler.compute_if_absent(key, |_c| JList::new()).add(block);
			}
		}
	}
	if consts::DEBUG_EXC_HANDLERS {
		// JAVA: LOG.debug("Input exception handlers:");
		// JAVA: blocksByHandler.forEach((eh, blocks) -> LOG.debug(" {}, throw blocks: {}, handler blocks: {}", eh, blocks, eh.getBlocks()));
		unreachable!("DEBUG-only (DEBUG_EXC_HANDLERS = false): BlockExceptionHandler.java:203");
	}
	if blocks_by_handler.is_empty() {
		// no catch blocks -> remove all handlers
		let handlers: Vec<HandlerId> = MethodNode::get_exception_handlers(cx, mth).to_vec();
		for eh in handlers {
			remove_exc_handler(cx, mth, eh);
		}
	} else {
		// remove handlers without blocks in catch attribute
		let empty: Vec<HandlerId> =
			blocks_by_handler.iter().filter(|(_eh, blocks)| blocks.is_empty()).map(|(eh, _)| eh.handler).collect();
		for eh in empty {
			remove_exc_handler(cx, mth, eh);
		}
	}
	block_splitter::detach_marked_blocks(cx, mth);
	MethodNode::clear_exception_handlers(cx, mth);
	if MethodNode::is_no_exception_handlers(cx, mth) {
		return JList::empty_list();
	}

	for (eh, blocks) in blocks_by_handler.iter_mut() {
		// remove catches from same handler
		let eh_blocks: &[BlockId] = ExceptionHandler::get_blocks(cx, eh.handler);
		blocks.remove_if(|b| eh_blocks.contains(b));
	}

	let mut try_blocks: JList<TryBlockId> = JList::new();
	let entries: Vec<(HandlerId, Vec<BlockId>)> =
		blocks_by_handler.iter().map(|(eh, blocks)| (eh.handler, blocks.to_vec())).collect();
	for (eh, blocks) in entries {
		let mut handlers: Vec<HandlerId> = Vec::with_capacity(1);
		handlers.push(eh);
		let id: i32 = try_blocks.len() as i32;
		let tb: TryBlockId = TryCatchBlockAttr::new(cx, id, JList::from(handlers), JList::from(blocks));
		try_blocks.add(tb);
	}
	if try_blocks.len() > 1 {
		// merge or mark as outer/inner
		loop {
			let restart: bool = combine_try_catch_blocks(cx, &mut try_blocks);
			if !restart {
				break;
			}
		}
	}
	check_for_multi_catch(cx, mth, &try_blocks);
	clear_try_blocks(cx, mth, &mut try_blocks);
	sort_handlers(cx, mth, &try_blocks);

	if consts::DEBUG_EXC_HANDLERS {
		// JAVA: LOG.debug("Result try-catch blocks:");
		// JAVA: tryBlocks.forEach(tryBlock -> LOG.debug(" {}", tryBlock));
		unreachable!("DEBUG-only (DEBUG_EXC_HANDLERS = false): BlockExceptionHandler.java:248");
	}
	try_blocks
}

/// Java `private static void clearTryBlocks(MethodNode mth, List<TryCatchBlockAttr> tryBlocks)`.
fn clear_try_blocks(cx: &mut Ctx<'_>, mth: MethodId, try_blocks: &mut JList<TryBlockId>) {
	for &tc in try_blocks.iter() {
		let kept: Vec<BlockId> = TryCatchBlockAttr::get_blocks(cx, tc)
			.iter()
			.copied()
			.filter(|b| !cx.body().blocks[*b].contains_a_flag(AFlag::REMOVE))
			.collect();
		*TryCatchBlockAttr::get_blocks_mut(cx, tc) = JList::from(kept);
	}
	{
		let cxr: &Ctx<'_> = cx;
		try_blocks.remove_if(|tb| {
			TryCatchBlockAttr::get_blocks(cxr, *tb).is_empty() || TryCatchBlockAttr::get_handlers(cxr, *tb).is_empty()
		});
	}
	MethodNode::clear_exception_handlers(cx, mth);
	block_splitter::detach_marked_blocks(cx, mth);
}

/// Java `private static boolean combineTryCatchBlocks(List<TryCatchBlockAttr> tryBlocks)`.
///
/// Nested for-each over the live list: it is modified only right before `return true`, so the
/// index cursors (re-reading the length every step) behave like Java's iterators.
fn combine_try_catch_blocks(cx: &mut Ctx<'_>, try_blocks: &mut JList<TryBlockId>) -> bool {
	let mut i = 0;
	while i < try_blocks.len() {
		let outer_try_block: TryBlockId = try_blocks[i];
		let mut j = 0;
		while j < try_blocks.len() {
			let inner_try_block: TryBlockId = try_blocks[j];
			if outer_try_block == inner_try_block || TryCatchBlockAttr::get_outer_try_block(cx, inner_try_block).is_some() {
				j += 1;
				continue;
			}
			if check_try_catch_relation(cx, try_blocks, outer_try_block, inner_try_block) {
				return true;
			}
			j += 1;
		}
		i += 1;
	}
	false
}

/// Java `private static boolean checkTryCatchRelation(List<TryCatchBlockAttr> tryBlocks,
/// TryCatchBlockAttr outerTryBlock, TryCatchBlockAttr innerTryBlock)`.
fn check_try_catch_relation(
	cx: &mut Ctx<'_>,
	try_blocks: &mut JList<TryBlockId>,
	outer_try_block: TryBlockId,
	inner_try_block: TryBlockId,
) -> bool {
	// List<BlockNode>.equals: BlockNode.equals compares `cid`, 1:1 with the ID.
	if TryCatchBlockAttr::get_blocks(cx, outer_try_block) == TryCatchBlockAttr::get_blocks(cx, inner_try_block) {
		// same try blocks -> merge handlers
		let handlers: JList<HandlerId> = {
			let cxr: &Ctx<'_> = cx;
			let a: JList<HandlerId> = JList::from(TryCatchBlockAttr::get_handlers(cxr, outer_try_block).to_vec());
			let b: JList<HandlerId> = JList::from(TryCatchBlockAttr::get_handlers(cxr, inner_try_block).to_vec());
			utils::concat_distinct_by(&a, &b, |x, y| ExceptionHandler::java_equals(cxr, *x, *y))
		};
		// JAVA-DIVERGENCE (list aliasing): the new attr stores outerTryBlock's `blocks` list object
		// itself, and concatDistinct returns `a`/`b` itself when the other list is empty, so Java can
		// share one list between try-block attrs (also attrs dropped from tryBlocks but still reachable
		// as an `outerTryBlock`). Later in-place edits (clearTryBlocks removeIf, mergeMultiCatch
		// removeIf, `innerTryBlock.getHandlers().removeAll`, BlockProcessor.removeMarkedBlocks ->
		// TryCatchBlockAttr.removeBlock) reach every holder in Java but only one attr here, because
		// TryCatchBlockAttr stores `Vec`s. Not equivalent in those edge cases; needs
		// TryCatchBlockAttr.blocks/handlers as shared list handles (overrides.tsv), reported in guide_gaps.
		let blocks: Vec<BlockId> = TryCatchBlockAttr::get_blocks(cx, outer_try_block).to_vec();
		let id: i32 = try_blocks.len() as i32;
		let tb: TryBlockId = TryCatchBlockAttr::new(cx, id, handlers, JList::from(blocks));
		try_blocks.add(tb);
		try_blocks_remove(cx, try_blocks, outer_try_block);
		try_blocks_remove(cx, try_blocks, inner_try_block);
		return true;
	}

	// Set<BlockNode> collected with Collectors.toSet(): only used for lookups and a pure anyMatch.
	let handler_blocks: Vec<BlockId> = {
		let mut set: Vec<BlockId> = Vec::new();
		for &eh in TryCatchBlockAttr::get_handlers(cx, inner_try_block) {
			for &b in ExceptionHandler::get_blocks(cx, eh) {
				if !set.contains(&b) {
					set.push(b);
				}
			}
		}
		set
	};
	let catch_in_handler: bool = {
		let pred = is_handlers_intersects(cx, outer_try_block);
		handler_blocks.iter().any(|b| pred(*b))
	};
	let catch_in_try: bool = {
		let pred = is_handlers_intersects(cx, outer_try_block);
		TryCatchBlockAttr::get_blocks(cx, inner_try_block).iter().any(|b| pred(*b))
	};
	let blocks_outside_handler: bool =
		TryCatchBlockAttr::get_blocks(cx, outer_try_block).iter().any(|b| !handler_blocks.contains(b));

	if catch_in_handler && (catch_in_try || blocks_outside_handler) {
		// convert to inner
		// JAVA-DIVERGENCE (list aliasing): concatDistinct may return outer's or inner's own list
		// (other side empty), shared with outer by setBlocks; copied here (see same-blocks branch).
		let merged_blocks: JList<BlockId> = utils::concat_distinct(
			&JList::from(TryCatchBlockAttr::get_blocks(cx, outer_try_block).to_vec()),
			&JList::from(TryCatchBlockAttr::get_blocks(cx, inner_try_block).to_vec()),
		);
		// innerTryBlock.getHandlers().removeAll(outerTryBlock.getHandlers())
		let kept: Vec<HandlerId> = {
			let cxr: &Ctx<'_> = cx;
			let outer_handlers: &[HandlerId] = TryCatchBlockAttr::get_handlers(cxr, outer_try_block);
			TryCatchBlockAttr::get_handlers(cxr, inner_try_block)
				.iter()
				.copied()
				.filter(|h| !handlers_contains(cxr, outer_handlers, *h))
				.collect()
		};
		*TryCatchBlockAttr::get_handlers_mut(cx, inner_try_block) = JList::from(kept);
		TryCatchBlockAttr::set_outer_try_block(cx, inner_try_block, outer_try_block);
		TryCatchBlockAttr::add_inner_try_block(cx, outer_try_block, inner_try_block);
		TryCatchBlockAttr::set_blocks(cx, outer_try_block, merged_blocks);
		return false;
	}
	// Set<ExceptionHandler> innerHandlerSet = new HashSet<>(innerTryBlock.getHandlers());
	// innerHandlerSet.containsAll(outer handlers): HashSet.contains(o) -> o.equals(e)
	let contains_all: bool = {
		let cxr: &Ctx<'_> = cx;
		let inner_handler_set: &[HandlerId] = TryCatchBlockAttr::get_handlers(cxr, inner_try_block);
		TryCatchBlockAttr::get_handlers(cxr, outer_try_block)
			.iter()
			.all(|o| handlers_contains(cxr, inner_handler_set, *o))
	};
	if contains_all {
		// merge
		// JAVA-DIVERGENCE (list aliasing): concatDistinct may return an input list itself (other side
		// empty), which the new attr then shares; copied here (see same-blocks branch).
		let merged_blocks: JList<BlockId> = utils::concat_distinct(
			&JList::from(TryCatchBlockAttr::get_blocks(cx, outer_try_block).to_vec()),
			&JList::from(TryCatchBlockAttr::get_blocks(cx, inner_try_block).to_vec()),
		);
		let handlers: JList<HandlerId> = {
			let cxr: &Ctx<'_> = cx;
			let a: JList<HandlerId> = JList::from(TryCatchBlockAttr::get_handlers(cxr, outer_try_block).to_vec());
			let b: JList<HandlerId> = JList::from(TryCatchBlockAttr::get_handlers(cxr, inner_try_block).to_vec());
			utils::concat_distinct_by(&a, &b, |x, y| ExceptionHandler::java_equals(cxr, *x, *y))
		};
		let id: i32 = try_blocks.len() as i32;
		let tb: TryBlockId = TryCatchBlockAttr::new(cx, id, handlers, merged_blocks);
		try_blocks.add(tb);
		try_blocks_remove(cx, try_blocks, outer_try_block);
		try_blocks_remove(cx, try_blocks, inner_try_block);
		return true;
	}
	false
}

/// Java `@NotNull private static Predicate<BlockNode> isHandlersIntersects(TryCatchBlockAttr outerTryBlock)`.
fn is_handlers_intersects<'a, 'b: 'a>(cx: &'a Ctx<'b>, outer_try_block: TryBlockId) -> impl Fn(BlockId) -> bool + 'a {
	move |block: BlockId| {
		let catch_attr: Option<AttrRef<CatchAttr>> = cx.body().blocks[block].get::<CatchAttr>(&a_type::EXC_CATCH);
		match catch_attr {
			// Objects.equals(catchAttr.getHandlers(), outerTryBlock.getHandlers()): both non-null lists
			Some(catch_attr) => handler_lists_equal(
				cx,
				catch_attr.get_ref().get_handlers(),
				TryCatchBlockAttr::get_handlers(cx, outer_try_block),
			),
			None => false,
		}
	}
}

/// Java `private static void removeExcHandler(MethodNode mth, ExceptionHandler excHandler)`.
fn remove_exc_handler(cx: &mut Ctx<'_>, mth: MethodId, exc_handler: HandlerId) {
	ExceptionHandler::mark_for_remove(cx, exc_handler);
	let enter_block: BlockId = MethodNode::get_enter_block(cx, mth).expect("NPE: mth.getEnterBlock()");
	let handler_block: BlockId =
		ExceptionHandler::get_handler_block(cx, exc_handler).expect("NPE: excHandler.getHandlerBlock()");
	block_splitter::remove_connection(cx, enter_block, handler_block);
}

/// Java `private static boolean wrapBlocksWithTryCatch(MethodNode mth, TryCatchBlockAttr tryCatchBlock)`.
fn wrap_blocks_with_try_catch(cx: &mut Ctx<'_>, mth: MethodId, try_catch_block: TryBlockId) -> bool {
	// JAVA: `blocks` is the attr's live list; nothing below changes it, so a snapshot is equivalent.
	let blocks: Vec<BlockId> = TryCatchBlockAttr::get_blocks(cx, try_catch_block).to_vec();
	let top: BlockId = search_top_block(cx, mth, &blocks);
	if BlockNode::get_predecessors(cx, top).is_empty() && Some(top) != MethodNode::get_enter_block(cx, mth) {
		return false;
	}
	let mut bottom: Option<BlockId> = search_bottom_block(cx, mth, &blocks);
	let split_return: Option<BlockId>;
	if bottom.is_some() && BlockNode::is_return_block(cx, bottom.expect("checked")) {
		let b: BlockId = bottom.expect("checked");
		if consts::DEBUG_EXC_HANDLERS {
			// JAVA: LOG.debug("TryCatch #{} bottom block ({}) is return, split", tryCatchBlock.id(), bottom);
			unreachable!("DEBUG-only (DEBUG_EXC_HANDLERS = false): BlockExceptionHandler.java:338");
		}
		split_return = Some(b);
		let new_bottom: BlockId = block_splitter::block_split_top(cx, mth, b);
		cx.body_mut().blocks[new_bottom].add_a_flag(AFlag::SYNTHETIC);
		bottom = Some(new_bottom);
	} else {
		split_return = None;
	}
	if consts::DEBUG_EXC_HANDLERS {
		// JAVA: LOG.debug("TryCatch #{} split: top {}, bottom: {}", tryCatchBlock.id(), top, bottom);
		unreachable!("DEBUG-only (DEBUG_EXC_HANDLERS = false): BlockExceptionHandler.java:347");
	}
	let top_splitter_block: BlockId = get_top_splitter_block(cx, mth, top);
	cx.body_mut().blocks[top_splitter_block].add_a_flag(AFlag::EXC_TOP_SPLITTER);
	cx.body_mut().blocks[top_splitter_block].add_a_flag(AFlag::SYNTHETIC);

	let total_handler_blocks: i32 = TryCatchBlockAttr::get_handlers(cx, try_catch_block)
		.iter()
		.map(|eh| ExceptionHandler::get_blocks(cx, *eh).len() as i32)
		.fold(0i32, |a, b| a.wrapping_add(b));

	let bottom_splitter_block: Option<BlockId>;
	if bottom.is_none() || total_handler_blocks == 0 {
		bottom_splitter_block = None;
	} else {
		let bottom_b: BlockId = bottom.expect("checked");
		let exist_bottom_splitter: Option<BlockId> =
			block_utils::get_block_with_flag(cx, BlockNode::get_successors(cx, bottom_b), AFlag::EXC_BOTTOM_SPLITTER);
		let bsb: BlockId = match exist_bottom_splitter {
			Some(b) => b,
			None => block_splitter::start_new_block(cx, mth, -1),
		};
		cx.body_mut().blocks[bsb].add_a_flag(AFlag::EXC_BOTTOM_SPLITTER);
		cx.body_mut().blocks[bsb].add_a_flag(AFlag::SYNTHETIC);
		block_splitter::connect(cx, bottom_b, bsb);
		if let Some(split_return) = split_return {
			// redirect handler to return block instead synthetic split block to avoid self-loop
			let bottom_preds_list: Vec<BlockId> = BlockNode::get_predecessors(cx, bottom_b).to_vec();
			let bottom_preds: BlockSet = BlockSet::from(cx, mth, bottom_preds_list);
			let handlers: Vec<HandlerId> = TryCatchBlockAttr::get_handlers(cx, try_catch_block).to_vec();
			for handler in handlers {
				let handler_blocks: Vec<BlockId> = ExceptionHandler::get_blocks(cx, handler).to_vec();
				if bottom_preds.intersects(cx, &handler_blocks) {
					let last_block: Option<BlockId> = bottom_preds.intersect(cx, &handler_blocks).get_one(cx);
					if let Some(last_block) = last_block {
						block_splitter::replace_connection(cx, last_block, bottom_b, split_return);
					}
				}
			}
		}
		bottom_splitter_block = Some(bsb);
	}

	if consts::DEBUG_EXC_HANDLERS {
		// JAVA: LOG.debug("TryCatch #{} result splitters: top {}, bottom: {}",
		// JAVA: 		tryCatchBlock.id(), topSplitterBlock, bottomSplitterBlock);
		unreachable!("DEBUG-only (DEBUG_EXC_HANDLERS = false): BlockExceptionHandler.java:379");
	}
	connect_splitters_and_handlers(cx, try_catch_block, top_splitter_block, bottom_splitter_block);

	// At this point, it's possible that a cross edge to the original bottom has been turned into a back
	// edge by the insertion of the new bottom. This causes problems because back edges usually signifiy
	// loops, but this is not a loop. To fix this, predecessors of the bottom that also have a path from
	// the bottom are rewritten to point to the original path crossing point (before synthetic blocks).
	if let Some(bottom_b) = bottom {
		if cx.body().blocks[bottom_b].contains_i_jadx_attr_type(&a_type::EXC_SPLIT_CROSS) {
			let mut convert_blocks: Vec<BlockId> = Vec::new();
			for &b in BlockNode::get_predecessors(cx, bottom_b) {
				if block_utils::is_any_path_exists(cx, bottom_b, b) {
					convert_blocks.push(b);
				}
			}
			for b in convert_blocks {
				// The connection can't be replaced during the first loop because it would modify the preds list.
				let original_path_cross: BlockId = cx.body().blocks[bottom_b]
					.get::<ExcSplitCrossAttr>(&a_type::EXC_SPLIT_CROSS)
					.expect("NPE: bottom.get(AType.EXC_SPLIT_CROSS)")
					.get_ref()
					.get_original_path_cross();
				block_splitter::replace_connection(cx, b, bottom_b, original_path_cross);
			}
		}
	}

	for &block in blocks.iter() {
		let current_tcb_attr: Option<TryBlockId> = block_get_try_block(cx, block);
		let add = match current_tcb_attr {
			None => true,
			// List.contains(o): o.equals(e)
			Some(current) => TryCatchBlockAttr::get_inner_try_blocks(cx, current)
				.iter()
				.any(|e| TryCatchBlockAttr::java_equals(cx, try_catch_block, *e)),
		};
		if add {
			let attr: AttrRef<dyn Attr> = AttrRef::new(try_catch_block).upcast(|a| a as _);
			cx.body_mut().blocks[block].add_attr_i_jadx_attribute(attr);
		}
	}
	TryCatchBlockAttr::set_top_splitter(cx, try_catch_block, Some(top_splitter_block));

	BlockNode::update_clean_successors(cx, top_splitter_block);
	if let Some(bottom_splitter_block) = bottom_splitter_block {
		BlockNode::update_clean_successors(cx, bottom_splitter_block);
	}
	true
}

/// Java `private static BlockNode getTopSplitterBlock(MethodNode mth, BlockNode top)`.
fn get_top_splitter_block(cx: &mut Ctx<'_>, mth: MethodId, top: BlockId) -> BlockId {
	let enter_block: BlockId = MethodNode::get_enter_block(cx, mth).expect("NPE: mth.getEnterBlock()");
	if top == enter_block {
		let fixed_top: BlockId = BlockNode::get_successors(cx, enter_block)[0];
		return block_splitter::block_split_top(cx, mth, fixed_top);
	}
	let exist_pred_top_splitter: Option<BlockId> =
		block_utils::get_block_with_flag(cx, BlockNode::get_predecessors(cx, top), AFlag::EXC_TOP_SPLITTER);
	if let Some(exist_pred_top_splitter) = exist_pred_top_splitter {
		return exist_pred_top_splitter;
	}
	// try to reuse exists splitter on empty simple path below top block
	if BlockNode::get_clean_successors(cx, top).len() == 1 && BlockNode::get_instructions(cx, top).is_empty() {
		let other_top_splitter: Option<BlockId> =
			block_utils::get_block_with_flag(cx, BlockNode::get_clean_successors(cx, top), AFlag::EXC_TOP_SPLITTER);
		if let Some(other_top_splitter) = other_top_splitter {
			if BlockNode::get_predecessors(cx, other_top_splitter).len() == 1 {
				return other_top_splitter;
			}
		}
	}
	block_splitter::block_split_top(cx, mth, top)
}

/// Java `private static BlockNode searchTopBlock(MethodNode mth, List<BlockNode> blocks)`.
fn search_top_block(cx: &mut Ctx<'_>, mth: MethodId, blocks: &[BlockId]) -> BlockId {
	let top: Option<BlockId> = block_utils::get_top_block(cx, blocks);
	if let Some(top) = top {
		return adjust_top_block(cx, top);
	}
	let top_dom: Option<BlockId> = block_utils::get_common_dominator(cx, mth, blocks);
	if let Some(top_dom) = top_dom {
		// dominator always return one up block if blocks already contains dominator, use successor instead
		if BlockNode::get_successors(cx, top_dom).len() == 1 {
			let up_block: BlockId = BlockNode::get_successors(cx, top_dom)[0];
			if blocks.contains(&up_block) {
				return up_block;
			}
		}
		return adjust_top_block(cx, top_dom);
	}
	jthrow!(
		JADX_RUNTIME_EXCEPTION,
		"Failed to find top block for try-catch from: {}",
		java::fmt::collection_to_string(blocks.iter(), |b| BlockNode::to_jstring(cx, *b))
	)
}

/// Java `private static BlockNode adjustTopBlock(BlockNode topBlock)`.
fn adjust_top_block(cx: &Ctx<'_>, top_block: BlockId) -> BlockId {
	if BlockNode::get_successors(cx, top_block).len() == 1
		&& !cx.body().blocks[top_block].contains_i_jadx_attr_type(&a_type::EXC_CATCH)
	{
		// top block can be lifted by other exception handlers included in blocks list, trying to undo that
		return BlockNode::get_successors(cx, top_block)[0];
	}
	top_block
}

/// Java `@Nullable private static BlockNode searchBottomBlock(MethodNode mth, List<BlockNode> blocks)`.
fn search_bottom_block(cx: &mut Ctx<'_>, mth: MethodId, blocks: &[BlockId]) -> Option<BlockId> {
	// search common post-dominator block inside input set
	let bottom: Option<BlockId> = block_utils::get_bottom_block_list(cx, blocks);
	if bottom.is_some() {
		return bottom;
	}
	// not found -> blocks don't have same dominator
	// try to search common cross block outside input set
	// NOTE: bottom block not needed for exit nodes (no data flow from them)
	let path_cross: Option<BlockId> = block_utils::get_path_cross_method_node_collection(cx, mth, blocks);
	let Some(path_cross) = path_cross else {
		return None;
	};
	let mut preds: Vec<BlockId> = BlockNode::get_predecessors(cx, path_cross).to_vec();
	preds.retain(|p| !blocks.contains(p));
	let outside_predecessors: Vec<BlockId> =
		preds.iter().copied().filter(|p| !block_utils::at_least_one_path_exists(cx, blocks, *p)).collect();
	// if we have no predecessors or every predecessor is outside (which would mean that inserting the
	// new synthetic block does nothing), just return the existing path cross instead.
	if outside_predecessors.is_empty() || outside_predecessors.len() == BlockNode::get_predecessors(cx, path_cross).len() {
		return Some(path_cross);
	}
	// some predecessors outside of input set paths -> split block only for input set
	let split_cross: BlockId = block_splitter::block_split_top(cx, mth, path_cross);
	cx.body_mut().blocks[split_cross].add_a_flag(AFlag::SYNTHETIC);
	let attr: AttrRef<dyn Attr> = AttrRef::new(ExcSplitCrossAttr::new(path_cross)).upcast(|a| a as _);
	cx.body_mut().blocks[split_cross].add_attr_i_jadx_attribute(attr);
	for outside_predecessor in outside_predecessors {
		// return predecessors to split bottom block (original)
		block_splitter::replace_connection(cx, outside_predecessor, split_cross, path_cross);
	}
	Some(split_cross)
}

/// Java `private static void connectSplittersAndHandlers(TryCatchBlockAttr tryCatchBlock,
/// BlockNode topSplitterBlock, @Nullable BlockNode bottomSplitterBlock)`.
fn connect_splitters_and_handlers(
	cx: &mut Ctx<'_>,
	try_catch_block: TryBlockId,
	top_splitter_block: BlockId,
	bottom_splitter_block: Option<BlockId>,
) {
	let handlers: Vec<HandlerId> = TryCatchBlockAttr::get_handlers(cx, try_catch_block).to_vec();
	for handler in handlers {
		let handler_block: BlockId =
			ExceptionHandler::get_handler_block(cx, handler).expect("NPE: handler.getHandlerBlock()");
		block_splitter::connect(cx, top_splitter_block, handler_block);
		if let Some(bottom_splitter_block) = bottom_splitter_block {
			block_splitter::connect(cx, bottom_splitter_block, handler_block);
		}
	}
	let outer_try_block: Option<TryBlockId> = TryCatchBlockAttr::get_outer_try_block(cx, try_catch_block);
	if let Some(outer_try_block) = outer_try_block {
		connect_splitters_and_handlers(cx, outer_try_block, top_splitter_block, bottom_splitter_block);
	}
}

/// Java `private static void fixMoveExceptionInsn(BlockNode block, ExcHandlerAttr excHandlerAttr)`.
fn fix_move_exception_insn(cx: &mut Ctx<'_>, block: BlockId, exc_handler_attr: &AttrRef<ExcHandlerAttr>) {
	let exc_handler: HandlerId = exc_handler_attr.get_ref().get_handler();
	let arg_type: ArgType = ExceptionHandler::get_arg_type(cx, exc_handler);
	let me: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(block)));
	if let Some(me) = me {
		if InsnNode::get_type(cx, me) == InsnType::MOVE_EXCEPTION {
			// set correct type for 'move-exception' operation
			let me_result: ArgId = InsnNode::get_result(cx, me).expect("NPE: me.getResult()");
			let reg_num: i32 = RegisterArg::get_reg_num(cx, me_result);
			let res_arg: ArgId = insn_arg::reg_int_arg_type(cx, reg_num, Some(arg_type));
			// resArg.copyAttributesFrom(me): AttrNode.copyAttributesFrom(AttrNode) (RegisterArg has no
			// InsnNode overload); insn and arg live in different arenas of the same body.
			{
				let body = cx.body_mut();
				let src = &body.insns[me].line_attr_node.attr_node;
				body.args[res_arg].typed.attr_node.copy_attributes_from_attr_node(src);
			}
			InsnNode::set_result(cx, me, Some(res_arg));
			cx.body_mut().insns[me].add_a_flag(AFlag::DONT_INLINE);
			cx.body_mut().args[res_arg].add_a_flag(AFlag::CUSTOM_DECLARE);
			ExceptionHandler::set_arg(cx, exc_handler, res_arg);
			cx.body_mut().insns[me].add_attr_i_jadx_attribute(exc_handler_attr.clone().upcast(|a| a as _));
			return;
		}
	}
	// handler arguments not used
	let named: ArgId = NamedArg::new(cx, JStr::from("unused"), arg_type);
	ExceptionHandler::set_arg(cx, exc_handler, named);
}

/// Java `private static void removeMonitorExitFromExcHandler(MethodNode mth, ExceptionHandler excHandler)`.
fn remove_monitor_exit_from_exc_handler(cx: &mut Ctx<'_>, mth: MethodId, exc_handler: HandlerId) {
	let exc_blocks: Vec<BlockId> = ExceptionHandler::get_blocks(cx, exc_handler).to_vec();
	for exc_block in exc_blocks {
		let mut remover = InsnRemover::new_method_node_block_node(mth, Some(exc_block));
		// for-each over the block's instructions: addAndUnbind doesn't change the list
		let insns: Vec<InsnId> = BlockNode::get_instructions(cx, exc_block).to_vec();
		for insn in insns {
			if InsnNode::get_type(cx, insn) == InsnType::MONITOR_ENTER {
				break;
			}
			if InsnNode::get_type(cx, insn) == InsnType::MONITOR_EXIT {
				remover.add_and_unbind(cx, insn);
			}
		}
		remover.perform(cx);
	}
}

/// Java `private static void checkForMultiCatch(MethodNode mth, List<TryCatchBlockAttr> tryBlocks)`.
fn check_for_multi_catch(cx: &mut Ctx<'_>, mth: MethodId, try_blocks: &[TryBlockId]) {
	let mut merged = false;
	for &try_block in try_blocks {
		if merge_multi_catch(cx, mth, try_block) {
			merged = true;
		}
	}
	if merged {
		block_splitter::detach_marked_blocks(cx, mth);
		MethodNode::clear_exception_handlers(cx, mth);
	}
}

/// Java `private static boolean mergeMultiCatch(MethodNode mth, TryCatchBlockAttr tryCatch)`.
fn merge_multi_catch(cx: &mut Ctx<'_>, mth: MethodId, try_catch: TryBlockId) -> bool {
	if TryCatchBlockAttr::get_handlers(cx, try_catch).len() < 2 {
		return false;
	}
	for &handler in TryCatchBlockAttr::get_handlers(cx, try_catch) {
		if ExceptionHandler::get_blocks(cx, handler).len() != 1 {
			return false;
		}
		let block: BlockId = ExceptionHandler::get_handler_block(cx, handler).expect("NPE: handler.getHandlerBlock()");
		if BlockNode::get_instructions(cx, block).len() != 1
			|| !block_utils::check_last_insn_type(cx, BlockRef::BlockNode(block), InsnType::MOVE_EXCEPTION)
		{
			return false;
		}
	}
	let handler_blocks: JList<BlockId> = list_utils::map(TryCatchBlockAttr::get_handlers(cx, try_catch), |h| {
		ExceptionHandler::get_handler_block(cx, *h).expect("NPE: handler.getHandlerBlock()")
	});
	// flatMap(successors).distinct(): BlockNode.equals ~ ID equality, first occurrence kept
	let successor_blocks: Vec<BlockId> = {
		let mut list: Vec<BlockId> = Vec::new();
		for &h in handler_blocks.iter() {
			for &s in BlockNode::get_successors(cx, h) {
				if !list.contains(&s) {
					list.push(s);
				}
			}
		}
		list
	};
	if successor_blocks.len() != 1 {
		return false;
	}
	let successor_block: BlockId = successor_blocks[0];
	if !list_utils::unordered_equals(BlockNode::get_predecessors(cx, successor_block), &handler_blocks) {
		return false;
	}
	// map(getLastInsn(handlerBlock).getResult()).distinct(): RegisterArg.equals, nulls equal
	let regs: Vec<Option<ArgId>> = {
		let mut list: Vec<Option<ArgId>> = Vec::new();
		for &h in TryCatchBlockAttr::get_handlers(cx, try_catch) {
			let hb: BlockId = ExceptionHandler::get_handler_block(cx, h).expect("NPE: h.getHandlerBlock()");
			let last: InsnId = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(hb)))
				.expect("NPE: Objects.requireNonNull(BlockUtils.getLastInsn(..))");
			let r: Option<ArgId> = InsnNode::get_result(cx, last);
			let dup = list.iter().any(|e| match (r, *e) {
				(None, None) => true,
				(Some(a), Some(b)) => RegisterArg::java_equals(cx, a, b),
				_ => false,
			});
			if !dup {
				list.push(r);
			}
		}
		list
	};
	if regs.len() != 1 {
		return false;
	}

	// merge confirm, leave only first handler, remove others
	let result_handler: HandlerId = TryCatchBlockAttr::get_handlers(cx, try_catch)[0];
	// tryCatch.getHandlers().removeIf(..): predicate runs on every element in order, then removal
	let handlers: Vec<HandlerId> = TryCatchBlockAttr::get_handlers(cx, try_catch).to_vec();
	for &handler in handlers.iter() {
		if handler == result_handler {
			continue;
		}
		let types: Vec<ClassInfoId> = ExceptionHandler::get_catch_types(cx, handler).to_vec();
		ExceptionHandler::add_catch_types(cx, result_handler, mth, &types);
		ExceptionHandler::mark_for_remove(cx, handler);
	}
	TryCatchBlockAttr::get_handlers_mut(cx, try_catch).remove_if(|h| *h != result_handler);
	true
}

/// Java `private static void sortHandlers(MethodNode mth, List<TryCatchBlockAttr> tryBlocks)`.
///
/// `typeCompare` / `comparator` are fetched once in Java; here they are re-fetched (same objects)
/// inside each read-only scope so no root borrow is held across the body writes.
fn sort_handlers(cx: &mut Ctx<'_>, mth: MethodId, try_blocks: &[TryBlockId]) {
	for &try_block in try_blocks {
		let handlers: Vec<HandlerId> = TryCatchBlockAttr::get_handlers(cx, try_block).to_vec();
		for handler in handlers {
			let sorted: Vec<ClassInfoId> = {
				let cxr: &Ctx<'_> = cx;
				let root: &RootNode = MethodNode::root(&*cxr.root, mth);
				let type_compare = root.get_type_compare();
				let type_compare = type_compare.get_ref();
				let comparator = type_compare.get_reversed_comparator();
				let mut types: Vec<ClassInfoId> = ExceptionHandler::get_catch_types(cxr, handler).to_vec();
				types.sort_by(|first, second| compare_by_type_and_name(root, &comparator, *first, *second).cmp(&0));
				types
			};
			*ExceptionHandler::get_catch_types_mut(cx, handler) = sorted;
		}
		let sorted_handlers: Vec<HandlerId> = {
			let cxr: &Ctx<'_> = cx;
			let root: &RootNode = MethodNode::root(&*cxr.root, mth);
			let type_compare = root.get_type_compare();
			let type_compare = type_compare.get_ref();
			let comparator = type_compare.get_reversed_comparator();
			let mut list: Vec<HandlerId> = TryCatchBlockAttr::get_handlers(cxr, try_block).to_vec();
			// JAVA-DIVERGENCE: this comparator is not a total order (two catch-all handlers -> 1 both
			// ways). Java's TimSort and Rust's stable sort_by compare different pairs, so the result
			// order, whether "Same handlers in try block" fires, and (Rust >= 1.81, long lists) a
			// total-order panic can differ from Java; reported in guide_gaps (needs a TimSort port).
			list.sort_by(|first, second| {
				let (first, second) = (*first, *second);
				if ExceptionHandler::java_equals(cxr, first, second) {
					jthrow!(
						JADX_RUNTIME_EXCEPTION,
						"Same handlers in try block: {}",
						TryCatchBlockAttr::to_jstring(cxr, try_block)
					);
				}
				let r: i32 = if ExceptionHandler::is_catch_all(cxr, first) {
					1
				} else if ExceptionHandler::is_catch_all(cxr, second) {
					-1
				} else {
					compare_by_type_and_name(
						root,
						&comparator,
						list_utils::first(ExceptionHandler::get_catch_types(cxr, first)),
						list_utils::first(ExceptionHandler::get_catch_types(cxr, second)),
					)
				};
				r.cmp(&0)
			});
			list
		};
		*TryCatchBlockAttr::get_handlers_mut(cx, try_block) = JList::from(sorted_handlers);
	}
}

/// Java `private static int compareByTypeAndName(Comparator<ArgType> comparator, ClassInfo first, ClassInfo second)`.
fn compare_by_type_and_name(
	root: &RootNode,
	comparator: &dyn Fn(&RootNode, &ArgType, &ArgType) -> i32,
	first: ClassInfoId,
	second: ClassInfoId,
) -> i32 {
	let r: i32 = comparator(root, &ClassInfo::get_type(root, first), &ClassInfo::get_type(root, second));
	if r == -2 {
		// on conflict sort by name
		return ClassInfo::compare_to(root, first, second) as i32;
	}
	r
}

/// Remove excHandlers that were not used when connecting.
/// Check first if the blocks are unreachable.
///
/// Java `private static void removeUnusedExcHandlers(MethodNode mth, List<TryCatchBlockAttr> tryBlocks, BlockSet blocks)`.
fn remove_unused_exc_handlers(cx: &mut Ctx<'_>, mth: MethodId, try_blocks: &[TryBlockId], blocks: &BlockSet) {
	// for-each over mth.getExceptionHandlers(): removeUnreachableBlock doesn't change that list
	let handlers: Vec<HandlerId> = MethodNode::get_exception_handlers(cx, mth).to_vec();
	for eh in handlers {
		let mut not_processed = true;
		let handler_block: Option<BlockId> = ExceptionHandler::get_handler_block(cx, eh);
		let handler_block: BlockId = match handler_block {
			None => continue,
			Some(hb) => {
				if blocks.contains(cx, hb) {
					continue;
				}
				hb
			}
		};
		for &tcb in try_blocks {
			if handlers_contains(cx, TryCatchBlockAttr::get_handlers(cx, tcb), eh) {
				not_processed = false;
				break;
			}
		}
		if not_processed {
			block_processor::remove_unreachable_block(cx, handler_block, mth);
		}
	}
}
