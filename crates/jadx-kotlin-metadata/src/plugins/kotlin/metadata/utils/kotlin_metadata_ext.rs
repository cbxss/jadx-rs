// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/utils/KotlinMetadataExt.kt

// JAVA: top-level extension functions on ClassNode / IAnnotation -> free functions with the
// receiver first (PORTING.md 19m); `private fun` -> private fn (19a).

use jadx_core::core::dex::attributes::i_attribute_node::IAttributeNode;
use jadx_core::core::dex::info::field_info::FieldInfo;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::ir::{ClassId, FieldInfoId};
use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_java::java::JStr;

use crate::ext::kotlin_metadata::kotlin_class_metadata::KotlinClassMetadata;
use crate::ext::kotlin_metadata::metadata::Metadata;
use crate::plugins::kotlin::metadata::model::kotlin_metadata_consts::{
	KOTLIN_METADATA_ANNOTATION, KOTLIN_METADATA_D1_PARAMETER, KOTLIN_METADATA_D2_PARAMETER,
	KOTLIN_METADATA_K_PARAMETER, KOTLIN_METADATA_MV_PARAMETER, KOTLIN_METADATA_PN_PARAMETER,
	KOTLIN_METADATA_XI_PARAMETER, KOTLIN_METADATA_XS_PARAMETER,
};

/// Kotlin `fun ClassNode.getMetadata(): Metadata?`.
pub fn get_metadata(root: &RootNode, cls: ClassId) -> Option<Metadata> {
	let annotation = root.arenas.classes[cls].get_annotation(&KOTLIN_METADATA_ANNOTATION);

	// JAVA: `annotation?.run { .. }` -> receiver evaluated once, `this` = the annotation (19i)
	let annotation = annotation?;
	let annotation = annotation.get_ref();
	let annotation: &dyn IAnnotation = &*annotation;

	let k = get_param_as_int(annotation, &KOTLIN_METADATA_K_PARAMETER);
	let mv_array = get_param_as_int_array(annotation, &KOTLIN_METADATA_MV_PARAMETER);
	let d1_array = get_param_as_string_array(root, annotation, &KOTLIN_METADATA_D1_PARAMETER);
	let d2_array = get_param_as_string_array(root, annotation, &KOTLIN_METADATA_D2_PARAMETER);
	let xs = get_param_as_string(annotation, &KOTLIN_METADATA_XS_PARAMETER);
	let pn = get_param_as_string(annotation, &KOTLIN_METADATA_PN_PARAMETER);
	let xi = get_param_as_int(annotation, &KOTLIN_METADATA_XI_PARAMETER);

	// JAVA: kotlin.metadata.jvm `Metadata(kind=, metadataVersion=, ..)`: null args take the
	// annotation defaults (handled by `Metadata::new`).
	Some(Metadata::new(k, mv_array, d1_array, d2_array, xs, pn, xi))
}

/// Kotlin `private fun IAnnotation.getParamsAsList(paramName: String): List<EncodedValue>?`.
fn get_params_as_list<'a>(this: &'a dyn IAnnotation, param_name: &JStr) -> Option<&'a Vec<EncodedValue>> {
	// JAVA: `values[paramName]?.takeIf { it.type == ENCODED_ARRAY && it.value is List<*> }`
	let encoded_value = this.get_values().get(param_name)?;
	if encoded_value.get_type() != EncodedType::ENCODED_ARRAY {
		return None;
	}
	match encoded_value.get_value() {
		EncodedVal::Array(list) => Some(list),
		_ => None,
	}
}

/// Kotlin `private fun IAnnotation.getParamAsStringArray(paramName: String): Array<String>?`.
/// `root` is the extra parameter needed to print a core `FieldInfo` value (see below).
fn get_param_as_string_array(root: &RootNode, this: &dyn IAnnotation, param_name: &JStr) -> Option<Vec<JStr>> {
	let list = get_params_as_list(this, param_name)?;
	// JAVA: `.map(EncodedValue::getValue).onEach { if (it != null && it !is String) return@onEach }`
	// -- the onEach body only skips to the next element, so it has no effect; then
	// `.map { "$it" }` = String.valueOf(value) ("null" for null) and `.toTypedArray()`.
	// ModVisitor.replaceConstValue (it runs before the plugin's passes read the metadata) replaces
	// a d1/d2 String equal to a constant field's value with that field's core `FieldInfo`, so
	// String.valueOf prints FieldInfo.toString() (declClass + "." + name + ' ' + type): rendered
	// through the root, as the cx-free `EncodedVal::to_jstring` cannot. d1/d2 are `String[]`, so a
	// FieldInfo only ever replaces a top-level element (never one nested in an array value).
	Some(
		list.iter()
			.map(|it| match it.get_value() {
				EncodedVal::CoreFieldInfo(idx) => FieldInfo::to_jstring(root, FieldInfoId(*idx)),
				value => value.to_jstring(),
			})
			.collect(),
	)
}

/// Kotlin `private fun IAnnotation.getParamAsIntArray(paramName: String): IntArray?`.
fn get_param_as_int_array(this: &dyn IAnnotation, param_name: &JStr) -> Option<Vec<i32>> {
	let list = get_params_as_list(this, param_name)?;
	// JAVA: `.map(EncodedValue::getValue).map { it as Int }.toIntArray()` -- a failing cast throws
	// (NullPointerException for null, ClassCastException otherwise); getValue has no side effects,
	// so the two eager stages are fused.
	Some(
		list.iter()
			.map(|it| match it.get_value() {
				EncodedVal::Int(v) => *v,
				EncodedVal::Null => {
					panic!("NullPointerException: null cannot be cast to non-null type kotlin.Int")
				}
				// Kotlin `as Int` on a non-null value is a JVM checkcast to java.lang.Integer
				other => other.throw_class_cast("java.lang.Integer"),
			})
			.collect(),
	)
}

/// Kotlin `private fun IAnnotation.getParamAsInt(paramName: String): Int?`.
fn get_param_as_int(this: &dyn IAnnotation, param_name: &JStr) -> Option<i32> {
	// JAVA: `values[paramName]?.takeIf { it.type == ENCODED_INT && it.value is Int }`
	let encoded_value = this.get_values().get(param_name)?;
	if encoded_value.get_type() != EncodedType::ENCODED_INT {
		return None;
	}
	match encoded_value.get_value() {
		EncodedVal::Int(v) => Some(*v),
		_ => None,
	}
}

/// Kotlin `private fun IAnnotation.getParamAsString(paramName: String): String?`.
fn get_param_as_string(this: &dyn IAnnotation, param_name: &JStr) -> Option<JStr> {
	// JAVA: `values[paramName]?.takeIf { it.type == ENCODED_STRING && it.value is String }`
	let encoded_value = this.get_values().get(param_name)?;
	if encoded_value.get_type() != EncodedType::ENCODED_STRING {
		return None;
	}
	match encoded_value.get_value() {
		EncodedVal::String(s) => Some(s.clone()),
		_ => None,
	}
}

/// Kotlin `fun ClassNode.getKotlinClassMetadata(): KotlinClassMetadata?`.
pub fn get_kotlin_class_metadata(root: &RootNode, cls: ClassId) -> Option<KotlinClassMetadata> {
	// JAVA: `getMetadata()?.let(KotlinClassMetadata::readLenient)` (readLenient unwinds on bad data)
	get_metadata(root, cls).map(KotlinClassMetadata::read_lenient)
}
