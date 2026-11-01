// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/utils/ToStringParser.kt

use crate::core::consts;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::const_string_node::ConstStringNode;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::invoke_type::InvokeType;
use crate::core::dex::instructions::mods::constructor_insn::ConstructorInsn;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::utils::block_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, FieldInfoId, InsnId, MethodId};
use crate::java::exceptions::{java_try, ILLEGAL_ARGUMENT_EXCEPTION, NULL_POINTER_EXCEPTION};
use crate::java::{JStr, JavaThrowable};
use crate::jthrow;
use crate::plugins::kotlin::metadata::model::kotlin_rename_results::{FieldRename, ToStringRename};

/// Kotlin `class ToStringParser private constructor(mthToString: MethodNode)`.
struct ToStringParser {
	is_started: bool,
	is_first_processed: bool,
	is_finished: bool,
	pending_alias: Option<JStr>,
	cls_alias: Option<JStr>,
	list: Vec<(JStr, FieldInfoId)>,
}

impl ToStringParser {
	/// Constructor + `init` block: walks the simple path from the enter block.
	/// `cx` is a context for `mth_to_string`.
	fn new(cx: &Ctx<'_>, mth_to_string: MethodId) -> ToStringParser {
		let mut this = ToStringParser {
			is_started: false,
			is_first_processed: false,
			is_finished: false,
			pending_alias: None,
			cls_alias: None,
			list: Vec::new(),
		};
		let blocks: Vec<BlockId> =
			block_utils::build_simple_path(cx, MethodNode::get_enter_block(cx, mth_to_string)).to_vec();
		for block in blocks {
			for insn in BlockNode::get_instructions(cx, block).to_vec() {
				this.process(cx, insn);
			}
		}
		this
	}

	/// Kotlin `val isSuccess: Boolean get() = isStarted && isFinished`.
	fn is_success(&self) -> bool {
		self.is_started && self.is_finished
	}

	fn process(&mut self, cx: &Ctx<'_>, insn: InsnId) {
		if !self.is_started {
			self.is_started = is_start_string_builder(cx, insn);
			return;
		}
		if self.is_finished {
			return;
		}

		if is_append_invoke(cx, insn) {
			let arg = InsnNode::get_arg(cx, insn, 1);

			// invoke with const string
			if InsnArg::is_insn_wrap(cx, arg)
				&& matches!(cx.body().args[arg].kind, InsnArgKind::InsnWrapArg(_))
				&& InsnNode::get_type(cx, InsnWrapArg::get_wrap_insn(cx, arg)) == InsnType::CONST_STR
			{
				let const_str: Option<JStr> = ConstStringNode::get_string(cx, InsnWrapArg::get_wrap_insn(cx, arg));
				let Some(const_str) = const_str else {
					jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Failed to get const String");
				};
				self.handle_string(&const_str);
			}

			// invoke with register
			if InsnArg::is_register(cx, arg) && is_register_arg(cx, arg) {
				let assign = SSAVar::get_assign_insn(cx, s_var_of(cx, arg));
				// basic argument
				if let Some(assign) = assign.filter(|a| is_index_insn(cx, *a)) {
					let info = field_info_index(cx, assign);
					let Some(info) = info else {
						jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Failed to get FieldInfo from index");
					};
					self.handle_field_info(info);
				}

				// string formatted argument, for rare cases like Arrays.toString(...)
				if let Some(assign) = assign {
					if is_invoke_node(cx, assign)
						&& InvokeNode::get_invoke_type(cx, assign) == InvokeType::STATIC
						&& InsnNode::get_args_count(cx, assign) == 1
					{
						let prev_arg = InsnNode::get_arg(cx, assign, 0);
						if InsnArg::is_register(cx, prev_arg) && is_register_arg(cx, prev_arg) {
							let prev_assign = SSAVar::get_assign_insn(cx, s_var_of(cx, prev_arg));
							if let Some(prev_assign) = prev_assign.filter(|a| is_index_insn(cx, *a)) {
								let info = field_info_index(cx, prev_assign);
								let Some(info) = info else {
									jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Failed to get nested FieldInfo from index");
								};
								self.handle_field_info(info);
							}
						}
					}
				}
			}

			return;
		}

		self.is_finished = is_to_string(cx, insn);
	}

	fn handle_string(&mut self, string: &JStr) {
		if let Some(pending_alias) = &self.pending_alias {
			tracing::warn!("Skipping pending alias: '{}'", pending_alias);
		}
		if !self.is_first_processed {
			self.cls_alias = Some(substring_before_char(string, '('));
			self.pending_alias = Some(substring_before_last_char(&substring_after_char(string, '('), '='));
			self.is_first_processed = true;
		} else {
			self.pending_alias = Some(substring_before_last_char(&substring_after_str(string, ", "), '='));
		}
	}

	fn handle_field_info(&mut self, field_info: FieldInfoId) {
		let Some(pending_alias) = self.pending_alias.take() else {
			jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "No pending alias found");
		};
		self.list.push((pending_alias, field_info));
	}
}

