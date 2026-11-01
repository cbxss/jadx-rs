// Ported from jadx-core/src/main/java/jadx/api/args/IntegerFormat.java

use crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;
use crate::jthrow;

/// Java `enum IntegerFormat`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IntegerFormat {
	AUTO,
	DECIMAL,
	HEXADECIMAL,
}

impl JavaEnum for IntegerFormat {
	const VALUES: &'static [Self] = &[
		IntegerFormat::AUTO,
		IntegerFormat::DECIMAL,
		IntegerFormat::HEXADECIMAL,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl IntegerFormat {
	/// Java compiler-generated `IntegerFormat.valueOf(String)` (`Enum.valueOf`): exact constant-name
	/// lookup, no case folding; a miss throws `IllegalArgumentException` with the JDK message.
	pub fn value_of(name: JStr) -> IntegerFormat {
		for &e in Self::VALUES {
			if name == e.name() {
				return e;
			}
		}
		jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "No enum constant jadx.api.args.IntegerFormat.{}", name);
	}

	/// Java `public boolean isHexadecimal()`.
	pub fn is_hexadecimal(self) -> bool {
		self == IntegerFormat::HEXADECIMAL
	}

	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			IntegerFormat::AUTO => "AUTO",
			IntegerFormat::DECIMAL => "DECIMAL",
			IntegerFormat::HEXADECIMAL => "HEXADECIMAL",
		}
	}

	/// Java `Enum.toString()` (not overridden in IntegerFormat, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

crate::java_to_string_no_cx!(IntegerFormat);
