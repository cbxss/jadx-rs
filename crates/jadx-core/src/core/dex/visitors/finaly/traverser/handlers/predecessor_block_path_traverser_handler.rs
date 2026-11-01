// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/handlers/PredecessorBlockPathTraverserHandler.java

//! Java `public final class PredecessorBlockPathTraverserHandler<T extends TraverserState &
//! ISourceBlockState> extends AbstractBlockPathTraverserHandler`.
//!
//! The Java class has no struct of its own beyond its superclass: the base file's
//! `AbstractBlockPathTraverserHandlerKind::PredecessorBlockPathTraverserHandler(stateRef,
//! sourceBlockState)` variant holds both fields. This file holds the two constructors (`new_t`,
//! `new_atomic_reference`, from OVERLOADS.tsv) and the `handle()` body, which the base dispatches to.
//!
//! Representation: Java compares traverser states by identity (`TraverserActivePathState
//! .getReferenceForState` uses `==`), so a state object is a `Shared<TraverserState>` handle, and
//! `AtomicReference<TraverserState>` is `TraverserStateRef` (`Shared<Option<Shared<TraverserState>>>`,
//! defined in `traverser_active_path_state.rs`; there is no `AtomicReference` shim).
//!
//! The generic `T` is `TraverserState`. The `ISourceBlockState` view of `T` is
//! `Shared<dyn ISourceBlockState>` (PORTING.md rule 9, as the base file and `i_source_block_state.rs`
//! chose; OWNERSHIP.tsv row for `sourceBlockState` says the bare `ISourceBlockState`). `new_t` upcasts
//! the same state object (`impl ISourceBlockState for TraverserState` in no_block_traverser_state.rs).
//! `new_atomic_reference` may see a Java `null` from `initialStateRef.get()`, so it uses the private
//! adapter `SourceBlockStateView`, which holds the same (optional) state object and delegates
//! `getSourceBlock()` to the kind payload. The only Java use is that read.

use crate::core::dex::visitors::finaly::traverser::handlers::abstract_block_path_traverser_handler::{
	AbstractBlockPathTraverserHandler, AbstractBlockPathTraverserHandlerKind,
};
use crate::core::dex::visitors::finaly::traverser::state::i_source_block_state::ISourceBlockState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::{
	TraverserActivePathState, TraverserStateRef,
};
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::{TraverserState, TraverserStateKind};
use crate::core::dex::visitors::finaly::traverser::visitors::abstract_block_traverser_visitor::AbstractBlockTraverserVisitor;
use crate::core::dex::visitors::finaly::traverser::visitors::predecessor_block_traverser_visitor::PredecessorBlockTraverserVisitor;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::ids::BlockId;
use crate::ir::Shared;

/// The `ISourceBlockState` view of a `T extends TraverserState & ISourceBlockState` value: the same
/// state object (Java `this.sourceBlockState = initialState;` aliases it). `None` stands for a Java
/// `null` from `initialStateRef.get()`; using it throws `NullPointerException` at the read, as Java.
struct SourceBlockStateView(Option<Shared<TraverserState>>);

impl ISourceBlockState for SourceBlockStateView {
	fn get_source_block(&self) -> BlockId {
		let state = self.0.as_ref().expect("NullPointerException: sourceBlockState");
		let state = state.get_ref();
		match &state.kind {
			TraverserStateKind::NoBlockTraverserState(s) => s.get_source_block(),
			// JAVA: the generic bound `T extends TraverserState & ISourceBlockState` guarantees the
			// state implements ISourceBlockState; NoBlockTraverserState is its only implementor.
			_ => unreachable!("PredecessorBlockPathTraverserHandler: state does not implement ISourceBlockState"),
		}
	}
}

fn source_block_state_view(state: Option<Shared<TraverserState>>) -> Shared<dyn ISourceBlockState> {
	Shared::new(SourceBlockStateView(state)).upcast(|a| a as _)
}

/// Java `PredecessorBlockPathTraverserHandler(T initialState)`.
///
/// `super(initialState)` creates `stateRef`; `this.sourceBlockState = initialState;` stores the
/// same state viewed as `ISourceBlockState`.
pub(crate) fn new_t(initial_state: Shared<TraverserState>) -> AbstractBlockPathTraverserHandler {
	// JAVA: super(initialState) -> stateRef = new AtomicReference<>(initialState)
	let state_ref: TraverserStateRef = AbstractBlockPathTraverserHandler::new_traverser_state(initial_state.clone());
	// JAVA: this.sourceBlockState = initialState; (T extends TraverserState & ISourceBlockState)
	let source_block_state: Shared<dyn ISourceBlockState> = initial_state.upcast(|a| a as _);
	AbstractBlockPathTraverserHandler::new_kind(
		AbstractBlockPathTraverserHandlerKind::PredecessorBlockPathTraverserHandler(state_ref, source_block_state),
	)
}

/// Java `PredecessorBlockPathTraverserHandler(AtomicReference<T> initialStateRef)`.
///
/// `super(initialStateRef)` stores the same reference as `stateRef`;
/// `this.sourceBlockState = initialStateRef.get();` stores the current state viewed as
/// `ISourceBlockState`.
pub(crate) fn new_atomic_reference(initial_state_ref: TraverserStateRef) -> AbstractBlockPathTraverserHandler {
	// JAVA: this.sourceBlockState = initialStateRef.get(); (T extends TraverserState & ISourceBlockState)
	let current: Option<Shared<TraverserState>> = initial_state_ref.get_ref().clone();
	// JAVA: super(initialStateRef) -> stateRef = initialStateRef (same reference, not a copy)
	let state_ref: TraverserStateRef = AbstractBlockPathTraverserHandler::new_atomic_reference(initial_state_ref);
	let source_block_state: Shared<dyn ISourceBlockState> = source_block_state_view(current);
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
	let base_state: Shared<TraverserState> = this.get_state();
	let comparator: Shared<TraverserActivePathState> = base_state.get_ref().get_comparator_state();
	let state_ref: Option<TraverserStateRef> = comparator.get_ref().get_reference_for_state(&base_state);
	let Some(state_ref) = state_ref else {
		crate::jthrow!(JADX_RUNTIME_EXCEPTION, "Orphaned traverser state");
	};
	let source_block: BlockId = source_block_state.get_ref().get_source_block();
	let visitor: AbstractBlockTraverserVisitor = PredecessorBlockTraverserVisitor::new(base_state.clone());
	let next_state: Shared<TraverserState> = visitor.visit(cx, source_block);

	// JAVA: stateRef.set(nextState);
	*state_ref.get() = Some(next_state);
}
