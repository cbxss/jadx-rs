// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/handlers/MergePathActivePathTraverserHandler.java

//! Java `public final class MergePathActivePathTraverserHandler extends AbstractActivePathTraverserHandler`.
//!
//! Per PORTING.md resolved question 5 the subclass file holds the subclass constructor
//! (`MergePathActivePathTraverserHandler::new(state) -> AbstractActivePathTraverserHandler`) and
//! the body of its `handle()` override as an associated function taking the base.
//!
//! `TraverserActivePathState`, `TraverserState`, `GlobalTraverserSourceState` and
//! `TraverserGlobalCommonState` are aliased value objects compared with `==` in Java, so they are
//! held as `ir::Shared<..>` handles and `==` is `Shared::ptr_eq` (same convention as
//! `TraverserController`).

use std::rc::Rc;

use crate::core::dex::instructions::args::register_arg::RegisterArgKey;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::visitors::finaly::centrality_state::CentralityState;
use crate::core::dex::visitors::finaly::traverser::global_traverser_source_state::GlobalTraverserSourceState;
use crate::core::dex::visitors::finaly::traverser::handlers::abstract_active_path_traverser_handler::{
	AbstractActivePathTraverserHandler, AbstractActivePathTraverserHandlerKind,
};
use crate::core::dex::visitors::finaly::traverser::state::identified_scope_with_terminator_traverser_state::IdentifiedScopeWithTerminatorTraverserState;
use crate::core::dex::visitors::finaly::traverser::state::new_block_traverser_state;
use crate::core::dex::visitors::finaly::traverser::state::recovered_from_cache_traverser_state::RecoveredFromCacheTraverserState;
use crate::core::dex::visitors::finaly::traverser::state::terminal_traverser_state::{self, TerminationReason};
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::{self, TraverserActivePathState};
use crate::core::dex::visitors::finaly::traverser::state::traverser_block_info::TraverserBlockInfo;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::{TraverserState, TraverserStateKind};
use crate::core::dex::visitors::finaly::traverser::traverser_controller::{StateAbortCondition, TraverserController};
use crate::core::dex::visitors::finaly::traverser::traverser_exception::TRAVERSER_EXCEPTION;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::ids::{ArgId, BlockId};
use crate::ir::Shared;
use crate::java::exceptions::java_try;
use crate::java::util::HashMap;
use crate::java::{JList, JResult};
use crate::jthrow;

/// Java `private static TraverserActivePathState createNonMatchingTerminator(TraverserActivePathState state)`.
fn create_non_matching_terminator(state: &Shared<TraverserActivePathState>) -> Shared<TraverserActivePathState> {
	let finally_state_factory = terminal_traverser_state::get_factory(TerminationReason::NON_MATCHING_PATHS);
	let candidate_state_factory = terminal_traverser_state::get_factory(TerminationReason::NON_MATCHING_PATHS);

	traverser_active_path_state::produce_from_factories(state, &*finally_state_factory, &*candidate_state_factory)
}

/// Java `private static boolean isStateOnTerminus(TraverserState state, BlockNode terminus)`.
fn is_state_on_terminus(state: &Shared<TraverserState>, terminus: Option<BlockId>) -> bool {
	let guard = state.get();
	let block_info = guard.get_block_insn_info();
	match block_info {
		None => false,
		// JAVA: blockInfo.getBlock() == terminus (identity on an arena node → ID equality); both the
		// block and the terminus may be null, and null == null is true as in Java.
		Some(block_info) => block_info.get_block_opt() == terminus,
	}
}

