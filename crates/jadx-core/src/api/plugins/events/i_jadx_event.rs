// Ported from jadx-core/src/main/java/jadx/api/plugins/events/IJadxEvent.java

use crate::ir::context::JavaToString;
use crate::ir::Shared;

use super::jadx_event_type::JadxEventType;

/// Java `public interface IJadxEvent`.
///
/// Interface with open implementors, so it is a `trait` (PORTING.md: interface with open impls).
/// jadx-core implementors are `NodeRenamedByUser`, `ReloadProject`, `ReloadSettingsWindow`; the
/// jadx-gui implementor `TreeUpdate` (`jadx-gui/src/main/java/jadx/gui/events/types/TreeUpdate.java`)
/// is out of jadx-core scope. TYPES.tsv gives scope `value` and `identity` equality, so no
/// `PartialEq` is declared on the trait.
///
/// `JavaToString` is a supertrait: Java `JadxEventsImpl.send` logs `"Sending event: {}", event`,
/// which calls the implementor's inherited `Object.toString()` on a `dyn` value (PORTING.md:
/// `toString` of a `dyn` value goes through `JavaToString`). Each implementor renders its Java
/// `toString()` text there.
/// `Send + Sync`: events are handed to the events thread pool (Java `ExecutorService`).
pub trait IJadxEvent: JavaToString + Send + Sync {
	/// Java `JadxEventType<? extends IJadxEvent> getType()`.
	/// `JadxEventType` is a value class compared with `==` (identity), so it is a `Shared` handle
	/// (PORTING.md: value types compared with `==` -> `Shared<T>`). Implementors return a clone of
	/// their static type handle.
	fn get_type(&self) -> Shared<JadxEventType>;
}
