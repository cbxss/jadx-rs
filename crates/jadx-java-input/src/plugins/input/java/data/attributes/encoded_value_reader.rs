// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/EncodedValueReader.java

use jadx_input_api::api::plugins::input::data::annotations::annotation_visibility::AnnotationVisibility;
use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::impl_::jadx_field_ref::JadxFieldRef;
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::types::java_annotations_attr;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;
use crate::plugins::input::java::utils::java_class_parse_exception;

/// Java `public static EncodedValue read(JavaClassData clsData, DataReader reader)`.
pub fn read(cls_data: &JavaClassData, reader: &DataReader) -> EncodedValue {
	let const_pool = cls_data.get_const_pool_reader();
	let tag = reader.read_u1() as u16;
	match char::from_u32(tag as u32).unwrap_or('\u{0}') {
		'B' => EncodedValue::new(EncodedType::ENCODED_BYTE, EncodedVal::Byte(const_pool.get_int(reader.read_u2()) as i8)),
		'C' => EncodedValue::new(EncodedType::ENCODED_CHAR, EncodedVal::Char(const_pool.get_int(reader.read_u2()) as u16)),
		'D' => EncodedValue::new(EncodedType::ENCODED_DOUBLE, EncodedVal::Double(const_pool.get_double(reader.read_u2()))),
		'F' => EncodedValue::new(EncodedType::ENCODED_FLOAT, EncodedVal::Float(const_pool.get_float(reader.read_u2()))),
		'I' => EncodedValue::new(EncodedType::ENCODED_INT, EncodedVal::Int(const_pool.get_int(reader.read_u2()))),
		'J' => EncodedValue::new(EncodedType::ENCODED_LONG, EncodedVal::Long(const_pool.get_long(reader.read_u2()))),
		'S' => EncodedValue::new(EncodedType::ENCODED_SHORT, EncodedVal::Short(const_pool.get_int(reader.read_u2()) as i16)),
		'Z' => EncodedValue::new(EncodedType::ENCODED_BOOLEAN, EncodedVal::Bool(1 == const_pool.get_int(reader.read_u2()))),
		's' => EncodedValue::new(EncodedType::ENCODED_STRING, string_val(const_pool.get_utf8(reader.read_u2()))),

		'e' => {
			let cls = const_pool.get_utf8(reader.read_u2()).expect("NPE: enum class");
			let name = const_pool.get_utf8(reader.read_u2()).expect("NPE: enum name");
			let field_ref = JadxFieldRef::new_string_string_string(cls.clone(), name, cls);
			EncodedValue::new(EncodedType::ENCODED_ENUM, EncodedVal::Field(Shared::new(field_ref).upcast(|a| a as _)))
		}

		'c' => EncodedValue::new(
			EncodedType::ENCODED_TYPE,
			EncodedVal::Type(const_pool.get_utf8(reader.read_u2()).expect("NPE: class value")),
		),

		'@' => EncodedValue::new(
			EncodedType::ENCODED_ANNOTATION,
			EncodedVal::Annotation(
				Shared::new(java_annotations_attr::read_annotation(AnnotationVisibility::RUNTIME, cls_data, reader))
					.upcast(|a| a as _),
			),
		),

		'[' => {
			let len = reader.read_u2();
			let mut values: Vec<EncodedValue> = Vec::with_capacity(len as usize);
			for _ in 0..len {
				values.push(read(cls_data, reader));
			}
			EncodedValue::new(EncodedType::ENCODED_ARRAY, EncodedVal::Array(values))
		}

		_ => {
			let mut msg = jadx_java::java::JStrBuilder::new();
			msg.append_str("Unknown element value tag: ").append_char(tag);
			java_class_parse_exception::throw_new(msg.build())
		}
	}
}

/// A Java `String` stored as an `EncodedValue` value (`null` -> `EncodedVal::Null`).
fn string_val(s: Option<jadx_java::java::JStr>) -> EncodedVal {
	match s {
		Some(s) => EncodedVal::String(s),
		None => EncodedVal::Null,
	}
}
