// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/state/TraverserState.java

//! Java `public abstract class TraverserState` (TYPES.tsv: scope `value`, equality `identity`,
//! implementors AwaitingInsnCompareTraverserState, IdentifiedScopeWithTerminatorTraverserState,
//! NewBlockTraverserState, NoBlockTraverserState, RecoveredFromCacheTraverserState,
//! TerminalTraverserState, UnknownAdvanceStrategyTraverserState).
//!
//! One struct with base fields + `kind: TraverserStateKind` (PORTING.md resolved questions 2/5).
//! The subclass files hold the subclass constructors and override bodies as associated functions
//! taking the base; the abstract methods here match on the kind and delegate.
//!
//! Identity: Java compares states with `==` (`TraverserActivePathState.getGlobalStateFor`) and
//! handlers keep the state object itself (`new BaseBlockTraverserHandler(this)`), and the
//! comparator state is an aliased identity object forming a cycle with its state refs; so both are
//! held as `Shared<..>` handles (PORTING.md: "Java `==` on a non-arena object → `Shared::ptr_eq`").
//! Methods needing the identity of `this` take `this: &Shared<TraverserState>`.

use crate::core::dex::visitors::finaly::centrality_state::CentralityState;
use crate::core::dex::visitors::finaly::traverser::global_traverser_source_state::GlobalTraverserSourceState;
use crate::core::dex::visitors::finaly::traverser::handlers::abstract_block_traverser_handler::AbstractBlockTraverserHandler;
use crate::core::dex::visitors::finaly::traverser::state::awaiting_insn_compare_traverser_state::AwaitingInsnCompareTraverserState;
use crate::core::dex::visitors::finaly::traverser::state::identified_scope_with_terminator_traverser_state::IdentifiedScopeWithTerminatorTraverserState;
use crate::core::dex::visitors::finaly::traverser::state::new_block_traverser_state::NewBlockTraverserState;
use crate::core::dex::visitors::finaly::traverser::state::no_block_traverser_state::NoBlockTraverserState;
use crate::core::dex::visitors::finaly::traverser::state::recovered_from_cache_traverser_state::RecoveredFromCacheTraverserState;
use crate::core::dex::visitors::finaly::traverser::state::terminal_traverser_state::TerminalTraverserState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_block_info::TraverserBlockInfo;
use crate::core::dex::visitors::finaly::traverser::state::unknown_advance_strategy_traverser_state::UnknownAdvanceStrategyTraverserState;
use crate::ir::context::Ctx;
use crate::ir::Shared;
use crate::java::exceptions::{ILLEGAL_ARGUMENT_EXCEPTION, UNSUPPORTED_OPERATION_EXCEPTION};
use crate::java::util::JavaEnum;
use crate::java::{JStr, JStrBuilder};

/// Java `public enum ComparisonState` (nested in `TraverserState`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ComparisonState {
	NotReady,
	AwaitingOptionalPredecessorMerge,
	ReadyToCompare,
}

impl JavaEnum for ComparisonState {
	const VALUES: &'static [Self] = &[
		ComparisonState::NotReady,
		ComparisonState::AwaitingOptionalPredecessorMerge,
		ComparisonState::ReadyToCompare,
	];

	fn ordinal(self) -> usize {
		match self {
			ComparisonState::NotReady => 0,
			ComparisonState::AwaitingOptionalPredecessorMerge => 1,
			ComparisonState::ReadyToCompare => 2,
		}
	}
}

impl ComparisonState {
	/// Java `name()`.
	pub fn name(self) -> &'static str {
		match self {
			ComparisonState::NotReady => "NOT_READY",
			ComparisonState::AwaitingOptionalPredecessorMerge => "AWAITING_OPTIONAL_PREDECESSOR_MERGE",
			ComparisonState::ReadyToCompare => "READY_TO_COMPARE",
		}
	}

	/// Java `Enum.toString()` (= `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

/// Subclass data of `TraverserState`; variants are the subclass simple names, each holding the
/// subclass's own fields (struct defined in the subclass file).
pub enum TraverserStateKind {
	AwaitingInsnCompareTraverserState(AwaitingInsnCompareTraverserState),
	IdentifiedScopeWithTerminatorTraverserState(IdentifiedScopeWithTerminatorTraverserState),
	NewBlockTraverserState(NewBlockTraverserState),
	NoBlockTraverserState(NoBlockTraverserState),
	RecoveredFromCacheTraverserState(RecoveredFromCacheTraverserState),
	TerminalTraverserState(TerminalTraverserState),
	UnknownAdvanceStrategyTraverserState(UnknownAdvanceStrategyTraverserState),
}

