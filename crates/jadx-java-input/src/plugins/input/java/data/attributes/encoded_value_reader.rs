// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/EncodedValueReader.java

use jadx_input_api::api::plugins::input::data::annotations::annotation_visibility::AnnotationVisibility;
use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::i_field_ref::IFieldRef;
use jadx_input_api::api::plugins::input::data::impl_::jadx_field_ref::JadxFieldRef;
use jadx_java::java::exceptions;
use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::types::java_annotations_attr::JavaAnnotationsAttr;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;
use crate::plugins::input::java::utils::java_class_parse_exception;

/// Java `public class EncodedValueReader` (only a static method; TYPES.tsv `value`, identity).
pub struct EncodedValueReader;

/// Wraps a Java `ConstPoolReader.getUtf8` result as an `EncodedVal` payload.
// JAVA: `getUtf8(0)` returns null, and `new EncodedValue(type, null)` keeps a null value with the
// given type; the null payload is `EncodedVal::Null` (the type tag stays as in Java).
fn utf8_val(value: Option<JStr>, wrap: fn(JStr) -> EncodedVal) -> EncodedVal {
	match value {
		Some(s) => wrap(s),
		None => EncodedVal::Null,
	}
}

impl EncodedValueReader {
	/// Java `public static EncodedValue read(JavaClassData clsData, DataReader reader)`.
	///
	/// Throws (unwinds) `JavaClassParseException` for an unknown element value tag.
	pub fn read(cls_data: &JavaClassData, reader: &mut DataReader) -> EncodedValue {
		let const_pool = cls_data.get_const_pool_reader();
		// JAVA: `(char) reader.readU1()`: readU1 is in 0..=0xFF, so the char is that code unit.
		let tag = reader.read_u1() as u16;
		match tag {
			// JAVA: `(byte) constPool.getInt(..)` narrowing cast -> `as i8`
			t if t == b'B' as u16 => EncodedValue::new(
				EncodedType::ENCODED_BYTE,
				EncodedVal::Byte(const_pool.get_int(reader.read_u2()) as i8),
			),
			// JAVA: `(char) constPool.getInt(..)` narrowing cast -> `as u16`
			t if t == b'C' as u16 => EncodedValue::new(
				EncodedType::ENCODED_CHAR,
				EncodedVal::Char(const_pool.get_int(reader.read_u2()) as u16),
			),
			t if t == b'D' as u16 => EncodedValue::new(
				EncodedType::ENCODED_DOUBLE,
				EncodedVal::Double(const_pool.get_double(reader.read_u2())),
			),
			t if t == b'F' as u16 => EncodedValue::new(
				EncodedType::ENCODED_FLOAT,
				EncodedVal::Float(const_pool.get_float(reader.read_u2())),
			),
			t if t == b'I' as u16 => {
				EncodedValue::new(EncodedType::ENCODED_INT, EncodedVal::Int(const_pool.get_int(reader.read_u2())))
			}
			t if t == b'J' as u16 => {
				EncodedValue::new(EncodedType::ENCODED_LONG, EncodedVal::Long(const_pool.get_long(reader.read_u2())))
			}
			// JAVA: `(short) constPool.getInt(..)` narrowing cast -> `as i16`
			t if t == b'S' as u16 => EncodedValue::new(
				EncodedType::ENCODED_SHORT,
				EncodedVal::Short(const_pool.get_int(reader.read_u2()) as i16),
			),
			t if t == b'Z' as u16 => EncodedValue::new(
				EncodedType::ENCODED_BOOLEAN,
				EncodedVal::Bool(1 == const_pool.get_int(reader.read_u2())),
			),
			t if t == b's' as u16 => EncodedValue::new(
				EncodedType::ENCODED_STRING,
				utf8_val(const_pool.get_utf8(reader.read_u2()), EncodedVal::String),
			),

			t if t == b'e' as u16 => {
				let cls = const_pool.get_utf8(reader.read_u2());
				let name = const_pool.get_utf8(reader.read_u2());
				// JAVA: `new JadxFieldRef(cls, name, cls)` just stores the values, nulls included
				// (utf8 index 0 -> null). `new_string_string_string` takes non-null `JStr`, so we
				// start from `new()` (all fields null) and set only the present values. The field
				// state ends up the same, and any NPE happens later at a getter, as in Java.
				let mut fr = JadxFieldRef::new();
				if let Some(c) = &cls {
					fr.set_parent_class_type(c.clone());
				}
				if let Some(n) = name {
					fr.set_name(n);
				}
				if let Some(c) = cls {
					fr.set_type(c);
				}
				// JAVA: ENCODED_ENUM holds an IFieldRef (identity interface) -> `EncodedVal::Field`
				let field_ref: Shared<dyn IFieldRef> = Shared::new(fr).upcast(|a| a as _);
				EncodedValue::new(EncodedType::ENCODED_ENUM, EncodedVal::Field(field_ref))
			}

			t if t == b'c' as u16 => EncodedValue::new(
				EncodedType::ENCODED_TYPE,
				utf8_val(const_pool.get_utf8(reader.read_u2()), EncodedVal::Type),
			),

			t if t == b'@' as u16 => {
				// JAVA: `readAnnotation` returns a `JadxAnnotation`, stored as the `Object` value;
				// `IAnnotation` is an identity interface -> `Shared<dyn IAnnotation>`.
				let annotation: Shared<dyn IAnnotation> = Shared::new(JavaAnnotationsAttr::read_annotation(
					AnnotationVisibility::RUNTIME,
					cls_data,
					reader,
				))
				.upcast(|a| a as _);
				EncodedValue::new(EncodedType::ENCODED_ANNOTATION, EncodedVal::Annotation(annotation))
			}

			t if t == b'[' as u16 => {
				let len = reader.read_u2();
				// JAVA: `new ArrayList<>(len)`: len comes from readU2, so it is in 0..=0xFFFF.
				let mut values: Vec<EncodedValue> = Vec::with_capacity(len as usize);
				for _i in 0..len {
					values.push(EncodedValueReader::read(cls_data, reader));
				}
				EncodedValue::new(EncodedType::ENCODED_ARRAY, EncodedVal::Array(values))
			}

			_ => {
				// JAVA: `"Unknown element value tag: " + tag` appends the char itself.
				let mut sb = JStrBuilder::new();
				sb.append_str("Unknown element value tag: ");
				sb.append_char(tag);
				exceptions::throw(java_class_parse_exception::new_string(sb.build()))
			}
		}
	}
}
