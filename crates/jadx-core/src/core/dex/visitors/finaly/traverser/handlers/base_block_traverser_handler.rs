// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/handlers/BaseBlockTraverserHandler.java

//! Java `public class BaseBlockTraverserHandler extends AbstractBlockPathTraverserHandler`.
//!
//! The Java class has no fields of its own; its only state is the inherited `stateRef`, which the
//! base carries in its kind variant `AbstractBlockPathTraverserHandlerKind::BaseBlockTraverserHandler`.
//! The constructors build that base value (Java `super(..)`). The override `handle()` is the body
//! the base dispatches to, so it lives here as the associated function `BaseBlockTraverserHandler::handle`.

use crate::core::dex::visitors::finaly::traverser::handlers::abstract_block_path_traverser_handler::{
	AbstractBlockPathTraverserHandler, AbstractBlockPathTraverserHandlerKind,
};
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::TraverserState;
use crate::core::dex::visitors::finaly::traverser::visitors::implicit_insn_block_traverser_visitor::ImplicitInsnBlockTraverserVisitor;
use crate::core::dex::visitors::finaly::traverser::visitors::path_end_block_traverser_visitor::PathEndBlockTraverserVisitor;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::ids::BlockId;
use crate::java::AtomicRef;
use crate::jthrow;

/// Java `public class BaseBlockTraverserHandler`.
pub struct BaseBlockTraverserHandler;

impl BaseBlockTraverserHandler {
	/// Java `public BaseBlockTraverserHandler(TraverserState initialState)`: `super(initialState)`.
	pub fn new_traverser_state(initial_state: TraverserState) -> AbstractBlockPathTraverserHandler {
		let state_ref = AbstractBlockPathTraverserHandler::new_traverser_state(initial_state);
		AbstractBlockPathTraverserHandler::new_kind(AbstractBlockPathTraverserHandlerKind::BaseBlockTraverserHandler(
			state_ref,
		))
	}

	/// Java `public BaseBlockTraverserHandler(AtomicReference<TraverserState> initialStateRef)`:
	/// `super(initialStateRef)`, sharing the same reference object.
	pub fn new_atomic_reference(initial_state_ref: AtomicRef<TraverserState>) -> AbstractBlockPathTraverserHandler {
		let state_ref = AbstractBlockPathTraverserHandler::new_atomic_reference(initial_state_ref);
		AbstractBlockPathTraverserHandler::new_kind(AbstractBlockPathTraverserHandlerKind::BaseBlockTraverserHandler(
			state_ref,
		))
	}

	/// Java `@Override protected void handle()`. No checked exception is declared, so it returns
	/// `()`; the unchecked `JadxRuntimeException`s unwind.
	pub(crate) fn handle(cx: &mut Ctx<'_>, this: &AbstractBlockPathTraverserHandler) {
		let state = this.get_state();
		let block_insn_info = match state.get_block_insn_info() {
			Some(block_insn_info) => block_insn_info,
			None => jthrow!(
				JADX_RUNTIME_EXCEPTION,
				"Expected to find block info within BaseBlockTraverserHandler"
			),
		};
		let comparator = state.get_comparator_state();
		let state_ref = match comparator.get_reference_for_state(&state) {
			Some(state_ref) => state_ref,
			None => jthrow!(JADX_RUNTIME_EXCEPTION, "Orphaned traverser state"),
		};
		let block: BlockId = block_insn_info.get_block();
		let implicit_visitor = ImplicitInsnBlockTraverserVisitor::new(state);
		let state_after_implicit: TraverserState = implicit_visitor.visit(cx, block);
		let path_end_visitor = PathEndBlockTraverserVisitor::new(state_after_implicit);
		let next_state: TraverserState = path_end_visitor.visit(cx, block);

		state_ref.set(next_state);
	}
}
