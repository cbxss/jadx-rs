// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/stack/StackValueType.java

use jadx_java::java::util::JavaEnum;
use jadx_java::java::JStr;

/// Java `enum StackValueType`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[allow(non_camel_case_types, clippy::upper_case_acronyms)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StackValueType {
	/// int, float, etc
	NARROW,
	/// long, double
	WIDE,
}

impl JavaEnum for StackValueType {
	const VALUES: &'static [Self] = &[StackValueType::NARROW, StackValueType::WIDE];

	fn ordinal(self) -> usize {
		self as usize
	}
}

impl StackValueType {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			StackValueType::NARROW => "NARROW",
			StackValueType::WIDE => "WIDE",
		}
	}

	/// Java `Enum.toString()` (not overridden here, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

jadx_core::java_to_string_no_cx!(StackValueType);
