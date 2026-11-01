// Ported from jadx-core/src/main/java/jadx/core/utils/EmptyBitSet.java

//! Java `public final class EmptyBitSet extends BitSet`.
//!
//! PORTING.md v2.2 "Resolved questions" 5 (singleton subclass of a value type): the object is a
//! `java.util.BitSet` value of the `EmptyBitSet` kind; `bs == EmptyBitSet.EMPTY` becomes a kind
//! check, and each use of `EMPTY` is a fresh value of that kind (`empty()`). The associated
//! functions below hold this file's `@Override` bodies, taking the base object.
//!
//! The shared-core `crate::java::util::BitSet` carries the kind (`new_empty_kind()` /
//! `is_empty_kind()`) and applies these overrides itself (mutators throw UOE, queries return the
//! empty answers, `clone()` keeps the kind, `equals`/`hashCode`/`toString` ignore it); the
//! functions below mirror the Java override bodies.

use crate::java::exceptions::{throw, UNSUPPORTED_OPERATION_EXCEPTION};
use crate::java::util::BitSet;
use crate::java::JavaThrowable;

/// Namespace for the `EmptyBitSet` overrides; the object itself is a `BitSet` of the
/// `EmptyBitSet` kind.
pub struct EmptyBitSet;

// Java `private static final long serialVersionUID = -1194884945157778639L;` — serialization
// only; no Rust counterpart.
#[allow(dead_code)]
const SERIAL_VERSION_UID: i64 = -1194884945157778639;

/// Java `public static final BitSet EMPTY = new EmptyBitSet();`.
/// Resolved question 5: each use of `EMPTY` is a fresh value of the `EmptyBitSet` kind.
///
/// The kind check replacing `== EMPTY` assumes no caller clones `EMPTY` and then compares the
/// clone to `EMPTY` (Java identity would be false), and none mutates it through a non-overridden
/// method (`flip`, `clear`; Java would mutate the shared singleton). Java sites checked:
/// TryEdgeScopeGroupMap.java:298 clones post-doms only when `!isEmpty()`; BlockUtils.java:387,403,
/// BlockSet.java:149, ArgsInfo.java:106 compare values from `EMPTY` / `get(int, int)` only.
#[doc(alias = "EMPTY")]
pub fn empty() -> BitSet {
	EmptyBitSet::new()
}

impl EmptyBitSet {
	/// Java `public EmptyBitSet() { super(0); }`.
	pub fn new() -> BitSet {
		// JAVA: super(0);
		BitSet::new_empty_kind()
	}

	pub fn cardinality(_this: &BitSet) -> i32 {
		0
	}

	pub fn is_empty(_this: &BitSet) -> bool {
		true
	}

	pub fn next_set_bit(_this: &BitSet, _from_index: i32) -> i32 {
		-1
	}

	pub fn length(_this: &BitSet) -> i32 {
		0
	}

	pub fn size(_this: &BitSet) -> i32 {
		0
	}

	pub fn set_int(_this: &mut BitSet, _bit_index: i32) {
		throw(JavaThrowable::without_message(&UNSUPPORTED_OPERATION_EXCEPTION))
	}

	pub fn set_int_boolean(_this: &mut BitSet, _bit_index: i32, _value: bool) {
		throw(JavaThrowable::without_message(&UNSUPPORTED_OPERATION_EXCEPTION))
	}

	pub fn set_int_int(_this: &mut BitSet, _from_index: i32, _to_index: i32) {
		throw(JavaThrowable::without_message(&UNSUPPORTED_OPERATION_EXCEPTION))
	}

	pub fn set_int_int_boolean(_this: &mut BitSet, _from_index: i32, _to_index: i32, _value: bool) {
		throw(JavaThrowable::without_message(&UNSUPPORTED_OPERATION_EXCEPTION))
	}

	pub fn get_int(_this: &BitSet, _bit_index: i32) -> bool {
		false
	}

	pub fn get_int_int(_this: &BitSet, _from_index: i32, _to_index: i32) -> BitSet {
		empty()
	}

	pub fn and(_this: &mut BitSet, _set: &BitSet) {
		throw(JavaThrowable::without_message(&UNSUPPORTED_OPERATION_EXCEPTION))
	}

	pub fn or(_this: &mut BitSet, _set: &BitSet) {
		throw(JavaThrowable::without_message(&UNSUPPORTED_OPERATION_EXCEPTION))
	}

	pub fn xor(_this: &mut BitSet, _set: &BitSet) {
		throw(JavaThrowable::without_message(&UNSUPPORTED_OPERATION_EXCEPTION))
	}

	pub fn and_not(_this: &mut BitSet, _set: &BitSet) {
		throw(JavaThrowable::without_message(&UNSUPPORTED_OPERATION_EXCEPTION))
	}
}
