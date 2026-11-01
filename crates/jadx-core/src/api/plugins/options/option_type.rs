// Ported from jadx-core/src/main/java/jadx/api/plugins/options/OptionType.java

use crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;
use crate::jthrow;

/// Java `public enum OptionType { STRING, NUMBER, BOOLEAN }`.
/// Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OptionType {
	STRING,
	NUMBER,
	BOOLEAN,
}

impl JavaEnum for OptionType {
	const VALUES: &'static [Self] = &[OptionType::STRING, OptionType::NUMBER, OptionType::BOOLEAN];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl OptionType {
	/// Java compiler-generated `OptionType.valueOf(String)` (`Enum.valueOf`): exact constant-name
	/// lookup, no case folding; a miss throws `IllegalArgumentException` with the JDK message.
	pub fn value_of(name: JStr) -> OptionType {
		for &e in Self::VALUES {
			if name == e.name() {
				return e;
			}
		}
		jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "No enum constant jadx.api.plugins.options.OptionType.{}", name);
	}

	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			OptionType::STRING => "STRING",
			OptionType::NUMBER => "NUMBER",
			OptionType::BOOLEAN => "BOOLEAN",
		}
	}

	/// Java `Enum.toString()` (not overridden in OptionType, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}