/// Java `private static Function<TraverserState, Boolean> getStateAbortOnTerminusFunction(
/// IdentifiedScopeWithTerminatorTraverserState finallyState,
/// IdentifiedScopeWithTerminatorTraverserState candidateState)`.
fn get_state_abort_on_terminus_function(
	finally_state: &Shared<TraverserState>,
	candidate_state: &Shared<TraverserState>,
) -> StateAbortCondition {
	let finally_terminus = IdentifiedScopeWithTerminatorTraverserState::get_terminus(&finally_state.get());
	let candidate_terminus = IdentifiedScopeWithTerminatorTraverserState::get_terminus(&candidate_state.get());
	let finally_global_state: Shared<GlobalTraverserSourceState> = TraverserState::get_global_state(finally_state);
	let candidate_global_state: Shared<GlobalTraverserSourceState> = TraverserState::get_global_state(candidate_state);

	Rc::new(move |state: &Shared<TraverserState>| -> bool {
		if TraverserState::get_global_state(state).ptr_eq(&finally_global_state) {
			is_state_on_terminus(state, finally_terminus)
		} else if TraverserState::get_global_state(state).ptr_eq(&candidate_global_state) {
			is_state_on_terminus(state, candidate_terminus)
		} else {
			jthrow!(
				JADX_RUNTIME_EXCEPTION,
				"Unknown global traverser state. Has a global state been duplicated?"
			);
		}
	})
}

/// Java `private static PostMergeStatus getScopeSplitPostMergeStatus(List<TraverserActivePathState> pathsTaken)`.
fn get_scope_split_post_merge_status(paths_taken: &[Shared<TraverserActivePathState>]) -> PostMergeStatus {
	// If the scope split is the same, all branches must not end in a terminator.
	let mut status = PostMergeStatus::new();
	for path in paths_taken.iter() {
		let finally_state: Shared<TraverserState>;
		let candidate_state: Shared<TraverserState>;
		let path_finally_terminal = path.get().get_finally_state().get().is_terminal();
		if path_finally_terminal || path.get().get_candidate_state().get().is_terminal() {
			let raw_finally_state = path.get().get_finally_state();
			let raw_candidate_state = path.get().get_candidate_state();
			let finally_is_cached = matches!(
				raw_finally_state.get().kind,
				TraverserStateKind::RecoveredFromCacheTraverserState(..)
			);
			let candidate_is_cached = matches!(
				raw_candidate_state.get().kind,
				TraverserStateKind::RecoveredFromCacheTraverserState(..)
			);
			if !(finally_is_cached && candidate_is_cached) {
				status.perfect_match = false;
				continue;
			}

			// JAVA: (RecoveredFromCacheTraverserState) casts; both checked above.
			let finally_cached_state = raw_finally_state;
			let candidate_cached_state = raw_candidate_state;
			// Each handle is locked in its own statement (no guard held across the `||`).
			let finally_can_continue = RecoveredFromCacheTraverserState::can_continue(&finally_cached_state.get());
			if finally_can_continue
				|| RecoveredFromCacheTraverserState::can_continue(&candidate_cached_state.get())
			{
				status.perfect_match = false;
				continue;
			}
			finally_state = RecoveredFromCacheTraverserState::get_underlying(&finally_cached_state.get());
			candidate_state = RecoveredFromCacheTraverserState::get_underlying(&candidate_cached_state.get());
		} else {
			finally_state = path.get().get_finally_state();
			candidate_state = path.get().get_candidate_state();
		}
		// Each state is read in its own scope: both handles may be the same object.
		let finally_centrality_handle: Shared<CentralityState> = finally_state.get().get_centrality_state();
		let finally_centrality_state = finally_centrality_handle.get_ref();
		let finally_allows_central = finally_centrality_state.get_allows_central();
		let finally_outputs: Vec<(RegisterArgKey, ArgId)> =
			finally_centrality_state.get_allowable_output_arguments().iter().map(|(&k, &a)| (k, a)).collect();
		drop(finally_centrality_state);
		let candidate_centrality_handle: Shared<CentralityState> = candidate_state.get().get_centrality_state();
		let candidate_centrality_state = candidate_centrality_handle.get_ref();
		let candidate_allows_central = candidate_centrality_state.get_allows_central();
		let candidate_outputs: Vec<(RegisterArgKey, ArgId)> =
			candidate_centrality_state.get_allowable_output_arguments().iter().map(|(&k, &a)| (k, a)).collect();
		drop(candidate_centrality_state);
		status.finally_allows_central &= finally_allows_central;
		status.candidate_allows_central &= candidate_allows_central;
		// JAVA: Set.addAll — HashSet.add keeps the existing equal element.
		for (k, a) in finally_outputs {
			if !status.finally_allowable_outputs.contains_key(&k) {
				status.finally_allowable_outputs.insert(k, a);
			}
		}
		for (k, a) in candidate_outputs {
			if !status.candidate_allowable_outputs.contains_key(&k) {
				status.candidate_allowable_outputs.insert(k, a);
			}
		}
	}
	status
}

