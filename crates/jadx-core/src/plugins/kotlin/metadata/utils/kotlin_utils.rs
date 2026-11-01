// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/utils/KotlinUtils.kt

use crate::core::consts;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::insn_node::InsnNodeKind;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, FieldInfoId, MethodId};
use crate::java::{JStr, JStrBuilder};
use crate::plugins::kotlin::metadata::model::kotlin_rename_results::{MethodRename, ToStringRename};
use crate::plugins::kotlin::metadata::utils::to_string_parser;

/// Kotlin `fun parseToString(cls: ClassNode): ToStringRename?`.
pub fn parse_to_string(cx: &mut Ctx<'_>, cls: ClassId) -> Option<ToStringRename> {
	let mth_to_string =
		ClassNode::search_method_by_short_id(&*cx.root, cls, &JStr::from(consts::MTH_TOSTRING_SIGNATURE))?;

	to_string_parser::parse(cx, mth_to_string)
}

/// Kotlin `fun findGetters(cls: ClassNode): List<MethodRename>`.
pub fn find_getters(cx: &Ctx<'_>, cls: ClassId) -> Vec<MethodRename> {
	let root = &*cx.root;
	ClassNode::get_fields(root, cls)
		.iter()
		.copied()
		.filter(|f| FieldNode::is_instance(root, *f))
		.filter_map(|field| {
			let mth = get_field_getter_method(cx, cls, FieldNode::get_field_info(root, field))?;
			Some(MethodRename { mth, alias: get_getter_alias(&FieldNode::get_alias(root, field)) })
		})
		.collect()
}

fn get_field_getter_method(cx: &Ctx<'_>, cls: ClassId, field: FieldInfoId) -> Option<MethodId> {
	let root = &*cx.root;
	ClassNode::get_methods(root, cls).iter().copied().find(|it| {
		MethodNode::get_return_type(root, *it) == FieldInfo::get_type(root, field)
			&& MethodNode::get_arg_types(root, *it).is_empty()
			&& MethodNode::get_insns_count(root, *it) == 3
			&& MethodNode::get_s_vars(cx, *it).len() == 2
			&& cx.with_body_view(*it, |cx| {
				let s_var = MethodNode::get_s_vars(cx, *it)[1];
				// (it.sVars[1].assignInsn as? IndexInsnNode)?.index == field
				match SSAVar::get_assign_insn(cx, s_var) {
					Some(insn) if matches!(cx.body().insns[insn].kind, InsnNodeKind::IndexInsnNode(_)) => {
						match IndexInsnNode::get_index(cx, insn) {
							InsnIndex::Field(f) => FieldInfo::java_equals(&*cx.root, *f, field),
							_ => false,
						}
					}
					_ => false,
				}
			})
	})
}

fn get_getter_alias(field_alias: &JStr) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_str("get");
	sb.append(&replace_first_char_titlecase(field_alias));
	sb.build()
}

/// Kotlin `replaceFirstChar { if (it.isLowerCase()) it.titlecase(Locale.ROOT) else it.toString() }`.
fn replace_first_char_titlecase(s: &JStr) -> JStr {
	let units = s.as_utf16();
	if units.is_empty() {
		return s.clone();
	}
	let c = units[0];
	let rest = &units[1..];
	let Some(ch) = char::from_u32(c as u32) else {
		// lone surrogate: not a lower-case letter
		return s.clone();
	};
	if !ch.is_lowercase() {
		return s.clone();
	}
	let mut out: Vec<u16> = Vec::new();
	out.extend(char_titlecase(ch).encode_utf16());
	out.extend_from_slice(rest);
	JStr::from_utf16(&out)
}

/// Kotlin `Char.titlecase(locale)`: the upper-case string when it has more than one char (first
/// char kept, the rest lower-cased, except for U+0149), otherwise `titlecaseChar()`.
fn char_titlecase(ch: char) -> String {
	let upper: String = ch.to_uppercase().collect();
	if upper.chars().count() > 1 {
		if ch == '\u{0149}' {
			return upper;
		}
		let mut it = upper.chars();
		let first = it.next().expect("non-empty");
		let mut r = String::new();
		r.push(first);
		r.extend(it.flat_map(|c| c.to_lowercase()));
		return r;
	}
	// Character.toTitleCase: differs from upper case only for the Latin digraphs.
	match ch {
		'\u{01C4}' | '\u{01C5}' | '\u{01C6}' => "\u{01C5}".to_string(),
		'\u{01C7}' | '\u{01C8}' | '\u{01C9}' => "\u{01C8}".to_string(),
		'\u{01CA}' | '\u{01CB}' | '\u{01CC}' => "\u{01CB}".to_string(),
		'\u{01F1}' | '\u{01F2}' | '\u{01F3}' => "\u{01F2}".to_string(),
		_ => upper,
	}
}

// JAVA: `fun parseDefaultMethods(cls: ClassNode): List<MethodRename>` ("untested & overly
// complicated") and `getDefaultMethodAlias` have no callers in the plugin; not ported.
