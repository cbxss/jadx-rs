// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/handlers/AbstractBlockTraverserHandler.java

//! Java `public abstract class AbstractBlockTraverserHandler {}` ("Sealed class" in its javadoc).
//!
//! The Java base has no fields, no constructor body and no methods. Per PORTING.md resolved
//! question 5 it is still a base class with subclasses, so it is one struct carrying a
//! `kind: AbstractBlockTraverserHandlerKind` whose variants are the direct subclasses. Each
//! variant holds that subclass's own kind (`<Base>Kind`, the nested abstract hierarchy), so the
//! concrete leaf is reached by walking the kinds. The subclass files hold their constructors
//! (`Sub::new(..) -> AbstractBlockTraverserHandler` via `new_kind`) and their bodies.
//! The base is abstract, so there is no `AbstractBlockTraverserHandler` variant.

use crate::core::dex::visitors::finaly::traverser::handlers::abstract_active_path_traverser_handler::AbstractActivePathTraverserHandlerKind;
use crate::core::dex::visitors::finaly::traverser::handlers::abstract_block_path_traverser_handler::AbstractBlockPathTraverserHandlerKind;

/// Java `public abstract class AbstractBlockTraverserHandler`.
pub struct AbstractBlockTraverserHandler {
	/// Java subclass identity (`instanceof` checks and subclass data are read through this kind).
	pub(crate) kind: AbstractBlockTraverserHandlerKind,
}

/// Direct subclasses of `AbstractBlockTraverserHandler` (`extends` in the Java hierarchy).
pub enum AbstractBlockTraverserHandlerKind {
	/// Java `AbstractActivePathTraverserHandler extends AbstractBlockTraverserHandler`.
	AbstractActivePathTraverserHandler(AbstractActivePathTraverserHandlerKind),
	/// Java `AbstractBlockPathTraverserHandler extends AbstractBlockTraverserHandler`.
	AbstractBlockPathTraverserHandler(AbstractBlockPathTraverserHandlerKind),
}

impl AbstractBlockTraverserHandler {
	/// Java `AbstractBlockTraverserHandler()` run as the superclass constructor of a subclass
	/// (`super(..)`): the subclass constructor passes its kind here.
	pub(crate) fn new_kind(kind: AbstractBlockTraverserHandlerKind) -> AbstractBlockTraverserHandler {
		AbstractBlockTraverserHandler { kind }
	}
}
