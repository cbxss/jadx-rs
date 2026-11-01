// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/args/PrimitiveType.java

use crate::core::dex::instructions::args::arg_type::ArgType;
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

	/// Java `Enum.ordinal()`.
	pub fn ordinal(&self) -> i32 {
		*self as i32
	}

	/// Constructor argument `shortName`.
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

	/// Constructor argument `longName`.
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
	pub fn get_box_type(&self) -> ArgType {
		// JAVA: ArgType-first initialization captures null for OBJECT/ARRAY; PrimitiveType-first
		// initialization fails in ArgType.java:208. OWNERSHIP.tsv currently requires non-null ArgType.
		todo!("PrimitiveType.java:4-23,34-35: needs shared Java circular class initialization and boxType nullability decision; see ArgType.java:25-43,206-208")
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

	fn ordinal(self) -> usize {
		self as usize
	}
}

impl std::fmt::Display for PrimitiveType {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
