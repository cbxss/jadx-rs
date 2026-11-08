// Ported from jadx-core/src/main/java/jadx/core/codegen/json/JsonMappingGen.java

//! Java `public class JsonMappingGen` (static helpers only; private constructor).
//!
//! Gson comes from `crate::java::ext::gson` (PORTING.md "External libraries"). `FileWriter` /
//! `Writer` are folded into one private function at the end of this file (`gson_to_json`) so the
//! try/catch shape, messages and logging of `dump` stay in place.
//!
//! Gson output contract the binding must reproduce for `GSON.toJson(mapping, writer)`:
//! `GsonUtils.defaultGsonBuilder()` (pretty printing, strict) +
//! `FieldNamingPolicy.LOWER_CASE_WITH_DASHES` + `disableHtmlEscaping()`; null fields omitted.
//! Keys: `classes`; per class `name`, `alias`, `json`, `inner`, `top-class`, `fields`, `methods`
//! (declaration order of `JsonClsMapping`); per field `name`, `alias`; per method `signature`,
//! `name`, `alias`, `offset`.

use std::sync::LazyLock;

use crate::core::codegen::json::mapping::json_cls_mapping::JsonClsMapping;
use crate::core::codegen::json::mapping::json_field_mapping::JsonFieldMapping;
use crate::core::codegen::json::mapping::json_mapping::JsonMapping;
use crate::core::codegen::json::mapping::json_mth_mapping::JsonMthMapping;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::jadx_runtime_exception;
use crate::core::utils::files::file_utils;
use crate::core::utils::gson_utils;
use crate::ir::ids::{ClassId, FieldId, MethodId};
use crate::java::exceptions::{java_try, throw, JResult, EXCEPTION};
use crate::java::fmt::long_to_hex_string;
use crate::java::ext::gson::{FieldNamingPolicy, Gson};
use crate::java::io::{File, FileOutputStream, OutputStream};
use crate::java::reflect::{JField, JValue, ToJValue};
use crate::java::{JStr, JStrBuilder};

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(JsonMappingGen.class);
//   -> `tracing::info!` at the call site.

// JAVA: private static final Gson GSON = ... -> `static GSON` at the end of this file, next to
//   its only user `gson_to_json`.

/// Java `public static void dump(RootNode root)`.
pub fn dump(root: &mut RootNode) {
	let mut mapping = JsonMapping::new();
	fill_mapping(&mut mapping, root);

	let args = root.get_args();
	let out_dir_src: File = args.get_out_dir_src().expect("NPE: outDirSrc").get_absolute_file();
	let mapping_file = File::new_file_string(&out_dir_src, &JStr::from("mapping.json"));
	file_utils::make_dirs_for_file_file(&mapping_file);
	let result = java_try(|| {
		// JAVA: try (Writer writer = new FileWriter(mappingFile)) { GSON.toJson(mapping, writer); ... }
		gson_to_json(&mapping, &mapping_file)?;
		tracing::info!("Save mappings to {}", mapping_file.get_absolute_path());
		Ok(())
	});
	match result {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			throw(jadx_runtime_exception::new_string_throwable(
				Some(JStr::from("Failed to save mapping json")),
				Some(e),
			));
		}
		Err(e) => {
			// JAVA: an `Error` is not caught by `catch (Exception e)`: keep unwinding.
			throw(e);
		}
	}
}

/// Java `private static void fillMapping(JsonMapping mapping, RootNode root)`.
fn fill_mapping(mapping: &mut JsonMapping, root: &mut RootNode) {
	// `getClasses(true)` returns the live internal list; it is not modified here, and the
	// snapshot avoids holding a borrow of `root` across the `&mut RootNode` calls below.
	let classes: Vec<ClassId> = root.get_classes_boolean(true).to_vec();
	mapping.set_classes(Vec::with_capacity(classes.len()));
	for &cls in classes.iter() {
		let class_info = ClassNode::get_class_info(root, cls);
		let mut json_cls = JsonClsMapping::new();
		json_cls.set_name(Some(ClassInfo::get_raw_name(root, class_info).clone()));
		json_cls.set_alias(Some(ClassInfo::get_alias_full_name(root, class_info)));
		json_cls.set_inner(ClassInfo::is_inner(root, class_info));
		let top_parent = ClassNode::get_top_parent_class(root, cls);
		let mut json = JStrBuilder::new();
		json.append(&ClassInfo::get_alias_full_path(root, ClassNode::get_class_info(root, top_parent)));
		json.append_str(".json");
		json_cls.set_json(Some(json.build()));
		if ClassInfo::is_inner(root, class_info) {
			let top_parent = ClassNode::get_top_parent_class(root, cls);
			json_cls.set_top_class(Some(ClassInfo::get_full_name(root, ClassNode::get_class_info(root, top_parent))));
		}
		add_fields(root, cls, &mut json_cls);
		add_methods(root, cls, &mut json_cls);
		mapping.get_classes_mut().expect("NPE: classes").push(json_cls);
	}
}

/// Java `private static void addMethods(ClassNode cls, JsonClsMapping jsonCls)`.
fn add_methods(root: &mut RootNode, cls: ClassId, json_cls: &mut JsonClsMapping) {
	// Snapshot of the live list: `getMethodCodeOffset` needs `&mut RootNode` and does not modify it.
	let methods: Vec<MethodId> = ClassNode::get_methods(root, cls).to_vec();
	if methods.is_empty() {
		return;
	}
	json_cls.set_methods(Some(Vec::with_capacity(methods.len())));
	for &method in methods.iter() {
		let mut json_method = JsonMthMapping::new();
		let method_info = MethodNode::get_method_info(root, method);
		json_method.set_signature(Some(MethodInfo::get_short_id(root, method_info).clone()));
		json_method.set_name(MethodInfo::get_name_nullable(root, method_info).cloned());
		json_method.set_alias(MethodInfo::get_alias_nullable(root, method_info));
		let mut offset = JStrBuilder::new();
		offset.append_str("0x");
		offset.append_str(&long_to_hex_string(MethodNode::get_method_code_offset(root, method)));
		json_method.set_offset(Some(offset.build()));
		json_cls.get_methods_mut().expect("NPE: methods").push(json_method);
	}
}