impl TraverserStateKind {
	/// Java `getClass().getSimpleName()` of the runtime class.
	pub fn simple_name(&self) -> &'static str {
		match self {
			TraverserStateKind::AwaitingInsnCompareTraverserState(_) => "AwaitingInsnCompareTraverserState",
			TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState(_) => {
				"IdentifiedScopeWithTerminatorTraverserState"
			}
			TraverserStateKind::NewBlockTraverserState(_) => "NewBlockTraverserState",
			TraverserStateKind::NoBlockTraverserState(_) => "NoBlockTraverserState",
			TraverserStateKind::RecoveredFromCacheTraverserState(_) => "RecoveredFromCacheTraverserState",
			TraverserStateKind::TerminalTraverserState(_) => "TerminalTraverserState",
			TraverserStateKind::UnknownAdvanceStrategyTraverserState(_) => "UnknownAdvanceStrategyTraverserState",
		}
	}

	/// Java `getClass().getName()` of the runtime class.
	pub fn class_name(&self) -> &'static str {
		match self {
			TraverserStateKind::AwaitingInsnCompareTraverserState(_) => {
				"jadx.core.dex.visitors.finaly.traverser.state.AwaitingInsnCompareTraverserState"
			}
			TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState(_) => {
				"jadx.core.dex.visitors.finaly.traverser.state.IdentifiedScopeWithTerminatorTraverserState"
			}
			TraverserStateKind::NewBlockTraverserState(_) => {
				"jadx.core.dex.visitors.finaly.traverser.state.NewBlockTraverserState"
			}
			TraverserStateKind::NoBlockTraverserState(_) => {
				"jadx.core.dex.visitors.finaly.traverser.state.NoBlockTraverserState"
			}
			TraverserStateKind::RecoveredFromCacheTraverserState(_) => {
				"jadx.core.dex.visitors.finaly.traverser.state.RecoveredFromCacheTraverserState"
			}
			TraverserStateKind::TerminalTraverserState(_) => {
				"jadx.core.dex.visitors.finaly.traverser.state.TerminalTraverserState"
			}
			TraverserStateKind::UnknownAdvanceStrategyTraverserState(_) => {
				"jadx.core.dex.visitors.finaly.traverser.state.UnknownAdvanceStrategyTraverserState"
			}
		}
	}
}

/// Java `public abstract class TraverserState`.
pub struct TraverserState {
	/// Java `private final TraverserActivePathState comparatorState;`
	comparator_state: Shared<TraverserActivePathState>,
	pub(crate) kind: TraverserStateKind,
}

impl TraverserState {
	/// Java `public TraverserState(TraverserActivePathState comparatorState)` (`super(..)` for
	/// subclass constructors).
	pub(crate) fn new_kind(
		kind: TraverserStateKind,
		comparator_state: Shared<TraverserActivePathState>,
	) -> TraverserState {
		TraverserState { comparator_state, kind }
	}

	/// Java `public abstract @Nullable AbstractBlockTraverserHandler getNextHandler();`
	pub fn get_next_handler(this: &Shared<TraverserState>) -> Option<AbstractBlockTraverserHandler> {
		// The guard is dropped at the end of this statement, before the override runs.
		let handler_fn: fn(&Shared<TraverserState>) -> Option<AbstractBlockTraverserHandler> = match &this.get().kind {
			TraverserStateKind::AwaitingInsnCompareTraverserState(_) => {
				AwaitingInsnCompareTraverserState::get_next_handler
			}
			TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState(_) => {
				IdentifiedScopeWithTerminatorTraverserState::get_next_handler
			}
			TraverserStateKind::NewBlockTraverserState(_) => NewBlockTraverserState::get_next_handler,
			TraverserStateKind::NoBlockTraverserState(_) => NoBlockTraverserState::get_next_handler,
			TraverserStateKind::RecoveredFromCacheTraverserState(_) => {
				RecoveredFromCacheTraverserState::get_next_handler
			}
			TraverserStateKind::TerminalTraverserState(_) => TerminalTraverserState::get_next_handler,
			TraverserStateKind::UnknownAdvanceStrategyTraverserState(_) => {
				UnknownAdvanceStrategyTraverserState::get_next_handler
			}
		};
		handler_fn(this)
	}

