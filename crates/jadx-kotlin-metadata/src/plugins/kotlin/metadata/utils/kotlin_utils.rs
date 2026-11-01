// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/utils/KotlinUtils.kt

// JAVA: `object KotlinUtils` -> module-level free functions (PORTING.md 19c); `private fun` ->
// private fn. Every function reads method bodies (`sVars`, `assignInsn`, blocks, insns), so they
// take `cx` (calling convention); the bodies read belong to other methods of the class than
// `cx.mth`, so body reads go through `Ctx::with_body_view`. Kotlin `List` results (eager, never
// shared or mutated) -> owned `Vec`, like `ToStringRename.fields`.

use jadx_core::core::consts::{CLASS_OBJECT, MTH_TOSTRING_SIGNATURE};
use jadx_core::core::dex::info::field_info::FieldInfo;
use jadx_core::core::dex::info::method_info::MethodInfo;
use jadx_core::core::dex::instructions::args::primitive_type::PrimitiveType;
use jadx_core::core::dex::instructions::args::ssa_var::SSAVar;
use jadx_core::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use jadx_core::core::dex::instructions::insn_type::InsnType;
use jadx_core::core::dex::instructions::invoke_node::InvokeNode;
use jadx_core::core::dex::nodes::block_node::BlockNode;
use jadx_core::core::dex::nodes::class_node::ClassNode;
use jadx_core::core::dex::nodes::field_node::FieldNode;
use jadx_core::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use jadx_core::core::dex::nodes::method_node::MethodNode;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::ir::{BlockId, ClassId, Ctx, FieldInfoId, InsnId, MethodId};
use jadx_java::java::lang::Character;
use jadx_java::java::{JStr, JStrBuilder};

use crate::plugins::kotlin::metadata::model::kotlin_rename_results::{MethodRename, ToStringRename};
use crate::plugins::kotlin::metadata::utils::to_string_parser::ToStringParser;

/// Kotlin `fun parseToString(cls: ClassNode): ToStringRename?`.
pub fn parse_to_string(cx: &Ctx<'_>, cls: ClassId) -> Option<ToStringRename> {
	let root: &RootNode = &*cx.root;
	let Some(mth_to_string) = ClassNode::search_method_by_short_id(root, cls, &JStr::from(MTH_TOSTRING_SIGNATURE))
	else {
		return None;
	};

	// JAVA: `ToStringParser.parse(mth)` is a companion member -> associated fn (19c)
	ToStringParser::parse(cx, mth_to_string)
}

/// Kotlin `fun findGetters(cls: ClassNode): List<MethodRename>`.
pub fn find_getters(cx: &Ctx<'_>, cls: ClassId) -> Vec<MethodRename> {
	let root: &RootNode = &*cx.root;
	// JAVA: `cls.fields.filter(FieldNode::isInstance).mapNotNull { .. }` -- `filter` is a pure
	// stage, so the two eager stages are fused; `return@mapNotNull null` -> `None` (19i).
	ClassNode::get_fields(root, cls)
		.iter()
		.copied()
		.filter(|&field| FieldNode::is_instance(root, field))
		.filter_map(|field| {
			let mth = get_field_getter_method(cx, cls, FieldNode::get_field_info(root, field))?;
			Some(MethodRename { mth, alias: get_getter_alias(&FieldNode::get_alias(root, field)) })
		})
		.collect()
}

