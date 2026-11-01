//! `Object.hashCode()` with Java's exact values, for keys of `java::util::HashMap`/`HashSet`.
//! Types whose Java hash is identity- or enum-based do NOT implement this (their Java iteration
//! order varies per run): see PORTING.md and DIVERGENCES.md.

use super::jstr::JStr;

pub trait JavaHash {
	fn java_hash(&self) -> i32;
}

impl JavaHash for i32 {
	fn java_hash(&self) -> i32 {
		*self
	}
}

impl JavaHash for i64 {
	/// `Long.hashCode`: `(int)(value ^ (value >>> 32))`.
	fn java_hash(&self) -> i32 {
		(*self ^ ((*self as u64) >> 32) as i64) as i32
	}
}

impl JavaHash for i16 {
	fn java_hash(&self) -> i32 {
		*self as i32
	}
}

impl JavaHash for i8 {
	fn java_hash(&self) -> i32 {
		*self as i32
	}
}

impl JavaHash for u16 {
	fn java_hash(&self) -> i32 {
		*self as i32
	}
}

impl JavaHash for bool {
	/// `Boolean.hashCode`: 1231 / 1237.
	fn java_hash(&self) -> i32 {
		if *self { 1231 } else { 1237 }
	}
}

impl JavaHash for f32 {
	/// `Float.hashCode`: `floatToIntBits` (canonical NaN).
	fn java_hash(&self) -> i32 {
		if self.is_nan() { 0x7fc00000 } else { self.to_bits() as i32 }
	}
}

impl JavaHash for f64 {
	/// `Double.hashCode`: hash of `doubleToLongBits` (canonical NaN).
	fn java_hash(&self) -> i32 {
		let bits = if self.is_nan() { 0x7ff8000000000000i64 } else { self.to_bits() as i64 };
		bits.java_hash()
	}
}

impl JavaHash for JStr {
	fn java_hash(&self) -> i32 {
		JStr::java_hash(self)
	}
}

impl<T: JavaHash> JavaHash for Option<T> {
	/// `Objects.hashCode`: 0 for null.
	fn java_hash(&self) -> i32 {
		self.as_ref().map_or(0, |v| v.java_hash())
	}
}

/// `Enum.hashCode()` / any `Object.hashCode()` that Java leaves as the identity hash. Java's
/// value differs per JVM run, so any deterministic stand-in is a divergence (DIVERGENCES.md
/// "identity hash"): this one is the ordinal / arena index. Use it only where Java folds the
/// identity hash into another hash (e.g. `ArgType.hashCode` over a `PrimitiveType`); never make
/// an identity-hashed type implement `JavaHash` for its own sake.
///
/// Only for **arena indices and enum ordinals**. A non-arena object whose identity hash Java
/// reads (`Object.toString()`, `hashCode()`, `System.identityHashCode`) holds a
/// `java::object::ObjectIdentity` field instead (PORTING.md "Identity hash and class names");
/// never pass an address (`self as *const _ as usize`) here.
pub fn identity_hash_stand_in(ordinal_or_index: usize) -> i32 {
	ordinal_or_index as i32
}

/// `List.hashCode` / `Arrays.hashCode`: `31 * h + e.hashCode()`.
pub fn list_hash<T: JavaHash>(items: &[T]) -> i32 {
	items.iter().fold(1i32, |h, e| h.wrapping_mul(31).wrapping_add(e.java_hash()))
}

/// `Objects.hash(a, b, ...)` = `Arrays.hashCode(new Object[]{a, b, ...})`.
pub fn objects_hash(hashes: &[i32]) -> i32 {
	hashes.iter().fold(1i32, |h, &e| h.wrapping_mul(31).wrapping_add(e))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn boxed_hashes() {
		assert_eq!((-1i64).java_hash(), 0);
		assert_eq!((1i64 << 32).java_hash(), 1);
		assert_eq!(true.java_hash(), 1231);
		assert_eq!(1.0f64.java_hash(), 1072693248);
		assert_eq!(1.0f32.java_hash(), 1065353216);
		assert_eq!(list_hash(&[1, 2, 3]), 30817);
	}
}
