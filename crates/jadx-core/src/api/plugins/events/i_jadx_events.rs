// Ported from jadx-core/src/main/java/jadx/api/plugins/events/IJadxEvents.java

use crate::api::plugins::events::i_jadx_event::IJadxEvent;
use crate::api::plugins::events::jadx_event_type::JadxEventType;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::Shared;

/// Java `public interface IJadxEvents`.
///
/// Interface with open implementors (`JadxEventsImpl`), so it is a `trait` (PORTING.md: interface
/// with open impls). TYPES.tsv gives scope `value` and `identity` equality, so no `PartialEq` is
/// declared on the trait. `JadxDecompiler.events` holds it as a `dyn` value.
///
/// Erasure: Java `<E extends IJadxEvent>` on `addListener` / `removeListener` is erased here, the
/// same way `JadxEventsManager` erases it (`JadxEventType` is `Shared<JadxEventType>` with no type
/// parameter, and `Consumer<E>` is the erased `Shared<Box<dyn Fn(Shared<dyn IJadxEvent>) + Send + Sync>>` (runs on the events thread)). So
/// the trait has no generic methods and stays object-safe.
///
/// `&mut self` on the members that change listener state (Java: `JadxEventsImpl` delegates to
/// `JadxEventsManager.addListener` / `removeListener` / `reset`, which mutate the map). `send` only
/// reads the listener map, so it takes `&self`.
///
/// `send` takes `root: &RootNode` per PORTING.md resolved question 11 ("Stringifying is data
/// access"): `JadxEventsImpl.send` logs the event (`LOG.debug("Sending event: {}", event)`) when
/// `Consts.DEBUG_EVENTS` (a runtime value) is set, and `IJadxEvent: JavaToStringRoot` needs `root`.
pub trait IJadxEvents {
	/// Java `void send(IJadxEvent event)`: send an event object.
	/// For public event types check `JadxEvents` (`jadx_events.rs`).
	/// Extra `root` parameter: PORTING.md resolved question 11 (not in the Java signature).
	fn send(&self, root: &RootNode, event: Shared<dyn IJadxEvent>);

	/// Java `<E extends IJadxEvent> void addListener(JadxEventType<E> eventType, Consumer<E> listener)`:
	/// register listener for a specific event. For public event types check `JadxEvents`.
	/// `E` is erased (see the trait doc).
	fn add_listener(
		&mut self,
		event_type: Shared<JadxEventType>,
		listener: Shared<Box<dyn Fn(Shared<dyn IJadxEvent>) + Send + Sync>>,
	);

	/// Java `<E extends IJadxEvent> void removeListener(JadxEventType<E> eventType, Consumer<E> listener)`:
	/// remove listener for a specific event. The listener must be the same object (identity), as in
	/// Java `List.remove(Object)` on lambdas. `E` is erased (see the trait doc).
	fn remove_listener(
		&mut self,
		event_type: Shared<JadxEventType>,
		listener: Shared<Box<dyn Fn(Shared<dyn IJadxEvent>) + Send + Sync>>,
	);

	/// Java `void reset()`: clear all listeners.
	fn reset(&mut self);
}
