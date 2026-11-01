// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/state/IdentifiedScopeWithTerminatorTraverserState.java

//! Java `public final class IdentifiedScopeWithTerminatorTraverserState extends TraverserState`.
//!
//! Subclass mechanics (PORTING.md resolved question 5): `TraverserState` is one struct with
//! `kind: TraverserStateKind`; this file holds the subclass data (the payload of
//! `TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState`), the subclass constructor
//! (`IdentifiedScopeWithTerminatorTraverserState::new(..) -> TraverserState`) and the bodies of its
//! overrides as associated functions taking the base, with the signatures `traverser_state.rs`
//! dispatches with. The nested `IdentifiedScopeWithTerminatorStateFactory` implements the
//! `TraverserStateFactory` trait (`traverser_state_factory.rs`).

use crate::core::dex::visitors::finaly::centrality_state::CentralityState;
use crate::core::dex::visitors::finaly::traverser::factory::traverser_state_factory::TraverserStateFactory;
use crate::core::dex::visitors::finaly::traverser::handlers::abstract_block_traverser_handler::{
	AbstractBlockTraverserHandler, AbstractBlockTraverserHandlerKind,
};
use crate::core::dex::visitors::finaly::traverser::handlers::merge_path_active_path_traverser_handler::MergePathActivePathTraverserHandler;
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_block_info::TraverserBlockInfo;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::{
	ComparisonState, TraverserState, TraverserStateKind,
};
use crate::ir::ids::BlockId;
use crate::ir::Shared;

/// Java `public static TraverserStateFactory<IdentifiedScopeWithTerminatorTraverserState> getFactory(
/// CentralityState centralityState, List<BlockNode> roots, BlockNode scopeTerminator)`.
pub fn get_factory(
	centrality_state: CentralityState,
	roots: Vec<BlockId>,
	scope_terminator: Option<BlockId>,
) -> Box<dyn TraverserStateFactory<State = TraverserState>> {
	Box::new(IdentifiedScopeWithTerminatorStateFactory::new(centrality_state, roots, scope_terminator))
}

/// Java `private static final class IdentifiedScopeWithTerminatorStateFactory
/// extends TraverserStateFactory<IdentifiedScopeWithTerminatorTraverserState>`.
struct IdentifiedScopeWithTerminatorStateFactory {
	/// Java `private final CentralityState centralityState;`
	centrality_state: CentralityState,
	/// Java `private final List<BlockNode> roots;`
	roots: Vec<BlockId>,
	/// Java `private final BlockNode scopeTerminator;` (nullable: built from the @Nullable result of
	/// `BlockUtils.getBottomCommonPredecessor`).
	scope_terminator: Option<BlockId>,
}

impl IdentifiedScopeWithTerminatorStateFactory {
	/// Java `public IdentifiedScopeWithTerminatorStateFactory(CentralityState centralityState,
	/// List<BlockNode> roots, BlockNode scopeTerminator)`.
	pub fn new(
		centrality_state: CentralityState,
		roots: Vec<BlockId>,
		scope_terminator: Option<BlockId>,
	) -> IdentifiedScopeWithTerminatorStateFactory {
		IdentifiedScopeWithTerminatorStateFactory { centrality_state, roots, scope_terminator }
	}
}

impl TraverserStateFactory for IdentifiedScopeWithTerminatorStateFactory {
	type State = TraverserState;

	/// Java `@Override public IdentifiedScopeWithTerminatorTraverserState
	/// generateInternalState(TraverserActivePathState state)`.
	fn generate_internal_state(&self, state: Shared<TraverserActivePathState>) -> TraverserState {
		// Java: return new IdentifiedScopeWithTerminatorTraverserState(state, centralityState, roots, scopeTerminator);
		// JAVA-ALIAS: the same CentralityState object / roots list is handed to every generated state;
		// CentralityState is a non-Clone value type here, so each state gets a duplicate()/clone().
		IdentifiedScopeWithTerminatorTraverserState::new(
			state,
			self.centrality_state.duplicate(),
			self.roots.clone(),
			self.scope_terminator,
		)
	}
}

