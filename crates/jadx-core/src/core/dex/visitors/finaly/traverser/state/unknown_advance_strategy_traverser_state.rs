// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/state/UnknownAdvanceStrategyTraverserState.java

//! Java `public final class UnknownAdvanceStrategyTraverserState extends TraverserState`.
//!
//! Subclass of the `TraverserState` base (PORTING.md resolved question 5). The base struct
//! `TraverserState` carries `comparator_state` and `kind: TraverserStateKind`; this file owns the
//! subclass data (`centralityState`, `nextBlocks`), the subclass constructor and the override
//! bodies as associated functions taking the base.

use crate::core::dex::visitors::finaly::centrality_state::CentralityState;
use crate::core::dex::visitors::finaly::traverser::handlers::abstract_block_traverser_handler::{
	AbstractBlockTraverserHandler, AbstractBlockTraverserHandlerKind,
};
use crate::core::dex::visitors::finaly::traverser::handlers::predecessor_merge_active_path_traverser_handler::PredecessorMergeActivePathTraverserHandler;
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_block_info::TraverserBlockInfo;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::{
	ComparisonState, TraverserState, TraverserStateKind,
};
use crate::ir::ids::BlockId;
use crate::ir::Shared;

/// Java `public final class UnknownAdvanceStrategyTraverserState extends TraverserState`.
///
/// Subclass data. `centralityState` is `@Nullable` at the getter (OWNERSHIP.tsv gives the field
/// the Rust type `Option<CentralityState>`); `nextBlocks` is `List<BlockNode>` held as body IDs.
pub struct UnknownAdvanceStrategyTraverserState {
	/// Java `private final CentralityState centralityState;`
	centrality_state: Option<CentralityState>,
	/// Java `private final List<BlockNode> nextBlocks;`
	next_blocks: Vec<BlockId>,
}

impl UnknownAdvanceStrategyTraverserState {
	/// Java `public UnknownAdvanceStrategyTraverserState(TraverserActivePathState state,
	/// CentralityState centralityState, List<BlockNode> nextBlocks)`: `super(state)` is the base
	/// constructor, which takes the subclass kind and the base's `comparatorState`.
	pub fn new(
		state: Shared<TraverserActivePathState>,
		centrality_state: CentralityState,
		next_blocks: Vec<BlockId>,
	) -> TraverserState {
		TraverserState::new_kind(
			TraverserStateKind::UnknownAdvanceStrategyTraverserState(UnknownAdvanceStrategyTraverserState {
				centrality_state: Some(centrality_state),
				next_blocks,
			}),
			state,
		)
	}

	/// Reads the subclass data of `this`. Only called from the base dispatch, which selects this
	/// subclass by kind.
	fn data(this: &TraverserState) -> &UnknownAdvanceStrategyTraverserState {
		let TraverserStateKind::UnknownAdvanceStrategyTraverserState(data) = &this.kind else {
			unreachable!("UnknownAdvanceStrategyTraverserState override called on another kind");
		};
		data
	}

	/// `_mut` twin of `data`.
	fn data_mut(this: &mut TraverserState) -> &mut UnknownAdvanceStrategyTraverserState {
		let TraverserStateKind::UnknownAdvanceStrategyTraverserState(data) = &mut this.kind else {
			unreachable!("UnknownAdvanceStrategyTraverserState override called on another kind");
		};
		data
	}

	/// Java `@Override public @Nullable AbstractBlockTraverserHandler getNextHandler()`.
	/// Takes the `Shared` handle: the base dispatch passes it through.
	pub(crate) fn get_next_handler(this: &Shared<TraverserState>) -> Option<AbstractBlockTraverserHandler> {
		// JAVA: new PredecessorMergeActivePathTraverserHandler(getComparatorState())
		let handler = PredecessorMergeActivePathTraverserHandler::new(this.get().get_comparator_state());
		Some(AbstractBlockTraverserHandler::new_kind(
			AbstractBlockTraverserHandlerKind::AbstractActivePathTraverserHandler(handler.kind),
		))
	}

	/// Java `@Override public ComparisonState getCompareState()`.
	pub(crate) fn get_compare_state(_this: &TraverserState) -> ComparisonState {
		ComparisonState::ReadyToCompare
	}

	/// Java `@Override public boolean isTerminal()`.
	pub(crate) fn is_terminal(_this: &TraverserState) -> bool {
		false
	}

	/// Java `@Override protected @Nullable CentralityState getUnderlyingCentralityState()`.
	pub(crate) fn get_underlying_centrality_state(this: &TraverserState) -> Option<&CentralityState> {
		Self::data(this).centrality_state.as_ref()
	}

	/// `_mut` twin of `getUnderlyingCentralityState` (callers mutate the returned object).
	pub(crate) fn get_underlying_centrality_state_mut(this: &mut TraverserState) -> Option<&mut CentralityState> {
		Self::data_mut(this).centrality_state.as_mut()
	}

	/// Java `@Override protected @Nullable TraverserBlockInfo getUnderlyingBlockInsnInfo()`.
	/// Java returns `null`.
	pub(crate) fn get_underlying_block_insn_info(_this: &TraverserState) -> Option<&TraverserBlockInfo> {
		None
	}

	/// `_mut` twin of `getUnderlyingBlockInsnInfo` (callers mutate the returned object).
	/// Java returns `null`.
	pub(crate) fn get_underlying_block_insn_info_mut(_this: &mut TraverserState) -> Option<&mut TraverserBlockInfo> {
		None
	}

	/// Java `@Override protected TraverserState duplicateInternalState(TraverserActivePathState
	/// comparatorState)`: deep clone of the subclass data, new state with the given comparator.
	pub(crate) fn duplicate_internal_state(
		this: &TraverserState,
		comparator_state: Shared<TraverserActivePathState>,
	) -> TraverserState {
		let data = Self::data(this);
		// JAVA: centralityState.duplicate() on the field; a null field would throw
		// NullPointerException here, expect() stands in for it.
		let d_centrality_state = data
			.centrality_state
			.as_ref()
			.expect("NullPointerException: centralityState")
			.duplicate();
		// JAVA: new ArrayList<>(nextBlocks)
		let d_next_blocks = data.next_blocks.clone();
		Self::new(comparator_state, d_centrality_state, d_next_blocks)
	}

	/// Java `public List<BlockNode> getNextBlocks()`: returns the internal list (live view).
	pub fn get_next_blocks(this: &TraverserState) -> &[BlockId] {
		&Self::data(this).next_blocks
	}
}
