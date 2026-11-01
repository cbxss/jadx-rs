// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/handlers/PredecessorMergeActivePathTraverserHandler.java

//! Java `public final class PredecessorMergeActivePathTraverserHandler extends AbstractActivePathTraverserHandler`.
//!
//! Per PORTING.md resolved question 5 the subclass file holds the subclass constructor
//! (`PredecessorMergeActivePathTraverserHandler::new(state) -> AbstractActivePathTraverserHandler`)
//! and the bodies of its methods as associated functions taking the base.
//!
//! `TraverserActivePathState`, `TraverserState`, `GlobalTraverserSourceState` and
//! `TraverserGlobalCommonState` are aliased value objects compared with `==` in Java, so they are
//! held as `ir::Shared<..>` handles (same convention as `MergePathActivePathTraverserHandler` and
//! `TraverserController`). The Java casts to `UnknownAdvanceStrategyTraverserState` are kind checks
//! on the `TraverserState` handle (resolved question 2).

use crate::core::dex::visitors::finaly::centrality_state::CentralityState;
use crate::core::dex::visitors::finaly::traverser::factory::duplicated_traverser_state_factory::DuplicatedTraverserStateFactory;
use crate::core::dex::visitors::finaly::traverser::factory::traverser_state_factory::TraverserStateFactory;
use crate::core::dex::visitors::finaly::traverser::handlers::abstract_active_path_traverser_handler::{
	AbstractActivePathTraverserHandler, AbstractActivePathTraverserHandlerKind,
};
use crate::core::dex::visitors::finaly::traverser::state::identified_scope_with_terminator_traverser_state;
use crate::core::dex::visitors::finaly::traverser::state::new_block_traverser_state;
use crate::core::dex::visitors::finaly::traverser::state::terminal_traverser_state::{self, TerminationReason};
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::{self, TraverserActivePathState};
use crate::core::dex::visitors::finaly::traverser::state::traverser_block_info::TraverserBlockInfo;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::{
	ComparisonState, TraverserState, TraverserStateKind,
};
use crate::core::dex::visitors::finaly::traverser::state::unknown_advance_strategy_traverser_state::UnknownAdvanceStrategyTraverserState;
use crate::core::utils::block_utils;
use crate::ir::context::Ctx;
use crate::ir::ids::{BlockId, MethodId};
use crate::ir::Shared;
use crate::java::{JList, JResult};

/// Java `private static List<BlockNode> orderBlocks(List<BlockNode> blocks)`.
fn order_blocks(blocks: &[BlockId]) -> Vec<BlockId> {
	// JAVA: new ArrayList<>(blocks)
	let dup: Vec<BlockId> = blocks.to_vec();
	// Collections.sort(dup, (blk1, blk2) -> Integer.compare(blk1.getCId(), blk2.getCId()));
	// (JAVA: the sort is commented out in the Java source too.)
	dup
}

/// Java `(UnknownAdvanceStrategyTraverserState) state` cast: the handle stays the same object.
fn cast_unknown_advance(state: &Shared<TraverserState>) -> Shared<TraverserState> {
	if !matches!(
		state.get().kind,
		TraverserStateKind::UnknownAdvanceStrategyTraverserState(..)
	) {
		panic!("ClassCastException: state is not an UnknownAdvanceStrategyTraverserState");
	}
	state.clone()
}

/// Java `public final class PredecessorMergeActivePathTraverserHandler`. A zero-size marker for the
/// subclass; the comparator state lives in the base's kind payload.
pub struct PredecessorMergeActivePathTraverserHandler;

impl PredecessorMergeActivePathTraverserHandler {
	/// Java `public PredecessorMergeActivePathTraverserHandler(TraverserActivePathState initialState) { super(initialState); }`
	pub fn new(initial_state: Shared<TraverserActivePathState>) -> AbstractActivePathTraverserHandler {
		AbstractActivePathTraverserHandler::new_kind(
			AbstractActivePathTraverserHandlerKind::PredecessorMergeActivePathTraverserHandler(initial_state),
		)
	}

