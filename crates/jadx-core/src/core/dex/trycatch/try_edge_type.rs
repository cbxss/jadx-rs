// Ported from jadx-core/src/main/java/jadx/core/dex/trycatch/TryEdgeType.java

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `enum TryEdgeType`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TryEdgeType {
	TRUE_FALLTHROUGH,
	PREMATURE_EXIT,
	LOOP_EXIT,
	HANDLER,
}

impl JavaEnum for TryEdgeType {
	const VALUES: &'static [Self] = &[
		TryEdgeType::TRUE_FALLTHROUGH,
		TryEdgeType::PREMATURE_EXIT,
		TryEdgeType::LOOP_EXIT,
		TryEdgeType::HANDLER,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl TryEdgeType {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			TryEdgeType::TRUE_FALLTHROUGH => "TRUE_FALLTHROUGH",
			TryEdgeType::PREMATURE_EXIT => "PREMATURE_EXIT",
			TryEdgeType::LOOP_EXIT => "LOOP_EXIT",
			TryEdgeType::HANDLER => "HANDLER",
		}
	}

	/// Java `Enum.toString()` (not overridden in TryEdgeType, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

crate::java_to_string_no_cx!(TryEdgeType);
