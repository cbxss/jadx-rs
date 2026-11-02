// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/utils/KotlinMetadataUtils.kt

// JAVA: `object KotlinMetadataUtils` -> module-level free functions (PORTING.md 19c);
// `@JvmStatic` changes nothing.

use jadx_core::core::deobf::name_mapper;
use jadx_core::core::dex::attributes::nodes::rename_reason_attr::RenameReasonAttr;
use jadx_core::core::dex::info::class_info::ClassInfo;
use jadx_core::core::dex::info::method_info::MethodInfo;
use jadx_core::core::dex::nodes::class_node::ClassNode;
use jadx_core::core::dex::nodes::field_node::FieldNode;
use jadx_core::core::dex::nodes::method_node::MethodNode;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::utils::utils;
use jadx_core::ir::{AttrRef, BodyRef, ClassId, Ctx, FieldId, MethodId};
use jadx_java::java::exceptions::{java_try, throw, EXCEPTION};
use jadx_java::java::jstr::kt_trim;
use jadx_java::java::util::LinkedHashMap;
use jadx_java::java::{JResult, JStr};

use crate::ext::kotlin_metadata::km::KmClass;
use crate::ext::kotlin_metadata::metadata::Metadata;
use crate::plugins::kotlin::metadata::model::kotlin_rename_results::{
	ClassAliasRename, CompanionRename, FieldRename, MethodArgRename,
};
use crate::plugins::kotlin::metadata::utils::km_ext::{short_id, short_id_km_property};
use crate::plugins::kotlin::metadata::utils::kotlin_metadata_ext::get_metadata;

/// Kotlin `fun getAlias(cls: ClassNode): ClassAliasRename?`.
// JAVA: takes `&mut RootNode`: `resolveClass(String)` and `RenameReasonAttr.forNode(cls)` mutate
// root data.
pub fn get_alias(root: &mut RootNode, cls: ClassId) -> Option<ClassAliasRename> {
	let Some(annotation) = get_metadata(root, cls) else {
		return None;
	};
	get_class_alias(root, cls, &annotation)
}

/// Try to get class info from Kotlin Metadata annotation
fn get_class_alias(root: &mut RootNode, cls: ClassId, annotation: &Metadata) -> Option<ClassAliasRename> {
	let Some(first_value) = annotation.get_data2().first() else {
		return None;
	};

	// JAVA: Kotlin `try { .. } catch (e: Exception)` -> `java_try` + `is_instance_of(&EXCEPTION)`
	// (PORTING.md 19j); `return null` / `return alias` inside the try leave the function, so the
	// closure yields the function result and the post-try `return null` is the `Ok(None)` path.
	let r: JResult<Option<ClassAliasRename>> = java_try(|| {
		// JAVA: Kotlin `trim()` (Char.isWhitespace), not Java `String.trim()` (PORTING.md 19l).
		let trimmed: JStr = kt_trim(first_value);
		// JAVA: `.takeUnless(String::isEmpty)?.let(Utils::cleanObjectName) ?: return null`
		let cls_name: JStr = if trimmed.is_empty() {
			return Ok(None);
		} else {
			utils::clean_object_name(&trimmed)
		};

		let alias = split_and_check_cls_name(root, cls, &cls_name);
		if alias.is_some() {
			// JAVA: `forNode(cls)` takes the class's `AttrNode`; the field path is `pub(crate)` in
			// jadx-core, so this crate goes through the public `attr_node_mut()` accessor.
			let reason: AttrRef<RenameReasonAttr> =
				RenameReasonAttr::for_node(root.arenas.classes[cls].attr_node_mut());
			reason.get().append(&JStr::from("from Kotlin metadata"));
			return Ok(alias);
		}
		Ok(None)
	});
	match r {
		Ok(Some(alias)) => return Some(alias),
		Ok(None) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			// JAVA: `LOG.error("Failed to parse kotlin metadata", e)` (LogExt `T.LOG` -> tracing, 19m)
			tracing::error!(error = %e, "Failed to parse kotlin metadata");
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
		|| count_pkg_parts(&ClassInfo::get_package(root, origin_cls_info)) != count_pkg_parts(&pkg)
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
		Some(ClassAliasRename { pkg, name })
	}
}

fn count_pkg_parts(pkg: &JStr) -> i32 {
	if pkg.is_empty() {
		return 0;
	}
	// JAVA: `pkg.indexOf('.', pos)` (char overload) -> string search for "." from `pos`.
	let dot = JStr::from(".");
	let mut count: i32 = 1;
	let mut pos: i32 = 0;
	loop {
		pos = pkg.index_of_from(&dot, pos);
		if pos == -1 {
			return count;
		}
		pos = pos.wrapping_add(1);
		count = count.wrapping_add(1);
	}
}

