// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/IfOp.java

use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::java::exceptions::{throw, JavaThrowable};
use crate::java::util::JavaEnum;
use crate::java::{JStr, JStrBuilder};

/// Java `public enum IfOp`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum IfOp {
	EQ,
	NE,
	LT,
	LE,
	GT,
	GE,
}

impl JavaEnum for IfOp {
	const VALUES: &'static [Self] = &[IfOp::EQ, IfOp::NE, IfOp::LT, IfOp::LE, IfOp::GT, IfOp::GE];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl IfOp {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			IfOp::EQ => "EQ",
			IfOp::NE => "NE",
			IfOp::LT => "LT",
			IfOp::LE => "LE",
			IfOp::GT => "GT",
			IfOp::GE => "GE",
		}
	}

	/// Java `Enum.toString()` (not overridden in IfOp, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}

	/// Java `private final String symbol` — constructor argument per constant. Constant field
	/// values → `match` accessor (JStr is not const-constructible).
	fn symbol_str(self) -> &'static str {
		match self {
			IfOp::EQ => "==",
			IfOp::NE => "!=",
			IfOp::LT => "<",
			IfOp::LE => "<=",
			IfOp::GT => ">",
			IfOp::GE => ">=",
		}
	}

	/// Java `public String getSymbol()`.
	pub fn get_symbol(self) -> JStr {
		JStr::from(self.symbol_str())
	}

	/// Java `public IfOp invert()`.
	pub fn invert(self) -> IfOp {
		match self {
			IfOp::EQ => IfOp::NE,
			IfOp::NE => IfOp::EQ,

			IfOp::LT => IfOp::GE,
			IfOp::LE => IfOp::GT,

			IfOp::GT => IfOp::LE,
			IfOp::GE => IfOp::LT,

			// JAVA: default branch — unreachable, all six constants are matched above.
			#[allow(unreachable_patterns)]
			_ => {
				let mut message = JStrBuilder::new();
				message.append_str("Unknown if operations type: ");
				message.append_str(self.name());
				throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message.build()))
			}
		}
	}
}
