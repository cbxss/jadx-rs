// Ported from jadx-core/src/main/java/jadx/core/codegen/json/JsonMappingGen.java

//! Java `public class JsonMappingGen` (static helpers only; private constructor).
//!
//! The Gson items (`Gson`, `GsonBuilder`, `FieldNamingPolicy`) come from the external
//! `com.google.gson` library and have no binding in `crate::java` nor a row in `TYPES.tsv`
//! (see `core/utils/gson_utils.rs`). `java.io.File` is `crate::java::io::File` and `FileWriter` /
//! `Writer` have no binding yet: the Gson write is isolated in one private function at the end of
//! this file so the try/catch shape, messages and logging of `dump` stay in place.
//!
//! Gson output contract the binding must reproduce for `GSON.toJson(mapping, writer)`:
//! `GsonUtils.defaultGsonBuilder()` (pretty printing, strict) +
//! `FieldNamingPolicy.LOWER_CASE_WITH_DASHES` + `disableHtmlEscaping()`; null fields omitted.
//! Keys: `classes`; per class `name`, `alias`, `json`, `inner`, `top-class`, `fields`, `methods`
//! (declaration order of `JsonClsMapping`); per field `name`, `alias`; per method `signature`,
//! `name`, `alias`, `offset`.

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
use crate::ir::ids::{ClassId, FieldId, MethodId};
use crate::java::exceptions::{java_try, throw, JResult, EXCEPTION};
use crate::java::fmt::long_to_hex_string;
use crate::java::io::File;
use crate::java::{JStr, JStrBuilder};

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(JsonMappingGen.class);
//   -> `tracing::info!` at the call site.

// JAVA: private static final Gson GSON = GsonUtils.defaultGsonBuilder()
//           .setFieldNamingPolicy(FieldNamingPolicy.LOWER_CASE_WITH_DASHES)
//           .disableHtmlEscaping()
//           .create();
//   Needs the Gson binding (`Gson`, `GsonBuilder`, `FieldNamingPolicy`): not declared yet; used
//   only by `gson_to_json` below.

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
		json_cls.set_name(Some(ClassInfo::get_raw_name(root, class_info)));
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
		json_method.set_signature(Some(MethodInfo::get_short_id(root, method_info)));
		json_method.set_name(Some(MethodInfo::get_name(root, method_info)));
		json_method.set_alias(Some(MethodInfo::get_alias(root, method_info)));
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

// ---- Missing bindings ----

/// `try (Writer writer = new FileWriter(mappingFile)) { GSON.toJson(mapping, writer); }`
/// (open, serialize, close; `IOException`/`JsonIOException` surface as the caught exception).
fn gson_to_json(_mapping: &JsonMapping, _mapping_file: &File) -> JResult<()> {
	todo!("JsonMappingGen.java:46: needs Gson binding (GSON.toJson) and crate::java::io::FileWriter")
}
