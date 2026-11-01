// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/state/NewBlockTraverserState.java

//! `public final class NewBlockTraverserState extends TraverserState`: a subclass of the
//! `TraverserState` base (PORTING.md rule 2/5). The subclass data is `NewBlockTraverserState`
//! (the variant payload of `TraverserStateKind::NewBlockTraverserState`); the subclass constructor
//! `NewBlockTraverserState::new(..)` returns the base `TraverserState`. The overrides are associated
//! functions the base file dispatches to. `NewBlockStateFactory` is the nested
//! `TraverserStateFactory` subclass (trait form, see `traverser_state_factory.rs`).

use crate::core::dex::visitors::finaly::centrality_state::CentralityState;
use crate::core::dex::visitors::finaly::traverser::factory::traverser_state_factory::TraverserStateFactory;
use crate::core::dex::visitors::finaly::traverser::handlers::abstract_block_traverser_handler::{
	AbstractBlockTraverserHandler, AbstractBlockTraverserHandlerKind,
};
use crate::core::dex::visitors::finaly::traverser::handlers::base_block_traverser_handler::BaseBlockTraverserHandler;
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_block_info::TraverserBlockInfo;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::{
	ComparisonState, TraverserState, TraverserStateKind,
};
use crate::ir::Shared;

/// Java `public static TraverserStateFactory<NewBlockTraverserState> getFactory(CentralityState, TraverserBlockInfo)`.
pub fn get_factory(
	centrality_state: Shared<CentralityState>,
	block_insn_info: TraverserBlockInfo,
) -> Box<dyn TraverserStateFactory<State = TraverserState>> {
	Box::new(NewBlockStateFactory::new(centrality_state, block_insn_info))
}

/// Java `private static class NewBlockStateFactory extends TraverserStateFactory<NewBlockTraverserState>`.
/// `T` is `TraverserState` (every state is one Rust type); trait form, see `traverser_state_factory.rs`.
pub(crate) struct NewBlockStateFactory {
	/// Java `private final CentralityState centralityState;` (TYPES.tsv: `Shared<CentralityState>`,
	/// aliased across the states this factory generates).
	centrality_state: Shared<CentralityState>,
	/// Java `private final TraverserBlockInfo blockInsnInfo;`
	block_insn_info: TraverserBlockInfo,
}

impl NewBlockStateFactory {
	/// Java `public NewBlockStateFactory(CentralityState, TraverserBlockInfo)`.
	pub(crate) fn new(
		centrality_state: Shared<CentralityState>,
		block_insn_info: TraverserBlockInfo,
	) -> NewBlockStateFactory {
		NewBlockStateFactory {
			centrality_state,
			block_insn_info,
		}
	}
}

impl TraverserStateFactory for NewBlockStateFactory {
	type State = TraverserState;

	/// Java `public NewBlockTraverserState generateInternalState(TraverserActivePathState state)` (override).
	// JAVA: the TraverserActivePathState reference is stored as the new state's comparatorState
	// (base field is Shared<TraverserActivePathState>).
	// JAVA: Java hands the same CentralityState object to every state this factory generates; the
	// Shared handle is cloned, so all of them alias it (TYPES.tsv: CentralityState is Shared).
	// JAVA-ALIAS: TraverserBlockInfo is a value type per OWNERSHIP.tsv, so each generated state gets a
	// clone of it. Known gap: aliasing between the factory's TraverserBlockInfo and the state is lost.
	fn generate_internal_state(&self, state: Shared<TraverserActivePathState>) -> TraverserState {
		// JAVA: return new NewBlockTraverserState(state, centralityState, blockInsnInfo);
		NewBlockTraverserState::new(state, self.centrality_state.clone(), self.block_insn_info.clone())
	}
}

/// Java `public final class NewBlockTraverserState extends TraverserState`: subclass data.
/// `centralityState` (`final`, `@Nullable` getter; `Shared` per TYPES.tsv) and `blockInsnInfo`
/// (`@Nullable`) per OWNERSHIP.tsv.
pub struct NewBlockTraverserState {
	pub(crate) centrality_state: Option<Shared<CentralityState>>,
	pub(crate) block_insn_info: Option<TraverserBlockInfo>,
}

