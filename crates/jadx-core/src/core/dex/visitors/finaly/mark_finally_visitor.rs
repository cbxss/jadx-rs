// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/MarkFinallyVisitor.java

//! This visitor is responsible for extracting finally blocks from duplicated instructions located
//! within the ends of each branch leading to the terminating point of all code paths.
//!
//! To do this, the terminating point of each handler / exit from try body is found relative to
//! every other handler / exit from try body. This, in effect, is used to identify the "scopes" of
//! each possible path within the try block and thus can be used to find a common series of included
//! blocks within the "scope" of each handler and a block to start searching from in reverse to find
//! common instructions between that and the "nominated finally" handler. These groups are described
//! by the `TryEdgeScopeGroupMap` object.
//!
//! After this, the `TraverserController` is responsible for traversing the block graphs from each
//! "scope terminus" along the blocks contained with each handlers "scope", comparing them against
//! the "nominated finally" block. If the control flow and instructions of each block match, then
//! they are added as duplicate instructions. At the end, the visitor will mark the identified
//! duplicated instructions and identified finally instructions with the respective `AFlag` to be
//! handled during regioning of the block graph.

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::{BlockKey, BlockNode};
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::trycatch::try_catch_block_attr::{self, TryCatchBlockAttr};
use crate::core::dex::trycatch::try_edge::TryEdge;
use crate::core::dex::trycatch::try_edge_scope_group_map::TryEdgeScopeGroupMap;
use crate::core::dex::visitors::finaly::same_instructions_strategy_impl::SameInstructionsStrategyImpl;
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_global_common_state;
use crate::core::dex::visitors::finaly::traverser::traverser_controller::TraverserController;
use crate::core::dex::visitors::finaly::traverser::traverser_exception::TRAVERSER_EXCEPTION;
use crate::core::dex::visitors::finaly::try_catch_edge_block_map::{self, TryCatchEdgeBlockMap};
use crate::core::dex::visitors::abstract_visitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::utils::block_utils;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::list_utils;
use crate::core::utils::pair::Pair;
use crate::core::process_class::ProcessClass;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, ClassId, HandlerId, InsnId, MethodId, Shared, TryBlockId};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::object::JavaObject;
use crate::java::util::{HashMap, HashSet, IdentityMap};
use crate::java::{JList, JResult, JStr, JStrBuilder, JavaThrowable};

/// Java annotation on the class:
/// `@JadxVisitor(name = "MarkFinallyVisitor", desc = "Search and mark duplicate code generated for
/// finally block", runAfter = SSATransform.class, runBefore = ConstInlineVisitor.class)`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { SSATransform.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.ssa.SSATransform"),
	];
	// JAVA: runBefore = { ConstInlineVisitor.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.ConstInlineVisitor"),
	];
	JadxVisitor::new(
		JStr::from("MarkFinallyVisitor"),
		JStr::from("Search and mark duplicate code generated for finally block"),
	)
		.with_run_after(RUN_AFTER)
		.with_run_before(RUN_BEFORE)
}

// Java: private static final Logger LOG = LoggerFactory.getLogger(MarkFinallyVisitor.class);
// → `tracing` macros.

/// Java `private static final class TryExtractInfo` (value class; field types per OWNERSHIP.tsv).
/// `Set<BlockNode>` / `Map<BlockNode, ..>` are keyed by `BlockKey` (`BlockNode.equals`/`hashCode`
/// read only the final `cid`), so iteration order is Java's.
struct TryExtractInfo {
	try_block: TryBlockId,
	scope_groups: TryEdgeScopeGroupMap,
	finally_handler: HandlerId,
	/// Java `Map<BlockNode, List<TryEdge>>` whose key may be null (`getTopBlock` result, PORTING
	/// rule 14c), as returned by `TryCatchBlockAttr.getHandlerFallthroughGroups`.
	scope_terminus_groups: HashMap<Option<BlockId>, Vec<TryEdge>>,
	handler_scopes: TryCatchEdgeBlockMap,
	rethrow_blocks: HashSet<BlockKey>,

	/// Java `private Set<BlockNode> completeFinallyBlocks = null;`
	complete_finally_blocks: Option<HashSet<BlockKey>>,
	/// Java `private Set<BlockNode> completeCandidateBlocks = null;`
	complete_candidate_blocks: Option<HashSet<BlockKey>>,
}

