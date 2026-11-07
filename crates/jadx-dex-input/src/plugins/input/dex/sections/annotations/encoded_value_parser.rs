// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/annotations/EncodedValueParser.java

//! `public class EncodedValueParser`: only static members, ported as free functions.

use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_java::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use jadx_java::java::fmt::int_to_hex_string;
use jadx_java::java::JList;
use jadx_java::jthrow;
use jadx_java::shared::Shared;

use crate::plugins::input::dex::dex_exception::DEX_EXCEPTION;
use crate::plugins::input::dex::sections::annotations::annotations_parser;
use crate::plugins::input::dex::sections::section_reader::SectionReader;

const ENCODED_BYTE: i32 = 0x00;
const ENCODED_SHORT: i32 = 0x02;
const ENCODED_CHAR: i32 = 0x03;
const ENCODED_INT: i32 = 0x04;
const ENCODED_LONG: i32 = 0x06;
const ENCODED_FLOAT: i32 = 0x10;
const ENCODED_DOUBLE: i32 = 0x11;
const ENCODED_METHOD_TYPE: i32 = 0x15;
const ENCODED_METHOD_HANDLE: i32 = 0x16;
const ENCODED_STRING: i32 = 0x17;
const ENCODED_TYPE: i32 = 0x18;
const ENCODED_FIELD: i32 = 0x19;
const ENCODED_ENUM: i32 = 0x1b;
const ENCODED_METHOD: i32 = 0x1a;
const ENCODED_ARRAY: i32 = 0x1c;
const ENCODED_ANNOTATION: i32 = 0x1d;
const ENCODED_NULL: i32 = 0x1e;
const ENCODED_BOOLEAN: i32 = 0x1f;

/// Java `static EncodedValue parseValue(SectionReader in, SectionReader ext)` (package-private).
pub(crate) fn parse_value(in_: &mut SectionReader, ext: &mut SectionReader) -> EncodedValue {
	let arg_and_type = in_.read_u_byte();
	let type_ = arg_and_type & 0x1F;
	let arg = (arg_and_type & 0xE0) >> 5;
	let size = arg.wrapping_add(1);

	match type_ {
		ENCODED_NULL => EncodedValue::null(),

		ENCODED_BOOLEAN => EncodedValue::new(EncodedType::ENCODED_BOOLEAN, EncodedVal::Bool(arg == 1)),
		ENCODED_BYTE => EncodedValue::new(EncodedType::ENCODED_BYTE, EncodedVal::Byte(in_.read_byte())),

		ENCODED_SHORT => EncodedValue::new(
			EncodedType::ENCODED_SHORT,
			EncodedVal::Short(parse_number_section_reader_int_boolean(in_, size, true) as i16),
		),
		ENCODED_CHAR => {
			EncodedValue::new(EncodedType::ENCODED_CHAR, EncodedVal::Char(parse_unsigned_int(in_, size) as u16))
		}
		ENCODED_INT => EncodedValue::new(
			EncodedType::ENCODED_INT,
			EncodedVal::Int(parse_number_section_reader_int_boolean(in_, size, true) as i32),
		),
		ENCODED_LONG => EncodedValue::new(
			EncodedType::ENCODED_LONG,
			EncodedVal::Long(parse_number_section_reader_int_boolean(in_, size, true)),
		),

		// JAVA: Float.intBitsToFloat((int) parseNumber(in, size, false, 4))
		ENCODED_FLOAT => EncodedValue::new(
			EncodedType::ENCODED_FLOAT,
			EncodedVal::Float(f32::from_bits(
				parse_number_section_reader_int_boolean_int(in_, size, false, 4) as i32 as u32,
			)),
		),
		// JAVA: Double.longBitsToDouble(parseNumber(in, size, false, 8))
		ENCODED_DOUBLE => EncodedValue::new(
			EncodedType::ENCODED_DOUBLE,
			EncodedVal::Double(f64::from_bits(parse_number_section_reader_int_boolean_int(in_, size, false, 8) as u64)),
		),

		ENCODED_STRING => {
			let idx = parse_unsigned_int(in_, size);
			// JAVA: ext.getString(..) is @Nullable (NO_INDEX); a null value is stored as Java null
			let value = match ext.get_string(idx) {
				Some(s) => EncodedVal::String(s),
				None => EncodedVal::Null,
			};
			EncodedValue::new(EncodedType::ENCODED_STRING, value)
		}

		ENCODED_TYPE => {
			let idx = parse_unsigned_int(in_, size);
			// JAVA: ext.getType(..) is @Nullable (NO_INDEX); a null value is stored as Java null
			let value = match ext.get_type(idx) {
				Some(s) => EncodedVal::Type(s),
				None => EncodedVal::Null,
			};
			EncodedValue::new(EncodedType::ENCODED_TYPE, value)
		}

		ENCODED_FIELD | ENCODED_ENUM => {
			let idx = parse_unsigned_int(in_, size);
			// IFieldRef is an identity interface: Shared<dyn IFieldRef> (guide rule 9, EncodedVal::Field)
			EncodedValue::new(EncodedType::ENCODED_FIELD, EncodedVal::Field(ext.get_field_ref(idx)))
		}

		ENCODED_ARRAY => EncodedValue::new(
			EncodedType::ENCODED_ARRAY,
			EncodedVal::Array(parse_encoded_array(in_, ext).into_items()),
		),

		ENCODED_ANNOTATION => EncodedValue::new(
			EncodedType::ENCODED_ANNOTATION,
			EncodedVal::Annotation(annotations_parser::read_annotation(in_, ext, false)),
		),

		ENCODED_METHOD => {
			let idx = parse_unsigned_int(in_, size);
			let method_ref = Shared::new(ext.get_method_ref(idx)).upcast(|a| a as _);
			EncodedValue::new(EncodedType::ENCODED_METHOD, EncodedVal::Method(method_ref))
		}

		ENCODED_METHOD_TYPE => {
			let idx = parse_unsigned_int(in_, size);
			EncodedValue::new(EncodedType::ENCODED_METHOD_TYPE, EncodedVal::MethodType(Box::new(ext.get_method_proto(idx))))
		}

		ENCODED_METHOD_HANDLE => {
			let idx = parse_unsigned_int(in_, size);
			// IMethodHandle is an identity interface: Shared<dyn IMethodHandle> (EncodedVal::MethodHandle)
			EncodedValue::new(EncodedType::ENCODED_METHOD_HANDLE, EncodedVal::MethodHandle(ext.get_method_handle(idx)))
		}

		_ => jthrow!(DEX_EXCEPTION, "Unknown encoded value type: 0x{}", int_to_hex_string(type_)),
	}
}

