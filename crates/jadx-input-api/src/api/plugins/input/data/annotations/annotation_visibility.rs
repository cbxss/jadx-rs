// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/annotations/AnnotationVisibility.java

use jadx_java::java::jstr::JStr;
use jadx_java::java::util::JavaEnum;

/// Java `enum AnnotationVisibility`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnnotationVisibility {
	BUILD,
	RUNTIME,
	SYSTEM,
}

impl JavaEnum for AnnotationVisibility {
	const VALUES: &'static [Self] = &[
		AnnotationVisibility::BUILD,
		AnnotationVisibility::RUNTIME,
		AnnotationVisibility::SYSTEM,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl AnnotationVisibility {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			AnnotationVisibility::BUILD => "BUILD",
			AnnotationVisibility::RUNTIME => "RUNTIME",
			AnnotationVisibility::SYSTEM => "SYSTEM",
		}
	}

	/// Java `Enum.toString()` (not overridden in AnnotationVisibility, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}
