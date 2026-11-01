// Ported from jadx-core/src/main/java/jadx/core/plugins/events/JadxEventsManager.java

//! Java `public class JadxEventsManager`: handle events sending and receiving.
//!
//! Field mapping (OWNERSHIP.tsv):
//! - `listeners`: `Map<JadxEventType<?>, List<Consumer<IJadxEvent>>>` as `IdentityHashMap`. The key
//!   is an identity-compared value (`JadxEventType`, TYPES.tsv `identity`), so the map is keyed by
//!   `JadxEventType::identity()` (`Shared::identity`) and keeps the key handle next to the list for
//!   `listenersDebugStats` (the key's `toString`). The list is `ArrayList` -> `JList`.
//!   Listeners are `Consumer` objects compared by identity (`List.remove(Object)` on lambdas), so
//!   each listener is a `Shared` handle, not a bare `Box<dyn Fn>`: `remove_first` uses `ptr_eq`.
//!   `IdentityMap` is insertion ordered; Java's `IdentityHashMap` order is nondeterministic.
//!   DEVIATION from the OWNERSHIP.tsv row `listeners` (`IdentityMap<JadxEventType, Vec<Box<dyn Fn>>>`):
//!   `JadxEventType` has no `Hash` and `Shared` has no `Hash`, so the key is the `usize` identity;
//!   the value is `JList` (PORTING.md ArrayList rule), and listeners are `Shared` for `ptr_eq`
//!   removal. The overrides.tsv row and regenerated table are not yet recorded (see guide gaps).
//! - `eventsThreadPool`: `ExecutorService` (no shared core type yet; `new` is a `todo!` until it
//!   exists).
//!
//! Generic erasure: the Java `<E extends IJadxEvent>` parameters are erased here. The Java cast
//! `(Consumer<IJadxEvent>) listener` is unchecked and erases the type argument; the Rust listener
//! type is already the erased one. Events are shared handles so every consumer task can capture
//! the same event.
//!
//! Java `synchronized` methods: dropped (single-threaded), per PORTING.md; each body carries a
//! `// JAVA: synchronized(this)` marker.

use crate::api::plugins::events::i_jadx_event::IJadxEvent;
use crate::api::plugins::events::jadx_event_type::JadxEventType;
use crate::ir::Shared;
use crate::java::util::IdentityMap;
use crate::java::{JList, JStr, JStrBuilder};

/// Java `public class JadxEventsManager`.
pub struct JadxEventsManager {
	/// Java `private final Map<JadxEventType<?>, List<Consumer<IJadxEvent>>> listeners =
	/// new IdentityHashMap<>()`. Key: `JadxEventType::identity()`; value: the key handle and its
	/// listeners in registration order.
	listeners: IdentityMap<usize, (Shared<JadxEventType>, JList<Shared<Box<dyn Fn(Shared<dyn IJadxEvent>)>>>)>,
	/// Java `private final ExecutorService eventsThreadPool`.
	events_thread_pool: crate::java::util::concurrent::ExecutorService,
}

impl JadxEventsManager {
	/// Java `public JadxEventsManager()`.
	pub fn new() -> JadxEventsManager {
		// TODO: allow to change threading strategy
		// Java: this.eventsThreadPool = Executors.newSingleThreadExecutor(makeThreadFactory());
		// `Executors` / `ExecutorService` (java.util.concurrent) have no shared core type yet.
		todo!("JadxEventsManager.java:28: needs crate::java::util::concurrent::{Executors, ExecutorService} (newSingleThreadExecutor)")
	}

	/// Java `public synchronized <E extends IJadxEvent> void addListener(JadxEventType<E> eventType,
	/// Consumer<E> listener)`.
	pub fn add_listener(
		&mut self,
		event_type: Shared<JadxEventType>,
		listener: Shared<Box<dyn Fn(Shared<dyn IJadxEvent>)>>,
	) {
		// JAVA: synchronized(this)
		// JAVA: @SuppressWarnings("unchecked") — the cast to Consumer<IJadxEvent> is erased (see
		// module doc).
		// Java: listeners.computeIfAbsent(eventType, et -> new ArrayList<>()).add(listener);
		let key = event_type.identity();
		let entry = self
			.listeners
			.entry(key)
			.or_insert_with(|| (event_type.clone(), JList::new()));
		entry.1.add(listener);
	}

	/// Java `public synchronized <E extends IJadxEvent> boolean removeListener(JadxEventType<E>
	/// eventType, Consumer<E> listener)`.
	pub fn remove_listener(
		&mut self,
		event_type: &Shared<JadxEventType>,
		listener: &Shared<Box<dyn Fn(Shared<dyn IJadxEvent>)>>,
	) -> bool {
		// JAVA: synchronized(this)
		// Java: List<Consumer<IJadxEvent>> eventListeners = listeners.get(eventType);
		if let Some(event_listeners) = self.listeners.get_mut(&event_type.identity()) {
			// Java: return eventListeners.remove(listener); (Object.equals: identity for lambdas)
			return event_listeners.1.remove_first(|l| l.ptr_eq(listener));
		}
		false
	}

	/// Java `public synchronized void send(IJadxEvent event)`.
	pub fn send(&self, event: Shared<dyn IJadxEvent>) {
		// JAVA: synchronized(this)
		// Java: List<Consumer<IJadxEvent>> consumers = listeners.get(event.getType());
		let event_type = event.get().get_type();
		if let Some(entry) = self.listeners.get(&event_type.identity()) {
			let consumers = &entry.1;
			// Java: for (Consumer<IJadxEvent> consumer : consumers) {
			for consumer in consumers.iter() {
				// Java: eventsThreadPool.execute(() -> consumer.accept(event));
				let consumer = consumer.clone();
				let event = event.clone();
				self.events_thread_pool.execute(Box::new(move || {
					(*consumer.get())(event.clone());
				}));
			}
		}
	}

	/// Java `public synchronized void reset()`.
	pub fn reset(&mut self) {
		// JAVA: synchronized(this)
		self.listeners.clear();
	}

	/// Java `public String listenersDebugStats()`.
	pub fn listeners_debug_stats(&self) -> JStr {
		// JAVA-NONDET: iteration over IdentityHashMap; output is debug-log only.
		// Java: listeners.entrySet().stream().filter(p -> !p.getValue().isEmpty())
		//   .map(p -> p.getKey() + ":" + p.getValue().size())
		//   .collect(Collectors.joining(", ", "[", "]"));
		let mut sb = JStrBuilder::new();
		sb.append_str("[");
		let mut first = true;
		for (key_type, listeners) in self.listeners.values() {
			if listeners.is_empty() {
				continue;
			}
			if !first {
				sb.append_str(", ");
			}
			first = false;
			sb.append(&key_type.get().to_jstring());
			sb.append_str(":");
			sb.append_str(&listeners.len().to_string());
		}
		sb.append_str("]");
		sb.build()
	}
}

/// Java `private static ThreadFactory makeThreadFactory()`: anonymous `ThreadFactory` with an
/// `AtomicInteger threadNumber` field; `newThread(r)` returns
/// `new Thread(r, "jadx-events-thread-" + threadNumber.incrementAndGet())`. The counter lives on
/// the anonymous instance, so it is not allocated here; the whole anonymous class is unported.
fn make_thread_factory() -> crate::java::util::concurrent::ThreadFactory {
	// JAVA: anonymous ThreadFactory { threadNumber.incrementAndGet() -> "jadx-events-thread-" }
	todo!("JadxEventsManager.java:60: needs java.util.concurrent ThreadFactory / Thread (named thread from Runnable)")
}
