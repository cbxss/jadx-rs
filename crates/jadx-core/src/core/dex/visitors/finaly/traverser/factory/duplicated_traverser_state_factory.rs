// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/factory/DuplicatedTraverserStateFactory.java

use crate::core::dex::visitors::finaly::traverser::factory::traverser_state_factory::TraverserStateFactory;
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::{TraverserState, TraverserStateKind};
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::Shared;

/// Java `public final class DuplicatedTraverserStateFactory<T extends TraverserState> extends TraverserStateFactory<T>`.
///
/// The type parameter `T` collapses to `TraverserState`: every state class is a kind of the single
/// `TraverserState` struct (PORTING.md resolved question 5), so `T` is always `TraverserState` at
/// runtime and `TraverserState::duplicate` is callable without a trait bound.
pub struct DuplicatedTraverserStateFactory {
	/// Java `private final T baseState;` (OWNERSHIP.tsv: `borrowed?`). Java aliases the caller's state
	/// object, so the factory keeps the shared handle and reads the state when it generates.
	base_state: Shared<TraverserState>,
}

impl DuplicatedTraverserStateFactory {
	/// Java `public DuplicatedTraverserStateFactory(T baseState)`.
	pub fn new(base_state: Shared<TraverserState>) -> DuplicatedTraverserStateFactory {
		DuplicatedTraverserStateFactory { base_state }
	}
}

impl TraverserStateFactory for DuplicatedTraverserStateFactory {
	type State = TraverserState;

	/// Java `@SuppressWarnings("unchecked") @Override public T generateInternalState(TraverserActivePathState state)`.
	// JAVA: the TraverserActivePathState reference is passed through to the duplicated state, which
	// stores it as its comparatorState (TraverserState field is Shared<TraverserActivePathState>),
	// so the parameter is the shared handle, not a borrow. The trait's `&TraverserActivePathState`
	// cannot provide that handle; the trait must take Shared<TraverserActivePathState> (requested).
	fn generate_internal_state(&self, state: Shared<TraverserActivePathState>) -> TraverserState {
		let base_state = self.base_state.get_ref();
		// JAVA: (Class<? extends T>) baseState.getClass() is an erased unchecked cast; no runtime effect.
		let duplicated = base_state.duplicate(state);
		// JAVA: baseStateClass.isInstance(duplicated). Every state class is a leaf (no state class
		// extends another), so isInstance is exact runtime class equality, i.e. same kind variant.
		if std::mem::discriminant(&base_state.kind) != std::mem::discriminant(&duplicated.kind) {
			crate::jthrow!(
				JADX_RUNTIME_EXCEPTION,
				"A state of class {} has duplicated to produce a class of {}",
				class_string(&base_state.kind),
				class_string(&duplicated.kind)
			);
		}
		// JAVA: return baseStateClass.cast(duplicated); — the isInstance check above guarantees the cast.
		duplicated
	}
}

/// Java `Class.toString()` of a state's runtime class: `"class " + getName()`.
fn class_string(kind: &TraverserStateKind) -> &'static str {
	match kind {
		TraverserStateKind::AwaitingInsnCompareTraverserState(..) => {
			"class jadx.core.dex.visitors.finaly.traverser.state.AwaitingInsnCompareTraverserState"
		}
		TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState(..) => {
			"class jadx.core.dex.visitors.finaly.traverser.state.IdentifiedScopeWithTerminatorTraverserState"
		}
		TraverserStateKind::NewBlockTraverserState(..) => {
			"class jadx.core.dex.visitors.finaly.traverser.state.NewBlockTraverserState"
		}
		TraverserStateKind::NoBlockTraverserState(..) => {
			"class jadx.core.dex.visitors.finaly.traverser.state.NoBlockTraverserState"
		}
		TraverserStateKind::RecoveredFromCacheTraverserState(..) => {
			"class jadx.core.dex.visitors.finaly.traverser.state.RecoveredFromCacheTraverserState"
		}
		TraverserStateKind::TerminalTraverserState(..) => {
			"class jadx.core.dex.visitors.finaly.traverser.state.TerminalTraverserState"
		}
		TraverserStateKind::UnknownAdvanceStrategyTraverserState(..) => {
			"class jadx.core.dex.visitors.finaly.traverser.state.UnknownAdvanceStrategyTraverserState"
		}
	}
}
