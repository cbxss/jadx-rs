// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/ArithOp.java

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `public enum ArithOp`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArithOp {
	ADD,
	SUB,
	MUL,
	DIV,
	REM,

	AND,
	OR,
	XOR,

	SHL,
	SHR,
	USHR,
}

impl JavaEnum for ArithOp {
	const VALUES: &'static [Self] = &[
		ArithOp::ADD,
		ArithOp::SUB,
		ArithOp::MUL,
		ArithOp::DIV,
		ArithOp::REM,
		ArithOp::AND,
		ArithOp::OR,
		ArithOp::XOR,
		ArithOp::SHL,
		ArithOp::SHR,
		ArithOp::USHR,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl ArithOp {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			ArithOp::ADD => "ADD",
			ArithOp::SUB => "SUB",
			ArithOp::MUL => "MUL",
			ArithOp::DIV => "DIV",
			ArithOp::REM => "REM",
			ArithOp::AND => "AND",
			ArithOp::OR => "OR",
			ArithOp::XOR => "XOR",
			ArithOp::SHL => "SHL",
			ArithOp::SHR => "SHR",
			ArithOp::USHR => "USHR",
		}
	}

	/// Java `Enum.toString()` (not overridden in ArithOp, so it equals `name()`).
	pub fn to_jstring(&self) -> JStr {
		JStr::from(self.name())
	}

	/// Java `private final String symbol` — constructor argument per constant. Constant field
	/// values → `match` accessor (JStr is not const-constructible).
	fn symbol_str(self) -> &'static str {
		match self {
			ArithOp::ADD => "+",
			ArithOp::SUB => "-",
			ArithOp::MUL => "*",
			ArithOp::DIV => "/",
			ArithOp::REM => "%",
			ArithOp::AND => "&",
			ArithOp::OR => "|",
			ArithOp::XOR => "^",
			ArithOp::SHL => "<<",
			ArithOp::SHR => ">>",
			ArithOp::USHR => ">>>",
		}
	}

	/// Java `public String getSymbol()`.
	pub fn get_symbol(self) -> JStr {
		JStr::from(self.symbol_str())
	}

	/// Java `public boolean isBitOp()`.
	pub fn is_bit_op(self) -> bool {
		match self {
			ArithOp::AND | ArithOp::OR | ArithOp::XOR => true,
			_ => false,
		}
	}
}

crate::java_to_string_no_cx!(ArithOp);