/// Java `private static final class PostMergeStatus`.
///
/// Java `Set<RegisterArg>` dedups by `RegisterArg.equals`/`hashCode` (regNum + sVar), so the sets
/// are held as `RegisterArgKey -> ArgId` maps, the same form as
/// `CentralityState.allowableOutputArguments`, which these feed.
struct PostMergeStatus {
	/// Java `public final Set<RegisterArg> finallyAllowableOutputs = new HashSet<>();`
	pub finally_allowable_outputs: HashMap<RegisterArgKey, ArgId>,
	/// Java `public final Set<RegisterArg> candidateAllowableOutputs = new HashSet<>();`
	pub candidate_allowable_outputs: HashMap<RegisterArgKey, ArgId>,
	/// Java `public boolean finallyAllowsCentral;` (default `false`)
	pub finally_allows_central: bool,
	/// Java `public boolean candidateAllowsCentral;` (default `false`)
	pub candidate_allows_central: bool,
	/// Java `public boolean perfectMatch = true;`
	pub perfect_match: bool,
}

impl PostMergeStatus {
	/// Java implicit default constructor with field initializers.
	fn new() -> PostMergeStatus {
		PostMergeStatus {
			finally_allowable_outputs: HashMap::new(),
			candidate_allowable_outputs: HashMap::new(),
			finally_allows_central: false,
			candidate_allows_central: false,
			perfect_match: true,
		}
	}
}

/// Java `public final class MergePathActivePathTraverserHandler`. A zero-size marker for the
/// subclass; the comparator state lives in the base's kind payload.
pub struct MergePathActivePathTraverserHandler;

impl MergePathActivePathTraverserHandler {
	/// Java `public MergePathActivePathTraverserHandler(TraverserActivePathState comparatorState) { super(comparatorState); }`
	pub fn new(comparator_state: Shared<TraverserActivePathState>) -> AbstractActivePathTraverserHandler {
		AbstractActivePathTraverserHandler::new_kind(
			AbstractActivePathTraverserHandlerKind::MergePathActivePathTraverserHandler(comparator_state),
		)
	}