impl TryExtractInfo {
	fn new(
		try_block: TryBlockId,
		scope_groups: TryEdgeScopeGroupMap,
		finally_handler: HandlerId,
		fallthrough_groups: HashMap<Option<BlockId>, Vec<TryEdge>>,
		handler_scopes: TryCatchEdgeBlockMap,
	) -> TryExtractInfo {
		TryExtractInfo {
			try_block,
			scope_groups,
			finally_handler,
			scope_terminus_groups: fallthrough_groups,
			handler_scopes,
			rethrow_blocks: HashSet::new(),
			complete_finally_blocks: None,
			complete_candidate_blocks: None,
		}
	}
}

/// Java `public class MarkFinallyVisitor extends AbstractVisitor` (stateless).
pub struct MarkFinallyVisitor;

crate::java_object!(MarkFinallyVisitor, "jadx.core.dex.visitors.finaly.MarkFinallyVisitor");

impl MarkFinallyVisitor {
	pub fn new() -> MarkFinallyVisitor {
		MarkFinallyVisitor
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		abstract_visitor::to_jstring(self)
	}
}

impl Default for MarkFinallyVisitor {
	fn default() -> Self {
		Self::new()
	}
}

impl IDexTreeVisitor for MarkFinallyVisitor {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	/// (`abstract_visitor::get_name` currently takes no receiver, so its PORTING.md body is inlined.)
	fn get_name(&self) -> JStr {
		JStr::from(self.java_simple_name())
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		Ok(true)
	}

	/// Java `@Override public void visit(MethodNode mth)`.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
		if MethodNode::is_no_code(&*cx.root, mth) || MethodNode::is_no_exception_handlers(cx, mth) {
			return Ok(());
		}
		match java_try(|| {
			let mut implicit_handler_removed = false;
			// Java `mth.getAll(AType.TRY_BLOCKS_LIST)`: the attribute's live list (or the empty
			// list). Nothing below mutates that list object (resetTryBlocks builds a new list and
			// replaces the attribute), so a snapshot of its elements is equivalent.
			let try_blocks: Vec<TryBlockId> =
				match cx.root.arenas.methods[mth].get_all::<TryBlockId>(&a_type::TRY_BLOCKS_LIST) {
					Some(list) => list.get().get_list().to_vec(),
					None => Vec::new(),
				};
			let mut process_required_try_blocks: JList<TryBlockId> = JList::new();

			// Search through all exception handlers and:
			// - Remove implicit handlers
			// - Mark non-implicit handlers to be searched for a finally block
			for &try_block in try_blocks.iter() {
				let Some(mut try_info) = get_try_block_data(cx, mth, try_block) else {
					continue;
				};
				let finally_handler = try_info.finally_handler;
				let Some(cut_handler_blocks) = cut_handler_blocks(cx, mth, &mut try_info, finally_handler) else {
					continue;
				};
				if attempt_remove_implicit_handlers(cx, &cut_handler_blocks, &try_info) {
					implicit_handler_removed = true;
				} else {
					process_required_try_blocks.add(try_block);
				}
			}
			// If any implicit handlers have been found, remove them
			if implicit_handler_removed {
				reset_try_blocks(cx, mth, &try_blocks);
			}

			// Search through all non-implicit handlers and search for a finally block.
			let mut finally_extracted = false;
			for &try_block in process_required_try_blocks.iter() {
				// Refresh scope groups now due to implicit handlers
				let Some(mut try_info) = get_try_block_data(cx, mth, try_block) else {
					continue;
				};
				let finally_handler = try_info.finally_handler;
				cut_handler_blocks(cx, mth, &mut try_info, finally_handler);
				finally_extracted |= process_try_block(cx, mth, &mut try_info);
			}
			// If any handlers have been merged, remove them
			if finally_extracted {
				reset_try_blocks(cx, mth, &try_blocks);
			}
			Ok(())
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				tracing::error!(error = %e, "MarkFinallyVisitor error");
				undo_finally_visitor(cx, mth);
				// NotificationAttrNode.addWarnComment(String, Throwable) through the MethodNode forwarder
				// `(root, mth, warn, exc)` described in notification_attr_node.rs (root/self alias).
				MethodNode::add_warn_comment_string_throwable(
					&mut *cx.root,
					mth,
					JStr::from("Undo finally extract visitor"),
					e,
				);
			}
			// not an Exception (an Error): unchecked, propagate
			Err(e) => throw(e),
		}
		Ok(())
	}
}

