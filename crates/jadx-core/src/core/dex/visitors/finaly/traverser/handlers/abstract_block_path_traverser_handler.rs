// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/handlers/AbstractBlockPathTraverserHandler.java

//! Java `public abstract class AbstractBlockPathTraverserHandler extends AbstractBlockTraverserHandler`.
//!
//! Per PORTING.md resolved question 5 the base is one struct carrying `kind:
//! AbstractBlockPathTraverserHandlerKind`, whose variants are the direct subclasses. The base is
//! abstract, so there is no `AbstractBlockPathTraverserHandler` variant. The Java field `stateRef`
//! is `final` and is set by the subclass constructor through `super(..)`; each variant carries it.
//! `PredecessorBlockPathTraverserHandler` also carries its own final field `sourceBlockState`
//! (OWNERSHIP.tsv row 938), so its variant holds both.
//!
//! `handle()` is the Java abstract method: the base matches on the kind and delegates to the
//! subclass body, which lives in the subclass file as `Sub::handle(cx, this)`. Subclass `handle()`
//! methods declare no checked exception in Java, so they return `()`; the base wraps them in `Ok`.

use crate::core::dex::visitors::finaly::traverser::handlers::base_block_traverser_handler::BaseBlockTraverserHandler;
use crate::core::dex::visitors::finaly::traverser::handlers::predecessor_block_path_traverser_handler;
use crate::core::dex::visitors::finaly::traverser::state::i_source_block_state::ISourceBlockState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserStateRef;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::TraverserState;
use crate::ir::context::Ctx;
use crate::ir::Shared;
use crate::java::JResult;

/// Java `public abstract class AbstractBlockPathTraverserHandler`.
///
/// Traverser handlers are responsible for deducing how blocks should be searched within a path
/// whilst searching for duplicate 'finally' instructions.
pub struct AbstractBlockPathTraverserHandler {
	/// Java subclass identity (`instanceof` checks and subclass data are read through this kind).
	pub(crate) kind: AbstractBlockPathTraverserHandlerKind,
}

/// Direct subclasses of `AbstractBlockPathTraverserHandler` (`extends` in the Java hierarchy).
/// Each variant holds the base field `stateRef` (Java `super(initialState)` / `super(initialStateRef)`).
pub enum AbstractBlockPathTraverserHandlerKind {
	/// Java `BaseBlockTraverserHandler extends AbstractBlockPathTraverserHandler`.
	BaseBlockTraverserHandler(TraverserStateRef),
	/// Java `PredecessorBlockPathTraverserHandler<T> extends AbstractBlockPathTraverserHandler`.
	/// The second field is the subclass's own `sourceBlockState`. It is typed
	/// `Shared<dyn ISourceBlockState>` per PORTING.md rule 9 (see `i_source_block_state.rs`).
	PredecessorBlockPathTraverserHandler(TraverserStateRef, Shared<dyn ISourceBlockState>),
}

impl AbstractBlockPathTraverserHandler {
	/// Java `AbstractBlockPathTraverserHandler(..)` run as the superclass constructor of a subclass
	/// (`super(..)`): the subclass constructor passes its kind here.
	pub(crate) fn new_kind(kind: AbstractBlockPathTraverserHandlerKind) -> AbstractBlockPathTraverserHandler {
		AbstractBlockPathTraverserHandler { kind }
	}

	/// Java `AbstractBlockPathTraverserHandler(TraverserState initialState)`: `this.stateRef =
	/// new AtomicReference<>(initialState);`. The base's only field is the reference, so the
	/// superclass constructor yields that field; the subclass constructor stores it in its kind.
	pub(crate) fn new_traverser_state(initial_state: Shared<TraverserState>) -> TraverserStateRef {
		Shared::new(Some(initial_state))
	}

	/// Java `AbstractBlockPathTraverserHandler(AtomicReference<? extends TraverserState>
	/// initialStateRef)`: `this.stateRef = initialStateRef;` (the same reference, not a copy).
	pub(crate) fn new_atomic_reference(initial_state_ref: TraverserStateRef) -> TraverserStateRef {
		initial_state_ref
	}

	/// Reads the private final field `stateRef` of the active variant.
	fn state_ref(&self) -> &TraverserStateRef {
		match &self.kind {
			AbstractBlockPathTraverserHandlerKind::BaseBlockTraverserHandler(state_ref)
			| AbstractBlockPathTraverserHandlerKind::PredecessorBlockPathTraverserHandler(state_ref, _) => state_ref,
		}
	}

	/// Java `protected abstract void handle() throws TraverserException;`
	/// The base has no body: the subclass override is selected by the kind.
	pub(crate) fn handle(&self, cx: &mut Ctx<'_>) -> JResult<()> {
		match &self.kind {
			AbstractBlockPathTraverserHandlerKind::BaseBlockTraverserHandler(_) => {
				BaseBlockTraverserHandler::handle(cx, self);
				Ok(())
			}
			AbstractBlockPathTraverserHandlerKind::PredecessorBlockPathTraverserHandler(_, _) => {
				// The subclass file ports `PredecessorBlockPathTraverserHandler` as free functions (no struct).
				predecessor_block_path_traverser_handler::handle(cx, self);
				Ok(())
			}
		}
	}

	/// Java `public final void process() throws TraverserException { handle(); }`
	pub fn process(&self, cx: &mut Ctx<'_>) -> JResult<()> {
		self.handle(cx)
	}

	/// Java `public final TraverserState getState() { return stateRef.get(); }`
	/// States have identity (held as `Shared`); a null reference is a Java NPE on later use.
	pub fn get_state(&self) -> Shared<TraverserState> {
		self.state_ref().get_ref().clone().expect("NullPointerException: stateRef holds null")
	}

	/// Java `public final AtomicReference<? extends TraverserState> getStateReference()`: returns
	/// the same reference object (a handle clone, so callers can still compare identity).
	pub fn get_state_reference(&self) -> TraverserStateRef {
		self.state_ref().clone()
	}
}
