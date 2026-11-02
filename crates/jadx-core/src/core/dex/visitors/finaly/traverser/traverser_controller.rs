// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/TraverserController.java

//! Java `public final class TraverserController`.
//!
//! `TraverserState` and `TraverserActivePathState` are value-scope classes with identity equality
//! (TYPES.tsv) that Java aliases (a state holds its active path state, the active path state holds
//! its states through `AtomicReference`s) and compares with `==` (`previousFinallyState.get() ==
//! finallyState`, `results.get(0) != activePathState`). Per PORTING.md ("aliased mutable non-node
//! object ... value types compared with `==`" → `ir::Shared<T>`) both are held here as
//! `Shared<..>` handles and `==` is `Shared::ptr_eq`.
//!
//! The local `AtomicReference<TraverserState>` cells of `process` are plain mutable locals passed
//! to `advance` as `&mut Option<Shared<TraverserState>>` (Java creates them with `null`; they are
//! never shared across threads or stored).

use std::rc::Rc;

use crate::core::dex::visitors::finaly::traverser::handlers::abstract_active_path_traverser_handler::AbstractActivePathTraverserHandler;
use crate::core::dex::visitors::finaly::traverser::handlers::abstract_block_path_traverser_handler::AbstractBlockPathTraverserHandler;
use crate::core::dex::visitors::finaly::traverser::handlers::abstract_block_traverser_handler::{
	AbstractBlockTraverserHandler, AbstractBlockTraverserHandlerKind,
};
use crate::core::dex::visitors::finaly::traverser::state::recovered_from_cache_traverser_state;
use crate::core::dex::visitors::finaly::traverser::state::terminal_traverser_state::{self, TerminationReason};
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::{self, TraverserActivePathState};
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::{ComparisonState, TraverserState};
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::ids::BlockId;
use crate::ir::Shared;
use crate::java::{JList, JResult};
use crate::jthrow;

/// Java `Function<TraverserState, Boolean>`. The same function object is handed to every nested
/// controller (`new TraverserController(stateAbortCondition)`), so it is reference-counted.
pub type StateAbortCondition = Rc<dyn Fn(&Shared<TraverserState>) -> bool>;

/// Java `private static List<TraverserActivePathState> processHandlerImplementations(
/// TraverserActivePathState state, AbstractBlockTraverserHandler handler) throws TraverserException`.
///
/// `handler` is `Option` because `TraverserState.getNextHandler()` is `@Nullable`; Java's two
/// `instanceof` checks are both false for `null`, which reaches the `else` branch.
fn process_handler_implementations(
	cx: &mut Ctx<'_>,
	state: &Shared<TraverserActivePathState>,
	handler: Option<AbstractBlockTraverserHandler>,
) -> JResult<JList<Shared<TraverserActivePathState>>> {
	match handler.map(|h| h.kind) {
		Some(AbstractBlockTraverserHandlerKind::AbstractBlockPathTraverserHandler(kind)) => {
			AbstractBlockPathTraverserHandler::new_kind(kind).process(cx)?;
			Ok(JList::unmodifiable(vec![state.clone()]))
		}
		Some(AbstractBlockTraverserHandlerKind::AbstractActivePathTraverserHandler(kind)) => {
			AbstractActivePathTraverserHandler::new_kind(kind).process(cx)
		}
		None => {
			jthrow!(
				JADX_RUNTIME_EXCEPTION,
				"A sealed class, {}, has an unknown implementation",
				"AbstractBlockPathTraverserHandler"
			);
		}
	}
}

/// Responsible for determining if two distinct subgraphs are the same within a graph by comparing
/// all blocks and their instructions.
/// This is used for identifying duplicated instructions for extracting finally blocks.
///
/// The terms "finally" and "candidate" are used to represent the two distinct subgraphs explored
/// by this controller; the "finally" subgraph, which is the subgraph which is what is being used
/// as a finally block, and the "candidate" subgraph, which is the subgraph which is being
/// compared to the "finally" subgraph to see if they are the same. There is only ever one
/// "finally" subgraph, however it is run against multiple different "candidate" subgraphs depending
/// on the complexity of the try catch block that this is being run for.
pub struct TraverserController {
	/// Java `private final @Nullable Function<TraverserState, Boolean> stateAbortCondition;`
	state_abort_condition: Option<StateAbortCondition>,
}