/// Java `public static List<EncodedValue> parseEncodedArray(SectionReader in, SectionReader ext)`.
pub fn parse_encoded_array(in_: &mut SectionReader, ext: &mut SectionReader) -> JList<EncodedValue> {
	let count = in_.read_uleb128();
	// JAVA: new ArrayList<>(count) throws for a negative capacity
	if count < 0 {
		jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Illegal Capacity: {}", count);
	}
	let mut values: JList<EncodedValue> = crate::plugins::input::dex::sections::annotations::annotations_parser::array_list_with_capacity(count);
	let mut i: i32 = 0;
	while i < count {
		values.add(parse_value(in_, ext));
		i += 1;
	}
	values
}

/// Java `private static int parseUnsignedInt(SectionReader in, int byteCount)`.
fn parse_unsigned_int(in_: &mut SectionReader, byte_count: i32) -> i32 {
	parse_number_section_reader_int_boolean_int(in_, byte_count, false, 0) as i32
}

/// Java `private static long parseNumber(SectionReader in, int byteCount, boolean isSignExtended)`.
fn parse_number_section_reader_int_boolean(in_: &mut SectionReader, byte_count: i32, is_sign_extended: bool) -> i64 {
	parse_number_section_reader_int_boolean_int(in_, byte_count, is_sign_extended, 0)
}

/// Java `private static long parseNumber(SectionReader in, int byteCount, boolean isSignExtended,
/// int fillOnRight)`.
fn parse_number_section_reader_int_boolean_int(
	in_: &mut SectionReader,
	byte_count: i32,
	is_sign_extended: bool,
	fill_on_right: i32,
) -> i64 {
	let mut result: i64 = 0;
	let mut last: i64 = 0;
	let mut i: i32 = 0;
	while i < byte_count {
		last = in_.read_u_byte() as i64;
		// JAVA: long shift, count masked to 6 bits
		result |= last.wrapping_shl(i.wrapping_mul(8) as u32);
		i += 1;
	}
	if fill_on_right != 0 {
		let mut i = byte_count;
		while i < fill_on_right {
			result = result.wrapping_shl(8);
			i += 1;
		}
	} else if is_sign_extended && (last & 0x80) != 0 {
		let mut i = byte_count;
		while i < 8 {
			result |= 0xFFi64.wrapping_shl(i.wrapping_mul(8) as u32);
			i += 1;
		}
	}
	result
}