/// Java `private static void resetTryBlocks(MethodNode mth, List<TryCatchBlockAttr> tryBlocks)`.
fn reset_try_blocks(cx: &mut Ctx<'_>, mth: MethodId, try_blocks: &[TryBlockId]) {
	MethodNode::clear_exception_handlers(cx, mth);
	// remove merged or empty try blocks from list in method attribute
	let mut cleared_try_blocks: JList<TryBlockId> = JList::new();
	cleared_try_blocks.add_all(try_blocks.iter().copied());
	let removed = {
		let rcx: &Ctx<'_> = &*cx;
		cleared_try_blocks.remove_if(|&t| try_catch_block_attr::is_implicit_or_merged(rcx, t))
	};
	if removed {
		cx.root.arenas.methods[mth].remove_i_jadx_attr_type(&a_type::TRY_BLOCKS_LIST);
		// AttrNode's non-interface `addAttr(type, list)` is reached through the embedded base field.
		cx.root.arenas.methods[mth]
			.notification_attr_node
			.line_attr_node
			.attr_node
			.add_attr_i_jadx_attr_type_list(&a_type::TRY_BLOCKS_LIST, cleared_try_blocks);
	}
}

/// For a given try block, attempts to calculate try block data. This includes the handler blocks
/// for each try branch, data regarding the scope of each try branch relative to every other branch,
/// and the blocks logically contained within each try branch. This information is stored via
/// internal class members and is not returned by the function.
///
/// Returns the handler identified as the "all" handler (wrapped in the try info).
fn get_try_block_data(cx: &mut Ctx<'_>, mth: MethodId, try_block: TryBlockId) -> Option<TryExtractInfo> {
	if TryCatchBlockAttr::is_merged(cx, try_block) {
		return None;
	}
	// Find the all handler
	let mut all_handler: Option<HandlerId> = None;
	let handlers: Vec<HandlerId> = TryCatchBlockAttr::get_handlers(cx, try_block).to_vec();
	for exc_handler in handlers {
		if ExceptionHandler::is_catch_all(cx, exc_handler) {
			all_handler = Some(exc_handler);
			break;
		}
	}
	let Some(all_handler) = all_handler else {
		return None;
	};
	let scope_groups: TryEdgeScopeGroupMap = TryCatchBlockAttr::get_execution_scope_groups(cx, try_block, mth);
	let fallthrough_groups: HashMap<Option<BlockId>, Vec<TryEdge>> =
		TryCatchBlockAttr::get_handler_fallthrough_groups(cx, try_block, mth, &scope_groups);
	let handler_scopes: TryCatchEdgeBlockMap =
		try_catch_edge_block_map::get_all_in_scope(cx, mth, try_block, &scope_groups, all_handler, &fallthrough_groups);
	Some(TryExtractInfo::new(try_block, scope_groups, all_handler, fallthrough_groups, handler_scopes))
}

/// Processes a try block, attempting to extract a finally by locating common instruction patterns
/// between all try branches.
///
/// Returns whether a finally block has been successfully extracted.
fn process_try_block(cx: &mut Ctx<'_>, mth: MethodId, try_info: &mut TryExtractInfo) -> bool {
	if try_info.rethrow_blocks.is_empty() {
		return false;
	}
	if extract_finally(cx, mth, try_info) {
		// Set iteration order only affects the order flags are added (no observable effect).
		let rethrow_blocks: Vec<BlockId> = try_info.rethrow_blocks.iter().map(|k| k.block).collect();
		for rethrow_block in rethrow_blocks {
			let last_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(rethrow_block)));
			let Some(last_insn) = last_insn else {
				continue;
			};
			cx.body_mut().insns[last_insn].add_a_flag(AFlag::DONT_GENERATE);
		}
		return true;
	}
	false
}

/// Java `List.remove(Object)` on a `JList<BlockNode>`.
fn remove_block_jlist(cx: &Ctx<'_>, list: &mut JList<BlockId>, block: BlockId) -> bool {
	list.remove_first(|&b| BlockNode::java_equals(cx, block, b))
}