impl TraverserController {
	/// Java `public TraverserController() { this(null); }`
	pub fn new() -> TraverserController {
		TraverserController::new_function(None)
	}

	/// Java `public TraverserController(@Nullable Function<TraverserState, Boolean> stateAbortCondition)`.
	pub fn new_function(state_abort_condition: Option<StateAbortCondition>) -> TraverserController {
		TraverserController { state_abort_condition }
	}

	/// Processes a traverser path state using from a `TraverserActivePathState`. This
	/// function will continue evaluating an active path until either:
	/// - The state abort condition is met by both "finally" and "candidate" path, if there is one.
	/// - The path state of either the "finally" or "candidate" path has terminated.
	/// - The path has began a comparison of two blocks which have already been compared.
	/// - The "finally" and "candidate" states, on two different executions of
	///   `TraverserController::advance`, did not change.
	///
	/// This function will return a list of all of the different paths taken at the point of
	/// termination of each individual branch.
	pub fn process(
		&self,
		cx: &mut Ctx<'_>,
		state: Shared<TraverserActivePathState>,
	) -> JResult<JList<Shared<TraverserActivePathState>>> {
		let mut next_state = state;
		let mut previous_finally_state: Option<Shared<TraverserState>> = None;
		let mut previous_candidate_state: Option<Shared<TraverserState>> = None;
		loop {
			let advanced_states = self.advance(cx, &next_state, &mut previous_finally_state, &mut previous_candidate_state)?;
			let advanced_states = match advanced_states {
				Some(states) if !states.is_empty() => states,
				_ => break,
			};
			if advanced_states.len() != 1 {
				let next_controller = TraverserController::new_function(self.state_abort_condition.clone());
				let mut return_states: JList<Shared<TraverserActivePathState>> = JList::new();
				for advanced_state in advanced_states.iter() {
					let child_states = next_controller.process(cx, advanced_state.clone())?;
					return_states.add_all(child_states.into_iter());
				}
				return Ok(return_states);
			}
			next_state = advanced_states[0].clone();
		}
		Ok(JList::unmodifiable(vec![next_state]))
	}

