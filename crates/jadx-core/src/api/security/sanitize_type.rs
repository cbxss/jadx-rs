// Ported from jadx-core/src/main/java/jadx/api/security/SanitizeType.java

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `enum SanitizeType`: supported string sanitize/escape types.
/// Equality is Java enum identity (`==`), i.e. variant equality. Java `hashCode` is
/// identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum SanitizeType {
	GRADLE_GROOVY,
	GRADLE_KOTLIN,
}

impl JavaEnum for SanitizeType {
	const VALUES: &'static [Self] = &[SanitizeType::GRADLE_GROOVY, SanitizeType::GRADLE_KOTLIN];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl SanitizeType {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			SanitizeType::GRADLE_GROOVY => "GRADLE_GROOVY",
			SanitizeType::GRADLE_KOTLIN => "GRADLE_KOTLIN",
		}
	}

	/// Java `Enum.toString()` (not overridden here, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

crate::java_to_string_no_cx!(SanitizeType);
