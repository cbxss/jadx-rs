// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/annotations/AnnotationsUtils.java

use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::i_field_ref::IFieldRef;
use jadx_input_api::api::plugins::input::data::i_method_handle::IMethodHandle;
use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_input_api::api::plugins::input::data::i_method_ref::IMethodRef;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

/// Java `public static <T> T getValue(IAnnotation ann, String name, EncodedType type, T defValue)`.
///
/// `ann` is an identity interface held as `Shared<dyn IAnnotation>` (PORTING.md item 9); the
/// `ann == null` branch is unreachable because callers pass the annotation they just iterated.
/// `T` is a Java reference type that may be `null`, so both the default and the result are
/// `Option<T>`. Overloaded: `get_value_i_annotation_string_encoded_type_t` (OVERLOADS.tsv).
///
/// The `(T) encodedValue.getValue()` cast erases `T` in Java; here `T` is bounded by the
/// Rust-only `EncodedValCast` trait (below), which performs the checked cast from `EncodedVal`.
pub fn get_value_i_annotation_string_encoded_type_t<T: EncodedValCast>(
	ann: &Shared<dyn IAnnotation>,
	name: &JStr,
	ty: EncodedType,
	def_value: Option<T>,
) -> Option<T> {
	// JAVA: ann == null unreachable — callers pass a non-null IAnnotation
	let ann_guard = ann.get();
	// JAVA: ann.getValues() == null unreachable — OWNERSHIP.tsv JadxAnnotation.values non-null
	if ann_guard.get_values().is_empty() {
		return def_value;
	}
	let encoded_value = match ann_guard.get_values().get(name) {
		Some(encoded_value) => encoded_value,
		None => return def_value,
	};
	if encoded_value.get_type() != ty {
		return def_value;
	}
	// JAVA: return (T) encodedValue.getValue();
	T::cast_encoded_val(encoded_value.get_value())
}

/// Rust-only helper for the erased `(T) encodedValue.getValue()` cast in `getValue(.., T defValue)`.
///
/// Java's `Object value` of an `EncodedValue` is the `EncodedVal` enum here; each implementor
/// extracts its own variant. `EncodedVal::Null` is Java `null` and yields `None`; any other
/// variant mismatch is the `ClassCastException` raised at the caller's use site in Java.
pub trait EncodedValCast: Sized {
	fn cast_encoded_val(value: &EncodedVal) -> Option<Self>;
}

fn class_cast_exception(value: &EncodedVal, target: &str) -> ! {
	panic!("ClassCastException: {} cannot be cast to {}", value.to_jstring(), target)
}

macro_rules! encoded_val_cast {
	($ty:ty, $target:literal, $($pat:pat => $e:expr),+ $(,)?) => {
		impl EncodedValCast for $ty {
			fn cast_encoded_val(value: &EncodedVal) -> Option<Self> {
				match value {
					EncodedVal::Null => None,
					$($pat => Some($e),)+
					#[allow(unreachable_patterns)]
					other => class_cast_exception(other, $target),
				}
			}
		}
	};
}

encoded_val_cast!(bool, "java.lang.Boolean", EncodedVal::Bool(v) => *v);
encoded_val_cast!(i8, "java.lang.Byte", EncodedVal::Byte(v) => *v);
encoded_val_cast!(i16, "java.lang.Short", EncodedVal::Short(v) => *v);
encoded_val_cast!(u16, "java.lang.Character", EncodedVal::Char(v) => *v);
encoded_val_cast!(i32, "java.lang.Integer", EncodedVal::Int(v) => *v);
encoded_val_cast!(i64, "java.lang.Long", EncodedVal::Long(v) => *v);
encoded_val_cast!(f32, "java.lang.Float", EncodedVal::Float(v) => *v);
encoded_val_cast!(f64, "java.lang.Double", EncodedVal::Double(v) => *v);
// JAVA: ENCODED_STRING and ENCODED_TYPE both hold a java.lang.String
encoded_val_cast!(JStr, "java.lang.String", EncodedVal::String(v) => v.clone(), EncodedVal::Type(v) => v.clone());
encoded_val_cast!(Shared<dyn IFieldRef>, "IFieldRef", EncodedVal::Field(v) => v.clone());
encoded_val_cast!(Shared<dyn IMethodRef>, "IMethodRef", EncodedVal::Method(v) => v.clone());
encoded_val_cast!(Shared<dyn IMethodHandle>, "IMethodHandle", EncodedVal::MethodHandle(v) => v.clone());
encoded_val_cast!(Vec<EncodedValue>, "java.util.List", EncodedVal::Array(v) => v.clone());
encoded_val_cast!(Shared<dyn IAnnotation>, "IAnnotation", EncodedVal::Annotation(v) => v.clone());

