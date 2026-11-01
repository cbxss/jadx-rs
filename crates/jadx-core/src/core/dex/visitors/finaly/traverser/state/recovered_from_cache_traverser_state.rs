// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/state/RecoveredFromCacheTraverserState.java

//! Java `public final class RecoveredFromCacheTraverserState extends TraverserState`.
//!
//! Subclass mechanics (PORTING.md resolved question 5), same shape as `TerminalTraverserState`:
//! this file holds the subclass data (`RecoveredFromCacheTraverserState`, the payload of
//! `TraverserStateKind::RecoveredFromCacheTraverserState`), the subclass constructor
//! (`RecoveredFromCacheTraverserState::new(..) -> TraverserState`), the nested factory and the
//! bodies of its overrides as associated functions taking the base.
//!
//! `underlying` is held as `Shared<TraverserState>` rather than the `value` of OWNERSHIP.tsv:
//! Java passes the same `underlying` object into every state the factory generates and into every
//! duplicate, so the handle is what keeps those states aliased to one object.

use crate::core::dex::visitors::finaly::centrality_state::CentralityState;
use crate::core::dex::visitors::finaly::traverser::factory::traverser_state_factory::TraverserStateFactory;
use crate::core::dex::visitors::finaly::traverser::handlers::abstract_block_traverser_handler::AbstractBlockTraverserHandler;
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_block_info::TraverserBlockInfo;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::{
	ComparisonState, TraverserState, TraverserStateKind,
};
use crate::ir::Shared;

/// Java `public static TraverserStateFactory<RecoveredFromCacheTraverserState> getFactory(TraverserState underlying)`.
pub fn get_factory(underlying: Shared<TraverserState>) -> Box<dyn TraverserStateFactory<State = TraverserState>> {
	// JAVA: the factory keeps the passed (aliased) object itself.
	Box::new(RecoveredFromCacheStateFactory { underlying })
}

/// Java `private static final class RecoveredFromCacheStateFactory extends TraverserStateFactory<RecoveredFromCacheTraverserState>`.
struct RecoveredFromCacheStateFactory {
	/// Java `private final TraverserState underlying;`. Shared by every generated state.
	underlying: Shared<TraverserState>,
}

impl TraverserStateFactory for RecoveredFromCacheStateFactory {
	type State = TraverserState;

	/// Java `@Override protected RecoveredFromCacheTraverserState generateInternalState(TraverserActivePathState state)`.
	fn generate_internal_state(&self, _state: Shared<TraverserActivePathState>) -> TraverserState {
		RecoveredFromCacheTraverserState::new_shared(self.underlying.clone())
	}
}

/// Subclass data of `TraverserStateKind::RecoveredFromCacheTraverserState`.
#[derive(Clone)]
pub struct RecoveredFromCacheTraverserState {
	/// Java `private final TraverserState underlying;`
	underlying: Shared<TraverserState>,
}

impl RecoveredFromCacheTraverserState {
	/// Java `public RecoveredFromCacheTraverserState(TraverserState underlying)`.
	pub fn new(underlying: TraverserState) -> TraverserState {
		RecoveredFromCacheTraverserState::new_shared(Shared::new(underlying))
	}

	/// The constructor body for an already shared `underlying` (Java passes the same object).
	fn new_shared(underlying: Shared<TraverserState>) -> TraverserState {
		// Java: super(underlying.getComparatorState());
		// JAVA: the same comparator state object as the underlying's (handle, not a copy).
		let comparator_state: Shared<TraverserActivePathState> = underlying.get().get_comparator_state();
		// Java: this.underlying = underlying;
		TraverserState::new_kind(
			TraverserStateKind::RecoveredFromCacheTraverserState(RecoveredFromCacheTraverserState { underlying }),
			comparator_state,
		)
	}

	fn data(this: &TraverserState) -> &RecoveredFromCacheTraverserState {
		match &this.kind {
			TraverserStateKind::RecoveredFromCacheTraverserState(d) => d,
			_ => panic!("ClassCastException: not a RecoveredFromCacheTraverserState"),
		}
	}

	/// Java `@Override public @Nullable AbstractBlockTraverserHandler getNextHandler()`.
	pub fn get_next_handler(_this: &Shared<TraverserState>) -> Option<AbstractBlockTraverserHandler> {
		None
	}

	/// Java `@Override public ComparisonState getCompareState()`.
	pub fn get_compare_state(_this: &TraverserState) -> ComparisonState {
		ComparisonState::NotReady
	}

	/// Java `@Override public boolean isTerminal()`.
	pub fn is_terminal(_this: &TraverserState) -> bool {
		true
	}

	/// Java `@Override protected @Nullable CentralityState getUnderlyingCentralityState()`.
	pub(crate) fn get_underlying_centrality_state(_this: &TraverserState) -> Option<&CentralityState> {
		None
	}

	/// `_mut` twin of `getUnderlyingCentralityState`.
	pub(crate) fn get_underlying_centrality_state_mut(_this: &mut TraverserState) -> Option<&mut CentralityState> {
		None
	}

	/// Java `@Override protected @Nullable TraverserBlockInfo getUnderlyingBlockInsnInfo()`.
	pub(crate) fn get_underlying_block_insn_info(_this: &TraverserState) -> Option<&TraverserBlockInfo> {
		None
	}

	/// `_mut` twin of `getUnderlyingBlockInsnInfo`.
	pub(crate) fn get_underlying_block_insn_info_mut(_this: &mut TraverserState) -> Option<&mut TraverserBlockInfo> {
		None
	}

	/// Java `@Override protected TraverserState duplicateInternalState(TraverserActivePathState comparatorState)`.
	pub(crate) fn duplicate_internal_state(
		this: &TraverserState,
		_comparator_state: Shared<TraverserActivePathState>,
	) -> TraverserState {
		// JAVA: the comparatorState argument is not used; the duplicate wraps the same underlying
		// object, so its comparator is the underlying's comparator.
		RecoveredFromCacheTraverserState::new_shared(Self::data(this).underlying.clone())
	}

	/// Java `public TraverserState getUnderlying()`. Returns the same underlying object (handle).
	pub fn get_underlying(this: &TraverserState) -> Shared<TraverserState> {
		Self::data(this).underlying.clone()
	}

	/// Java `public boolean canContinue()`.
	pub fn can_continue(this: &TraverserState) -> bool {
		Self::data(this).underlying.get().is_terminal()
	}
}