	/// Java `@Override protected List<TraverserActivePathState> handle() throws TraverserException`.
	pub(crate) fn handle(
		cx: &mut Ctx<'_>,
		this: &AbstractActivePathTraverserHandler,
	) -> JResult<JList<Shared<TraverserActivePathState>>> {
		// At this point, we expect the handler to contain the block state of the path which is
		// requesting a predecessor merge. If the other handler also requests a predecessor merge,
		// we can merge the two. If not, we'll split the active handler to support the multiple
		// paths.
		let comparator: Shared<TraverserActivePathState> = this.get_comparator().clone();
		let finally_state: Shared<TraverserState> = comparator.get().get_finally_state();
		let candidate_state: Shared<TraverserState> = comparator.get().get_candidate_state();

		let finally_needs_duplicate = finally_state.get().get_compare_state() == ComparisonState::ReadyToCompare;
		let candidate_needs_duplicate = candidate_state.get().get_compare_state() == ComparisonState::ReadyToCompare;
		let should_merge = finally_needs_duplicate && candidate_needs_duplicate;

		if should_merge {
			Self::merge_scopes(
				cx,
				this,
				&cast_unknown_advance(&finally_state),
				&cast_unknown_advance(&candidate_state),
			)
		} else {
			let advancing_state: Shared<TraverserState>;
			let other_state: Shared<TraverserState>;
			if finally_needs_duplicate {
				advancing_state = cast_unknown_advance(&finally_state);
				other_state = candidate_state;
			} else {
				advancing_state = cast_unknown_advance(&candidate_state);
				other_state = finally_state;
			}
			Ok(Self::duplicate_for_paths(
				cx,
				&comparator,
				&advancing_state,
				&other_state,
				finally_needs_duplicate,
			))
		}
	}

	/// Java `private List<TraverserActivePathState> mergeScopes(UnknownAdvanceStrategyTraverserState finallyState,
	/// UnknownAdvanceStrategyTraverserState candidateState) throws TraverserException`.
	fn merge_scopes(
		cx: &mut Ctx<'_>,
		this: &AbstractActivePathTraverserHandler,
		finally_state: &Shared<TraverserState>,
		candidate_state: &Shared<TraverserState>,
	) -> JResult<JList<Shared<TraverserActivePathState>>> {
		// JAVA: getNextBlocks() returns the live list; nothing modifies it here, so a copy is read.
		let finally_blocks: Vec<BlockId> = UnknownAdvanceStrategyTraverserState::get_next_blocks(&finally_state.get()).to_vec();
		let candidate_blocks: Vec<BlockId> =
			UnknownAdvanceStrategyTraverserState::get_next_blocks(&candidate_state.get()).to_vec();

		let finally_blocks_size = finally_blocks.len() as i32;
		let candidate_blocks_size = candidate_blocks.len() as i32;

		let states: JList<Shared<TraverserActivePathState>>;
		// JAVA: `%` by zero throws ArithmeticException; `wrapping_rem` panics the same way.
		if candidate_blocks_size.wrapping_rem(finally_blocks_size) == 0 && candidate_blocks_size == finally_blocks_size {
			let finally_blocks_ordered = order_blocks(&finally_blocks);
			let candidate_blocks_ordered = order_blocks(&candidate_blocks);

			let duplication_count = candidate_blocks_size.wrapping_div(finally_blocks_size);

			let mut new_states: JList<Shared<TraverserActivePathState>> = JList::new();
			let mut i: i32 = 0;
			while i < duplication_count {
				let mut candidate_blocks_subset: Vec<BlockId> = Vec::with_capacity(finally_blocks_size as usize);
				let mut j: i32 = 0;
				while j < finally_blocks_size {
					candidate_blocks_subset
						.push(candidate_blocks_ordered[i.wrapping_mul(finally_blocks_size).wrapping_add(j) as usize]);
					j += 1;
				}

				let comparator_state = Self::get_scope_for_blocks(cx, this, &finally_blocks_ordered, &candidate_blocks_subset);
				new_states.add(comparator_state);
				i += 1;
			}
			states = new_states;
		} else {
			let finally_state_factory = terminal_traverser_state::get_factory(TerminationReason::UNMERGEABLE_STATE);
			let candidate_state_factory = terminal_traverser_state::get_factory(TerminationReason::UNMERGEABLE_STATE);
			let new_state = traverser_active_path_state::produce_from_factories(
				this.get_comparator(),
				&*finally_state_factory,
				&*candidate_state_factory,
			);
			// JAVA: List.of(newState)
			states = JList::unmodifiable(vec![new_state]);
		}
		Ok(states)
	}

