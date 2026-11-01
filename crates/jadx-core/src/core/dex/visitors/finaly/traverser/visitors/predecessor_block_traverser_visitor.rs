// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/visitors/PredecessorBlockTraverserVisitor.java

use crate::core::dex::visitors::finaly::traverser::state::new_block_traverser_state::NewBlockTraverserState;
use crate::core::dex::visitors::finaly::traverser::state::terminal_traverser_state::{TerminalTraverserState, TerminationReason};
use crate::core::dex::visitors::finaly::traverser::state::traverser_block_info::TraverserBlockInfo;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::TraverserState;
use crate::core::dex::visitors::finaly::traverser::state::unknown_advance_strategy_traverser_state::UnknownAdvanceStrategyTraverserState;
use crate::core::dex::visitors::finaly::traverser::visitors::abstract_block_traverser_visitor::{
	AbstractBlockTraverserVisitor, AbstractBlockTraverserVisitorKind,
};
use crate::core::utils::list_utils;
use crate::ir::context::Ctx;
use crate::ir::ids::BlockId;

/// Java `public final class PredecessorBlockTraverserVisitor extends AbstractBlockTraverserVisitor`.
///
/// Subclass of `AbstractBlockTraverserVisitor` (PORTING.md rule 5). It has no instance fields of its
/// own, so its kind variant `AbstractBlockTraverserVisitorKind::PredecessorBlockTraverserVisitor` is a
/// unit variant. This file holds the subclass constructor (`new`, returning the base) and the body of
/// the `visit` override as an associated function taking the base object. The marker struct only
/// carries those associated functions; it is never instantiated.
pub struct PredecessorBlockTraverserVisitor;

impl PredecessorBlockTraverserVisitor {
	/// Java `public PredecessorBlockTraverserVisitor(TraverserState state)`: `super(state)`.
	pub fn new(state: TraverserState) -> AbstractBlockTraverserVisitor {
		AbstractBlockTraverserVisitor::new_kind(AbstractBlockTraverserVisitorKind::PredecessorBlockTraverserVisitor, state)
	}

	/// Java `@Override public TraverserState visit(BlockNode block)`.
	///
	/// `block` is a body-scope `BlockNode`, so the method takes `cx` (read-only here).
	pub(crate) fn visit(cx: &Ctx<'_>, this: &AbstractBlockTraverserVisitor, block: BlockId) -> TraverserState {
		let current_state = this.get_state();
		let centrality_state = current_state.get_centrality_state().clone();
		let global_state = current_state.get_global_state();

		let predecessors = &cx.body().blocks[block].predecessors;
		let contained_predecessors = list_utils::filter(predecessors, |b: &BlockId| global_state.is_block_contained(*b));
		let predecessors_count = contained_predecessors.len() as i32;
		match predecessors_count {
			0 => TerminalTraverserState::new(this.get_comparator().clone(), TerminationReason::END_OF_PATH),
			1 => {
				let next_block = contained_predecessors[0];
				let block_info = TraverserBlockInfo::new_block_node(next_block);
				NewBlockTraverserState::new(this.get_comparator().clone(), centrality_state, block_info)
			}
			_ => UnknownAdvanceStrategyTraverserState::new(
				this.get_comparator().clone(),
				centrality_state,
				contained_predecessors,
			),
		}
	}
}
