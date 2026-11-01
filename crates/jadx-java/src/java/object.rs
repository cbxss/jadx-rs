//! `java.lang.Object` members that depend on the runtime class or on object identity:
//! `getClass().getName()`, `getClass().getSimpleName()`, `"" + getClass()`, `Object.toString()`
//! and `System.identityHashCode`. See PORTING.md "Identity hash and class names".
//!
//! Class names are always literals (Java binary names), never `std::any::type_name`. Implement
//! [`JavaObject`] with `java_object!(Type, "jadx.pkg.Outer$Inner");` next to the struct, or
//! `java_object!(Type, "fq.Name", identity = java_identity);` for a type holding an
//! [`ObjectIdentity`].

use std::sync::atomic::{AtomicI32, Ordering};

use super::fmt::int_to_hex_string;
use super::jstr::JStr;

/// `java.lang.Object` members that depend on the runtime class or on identity.
pub trait JavaObject {
	/// `getClass().getName()`: the Java binary name, a literal
	/// (`jadx.core.dex.attributes.nodes.EnumMapAttr$KeyValueMap`).
	fn java_class_name(&self) -> &'static str;

	/// `getClass().getSimpleName()`.
	fn java_simple_name(&self) -> &'static str {
		simple_name(self.java_class_name())
	}

	/// `System.identityHashCode(this)` (= `Object.hashCode()` when not overridden). Only types
	/// holding an [`ObjectIdentity`] override it.
	fn java_identity_hash(&self) -> i32 {
		panic!(
			"identity hash of {} is not tracked: add an ObjectIdentity field (PORTING.md)",
			self.java_class_name()
		)
	}
}

/// `Class.getSimpleName()` derived from a binary name (verified against JDK 25):
/// - `p.Outer` → `Outer`; `p.Outer$Inner$Deep` → `Deep`;
/// - anonymous `p.Outer$1` → `""`; local `p.Outer$1Local` → `Local` (javac's digit prefix dropped);
/// - lambda `p.Outer$$Lambda` → `Outer$$Lambda` (a hidden top-level class: the whole last segment).
///
/// A top-level class whose own name contains `$` is indistinguishable from a nested one here;
/// jadx has none.
pub fn simple_name(name: &'static str) -> &'static str {
	let s = match name.rfind('.') {
		Some(i) => &name[i + 1..],
		None => name,
	};
	if s.contains("$$Lambda") {
		return s;
	}
	let last = match s.rfind('$') {
		Some(i) => &s[i + 1..],
		None => return s,
	};
	// Anonymous (`$1`) → "", local (`$1Local`) → "Local".
	last.trim_start_matches(|c: char| c.is_ascii_digit())
}

/// `"" + cls` / `cls.toString()` for a class (not an interface or primitive):
/// `"class " + getName()`.
pub fn class_to_string(name: &str) -> JStr {
	JStr::from(format!("class {name}"))
}

/// `Object.toString()`: `getClass().getName() + "@" + Integer.toHexString(hashCode())`.
pub fn object_to_string<O: JavaObject + ?Sized>(o: &O) -> JStr {
	JStr::from(format!("{}@{}", o.java_class_name(), int_to_hex_string(o.java_identity_hash())))
}

static NEXT_IDENTITY: AtomicI32 = AtomicI32::new(1);

/// Stand-in for the JVM identity hash of a non-arena object: unique (until the i32 counter
/// wraps), never 0, fixed for the object's lifetime and independent of its address. Not a Java
/// field: cloning gives a fresh identity (Java `clone()` is a new object), derived
/// `PartialEq`/`Hash` ignore it. Values come from a deterministic process-wide counter starting
/// at 1 (DIVERGENCES.md: Java's value is per-run random).
#[derive(Debug)]
pub struct ObjectIdentity(i32);

impl ObjectIdentity {
	#[allow(clippy::new_without_default)]
	pub fn new() -> Self {
		loop {
			let v = NEXT_IDENTITY.fetch_add(1, Ordering::Relaxed);
			if v != 0 {
				return ObjectIdentity(v);
			}
		}
	}

	pub fn hash(&self) -> i32 {
		self.0
	}
}

impl Clone for ObjectIdentity {
	/// Java `clone()` makes a new object, so a new identity.
	fn clone(&self) -> Self {
		ObjectIdentity::new()
	}
}

impl PartialEq for ObjectIdentity {
	/// Not a Java field: never affects `equals`.
	fn eq(&self, _: &Self) -> bool {
		true
	}
}

impl Eq for ObjectIdentity {}

impl std::hash::Hash for ObjectIdentity {
	/// Not a Java field: never affects a derived hash.
	fn hash<H: std::hash::Hasher>(&self, _: &mut H) {}
}

/// Implements [`JavaObject`] for a type:
/// `java_object!(Type, "jadx.pkg.Outer$Inner");` or, for a type holding an
/// [`ObjectIdentity`] field, `java_object!(Type, "fq.Name", identity = java_identity);`.
#[macro_export]
macro_rules! java_object {
	($t:ty, $name:literal) => {
		impl $crate::java::object::JavaObject for $t {
			fn java_class_name(&self) -> &'static str {
				$name
			}
		}
	};
	($t:ty, $name:literal, identity = $f:ident) => {
		impl $crate::java::object::JavaObject for $t {
			fn java_class_name(&self) -> &'static str {
				$name
			}
			fn java_identity_hash(&self) -> i32 {
				self.$f.hash()
			}
		}
	};
}

#[cfg(test)]
mod tests {
	use super::*;

	struct Plain;
	crate::java_object!(Plain, "jadx.core.dex.attributes.nodes.EnumMapAttr$KeyValueMap");

	#[derive(Clone, PartialEq, Eq, Hash)]
	struct WithId {
		v: i32,
		java_identity: ObjectIdentity,
	}
	crate::java_object!(WithId, "jadx.zip.fallback.FallbackZipEntry", identity = java_identity);

	#[test]
	fn simple_names_match_jdk() {
		// Expected values printed by JDK 25 getSimpleName().
		assert_eq!(simple_name("p.q.Outer"), "Outer");
		assert_eq!(simple_name("Outer"), "Outer");
		assert_eq!(simple_name("p.q.Outer$Inner"), "Inner");
		assert_eq!(simple_name("p.q.Outer$Inner$Deep"), "Deep");
		assert_eq!(simple_name("p.q.Outer$1"), "");
		assert_eq!(simple_name("p.q.Outer$1Local"), "Local");
		assert_eq!(simple_name("p.q.Outer$$Lambda"), "Outer$$Lambda");
		assert_eq!(Plain.java_simple_name(), "KeyValueMap");
	}

	#[test]
	fn class_string() {
		assert_eq!(class_to_string("p.q.Outer$Inner"), JStr::from("class p.q.Outer$Inner"));
	}

	#[test]
	fn identity() {
		let a = WithId { v: 1, java_identity: ObjectIdentity::new() };
		let b = a.clone();
		assert_ne!(a.java_identity_hash(), 0);
		assert_ne!(a.java_identity_hash(), b.java_identity_hash());
		assert!(a == b); // identity ignored by derived equals
		let h = a.java_identity_hash();
		assert_eq!(a.java_identity_hash(), h);
		assert_eq!(
			object_to_string(&a),
			JStr::from(format!("jadx.zip.fallback.FallbackZipEntry@{:x}", h))
		);
		let _ = a.v;
	}

	#[test]
	#[should_panic(expected = "not tracked")]
	fn untracked_identity_panics() {
		let _ = object_to_string(&Plain);
	}
}
