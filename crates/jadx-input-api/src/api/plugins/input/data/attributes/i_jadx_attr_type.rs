// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/attributes/IJadxAttrType.java

use std::sync::Mutex;

use jadx_java::java::object::{object_to_string, JavaObject, ObjectIdentity};
use jadx_java::java::JStr;

/// Java `public interface IJadxAttrType<T extends IJadxAttribute>` (marker interface, identity
/// equality). Rust type per TYPES.tsv: `AttrTypeKey` (PORTING.md rule 9).
///
/// The generic parameter `T` (the attribute instance class) is erased here; it is carried by the
/// static type at the call site (`JadxAttrType<T>`, `AType<T>`).
///
/// Identity: every `AttrTypeKey` produced by `new()` / `create()` / `create_string()` is a distinct
/// value, so derived `==` (comparing the id) is Java's `==` on the anonymous instance. Cloning a key
/// keeps its identity. The id is the identity hash from `ObjectIdentity::new().hash()` (PORTING.md
/// "Identity hash and class names"): unique, non-zero, and also Java's `System.identityHashCode`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct AttrTypeKey(i32);

/// Names given to `create_string(name)`, keyed by id. Java keeps the name on the anonymous class
/// and returns it from `toString()`. Only the named case is stored; unnamed keys have no
/// `toString` override in Java.
static NAMES: Mutex<Vec<(i32, JStr)>> = Mutex::new(Vec::new());

impl AttrTypeKey {
	/// Java `new IJadxAttrType<>() {}` (anonymous class with no `toString` override): a fresh
	/// identity. Called by `create()`.
	pub fn new() -> AttrTypeKey {
		AttrTypeKey(ObjectIdentity::new().hash())
	}

	/// Java `toString()` of the anonymous instance from `create(String name)`: returns `name`.
	fn name(&self) -> Option<JStr> {
		let names = NAMES.lock().expect("NAMES poisoned");
		names.iter().find(|(id, _)| *id == self.0).map(|(_, n)| n.clone())
	}

	/// Java `toString()`. Named keys (from `create_string`) return their name. Keys from `create()`
	/// use `Object.toString()` in Java (`IJadxAttrType$1@<identity hash>`).
	// JAVA-NONDET: the identity hash differs per JVM run; ours comes from ObjectIdentity
	// (DIVERGENCES.md "identity hash").
	pub fn to_jstring(&self) -> JStr {
		match self.name() {
			Some(n) => n,
			None => object_to_string(self),
		}
	}
}

impl JavaObject for AttrTypeKey {
	/// Anonymous classes numbered as javac does: `create()` → `$1`, `create(String)` → `$2`.
	fn java_class_name(&self) -> &'static str {
		if self.name().is_some() {
			"jadx.api.plugins.input.data.attributes.IJadxAttrType$2"
		} else {
			"jadx.api.plugins.input.data.attributes.IJadxAttrType$1"
		}
	}

	fn java_identity_hash(&self) -> i32 {
		self.0
	}
}

/// Java `static <A extends IJadxAttribute> IJadxAttrType<A> create()`.
pub fn create() -> AttrTypeKey {
	AttrTypeKey::new()
}

/// Java `static <A extends IJadxAttribute> IJadxAttrType<A> create(String name)`.
///
/// Returns a fresh identity on every call. Callers cache the result once per constant (static
/// `LazyLock<AttrTypeKey>`), never per use, or identity lookups miss.
pub fn create_string(name: JStr) -> AttrTypeKey {
	let key = AttrTypeKey::new();
	NAMES.lock().expect("NAMES poisoned").push((key.0, name));
	key
}
