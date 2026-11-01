// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/utils/KotlinMetadataExt.kt

use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;

use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ext::kotlin_metadata_jvm::{self, KotlinClassMetadata, Metadata};
use crate::core::dex::info::field_info::FieldInfo;
use crate::ir::{ClassId, FieldInfoId};
use crate::java::JStr;
use crate::plugins::kotlin::metadata::model::kotlin_metadata_consts::*;

/// Kotlin `fun ClassNode.getMetadata(): Metadata?`.
pub fn get_metadata(root: &RootNode, cls: ClassId) -> Option<Metadata> {
	let annotation = root.arenas.classes[cls].get_annotation(&JStr::from(KOTLIN_METADATA_ANNOTATION))?;
	let annotation = annotation.get_ref();
	let annotation: &dyn IAnnotation = &*annotation;
	let k = get_param_as_int(annotation, KOTLIN_METADATA_K_PARAMETER);
	let mv_array = get_param_as_int_array(annotation, KOTLIN_METADATA_MV_PARAMETER);
	let d1_array = get_param_as_string_array(root, annotation, KOTLIN_METADATA_D1_PARAMETER);
	let d2_array = get_param_as_string_array(root, annotation, KOTLIN_METADATA_D2_PARAMETER);
	let xs = get_param_as_string(annotation, KOTLIN_METADATA_XS_PARAMETER);
	let pn = get_param_as_string(annotation, KOTLIN_METADATA_PN_PARAMETER);
	let xi = get_param_as_int(annotation, KOTLIN_METADATA_XI_PARAMETER);
	Some(Metadata::new(k, mv_array, d1_array, d2_array, xs, pn, xi))
}

/// Kotlin `private fun IAnnotation.getParamsAsList(paramName: String): List<EncodedValue>?`.
fn get_params_as_list<'a>(annotation: &'a dyn IAnnotation, param_name: &str) -> Option<&'a [EncodedValue]> {
	let encoded_value = annotation.get_values().get(&JStr::from(param_name))?;
	if encoded_value.get_type() != EncodedType::ENCODED_ARRAY {
		return None;
	}
	match encoded_value.get_value() {
		EncodedVal::Array(list) => Some(list.as_slice()),
		_ => None,
	}
}

/// Kotlin `private fun IAnnotation.getParamAsStringArray(paramName: String): Array<String>?`:
/// every element mapped through `"$it"`.
fn get_param_as_string_array(root: &RootNode, annotation: &dyn IAnnotation, param_name: &str) -> Option<Vec<JStr>> {
	let list = get_params_as_list(annotation, param_name)?;
	Some(list.iter().map(|v| template_to_string(root, v.get_value())).collect())
}

/// Kotlin string template `"$it"` of an `EncodedValue.value` object: `String.valueOf(value)`.
/// `ModVisitor.replaceConstsInAnnotationsAttr` may have replaced a string element with a
/// core `FieldInfo` (`ENCODED_FIELD`), which prints as `FieldInfo.toString()`.
fn template_to_string(root: &RootNode, value: &EncodedVal) -> JStr {
	match value {
		EncodedVal::CoreFieldInfo(idx) => FieldInfo::to_jstring(root, FieldInfoId(*idx)),
		_ => value.to_jstring(),
	}
}

/// Kotlin `private fun IAnnotation.getParamAsIntArray(paramName: String): IntArray?`.
fn get_param_as_int_array(annotation: &dyn IAnnotation, param_name: &str) -> Option<Vec<i32>> {
	let list = get_params_as_list(annotation, param_name)?;
	Some(
		list.iter()
			.map(|v| match v.get_value() {
				EncodedVal::Int(i) => *i,
				_ => panic!("ClassCastException: kotlin.Metadata array element is not an Integer"),
			})
			.collect(),
	)
}

/// Kotlin `private fun IAnnotation.getParamAsInt(paramName: String): Int?`.
fn get_param_as_int(annotation: &dyn IAnnotation, param_name: &str) -> Option<i32> {
	let encoded_value = annotation.get_values().get(&JStr::from(param_name))?;
	if encoded_value.get_type() != EncodedType::ENCODED_INT {
		return None;
	}
	match encoded_value.get_value() {
		EncodedVal::Int(i) => Some(*i),
		_ => None,
	}
}

/// Kotlin `private fun IAnnotation.getParamAsString(paramName: String): String?`.
fn get_param_as_string(annotation: &dyn IAnnotation, param_name: &str) -> Option<JStr> {
	let encoded_value = annotation.get_values().get(&JStr::from(param_name))?;
	if encoded_value.get_type() != EncodedType::ENCODED_STRING {
		return None;
	}
	match encoded_value.get_value() {
		EncodedVal::String(s) => Some(s.clone()),
		_ => None,
	}
}

/// Kotlin `fun ClassNode.getKotlinClassMetadata(): KotlinClassMetadata? =
/// getMetadata()?.let(KotlinClassMetadata::readLenient)`.
pub fn get_kotlin_class_metadata(root: &RootNode, cls: ClassId) -> Option<KotlinClassMetadata> {
	get_metadata(root, cls).map(|m| kotlin_metadata_jvm::read_lenient(&m))
}
