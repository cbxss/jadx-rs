// Ported from jadx-core/src/main/java/jadx/api/CommentsLevel.java

use crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;
use crate::jthrow;

/// Java `enum CommentsLevel`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum CommentsLevel {
	NONE,
	USER_ONLY,
	ERROR,
	WARN,
	INFO,
	DEBUG,
}

impl JavaEnum for CommentsLevel {
	const VALUES: &'static [Self] = &[
		CommentsLevel::NONE,
		CommentsLevel::USER_ONLY,
		CommentsLevel::ERROR,
		CommentsLevel::WARN,
		CommentsLevel::INFO,
		CommentsLevel::DEBUG,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl CommentsLevel {
	/// Java compiler-generated `CommentsLevel.valueOf(String)` (`Enum.valueOf`): exact constant-name
	/// lookup, no case folding; a miss throws `IllegalArgumentException` with the JDK message.
	pub fn value_of(name: JStr) -> CommentsLevel {
		for &e in Self::VALUES {
			if name == e.name() {
				return e;
			}
		}
		jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "No enum constant jadx.api.CommentsLevel.{}", name);
	}

	/// Java `public boolean filter(CommentsLevel limit)`.
	pub fn filter(self, limit: CommentsLevel) -> bool {
		self.ordinal() <= limit.ordinal()
	}

	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			CommentsLevel::NONE => "NONE",
			CommentsLevel::USER_ONLY => "USER_ONLY",
			CommentsLevel::ERROR => "ERROR",
			CommentsLevel::WARN => "WARN",
			CommentsLevel::INFO => "INFO",
			CommentsLevel::DEBUG => "DEBUG",
		}
	}

	/// Java `Enum.toString()` (not overridden in CommentsLevel, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}