/// Kotlin `private fun getFieldGetterMethod(cls: ClassNode, field: FieldInfo): MethodNode?`.
fn get_field_getter_method(cx: &Ctx<'_>, cls: ClassId, field: FieldInfoId) -> Option<MethodId> {
	let root: &RootNode = &*cx.root;
	ClassNode::get_methods(root, cls).iter().copied().find(|&it| {
		// JAVA: `it.returnType == field.type` -> ArgType.equals
		MethodNode::get_return_type(root, it) == FieldInfo::get_type(root, field)
			&& MethodNode::get_arg_types(root, it).is_empty()
			&& MethodNode::get_insns_count(root, it) == 3
			&& MethodNode::get_s_vars(cx, it).len() == 2
			// JAVA: `(it.sVars[1].assignInsn as? IndexInsnNode)?.index == field` -- `sVars` has two
			// entries here, so `it`'s body is loaded and readable through a body view.
			&& cx.with_body_view(it, |vcx| {
				let s_var = MethodNode::get_s_vars(vcx, it)[1];
				match SSAVar::get_assign_insn(vcx, s_var) {
					Some(insn) if matches!(insn_kind(vcx, insn), InsnNodeKind::IndexInsnNode(_)) => {
						// JAVA: Kotlin `==` on `Any?` -> `index.equals(field)`: a FieldInfo index uses
						// FieldInfo.equals; an ArgType index is never equal to a FieldInfo.
						match IndexInsnNode::get_index(vcx, insn) {
							InsnIndex::Field(index) => FieldInfo::java_equals(root, *index, field),
							InsnIndex::Type(_) => false,
						}
					}
					// JAVA: `as?` failed or `assignInsn` null -> `null == field` -> false
					_ => false,
				}
			})
	})
}

/// Kotlin `private fun getGetterAlias(fieldAlias: String): String`.
fn get_getter_alias(field_alias: &JStr) -> JStr {
	// JAVA: `fieldAlias.replaceFirstChar { if (it.isLowerCase()) it.titlecase(Locale.ROOT) else
	// it.toString() }` -- empty string stays empty; otherwise the first UTF-16 unit is replaced
	// (19l: `Character.toTitleCase` of the first unit) and the rest appended unchanged.
	let capitalized = if field_alias.is_empty() {
		field_alias.clone()
	} else {
		let it = field_alias.char_at(0);
		let mut sb = JStrBuilder::new();
		if character_is_lower_case(it) {
			sb.append_char(character_to_title_case(it));
		} else {
			sb.append_char(it);
		}
		sb.append(&field_alias.substring_from(1));
		sb.build()
	};
	let mut sb = JStrBuilder::new();
	sb.append_str("get").append(&capitalized);
	sb.build()
}

// untested & overly complicated
/// Kotlin `fun parseDefaultMethods(cls: ClassNode): List<MethodRename>`.
pub fn parse_default_methods(cx: &Ctx<'_>, cls: ClassId) -> Vec<MethodRename> {
	let root: &RootNode = &*cx.root;
	let possible_mth_list: Vec<MethodId> = ClassNode::get_methods(root, cls)
		.iter()
		.copied()
		.filter(|&it| {
			MethodNode::get_access_flags(root, it).is_static()
				&& MethodNode::get_access_flags(root, it).is_synthetic()
				// JAVA: `it.argTypes.run { .. }` -- receiver evaluated once (19i)
				&& {
					let arg_types = MethodNode::get_arg_types(root, it);
					let size = arg_types.len();
					size > 3
						&& arg_types[0].is_object()
						&& arg_types[0].get_object() == ClassNode::get_full_name(root, cls)
						&& arg_types[size - 2].is_primitive()
						&& arg_types[size - 2].get_primitive_type() == Some(PrimitiveType::INT)
						&& arg_types[size - 1].is_object()
						&& arg_types[size - 1].get_object() == JStr::from(CLASS_OBJECT)
				}
		})
		.collect();

	// JAVA: separate eager stage: the predicate can throw (NPE on a null exitBlock / iDom).
	let insn_list: Vec<MethodId> = possible_mth_list
		.into_iter()
		.filter(|&it| {
			cx.with_body_view(it, |vcx| {
				let run1 = {
					// JAVA: `it.exitBlock.run { iDom != null && iDom.instructions.firstOrNull()?.type
					// == InsnType.RETURN \n iDom.iDom != null }` -- the first line is a discarded
					// expression statement (no effect, short-circuits before any NPE); only
					// `iDom.iDom != null` is the lambda's value. Platform types: a null exitBlock /
					// iDom dereference throws NPE.
					let exit_block = MethodNode::get_exit_block(vcx, it).expect("NPE: exitBlock");
					let _ = BlockNode::get_i_dom(vcx, exit_block).is_some()
						&& BlockNode::get_instructions(vcx, BlockNode::get_i_dom(vcx, exit_block).expect("NPE: iDom"))
							.first()
							.map(|&insn| InsnNode::get_type(vcx, insn))
							== Some(InsnType::RETURN);
					BlockNode::get_i_dom(vcx, BlockNode::get_i_dom(vcx, exit_block).expect("NPE: iDom")).is_some()
				};
				run1 && {
					// JAVA: `it.exitBlock.iDom.iDom.run { instructions.firstOrNull() is InvokeNode }`
					let block = exit_i_dom_i_dom(vcx, it);
					BlockNode::get_instructions(vcx, block).first().is_some_and(|&insn| is_invoke_node(vcx, insn))
				}
			})
		})
		.collect();

	let remapped: Vec<(MethodId, MethodId)> = insn_list
		.into_iter()
		.filter_map(|it| {
			let call_mth = cx.with_body_view(it, |vcx| {
				let block = exit_i_dom_i_dom(vcx, it);
				let insn = *BlockNode::get_instructions(vcx, block)
					.first()
					.expect("NoSuchElementException: List is empty.");
				// JAVA: `as InvokeNode`
				if !is_invoke_node(vcx, insn) {
					panic!("ClassCastException: InsnNode cannot be cast to InvokeNode");
				}
				InvokeNode::get_call_mth(vcx, insn)
			});
			// JAVA: `cls.searchMethodByShortId(..)?.run { it to this }`
			ClassNode::search_method_by_short_id(root, cls, &MethodInfo::get_short_id(root, call_mth))
				.map(|this| (it, this))
		})
		.collect();

	remapped
		.into_iter()
		.map(|(default_method, original_method)| MethodRename {
			mth: default_method,
			alias: get_default_method_alias(&MethodNode::get_alias(root, original_method)),
		})
		.collect()
}

