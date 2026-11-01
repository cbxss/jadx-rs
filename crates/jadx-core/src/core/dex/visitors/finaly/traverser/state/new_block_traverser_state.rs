// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/state/NewBlockTraverserState.java

//! `public final class NewBlockTraverserState extends TraverserState`: a subclass of the
//! `TraverserState` base (PORTING.md rule 2/5). The subclass data is `NewBlockTraverserState`
//! (the variant payload of `TraverserStateKind::NewBlockTraverserState`); the subclass constructor
//! `NewBlockTraverserState::new(..)` returns the base `TraverserState`. The overrides are associated
//! functions the base file dispatches to. `NewBlockStateFactory` is the nested
//! `TraverserStateFactory` subclass, with the same mechanics.

use crate::core::dex::visitors::finaly::centrality_state::CentralityState;
use crate::core::dex::visitors::finaly::traverser::factory::traverser_state_factory::{
	TraverserStateFactory, TraverserStateFactoryKind,
};
use crate::core::dex::visitors::finaly::traverser::handlers::abstract_block_traverser_handler::AbstractBlockTraverserHandler;
use crate::core::dex::visitors::finaly::traverser::handlers::base_block_traverser_handler::BaseBlockTraverserHandler;
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_block_info::TraverserBlockInfo;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::{
	ComparisonState, TraverserState, TraverserStateKind,
};
use crate::ir::Shared;

/// Java `public static TraverserStateFactory<NewBlockTraverserState> getFactory(CentralityState, TraverserBlockInfo)`.
pub fn get_factory(centrality_state: CentralityState, block_insn_info: TraverserBlockInfo) -> TraverserStateFactory {
	NewBlockStateFactory::new(centrality_state, block_insn_info)
}

/// Java `private static class NewBlockStateFactory extends TraverserStateFactory<NewBlockTraverserState>`.
/// The subclass data of the factory base; `T` is `TraverserState` (every state is one Rust type).
pub struct NewBlockStateFactory {
	pub(crate) centrality_state: CentralityState,
	pub(crate) block_insn_info: TraverserBlockInfo,
}

impl NewBlockStateFactory {
	/// Java `public NewBlockStateFactory(CentralityState, TraverserBlockInfo)`: `super()`.
	pub fn new(centrality_state: CentralityState, block_insn_info: TraverserBlockInfo) -> TraverserStateFactory {
		TraverserStateFactory::new_kind(TraverserStateFactoryKind::NewBlockStateFactory(NewBlockStateFactory {
			centrality_state,
			block_insn_info,
		}))
	}

	/// Java `public NewBlockTraverserState generateInternalState(TraverserActivePathState state)` (override).
	// JAVA-ALIAS: Java hands the same CentralityState / TraverserBlockInfo objects to every state this
	// factory generates, so sibling paths alias them. TYPES.tsv gives both value type (rust column
	// empty, not Shared), so each generated state gets a clone. Known gap: see guide_gaps (CentralityState
	// aliasing), same as the duplicateForPaths caller in predecessor_merge_active_path_traverser_handler.rs.
	pub(crate) fn generate_internal_state(this: &NewBlockStateFactory, state: TraverserActivePathState) -> TraverserState {
		NewBlockTraverserState::new(state, this.centrality_state.clone(), this.block_insn_info.clone())
	}
}

/// Java `public final class NewBlockTraverserState extends TraverserState`: subclass data.
/// `centralityState` (`final`, `@Nullable` getter) and `blockInsnInfo` (`@Nullable`) per OWNERSHIP.tsv.
pub struct NewBlockTraverserState {
	pub(crate) centrality_state: CentralityState,
	pub(crate) block_insn_info: Option<TraverserBlockInfo>,
}

impl NewBlockTraverserState {
	/// Java `public NewBlockTraverserState(TraverserActivePathState state, CentralityState, TraverserBlockInfo)`:
	/// `super(state)`.
	pub fn new(
		state: TraverserActivePathState,
		centrality_state: CentralityState,
		block_insn_info: TraverserBlockInfo,
	) -> TraverserState {
		TraverserState::new_kind(
			TraverserStateKind::NewBlockTraverserState(NewBlockTraverserState {
				centrality_state,
				block_insn_info: Some(block_insn_info),
			}),
			state,
		)
	}

	/// Java `public ComparisonState getCompareState()` (override).
	pub(crate) fn get_compare_state(this: &NewBlockTraverserState) -> ComparisonState {
		let _ = this;
		ComparisonState::NOT_READY
	}

	/// Java `public boolean isTerminal()` (override).
	pub(crate) fn is_terminal(this: &NewBlockTraverserState) -> bool {
		let _ = this;
		false
	}

	/// Java `public AbstractBlockTraverserHandler getNextHandler()` (override).
	/// Takes the state's shared handle: the handler must hold this same state object (Java `this`),
	/// because `TraverserActivePathState` finds states by `==`.
	pub(crate) fn get_next_handler(this: &Shared<TraverserState>) -> Option<AbstractBlockTraverserHandler> {
		// We have no data on this block, so we'll give it the base block handler to gain
		// information about it to gather more state information regarding the block.
		Some(BaseBlockTraverserHandler::new_traverser_state(this.clone()))
	}

	/// Java `protected CentralityState getUnderlyingCentralityState()` (override).
	pub(crate) fn get_underlying_centrality_state(this: &NewBlockTraverserState) -> Option<&CentralityState> {
		Some(&this.centrality_state)
	}

	/// `_mut` twin of `getUnderlyingCentralityState()`: callers mutate the returned state.
	pub(crate) fn get_underlying_centrality_state_mut(this: &mut NewBlockTraverserState) -> Option<&mut CentralityState> {
		Some(&mut this.centrality_state)
	}

	/// Java `protected TraverserBlockInfo getUnderlyingBlockInsnInfo()` (override).
	pub(crate) fn get_underlying_block_insn_info(this: &NewBlockTraverserState) -> Option<&TraverserBlockInfo> {
		this.block_insn_info.as_ref()
	}

	/// `_mut` twin of `getUnderlyingBlockInsnInfo()`: callers mutate the returned info.
	pub(crate) fn get_underlying_block_insn_info_mut(
		this: &mut NewBlockTraverserState,
	) -> Option<&mut TraverserBlockInfo> {
		this.block_insn_info.as_mut()
	}

	/// Java `protected TraverserState duplicateInternalState(TraverserActivePathState comparatorState)` (override).
	pub(crate) fn duplicate_internal_state(
		this: &NewBlockTraverserState,
		comparator_state: TraverserActivePathState,
	) -> TraverserState {
		let d_centrality_state = this.centrality_state.duplicate();
		let d_block_insn_info = this
			.block_insn_info
			.as_ref()
			.expect("NPE: NewBlockTraverserState.blockInsnInfo is null")
			.duplicate();
		NewBlockTraverserState::new(comparator_state, d_centrality_state, d_block_insn_info)
	}
}