	/// Java `public abstract ComparisonState getCompareState();`
	pub fn get_compare_state(&self) -> ComparisonState {
		match &self.kind {
			TraverserStateKind::AwaitingInsnCompareTraverserState(_) => {
				AwaitingInsnCompareTraverserState::get_compare_state(self)
			}
			TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState(_) => {
				IdentifiedScopeWithTerminatorTraverserState::get_compare_state(self)
			}
			TraverserStateKind::NewBlockTraverserState(_) => NewBlockTraverserState::get_compare_state(self),
			TraverserStateKind::NoBlockTraverserState(_) => NoBlockTraverserState::get_compare_state(self),
			TraverserStateKind::RecoveredFromCacheTraverserState(_) => {
				RecoveredFromCacheTraverserState::get_compare_state(self)
			}
			TraverserStateKind::TerminalTraverserState(_) => TerminalTraverserState::get_compare_state(self),
			TraverserStateKind::UnknownAdvanceStrategyTraverserState(_) => {
				UnknownAdvanceStrategyTraverserState::get_compare_state(self)
			}
		}
	}

	/// Java `public abstract boolean isTerminal();`
	pub fn is_terminal(&self) -> bool {
		match &self.kind {
			TraverserStateKind::AwaitingInsnCompareTraverserState(_) => {
				AwaitingInsnCompareTraverserState::is_terminal(self)
			}
			TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState(_) => {
				IdentifiedScopeWithTerminatorTraverserState::is_terminal(self)
			}
			TraverserStateKind::NewBlockTraverserState(_) => NewBlockTraverserState::is_terminal(self),
			TraverserStateKind::NoBlockTraverserState(_) => NoBlockTraverserState::is_terminal(self),
			TraverserStateKind::RecoveredFromCacheTraverserState(_) => {
				RecoveredFromCacheTraverserState::is_terminal(self)
			}
			TraverserStateKind::TerminalTraverserState(_) => TerminalTraverserState::is_terminal(self),
			TraverserStateKind::UnknownAdvanceStrategyTraverserState(_) => {
				UnknownAdvanceStrategyTraverserState::is_terminal(self)
			}
		}
	}

	/// Java `protected abstract @Nullable CentralityState getUnderlyingCentralityState();`
	pub(crate) fn get_underlying_centrality_state(&self) -> Option<&CentralityState> {
		match &self.kind {
			TraverserStateKind::AwaitingInsnCompareTraverserState(_) => {
				AwaitingInsnCompareTraverserState::get_underlying_centrality_state(self)
			}
			TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState(_) => {
				IdentifiedScopeWithTerminatorTraverserState::get_underlying_centrality_state(self)
			}
			TraverserStateKind::NewBlockTraverserState(_) => {
				NewBlockTraverserState::get_underlying_centrality_state(self)
			}
			TraverserStateKind::NoBlockTraverserState(_) => {
				NoBlockTraverserState::get_underlying_centrality_state(self)
			}
			TraverserStateKind::RecoveredFromCacheTraverserState(_) => {
				RecoveredFromCacheTraverserState::get_underlying_centrality_state(self)
			}
			TraverserStateKind::TerminalTraverserState(_) => {
				TerminalTraverserState::get_underlying_centrality_state(self)
			}
			TraverserStateKind::UnknownAdvanceStrategyTraverserState(_) => {
				UnknownAdvanceStrategyTraverserState::get_underlying_centrality_state(self)
			}
		}
	}

	/// `_mut` twin of `getUnderlyingCentralityState` (callers mutate the returned object).
	pub(crate) fn get_underlying_centrality_state_mut(&mut self) -> Option<&mut CentralityState> {
		match &self.kind {
			TraverserStateKind::AwaitingInsnCompareTraverserState(_) => {
				AwaitingInsnCompareTraverserState::get_underlying_centrality_state_mut(self)
			}
			TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState(_) => {
				IdentifiedScopeWithTerminatorTraverserState::get_underlying_centrality_state_mut(self)
			}
			TraverserStateKind::NewBlockTraverserState(_) => {
				NewBlockTraverserState::get_underlying_centrality_state_mut(self)
			}
			TraverserStateKind::NoBlockTraverserState(_) => {
				NoBlockTraverserState::get_underlying_centrality_state_mut(self)
			}
			TraverserStateKind::RecoveredFromCacheTraverserState(_) => {
				RecoveredFromCacheTraverserState::get_underlying_centrality_state_mut(self)
			}
			TraverserStateKind::TerminalTraverserState(_) => {
				TerminalTraverserState::get_underlying_centrality_state_mut(self)
			}
			TraverserStateKind::UnknownAdvanceStrategyTraverserState(_) => {
				UnknownAdvanceStrategyTraverserState::get_underlying_centrality_state_mut(self)
			}
		}
	}

