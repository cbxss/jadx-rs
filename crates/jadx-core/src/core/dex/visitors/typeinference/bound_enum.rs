// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/BoundEnum.java

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `public enum BoundEnum { ASSIGN, USE }`. Equality is Java enum identity (`==`), i.e.
/// variant equality. Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no
/// `JavaHash`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BoundEnum {
	ASSIGN,
	USE,
}

impl JavaEnum for BoundEnum {
	const VALUES: &'static [Self] = &[BoundEnum::ASSIGN, BoundEnum::USE];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl BoundEnum {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			BoundEnum::ASSIGN => "ASSIGN",
			BoundEnum::USE => "USE",
		}
	}

	/// Java `Enum.toString()` (not overridden in BoundEnum, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

crate::java_to_string_no_cx!(BoundEnum);