/// Java `private static void addFields(ClassNode cls, JsonClsMapping jsonCls)`.
fn add_fields(root: &RootNode, cls: ClassId, json_cls: &mut JsonClsMapping) {
	let fields: &[FieldId] = ClassNode::get_fields(root, cls);
	if fields.is_empty() {
		return;
	}
	json_cls.set_fields(Some(Vec::with_capacity(fields.len())));
	for &field in fields.iter() {
		let mut json_field = JsonFieldMapping::new();
		json_field.set_name(Some(FieldNode::get_name(root, field)));
		json_field.set_alias(Some(FieldNode::get_alias(root, field)));
		json_cls.get_fields_mut().expect("NPE: fields").push(json_field);
	}
}

// JAVA: private JsonMappingGen() {} -- no instances; module of free functions.

// ---- Gson write ----

/// Java `private static final Gson GSON = GsonUtils.defaultGsonBuilder()
///     .setFieldNamingPolicy(FieldNamingPolicy.LOWER_CASE_WITH_DASHES).disableHtmlEscaping().create();`
static GSON: LazyLock<Gson> = LazyLock::new(|| {
	let mut b = gson_utils::default_gson_builder();
	b.set_field_naming_policy(FieldNamingPolicy::LOWER_CASE_WITH_DASHES).disable_html_escaping();
	b.create()
});

/// `try (Writer writer = new FileWriter(mappingFile)) { GSON.toJson(mapping, writer); }`
/// (open, serialize, close; `IOException` surfaces as the caught exception).
///
/// `new FileWriter(File)` is a `FileOutputStream` (open failures are FileNotFoundException) with
/// the default charset (UTF-8); its encoder replaces an unmappable lone surrogate with `?`.
fn gson_to_json(mapping: &JsonMapping, mapping_file: &File) -> JResult<()> {
	let mut writer = FileOutputStream::new(mapping_file)?;
	let res = (|| -> JResult<()> {
		let json: JStr = GSON.to_json_value(&mapping_to_jvalue(mapping));
		let text: String =
			char::decode_utf16(json.as_utf16().iter().copied()).map(|r| r.unwrap_or('?')).collect();
		let bytes: Vec<i8> = text.into_bytes().into_iter().map(|b| b as i8).collect();
		writer.write_byte_arr(&bytes)
	})();
	let closed = OutputStream::close(&mut writer);
	res.and(closed)
}

// Gson's reflective walk (`ReflectiveTypeAdapterFactory`) over the mapping classes: fields in Java
// declaration order with their Java names; `GSON` applies `LOWER_CASE_WITH_DASHES` and drops
// null-valued fields. Built from the public getters because the mapping classes do not implement
// `Reflect`.

/// `JsonMapping`: `classes`.
fn mapping_to_jvalue(mapping: &JsonMapping) -> JValue {
	JValue::Object(vec![JField {
		name: "classes",
		annotations: &[],
		value: match mapping.get_classes() {
			Some(list) => JValue::List(list.iter().map(cls_mapping_to_jvalue).collect()),
			None => JValue::Null,
		},
	}])
}

/// `JsonClsMapping`: `name`, `alias`, `json`, `inner`, `topClass`, `fields`, `methods`.
fn cls_mapping_to_jvalue(cls: &JsonClsMapping) -> JValue {
	JValue::Object(vec![
		JField { name: "name", annotations: &[], value: cls.get_name().cloned().to_jvalue() },
		JField { name: "alias", annotations: &[], value: cls.get_alias().cloned().to_jvalue() },
		JField { name: "json", annotations: &[], value: cls.get_json().cloned().to_jvalue() },
		JField { name: "inner", annotations: &[], value: cls.is_inner().to_jvalue() },
		JField { name: "topClass", annotations: &[], value: cls.get_top_class().cloned().to_jvalue() },
		JField {
			name: "fields",
			annotations: &[],
			value: match cls.get_fields() {
				Some(list) => JValue::List(list.iter().map(field_mapping_to_jvalue).collect()),
				None => JValue::Null,
			},
		},
		JField {
			name: "methods",
			annotations: &[],
			value: match cls.get_methods() {
				Some(list) => JValue::List(list.iter().map(mth_mapping_to_jvalue).collect()),
				None => JValue::Null,
			},
		},
	])
}

/// `JsonFieldMapping`: `name`, `alias`.
fn field_mapping_to_jvalue(fld: &JsonFieldMapping) -> JValue {
	JValue::Object(vec![
		JField { name: "name", annotations: &[], value: fld.get_name().cloned().to_jvalue() },
		JField { name: "alias", annotations: &[], value: fld.get_alias().cloned().to_jvalue() },
	])
}

/// `JsonMthMapping`: `signature`, `name`, `alias`, `offset`.
fn mth_mapping_to_jvalue(mth: &JsonMthMapping) -> JValue {
	JValue::Object(vec![
		JField { name: "signature", annotations: &[], value: mth.get_signature().cloned().to_jvalue() },
		JField { name: "name", annotations: &[], value: mth.get_name().cloned().to_jvalue() },
		JField { name: "alias", annotations: &[], value: mth.get_alias().cloned().to_jvalue() },
		JField { name: "offset", annotations: &[], value: mth.get_offset().cloned().to_jvalue() },
	])
}