	/// Java `protected abstract @Nullable TraverserBlockInfo getUnderlyingBlockInsnInfo();`
	pub(crate) fn get_underlying_block_insn_info(&self) -> Option<&TraverserBlockInfo> {
		match &self.kind {
			TraverserStateKind::AwaitingInsnCompareTraverserState(_) => {
				AwaitingInsnCompareTraverserState::get_underlying_block_insn_info(self)
			}
			TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState(_) => {
				IdentifiedScopeWithTerminatorTraverserState::get_underlying_block_insn_info(self)
			}
			TraverserStateKind::NewBlockTraverserState(_) => {
				NewBlockTraverserState::get_underlying_block_insn_info(self)
			}
			TraverserStateKind::NoBlockTraverserState(_) => {
				NoBlockTraverserState::get_underlying_block_insn_info(self)
			}
			TraverserStateKind::RecoveredFromCacheTraverserState(_) => {
				RecoveredFromCacheTraverserState::get_underlying_block_insn_info(self)
			}
			TraverserStateKind::TerminalTraverserState(_) => {
				TerminalTraverserState::get_underlying_block_insn_info(self)
			}
			TraverserStateKind::UnknownAdvanceStrategyTraverserState(_) => {
				UnknownAdvanceStrategyTraverserState::get_underlying_block_insn_info(self)
			}
		}
	}

	/// `_mut` twin of `getUnderlyingBlockInsnInfo` (callers mutate the returned object).
	pub(crate) fn get_underlying_block_insn_info_mut(&mut self) -> Option<&mut TraverserBlockInfo> {
		match &self.kind {
			TraverserStateKind::AwaitingInsnCompareTraverserState(_) => {
				AwaitingInsnCompareTraverserState::get_underlying_block_insn_info_mut(self)
			}
			TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState(_) => {
				IdentifiedScopeWithTerminatorTraverserState::get_underlying_block_insn_info_mut(self)
			}
			TraverserStateKind::NewBlockTraverserState(_) => {
				NewBlockTraverserState::get_underlying_block_insn_info_mut(self)
			}
			TraverserStateKind::NoBlockTraverserState(_) => {
				NoBlockTraverserState::get_underlying_block_insn_info_mut(self)
			}
			TraverserStateKind::RecoveredFromCacheTraverserState(_) => {
				RecoveredFromCacheTraverserState::get_underlying_block_insn_info_mut(self)
			}
			TraverserStateKind::TerminalTraverserState(_) => {
				TerminalTraverserState::get_underlying_block_insn_info_mut(self)
			}
			TraverserStateKind::UnknownAdvanceStrategyTraverserState(_) => {
				UnknownAdvanceStrategyTraverserState::get_underlying_block_insn_info_mut(self)
			}
		}
	}

	/// Java `protected abstract TraverserState duplicateInternalState(TraverserActivePathState comparatorState);`
	///
	/// Performs a deep clone of this Traverser state.
	pub(crate) fn duplicate_internal_state(
		&self,
		comparator_state: Shared<TraverserActivePathState>,
	) -> TraverserState {
		match &self.kind {
			TraverserStateKind::AwaitingInsnCompareTraverserState(_) => {
				AwaitingInsnCompareTraverserState::duplicate_internal_state(self, comparator_state)
			}
			TraverserStateKind::IdentifiedScopeWithTerminatorTraverserState(_) => {
				IdentifiedScopeWithTerminatorTraverserState::duplicate_internal_state(self, comparator_state)
			}
			TraverserStateKind::NewBlockTraverserState(_) => {
				NewBlockTraverserState::duplicate_internal_state(self, comparator_state)
			}
			TraverserStateKind::NoBlockTraverserState(_) => {
				NoBlockTraverserState::duplicate_internal_state(self, comparator_state)
			}
			TraverserStateKind::RecoveredFromCacheTraverserState(_) => {
				RecoveredFromCacheTraverserState::duplicate_internal_state(self, comparator_state)
			}
			TraverserStateKind::TerminalTraverserState(_) => {
				TerminalTraverserState::duplicate_internal_state(self, comparator_state)
			}
			TraverserStateKind::UnknownAdvanceStrategyTraverserState(_) => {
				UnknownAdvanceStrategyTraverserState::duplicate_internal_state(self, comparator_state)
			}
		}
	}

