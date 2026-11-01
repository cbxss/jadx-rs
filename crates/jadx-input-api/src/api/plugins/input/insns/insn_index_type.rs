// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/insns/InsnIndexType.java

use jadx_java::java::jstr::JStr;
use jadx_java::java::util::JavaEnum;

/// Java `enum InsnIndexType`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum InsnIndexType {
	NONE,
	TYPE_REF,
	STRING_REF,
	FIELD_REF,
	METHOD_REF,
	CALL_SITE,
}

impl JavaEnum for InsnIndexType {
	const VALUES: &'static [Self] = &[
		InsnIndexType::NONE,
		InsnIndexType::TYPE_REF,
		InsnIndexType::STRING_REF,
		InsnIndexType::FIELD_REF,
		InsnIndexType::METHOD_REF,
		InsnIndexType::CALL_SITE,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl InsnIndexType {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			InsnIndexType::NONE => "NONE",
			InsnIndexType::TYPE_REF => "TYPE_REF",
			InsnIndexType::STRING_REF => "STRING_REF",
			InsnIndexType::FIELD_REF => "FIELD_REF",
			InsnIndexType::METHOD_REF => "METHOD_REF",
			InsnIndexType::CALL_SITE => "CALL_SITE",
		}
	}

	/// Java `Enum.toString()` (not overridden in InsnIndexType, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}
