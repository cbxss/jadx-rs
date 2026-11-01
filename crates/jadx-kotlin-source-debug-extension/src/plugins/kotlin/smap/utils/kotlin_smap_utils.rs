// Ported from jadx-plugins/jadx-kotlin-source-debug-extension/src/main/kotlin/jadx/plugins/kotlin/smap/utils/KotlinSmapUtils.kt

// JAVA: `object KotlinSmapUtils` -> module-level free functions (PORTING.md 19c); `@JvmStatic`
// changes nothing. `val LOG = LoggerFactory.getLogger(KotlinSmapUtils::class.java)` -> `tracing`
// (PORTING.md 19n, slf4j).

use jadx_core::core::deobf::name_mapper;
use jadx_core::core::dex::attributes::nodes::rename_reason_attr::RenameReasonAttr;
use jadx_core::core::dex::info::class_info::ClassInfo;
use jadx_core::core::dex::nodes::class_node::ClassNode;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::utils::utils;
use jadx_core::ir::{AttrRef, ClassId};
use jadx_java::java::exceptions::{java_try, throw, EXCEPTION};
use jadx_java::java::jstr::kt_trim;
use jadx_java::java::{JResult, JStr};

use crate::plugins::kotlin::smap::model::class_alias_rename::ClassAliasRename;
use crate::plugins::kotlin::smap::model::smap::SMAP;
use crate::plugins::kotlin::smap::utils::extensions::get_source_debug_extension;

/// Kotlin `fun getClassAlias(cls: ClassNode): ClassAliasRename?`.
// JAVA: Kotlin overloads `getClassAlias(cls)` / `getClassAlias(cls, annotation: SMAP)` named by
// PORTING.md 19m. Takes `&mut RootNode`: `resolveClass(String)` and `RenameReasonAttr.forNode(cls)`
// mutate root data.
pub fn get_class_alias_class_node(root: &mut RootNode, cls: ClassId) -> Option<ClassAliasRename> {
	// JAVA: `cls.getSourceDebugExtension() ?: return null` (extension fn in Extensions.kt, 19m)
	let Some(annotation) = get_source_debug_extension(root, cls) else {
		return None;
	};
	get_class_alias_class_node_smap(root, cls, &annotation)
}

fn get_class_alias_class_node_smap(
	root: &mut RootNode,
	cls: ClassId,
	annotation: &SMAP,
) -> Option<ClassAliasRename> {
	// JAVA: `annotation.fileMappings[0]` is outside the try: an empty list throws
	// IndexOutOfBoundsException to the caller (slice indexing panics). Kotlin
	// `String.replace(String, String)` = Java `replace` (PORTING.md 19l). The element is a
	// `Shared<FileMapping>`: read through `get_ref()` (the guard lives to the end of the statement).
	let first_value: JStr = annotation.get_file_mappings()[0]
		.get_ref()
		.get_path()
		.replace(&JStr::from("/"), &JStr::from("."));
	// JAVA: Kotlin `try { .. } catch (e: Exception)` -> `java_try` + `is_instance_of(&EXCEPTION)`
	// (PORTING.md 19j); `return null` / `return alias` inside the try leave the function, so the
	// closure yields the function result and the post-try `return null` is the `Ok(None)` path.
	let r: JResult<Option<ClassAliasRename>> = java_try(|| {
		// JAVA: `firstValue.trim()` is Kotlin's `CharSequence.trim()` (Char.isWhitespace), not
		// Java's `String.trim()` (PORTING.md 19l) -> `jstr::kt_trim`.
		let trimmed: JStr = kt_trim(&first_value);
		// JAVA: `.takeUnless(String::isEmpty)?.let(Utils::cleanObjectName) ?: return null`
		let cls_name: JStr = if trimmed.is_empty() {
			return Ok(None);
		} else {
			utils::clean_object_name(&trimmed)
		};

		let alias = split_and_check_cls_name(root, cls, &cls_name);
		if alias.is_some() {
			// JAVA: `RenameReasonAttr.forNode(cls)`: the ClassNode as AttrNode, via ClassNode's
			// public `attr_node_mut()` accessor (same as jadx-kotlin-metadata).
			let reason: AttrRef<RenameReasonAttr> =
				RenameReasonAttr::for_node(root.arenas.classes[cls].attr_node_mut());
			reason.get().append(&JStr::from("from SourceDebugExtension"));
			return Ok(alias);
		}
		Ok(None)
	});
	match r {
		Ok(Some(alias)) => return Some(alias),
		Ok(None) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			// JAVA: `LOG.error("Failed to parse SourceDebugExtension", e)`
			tracing::error!(error = %e, "Failed to parse SourceDebugExtension");
		}
		// JAVA: a non-Exception Throwable propagates out of the Kotlin function (unchecked).
		Err(e) => throw(e),
	}
	None
}

// Don't use ClassInfo facility to not pollute class into cache
fn split_and_check_cls_name(
	root: &mut RootNode,
	origin_cls: ClassId,
	full_cls_name: &JStr,
) -> Option<ClassAliasRename> {
	if !name_mapper::is_valid_full_identifier(full_cls_name) {
		return None;
	}
	let pkg: JStr;
	let name: JStr;
	let dot = full_cls_name.last_index_of_char('.' as u16);
	if dot == -1 {
		pkg = JStr::from("");
		name = full_cls_name.clone();
	} else {
		pkg = full_cls_name.substring(0, dot);
		name = full_cls_name.substring_from(dot.wrapping_add(1));
	}
	let origin_cls_info = ClassNode::get_class_info(root, origin_cls);
	let origin_name = ClassInfo::get_short_name(root, origin_cls_info);
	if origin_name == name
		|| name.contains(&JStr::from("$"))
		|| !name_mapper::is_valid_identifier(&name)
		|| pkg.starts_with(&JStr::from("java."))
	{
		return None;
	}
	// JAVA: `originCls.root().resolveClass(fullClsName)`; `root()` is the same RootNode.
	let new_cls_node = root.resolve_class_string(full_cls_name);
	if new_cls_node.is_some() {
		// class with alias name already exist
		None
	} else {
		Some(ClassAliasRename::new(pkg, name))
	}
}
