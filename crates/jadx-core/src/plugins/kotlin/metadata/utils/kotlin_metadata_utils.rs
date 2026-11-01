// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/utils/KotlinMetadataUtils.kt

use crate::core::deobf::name_mapper;
use crate::core::dex::attributes::nodes::rename_reason_attr::RenameReasonAttr;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::utils;
use crate::ext::kotlin_metadata_jvm::{KmClass, Metadata};
use crate::ir::context::Ctx;
use crate::ir::{ClassId, FieldId, MethodId};
use crate::java::exceptions::{java_try, EXCEPTION};
use crate::java::JStr;
use crate::plugins::kotlin::metadata::model::kotlin_rename_results::{
	ClassAliasRename, CompanionRename, FieldRename, MethodArgRename,
};
use crate::plugins::kotlin::metadata::utils::km_ext::{km_function_short_id, km_property_short_id};
use crate::plugins::kotlin::metadata::utils::kotlin_metadata_ext::get_metadata;

/// Kotlin `@JvmStatic fun getAlias(cls: ClassNode): ClassAliasRename?`.
pub fn get_alias(root: &mut RootNode, cls: ClassId) -> Option<ClassAliasRename> {
	let annotation = get_metadata(root, cls)?;
	get_class_alias(root, cls, &annotation)
}

/// Try to get class info from Kotlin Metadata annotation
fn get_class_alias(root: &mut RootNode, cls: ClassId, annotation: &Metadata) -> Option<ClassAliasRename> {
	let first_value = annotation.d2().first()?.clone();

	let r = java_try(|| {
		let trimmed = kotlin_trim(&first_value);
		if trimmed.is_empty() {
			return Ok(None);
		}
		let cls_name = utils::clean_object_name(&trimmed);

		let alias = split_and_check_cls_name(root, cls, &cls_name);
		if let Some(alias) = alias {
			let rename_reason =
				RenameReasonAttr::for_node(&mut root.arenas.classes[cls].notification_attr_node.line_attr_node.attr_node);
			rename_reason.get().append(&JStr::from("from Kotlin metadata"));
			return Ok(Some(alias));
		}
		Ok(None)
	});
	match r {
		Ok(Some(alias)) => return Some(alias),
		Ok(None) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			tracing::error!(error = %e, "Failed to parse kotlin metadata");
		}
		Err(e) => crate::java::exceptions::throw(e),
	}
	None
}

/// Kotlin `String.trim()`: strips `Char.isWhitespace()` units
/// (`Character.isWhitespace(c) || Character.isSpaceChar(c)`), unlike Java's `String.trim()`.
fn kotlin_trim(s: &JStr) -> JStr {
	fn is_whitespace(c: u16) -> bool {
		matches!(c, 0x09..=0x0D | 0x1C..=0x20 | 0xA0 | 0x1680 | 0x2000..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000)
	}
	let u = s.as_utf16();
	let mut start = 0usize;
	let mut end = u.len();
	while start < end && is_whitespace(u[start]) {
		start += 1;
	}
	while end > start && is_whitespace(u[end - 1]) {
		end -= 1;
	}
	JStr::from_utf16(&u[start..end])
}

// Don't use ClassInfo facility to not pollute class into cache
fn split_and_check_cls_name(root: &mut RootNode, origin_cls: ClassId, full_cls_name: &JStr) -> Option<ClassAliasRename> {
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
		name = full_cls_name.substring_from(dot + 1);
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
	let mut count = 1;
	let mut pos = 0;
	loop {
		pos = pkg.index_of_from(&JStr::from("."), pos);
		if pos == -1 {
			return count;
		}
		pos += 1;
		count += 1;
	}
}

/// Kotlin `fun mapMethodArgs(cls: ClassNode, kmCls: KmClass): Map<MethodNode, List<MethodArgRename>>`.
///
/// `buildMap` is a `LinkedHashMap`: a second `put` for the same method replaces the value and
/// keeps the first position.
pub fn map_method_args(cx: &Ctx<'_>, cls: ClassId, km_cls: &KmClass) -> Vec<(MethodId, Vec<MethodArgRename>)> {
	let mut map: Vec<(MethodId, Vec<MethodArgRename>)> = Vec::new();
	for km_function in &km_cls.functions {
		// JAVA: searchMethodByShortId(null) compares with `equals(null)`: never found.
		let node: MethodId = match km_function_short_id(km_function) {
			Some(short_id) => match ClassNode::search_method_by_short_id(&*cx.root, cls, &short_id) {
				Some(m) => m,
				None => continue,
			},
			None => continue,
		};

		let arg_count = MethodNode::get_arg_types(&*cx.root, node).len();
		let param_count = km_function.value_parameters.len();
		if arg_count == param_count {
			// requires arg registers to be loaded, is this necessary ?
			let arg_regs = MethodNode::get_arg_regs(cx, node);
			let alias_list: Vec<MethodArgRename> = arg_regs
				.iter()
				.zip(km_function.value_parameters.iter())
				.map(|(r_arg, km_value_parameter)| MethodArgRename {
					r_arg: *r_arg,
					alias: km_value_parameter.name.clone(),
				})
				.collect();
			match map.iter_mut().find(|(m, _)| *m == node) {
				Some(entry) => entry.1 = alias_list,
				None => map.push((node, alias_list)),
			}
		}
	}
	map
}

/// Kotlin `fun mapFields(cls: ClassNode, kmCls: KmClass): List<FieldRename>`.
pub fn map_fields(root: &RootNode, cls: ClassId, km_cls: &KmClass) -> Vec<FieldRename> {
	km_cls
		.properties
		.iter()
		.filter_map(|km_property| {
			// JAVA: searchFieldByShortId(null) never matches.
			let short_id = km_property_short_id(km_property)?;
			let node = ClassNode::search_field_by_short_id(root, cls, &short_id)?;
			Some(FieldRename { field: node, alias: km_property.name.clone() })
		})
		.collect()
}

/// Kotlin `fun mapCompanion(cls: ClassNode, kmCls: KmClass): CompanionRename?`.
pub fn map_companion(root: &RootNode, cls: ClassId, km_cls: &KmClass) -> Option<CompanionRename> {
	let comp_name = km_cls.companion_object.as_ref()?;
	let comp_field: FieldId = ClassNode::get_fields(root, cls).iter().copied().find(|it| {
		let acc = FieldNode::get_access_flags(root, *it);
		FieldNode::get_name(root, *it) == *comp_name && acc.is_static() && acc.is_final() && acc.is_public()
	})?;

	let comp_field_type = FieldNode::get_type(root, comp_field);
	if comp_field_type.is_object() {
		let comp_type = comp_field_type.get_object();
		let comp_cls: ClassId = ClassNode::get_inner_classes(root, cls)
			.iter()
			.copied()
			.find(|it| ClassInfo::make_raw_full_name(root, ClassNode::get_class_info(root, *it)) == comp_type)?;

		let use_in = FieldNode::get_use_in(root, comp_field);
		let is_only_init = use_in.len() == 1 && MethodInfo::is_class_init(root, MethodNode::get_method_info(root, use_in[0]));
		let is_empty = ClassNode::get_methods(root, comp_cls).iter().all(|it| MethodNode::is_constructor(root, *it))
			&& ClassNode::get_fields(root, comp_cls).is_empty();

		return Some(CompanionRename { field: comp_field, cls: comp_cls, hide: is_only_init && is_empty });
	}

	None
}
