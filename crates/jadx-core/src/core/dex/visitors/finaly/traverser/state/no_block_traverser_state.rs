// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/state/NoBlockTraverserState.java

//! `public final class NoBlockTraverserState extends TraverserState implements ISourceBlockState`.
//!
//! Subclass of the `TraverserState` base (PORTING.md rule 2/5). The subclass data is
//! `NoBlockTraverserState` (the variant payload of `TraverserStateKind::NoBlockTraverserState`);
//! the subclass constructor `NoBlockTraverserState::new(..)` returns the base `TraverserState`.
//! The overrides are associated functions the base file dispatches to. `NoBlockStateFactory` is the
//! nested `TraverserStateFactory` subclass (trait form, see `traverser_state_factory.rs`).

use crate::core::dex::visitors::finaly::centrality_state::CentralityState;
use crate::core::dex::visitors::finaly::traverser::factory::traverser_state_factory::TraverserStateFactory;
use crate::core::dex::visitors::finaly::traverser::handlers::abstract_block_path_traverser_handler::AbstractBlockPathTraverserHandler;
use crate::core::dex::visitors::finaly::traverser::handlers::predecessor_block_path_traverser_handler;
use crate::core::dex::visitors::finaly::traverser::state::i_source_block_state::ISourceBlockState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_block_info::TraverserBlockInfo;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::{
	ComparisonState, TraverserState, TraverserStateKind,
};
use crate::ir::{BlockId, Shared};

/// Java `public static TraverserStateFactory<NoBlockTraverserState> getFactory(CentralityState, BlockNode)`.
pub fn get_factory(centrality_state: CentralityState, source_block: BlockId) -> Box<dyn TraverserStateFactory<State = TraverserState>> {
	Box::new(NoBlockStateFactory::new(centrality_state, source_block))
}

/// Java `private static class NoBlockStateFactory extends TraverserStateFactory<NoBlockTraverserState>`.
/// `T` is `TraverserState` (every state is one Rust type).
pub(crate) struct NoBlockStateFactory {
	centrality_state: CentralityState,
	source_block: BlockId,
}

impl NoBlockStateFactory {
	/// Java `public NoBlockStateFactory(CentralityState, BlockNode)`: `super()` (no base state).
	pub(crate) fn new(centrality_state: CentralityState, source_block: BlockId) -> NoBlockStateFactory {
		NoBlockStateFactory {
			centrality_state,
			source_block,
		}
	}
}

impl TraverserStateFactory for NoBlockStateFactory {
	type State = TraverserState;

	/// Java `public NoBlockTraverserState generateInternalState(TraverserActivePathState state)` (override).
	// JAVA: the factory hands the same CentralityState object to every state it generates;
	// OWNERSHIP.tsv gives it value type, so each generated state gets a clone (same as
	// NewBlockStateFactory).
	fn generate_internal_state(&self, state: &TraverserActivePathState) -> TraverserState {
		NoBlockTraverserState::new(state.clone(), self.centrality_state.clone(), self.source_block)
	}
}

/// Java `public final class NoBlockTraverserState extends TraverserState implements ISourceBlockState`:
/// subclass data. `sourceBlock` (`final`, body-value, `BlockId`) and `centralityState` (`final`,
/// `@Nullable` getter; OWNERSHIP.tsv gives the field the Rust type `Option<CentralityState>`).
pub(crate) struct NoBlockTraverserState {
	pub(crate) source_block: BlockId,
	pub(crate) centrality_state: Option<CentralityState>,
}

impl NoBlockTraverserState {
	/// Java `public NoBlockTraverserState(TraverserActivePathState state, CentralityState centralityState,
	/// BlockNode sourceBlock)`: `super(state)` is the base constructor, which takes the subclass kind
	/// and the base's `comparatorState`.
	pub fn new(state: TraverserActivePathState, centrality_state: CentralityState, source_block: BlockId) -> TraverserState {
		TraverserState::new_kind(
			TraverserStateKind::NoBlockTraverserState(NoBlockTraverserState {
				source_block,
				centrality_state: Some(centrality_state),
			}),
			state,
		)
	}

	/// Java `@Override public @Nullable AbstractBlockPathTraverserHandler getNextHandler()`.
	/// Takes the state's shared handle: the handler must hold this same state object (Java `this`),
	/// because `TraverserActivePathState` finds states by `==`.
	pub(crate) fn get_next_handler(this: &Shared<TraverserState>) -> Option<AbstractBlockPathTraverserHandler> {
		Some(predecessor_block_path_traverser_handler::new_t(this.clone()))
	}

	/// Java `@Override public ComparisonState getCompareState()`.
	pub(crate) fn get_compare_state(this: &NoBlockTraverserState) -> ComparisonState {
		let _ = this;
		ComparisonState::NOT_READY
	}

	/// Java `@Override public boolean isTerminal()`.
	pub(crate) fn is_terminal(this: &NoBlockTraverserState) -> bool {
		let _ = this;
		false
	}

	/// Java `@Override protected @Nullable CentralityState getUnderlyingCentralityState()`.
	pub(crate) fn get_underlying_centrality_state(this: &NoBlockTraverserState) -> Option<&CentralityState> {
		this.centrality_state.as_ref()
	}

	/// `_mut` twin of `getUnderlyingCentralityState()`: callers mutate the returned state.
	pub(crate) fn get_underlying_centrality_state_mut(this: &mut NoBlockTraverserState) -> Option<&mut CentralityState> {
		this.centrality_state.as_mut()
	}

	/// Java `@Override protected @Nullable TraverserBlockInfo getUnderlyingBlockInsnInfo()`: returns `null`.
	pub(crate) fn get_underlying_block_insn_info(this: &NoBlockTraverserState) -> Option<&TraverserBlockInfo> {
		let _ = this;
		None
	}

	/// `_mut` twin of `getUnderlyingBlockInsnInfo()`: always `None` (Java returns `null`).
	pub(crate) fn get_underlying_block_insn_info_mut(this: &mut NoBlockTraverserState) -> Option<&mut TraverserBlockInfo> {
		let _ = this;
		None
	}

	/// Java `protected TraverserState duplicateInternalState(TraverserActivePathState comparatorState)` (override).
	pub(crate) fn duplicate_internal_state(this: &NoBlockTraverserState, comparator_state: TraverserActivePathState) -> TraverserState {
		// JAVA: centralityState.duplicate() on the field; a null field would throw NullPointerException,
		// expect() stands in for it.
		let d_centrality_state = this
			.centrality_state
			.as_ref()
			.expect("NullPointerException: centralityState")
			.duplicate();
		NoBlockTraverserState::new(comparator_state, d_centrality_state, this.source_block)
	}
}

/// Java `public BlockNode getSourceBlock()` (`ISourceBlockState` implementation). The Java method is
/// a plain read of the immutable `sourceBlock`; the Rust return type is the body ID `BlockId`
/// (TYPES.tsv `BlockNode` rust column), so no `cx` is needed.
impl ISourceBlockState for NoBlockTraverserState {
	fn get_source_block(&self) -> BlockId {
		self.source_block
	}
}