	/// Java `@Override protected List<TraverserActivePathState> handle()`.
	pub(crate) fn handle(
		cx: &mut Ctx<'_>,
		this: &AbstractActivePathTraverserHandler,
	) -> JResult<JList<Shared<TraverserActivePathState>>> {
		let comparator: Shared<TraverserActivePathState> = this.get_comparator().get_ref().duplicate(cx);
		let common_state = comparator.get().get_global_common_state();
		let finally_state: Shared<TraverserState> = comparator.get().get_finally_state();
		if !matches!(
			finally_state.get().kind,
			TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState(..)
		) {
			panic!("ClassCastException: finallyState is not an IdentifiedScopeWithTerminatorTraverserState");
		}
		let candidate_state: Shared<TraverserState> = comparator.get().get_candidate_state();
		if !matches!(
			candidate_state.get().kind,
			TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState(..)
		) {
			panic!("ClassCastException: candidateState is not an IdentifiedScopeWithTerminatorTraverserState");
		}

		let finally_terminus = IdentifiedScopeWithTerminatorTraverserState::get_terminus(&finally_state.get());
		let candidate_terminus = IdentifiedScopeWithTerminatorTraverserState::get_terminus(&candidate_state.get());

		let abort_function: StateAbortCondition = get_state_abort_on_terminus_function(&finally_state, &candidate_state);

		// JAVA: getAllPermutationsOfCollection(candidateState.getRoots()) temporarily removes and
		// re-appends elements of the live roots list; every element is re-added in order, so the list
		// is restored when the call returns and nothing reads it meanwhile. A copy is passed.
		let mut candidate_roots: Vec<BlockId> =
			IdentifiedScopeWithTerminatorTraverserState::get_roots(&candidate_state.get()).to_vec();
		let all_permutations_paths: JList<Vec<BlockId>> = get_all_permutations_of_collection(cx, &mut candidate_roots);
		let mut paths: Option<JList<Shared<TraverserActivePathState>>> = None;
		let mut post_merge: Option<PostMergeStatus> = None;
		for candidate_roots_permutation in all_permutations_paths.iter() {
			let mut traversal_paths: JList<Shared<TraverserActivePathState>> = JList::new();
			let mut i: usize = 0;
			while i < IdentifiedScopeWithTerminatorTraverserState::get_roots(&finally_state.get()).len() {
				let finally_root = IdentifiedScopeWithTerminatorTraverserState::get_roots(&finally_state.get())[i];
				let candidate_root = candidate_roots_permutation[i];

				let finally_centrality = finally_state.get().get_centrality_state().get_ref().duplicate();
				let candidate_centrality = candidate_state.get().get_centrality_state().get_ref().duplicate();

				let finally_block_info = TraverserBlockInfo::new_block_node(finally_root);
				let candidate_block_info = TraverserBlockInfo::new_block_node(candidate_root);

				let finally_state_factory = new_block_traverser_state::get_factory(Shared::new(finally_centrality), finally_block_info);
				let candidate_state_factory =
					new_block_traverser_state::get_factory(Shared::new(candidate_centrality), candidate_block_info);

				let new_state = traverser_active_path_state::produce_from_factories(
					&comparator,
					&*finally_state_factory,
					&*candidate_state_factory,
				);
				traversal_paths.add(new_state);
				i += 1;
			}

			let mut current_paths: JList<Shared<TraverserActivePathState>> = JList::new();
			let mut error_occurred = false;
			for path_state in traversal_paths.iter() {
				let branch_controller = TraverserController::new_function(Some(abort_function.clone()));
				let out: JList<Shared<TraverserActivePathState>>;
				match java_try(|| branch_controller.process(cx, path_state.clone())) {
					Ok(v) => out = v,
					Err(e) if e.is_instance_of(&TRAVERSER_EXCEPTION) => {
						error_occurred = true;
						break;
					}
					Err(e) => return e.rethrow(),
				}
				current_paths.add_all(out.into_iter());
			}

			if error_occurred {
				// If an error occurred, this path was not successful.
				continue;
			}

			// If the finally terminus and candidate terminus have been cached at this stage, it means that a
			// path that we searched evaluated the two termini. At this point, we can ignore a non-perfect
			// match if the path could continue from the point of the termini.
			// JAVA: searchedStates.containsKey(new Pair<>(finallyTerminus, candidateTerminus)) runs
			// Pair.hashCode() = first.hashCode() + 31 * second.hashCode(), so a null terminus throws NPE.
			let has_terminus_been_evaluated_in_paths = common_state.get().has_blocks_been_cached(
				cx,
				finally_terminus.expect("NPE: Pair.hashCode: finallyTerminus.hashCode()"),
				candidate_terminus.expect("NPE: Pair.hashCode: candidateTerminus.hashCode()"),
			);
			let current_post_merge = get_scope_split_post_merge_status(&current_paths);
			if !current_post_merge.perfect_match && !has_terminus_been_evaluated_in_paths {
				// No match
				continue;
			}
			paths = Some(current_paths);
			post_merge = Some(current_post_merge);
			break;
		}
		let (paths, post_merge) = match (paths, post_merge) {
			(Some(paths), Some(post_merge)) => (paths, post_merge),
			_ => {
				let non_matching_state = create_non_matching_terminator(&comparator);
				return Ok(JList::unmodifiable(vec![non_matching_state]));
			}
		};
		let mut new_finally_centrality_state: CentralityState = finally_state.get().get_centrality_state().get_ref().duplicate();
		new_finally_centrality_state.set_allows_central(post_merge.finally_allows_central);
		new_finally_centrality_state.add_allowable_outputs_collection(&post_merge.finally_allowable_outputs);
		let mut new_candidate_centrality_state: CentralityState = candidate_state.get().get_centrality_state().get_ref().duplicate();
		new_candidate_centrality_state.set_allows_central(post_merge.candidate_allows_central);
		new_candidate_centrality_state.add_allowable_outputs_collection(&post_merge.candidate_allowable_outputs);

		// JAVA: new TraverserBlockInfo(finallyState.getTerminus()) only stores the (possibly null) terminus.
		let finally_terminus_block_info = TraverserBlockInfo::new_nullable_block_node(
			IdentifiedScopeWithTerminatorTraverserState::get_terminus(&finally_state.get()),
		);
		let candidate_terminus_block_info = TraverserBlockInfo::new_nullable_block_node(
			IdentifiedScopeWithTerminatorTraverserState::get_terminus(&candidate_state.get()),
		);

		let finally_state_factory =
			new_block_traverser_state::get_factory(Shared::new(new_finally_centrality_state), finally_terminus_block_info);
		let candidate_state_factory =
			new_block_traverser_state::get_factory(Shared::new(new_candidate_centrality_state), candidate_terminus_block_info);

		let next_state =
			traverser_active_path_state::produce_from_factories(&comparator, &*finally_state_factory, &*candidate_state_factory);
		// `next_state` is freshly produced and not among `paths`, so its shared guard does not
		// overlap the guards merge_with takes on `paths`.
		next_state.get_ref().merge_with(cx, &paths);
		Ok(JList::unmodifiable(vec![next_state]))
	}
}

