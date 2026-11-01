// Ported from jadx-core/src/main/java/jadx/api/data/IJavaNodeRef.java

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `IJavaNodeRef.RefType` (nested enum, stays in this file). Equality is Java enum identity
/// (`==`), i.e. variant equality. Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`),
/// so no `JavaHash` impl. `PartialOrd`/`Ord` follow declaration order, which is Java's
/// `Enum.compareTo` (ordinal order), so `Comparator.comparing(IJavaNodeRef::getType)` is `cmp`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum RefType {
	CLASS,
	FIELD,
	METHOD,
	PKG,
}

impl JavaEnum for RefType {
	const VALUES: &'static [Self] = &[RefType::CLASS, RefType::FIELD, RefType::METHOD, RefType::PKG];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl RefType {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			RefType::CLASS => "CLASS",
			RefType::FIELD => "FIELD",
			RefType::METHOD => "METHOD",
			RefType::PKG => "PKG",
		}
	}

	/// Java `Enum.toString()` (not overridden in RefType, so it equals `name()`).
	pub fn to_jstring(&self) -> JStr {
		JStr::from(self.name())
	}
}

/// Java `public interface IJavaNodeRef extends Comparable<IJavaNodeRef>`. Open implementors
/// (`JadxNodeRef`, plugins) → trait.
///
/// Java declares `extends Comparable<IJavaNodeRef>`, so `compareTo` is an inherited abstract method.
/// It is ported as the required method `compare_to(&self, other: &dyn IJavaNodeRef) -> i32`, not as
/// a Rust supertrait (`Comparable` cannot be used as an object-safe supertrait here). The trait stays
/// object-safe (`dyn IJavaNodeRef`).
///
/// `equals`, `hashCode` and `toString` are inherited from `Object` and overridden by implementors.
/// TYPES.tsv gives this interface `java` equality, so they are required members here, and each
/// implementor follows its Java `equals` / `hashCode` / `toString`. Java `equals` on an arena object
/// is `java_equals(cx, ..)`; this trait has no arena context, so the `&dyn` parameter stands in for
/// `Object o`. Divergence: Java `JadxNodeRef.equals` first checks `o instanceof JadxNodeRef` and
/// returns false otherwise. A `&dyn IJavaNodeRef` cannot be downcast without `Any`, so an implementor
/// compares `other` through the getters and cannot see its concrete class. Needs a DIVERGENCES.md entry.
pub trait IJavaNodeRef {
	/// Java `getType()`. Returns `RefType`, but the implementor `JadxNodeRef` stores `refType` as
	/// `Option<RefType>` (OWNERSHIP.tsv): the no-arg `JadxNodeRef()` constructor is "for json
	/// deserialization", where gson leaves absent fields null. So `Option`.
	fn get_type(&self) -> Option<RefType>;

	/// Java `getDeclaringClass()`. The implementor `JadxNodeRef` stores `declClass` as
	/// `Option<JStr>` (OWNERSHIP.tsv, default null): the no-arg `JadxNodeRef()` constructor is "for
	/// json deserialization", where gson leaves absent fields null. So `Option`.
	fn get_declaring_class(&self) -> Option<JStr>;

	/// Java `getShortId()`: `@Nullable` on the implementor `JadxNodeRef`, which real Java code
	/// produces (`JadxNodeRef.forCls` passes null), so `Option`.
	fn get_short_id(&self) -> Option<JStr>;

	/// Java `Comparable<IJavaNodeRef>.compareTo(IJavaNodeRef)`, inherited (not declared here).
	fn compare_to(&self, other: &dyn IJavaNodeRef) -> i32;

	/// Java `equals(Object o)`, overridden by implementors. `other` is the `Object o` argument.
	fn java_equals(&self, other: &dyn IJavaNodeRef) -> bool;

	/// Java `hashCode()`, overridden by implementors.
	fn java_hash(&self) -> i32;

	/// Java `toString()`, overridden by implementors.
	fn to_jstring(&self) -> JStr;
}
