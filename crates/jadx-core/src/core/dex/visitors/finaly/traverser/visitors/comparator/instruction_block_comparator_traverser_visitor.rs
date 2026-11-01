// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/visitors/comparator/InstructionBlockComparatorTraverserVisitor.java

//! Java `public final class InstructionBlockComparatorTraverserVisitor extends AbstractTraverserComparatorVisitor`.
//!
//! Per PORTING.md resolved question 5 the base is one struct carrying
//! `kind: AbstractTraverserComparatorVisitorKind`. This file holds the subclass's own fields
//! (`InstructionBlockComparatorTraverserVisitorData`, the variant payload), the subclass
//! constructor (`new`), the private static helpers (free functions), and the body of the `visit`
//! override as an associated function taking the base.
//!
//! Object model: `TraverserActivePathState` and `TraverserState` are identity objects aliased
//! across states (the comparator state forms a cycle with its state refs), so both are handled as
//! `Shared<..>` handles, as in `traverser_controller.rs` / `traverser_state.rs`.
//! `TraverserActivePathState.produceFromFactories` is the free function
//! `traverser_active_path_state::produce_from_factories(&Shared<..>, &dyn ..Factory, &dyn ..Factory)`;
//! the producers are passed by reference (`&*producer`), as Java passes them without transferring them.
//! Guards from `Shared::get()` are never held across a call that may lock the same object again
//! (the finally and candidate handles may be the same object).

use crate::core::dex::visitors::finaly::centrality_state::CentralityState;
use crate::core::dex::visitors::finaly::same_instructions_strategy::SameInstructionsStrategy;
use crate::core::dex::visitors::finaly::same_instructions_strategy_impl::SameInstructionsStrategyImpl;
use crate::core::dex::visitors::finaly::traverser::factory::duplicated_traverser_state_factory::DuplicatedTraverserStateFactory;
use crate::core::dex::visitors::finaly::traverser::factory::traverser_state_factory::TraverserStateFactory;
use crate::core::dex::visitors::finaly::traverser::state::no_block_traverser_state;
use crate::core::dex::visitors::finaly::traverser::state::terminal_traverser_state::{self, TerminationReason};
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::{self, MatchedInsnSet, TraverserActivePathState};
use crate::core::dex::visitors::finaly::traverser::state::traverser_block_info::TraverserBlockInfo;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::TraverserState;
use crate::core::dex::visitors::finaly::traverser::visitors::comparator::abstract_traverser_comparator_visitor::{
	AbstractTraverserComparatorVisitor, AbstractTraverserComparatorVisitorKind,
};
use crate::core::utils::pair::Pair;
use crate::ir::context::Ctx;
use crate::ir::ids::{BlockId, InsnId};
use crate::ir::Shared;
use crate::java::exceptions::UNSUPPORTED_OPERATION_EXCEPTION;
use crate::java::JList;

/// Java `public final class InstructionBlockComparatorTraverserVisitor`. A zero-size marker for the
/// subclass; an instance is an `AbstractTraverserComparatorVisitor` whose kind is
/// `AbstractTraverserComparatorVisitorKind::InstructionBlockComparatorTraverserVisitor(..)`.
pub struct InstructionBlockComparatorTraverserVisitor;

/// The subclass's own instance fields (variant payload of the base kind).
pub struct InstructionBlockComparatorTraverserVisitorData {
	/// Java `private final SameInstructionsStrategy sameInstructionsStrategy = new SameInstructionsStrategyImpl();`
	pub(crate) same_instructions_strategy: SameInstructionsStrategy,
}

/// Java `new DuplicatedTraverserStateFactory<>(state)`: the factory keeps a reference to the state
/// object (aliased, as in Java) and duplicates it when it generates.
fn duplicated_factory_of(state: &Shared<TraverserState>) -> Box<dyn TraverserStateFactory<State = TraverserState>> {
	Box::new(DuplicatedTraverserStateFactory::new(state.clone()))
}

