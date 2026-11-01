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
//! `TraverserState` and `TraverserActivePathState` are identity objects (TYPES.tsv) aliased
//! between the handler and the visitor, so `state` is a `Shared<TraverserState>` (the handlers pass
//! `getState()` as a `Shared`). `getState()` returns the same object (a handle clone), and
//! `visit` returns `Shared<TraverserState>`: `ImplicitInsnBlockTraverserVisitor` returns the very
//! state it was built with (Java `return getState();`), the other overrides return new states.

use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::TraverserState;
use crate::core::dex::visitors::finaly::traverser::visitors::implicit_insn_block_traverser_visitor::ImplicitInsnBlockTraverserVisitor;
use crate::core::dex::visitors::finaly::traverser::visitors::path_end_block_traverser_visitor::PathEndBlockTraverserVisitor;
use crate::core::dex::visitors::finaly::traverser::visitors::predecessor_block_traverser_visitor::PredecessorBlockTraverserVisitor;
use crate::ir::context::Ctx;
use crate::ir::ids::BlockId;
use crate::ir::Shared;

/// Java `public abstract class AbstractBlockTraverserVisitor`.
pub struct AbstractBlockTraverserVisitor {
	/// Java subclass identity (`instanceof` checks and subclass data are read through this kind).
	pub(crate) kind: AbstractBlockTraverserVisitorKind,
	/// Java `private final TraverserState state;`
	state: Shared<TraverserState>,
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
	pub(crate) fn new_kind(kind: AbstractBlockTraverserVisitorKind, state: Shared<TraverserState>) -> AbstractBlockTraverserVisitor {
		AbstractBlockTraverserVisitor { kind, state }
	}

	/// Java `public abstract TraverserState visit(BlockNode block)`.
	/// The abstract method is dispatched on the subclass kind; each override body lives in the
	/// subclass file as an associated function taking the base. `block` is a body-scope `BlockNode`
	/// (`BlockId`), so `cx` is passed through; the overrides only read IR.
	/// The Implicit override returns the visitor's own state object (identity kept); the PathEnd and
	/// Predecessor overrides build a fresh state, wrapped here as a new Java object.
	pub fn visit(&self, cx: &Ctx<'_>, block: BlockId) -> Shared<TraverserState> {
		match &self.kind {
			AbstractBlockTraverserVisitorKind::ImplicitInsnBlockTraverserVisitor => {
				ImplicitInsnBlockTraverserVisitor::visit(cx, self, block)
			}
			AbstractBlockTraverserVisitorKind::PathEndBlockTraverserVisitor => {
				Shared::new(PathEndBlockTraverserVisitor::visit(cx, self, block))
			}
			AbstractBlockTraverserVisitorKind::PredecessorBlockTraverserVisitor => {
				Shared::new(PredecessorBlockTraverserVisitor::visit(cx, self, block))
			}
		}
	}

	/// Java `public TraverserState getState() { return state; }`
	pub fn get_state(&self) -> Shared<TraverserState> {
		self.state.clone()
	}

	/// Java `public TraverserActivePathState getComparator() { return state.getComparatorState(); }`
	pub fn get_comparator(&self) -> Shared<TraverserActivePathState> {
		self.state.get_ref().get_comparator_state()
	}
}