/// Subclass data of `TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState`.
pub struct IdentifiedScopeWithTerminatorTraverserState {
	/// Java `private final CentralityState centralityState;` (OWNERSHIP.tsv: `Option<CentralityState>`).
	pub(crate) centrality_state: Option<CentralityState>,
	/// Java `private final List<BlockNode> roots;`
	pub(crate) roots: Vec<BlockId>,
	/// Java `private final BlockNode scopeTerminator;` (nullable, see the factory field).
	pub(crate) scope_terminator: Option<BlockId>,
}

impl IdentifiedScopeWithTerminatorTraverserState {
	/// Java `public IdentifiedScopeWithTerminatorTraverserState(TraverserActivePathState state,
	/// CentralityState centralityState, List<BlockNode> roots, BlockNode scopeTerminator)`.
	pub fn new(
		state: Shared<TraverserActivePathState>,
		centrality_state: CentralityState,
		roots: Vec<BlockId>,
		scope_terminator: Option<BlockId>,
	) -> TraverserState {
		// Java: super(state); this.roots = roots; this.scopeTerminator = scopeTerminator;
		// this.centralityState = centralityState;
		TraverserState::new_kind(
			TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState(IdentifiedScopeWithTerminatorTraverserState {
				centrality_state: Some(centrality_state),
				roots,
				scope_terminator,
			}),
			state,
		)
	}

	fn data(this: &TraverserState) -> &IdentifiedScopeWithTerminatorTraverserState {
		match &this.kind {
			TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState(d) => d,
			_ => panic!("ClassCastException: not an IdentifiedScopeWithTerminatorTraverserState"),
		}
	}

	fn data_mut(this: &mut TraverserState) -> &mut IdentifiedScopeWithTerminatorTraverserState {
		match &mut this.kind {
			TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState(d) => d,
			_ => panic!("ClassCastException: not an IdentifiedScopeWithTerminatorTraverserState"),
		}
	}

	/// Java `@Override public @Nullable AbstractBlockTraverserHandler getNextHandler()`.
	pub(crate) fn get_next_handler(this: &Shared<TraverserState>) -> Option<AbstractBlockTraverserHandler> {
		let comparator_state = this.get().get_comparator_state();
		let handler = MergePathActivePathTraverserHandler::new(comparator_state);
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

	/// `_mut` twin of `getUnderlyingCentralityState()`: callers mutate the returned state.
	pub(crate) fn get_underlying_centrality_state_mut(this: &mut TraverserState) -> Option<&mut CentralityState> {
		Self::data_mut(this).centrality_state.as_mut()
	}

	/// Java `@Override protected @Nullable TraverserBlockInfo getUnderlyingBlockInsnInfo()`.
	pub(crate) fn get_underlying_block_insn_info(_this: &TraverserState) -> Option<&TraverserBlockInfo> {
		None
	}

	/// `_mut` twin of `getUnderlyingBlockInsnInfo()`.
	pub(crate) fn get_underlying_block_insn_info_mut(_this: &mut TraverserState) -> Option<&mut TraverserBlockInfo> {
		None
	}

	/// Java `@Override protected TraverserState duplicateInternalState(TraverserActivePathState comparatorState)`.
	pub(crate) fn duplicate_internal_state(
		this: &TraverserState,
		comparator_state: Shared<TraverserActivePathState>,
	) -> TraverserState {
		let d = Self::data(this);
		// JAVA: passes the same centralityState object (not a duplicate) to the new state; the field
		// is a non-Clone value type here, so a `duplicate()` stands in for the shared reference.
		let centrality_state = d
			.centrality_state
			.as_ref()
			.expect("NPE: IdentifiedScopeWithTerminatorTraverserState.centralityState is null")
			.duplicate();
		IdentifiedScopeWithTerminatorTraverserState::new(
			comparator_state,
			centrality_state,
			d.roots.clone(),
			d.scope_terminator,
		)
	}

	/// Java `public BlockNode getTerminus()` (may return null).
	pub fn get_terminus(this: &TraverserState) -> Option<BlockId> {
		Self::data(this).scope_terminator
	}

	/// Java `public List<BlockNode> getRoots()`.
	pub fn get_roots(this: &TraverserState) -> &[BlockId] {
		&Self::data(this).roots
	}
}