/// Java `private static TraverserActivePathState createStateForPerfectMatch(TraverserActivePathState previousState,
/// BlockNode finallyBlock, BlockNode candidateBlock)`.
fn create_state_for_perfect_match(
	previous_state: &Shared<TraverserActivePathState>,
	finally_block: BlockId,
	candidate_block: BlockId,
) -> Shared<TraverserActivePathState> {
	let previous_finally_state = previous_state.get().get_finally_state();
	let mut finally_centrality_state: CentralityState =
		previous_finally_state.get().get_centrality_state().duplicate();
	let previous_candidate_state = previous_state.get().get_candidate_state();
	let mut candidate_centrality_state: CentralityState =
		previous_candidate_state.get().get_centrality_state().duplicate();

	finally_centrality_state.set_allows_central(false);
	candidate_centrality_state.set_allows_central(false);
	finally_centrality_state.set_allows_non_starting_node(false);
	candidate_centrality_state.set_allows_non_starting_node(false);

	let finally_state_producer: Box<dyn TraverserStateFactory<State = TraverserState>> =
		no_block_traverser_state::get_factory(finally_centrality_state, finally_block);
	let candidate_state_producer: Box<dyn TraverserStateFactory<State = TraverserState>> =
		no_block_traverser_state::get_factory(candidate_centrality_state, candidate_block);

	traverser_active_path_state::produce_from_factories(previous_state, &*finally_state_producer, &*candidate_state_producer)
}

/// Java `private static TraverserActivePathState createStateForUnevenMatch(TraverserActivePathState previousState,
/// TraverserState finallyState, TraverserState candidateState, BlockNode finallyBlock, BlockNode candidateBlock,
/// int finallyInsnsSize, int candidateInsnsSize)`.
#[allow(clippy::too_many_arguments)]
fn create_state_for_uneven_match(
	previous_state: &Shared<TraverserActivePathState>,
	finally_state: &Shared<TraverserState>,
	candidate_state: &Shared<TraverserState>,
	finally_block: BlockId,
	candidate_block: BlockId,
	finally_insns_size: i32,
	candidate_insns_size: i32,
) -> Shared<TraverserActivePathState> {
	let max_iterate_count: i32 = std::cmp::max(finally_insns_size, candidate_insns_size);
	let finally_overruns = finally_insns_size > candidate_insns_size;

	let insns_delta: i32;
	// JAVA: the DuplicatedTraverserStateFactory side is assigned in the branches below; here it is
	// left as None and created after the bottom-offset write (see duplicated_factory_of).
	let mut new_finally_state_producer: Option<Box<dyn TraverserStateFactory<State = TraverserState>>> = None;
	let mut new_candidate_state_producer: Option<Box<dyn TraverserStateFactory<State = TraverserState>>> = None;
	// JAVA: TraverserBlockInfo adjustedBlockInfo = <state>.getBlockInsnInfo(); — a live reference
	// into the state's block info. Held here as the state handle whose block info is adjusted, and
	// re-fetched through it at the write below.
	let adjusted_block_info_owner: &Shared<TraverserState>;
	if finally_overruns {
		// More finally instructions than candidate instructions
		let mut candidate_centrality_state: CentralityState = candidate_state.get().get_centrality_state().duplicate();
		candidate_centrality_state.set_allows_central(false);
		candidate_centrality_state.set_allows_non_starting_node(false);
		{
			let mut finally_state_guard = finally_state.get();
			let finally_centrality_state: &mut CentralityState = finally_state_guard.get_centrality_state_mut();
			finally_centrality_state.set_allows_central(false);
			finally_centrality_state.set_allows_non_starting_node(false);
		}

		insns_delta = finally_insns_size.wrapping_sub(max_iterate_count);
		// JAVA: newFinallyStateProducer = new DuplicatedTraverserStateFactory<>(finallyState); keeps a
		// reference to the same state object; the bottom-offset write below happens before the
		// factory generates, and the factory must observe it, so it is created after that write.
		adjusted_block_info_owner = finally_state;
		new_candidate_state_producer = Some(no_block_traverser_state::get_factory(candidate_centrality_state, candidate_block));
	} else {
		// More candidate instructions than finally instructions
		let mut finally_centrality_state: CentralityState = finally_state.get().get_centrality_state().duplicate();
		finally_centrality_state.set_allows_central(false);
		finally_centrality_state.set_allows_non_starting_node(false);
		{
			let mut candidate_state_guard = candidate_state.get();
			let candidate_centrality_state: &mut CentralityState = candidate_state_guard.get_centrality_state_mut();
			candidate_centrality_state.set_allows_central(false);
			candidate_centrality_state.set_allows_non_starting_node(false);
		}

		insns_delta = candidate_insns_size.wrapping_sub(max_iterate_count);
		candidate_state.get().get_centrality_state_mut().set_allows_central(false);
		// JAVA: newCandidateStateProducer = new DuplicatedTraverserStateFactory<>(candidateState);
		// same aliasing as the finally branch above; created after the bottom-offset write.
		adjusted_block_info_owner = candidate_state;
		new_finally_state_producer = Some(no_block_traverser_state::get_factory(finally_centrality_state, finally_block));
	}
	{
		let mut owner_guard = adjusted_block_info_owner.get();
		// JAVA: getBlockInsnInfo() is @Nullable and dereferenced unchecked.
		let adjusted_block_info: &mut TraverserBlockInfo = owner_guard
			.get_block_insn_info_mut()
			.expect("NullPointerException: TraverserState.getBlockInsnInfo() is null");
		let bottom_offset = adjusted_block_info.get_bottom_offset().wrapping_add(insns_delta);
		adjusted_block_info.set_bottom_offset(bottom_offset);
	}
	let new_finally_state_producer: Box<dyn TraverserStateFactory<State = TraverserState>> =
		new_finally_state_producer.unwrap_or_else(|| duplicated_factory_of(finally_state));
	let new_candidate_state_producer: Box<dyn TraverserStateFactory<State = TraverserState>> =
		new_candidate_state_producer.unwrap_or_else(|| duplicated_factory_of(candidate_state));

	traverser_active_path_state::produce_from_factories(previous_state, &*new_finally_state_producer, &*new_candidate_state_producer)
}

