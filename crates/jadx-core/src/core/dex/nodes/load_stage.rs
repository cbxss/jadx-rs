// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/LoadStage.java

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `enum LoadStage`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LoadStage {
	NONE,
	PROCESS_STAGE, // dependencies not yet loaded
	CODEGEN_STAGE, // all dependencies loaded
}

impl JavaEnum for LoadStage {
	const VALUES: &'static [Self] = &[LoadStage::NONE, LoadStage::PROCESS_STAGE, LoadStage::CODEGEN_STAGE];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl LoadStage {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			LoadStage::NONE => "NONE",
			LoadStage::PROCESS_STAGE => "PROCESS_STAGE",
			LoadStage::CODEGEN_STAGE => "CODEGEN_STAGE",
		}
	}

	/// Java `Enum.toString()` (not overridden in LoadStage, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}