/// Java `private static @Nullable List<BlockNode> cutHandlerBlocks(MethodNode mth,
/// TryExtractInfo tryInfo, ExceptionHandler handler)`.
///
/// Java returns either the live handler-scope list (`handlerBlocks`) or a new list; every caller
/// only reads the result, so the live list is returned as a copy.
fn cut_handler_blocks(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	try_info: &mut TryExtractInfo,
	handler: HandlerId,
) -> Option<JList<BlockId>> {
	let handler_block: Option<BlockId> = ExceptionHandler::get_handler_block(cx, handler);
	if try_info.handler_scopes.get_blocks_for_handler(cx, handler).is_none() {
		return None;
	}

	let handler_final_insn: Option<InsnId> = block_utils::get_first_insn(cx, handler_block.map(BlockRef::BlockNode));
	if let Some(final_insn) = handler_final_insn {
		if InsnNode::get_type(cx, final_insn) == InsnType::MOVE_EXCEPTION {
			// exclude block with 'move-exception'
			// (mutates the live list stored in handlerScopes, as Java does)
			let rcx: &Ctx<'_> = &*cx;
			let live = try_info
				.handler_scopes
				.get_blocks_for_handler_mut(rcx, handler)
				.expect("NPE: handlerBlocks");
			// Java `handlerBlocks.remove(handlerBlock)` (List.remove(Object), first `equals` match)
			let handler_block = handler_block.expect("NPE: handlerBlock");
			if let Some(i) = live.iter().position(|&b| BlockNode::java_equals(rcx, handler_block, b)) {
				live.remove(i);
			}
		}
	}
	// Nothing below mutates the live list (cut copies are separate lists), so read a snapshot.
	let handler_blocks: Vec<BlockId> =
		try_info.handler_scopes.get_blocks_for_handler(cx, handler).expect("NPE: handlerBlocks").clone();

	let bottom_block: Option<BlockId> = block_utils::get_bottom_block_list(cx, &handler_blocks);
	let Some(bottom_block) = bottom_block else {
		let mut msg = JStrBuilder::new();
		msg.append_str("Bottom block not found for handler: ");
		msg.append(&ExceptionHandler::to_jstring(cx, handler));
		NotificationAttrNode::add_warn(&mut *cx.root, mth, msg.build());
		return Some(JList::from(handler_blocks));
	};
	let path_exits: JList<BlockId> =
		block_utils::follow_empty_up_path_within_set_block_node_collection(cx, bottom_block, &handler_blocks);
	if path_exits.is_empty() {
		return Some(JList::from(handler_blocks));
	}
	for &path_exit in path_exits.iter() {
		// For this to be able to extract a finally, we must ensure that all paths into the handler's logic
		// end with a THROW equal to the output of the move-exception instruction located at the start of
		// this handler, if any.
		let bottom_block_last_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(path_exit)));
		let is_valid_path_exit = match (bottom_block_last_insn, handler_final_insn) {
			(Some(last_insn), Some(final_insn)) => {
				InsnNode::get_type(cx, last_insn) == InsnType::THROW
					&& InsnNode::get_args_count(cx, last_insn) > 0
					&& match InsnNode::get_result(cx, final_insn) {
						// Java `arg.equals(null)` is false.
						None => false,
						Some(result) => InsnArg::java_equals(cx, InsnNode::get_arg(cx, last_insn, 0), result),
					}
			}
			_ => false,
		};
		if !is_valid_path_exit {
			return Some(JList::from(handler_blocks));
		}
	}
	let mut cut_handler_blocks: JList<BlockId> = JList::from(handler_blocks);
	for &path_exit in path_exits.iter() {
		remove_block_jlist(cx, &mut cut_handler_blocks, path_exit);
		remove_empty_up_path(cx, &mut cut_handler_blocks, path_exit);
		try_info.rethrow_blocks.add(BlockKey::of(cx, path_exit));
	}
	Some(cut_handler_blocks)
}

