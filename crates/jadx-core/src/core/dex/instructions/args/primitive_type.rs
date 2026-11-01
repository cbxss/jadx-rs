// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/args/PrimitiveType.java

use std::sync::LazyLock;

use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::java::jstr::JStr;
use crate::java::util::JavaEnum;

/// Java `enum PrimitiveType`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum PrimitiveType {
	BOOLEAN,
	CHAR,
	BYTE,
	SHORT,
	INT,
	FLOAT,
	LONG,
	DOUBLE,
	OBJECT,
	ARRAY,
	VOID,
}

/// Constructor argument `boxType` per constant, in declaration order, computed once (Java captures
/// one `ArgType` reference per constant at enum init).
static BOX_TYPES: LazyLock<[Option<ArgType>; 11]> = LazyLock::new(|| {
	[
		Some(arg_type::object(&JStr::from("java.lang.Boolean"))),
		Some(arg_type::object(&JStr::from("java.lang.Character"))),
		Some(arg_type::object(&JStr::from("java.lang.Byte"))),
		Some(arg_type::object(&JStr::from("java.lang.Short"))),
		Some(arg_type::object(&JStr::from("java.lang.Integer"))),
		Some(arg_type::object(&JStr::from("java.lang.Float"))),
		Some(arg_type::object(&JStr::from("java.lang.Long"))),
		Some(arg_type::object(&JStr::from("java.lang.Double"))),
		// JAVA: ArgType.OBJECT read while still null (ArgType initializes first)
		None,
		// JAVA: ArgType.OBJECT_ARRAY read while still null (ArgType initializes first)
		None,
		Some(arg_type::object(&JStr::from("java.lang.Void"))),
	]
});

impl PrimitiveType {
	/// Java `PrimitiveType.values()` (declaration order).
	pub const VALUES: [PrimitiveType; 11] = [
		PrimitiveType::BOOLEAN,
		PrimitiveType::CHAR,
		PrimitiveType::BYTE,
		PrimitiveType::SHORT,
		PrimitiveType::INT,
		PrimitiveType::FLOAT,
		PrimitiveType::LONG,
		PrimitiveType::DOUBLE,
		PrimitiveType::OBJECT,
		PrimitiveType::ARRAY,
		PrimitiveType::VOID,
	];

	/// Java `Enum.name()`.
	pub fn name(&self) -> JStr {
		JStr::from(match self {
			PrimitiveType::BOOLEAN => "BOOLEAN",
			PrimitiveType::CHAR => "CHAR",
			PrimitiveType::BYTE => "BYTE",
			PrimitiveType::SHORT => "SHORT",
			PrimitiveType::INT => "INT",
			PrimitiveType::FLOAT => "FLOAT",
			PrimitiveType::LONG => "LONG",
			PrimitiveType::DOUBLE => "DOUBLE",
			PrimitiveType::OBJECT => "OBJECT",
			PrimitiveType::ARRAY => "ARRAY",
			PrimitiveType::VOID => "VOID",
		})
	}

	// Java `Enum.ordinal()` is `JavaEnum::ordinal` (usize); callers needing Java `int` cast.

	/// Constructor argument `shortName` (OWNERSHIP.tsv field `shortName: JStr`), stored as a
	/// per-variant constant instead of a field; `get_short_name` wraps it in a `JStr`.
	fn short_name_str(&self) -> &'static str {
		match self {
			PrimitiveType::BOOLEAN => "Z",
			PrimitiveType::CHAR => "C",
			PrimitiveType::BYTE => "B",
			PrimitiveType::SHORT => "S",
			PrimitiveType::INT => "I",
			PrimitiveType::FLOAT => "F",
			PrimitiveType::LONG => "J",
			PrimitiveType::DOUBLE => "D",
			PrimitiveType::OBJECT => "L",
			PrimitiveType::ARRAY => "[",
			PrimitiveType::VOID => "V",
		}
	}

	/// Constructor argument `longName` (OWNERSHIP.tsv field `longName: JStr`), stored as a
	/// per-variant constant instead of a field; `get_long_name` wraps it in a `JStr`.
	fn long_name_str(&self) -> &'static str {
		match self {
			PrimitiveType::BOOLEAN => "boolean",
			PrimitiveType::CHAR => "char",
			PrimitiveType::BYTE => "byte",
			PrimitiveType::SHORT => "short",
			PrimitiveType::INT => "int",
			PrimitiveType::FLOAT => "float",
			PrimitiveType::LONG => "long",
			PrimitiveType::DOUBLE => "double",
			PrimitiveType::OBJECT => "OBJECT",
			PrimitiveType::ARRAY => "ARRAY",
			PrimitiveType::VOID => "void",
		}
	}

	pub fn get_short_name(&self) -> JStr {
		JStr::from(self.short_name_str())
	}

	pub fn get_long_name(&self) -> JStr {
		JStr::from(self.long_name_str())
	}

	/// Java `getBoxType()`: returns the reference captured during enum construction.
	/// `None` for OBJECT/ARRAY: ArgType always initializes first, so `ArgType.OBJECT` /
	/// `ArgType.OBJECT_ARRAY` are still null when the enum constants are built (PORTING.md
	/// resolved question 7; OWNERSHIP.tsv PrimitiveType.boxType override).
	pub fn get_box_type(&self) -> Option<ArgType> {
		BOX_TYPES[*self as usize].clone()
	}

	/// Java `toString()`: returns `longName`.
	pub fn to_jstring(&self) -> JStr {
		self.get_long_name()
	}

	pub fn is_object_or_array(&self) -> bool {
		*self == PrimitiveType::OBJECT || *self == PrimitiveType::ARRAY
	}
}

impl JavaEnum for PrimitiveType {
	const VALUES: &'static [Self] = &PrimitiveType::VALUES;

	/// Java `Enum.ordinal()`.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl std::fmt::Display for PrimitiveType {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