impl NewBlockTraverserState {
	/// Java `public NewBlockTraverserState(TraverserActivePathState state, CentralityState, TraverserBlockInfo)`:
	/// `super(state)`.
	pub fn new(
		state: Shared<TraverserActivePathState>,
		centrality_state: Shared<CentralityState>,
		block_insn_info: TraverserBlockInfo,
	) -> TraverserState {
		TraverserState::new_kind(
			TraverserStateKind::NewBlockTraverserState(NewBlockTraverserState {
				centrality_state: Some(centrality_state),
				block_insn_info: Some(block_insn_info),
			}),
			state,
		)
	}

	/// Subclass data of a `TraverserState` whose kind is `NewBlockTraverserState`.
	fn data(this: &TraverserState) -> &NewBlockTraverserState {
		let TraverserStateKind::NewBlockTraverserState(data) = &this.kind else {
			unreachable!("NewBlockTraverserState override called on another kind");
		};
		data
	}

	/// Mutable twin of `data`.
	fn data_mut(this: &mut TraverserState) -> &mut NewBlockTraverserState {
		let TraverserStateKind::NewBlockTraverserState(data) = &mut this.kind else {
			unreachable!("NewBlockTraverserState override called on another kind");
		};
		data
	}

	/// Java `public ComparisonState getCompareState()` (override).
	pub(crate) fn get_compare_state(_this: &TraverserState) -> ComparisonState {
		ComparisonState::NotReady
	}

	/// Java `public boolean isTerminal()` (override).
	pub(crate) fn is_terminal(_this: &TraverserState) -> bool {
		false
	}

	/// Java `public @Nullable AbstractBlockPathTraverserHandler getNextHandler()` (override).
	/// Takes the state's shared handle: the handler must hold this same state object (Java `this`),
	/// because `TraverserActivePathState` finds states by `==`.
	pub(crate) fn get_next_handler(this: &Shared<TraverserState>) -> Option<AbstractBlockTraverserHandler> {
		// We have no data on this block, so we'll give it the base block handler to gain
		// information about it to gather more state information regarding the block.
		// JAVA: return new BaseBlockTraverserHandler(this); -- the same state object is shared.
		let handler = BaseBlockTraverserHandler::new_traverser_state(this.clone());
		// AbstractBlockPathTraverserHandler extends AbstractBlockTraverserHandler: upcast via the kind.
		Some(AbstractBlockTraverserHandler::new_kind(
			AbstractBlockTraverserHandlerKind::AbstractBlockPathTraverserHandler(handler.kind),
		))
	}

	/// Java `protected @Nullable CentralityState getUnderlyingCentralityState()` (override).
	/// Returns a clone of the `Shared` handle (PORTING.md rule g): the same object as the field.
	pub(crate) fn get_underlying_centrality_state(this: &TraverserState) -> Option<Shared<CentralityState>> {
		Self::data(this).centrality_state.clone()
	}

	/// Java `protected @Nullable TraverserBlockInfo getUnderlyingBlockInsnInfo()` (override).
	pub(crate) fn get_underlying_block_insn_info(this: &TraverserState) -> Option<&TraverserBlockInfo> {
		Self::data(this).block_insn_info.as_ref()
	}

	/// `_mut` twin of `getUnderlyingBlockInsnInfo()`: callers mutate the returned info.
	pub(crate) fn get_underlying_block_insn_info_mut(this: &mut TraverserState) -> Option<&mut TraverserBlockInfo> {
		Self::data_mut(this).block_insn_info.as_mut()
	}

	/// Java `protected TraverserState duplicateInternalState(TraverserActivePathState comparatorState)` (override).
	pub(crate) fn duplicate_internal_state(
		this: &TraverserState,
		comparator_state: Shared<TraverserActivePathState>,
	) -> TraverserState {
		let data = Self::data(this);
		// JAVA: a null field would throw NullPointerException; expect() stands in for it.
		let d_centrality_state = data
			.centrality_state
			.as_ref()
			.expect("NullPointerException: NewBlockTraverserState.centralityState")
			.get_ref()
			.duplicate();
		let d_block_insn_info = data
			.block_insn_info
			.as_ref()
			.expect("NullPointerException: NewBlockTraverserState.blockInsnInfo")
			.duplicate();
		NewBlockTraverserState::new(comparator_state, Shared::new(d_centrality_state), d_block_insn_info)
	}
}