/// Attempts to identify and remove an implicit try catch block.
///
/// `cut_handler_blocks`: the cut handler blocks of the all handler.
/// Returns whether the try block is implicit and has been removed.
fn attempt_remove_implicit_handlers(cx: &mut Ctx<'_>, cut_handler_blocks: &[BlockId], try_info: &TryExtractInfo) -> bool {
	if !(cut_handler_blocks.is_empty() || block_utils::is_all_blocks_empty(cx, cut_handler_blocks)) {
		return false;
	}
	// remove empty catch
	let try_block: TryBlockId =
		ExceptionHandler::get_try_block(cx, try_info.finally_handler).expect("NPE: finallyHandler.getTryBlock()");
	TryCatchBlockAttr::remove_handler(cx, try_block, try_info.finally_handler);
	true
}

/// Search and mark common code from 'try' block and 'handlers'.
fn extract_finally(cx: &mut Ctx<'_>, mth: MethodId, try_info: &mut TryExtractInfo) -> bool {
	// Get all handlers from this and inner try blocks.
	let has_inner_blocks = !TryCatchBlockAttr::get_inner_try_blocks(cx, try_info.try_block).is_empty();
	let handlers: JList<HandlerId> = get_handlers_for_try_catch(cx, try_info.try_block);
	if handlers.is_empty() {
		return false;
	}
	let insns: Option<IdentityMap<InsnId, JList<InsnId>>> = find_common_insns(cx, mth, try_info);
	let insns = match insns {
		Some(insns) if !insns.is_empty() => insns,
		_ => return false,
	};
	// JAVA-NONDET: Java's `HashSet<InsnNode>` / `HashMap<InsnNode, ..>` use identity hash codes;
	// insertion order stands in for Java's per-run iteration order.
	let mut ignored_finally_insns: IdentityMap<InsnId, ()> = IdentityMap::default();
	let mut ignored_candidate_insns: IdentityMap<InsnId, ()> = IdentityMap::default();
	let mut insn_map: IdentityMap<InsnId, JList<InsnId>> = IdentityMap::default();
	for (&finally_insn, candidate_insns) in insns.iter() {
		// For an instruction to have matched, the number of times it has been found must be
		// equal to the number of edges that the exception handler has which aren't the
		// finally handler.
		if candidate_insns.len() as i32 != try_info.handler_scopes.size().wrapping_sub(1) {
			ignored_finally_insns.insert(finally_insn, ());
			for &c in candidate_insns.iter() {
				ignored_candidate_insns.insert(c, ());
			}
			// TODO: Add support for partial `catch (Throwable)` finally clauses.
			// continue;
			return false;
		}

		insn_map.insert(finally_insn, candidate_insns.clone());
	}
	for (&finally_insn, candidate_insns) in insn_map.iter() {
		cx.body_mut().insns[finally_insn].add_a_flag(AFlag::FINALLY_INSNS);
		for &candidate_insn in candidate_insns.iter() {
			copy_code_vars_insn_node_insn_node(cx, finally_insn, candidate_insn);
			cx.body_mut().insns[candidate_insn].add_a_flag(AFlag::DONT_GENERATE);
		}
	}
	let complete_finally_blocks: Vec<BlockId> = try_info
		.complete_finally_blocks
		.as_ref()
		.expect("NPE: completeFinallyBlocks")
		.iter()
		.map(|k| k.block)
		.collect();
	for finally_block in complete_finally_blocks {
		if list_utils::any_match(BlockNode::get_instructions(cx, finally_block), |i| ignored_finally_insns.contains_key(i)) {
			// If this block contains an instruction which was not found in all try edges,
			// don't mark it as a finally block.
			continue;
		}
		cx.body_mut().blocks[finally_block].add_a_flag(AFlag::FINALLY_INSNS);
	}
	let complete_candidate_blocks: Vec<BlockId> = try_info
		.complete_candidate_blocks
		.as_ref()
		.expect("NPE: completeCandidateBlocks")
		.iter()
		.map(|k| k.block)
		.collect();
	for candidate_block in complete_candidate_blocks {
		if list_utils::any_match(BlockNode::get_instructions(cx, candidate_block), |i| {
			ignored_candidate_insns.contains_key(i)
		}) {
			// If this block contains an instruction which was found to "duplicate" a finally
			// instruction which was not found in all try edges, don't mark it as a duplicated
			// block.
			continue;
		}
		cx.body_mut().blocks[candidate_block].add_a_flag(AFlag::DONT_GENERATE);
	}

	// If any scope has been merged with the fallthrough case of the try catch, don't merge inner trys.
	// Otherwise, merge inner trys.
	let merged_fallthrough_scope = list_utils::any_match(try_info.scope_groups.get_merged_scopes(), |scope_pair: &Pair<TryEdge>| {
		scope_pair.get_first().is_not_handler_exit()
	});
	let merge_inner_try_blocks = has_inner_blocks && !merged_fallthrough_scope;

	ExceptionHandler::set_finally(cx, try_info.finally_handler, true);
	if merge_inner_try_blocks {
		// Java holds the live `innerTryBlocks` list; the loop body doesn't modify it.
		let inner_try_blocks: Vec<TryBlockId> = TryCatchBlockAttr::get_inner_try_blocks(cx, try_info.try_block).to_vec();
		for inner_try_block in inner_try_blocks {
			let inner_handlers: Vec<HandlerId> = TryCatchBlockAttr::get_handlers(cx, inner_try_block).to_vec();
			TryCatchBlockAttr::get_handlers_mut(cx, try_info.try_block).add_all(inner_handlers);
			let inner_blocks: Vec<BlockId> = TryCatchBlockAttr::get_blocks(cx, inner_try_block).to_vec();
			TryCatchBlockAttr::get_blocks_mut(cx, try_info.try_block).add_all(inner_blocks);
			TryCatchBlockAttr::set_merged(cx, inner_try_block, true);
		}
		let distinct: JList<BlockId> = list_utils::distinct_list(TryCatchBlockAttr::get_blocks(cx, try_info.try_block));
		TryCatchBlockAttr::set_blocks(cx, try_info.try_block, distinct);
		TryCatchBlockAttr::get_inner_try_blocks_mut(cx, try_info.try_block).clear();
	}
	true
}

