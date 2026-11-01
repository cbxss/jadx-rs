// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/InvokeType.java

use crate::java::util::JavaEnum;
use crate::java::JStr;

/// Java `enum InvokeType`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InvokeType {
	STATIC,
	DIRECT,
	VIRTUAL,
	INTERFACE,
	SUPER,
	POLYMORPHIC,
	CUSTOM,
	CUSTOM_RAW,
}

impl JavaEnum for InvokeType {
	/// Java `InvokeType.values()` (declaration order).
	const VALUES: &'static [Self] = &[
		InvokeType::STATIC,
		InvokeType::DIRECT,
		InvokeType::VIRTUAL,
		InvokeType::INTERFACE,
		InvokeType::SUPER,
		InvokeType::POLYMORPHIC,
		InvokeType::CUSTOM,
		InvokeType::CUSTOM_RAW,
	];

	/// Java `Enum.ordinal()`.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl InvokeType {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			InvokeType::STATIC => "STATIC",
			InvokeType::DIRECT => "DIRECT",
			InvokeType::VIRTUAL => "VIRTUAL",
			InvokeType::INTERFACE => "INTERFACE",
			InvokeType::SUPER => "SUPER",
			InvokeType::POLYMORPHIC => "POLYMORPHIC",
			InvokeType::CUSTOM => "CUSTOM",
			InvokeType::CUSTOM_RAW => "CUSTOM_RAW",
		}
	}

	/// Java `Enum.toString()` (not overridden in InvokeType, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

crate::java_to_string_no_cx!(InvokeType);
