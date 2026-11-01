// Ported from jadx-core/src/main/java/jadx/core/plugins/events/JadxEventsImpl.java

//! Java `public class JadxEventsImpl implements IJadxEvents`.
//!
//! Java `private static final Logger LOG = LoggerFactory.getLogger(JadxEventsImpl.class)` has no
//! Rust counterpart: `log.debug(..)` is `tracing::debug!` (PORTING.md), and the logger's class name
//! is not part of the message text, so no static is kept.
//!
//! `Consts.DEBUG_EVENTS` (`consts::DEBUG_EVENTS`) guards every debug log, as in Java, so the
//! arguments (including `listenersDebugStats()`) are only evaluated when the flag is set.

use crate::api::plugins::events::i_jadx_event::IJadxEvent;
use crate::api::plugins::events::i_jadx_events::IJadxEvents;
use crate::api::plugins::events::jadx_event_type::JadxEventType;
use crate::core::consts;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::plugins::events::jadx_events_manager::JadxEventsManager;
use crate::ir::context::JavaToStringRoot;
use crate::ir::Shared;

/// Java `public class JadxEventsImpl implements IJadxEvents`.
///
/// Java field `private final JadxEventsManager manager = new JadxEventsManager();` is initialized
/// by `new` (Java field initializer runs in the implicit default constructor).
pub struct JadxEventsImpl {
	/// Java `private final JadxEventsManager manager`.
	manager: JadxEventsManager,
}

impl JadxEventsImpl {
	/// Java implicit default constructor `public JadxEventsImpl()` (runs the field initializer
	/// `manager = new JadxEventsManager()`).
	pub fn new() -> JadxEventsImpl {
		JadxEventsImpl {
			manager: JadxEventsManager::new(),
		}
	}
}

impl IJadxEvents for JadxEventsImpl {
	/// Java `@Override public void send(IJadxEvent event)`.
	///
	/// `root` is the context for rendering `event.toString()` in the debug log (PORTING.md
	/// resolved question 11: `IJadxEvent: JavaToStringRoot`).
	fn send(&self, root: &RootNode, event: Shared<dyn IJadxEvent>) {
		if *consts::DEBUG_EVENTS {
			// Java: LOG.debug("Sending event: {}", event); -> event.toString()
			tracing::debug!("Sending event: {}", event.get_ref().java_to_string_root(root));
		}
		self.manager.send(event);
	}

	/// Java `@Override public <E extends IJadxEvent> void addListener(JadxEventType<E> eventType,
	/// Consumer<E> listener)`. `E` is erased (see `i_jadx_events.rs`).
	fn add_listener(
		&mut self,
		event_type: Shared<JadxEventType>,
		listener: Shared<Box<dyn Fn(Shared<dyn IJadxEvent>) + Send + Sync>>,
	) {
		self.manager.add_listener(event_type.clone(), listener);
		if *consts::DEBUG_EVENTS {
			// Java: LOG.debug("add listener for: {}, stats: {}", eventType, manager.listenersDebugStats());
			tracing::debug!(
				"add listener for: {}, stats: {}",
				event_type.get().to_jstring(),
				self.manager.listeners_debug_stats()
			);
		}
	}

	/// Java `@Override public <E extends IJadxEvent> void removeListener(JadxEventType<E> eventType,
	/// Consumer<E> listener)`. `E` is erased (see `i_jadx_events.rs`).
	fn remove_listener(
		&mut self,
		event_type: Shared<JadxEventType>,
		listener: Shared<Box<dyn Fn(Shared<dyn IJadxEvent>) + Send + Sync>>,
	) {
		// Java `manager.removeListener(..)` returns a boolean that `JadxEventsImpl` discards.
		self.manager.remove_listener(&event_type, &listener);
		if *consts::DEBUG_EVENTS {
			// Java: LOG.debug("remove listener for: {}, stats: {}", eventType, manager.listenersDebugStats());
			tracing::debug!(
				"remove listener for: {}, stats: {}",
				event_type.get().to_jstring(),
				self.manager.listeners_debug_stats()
			);
		}
	}

	/// Java `@Override public void reset()`.
	fn reset(&mut self) {
		self.manager.reset();
	}
}
