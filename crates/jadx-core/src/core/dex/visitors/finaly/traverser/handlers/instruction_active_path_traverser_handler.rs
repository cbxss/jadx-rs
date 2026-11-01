// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/handlers/InstructionActivePathTraverserHandler.java

//! Java `public final class InstructionActivePathTraverserHandler extends AbstractActivePathTraverserHandler`.
//!
//! Per PORTING.md resolved question 5 the subclass file holds the subclass constructor
//! (`InstructionActivePathTraverserHandler::new(state) -> AbstractActivePathTraverserHandler`)
//! and the body of its `handle()` override as an associated function taking the base. The unit
//! struct is the Java class name only; its state is the base's kind payload.
//!
//! Nested `UnresolvableBlockException extends TraverserException` is ported in this file, with
//! its own runtime class and parent `TRAVERSER_EXCEPTION`.

use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::visitors::finaly::traverser::handlers::abstract_active_path_traverser_handler::{
	AbstractActivePathTraverserHandler, AbstractActivePathTraverserHandlerKind,
};
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::TraverserState;
use crate::core::dex::visitors::finaly::traverser::traverser_exception::TRAVERSER_EXCEPTION;
use crate::core::dex::visitors::finaly::traverser::visitors::comparator::instruction_block_comparator_traverser_visitor::InstructionBlockComparatorTraverserVisitor;
use crate::ir::context::Ctx;
use crate::ir::ids::BlockId;
use crate::ir::Shared;
use crate::java::exceptions::{JavaThrowable, ThrowableClass};
use crate::java::jstr::{JStr, JStrBuilder};
use crate::java::{JList, JResult};

/// The Java class `jadx.core.dex.visitors.finaly.traverser.handlers.InstructionActivePathTraverserHandler$UnresolvableBlockException`.
pub static UNRESOLVABLE_BLOCK_EXCEPTION: ThrowableClass = ThrowableClass {
	name: "jadx.core.dex.visitors.finaly.traverser.handlers.InstructionActivePathTraverserHandler$UnresolvableBlockException",
	parent: Some(&TRAVERSER_EXCEPTION),
};

/// Java `public static final class UnresolvableBlockException extends TraverserException`.
pub struct UnresolvableBlockException;

impl UnresolvableBlockException {
	/// Java `public UnresolvableBlockException(BlockNode block, String reason)`:
	/// `super("A block, " + block.toString() + ", could not have instructions compared.\n\t" + reason)`.
	pub fn new(cx: &Ctx<'_>, block: BlockId, reason: JStr) -> JavaThrowable {
		let mut sb = JStrBuilder::new();
		sb.append_str("A block, ");
		sb.append(&BlockNode::to_jstring(cx, block));
		sb.append_str(", could not have instructions compared.\n\t");
		sb.append(&reason);
		JavaThrowable::new(&UNRESOLVABLE_BLOCK_EXCEPTION, sb.build())
	}
}

/// Java `public final class InstructionActivePathTraverserHandler`. A zero-size marker for the
/// subclass; the comparator state lives in the base's kind payload.
pub struct InstructionActivePathTraverserHandler;

impl InstructionActivePathTraverserHandler {
	/// Java `public InstructionActivePathTraverserHandler(TraverserActivePathState state) { super(state); }`
	pub fn new(state: TraverserActivePathState) -> AbstractActivePathTraverserHandler {
		AbstractActivePathTraverserHandler::new_kind(
			AbstractActivePathTraverserHandlerKind::InstructionActivePathTraverserHandler(state),
		)
	}

	/// Java `@Override protected List<TraverserActivePathState> handle() throws TraverserException`.
	pub(crate) fn handle(
		cx: &mut Ctx<'_>,
		this: &AbstractActivePathTraverserHandler,
	) -> JResult<JList<Shared<TraverserActivePathState>>> {
		// JAVA: TraverserActivePathState comparator = getComparator();
		// The comparator is an aliased Java object, so it is a `Shared` handle; `get()` / `get_ref()`
		// take `&self`, which is enough for the writes made by visit() (no `&mut` on the base needed).
		let comparator: Shared<TraverserActivePathState> = this.get_comparator().clone();
		// JAVA: TraverserGlobalCommonState commonState = comparator.getGlobalCommonState();
		let common_state = comparator.get().get_global_common_state();

		// JAVA: TraverserState finallyState = comparator.getFinallyState();
		let finally_state: Shared<TraverserState> = comparator.get().get_finally_state();
		// JAVA: TraverserState candidateState = comparator.getCandidateState();
		let candidate_state: Shared<TraverserState> = comparator.get().get_candidate_state();

		// JAVA: TraverserBlockInfo finallyBlockInfo = finallyState.getBlockInsnInfo();
		// JAVA: BlockNode finallyBlock = finallyBlockInfo.getBlock();
		let finally_block: BlockId = finally_state
			.get()
			.get_block_insn_info()
			.expect("NullPointerException: finallyBlockInfo is null")
			.get_block();
		// JAVA: TraverserBlockInfo candidateBlockInfo = candidateState.getBlockInsnInfo();
		// JAVA: BlockNode candidateBlock = candidateBlockInfo.getBlock();
		let candidate_block: BlockId = candidate_state
			.get()
			.get_block_insn_info()
			.expect("NullPointerException: candidateBlockInfo is null")
			.get_block();

		// JAVA: InstructionBlockComparatorTraverserVisitor visitor = new InstructionBlockComparatorTraverserVisitor();
		let visitor = InstructionBlockComparatorTraverserVisitor::new();
		// JAVA: TraverserActivePathState newState = visitor.visit(comparator);
		// Virtual dispatch of AbstractTraverserComparatorVisitor.visit to the final subclass override;
		// the override takes the aliased state handle (`&Shared`), the same object as `comparator`.
		let new_state: Shared<TraverserActivePathState> =
			InstructionBlockComparatorTraverserVisitor::visit(&visitor, cx, &comparator);

		// JAVA: if (finallyBlock != null && candidateBlock != null) {
		// The condition always holds: OWNERSHIP.tsv TraverserBlockInfo.block is non-null, so the
		// branch is kept and always taken.
		{
			// JAVA: commonState.addCachedStateFor(finallyBlock, candidateBlock, List.of(newState));
			// todo: TraverserGlobalCommonState::add_cached_state_for takes `Vec<TraverserActivePathState>`
			// (value), so the cached List.of(newState) cannot alias the returned `Shared` handle; a clone
			// would break the Java identity between the cache entry and the returned state.
			let _ = (&common_state, finally_block, candidate_block, &new_state);
			todo!(
				"InstructionActivePathTraverserHandler.java:42: commonState.addCachedStateFor takes Vec<TraverserActivePathState> (value) in traverser_global_common_state.rs; List.of(newState) cannot alias the returned Shared<TraverserActivePathState>"
			);
		}
		// JAVA: return List.of(newState);
		Ok(JList::singleton_list(new_state))
	}
}