/// Java `private static TraverserActivePathState createStateForBlockSkip(TraverserActivePathState previousState,
/// TraverserState finallyState, TraverserState candidateState, BlockNode finallyBlock, BlockNode candidateBlock)`.
fn create_state_for_block_skip(
	previous_state: &Shared<TraverserActivePathState>,
	finally_state: &Shared<TraverserState>,
	candidate_state: &Shared<TraverserState>,
	finally_block: BlockId,
	candidate_block: BlockId,
) -> Shared<TraverserActivePathState> {
	// JAVA: CentralityState finallyCentralityState = finallyState.getCentralityState();
	// JAVA: CentralityState candidateCentralityState = candidateState.getCentralityState();
	// Live references into the states; read and written through the state handles below. Both
	// getters run here first, as in Java (each throws UOE for a state without centrality).
	let _ = finally_state.get().get_centrality_state();
	let _ = candidate_state.get().get_centrality_state();

	// TODO: Maybe replace this with controller logic so that we can determine if we need to use these
	// as path ends and then merge above path?

	// Fix up finally path first. If this continues to fail, check if candidate can be fixed up in a
	// later iteration.
	let finally_allows_non_starting_node = finally_state.get().get_centrality_state().get_allows_non_starting_node();
	if finally_allows_non_starting_node {
		let finally_centrality_state: CentralityState = {
			let mut finally_state_guard = finally_state.get();
			let cs = finally_state_guard.get_centrality_state_mut();
			cs.set_allows_non_starting_node(false);
			// JAVA: NoBlockTraverserState.getFactory(finallyCentralityState, ..) passes the same
			// CentralityState object, so the new state aliases the old state's one. CentralityState
			// is a `value` type (TYPES.tsv) and NoBlockTraverserState.getFactory takes it by value,
			// so a full copy is passed: later mutations on either side are no longer seen by the
			// other (TYPES.tsv equality is `identity`; aliasing lost, see guide_gaps).
			cs.duplicate()
		};
		let new_finally_state_producer: Box<dyn TraverserStateFactory<State = TraverserState>> =
			no_block_traverser_state::get_factory(finally_centrality_state, finally_block);
		let new_candidate_state_producer: Box<dyn TraverserStateFactory<State = TraverserState>> =
			duplicated_factory_of(candidate_state);
		traverser_active_path_state::produce_from_factories(previous_state, &*new_finally_state_producer, &*new_candidate_state_producer)
	} else {
		let candidate_centrality_state: CentralityState = {
			let mut candidate_state_guard = candidate_state.get();
			let cs = candidate_state_guard.get_centrality_state_mut();
			cs.set_allows_non_starting_node(false);
			// JAVA: same aliasing as the finally branch above; a full copy is passed.
			cs.duplicate()
		};
		let new_candidate_state_producer: Box<dyn TraverserStateFactory<State = TraverserState>> =
			no_block_traverser_state::get_factory(candidate_centrality_state, candidate_block);
		let new_finally_state_producer: Box<dyn TraverserStateFactory<State = TraverserState>> =
			duplicated_factory_of(finally_state);
		traverser_active_path_state::produce_from_factories(previous_state, &*new_finally_state_producer, &*new_candidate_state_producer)
	}
}