/// Gets a list of every exception handler attached to this try block, including handlers of inner
/// try blocks.
///
/// Java returns either a new list or the live `getHandlers()` list; the only caller reads
/// `isEmpty()`, so a copy is returned.
fn get_handlers_for_try_catch(cx: &Ctx<'_>, try_block: TryBlockId) -> JList<HandlerId> {
	let has_inner_blocks = !TryCatchBlockAttr::get_inner_try_blocks(cx, try_block).is_empty();
	let mut handlers: JList<HandlerId> = JList::new();
	if has_inner_blocks {
		// collect handlers from this and all inner blocks
		handlers.add_all(TryCatchBlockAttr::get_handlers(cx, try_block).iter().copied());
		for &inner_try_block in TryCatchBlockAttr::get_inner_try_blocks(cx, try_block).iter() {
			handlers.add_all(get_handlers_for_try_catch(cx, inner_try_block).into_iter());
		}
	} else {
		handlers.add_all(TryCatchBlockAttr::get_handlers(cx, try_block).iter().copied());
	}
	handlers
}

/// Java `private static @Nullable Map<InsnNode, List<InsnNode>> findCommonInsns(MethodNode mth,
/// TryExtractInfo tryInfo)`.
///
/// JAVA-NONDET: Java's `HashMap<InsnNode, ..>` is keyed by identity hash; `IdentityMap` keeps
/// insertion order instead.
fn find_common_insns(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	try_info: &mut TryExtractInfo,
) -> Option<IdentityMap<InsnId, JList<InsnId>>> {
	// Nullable: Java only dereferences it (NPE) inside the TraverserActivePathState constructor.
	let all_handler_blocks: Option<Vec<BlockId>> =
		try_info.handler_scopes.get_blocks_for_handler(cx, try_info.finally_handler).cloned();
	let finally_scope_terminus: Option<BlockId> = get_terminus_for_handler(cx, try_info.finally_handler, try_info);
	let Some(finally_scope_terminus) = finally_scope_terminus else {
		return None;
	};
	let mut matching_insns: IdentityMap<InsnId, JList<InsnId>> = IdentityMap::default();
	// The loop body doesn't modify handlerScopes; iterate a snapshot of its keys.
	let edges: Vec<TryEdge> = try_info.handler_scopes.key_set().copied().collect();
	for edge in edges {
		if edge.is_handler_exit() && edge.get_exception_handler() == try_info.finally_handler {
			continue;
		}
		let handler_blocks: Vec<BlockId> = try_info.handler_scopes.get(cx, &edge).expect("NPE: handlerBlocks").clone();
		// Java `BlockNode scopeTerminus = null;` (a matched null key leaves it null → throw below)
		let mut scope_terminus: Option<BlockId> = None;
		let terminus_keys: Vec<Option<BlockId>> = try_info.scope_terminus_groups.keys().copied().collect();
		for edge_terminus_block in terminus_keys {
			let edges_with_terminus: &Vec<TryEdge> =
				try_info.scope_terminus_groups.get(&edge_terminus_block).expect("NPE: edgesWithTerminus");
			if edges_with_terminus.iter().any(|e| edge.java_equals(cx, e)) {
				scope_terminus = edge_terminus_block;
				break;
			}
		}
		let Some(scope_terminus) = scope_terminus else {
			let mut msg = JStrBuilder::new();
			msg.append_str("Expected to find fallthrough terminus for handler ");
			msg.append(&edge.to_jstring(cx));
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
		};
		let comparator_state: Shared<TraverserActivePathState> =
			TraverserActivePathState::new_method_node_same_instructions_strategy_block_node_block_node_list_list(
				cx,
				mth,
				SameInstructionsStrategyImpl::new(),
				finally_scope_terminus,
				scope_terminus,
				all_handler_blocks.as_deref().expect("NPE: allHandlerBlocks"),
				&handler_blocks,
			);
		let controller = TraverserController::new();
		// Rust-only: the global common state caches path states that point back at it (Rc cycle);
		// `teardown` breaks the cycle once this search is done. No Java counterpart (GC).
		let common = comparator_state.get_ref().get_global_common_state();
		let path_results: JList<Shared<TraverserActivePathState>> = match controller.process(cx, comparator_state) {
			Ok(path_results) => path_results,
			Err(e) if e.is_instance_of(&TRAVERSER_EXCEPTION) => {
				tracing::error!(error = %e, "Could not search for finally duplicate instructions in path");
				traverser_global_common_state::teardown(&common);
				return None;
			}
			// `process` declares only `throws TraverserException`
			Err(e) => {
				traverser_global_common_state::teardown(&common);
				throw(e)
			}
		};
		let mut complete_finally: HashSet<BlockKey> = HashSet::new();
		let mut complete_candidate: HashSet<BlockKey> = HashSet::new();
		for path_result in path_results.iter() {
			// JAVA-NONDET: `Set<Pair<InsnNode>>` order follows identity hash codes in Java.
			let matched: Vec<Pair<InsnId>> = path_result.get_ref().get_matched_insns().get_ref().iter().cloned().collect();
			for matching_insn_pair in matched.iter() {
				let finally_insn: InsnId = *matching_insn_pair.get_first();
				let candidate_insn: InsnId = *matching_insn_pair.get_second();
				let candidate_insns_list: &mut JList<InsnId>;
				if !matching_insns.contains_key(&finally_insn) {
					// Java `new LinkedList<>()`
					matching_insns.insert(finally_insn, JList::new());
					candidate_insns_list = matching_insns.get_mut(&finally_insn).expect("just inserted");
				} else {
					candidate_insns_list = matching_insns.get_mut(&finally_insn).expect("containsKey");
				}
				candidate_insns_list.add(candidate_insn);
			}
			let fully_finally: HashSet<BlockKey> = path_result.get_ref().get_all_fully_matched_finally_blocks();
			for &b in fully_finally.iter() {
				complete_finally.add(b);
			}
			let fully_candidate: HashSet<BlockKey> = path_result.get_ref().get_all_fully_matched_candidate_blocks();
			for &b in fully_candidate.iter() {
				complete_candidate.add(b);
			}
		}
		traverser_global_common_state::teardown(&common);
		match try_info.complete_finally_blocks.as_mut() {
			None => {
				try_info.complete_finally_blocks = Some(complete_finally);
			}
			Some(existing) => {
				existing.retain(|b| complete_finally.contains(b));
			}
		}
		match try_info.complete_candidate_blocks.as_mut() {
			None => {
				try_info.complete_candidate_blocks = Some(complete_candidate);
			}
			Some(existing) => {
				for &b in complete_candidate.iter() {
					existing.add(b);
				}
			}
		}
	}
	Some(matching_insns)
}

