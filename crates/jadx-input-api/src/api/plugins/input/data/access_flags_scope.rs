// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/AccessFlagsScope.java

use jadx_java::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use jadx_java::java::jstr::JStr;
use jadx_java::java::util::JavaEnum;

/// Java `enum AccessFlagsScope`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AccessFlagsScope {
	CLASS,
	FIELD,
	METHOD,
}

impl JavaEnum for AccessFlagsScope {
	const VALUES: &'static [Self] = &[
		AccessFlagsScope::CLASS,
		AccessFlagsScope::FIELD,
		AccessFlagsScope::METHOD,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl AccessFlagsScope {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			AccessFlagsScope::CLASS => "CLASS",
			AccessFlagsScope::FIELD => "FIELD",
			AccessFlagsScope::METHOD => "METHOD",
		}
	}

	/// Java `Enum.toString()` (not overridden in AccessFlagsScope, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}

	/// Java compiler-generated `AccessFlagsScope.valueOf(String)` (`Enum.valueOf`): exact
	/// constant-name lookup, no case folding; a miss throws `IllegalArgumentException` with the JDK
	/// message. (A null name would be an NPE in Java; `JStr` is never null here.)
	pub fn value_of(name: JStr) -> AccessFlagsScope {
		for &e in Self::VALUES {
			if name == e.name() {
				return e;
			}
		}
		jadx_java::jthrow!(
			ILLEGAL_ARGUMENT_EXCEPTION,
			"No enum constant jadx.api.plugins.input.data.AccessFlagsScope.{}",
			name
		);
	}
}
