// Ported from jadx-plugins/jadx-kotlin-source-debug-extension/src/main/kotlin/jadx/plugins/kotlin/smap/utils/Extensions.kt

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

use crate::plugins::kotlin::smap::model::constants::KOTLIN_SOURCE_DEBUG_EXTENSION;
use crate::plugins::kotlin::smap::model::smap::SMAP;
use crate::plugins::kotlin::smap::utils::smap_parser;

/// Kotlin `fun ClassNode.getSourceDebugExtension(): SMAP?`.
pub fn get_source_debug_extension(root: &RootNode, cls: ClassId) -> Option<SMAP> {
	let annotation = root.arenas.classes[cls].get_annotation(&KOTLIN_SOURCE_DEBUG_EXTENSION);

	// JAVA: `annotation?.run { .. }` -> receiver evaluated once, `this` = the annotation (19i)
	let annotation = annotation?;
	let annotation = annotation.get_ref();
	let annotation: &dyn IAnnotation = &*annotation;

	// JAVA: `getParamsAsList("value")?.get(0)?.value.toString()` -- `?.get(0)` is a safe call on
	// the list, not `getOrNull`: an empty list throws IndexOutOfBoundsException (Rust indexing
	// panic stands in). `Any?.toString()` of the whole chain is String.valueOf: "null" when the
	// list is absent.
	let mapping_info = match get_params_as_list(annotation, &JStr::from("value")) {
		// ModVisitor.replaceConstValue may have replaced the String with a constant field's core
		// `FieldInfo` (SourceDebugExtension is not a SYSTEM annotation): toString() is then
		// FieldInfo.toString(), rendered through the root (the cx-free EncodedVal::to_jstring
		// cannot). `value` is `String[]`, so a FieldInfo is never nested in an array element.
		Some(list) => match list[0].get_value() {
			EncodedVal::CoreFieldInfo(idx) => FieldInfo::to_jstring(root, FieldInfoId(*idx)),
			value => value.to_jstring(),
		},
		None => JStr::from("null"),
	};
	// JAVA: `object SMAPParser` -> module-level fn (19c)
	smap_parser::parse_or_null(&mapping_info)
}

/// Kotlin `private fun IAnnotation.getParamsAsList(paramName: String): List<EncodedValue>?`.
fn get_params_as_list<'a>(this: &'a dyn IAnnotation, param_name: &JStr) -> Option<&'a Vec<EncodedValue>> {
	// JAVA: `values[paramName]?.takeIf { it.type == ENCODED_ARRAY && it.value is List<*> }`,
	// then the unchecked `as List<EncodedValue>` -> the `EncodedVal::Array` binding (19f)
	let encoded_value = this.get_values().get(param_name)?;
	if encoded_value.get_type() != EncodedType::ENCODED_ARRAY {
		return None;
	}
	match encoded_value.get_value() {
		EncodedVal::Array(list) => Some(list),
		_ => None,
	}
}
