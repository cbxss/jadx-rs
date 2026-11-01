// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeCompareEnum.java

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `enum TypeCompareEnum`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum TypeCompareEnum {
	EQUAL,
	NARROW,
	NARROW_BY_GENERIC, // same basic type with generic
	WIDER,
	WIDER_BY_GENERIC, // same basic type without generic
	CONFLICT,
	CONFLICT_BY_GENERIC, // same basic type, conflict in generics
	UNKNOWN,
}

impl JavaEnum for TypeCompareEnum {
	/// Java `TypeCompareEnum.values()` (declaration order).
	const VALUES: &'static [Self] = &[
		TypeCompareEnum::EQUAL,
		TypeCompareEnum::NARROW,
		TypeCompareEnum::NARROW_BY_GENERIC,
		TypeCompareEnum::WIDER,
		TypeCompareEnum::WIDER_BY_GENERIC,
		TypeCompareEnum::CONFLICT,
		TypeCompareEnum::CONFLICT_BY_GENERIC,
		TypeCompareEnum::UNKNOWN,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl TypeCompareEnum {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			TypeCompareEnum::EQUAL => "EQUAL",
			TypeCompareEnum::NARROW => "NARROW",
			TypeCompareEnum::NARROW_BY_GENERIC => "NARROW_BY_GENERIC",
			TypeCompareEnum::WIDER => "WIDER",
			TypeCompareEnum::WIDER_BY_GENERIC => "WIDER_BY_GENERIC",
			TypeCompareEnum::CONFLICT => "CONFLICT",
			TypeCompareEnum::CONFLICT_BY_GENERIC => "CONFLICT_BY_GENERIC",
			TypeCompareEnum::UNKNOWN => "UNKNOWN",
		}
	}

	/// Java `Enum.toString()` (not overridden in TypeCompareEnum, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}

	pub fn invert(self) -> TypeCompareEnum {
		match self {
			TypeCompareEnum::NARROW => TypeCompareEnum::WIDER,

			TypeCompareEnum::NARROW_BY_GENERIC => TypeCompareEnum::WIDER_BY_GENERIC,

			TypeCompareEnum::WIDER => TypeCompareEnum::NARROW,

			TypeCompareEnum::WIDER_BY_GENERIC => TypeCompareEnum::NARROW_BY_GENERIC,

			TypeCompareEnum::CONFLICT
			| TypeCompareEnum::CONFLICT_BY_GENERIC
			| TypeCompareEnum::EQUAL
			| TypeCompareEnum::UNKNOWN => self,
		}
	}

	pub fn is_equal(self) -> bool {
		self == TypeCompareEnum::EQUAL
	}

	pub fn is_wider(self) -> bool {
		self == TypeCompareEnum::WIDER || self == TypeCompareEnum::WIDER_BY_GENERIC
	}

	pub fn is_wider_or_equal(self) -> bool {
		self.is_equal() || self.is_wider()
	}

	pub fn is_narrow(self) -> bool {
		self == TypeCompareEnum::NARROW || self == TypeCompareEnum::NARROW_BY_GENERIC
	}

	pub fn is_narrow_or_equal(self) -> bool {
		self.is_equal() || self.is_narrow()
	}

	pub fn is_conflict(self) -> bool {
		self == TypeCompareEnum::CONFLICT || self == TypeCompareEnum::CONFLICT_BY_GENERIC
	}
}