	/// Java `@Override public final String toString()` (OVERLOADS.tsv `to_string`; named
	/// `to_jstring` per PORTING.md's toString rule).
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		self.to_string_int(cx, 0)
	}

	/// Java `public final TraverserState duplicate(TraverserActivePathState comparatorState)`.
	pub fn duplicate(&self, comparator_state: Shared<TraverserActivePathState>) -> TraverserState {
		self.duplicate_internal_state(comparator_state)
	}

	/// Java `public final TraverserActivePathState getComparatorState()`.
	pub fn get_comparator_state(&self) -> Shared<TraverserActivePathState> {
		self.comparator_state.clone()
	}

	/// Java `public final String toString(int indentAmount)`.
	pub fn to_string_int(&self, cx: &Ctx<'_>, indent_amount: i32) -> JStr {
		let base_indent = repeat_space(indent_amount);
		let second_indent = repeat_space(indent_amount.wrapping_add(2));

		let mut sb = JStrBuilder::new();
		sb.append(&base_indent);
		sb.append_str(self.kind.simple_name());
		sb.append_char(' ' as u16);
		if self.is_terminal() {
			sb.append_str("TERMINAL ");
		}
		sb.append_str(" {");
		// JAVA: System.lineSeparator() — "\n" on the reference platform (Linux).
		sb.append_str("\n");

		sb.append(&second_indent);
		sb.append_str("centrality: ");
		let centrality_state = self.get_underlying_centrality_state();
		if centrality_state.is_none() {
			sb.append_str("none");
		} else {
			sb.append(&self.get_centrality_state().to_jstring(cx));
		}
		sb.append_str("\n");

		sb.append(&second_indent);
		sb.append(&self.get_compare_state().to_jstring());
		sb.append_str("\n");

		sb.append(&second_indent);
		let block_insn_info = self.get_block_insn_info();
		if let Some(block_insn_info) = block_insn_info {
			sb.append(&block_insn_info.to_string_string(cx, &second_indent));
		} else {
			sb.append_str("NO ACTIVE BLOCK");
		}
		sb.append_str("\n");

		sb.append(&base_indent);
		sb.append_str("}");
		sb.build()
	}

	/// Java `public final CentralityState getCentralityState()`.
	pub fn get_centrality_state(&self) -> &CentralityState {
		let underlying = self.get_underlying_centrality_state();
		match underlying {
			None => crate::jthrow!(
				UNSUPPORTED_OPERATION_EXCEPTION,
				"Centrality state is not supported for {}",
				self.kind.class_name()
			),
			Some(underlying) => underlying,
		}
	}

	/// `_mut` twin of `getCentralityState` (callers mutate the returned object).
	pub fn get_centrality_state_mut(&mut self) -> &mut CentralityState {
		let class_name = self.kind.class_name();
		let underlying = self.get_underlying_centrality_state_mut();
		match underlying {
			None => crate::jthrow!(
				UNSUPPORTED_OPERATION_EXCEPTION,
				"Centrality state is not supported for {}",
				class_name
			),
			Some(underlying) => underlying,
		}
	}

	/// Java `public final @Nullable TraverserBlockInfo getBlockInsnInfo()`.
	pub fn get_block_insn_info(&self) -> Option<&TraverserBlockInfo> {
		self.get_underlying_block_insn_info()
	}

	/// `_mut` twin of `getBlockInsnInfo` (callers mutate the returned object).
	pub fn get_block_insn_info_mut(&mut self) -> Option<&mut TraverserBlockInfo> {
		self.get_underlying_block_insn_info_mut()
	}

	/// Java `public final GlobalTraverserSourceState getGlobalState()`.
	///
	/// Takes the `Shared` handle: `getGlobalStateFor` compares `this` by identity.
	pub fn get_global_state(this: &Shared<TraverserState>) -> GlobalTraverserSourceState {
		let comparator_state = this.get().get_comparator_state();
		let global_state = comparator_state.get().get_global_state_for(this);
		global_state
	}
}

/// Java `" ".repeat(count)`: `IllegalArgumentException("count is negative: " + count)` for
/// a negative count.
fn repeat_space(count: i32) -> JStr {
	if count < 0 {
		crate::jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "count is negative: {}", count);
	}
	JStr::from(" ".repeat(count as usize).as_str())
}
