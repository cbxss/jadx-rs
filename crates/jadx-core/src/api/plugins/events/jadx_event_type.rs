// Ported from jadx-core/src/main/java/jadx/api/plugins/events/JadxEventType.java

use crate::ir::Shared;
use crate::java::fmt::int_to_hex_string;
use crate::java::hash::identity_hash_stand_in;
use crate::java::JStr;

/// Java `public abstract class JadxEventType<T extends IJadxEvent>`.
///
/// `T` is a compile-time-only parameter in Java (erased at runtime). The sibling
/// `IJadxEvent::get_type` is typed `Shared<JadxEventType>` without a parameter, so it is not kept
/// here. The class is abstract with two anonymous subclasses (`JadxEventType$1`, `JadxEventType$2`),
/// listed in `JadxEventTypeKind` (PORTING.md rule 2).
///
/// TYPES.tsv gives identity equality (Java `==`), so instances are handed out as `Shared` handles:
/// `create` / `create_string` return a fresh object on every call, and identity is `ptr_eq`.
///
/// Java callers hold each event type in a `static final` constant (`JadxEvents`), and
/// `JadxEventsManager` keys its listener map by identity. Each constant must therefore be created
/// once (e.g. `static LazyLock<Shared<JadxEventType>>`), and every `get_type` must return a clone of
/// that same handle. Calling `create_string` per use yields a distinct key, so listeners never match.
#[derive(Debug)]
pub struct JadxEventType {
	pub(crate) kind: JadxEventTypeKind,
}

/// Anonymous subclasses of the abstract `JadxEventType`.
///
/// Naming exception to PORTING.md rule 2: Java's anonymous classes have no simple name, so the
/// variants are `Anon1` / `Anon2`, matching the binary names `JadxEventType$1` / `$2`.
#[derive(Debug)]
pub(crate) enum JadxEventTypeKind {
	/// Anonymous `JadxEventType$1` from `create()`: no `toString()` override.
	Anon1,
	/// Anonymous `JadxEventType$2` from `create(String name)`: `toString()` returns `name`.
	Anon2 { name: JStr },
}

impl JadxEventType {
	/// Java implicit `super()` of the anonymous subclasses (the abstract base has no constructor
	/// arguments).
	pub(crate) fn new_kind(kind: JadxEventTypeKind) -> JadxEventType {
		JadxEventType { kind }
	}

	/// Java `toString()`.
	pub fn to_jstring(&self) -> JStr {
		match &self.kind {
			JadxEventTypeKind::Anon1 => {
				// JAVA-NONDET: `Object.toString()` prints `getClass().getName() + "@" + hex(identityHash)`.
				// The identity hash differs per JVM run. This stand-in is the object address, masked to
				// 31 bits like a HotSpot identity hash. It is not `hash::identity_hash_stand_in`, which
				// takes an ordinal/arena index and is only for folding into other hashes.
				// TODO(coordinator): DIVERGENCES.md needs a row for printed `toString()` identity hashes;
				// none exists yet (row 13 covers only folded hashes).
				let hash = identity_hash_stand_in(self as *const JadxEventType as usize) & 0x7fff_ffff;
				JStr::from(format!("jadx.api.plugins.events.JadxEventType$1@{}", int_to_hex_string(hash)).as_str())
			}
			JadxEventTypeKind::Anon2 { name } => name.clone(),
		}
	}
}

crate::java_to_string_no_cx!(JadxEventType);

/// Java `public static <E extends IJadxEvent> JadxEventType<E> create()`.
///
/// Returns a fresh identity. Callers that need a stable event type must cache the result once
/// (see the note on `JadxEventType`).
pub fn create() -> Shared<JadxEventType> {
	Shared::new(JadxEventType::new_kind(JadxEventTypeKind::Anon1))
}

/// Java `public static <E extends IJadxEvent> JadxEventType<E> create(String name)`.
///
/// Returns a fresh identity on every call. The result must be cached once per constant (static
/// `LazyLock<Shared<JadxEventType>>`), never built per use, or identity lookups miss.
pub fn create_string(name: JStr) -> Shared<JadxEventType> {
	Shared::new(JadxEventType::new_kind(JadxEventTypeKind::Anon2 { name }))
}
