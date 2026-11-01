// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/annotations/AnnotationsUtils.java

use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

/// Java `public static <T> T getValue(IAnnotation ann, String name, EncodedType type, T defValue)`.
///
/// `ann` is an identity interface held as `Shared<dyn IAnnotation>` (PORTING.md item 9); the
/// `ann == null` branch is unreachable because callers pass the annotation they just iterated.
/// `T` is a Java reference type that may be `null`, so both the default and the result are
/// `Option<T>`. Overloaded: `get_value_i_annotation_string_encoded_type_t` (OVERLOADS.tsv).
///
/// The `(T) encodedValue.getValue()` cast erases `T` in Java; there is no typed conversion from
/// `EncodedVal` to an arbitrary `T` in crate::java or the input API yet.
pub fn get_value_i_annotation_string_encoded_type_t<T>(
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
	todo!(
		"AnnotationsUtils.java:23: (T) encodedValue.getValue() unchecked cast to erased T; needs a typed EncodedVal -> T conversion"
	)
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