/// Java `private static TraverserActivePathState createStateForTerminatorState(TraverserActivePathState previousState)`.
fn create_state_for_terminator_state(previous_state: &Shared<TraverserActivePathState>) -> Shared<TraverserActivePathState> {
	let finally_state_producer: Box<dyn TraverserStateFactory<State = TraverserState>> =
		terminal_traverser_state::get_factory(TerminationReason::NON_MATCHING_INSTRUCTIONS);
	let candidate_state_producer: Box<dyn TraverserStateFactory<State = TraverserState>> =
		terminal_traverser_state::get_factory(TerminationReason::NON_MATCHING_INSTRUCTIONS);

	traverser_active_path_state::produce_from_factories(previous_state, &*finally_state_producer, &*candidate_state_producer)
}

impl InstructionBlockComparatorTraverserVisitor {
	/// Java implicit `public InstructionBlockComparatorTraverserVisitor()`: `super()` plus the field
	/// initializer `sameInstructionsStrategy = new SameInstructionsStrategyImpl()`.
	pub fn new() -> AbstractTraverserComparatorVisitor {
		AbstractTraverserComparatorVisitor::new_kind(
			AbstractTraverserComparatorVisitorKind::InstructionBlockComparatorTraverserVisitor(
				InstructionBlockComparatorTraverserVisitorData {
					same_instructions_strategy: SameInstructionsStrategyImpl::new(),
				},
			),
		)
	}

	/// Java `private final SameInstructionsStrategy sameInstructionsStrategy` read from the base's kind.
	fn same_instructions_strategy(this: &AbstractTraverserComparatorVisitor) -> &SameInstructionsStrategy {
		match &this.kind {
			AbstractTraverserComparatorVisitorKind::InstructionBlockComparatorTraverserVisitor(data) => {
				&data.same_instructions_strategy
			}
		}
	}