/// Kotlin `private fun getDefaultMethodAlias(alias: String): String = "$alias\$default"`.
fn get_default_method_alias(alias: &JStr) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append(alias).append_str("$default");
	sb.build()
}

// ---- not Kotlin members: shared shapes of the expressions above ----

/// `mth.exitBlock.iDom.iDom` with Kotlin platform-type semantics (null dereference -> NPE).
/// `vcx` must be a body view of `mth`.
fn exit_i_dom_i_dom(vcx: &Ctx<'_>, mth: MethodId) -> BlockId {
	let exit_block = MethodNode::get_exit_block(vcx, mth).expect("NPE: exitBlock");
	let i_dom = BlockNode::get_i_dom(vcx, exit_block).expect("NPE: iDom");
	BlockNode::get_i_dom(vcx, i_dom).expect("NPE: iDom")
}

/// `insn is InvokeNode`: InvokeNode and its subclasses (InvokeCustomNode, InvokeCustomRawNode,
/// InvokePolymorphicNode).
fn is_invoke_node(vcx: &Ctx<'_>, insn: InsnId) -> bool {
	matches!(
		insn_kind(vcx, insn),
		InsnNodeKind::InvokeNode(_)
			| InsnNodeKind::InvokeCustomNode(_)
			| InsnNodeKind::InvokeCustomRawNode(_)
			| InsnNodeKind::InvokePolymorphicNode(_)
	)
}

/// The subclass kind of an insn of the viewed body (for Kotlin `is` / `as?`).
fn insn_kind<'a>(vcx: &'a Ctx<'_>, insn: InsnId) -> &'a InsnNodeKind {
	InsnNode::get_kind(vcx, insn)
}

/// Kotlin `Char.isLowerCase()` = `Character.isLowerCase(char)` (JDK semantics: general category
/// Ll or the Other_Lowercase property, not Ll alone).
fn character_is_lower_case(c: u16) -> bool {
	Character::is_lower_case(c)
}

/// Kotlin `Char.titlecase(Locale.ROOT)` as PORTING.md 19l fixes it: `Character.toTitleCase(char)`.
fn character_to_title_case(c: u16) -> u16 {
	Character::to_title_case(c)
}
