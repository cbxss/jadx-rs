// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/annotations/EncodedType.java

use jadx_java::java::jstr::JStr;
use jadx_java::java::util::JavaEnum;

/// Java `enum EncodedType`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum EncodedType {
	ENCODED_NULL,
	ENCODED_BOOLEAN,
	ENCODED_BYTE,
	ENCODED_SHORT,
	ENCODED_CHAR,
	ENCODED_INT,
	ENCODED_LONG,
	ENCODED_FLOAT,
	ENCODED_DOUBLE,
	ENCODED_STRING,
	ENCODED_TYPE,
	ENCODED_ENUM,
	ENCODED_FIELD,
	ENCODED_METHOD,
	ENCODED_METHOD_TYPE,
	ENCODED_METHOD_HANDLE,
	ENCODED_ARRAY,
	ENCODED_ANNOTATION,
}

impl JavaEnum for EncodedType {
	const VALUES: &'static [Self] = &[
		EncodedType::ENCODED_NULL,
		EncodedType::ENCODED_BOOLEAN,
		EncodedType::ENCODED_BYTE,
		EncodedType::ENCODED_SHORT,
		EncodedType::ENCODED_CHAR,
		EncodedType::ENCODED_INT,
		EncodedType::ENCODED_LONG,
		EncodedType::ENCODED_FLOAT,
		EncodedType::ENCODED_DOUBLE,
		EncodedType::ENCODED_STRING,
		EncodedType::ENCODED_TYPE,
		EncodedType::ENCODED_ENUM,
		EncodedType::ENCODED_FIELD,
		EncodedType::ENCODED_METHOD,
		EncodedType::ENCODED_METHOD_TYPE,
		EncodedType::ENCODED_METHOD_HANDLE,
		EncodedType::ENCODED_ARRAY,
		EncodedType::ENCODED_ANNOTATION,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl EncodedType {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			EncodedType::ENCODED_NULL => "ENCODED_NULL",
			EncodedType::ENCODED_BOOLEAN => "ENCODED_BOOLEAN",
			EncodedType::ENCODED_BYTE => "ENCODED_BYTE",
			EncodedType::ENCODED_SHORT => "ENCODED_SHORT",
			EncodedType::ENCODED_CHAR => "ENCODED_CHAR",
			EncodedType::ENCODED_INT => "ENCODED_INT",
			EncodedType::ENCODED_LONG => "ENCODED_LONG",
			EncodedType::ENCODED_FLOAT => "ENCODED_FLOAT",
			EncodedType::ENCODED_DOUBLE => "ENCODED_DOUBLE",
			EncodedType::ENCODED_STRING => "ENCODED_STRING",
			EncodedType::ENCODED_TYPE => "ENCODED_TYPE",
			EncodedType::ENCODED_ENUM => "ENCODED_ENUM",
			EncodedType::ENCODED_FIELD => "ENCODED_FIELD",
			EncodedType::ENCODED_METHOD => "ENCODED_METHOD",
			EncodedType::ENCODED_METHOD_TYPE => "ENCODED_METHOD_TYPE",
			EncodedType::ENCODED_METHOD_HANDLE => "ENCODED_METHOD_HANDLE",
			EncodedType::ENCODED_ARRAY => "ENCODED_ARRAY",
			EncodedType::ENCODED_ANNOTATION => "ENCODED_ANNOTATION",
		}
	}

	/// Java `Enum.toString()` (not overridden in EncodedType, so it equals `name()`).
	pub fn to_jstring(&self) -> JStr {
		JStr::from(self.name())
	}
}
