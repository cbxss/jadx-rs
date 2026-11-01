// Ported from jadx-core/src/main/java/jadx/api/resources/ResourceContentType.java

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `public enum ResourceContentType`. Equality is Java enum identity (`==`), i.e. variant
/// equality. Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash`.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ResourceContentType {
	CONTENT_TEXT,
	CONTENT_BINARY,
	CONTENT_NONE,
	CONTENT_UNKNOWN,
}

impl JavaEnum for ResourceContentType {
	const VALUES: &'static [Self] = &[
		ResourceContentType::CONTENT_TEXT,
		ResourceContentType::CONTENT_BINARY,
		ResourceContentType::CONTENT_NONE,
		ResourceContentType::CONTENT_UNKNOWN,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl ResourceContentType {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			ResourceContentType::CONTENT_TEXT => "CONTENT_TEXT",
			ResourceContentType::CONTENT_BINARY => "CONTENT_BINARY",
			ResourceContentType::CONTENT_NONE => "CONTENT_NONE",
			ResourceContentType::CONTENT_UNKNOWN => "CONTENT_UNKNOWN",
		}
	}

	/// Java `Enum.toString()` (not overridden in ResourceContentType, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}