	/// Java `private List<TraverserActivePathState> duplicateForPaths(TraverserActivePathState comparator,
	/// UnknownAdvanceStrategyTraverserState advancingState, TraverserState otherState,
	/// boolean duplicateIsFromFinally)`.
	fn duplicate_for_paths(
		cx: &Ctx<'_>,
		comparator: &Shared<TraverserActivePathState>,
		advancing_state: &Shared<TraverserState>,
		other_state: &Shared<TraverserState>,
		duplicate_is_from_finally: bool,
	) -> JList<Shared<TraverserActivePathState>> {
		// JAVA: getNextBlocks() returns the live list; nothing modifies it in the loop, so a copy is
		// iterated.
		let next_predecessors: Vec<BlockId> =
			UnknownAdvanceStrategyTraverserState::get_next_blocks(&advancing_state.get()).to_vec();
		let mut new_paths: JList<Shared<TraverserActivePathState>> = JList::new();
		for &predecessor in next_predecessors.iter() {
			// JAVA-ALIAS: Java passes the same CentralityState object (no duplicate()) to every new
			// state, so all of them alias the advancing state's centrality state. The factory takes an
			// owned CentralityState, so a copy is passed; see guide_gaps (CentralityState aliasing).
			let centrality_state: CentralityState = advancing_state.get().get_centrality_state().duplicate();
			let duplicate_path_block_info = TraverserBlockInfo::new_block_node(predecessor);
			let duplicate_path_state_factory: Box<dyn TraverserStateFactory<State = TraverserState>> =
				new_block_traverser_state::get_factory(centrality_state, duplicate_path_block_info);
			// JAVA: new DuplicatedTraverserStateFactory<>(otherState) keeps a reference to the same
			// state object, so the handle is passed (DuplicatedTraverserStateFactory.baseState is
			// `borrowed?` in OWNERSHIP.tsv; its constructor must take Shared<TraverserState>).
			let other_state_factory: Box<dyn TraverserStateFactory<State = TraverserState>> =
				Box::new(DuplicatedTraverserStateFactory::new(other_state.clone()));

			let comparator_duplicated: Shared<TraverserActivePathState> = comparator.get_ref().duplicate(cx);
			let new_path_state: Shared<TraverserActivePathState>;
			if duplicate_is_from_finally {
				new_path_state = traverser_active_path_state::produce_from_factories(
					&comparator_duplicated,
					&*duplicate_path_state_factory,
					&*other_state_factory,
				);
			} else {
				new_path_state = traverser_active_path_state::produce_from_factories(
					&comparator_duplicated,
					&*other_state_factory,
					&*duplicate_path_state_factory,
				);
			}
			new_paths.add(new_path_state);
		}
		new_paths
	}

	/// Java `private TraverserActivePathState getScopeForBlocks(List<BlockNode> finallyBlocks,
	/// List<BlockNode> candidateBlocks)`.
	fn get_scope_for_blocks(
		cx: &Ctx<'_>,
		this: &AbstractActivePathTraverserHandler,
		finally_blocks: &[BlockId],
		candidate_blocks: &[BlockId],
	) -> Shared<TraverserActivePathState> {
		let comparator: Shared<TraverserActivePathState> = this.get_comparator().clone();
		let mth: MethodId = this.get_comparator().get_ref().get_global_common_state().get_ref().get_method_node();

		let finally_state: Shared<TraverserState> = comparator.get().get_finally_state();
		let candidate_state: Shared<TraverserState> = comparator.get().get_candidate_state();

		let finally_global_state = comparator.get().get_global_state_for(&finally_state);
		// JAVA-ALIAS: Java passes the state's own CentralityState object (no duplicate()); the factory
		// takes an owned CentralityState, so a copy is passed; see guide_gaps.
		let finally_centrality_state: CentralityState = finally_state.get().get_centrality_state().duplicate();
		let finally_terminator: Option<BlockId> = block_utils::get_bottom_common_predecessor_method_node_list_set(
			cx,
			mth,
			finally_blocks,
			finally_global_state.get().get_contained_blocks(),
		);
		let finally_state_factory = identified_scope_with_terminator_traverser_state::get_factory(
			finally_centrality_state,
			finally_blocks.to_vec(),
			// JAVA: @Nullable result is passed straight through (Java does not NPE here; a null terminus
			// is only read later by MergePathActivePathTraverserHandler). The Rust factory takes a
			// non-null BlockId, so the null case is a todo! until scopeTerminator becomes Option<BlockId>.
			match finally_terminator {
				Some(b) => b,
				None => todo!(
					"PredecessorMergeActivePathTraverserHandler.java:137: getBottomCommonPredecessor returned \
					 null; IdentifiedScopeWithTerminatorTraverserState.scopeTerminator must become Option<BlockId>"
				),
			},
		);

		let candidate_global_state = comparator.get().get_global_state_for(&candidate_state);
		let candidate_centrality_state: CentralityState = candidate_state.get().get_centrality_state().duplicate();
		let candidate_terminator: Option<BlockId> = block_utils::get_bottom_common_predecessor_method_node_list_set(
			cx,
			mth,
			candidate_blocks,
			candidate_global_state.get().get_contained_blocks(),
		);
		let candidate_state_factory = identified_scope_with_terminator_traverser_state::get_factory(
			candidate_centrality_state,
			candidate_blocks.to_vec(),
			// JAVA: @Nullable passed straight through; see finally_terminator above.
			match candidate_terminator {
				Some(b) => b,
				None => todo!(
					"PredecessorMergeActivePathTraverserHandler.java:144: getBottomCommonPredecessor returned \
					 null; IdentifiedScopeWithTerminatorTraverserState.scopeTerminator must become Option<BlockId>"
				),
			},
		);

		traverser_active_path_state::produce_from_factories(&comparator, &*finally_state_factory, &*candidate_state_factory)
	}
}
