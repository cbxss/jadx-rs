// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/factory/TraverserStateFactory.java

//! Java `public abstract class TraverserStateFactory<T extends TraverserState>`.
//!
//! The Java base has no fields and no constructor body. Its only abstract method,
//! `generateInternalState`, returns the generic `T`, and its subclasses are spread over several
//! files (`DuplicatedTraverserStateFactory`, and the nested `NewBlockStateFactory`,
//! `NoBlockStateFactory`, `IdentifiedScopeWithTerminatorStateFactory`,
//! `RecoveredFromCacheStateFactory`, `TerminalStateFactory` in the state files). Each subclass
//! fixes `T` to a different state type. The kind-enum form used for non-generic abstract bases
//! (`AbstractBlockTraverserHandler`) cannot carry that type parameter, so this base is the trait
//! form with an associated type `State` standing for `T`. Callers hold it as
//! `dyn TraverserStateFactory<State = X>` (Java `TraverserStateFactory<X>`); `TraverserStateFactory<?>`
//! maps to the same trait object with the state type left as the caller's own choice.
//!
//! Java `T extends TraverserState` is a bound on a type parameter. `TraverserState` is a struct
//! in this port (abstract base with a `kind`, PORTING.md resolved question 5), not a trait, so the
//! bound cannot be written. Every `State` is a concrete ported state type, which the compiler
//! already checks at each `impl`.

use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::ir::Shared;

/// Java `public abstract class TraverserStateFactory<T extends TraverserState>`.
pub trait TraverserStateFactory {
	/// Java type parameter `T`: the state type this factory produces.
	type State;

	/// Java `protected abstract T generateInternalState(TraverserActivePathState state);`
	/// Java passes the same `TraverserActivePathState` object into the generated state, which
	/// stores it (`TraverserState.comparator_state: Shared<TraverserActivePathState>`), so the
	/// parameter is the shared handle.
	fn generate_internal_state(&self, state: Shared<TraverserActivePathState>) -> Self::State;

	/// Java `public final T generateState(TraverserActivePathState state)`.
	/// Java marks this `final`; the trait provides it once and no subclass overrides it.
	fn generate_state(&self, state: Shared<TraverserActivePathState>) -> Self::State {
		self.generate_internal_state(state)
	}
}
