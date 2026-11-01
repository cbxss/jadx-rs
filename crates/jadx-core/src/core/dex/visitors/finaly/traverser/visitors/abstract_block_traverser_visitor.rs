// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/visitors/AbstractBlockTraverserVisitor.java

//! Java `public abstract class AbstractBlockTraverserVisitor` with the abstract method
//! `visit(BlockNode)`, the field `state` and the accessors `getState()` / `getComparator()`.
//!
//! Per PORTING.md resolved question 5 the base is one struct carrying `kind:
//! AbstractBlockTraverserVisitorKind`, whose variants are the direct subclasses. The base is
//! abstract, so there is no `AbstractBlockTraverserVisitor` variant. All three direct subclasses
//! are `final` and declare no instance fields of their own, so their variants are unit variants.
//! Each subclass file holds its constructor (`Sub::new(state) -> AbstractBlockTraverserVisitor`)
//! and the body of its `visit` override as an associated function taking the base.
//!
//! `visit` takes `&self`: the Java overrides mutate only the `TraverserBlockInfo`/`CentralityState`
//! held by the state, and they return the state they produce, which is what the caller propagates.
//! `getState()` hands out an owned `TraverserState` (a handle clone of the stored state).

use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::TraverserState;
use crate::core::dex::visitors::finaly::traverser::visitors::implicit_insn_block_traverser_visitor::ImplicitInsnBlockTraverserVisitor;
use crate::core::dex::visitors::finaly::traverser::visitors::path_end_block_traverser_visitor::PathEndBlockTraverserVisitor;
use crate::core::dex::visitors::finaly::traverser::visitors::predecessor_block_traverser_visitor::PredecessorBlockTraverserVisitor;
use crate::ir::context::Ctx;
use crate::ir::ids::BlockId;

/// Java `public abstract class AbstractBlockTraverserVisitor`.
pub struct AbstractBlockTraverserVisitor {
	/// Java subclass identity (`instanceof` checks and subclass data are read through this kind).
	pub(crate) kind: AbstractBlockTraverserVisitorKind,
	/// Java `private final TraverserState state;`
	state: TraverserState,
}

/// Direct subclasses of `AbstractBlockTraverserVisitor` (`extends` in the Java hierarchy).
pub enum AbstractBlockTraverserVisitorKind {
	/// Java `ImplicitInsnBlockTraverserVisitor extends AbstractBlockTraverserVisitor` (final, no own fields).
	ImplicitInsnBlockTraverserVisitor,
	/// Java `PathEndBlockTraverserVisitor extends AbstractBlockTraverserVisitor` (final, no own fields).
	PathEndBlockTraverserVisitor,
	/// Java `PredecessorBlockTraverserVisitor extends AbstractBlockTraverserVisitor` (final, no own fields).
	PredecessorBlockTraverserVisitor,
}

impl AbstractBlockTraverserVisitor {
	/// Java `public AbstractBlockTraverserVisitor(TraverserState state)` run as the superclass
	/// constructor of a subclass (`super(state)`): the subclass constructor passes its kind here.
	pub(crate) fn new_kind(kind: AbstractBlockTraverserVisitorKind, state: TraverserState) -> AbstractBlockTraverserVisitor {
		AbstractBlockTraverserVisitor { kind, state }
	}

	/// Java `public abstract TraverserState visit(BlockNode block)`.
	/// The abstract method is dispatched on the subclass kind; each override body lives in the
	/// subclass file as an associated function taking the base. `block` is a body-scope `BlockNode`
	/// (`BlockId`), so `cx` is passed through; the overrides only read IR.
	pub fn visit(&self, cx: &Ctx<'_>, block: BlockId) -> TraverserState {
		match &self.kind {
			AbstractBlockTraverserVisitorKind::ImplicitInsnBlockTraverserVisitor => {
				ImplicitInsnBlockTraverserVisitor::visit(cx, self, block)
			}
			AbstractBlockTraverserVisitorKind::PathEndBlockTraverserVisitor => {
				PathEndBlockTraverserVisitor::visit(cx, self, block)
			}
			AbstractBlockTraverserVisitorKind::PredecessorBlockTraverserVisitor => {
				PredecessorBlockTraverserVisitor::visit(cx, self, block)
			}
		}
	}

	/// Java `public TraverserState getState() { return state; }`
	pub fn get_state(&self) -> TraverserState {
		self.state.clone()
	}

	/// Java `public TraverserActivePathState getComparator() { return state.getComparatorState(); }`
	pub fn get_comparator(&self) -> &TraverserActivePathState {
		self.state.get_comparator_state()
	}
}
