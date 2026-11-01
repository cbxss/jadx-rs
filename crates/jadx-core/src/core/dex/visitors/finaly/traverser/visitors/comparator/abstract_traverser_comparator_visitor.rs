// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/visitors/comparator/AbstractTraverserComparatorVisitor.java

//! Java `public abstract class AbstractTraverserComparatorVisitor` with one abstract method
//! `visit(TraverserActivePathState)`.
//!
//! Per PORTING.md resolved question 5 a base class with subclasses is one struct carrying
//! `kind: AbstractTraverserComparatorVisitorKind`, whose variants are the direct subclasses. The
//! base is abstract, so there is no `AbstractTraverserComparatorVisitor` variant. The only direct
//! subclass is `InstructionBlockComparatorTraverserVisitor` (final). Its file holds the subclass
//! constructor (`InstructionBlockComparatorTraverserVisitor::new() -> AbstractTraverserComparatorVisitor`)
//! and the body of its `visit` override as an associated function taking the base.

use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::dex::visitors::finaly::traverser::visitors::comparator::instruction_block_comparator_traverser_visitor::{
	InstructionBlockComparatorTraverserVisitor, InstructionBlockComparatorTraverserVisitorData,
};
use crate::ir::context::Ctx;
use crate::ir::Shared;

/// Java `public abstract class AbstractTraverserComparatorVisitor`.
pub struct AbstractTraverserComparatorVisitor {
	/// Java subclass identity (`instanceof` checks and subclass data are read through this kind).
	pub(crate) kind: AbstractTraverserComparatorVisitorKind,
}

/// Direct subclasses of `AbstractTraverserComparatorVisitor` (`extends` in the Java hierarchy).
pub enum AbstractTraverserComparatorVisitorKind {
	/// Java `InstructionBlockComparatorTraverserVisitor extends AbstractTraverserComparatorVisitor`.
	/// The payload is that subclass's own fields (`sameInstructionsStrategy`), defined in its file.
	InstructionBlockComparatorTraverserVisitor(InstructionBlockComparatorTraverserVisitorData),
}

impl AbstractTraverserComparatorVisitor {
	/// Java `AbstractTraverserComparatorVisitor()` run as the superclass constructor of a subclass
	/// (`super(..)`): the subclass constructor passes its kind here.
	pub(crate) fn new_kind(kind: AbstractTraverserComparatorVisitorKind) -> AbstractTraverserComparatorVisitor {
		AbstractTraverserComparatorVisitor { kind }
	}

	/// Java `public abstract TraverserActivePathState visit(TraverserActivePathState state)`.
	/// The abstract method is dispatched on the subclass kind; each override body lives in the
	/// subclass file as an associated function taking the base. `state` is an aliased
	/// `&Shared<..>` handle (TYPES.tsv: identity) because the Java overrides mutate the argument in
	/// place (`registerWithBlockInfo`, `getMatchedInsns().addAll`) and a Java caller observes those
	/// writes through the same reference; the returned state is likewise a `Shared` handle. `cx` is
	/// `&Ctx` because the overrides only read IR.
	pub fn visit(&self, cx: &Ctx<'_>, state: &Shared<TraverserActivePathState>) -> Shared<TraverserActivePathState> {
		match &self.kind {
			AbstractTraverserComparatorVisitorKind::InstructionBlockComparatorTraverserVisitor(_) => {
				InstructionBlockComparatorTraverserVisitor::visit(self, cx, state)
			}
		}
	}
}