	/// Java `@Override public TraverserActivePathState visit(TraverserActivePathState state)`.
	/// Dispatched from the base's `visit`.
	pub(crate) fn visit(
		this: &AbstractTraverserComparatorVisitor,
		cx: &Ctx<'_>,
		state: &Shared<TraverserActivePathState>,
	) -> Shared<TraverserActivePathState> {
		let finally_state: Shared<TraverserState> = state.get().get_finally_state();
		let candidate_state: Shared<TraverserState> = state.get().get_candidate_state();

		// JAVA: the block infos are live references into the states; this method only reads them
		// before createStateForUnevenMatch (which writes through the state handle), so a snapshot
		// taken here observes the same values. registerWithBlockInfo only reads `info` and does not
		// store it. The snapshots must not be read after the createStateFor* calls below.
		let finally_block_info: Option<TraverserBlockInfo> =
			finally_state.get().get_block_insn_info().map(|info| info.duplicate());
		let candidate_block_info: Option<TraverserBlockInfo> =
			candidate_state.get().get_block_insn_info().map(|info| info.duplicate());

		let (finally_block_info, candidate_block_info) = match (finally_block_info, candidate_block_info) {
			(Some(f), Some(c)) => (f, c),
			_ => crate::jthrow!(
				UNSUPPORTED_OPERATION_EXCEPTION,
				"The instruction comparator handler has received a state which does not support block insn info"
			),
		};

		let finally_block: BlockId = finally_block_info.get_block();
		let candidate_block: BlockId = candidate_block_info.get_block();

		let finally_insns: &[InsnId] = finally_block_info.get_insns_slice(cx);
		let candidate_insns: &[InsnId] = candidate_block_info.get_insns_slice(cx);
		let finally_insns_size: i32 = finally_insns.len() as i32;
		let candidate_insns_size: i32 = candidate_insns.len() as i32;

		let max_iterate_count: i32 = std::cmp::min(finally_insns_size, candidate_insns_size);

		let mut matching_insns: JList<Pair<InsnId>> = JList::with_capacity(max_iterate_count as usize);

		// Search through each instruction in reverse and see how many match
		let same_instructions_strategy = Self::same_instructions_strategy(this);
		let mut i: i32 = 0;
		while i < max_iterate_count {
			let candidate_insn: InsnId =
				candidate_insns[candidate_insns_size.wrapping_sub(i).wrapping_sub(1) as usize];
			let finally_insn: InsnId = finally_insns[finally_insns_size.wrapping_sub(i).wrapping_sub(1) as usize];

			if !same_instructions_strategy.same_insns(cx, candidate_insn, finally_insn) {
				break;
			}

			let match_: Pair<InsnId> = Pair::new(finally_insn, candidate_insn);
			matching_insns.add(match_);
			i = i.wrapping_add(1);
		}

		let matched_insns_count: i32 = matching_insns.len() as i32;

		state.get_ref().register_with_block_info(cx, &finally_block_info, matched_insns_count);
		state.get_ref().register_with_block_info(cx, &candidate_block_info, matched_insns_count);

		let finally_overruns = finally_insns_size > candidate_insns_size;
		let candidate_overruns = finally_insns_size < candidate_insns_size;
		let same_sized_slices = !finally_overruns && !candidate_overruns;
		let all_matched = matched_insns_count == max_iterate_count;
		let none_matched = matched_insns_count == 0;

		// JAVA: state.getMatchedInsns().addAll(matchingInsns); — the set is shared with every state
		// produced from this one (produceFromFactories passes the same set on), so the adds go
		// through the shared handle, in list order.
		let matched_insns: Shared<MatchedInsnSet> = state.get_ref().get_matched_insns();
		{
			let mut matched_insns_guard = matched_insns.get();
			for m in matching_insns.into_iter() {
				matched_insns_guard.add(m);
			}
		}

		let new_state: Shared<TraverserActivePathState>;
		if all_matched {
			if same_sized_slices {
				// All instructions matched and there are no more instructions to match in either
				// block. Continue to the next set of blocks.
				new_state = create_state_for_perfect_match(state, finally_block, candidate_block);
			} else {
				// All instructions matched, however one block contained more instructions than the
				// other. Continue to next set of blocks for the handler whose instructions list was
				// fully searched.
				new_state = create_state_for_uneven_match(
					state,
					&finally_state,
					&candidate_state,
					finally_block,
					candidate_block,
					finally_insns_size,
					candidate_insns_size,
				);
			}
		} else if none_matched && Self::either_state_allows_block_skip(this, &finally_state, &candidate_state) {
			new_state = create_state_for_block_skip(state, &finally_state, &candidate_state, finally_block, candidate_block);
		} else {
			// If any didn't match, this means that the first instructions of the block don't
			// match. This therefore means that no future blocks should be marked as duplicate
			// instructions and thus we should return a terminator state to stop the search.
			new_state = create_state_for_terminator_state(state);
		}

		new_state
	}

	/// Java `private boolean eitherStateAllowsBlockSkip(TraverserState finallyState, TraverserState candidateState)`.
	fn either_state_allows_block_skip(
		_this: &AbstractTraverserComparatorVisitor,
		finally_state: &Shared<TraverserState>,
		candidate_state: &Shared<TraverserState>,
	) -> bool {
		// Each state is locked in its own statement: both handles may be the same object.
		// JAVA: both getCentralityState() calls (which throw UOE for unsupported states) run before
		// the `||`; the flags are read in the same order.
		let finally_allows = finally_state.get().get_centrality_state().get_allows_non_starting_node();
		let candidate_allows = candidate_state.get().get_centrality_state().get_allows_non_starting_node();

		finally_allows || candidate_allows
	}
}
