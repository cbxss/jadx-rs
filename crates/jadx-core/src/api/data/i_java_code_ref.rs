// Ported from jadx-core/src/main/java/jadx/api/data/IJavaCodeRef.java

use crate::api::data::code_ref_type::CodeRefType;
use crate::java::jstr::JStr;

/// Java `public interface IJavaCodeRef extends Comparable<IJavaCodeRef>`. Open implementors
/// (`JadxCodeRef`, plugins) → trait.
///
/// The `Comparable<IJavaCodeRef>` superinterface is not declared as a Rust supertrait (same as
/// `IJavaNodeRef`): `compare_to` is a provided method with Java's default body, and implementors
/// that need `Ord` wrap it. The trait stays object-safe (`dyn IJavaCodeRef`).
///
/// `equals`, `hashCode` and `toString` are inherited from `Object` and overridden by implementors.
/// TYPES.tsv gives this interface `java` equality, so they are required members here, and each
/// implementor follows its Java `equals` / `hashCode` / `toString`. Java `equals` on an arena object
/// is `java_equals(cx, ..)`; this trait has no arena context, so the `&dyn` parameter stands in for
/// `Object o`. Divergence: Java `JadxCodeRef.equals` first checks `o instanceof JadxCodeRef` and
/// returns false otherwise. A `&dyn IJavaCodeRef` cannot be downcast without `Any`, so an implementor
/// compares `other` through the getters and cannot see its concrete class. Needs a DIVERGENCES.md entry.
pub trait IJavaCodeRef {
	/// Java `getAttachType()`. `Option` because `JadxCodeRef.attachType` is null when the no-arg
	/// `JadxCodeRef()` constructor (json deserialization) leaves it unset (OWNERSHIP.tsv, default
	/// null). Java callers switch on it (NPE on null) or log it (prints "null").
	fn get_attach_type(&self) -> Option<CodeRefType>;

	/// Java `getIndex()`.
	fn get_index(&self) -> i32;

	/// Java `Comparable<IJavaCodeRef>.compareTo(IJavaCodeRef)`, default method:
	/// `Integer.compare(getIndex(), o.getIndex())`.
	fn compare_to(&self, o: &dyn IJavaCodeRef) -> i32 {
		// Java `Integer.compare(x, y)`: (x < y) ? -1 : ((x == y) ? 0 : 1)
		let (x, y) = (self.get_index(), o.get_index());
		if x < y {
			-1
		} else if x == y {
			0
		} else {
			1
		}
	}

	/// Java `equals(Object o)`, overridden by implementors. `other` is the `Object o` argument.
	fn java_equals(&self, other: &dyn IJavaCodeRef) -> bool;

	/// Java `hashCode()`, overridden by implementors.
	fn java_hash(&self) -> i32;

	/// Java `toString()`, overridden by implementors.
	fn to_jstring(&self) -> JStr;
}