impl EncodedValCast for Box<dyn IMethodProto> {
	fn cast_encoded_val(value: &EncodedVal) -> Option<Self> {
		match value {
			EncodedVal::Null => None,
			// JAVA: reference copy; protos are immutable (EncodedVal::clone uses the same copy)
			EncodedVal::MethodType(_) => match value.clone() {
				EncodedVal::MethodType(v) => Some(v),
				_ => unreachable!(),
			},
			other => class_cast_exception(other, "IMethodProto"),
		}
	}
}

/// `T = Object`: the raw value, as in `getValue(ann, name, type)`.
impl EncodedValCast for EncodedVal {
	fn cast_encoded_val(value: &EncodedVal) -> Option<Self> {
		match value {
			EncodedVal::Null => None,
			other => Some(other.clone()),
		}
	}
}

/// Java `@Nullable public static Object getValue(IAnnotation ann, String name, EncodedType type)`.
///
/// Returns `None` for Java's `null` (no annotation values, no such element, or a type mismatch).
/// The value is cloned out of the annotation because the annotation stays behind its `Shared` lock.
/// Overloaded: `get_value_i_annotation_string_encoded_type` (OVERLOADS.tsv).
pub fn get_value_i_annotation_string_encoded_type(
	ann: &Shared<dyn IAnnotation>,
	name: &JStr,
	ty: EncodedType,
) -> Option<EncodedVal> {
	// JAVA: ann == null unreachable — callers pass a non-null IAnnotation
	let ann_guard = ann.get();
	// JAVA: ann.getValues() == null unreachable — OWNERSHIP.tsv JadxAnnotation.values non-null
	if ann_guard.get_values().is_empty() {
		return None;
	}
	let encoded_value = match ann_guard.get_values().get(name) {
		Some(encoded_value) => encoded_value,
		None => return None,
	};
	if encoded_value.get_type() != ty {
		return None;
	}
	Some(encoded_value.get_value().clone())
}

/// Java `public static List<EncodedValue> getArray(IAnnotation ann, String name)`.
///
/// `Collections.emptyList()` maps to an empty `Vec`. The array payload is cloned out of the
/// annotation (it sits behind the annotation's `Shared` lock and callers only read it); a payload
/// that is not an array is the Java `ClassCastException` at the cast.
pub fn get_array(ann: &Shared<dyn IAnnotation>, name: &JStr) -> Vec<EncodedValue> {
	// JAVA: ann == null unreachable — callers pass a non-null IAnnotation
	let ann_guard = ann.get();
	// JAVA: ann.getValues() == null unreachable — OWNERSHIP.tsv JadxAnnotation.values non-null
	if ann_guard.get_values().is_empty() {
		return Vec::new();
	}
	let encoded_value = match ann_guard.get_values().get(name) {
		Some(encoded_value) => encoded_value,
		None => return Vec::new(),
	};
	if encoded_value.get_type() != EncodedType::ENCODED_ARRAY {
		return Vec::new();
	}
	match encoded_value.get_value() {
		// JAVA: (List<EncodedValue>) encodedValue.getValue()
		EncodedVal::Array(list) => list.clone(),
		_ => panic!("ClassCastException: ENCODED_ARRAY value is not List<EncodedValue>"),
	}
}
