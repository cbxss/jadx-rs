// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeUpdateResult.java

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `enum TypeUpdateResult`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TypeUpdateResult {
	REJECT,
	SAME,
	CHANGED,
}

impl JavaEnum for TypeUpdateResult {
	/// Java `TypeUpdateResult.values()` (declaration order).
	const VALUES: &'static [Self] = &[
		TypeUpdateResult::REJECT,
		TypeUpdateResult::SAME,
		TypeUpdateResult::CHANGED,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl TypeUpdateResult {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			TypeUpdateResult::REJECT => "REJECT",
			TypeUpdateResult::SAME => "SAME",
			TypeUpdateResult::CHANGED => "CHANGED",
		}
	}

	/// Java `Enum.toString()` (not overridden in TypeUpdateResult, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}