	/// Processes a singular traverser state once.
	///
	/// Java returns `null` in two places; that is `Ok(None)` here.
	pub fn advance(
		&self,
		cx: &mut Ctx<'_>,
		state: &Shared<TraverserActivePathState>,
		previous_finally_state: &mut Option<Shared<TraverserState>>,
		previous_candidate_state: &mut Option<Shared<TraverserState>>,
	) -> JResult<Option<JList<Shared<TraverserActivePathState>>>> {
		let common_state = state.get().get_global_common_state();
		let finally_state = state.get().get_finally_state();
		let candidate_state = state.get().get_candidate_state();

		let same_finally = previous_finally_state.as_ref().is_some_and(|p| p.ptr_eq(&finally_state));
		let same_candidate = previous_candidate_state.as_ref().is_some_and(|p| p.ptr_eq(&candidate_state));
		if same_finally && same_candidate {
			let finally_state_producer = terminal_traverser_state::get_factory(TerminationReason::UNRESOLVABLE_STATES);
			let candidate_state_producer = terminal_traverser_state::get_factory(TerminationReason::UNRESOLVABLE_STATES);
			return Ok(Some(JList::unmodifiable(vec![traverser_active_path_state::produce_from_factories(
				state,
				&*finally_state_producer,
				&*candidate_state_producer,
			)])));
		}
		*previous_finally_state = Some(finally_state.clone());
		*previous_candidate_state = Some(candidate_state.clone());
		let finally_terminal = finally_state.get().is_terminal();
		let candidate_terminal = candidate_state.get().is_terminal();
		if finally_terminal || candidate_terminal {
			return Ok(None);
		}
		// JAVA: finallyState.getClass().equals(candidateState.getClass()) — every state class is a
		// leaf kind of TraverserState, so runtime class equality is kind-variant equality. Each guard
		// is taken in its own statement: both handles may be the same object.
		let finally_class = std::mem::discriminant(&finally_state.get().kind);
		let candidate_class = std::mem::discriminant(&candidate_state.get().kind);
		let finally_compare_state = finally_state.get().get_compare_state();
		let candidate_compare_state = candidate_state.get().get_compare_state();
		if finally_class == candidate_class
			&& matches!(finally_compare_state, ComparisonState::ReadyToCompare)
			&& matches!(candidate_compare_state, ComparisonState::ReadyToCompare)
		{
			let finally_block: Option<BlockId>;
			let candidate_block: Option<BlockId>;
			// JAVA: finallyBlockInfo.getBlock() may itself be null inside a non-null info.
			let finally_block_info_block = finally_state.get().get_block_insn_info().map(|info| info.get_block_opt());
			let candidate_block_info_block = candidate_state.get().get_block_insn_info().map(|info| info.get_block_opt());
			if let (Some(f), Some(c)) = (finally_block_info_block, candidate_block_info_block) {
				finally_block = f;
				candidate_block = c;
			} else {
				finally_block = None;
				candidate_block = None;
			}
			let is_cached: bool;
			if let (Some(f), Some(c)) = (finally_block, candidate_block) {
				is_cached = common_state.get().has_blocks_been_cached(cx, Some(f), Some(c));
			} else {
				is_cached = false;
			}
			if is_cached {
				let (f, c) = (finally_block.expect("NPE"), candidate_block.expect("NPE"));
				// Java holds the live cached list; it is only read here (iterated and passed to
				// mergeWith), so a copy of the handles is observationally the same.
				let dup_states: Vec<Shared<TraverserActivePathState>> = common_state
					.get()
					.get_cached_state_for(cx, f, c)
					.expect("NullPointerException: cached state list is null")
					.to_vec();
				let mut recovered_from_cache_states: JList<Shared<TraverserActivePathState>> =
					JList::with_capacity(dup_states.len());
				for dup_state in dup_states.iter() {
					let reused_finally_state = dup_state.get().get_finally_state();
					let reused_candidate_state = dup_state.get().get_candidate_state();
					let finally_state_producer = recovered_from_cache_traverser_state::get_factory(reused_finally_state);
					let candidate_state_producer = recovered_from_cache_traverser_state::get_factory(reused_candidate_state);
					let recovered_from_cache_state = traverser_active_path_state::produce_from_factories(
						state,
						&*finally_state_producer,
						&*candidate_state_producer,
					);
					recovered_from_cache_state.get().merge_with(cx, &dup_states);
					recovered_from_cache_states.add(recovered_from_cache_state);
				}
				return Ok(Some(recovered_from_cache_states));
			}
			let handler = TraverserState::get_next_handler(&candidate_state);
			return process_handler_implementations(cx, state, handler).map(Some);
		}
		let has_ready_to_compare = matches!(finally_compare_state, ComparisonState::ReadyToCompare)
			|| matches!(candidate_compare_state, ComparisonState::ReadyToCompare);
		let finally_state_aborted = self.advance_single_state(cx, state, &finally_state, has_ready_to_compare)?;
		let candidate_state_aborted = self.advance_single_state(cx, state, &candidate_state, has_ready_to_compare)?;
		if finally_state_aborted && candidate_state_aborted {
			return Ok(None);
		}
		Ok(Some(JList::unmodifiable(vec![state.clone()])))
	}

	/// Advances a singular state once.
	///
	/// Returns whether this state has been aborted by the state abort function.
	fn advance_single_state(
		&self,
		cx: &mut Ctx<'_>,
		active_path_state: &Shared<TraverserActivePathState>,
		single_state: &Shared<TraverserState>,
		has_ready_to_compare: bool,
	) -> JResult<bool> {
		let state_aborted = match &self.state_abort_condition {
			Some(condition) => condition(single_state),
			None => false,
		};
		if self.state_abort_condition.is_none() || !state_aborted {
			// Java re-calls getCompareState() for each operand; it is a pure getter.
			let compare_state = single_state.get().get_compare_state();
			if matches!(compare_state, ComparisonState::NotReady)
				|| matches!(compare_state, ComparisonState::AwaitingOptionalPredecessorMerge) && has_ready_to_compare
			{
				let handler = TraverserState::get_next_handler(single_state);
				let results = process_handler_implementations(cx, active_path_state, handler)?;
				if results.len() != 1 || !results[0].ptr_eq(active_path_state) {
					jthrow!(
						JADX_RUNTIME_EXCEPTION,
						"A traverser handler which was not expected to change path states actually did"
					);
				}
			}
		}
		Ok(state_aborted)
	}
}