/// Java `public static List<BlockNode[]> getAllPermutationsOfCollection(Collection<BlockNode> elements)`.
pub fn get_all_permutations_of_collection(cx: &Ctx<'_>, elements: &mut Vec<BlockId>) -> JList<Vec<BlockId>> {
	let mut permutation_stack: Vec<BlockId> = Vec::new();
	let mut permutations_list: JList<Vec<BlockId>> = JList::new();
	let size = elements.len() as i32;
	permutations(cx, &mut permutations_list, elements, &mut permutation_stack, size);
	permutations_list
}

/// Java `public static void permutations(List<BlockNode[]> permutations, Collection<BlockNode> elements,
/// Stack<BlockNode> permutationStack, int size)`.
pub fn permutations(
	cx: &Ctx<'_>,
	permutations_list: &mut JList<Vec<BlockId>>,
	elements: &mut Vec<BlockId>,
	permutation_stack: &mut Vec<BlockId>,
	size: i32,
) {
	if permutation_stack.len() as i32 == size {
		permutations_list.add(permutation_stack.clone());
	}
	let available_items: Vec<BlockId> = elements.clone();
	for &i in available_items.iter() {
		permutation_stack.push(i);
		// JAVA: elements.remove(i) — Collection.remove(Object): first element equal by BlockNode.equals.
		if let Some(pos) = elements.iter().position(|&e| BlockNode::java_equals(cx, i, e)) {
			elements.remove(pos);
		}
		permutations(cx, permutations_list, elements, permutation_stack, size);
		// JAVA: elements.add(permutationStack.pop()) — Stack.pop() on an empty stack throws
		// EmptyStackException; it cannot be empty here (an element was pushed above).
		let popped = permutation_stack.pop().expect("EmptyStackException");
		elements.push(popped);
	}
}
