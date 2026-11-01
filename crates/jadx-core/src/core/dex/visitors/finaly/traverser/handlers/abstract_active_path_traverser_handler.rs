// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/handlers/AbstractActivePathTraverserHandler.java

//! Java `public abstract class AbstractActivePathTraverserHandler extends AbstractBlockTraverserHandler`.
//!
//! Per PORTING.md resolved question 5 the base is one struct carrying `kind:
//! AbstractActivePathTraverserHandlerKind`, whose variants are the direct subclasses. The base is
//! abstract, so there is no `AbstractActivePathTraverserHandler` variant. The Java field
//! `comparatorState` is `final` and is set by the subclass constructor through `super(..)`; it is
//! carried by each variant (no subclass adds fields of its own, OWNERSHIP.tsv lists none), so the
//! accessor below reads it from whichever variant is active.
//!
//! `handle()` is the Java abstract method: the base matches on the kind and delegates to the
//! subclass body, which lives in the subclass file as `Sub::handle(cx, this)`.

use crate::core::dex::visitors::finaly::traverser::handlers::instruction_active_path_traverser_handler::InstructionActivePathTraverserHandler;
use crate::core::dex::visitors::finaly::traverser::handlers::merge_path_active_path_traverser_handler::MergePathActivePathTraverserHandler;
use crate::core::dex::visitors::finaly::traverser::handlers::predecessor_merge_active_path_traverser_handler::PredecessorMergeActivePathTraverserHandler;
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::ir::context::Ctx;
use crate::ir::Shared;
use crate::java::{JList, JResult};

/// Java `public abstract class AbstractActivePathTraverserHandler`.
pub struct AbstractActivePathTraverserHandler {
	/// Java subclass identity (`instanceof` checks and subclass data are read through this kind).
	pub(crate) kind: AbstractActivePathTraverserHandlerKind,
}

/// Direct subclasses of `AbstractActivePathTraverserHandler` (`extends` in the Java hierarchy).
/// Each variant holds the base field `comparatorState` (Java `super(comparatorState)`), as a
/// `Shared` handle because the Java object is aliased (TraverserState.getComparatorState()).
pub enum AbstractActivePathTraverserHandlerKind {
	/// Java `InstructionActivePathTraverserHandler extends AbstractActivePathTraverserHandler`.
	InstructionActivePathTraverserHandler(Shared<TraverserActivePathState>),
	/// Java `MergePathActivePathTraverserHandler extends AbstractActivePathTraverserHandler`.
	MergePathActivePathTraverserHandler(Shared<TraverserActivePathState>),
	/// Java `PredecessorMergeActivePathTraverserHandler extends AbstractActivePathTraverserHandler`.
	PredecessorMergeActivePathTraverserHandler(Shared<TraverserActivePathState>),
}

impl AbstractActivePathTraverserHandler {
	/// Java `AbstractActivePathTraverserHandler(TraverserActivePathState comparatorState)` run as
	/// the superclass constructor of a subclass (`super(..)`). The subclass constructor passes its
	/// kind, which already carries `comparatorState`.
	pub(crate) fn new_kind(kind: AbstractActivePathTraverserHandlerKind) -> AbstractActivePathTraverserHandler {
		AbstractActivePathTraverserHandler { kind }
	}

	/// Reads the private final field `comparatorState` of the active variant.
	fn comparator_state(&self) -> &Shared<TraverserActivePathState> {
		match &self.kind {
			AbstractActivePathTraverserHandlerKind::InstructionActivePathTraverserHandler(comparator_state)
			| AbstractActivePathTraverserHandlerKind::MergePathActivePathTraverserHandler(comparator_state)
			| AbstractActivePathTraverserHandlerKind::PredecessorMergeActivePathTraverserHandler(comparator_state) => {
				comparator_state
			}
		}
	}

	/// Java `protected abstract List<TraverserActivePathState> handle() throws TraverserException;`
	/// The base has no body: the subclass override is selected by the kind.
	pub(crate) fn handle(&self, cx: &mut Ctx<'_>) -> JResult<JList<Shared<TraverserActivePathState>>> {
		match &self.kind {
			AbstractActivePathTraverserHandlerKind::InstructionActivePathTraverserHandler(_) => {
				InstructionActivePathTraverserHandler::handle(cx, self)
			}
			AbstractActivePathTraverserHandlerKind::MergePathActivePathTraverserHandler(_) => {
				MergePathActivePathTraverserHandler::handle(cx, self)
			}
			AbstractActivePathTraverserHandlerKind::PredecessorMergeActivePathTraverserHandler(_) => {
				PredecessorMergeActivePathTraverserHandler::handle(cx, self)
			}
		}
	}

	/// Java `public final List<TraverserActivePathState> process() throws TraverserException`.
	pub fn process(&self, cx: &mut Ctx<'_>) -> JResult<JList<Shared<TraverserActivePathState>>> {
		self.handle(cx)
	}

	/// Java `public final TraverserActivePathState getComparator()`. Returns the stored object (no
	/// copy), as Java does.
	pub fn get_comparator(&self) -> &Shared<TraverserActivePathState> {
		self.comparator_state()
	}
}
