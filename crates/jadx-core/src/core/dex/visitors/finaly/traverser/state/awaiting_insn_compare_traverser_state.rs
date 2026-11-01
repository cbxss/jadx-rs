// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/state/AwaitingInsnCompareTraverserState.java

//! Java `public final class AwaitingInsnCompareTraverserState extends TraverserState`.
//!
//! Subclass of the `TraverserState` base (PORTING.md resolved question 5). The base struct
//! `TraverserState` carries `comparator_state` (Java `private final`) and `kind:
//! TraverserStateKind`; this file owns the subclass data (`centralityState`, `blockInsnInfo`) and
//! the subclass constructor and override bodies as associated functions taking the base.

use crate::core::dex::visitors::finaly::centrality_state::CentralityState;
use crate::core::dex::visitors::finaly::traverser::handlers::abstract_block_traverser_handler::{
	AbstractBlockTraverserHandler, AbstractBlockTraverserHandlerKind,
};
use crate::core::dex::visitors::finaly::traverser::handlers::instruction_active_path_traverser_handler::InstructionActivePathTraverserHandler;
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_block_info::TraverserBlockInfo;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::{
	ComparisonState, TraverserState, TraverserStateKind,
};
use crate::ir::Shared;

/// Java `public final class AwaitingInsnCompareTraverserState extends TraverserState`.
///
/// Subclass data. OWNERSHIP.tsv gives both fields the Rust type `Option<..>` (the getters that
/// return them are `@Nullable`), so they are stored as options. `CentralityState` is a
/// `Shared<CentralityState>` handle (TYPES.tsv: aliased across sibling traverser states).
pub struct AwaitingInsnCompareTraverserState {
	centrality_state: Option<Shared<CentralityState>>,
	block_insn_info: Option<TraverserBlockInfo>,
}

impl AwaitingInsnCompareTraverserState {
	/// Java `public AwaitingInsnCompareTraverserState(TraverserActivePathState state,
	/// CentralityState centralityState, TraverserBlockInfo blockInsnInfo)`: `super(state)` is the
	/// base constructor, which takes the subclass kind and the base's `comparatorState`.
	pub fn new(
		state: Shared<TraverserActivePathState>,
		centrality_state: Shared<CentralityState>,
		block_insn_info: TraverserBlockInfo,
	) -> TraverserState {
		TraverserState::new_kind(
			TraverserStateKind::AwaitingInsnCompareTraverserState(AwaitingInsnCompareTraverserState {
				centrality_state: Some(centrality_state),
				block_insn_info: Some(block_insn_info),
			}),
			state,
		)
	}

	/// Reads the subclass data of `this`. Only called from the base dispatch, which selects this
	/// subclass by kind.
	fn data(this: &TraverserState) -> &AwaitingInsnCompareTraverserState {
		let TraverserStateKind::AwaitingInsnCompareTraverserState(data) = &this.kind else {
			unreachable!("AwaitingInsnCompareTraverserState override called on another kind");
		};
		data
	}

	/// Mutable twin of `data`.
	fn data_mut(this: &mut TraverserState) -> &mut AwaitingInsnCompareTraverserState {
		let TraverserStateKind::AwaitingInsnCompareTraverserState(data) = &mut this.kind else {
			unreachable!("AwaitingInsnCompareTraverserState override called on another kind");
		};
		data
	}

	/// Java `@Override public @Nullable AbstractBlockTraverserHandler getNextHandler()`.
	/// The Java body always returns a handler; the base signature is `@Nullable`, so the result is
	/// wrapped in `Some`.
	/// Takes the `Shared` handle: the base dispatch passes it through.
	pub(crate) fn get_next_handler(this: &Shared<TraverserState>) -> Option<AbstractBlockTraverserHandler> {
		// JAVA: getComparatorState() returns the same object the handler keeps; both hold a
		// `Shared` handle to it.
		let handler = InstructionActivePathTraverserHandler::new(this.get().get_comparator_state());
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
	/// Returns a clone of the `Shared` handle (same object; callers mutate through `get()`).
	pub(crate) fn get_underlying_centrality_state(this: &TraverserState) -> Option<Shared<CentralityState>> {
		Self::data(this).centrality_state.clone()
	}

	/// Java `@Override protected @Nullable TraverserBlockInfo getUnderlyingBlockInsnInfo()`.
	pub(crate) fn get_underlying_block_insn_info(this: &TraverserState) -> Option<&TraverserBlockInfo> {
		Self::data(this).block_insn_info.as_ref()
	}

	/// `_mut` twin of `getUnderlyingBlockInsnInfo()`: callers mutate the returned info.
	pub(crate) fn get_underlying_block_insn_info_mut(this: &mut TraverserState) -> Option<&mut TraverserBlockInfo> {
		Self::data_mut(this).block_insn_info.as_mut()
	}

	/// Java `@Override protected TraverserState duplicateInternalState(TraverserActivePathState
	/// comparatorState)`: deep clone of the subclass data, new state with the given comparator.
	pub(crate) fn duplicate_internal_state(
		this: &TraverserState,
		comparator_state: Shared<TraverserActivePathState>,
	) -> TraverserState {
		let data = Self::data(this);
		// JAVA: centralityState.duplicate() / blockInsnInfo.duplicate() on the field; a null
		// field would throw NullPointerException here, expect() stands in for it.
		let centrality_state = data
			.centrality_state
			.as_ref()
			.expect("NullPointerException: centralityState");
		let d_centrality_state = Shared::new(centrality_state.get_ref().duplicate());
		let d_block_insn_info = data
			.block_insn_info
			.as_ref()
			.expect("NullPointerException: blockInsnInfo")
			.duplicate();
		Self::new(comparator_state, d_centrality_state, d_block_insn_info)
	}
}