/// Kotlin `fun mapMethodArgs(cls: ClassNode, kmCls: KmClass): Map<MethodNode, List<MethodArgRename>>`.
// JAVA: takes `cx`: `node.argRegs` reads the method bodies of the unit (PORTING.md "Calling
// convention"). `buildMap` -> `LinkedHashMap` (insertion order, PORTING.md 19k).
pub fn map_method_args(
	cx: &Ctx<'_>,
	cls: ClassId,
	km_cls: &KmClass,
) -> LinkedHashMap<MethodId, Vec<MethodArgRename>> {
	let root: &RootNode = &*cx.root;
	let mut map: LinkedHashMap<MethodId, Vec<MethodArgRename>> = LinkedHashMap::default();
	for km_function in km_cls.get_functions() {
		// JAVA: `cls.searchMethodByShortId(kmFunction.shortId) ?: return@forEach`; a null shortId
		// passed to Java compares `getShortId().equals(null)` -> false for every method -> null.
		let node: MethodId =
			match short_id(km_function).and_then(|id| ClassNode::search_method_by_short_id(root, cls, &id)) {
				Some(node) => node,
				None => continue,
			};

		let arg_count = MethodNode::get_arg_types(root, node).len();
		let param_count = km_function.get_value_parameters().len();
		if arg_count == param_count {
			// requires arg registers to be loaded, is this necessary ?
			let arg_regs = MethodNode::get_arg_regs(cx, node);
			// JAVA: `RegisterArg` held outside its body -> `BodyRef` (KotlinRenameResults.rs).
			let epoch = cx.body_of(node).epoch;
			// JAVA: `zip` stops at the shorter list (PORTING.md 19k).
			let alias_list: Vec<MethodArgRename> = arg_regs
				.iter()
				.zip(km_function.get_value_parameters().iter())
				.map(|(&r_arg, km_value_parameter)| MethodArgRename {
					r_arg: BodyRef { mth: node, epoch, id: r_arg },
					alias: km_value_parameter.get_name().clone(),
				})
				.collect();
			map.insert(node, alias_list);
		}
	}
	map
}

/// Kotlin `fun mapFields(cls: ClassNode, kmCls: KmClass): List<FieldRename>`.
pub fn map_fields(root: &RootNode, cls: ClassId, km_cls: &KmClass) -> Vec<FieldRename> {
	km_cls
		.get_properties()
		.iter()
		.filter_map(|km_property| {
			// JAVA: `cls.searchFieldByShortId(kmProperty.shortId) ?: return@mapNotNull null`; a null
			// shortId matches no field in Java.
			let node: FieldId = short_id_km_property(km_property)
				.and_then(|id| ClassNode::search_field_by_short_id(root, cls, &id))?;
			Some(FieldRename { field: node, alias: km_property.get_name().clone() })
		})
		.collect()
}

/// Kotlin `fun mapCompanion(cls: ClassNode, kmCls: KmClass): CompanionRename?`.
pub fn map_companion(root: &RootNode, cls: ClassId, km_cls: &KmClass) -> Option<CompanionRename> {
	let Some(comp_name) = km_cls.get_companion_object() else {
		return None;
	};
	// JAVA: `it.accessFlags.run { isStatic && isFinal && isPublic }`
	let Some(comp_field) = ClassNode::get_fields(root, cls).iter().copied().find(|&it| {
		FieldNode::get_name(root, it) == *comp_name && {
			let access_flags = FieldNode::get_access_flags(root, it);
			access_flags.is_static() && access_flags.is_final() && access_flags.is_public()
		}
	}) else {
		return None;
	};

	let comp_field_type = FieldNode::get_type(root, comp_field);
	if comp_field_type.is_object() {
		let comp_type: JStr = comp_field_type.get_object();
		let Some(comp_cls) = ClassNode::get_inner_classes(root, cls)
			.iter()
			.copied()
			.find(|&it| ClassInfo::make_raw_full_name(root, ClassNode::get_class_info(root, it)) == comp_type)
		else {
			return None;
		};

		let use_in = FieldNode::get_use_in(root, comp_field);
		let is_only_init =
			use_in.len() == 1 && MethodInfo::is_class_init(root, MethodNode::get_method_info(root, use_in[0]));
		// JAVA: `compCls.run { methods.all { it.isConstructor } && fields.isEmpty() }`
		let is_empty = ClassNode::get_methods(root, comp_cls)
			.iter()
			.all(|&it| MethodNode::is_constructor(root, it))
			&& ClassNode::get_fields(root, comp_cls).is_empty();

		return Some(CompanionRename {
			field: comp_field,
			cls: comp_cls,
			hide: is_only_init && is_empty,
		});
	}

	None
}