/// Kotlin `companion object { fun parse(mth: MethodNode): ToStringRename? }`.
pub fn parse(cx: &mut Ctx<'_>, mth: MethodId) -> Option<ToStringRename> {
	// kotlin.runCatching { ToStringParser(mth) }.getOrNull(): every Throwable gives null.
	let parser = {
		let cx = cx.for_mth(mth);
		java_try(|| Ok(ToStringParser::new(&cx, mth))).ok()
	};
	let parser = parser?;
	if !parser.is_success() {
		return None;
	}

	let cls = MethodNode::get_parent_class(&*cx.root, mth);
	let root = &*cx.root;
	Some(ToStringRename {
		cls,
		cls_alias: parser.cls_alias.clone(),
		fields: parser
			.list
			.iter()
			.filter_map(|(alias, field_info)| {
				let field = ClassNode::search_field(root, cls, *field_info)?;
				Some(FieldRename { field, alias: alias.clone() })
			})
			.collect(),
	})
}

fn is_start_string_builder(cx: &Ctx<'_>, inst: InsnId) -> bool {
	matches!(cx.body().insns[inst].kind, InsnNodeKind::ConstructorInsn(_))
		&& ConstructorInsn::is_new_instance(cx, inst)
		&& decl_class_full_name(cx, ConstructorInsn::get_call_mth(cx, inst)) == JStr::from(consts::CLASS_STRING_BUILDER)
}

fn is_append_invoke(cx: &Ctx<'_>, inst: InsnId) -> bool {
	if !is_invoke_node(cx, inst) {
		return false;
	}
	let call_mth = InvokeNode::get_call_mth(cx, inst);
	decl_class_full_name(cx, call_mth) == JStr::from(consts::CLASS_STRING_BUILDER)
		&& MethodInfo::get_name(&*cx.root, call_mth) == JStr::from("append")
		&& InsnNode::get_args_count(cx, inst) == 2
}

fn is_to_string(cx: &Ctx<'_>, inst: InsnId) -> bool {
	if !is_invoke_node(cx, inst) {
		return false;
	}
	let call_mth = InvokeNode::get_call_mth(cx, inst);
	decl_class_full_name(cx, call_mth) == JStr::from(consts::CLASS_STRING_BUILDER)
		&& MethodInfo::get_short_id(&*cx.root, call_mth) == JStr::from(consts::MTH_TOSTRING_SIGNATURE)
}

fn decl_class_full_name(cx: &Ctx<'_>, mth: crate::ir::MethodInfoId) -> JStr {
	ClassInfo::get_full_name(&*cx.root, MethodInfo::get_decl_class(&*cx.root, mth))
}

/// Kotlin `inst is InvokeNode` (the subclasses included).
fn is_invoke_node(cx: &Ctx<'_>, inst: InsnId) -> bool {
	matches!(
		cx.body().insns[inst].kind,
		InsnNodeKind::InvokeNode(..)
			| InsnNodeKind::InvokeCustomNode(..)
			| InsnNodeKind::InvokeCustomRawNode(..)
			| InsnNodeKind::InvokePolymorphicNode(..)
	)
}

fn is_index_insn(cx: &Ctx<'_>, inst: InsnId) -> bool {
	matches!(cx.body().insns[inst].kind, InsnNodeKind::IndexInsnNode(_))
}

/// Kotlin `arg is RegisterArg` (subclasses are part of the `RegisterArg` kind).
fn is_register_arg(cx: &Ctx<'_>, arg: ArgId) -> bool {
	matches!(cx.body().args[arg].kind, InsnArgKind::RegisterArg(_))
}

/// Kotlin `arg.sVar` used as non-null (platform type): NPE when unset.
fn s_var_of(cx: &Ctx<'_>, arg: ArgId) -> crate::ir::SsaVarId {
	match RegisterArg::get_s_var(cx, arg) {
		Some(v) => v,
		None => crate::java::exceptions::throw(JavaThrowable::without_message(&NULL_POINTER_EXCEPTION)),
	}
}

/// Kotlin `(assign as IndexInsnNode).index as? FieldInfo`.
fn field_info_index(cx: &Ctx<'_>, insn: InsnId) -> Option<FieldInfoId> {
	match IndexInsnNode::get_index(cx, insn) {
		InsnIndex::Field(f) => Some(*f),
		_ => None,
	}
}

/// Kotlin `String.substringBefore(delimiter: Char)` (missing delimiter: the whole string).
fn substring_before_char(s: &JStr, delimiter: char) -> JStr {
	let index = s.index_of_char(delimiter as u16);
	if index == -1 { s.clone() } else { s.substring(0, index) }
}

/// Kotlin `String.substringAfter(delimiter: Char)` (missing delimiter: the whole string).
fn substring_after_char(s: &JStr, delimiter: char) -> JStr {
	let index = s.index_of_char(delimiter as u16);
	if index == -1 { s.clone() } else { s.substring_from(index + 1) }
}

/// Kotlin `String.substringAfter(delimiter: String)` (missing delimiter: the whole string).
fn substring_after_str(s: &JStr, delimiter: &str) -> JStr {
	let d = JStr::from(delimiter);
	let index = s.index_of(&d);
	if index == -1 { s.clone() } else { s.substring_from(index + d.len_utf16() as i32) }
}

/// Kotlin `String.substringBeforeLast(delimiter: Char)` (missing delimiter: the whole string).
fn substring_before_last_char(s: &JStr, delimiter: char) -> JStr {
	let index = s.last_index_of_char(delimiter as u16);
	if index == -1 { s.clone() } else { s.substring(0, index) }
}
