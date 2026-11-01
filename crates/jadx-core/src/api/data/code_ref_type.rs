// Ported from jadx-core/src/main/java/jadx/api/data/CodeRefType.java

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `public enum CodeRefType`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum CodeRefType {
	MTH_ARG,
	VAR,
	CATCH,
	INSN,
}

impl JavaEnum for CodeRefType {
	const VALUES: &'static [Self] = &[
		CodeRefType::MTH_ARG,
		CodeRefType::VAR,
		CodeRefType::CATCH,
		CodeRefType::INSN,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl CodeRefType {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			CodeRefType::MTH_ARG => "MTH_ARG",
			CodeRefType::VAR => "VAR",
			CodeRefType::CATCH => "CATCH",
			CodeRefType::INSN => "INSN",
		}
	}

	/// Java `Enum.toString()` (not overridden in CodeRefType, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}
