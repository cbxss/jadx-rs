// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/handlers/PredecessorBlockPathTraverserHandler.java

//! Java `public final class PredecessorBlockPathTraverserHandler<T extends TraverserState &
//! ISourceBlockState> extends AbstractBlockPathTraverserHandler`.
//!
//! The Java class has no struct of its own beyond its superclass: the base file's
//! `AbstractBlockPathTraverserHandlerKind::PredecessorBlockPathTraverserHandler(stateRef,
//! sourceBlockState)` variant holds both fields. This file holds the two constructors (`new_t`,
//! `new_atomic_reference`, from OVERLOADS.tsv) and the `handle()` body, which the base dispatches to.
//!
//! The generic `T` is `TraverserState` (the Rust type that covers every state subtype, see
//! `traverser_state.rs`). The `ISourceBlockState` view of `T` is `Shared<dyn ISourceBlockState>`
//! (PORTING.md rule 9); converting a `TraverserState` value into that view needs an
//! `ISourceBlockState` implementation on the state type that is not available in this file, so the
//! two conversions are `todo!`s. OWNERSHIP.tsv row for `sourceBlockState` says the bare
//! `ISourceBlockState`, which conflicts with rule 9; the choice here follows the base file and
//! `i_source_block_state.rs`.

use crate::core::dex::visitors::finaly::traverser::handlers::abstract_block_path_traverser_handler::{
	AbstractBlockPathTraverserHandler, AbstractBlockPathTraverserHandlerKind,
};
use crate::core::dex::visitors::finaly::traverser::state::i_source_block_state::ISourceBlockState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::TraverserState;
use crate::core::dex::visitors::finaly::traverser::visitors::abstract_block_traverser_visitor::AbstractBlockTraverserVisitor;
use crate::core::dex::visitors::finaly::traverser::visitors::predecessor_block_traverser_visitor::PredecessorBlockTraverserVisitor;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, Shared};
use crate::java::AtomicRef;

/// Java `PredecessorBlockPathTraverserHandler(T initialState)`.
///
/// `super(initialState)` creates `stateRef`; `this.sourceBlockState = initialState;` stores the
/// same state viewed as `ISourceBlockState`.
pub(crate) fn new_t(initial_state: TraverserState) -> AbstractBlockPathTraverserHandler {
	// JAVA: this.sourceBlockState = initialState; (T extends TraverserState & ISourceBlockState)
	let source_block_state: Shared<dyn ISourceBlockState> =
		todo!("PredecessorBlockPathTraverserHandler.java:19: need a TraverserState -> dyn ISourceBlockState view (ISourceBlockState implemented on NoBlockTraverserState, not in this file)");
	// JAVA: super(initialState) -> stateRef = new AtomicReference<>(initialState)
	let state_ref = AbstractBlockPathTraverserHandler::new_traverser_state(initial_state);
	AbstractBlockPathTraverserHandler::new_kind(
		AbstractBlockPathTraverserHandlerKind::PredecessorBlockPathTraverserHandler(state_ref, source_block_state),
	)
}

/// Java `PredecessorBlockPathTraverserHandler(AtomicReference<T> initialStateRef)`.
///
/// `super(initialStateRef)` stores the same reference as `stateRef`;
/// `this.sourceBlockState = initialStateRef.get();` stores the current state viewed as
/// `ISourceBlockState`.
pub(crate) fn new_atomic_reference(initial_state_ref: AtomicRef<TraverserState>) -> AbstractBlockPathTraverserHandler {
	// JAVA: super(initialStateRef) -> stateRef = initialStateRef (same reference, not a copy)
	let state_ref = AbstractBlockPathTraverserHandler::new_atomic_reference(initial_state_ref.clone());
	// JAVA: this.sourceBlockState = initialStateRef.get(); (T extends TraverserState & ISourceBlockState)
	let source_block_state: Shared<dyn ISourceBlockState> =
		todo!("PredecessorBlockPathTraverserHandler.java:24: need a TraverserState -> dyn ISourceBlockState view of initialStateRef.get() (ISourceBlockState implemented on NoBlockTraverserState, not in this file)");
	AbstractBlockPathTraverserHandler::new_kind(
		AbstractBlockPathTraverserHandlerKind::PredecessorBlockPathTraverserHandler(state_ref, source_block_state),
	)
}

/// Java `protected void handle()` (override of the abstract `handle() throws TraverserException`;
/// the override declares no checked exception).
///
/// `this` is the base value whose kind is `PredecessorBlockPathTraverserHandler`; the base's
/// `handle` dispatches here, so the subclass fields are always present.
pub(crate) fn handle(cx: &mut Ctx<'_>, this: &AbstractBlockPathTraverserHandler) {
	let AbstractBlockPathTraverserHandlerKind::PredecessorBlockPathTraverserHandler(_, source_block_state) = &this.kind
	else {
		unreachable!("PredecessorBlockPathTraverserHandler.handle called on another handler kind");
	};
	let base_state: TraverserState = this.get_state();
	let comparator: &TraverserActivePathState = base_state.get_comparator_state();
	let Some(state_ref) = comparator.get_reference_for_state(&base_state) else {
		crate::jthrow!(JADX_RUNTIME_EXCEPTION, "Orphaned traverser state");
	};
	let source_block: BlockId = source_block_state.get().get_source_block();
	let visitor: AbstractBlockTraverserVisitor = PredecessorBlockTraverserVisitor::new(base_state);
	let next_state: TraverserState = visitor.visit(cx, source_block);

	state_ref.set(next_state);
}
