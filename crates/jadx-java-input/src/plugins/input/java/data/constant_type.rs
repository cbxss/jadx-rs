// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/ConstantType.java

use std::sync::LazyLock;

use jadx_java::java::exceptions::{self, ILLEGAL_ARGUMENT_EXCEPTION};
use jadx_java::java::lang::aget;
use jadx_java::java::util::JavaEnum;
use jadx_java::java::{JStr, JavaThrowable};

use crate::plugins::input::java::utils::java_class_parse_exception;

/// Java `enum ConstantType`. Equality is Java enum identity (`==`), i.e. variant equality.
/// Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`), so no `JavaHash` impl.
#[allow(non_camel_case_types, clippy::upper_case_acronyms)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConstantType {
	UTF8,
	INTEGER,
	FLOAT,
	LONG,
	DOUBLE,
	CLASS,
	STRING,
	FIELD_REF,
	METHOD_REF,
	INTERFACE_METHOD_REF,
	NAME_AND_TYPE,
	METHOD_HANDLE,
	METHOD_TYPE,
	DYNAMIC,
	INVOKE_DYNAMIC,
	MODULE,
	PACKAGE,
}

impl JavaEnum for ConstantType {
	const VALUES: &'static [Self] = &[
		ConstantType::UTF8,
		ConstantType::INTEGER,
		ConstantType::FLOAT,
		ConstantType::LONG,
		ConstantType::DOUBLE,
		ConstantType::CLASS,
		ConstantType::STRING,
		ConstantType::FIELD_REF,
		ConstantType::METHOD_REF,
		ConstantType::INTERFACE_METHOD_REF,
		ConstantType::NAME_AND_TYPE,
		ConstantType::METHOD_HANDLE,
		ConstantType::METHOD_TYPE,
		ConstantType::DYNAMIC,
		ConstantType::INVOKE_DYNAMIC,
		ConstantType::MODULE,
		ConstantType::PACKAGE,
	];

	fn ordinal(self) -> usize {
		self as usize
	}
}

/// `private static final ConstantType[] TAG_MAP` (built in the static initializer).
// JAVA: `ConstantType[]` with null holes -> `Vec<Option<ConstantType>>`.
static TAG_MAP: LazyLock<Vec<Option<ConstantType>>> = LazyLock::new(|| {
	let values = ConstantType::VALUES;
	let max_val = values
		.iter()
		.map(|v| v.get_tag() as i32)
		.max()
		.unwrap_or_else(|| {
			exceptions::throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "Empty ConstantType enum"))
		});

	let mut map: Vec<Option<ConstantType>> = vec![None; (max_val + 1) as usize];
	for &value in values {
		map[value.get_tag() as usize] = Some(value);
	}
	map
});

impl ConstantType {
	/// `public static ConstantType getTypeByTag(int tag)`.
	pub fn get_type_by_tag(tag: i32) -> ConstantType {
		// JAVA: `TAG_MAP[tag]` (ConstantType.java:43), an array: out of range (either direction)
		// throws ArrayIndexOutOfBoundsException.
		let r#type = *aget(&TAG_MAP[..], tag);
		match r#type {
			Some(t) => t,
			None => exceptions::throw(java_class_parse_exception::new_string(JStr::from(format!(
				"Unknown constant pool tag: {}",
				tag
			)))),
		}
	}

	/// `public byte getTag()`.
	pub fn get_tag(self) -> i8 {
		// JAVA: the constructor stores `(byte) tag`; every tag fits in a byte.
		match self {
			ConstantType::UTF8 => 1,
			ConstantType::INTEGER => 3,
			ConstantType::FLOAT => 4,
			ConstantType::LONG => 5,
			ConstantType::DOUBLE => 6,
			ConstantType::CLASS => 7,
			ConstantType::STRING => 8,
			ConstantType::FIELD_REF => 9,
			ConstantType::METHOD_REF => 10,
			ConstantType::INTERFACE_METHOD_REF => 11,
			ConstantType::NAME_AND_TYPE => 12,
			ConstantType::METHOD_HANDLE => 15,
			ConstantType::METHOD_TYPE => 16,
			ConstantType::DYNAMIC => 17,
			ConstantType::INVOKE_DYNAMIC => 18,
			ConstantType::MODULE => 19,
			ConstantType::PACKAGE => 20,
		}
	}

	/// `public int getDataSize()`.
	pub fn get_data_size(self) -> i32 {
		match self {
			ConstantType::UTF8 => -1,
			ConstantType::INTEGER => 4,
			ConstantType::FLOAT => 4,
			ConstantType::LONG => 8,
			ConstantType::DOUBLE => 8,
			ConstantType::CLASS => 2,
			ConstantType::STRING => 2,
			ConstantType::FIELD_REF => 4,
			ConstantType::METHOD_REF => 4,
			ConstantType::INTERFACE_METHOD_REF => 4,
			ConstantType::NAME_AND_TYPE => 4,
			ConstantType::METHOD_HANDLE => 3,
			ConstantType::METHOD_TYPE => 2,
			ConstantType::DYNAMIC => 4,
			ConstantType::INVOKE_DYNAMIC => 4,
			ConstantType::MODULE => 2,
			ConstantType::PACKAGE => 2,
		}
	}

	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			ConstantType::UTF8 => "UTF8",
			ConstantType::INTEGER => "INTEGER",
			ConstantType::FLOAT => "FLOAT",
			ConstantType::LONG => "LONG",
			ConstantType::DOUBLE => "DOUBLE",
			ConstantType::CLASS => "CLASS",
			ConstantType::STRING => "STRING",
			ConstantType::FIELD_REF => "FIELD_REF",
			ConstantType::METHOD_REF => "METHOD_REF",
			ConstantType::INTERFACE_METHOD_REF => "INTERFACE_METHOD_REF",
			ConstantType::NAME_AND_TYPE => "NAME_AND_TYPE",
			ConstantType::METHOD_HANDLE => "METHOD_HANDLE",
			ConstantType::METHOD_TYPE => "METHOD_TYPE",
			ConstantType::DYNAMIC => "DYNAMIC",
			ConstantType::INVOKE_DYNAMIC => "INVOKE_DYNAMIC",
			ConstantType::MODULE => "MODULE",
			ConstantType::PACKAGE => "PACKAGE",
		}
	}

	/// Java `Enum.toString()` (not overridden here, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

jadx_core::java_to_string_no_cx!(ConstantType);
