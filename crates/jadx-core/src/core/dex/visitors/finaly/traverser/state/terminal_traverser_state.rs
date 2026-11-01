// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/state/TerminalTraverserState.java

//! Java `public final class TerminalTraverserState extends TraverserState`.
//!
//! Subclass mechanics (PORTING.md resolved question 5): `TraverserState` is one struct with
//! `kind: TraverserStateKind`; this file holds the subclass data (`TerminalTraverserState`, the
//! payload of `TraverserStateKind::TerminalTraverserState`), the subclass constructor
//! (`TerminalTraverserState::new(..) -> TraverserState`) and the bodies of its overrides as
//! associated functions taking the base.

use crate::core::dex::visitors::finaly::centrality_state::CentralityState;
use crate::core::dex::visitors::finaly::traverser::factory::traverser_state_factory::TraverserStateFactory;
use crate::core::dex::visitors::finaly::traverser::handlers::abstract_block_traverser_handler::AbstractBlockTraverserHandler;
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_block_info::TraverserBlockInfo;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::{
	ComparisonState, TraverserState, TraverserStateKind,
};
use crate::ir::Shared;
use crate::java::util::JavaEnum;

/// Java `public static TraverserStateFactory<TerminalTraverserState> getFactory(TerminationReason terminationReason)`.
pub fn get_factory(termination_reason: TerminationReason) -> Box<dyn TraverserStateFactory<State = TraverserState>> {
	Box::new(TerminalStateFactory::new(termination_reason))
}

/// Java `public enum TerminationReason`.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TerminationReason {
	/// When comparing instructions within a finally and candidate block, non-matching
	/// instructions were found calling for the termination of the Traverser.
	NON_MATCHING_INSTRUCTIONS,

	NON_MATCHING_PATHS,

	/// When a handler was requested to find the predecessors of a block, no predecessors within
	/// the scope existed.
	END_OF_PATH,
	/// When a handler was requested to process a block, a cached result for that handler
	/// already existed.
	USING_CACHED_RESULTS,

	UNMERGEABLE_STATE,

	UNRESOLVABLE_STATES,
}

impl JavaEnum for TerminationReason {
	const VALUES: &'static [Self] = &[
		TerminationReason::NON_MATCHING_INSTRUCTIONS,
		TerminationReason::NON_MATCHING_PATHS,
		TerminationReason::END_OF_PATH,
		TerminationReason::USING_CACHED_RESULTS,
		TerminationReason::UNMERGEABLE_STATE,
		TerminationReason::UNRESOLVABLE_STATES,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl TerminationReason {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			TerminationReason::NON_MATCHING_INSTRUCTIONS => "NON_MATCHING_INSTRUCTIONS",
			TerminationReason::NON_MATCHING_PATHS => "NON_MATCHING_PATHS",
			TerminationReason::END_OF_PATH => "END_OF_PATH",
			TerminationReason::USING_CACHED_RESULTS => "USING_CACHED_RESULTS",
			TerminationReason::UNMERGEABLE_STATE => "UNMERGEABLE_STATE",
			TerminationReason::UNRESOLVABLE_STATES => "UNRESOLVABLE_STATES",
		}
	}
}

/// Java `private static class TerminalStateFactory extends TraverserStateFactory<TerminalTraverserState>`.
struct TerminalStateFactory {
	/// Java `private final TerminationReason terminationReason;`
	termination_reason: TerminationReason,
}

impl TerminalStateFactory {
	/// Java `public TerminalStateFactory(TerminationReason terminationReason)`.
	pub fn new(termination_reason: TerminationReason) -> TerminalStateFactory {
		TerminalStateFactory { termination_reason }
	}
}

impl TraverserStateFactory for TerminalStateFactory {
	type State = TraverserState;

	/// Java `@Override public TerminalTraverserState generateInternalState(TraverserActivePathState state)`.
	fn generate_internal_state(&self, state: Shared<TraverserActivePathState>) -> TraverserState {
		// Java: return new TerminalTraverserState(state, terminationReason);
		// JAVA: passes the same TraverserActivePathState reference into the new state, which
		// TraverserState::new_kind stores as Shared<TraverserActivePathState>.
		TerminalTraverserState::new(state, self.termination_reason)
	}
}

/// Subclass data of `TraverserStateKind::TerminalTraverserState`.
#[derive(Clone)]
pub struct TerminalTraverserState {
	/// Java `private final TerminationReason terminationReason;`
	termination_reason: TerminationReason,
}

impl TerminalTraverserState {
	/// Java `public TerminalTraverserState(TraverserActivePathState state, TerminationReason terminationReason)`.
	pub fn new(state: Shared<TraverserActivePathState>, termination_reason: TerminationReason) -> TraverserState {
		// Java: super(state); this.terminationReason = terminationReason;
		TraverserState::new_kind(
			TraverserStateKind::TerminalTraverserState(TerminalTraverserState { termination_reason }),
			state,
		)
	}

	fn data(this: &TraverserState) -> &TerminalTraverserState {
		match &this.kind {
			TraverserStateKind::TerminalTraverserState(d) => d,
			_ => panic!("ClassCastException: not a TerminalTraverserState"),
		}
	}

	/// Java `@Override public boolean isTerminal()`.
	pub fn is_terminal(_this: &TraverserState) -> bool {
		true
	}

	/// Java `@Override public @Nullable AbstractBlockPathTraverserHandler getNextHandler()`.
	pub fn get_next_handler(_this: &Shared<TraverserState>) -> Option<AbstractBlockTraverserHandler> {
		None
	}

	/// Java `public TerminationReason getTerminationReason()`.
	pub fn get_termination_reason(this: &TraverserState) -> TerminationReason {
		Self::data(this).termination_reason
	}

	/// Java `@Override public ComparisonState getCompareState()`.
	pub fn get_compare_state(_this: &TraverserState) -> ComparisonState {
		ComparisonState::NotReady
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
		comparator_state: Shared<TraverserActivePathState>,
	) -> TraverserState {
		// JAVA: passes the same TraverserActivePathState reference into the new state.
		TerminalTraverserState::new(comparator_state, Self::data(this).termination_reason)
	}
}