/// Java `private static void removeEmptyUpPath(List<BlockNode> handlerBlocks, BlockNode startBlock)`.
fn remove_empty_up_path(cx: &Ctx<'_>, handler_blocks: &mut JList<BlockId>, start_block: BlockId) {
	for &pred in BlockNode::get_predecessors(cx, start_block).iter() {
		if BlockNode::is_empty(cx, pred) {
			if remove_block_jlist(cx, handler_blocks, pred) && !block_utils::is_back_edge(cx, pred, Some(start_block)) {
				remove_empty_up_path(cx, handler_blocks, pred);
			}
		}
	}
}

/// Java `private static void copyCodeVars(InsnNode fromInsn, InsnNode toInsn)`.
fn copy_code_vars_insn_node_insn_node(cx: &mut Ctx<'_>, from_insn: InsnId, to_insn: InsnId) {
	let from_result = InsnNode::get_result(cx, from_insn);
	let to_result = InsnNode::get_result(cx, to_insn);
	copy_code_vars_insn_arg_insn_arg(cx, from_result, to_result);
	let args_count: i32 = InsnNode::get_args_count(cx, from_insn);
	for i in 0..args_count {
		let from_arg = InsnNode::get_arg(cx, from_insn, i);
		let to_arg = InsnNode::get_arg(cx, to_insn, i);
		copy_code_vars_insn_arg_insn_arg(cx, Some(from_arg), Some(to_arg));
	}
}

