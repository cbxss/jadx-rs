// Ported from jadx-core/src/main/java/jadx/core/utils/Pair.java

use crate::ir::context::{Ctx, JavaToString};
use crate::java::{JStr, JStrBuilder, JavaHash};

/// Java `public class Pair<T>`.
///
/// Value type (TYPES.tsv scope `value`, equality `java`). Fields per OWNERSHIP.tsv:
/// - `Pair.first`: `T` (final, `borrowed?`, value) -> `T`.
/// - `Pair.second`: `T` (final, `borrowed?`, value) -> `T`.
///
/// `T` is instantiated with arena IDs (`Pair<BlockId>`, `Pair<InsnId>`, `Pair<TryEdge>`), so the
/// Java `equals`/`hashCode` of the elements are the value `PartialEq`/`JavaHash` of `T`.
#[derive(Clone, Debug)]
pub struct Pair<T> {
	first: T,
	second: T,
}

impl<T> Pair<T> {
	/// Java `public Pair(T first, T second)`.
	pub fn new(first: T, second: T) -> Pair<T> {
		Pair { first, second }
	}

	/// Java `public T getFirst()`.
	pub fn get_first(&self) -> &T {
		&self.first
	}

	/// Java `public T getSecond()`.
	pub fn get_second(&self) -> &T {
		&self.second
	}
}

impl<T: PartialEq> PartialEq for Pair<T> {
	/// Java `public boolean equals(Object o)`.
	fn eq(&self, other: &Pair<T>) -> bool {
		// Java: if (this == o) return true;
		if std::ptr::eq(self, other) {
			return true;
		}
		// Java: if (!(o instanceof Pair)) return false; — the Rust type already guarantees it.
		// Java: first.equals(other.first) && second.equals(other.second)
		self.first == other.first && self.second == other.second
	}
}

impl<T: Eq> Eq for Pair<T> {}

impl<T: JavaHash> JavaHash for Pair<T> {
	/// Java `public int hashCode()`: `first.hashCode() + 31 * second.hashCode()` (int arithmetic).
	fn java_hash(&self) -> i32 {
		self.first.java_hash().wrapping_add(31i32.wrapping_mul(self.second.java_hash()))
	}
}

impl<T: JavaToString> Pair<T> {
	/// Java `public String toString()`: `"(" + first + ", " + second + ')'`.
	/// Takes `cx` because the elements may render IR objects (`T: JavaToString`).
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("(");
		sb.append(&self.first.java_to_string(cx));
		sb.append_str(", ");
		sb.append(&self.second.java_to_string(cx));
		sb.append_char(')' as u16);
		sb.build()
	}
}

/// `Pair<T>` used as a `T` inside another attribute list or a `dyn` value (`JavaToString` contract).
impl<T: JavaToString> JavaToString for Pair<T> {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
