// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/handlers/BaseBlockTraverserHandler.java

//! Java `public class BaseBlockTraverserHandler extends AbstractBlockPathTraverserHandler`.
//!
//! The Java class has no fields of its own; its only state is the inherited `stateRef`, which the
//! base carries in its kind variant `AbstractBlockPathTraverserHandlerKind::BaseBlockTraverserHandler`.
//! The constructors build that base value (Java `super(..)`). The override `handle()` is the body
//! the base dispatches to, so it lives here as the associated function `BaseBlockTraverserHandler::handle`.
//!
//! Types: a `TraverserState` is an identity object held as `Shared<TraverserState>` (see
//! `traverser_state.rs`), and `AtomicReference<TraverserState>` is `TraverserStateRef`
//! (`Shared<Option<Shared<TraverserState>>>`, see `traverser_active_path_state.rs`), so that
//! `getReferenceForState` can hand back the very reference object this handler then `set`s.

use crate::core::dex::visitors::finaly::traverser::handlers::abstract_block_path_traverser_handler::{
	AbstractBlockPathTraverserHandler, AbstractBlockPathTraverserHandlerKind,
};
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::{
	TraverserActivePathState, TraverserStateRef,
};
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::TraverserState;
use crate::core::dex::visitors::finaly::traverser::visitors::implicit_insn_block_traverser_visitor::ImplicitInsnBlockTraverserVisitor;
use crate::core::dex::visitors::finaly::traverser::visitors::path_end_block_traverser_visitor::PathEndBlockTraverserVisitor;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::ids::BlockId;
use crate::ir::Shared;
use crate::jthrow;

/// Java `public class BaseBlockTraverserHandler`.
pub struct BaseBlockTraverserHandler;

impl BaseBlockTraverserHandler {
	/// Java `public BaseBlockTraverserHandler(TraverserState initialState)`: `super(initialState)`.
	pub fn new_traverser_state(initial_state: Shared<TraverserState>) -> AbstractBlockPathTraverserHandler {
		let state_ref = AbstractBlockPathTraverserHandler::new_traverser_state(initial_state);
		AbstractBlockPathTraverserHandler::new_kind(AbstractBlockPathTraverserHandlerKind::BaseBlockTraverserHandler(
			state_ref,
		))
	}

	/// Java `public BaseBlockTraverserHandler(AtomicReference<TraverserState> initialStateRef)`:
	/// `super(initialStateRef)`, sharing the same reference object.
	pub fn new_atomic_reference(initial_state_ref: TraverserStateRef) -> AbstractBlockPathTraverserHandler {
		let state_ref = AbstractBlockPathTraverserHandler::new_atomic_reference(initial_state_ref);
		AbstractBlockPathTraverserHandler::new_kind(AbstractBlockPathTraverserHandlerKind::BaseBlockTraverserHandler(
			state_ref,
		))
	}

	/// Java `@Override protected void handle()`. No checked exception is declared, so it returns
	/// `()`; the unchecked `JadxRuntimeException`s unwind.
	pub(crate) fn handle(cx: &mut Ctx<'_>, this: &AbstractBlockPathTraverserHandler) {
		// JAVA: TraverserBlockInfo blockInsnInfo = getState().getBlockInsnInfo();
		// The guard is scoped so no borrow of the state is held across the visitors below; only
		// `blockInsnInfo.getBlock()` is used later, so it is read here.
		let block: BlockId = {
			let state = this.get_state();
			let state_guard = state.get_ref();
			match state_guard.get_block_insn_info() {
				Some(block_insn_info) => block_insn_info.get_block(),
				None => jthrow!(
					JADX_RUNTIME_EXCEPTION,
					// JAVA: getClass().getSimpleName(); BaseBlockTraverserHandler has no subclasses.
					"Expected to find block info within BaseBlockTraverserHandler"
				),
			}
		};
		let comparator: Shared<TraverserActivePathState> = this.get_state().get_ref().get_comparator_state();
		let state_ref: TraverserStateRef = match comparator.get_ref().get_reference_for_state(&this.get_state()) {
			Some(state_ref) => state_ref,
			None => jthrow!(JADX_RUNTIME_EXCEPTION, "Orphaned traverser state"),
		};
		let implicit_visitor = ImplicitInsnBlockTraverserVisitor::new(this.get_state());
		let state_after_implicit: Shared<TraverserState> = implicit_visitor.visit(cx, block);
		let path_end_visitor = PathEndBlockTraverserVisitor::new(state_after_implicit);
		let next_state: Shared<TraverserState> = path_end_visitor.visit(cx, block);

		// JAVA: stateRef.set(nextState);
		*state_ref.get() = Some(next_state);
	}
}