/// Java `private static void copyCodeVars(InsnArg fromArg, InsnArg toArg)`.
fn copy_code_vars_insn_arg_insn_arg(cx: &mut Ctx<'_>, from_arg: Option<ArgId>, to_arg: Option<ArgId>) {
	let (Some(from_arg), Some(to_arg)) = (from_arg, to_arg) else {
		return;
	};
	if !InsnArg::is_register(cx, from_arg) || !InsnArg::is_register(cx, to_arg) {
		return;
	}
	let from_ssa_var = RegisterArg::get_s_var(cx, from_arg).expect("NPE: fromArg.getSVar()");
	let to_ssa_var = RegisterArg::get_s_var(cx, to_arg).expect("NPE: toArg.getSVar()");
	let code_var = SSAVar::get_code_var(cx, from_ssa_var);
	SSAVar::set_code_var(cx, to_ssa_var, code_var);
}

/// Reload method without applying this visitor
fn undo_finally_visitor(cx: &mut Ctx<'_>, mth: MethodId) {
	// Java:
	// try {
	//     mth.root().getProcessClasses().processMethodUntilVisitor(mth, "MarkFinallyVisitor", false);
	// } catch (Exception e) {
	//     mth.addError("Undo finally extract failed", e);
	// }
	// `ProcessClass::process_method_until_visitor` runs on `mth.root().getProcessClasses()`.
	// This runs inside this pass's own visit: the outer `process()` holds a shared guard on it,
	// and `process_method_until_visitor` reads every pass name (this one included) through nested
	// shared guards (PORTING.md 18b). The method is unloaded/reloaded in place (new body, new
	// epoch, 18f): no body IDs are held across this call. Guard conflicts are re-raised by
	// `java_try` (18g), so the catch below fires only on real reload failures (as in Java).
	match java_try(|| {
		ProcessClass::process_method_until_visitor(cx, mth, &JStr::from("MarkFinallyVisitor"), false);
		Ok(())
	}) {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			MethodNode::add_error(&mut *cx.root, mth, JStr::from("Undo finally extract failed"), e);
		}
		// not an Exception (an Error): unchecked, propagate
		Err(e) => throw(e),
	}
}

/// Java `private static @Nullable BlockNode getTerminusForHandler(ExceptionHandler handler,
/// TryExtractInfo tryInfo)`.
fn get_terminus_for_handler(cx: &Ctx<'_>, handler: HandlerId, try_info: &TryExtractInfo) -> Option<BlockId> {
	// The key may be null (Java then returns null).
	for (&terminus, edges_with_terminus) in try_info.scope_terminus_groups.iter() {
		for edge in edges_with_terminus.iter() {
			if edge.is_not_handler_exit() {
				continue;
			}
			if ExceptionHandler::java_equals(cx, edge.get_exception_handler(), handler) {
				return terminus;
			}
		}
	}
	None
}
