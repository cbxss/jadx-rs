// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/InsnType.java

use std::fmt;

use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `enum InsnType`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum InsnType {
	CONST,
	CONST_STR,
	CONST_CLASS,

	ARITH,
	NEG,
	NOT,

	MOVE,
	MOVE_MULTI,
	CAST,

	RETURN,
	GOTO,

	THROW,
	MOVE_EXCEPTION,

	CMP_L,
	CMP_G,
	IF,
	SWITCH,
	SWITCH_DATA,

	MONITOR_ENTER,
	MONITOR_EXIT,

	CHECK_CAST,
	INSTANCE_OF,

	ARRAY_LENGTH,
	FILL_ARRAY,
	FILL_ARRAY_DATA,
	FILLED_NEW_ARRAY,

	AGET,
	APUT,

	NEW_ARRAY,
	NEW_INSTANCE,

	IGET,
	IPUT,

	SGET,
	SPUT,

	INVOKE,
	MOVE_RESULT,

	// *** Additional instructions ***

	// replacement for removed instructions
	NOP,

	TERNARY,
	CONSTRUCTOR,

	BREAK,
	CONTINUE,

	// strings concatenation
	STR_CONCAT,

	// just generate one argument
	ONE_ARG,
	PHI,

	// fake insn to keep arguments which will be used in regions codegen
	REGION_ARG,

	// Java specific dynamic jump instructions
	JAVA_JSR,
	JAVA_RET,
}

impl JavaEnum for InsnType {
	/// Java `InsnType.values()` (declaration order).
	const VALUES: &'static [Self] = &[
		InsnType::CONST,
		InsnType::CONST_STR,
		InsnType::CONST_CLASS,
		InsnType::ARITH,
		InsnType::NEG,
		InsnType::NOT,
		InsnType::MOVE,
		InsnType::MOVE_MULTI,
		InsnType::CAST,
		InsnType::RETURN,
		InsnType::GOTO,
		InsnType::THROW,
		InsnType::MOVE_EXCEPTION,
		InsnType::CMP_L,
		InsnType::CMP_G,
		InsnType::IF,
		InsnType::SWITCH,
		InsnType::SWITCH_DATA,
		InsnType::MONITOR_ENTER,
		InsnType::MONITOR_EXIT,
		InsnType::CHECK_CAST,
		InsnType::INSTANCE_OF,
		InsnType::ARRAY_LENGTH,
		InsnType::FILL_ARRAY,
		InsnType::FILL_ARRAY_DATA,
		InsnType::FILLED_NEW_ARRAY,
		InsnType::AGET,
		InsnType::APUT,
		InsnType::NEW_ARRAY,
		InsnType::NEW_INSTANCE,
		InsnType::IGET,
		InsnType::IPUT,
		InsnType::SGET,
		InsnType::SPUT,
		InsnType::INVOKE,
		InsnType::MOVE_RESULT,
		InsnType::NOP,
		InsnType::TERNARY,
		InsnType::CONSTRUCTOR,
		InsnType::BREAK,
		InsnType::CONTINUE,
		InsnType::STR_CONCAT,
		InsnType::ONE_ARG,
		InsnType::PHI,
		InsnType::REGION_ARG,
		InsnType::JAVA_JSR,
		InsnType::JAVA_RET,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl InsnType {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			InsnType::CONST => "CONST",
			InsnType::CONST_STR => "CONST_STR",
			InsnType::CONST_CLASS => "CONST_CLASS",
			InsnType::ARITH => "ARITH",
			InsnType::NEG => "NEG",
			InsnType::NOT => "NOT",
			InsnType::MOVE => "MOVE",
			InsnType::MOVE_MULTI => "MOVE_MULTI",
			InsnType::CAST => "CAST",
			InsnType::RETURN => "RETURN",
			InsnType::GOTO => "GOTO",
			InsnType::THROW => "THROW",
			InsnType::MOVE_EXCEPTION => "MOVE_EXCEPTION",
			InsnType::CMP_L => "CMP_L",
			InsnType::CMP_G => "CMP_G",
			InsnType::IF => "IF",
			InsnType::SWITCH => "SWITCH",
			InsnType::SWITCH_DATA => "SWITCH_DATA",
			InsnType::MONITOR_ENTER => "MONITOR_ENTER",
			InsnType::MONITOR_EXIT => "MONITOR_EXIT",
			InsnType::CHECK_CAST => "CHECK_CAST",
			InsnType::INSTANCE_OF => "INSTANCE_OF",
			InsnType::ARRAY_LENGTH => "ARRAY_LENGTH",
			InsnType::FILL_ARRAY => "FILL_ARRAY",
			InsnType::FILL_ARRAY_DATA => "FILL_ARRAY_DATA",
			InsnType::FILLED_NEW_ARRAY => "FILLED_NEW_ARRAY",
			InsnType::AGET => "AGET",
			InsnType::APUT => "APUT",
			InsnType::NEW_ARRAY => "NEW_ARRAY",
			InsnType::NEW_INSTANCE => "NEW_INSTANCE",
			InsnType::IGET => "IGET",
			InsnType::IPUT => "IPUT",
			InsnType::SGET => "SGET",
			InsnType::SPUT => "SPUT",
			InsnType::INVOKE => "INVOKE",
			InsnType::MOVE_RESULT => "MOVE_RESULT",
			InsnType::NOP => "NOP",
			InsnType::TERNARY => "TERNARY",
			InsnType::CONSTRUCTOR => "CONSTRUCTOR",
			InsnType::BREAK => "BREAK",
			InsnType::CONTINUE => "CONTINUE",
			InsnType::STR_CONCAT => "STR_CONCAT",
			InsnType::ONE_ARG => "ONE_ARG",
			InsnType::PHI => "PHI",
			InsnType::REGION_ARG => "REGION_ARG",
			InsnType::JAVA_JSR => "JAVA_JSR",
			InsnType::JAVA_RET => "JAVA_RET",
		}
	}

	/// Java `Enum.toString()` (not overridden here, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

/// Java string concatenation / `StringBuilder.append(Object)` of an enum: `toString()`.
impl fmt::Display for InsnType {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
