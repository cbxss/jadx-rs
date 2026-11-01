// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/utils/ToStringParser.kt

use jadx_core::core::consts;
use jadx_core::core::dex::info::class_info::ClassInfo;
use jadx_core::core::dex::info::method_info::MethodInfo;
use jadx_core::core::dex::instructions::args::insn_arg::InsnArg;
use jadx_core::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use jadx_core::core::dex::instructions::args::register_arg::RegisterArg;
use jadx_core::core::dex::instructions::args::ssa_var::SSAVar;
use jadx_core::core::dex::instructions::const_string_node::ConstStringNode;
use jadx_core::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use jadx_core::core::dex::instructions::insn_type::InsnType;
use jadx_core::core::dex::instructions::invoke_node::InvokeNode;
use jadx_core::core::dex::instructions::invoke_type::InvokeType;
use jadx_core::core::dex::instructions::mods::constructor_insn::ConstructorInsn;
use jadx_core::core::dex::nodes::block_node::BlockNode;
use jadx_core::core::dex::nodes::class_node::ClassNode;
use jadx_core::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use jadx_core::core::dex::nodes::method_node::MethodNode;
use jadx_core::core::utils::block_utils;
use jadx_core::ir::context::Ctx;
use jadx_core::ir::{ArgId, BlockId, FieldInfoId, InsnId, MethodId};
use jadx_java::java::exceptions::{java_try, ILLEGAL_ARGUMENT_EXCEPTION};
use jadx_java::java::jstr;
use jadx_java::java::{JList, JStr};

use crate::plugins::kotlin::metadata::model::kotlin_rename_results::{FieldRename, ToStringRename};

/// Kotlin `class ToStringParser private constructor(mthToString: MethodNode)`.
pub struct ToStringParser {
	is_started: bool,
	is_first_processed: bool,
	is_finished: bool,
	pending_alias: Option<JStr>,
	cls_alias: Option<JStr>,
	// JAVA: `MutableList<Pair<String, FieldInfo>> = mutableListOf()`; never escapes the parser
	// (19k) -> `Vec`; `Pair` -> tuple (19m).
	list: Vec<(JStr, FieldInfoId)>,
}

impl ToStringParser {
	/// Kotlin `val isSuccess: Boolean get() = isStarted && isFinished`.
	pub fn is_success(&self) -> bool {
		self.is_started && self.is_finished
	}

	/// Private primary constructor: property initializers, then the `init {}` block (19b).
	// JAVA: the parser reads the body of `mthToString`, which need not be `cx.mth` (it is called
	// from a class-level pass through `KotlinUtils.parseToString(cls)`), so every read goes
	// through `with_body_view(mth_to_string, ..)`.
	fn new(cx: &Ctx<'_>, mth_to_string: MethodId) -> ToStringParser {
		let mut this = ToStringParser {
			is_started: false,
			is_first_processed: false,
			is_finished: false,
			pending_alias: None,
			cls_alias: None,
			list: Vec::new(),
		};
		cx.with_body_view(mth_to_string, |cx| {
			let blocks: JList<BlockId> =
				block_utils::build_simple_path(cx, MethodNode::get_enter_block(cx, mth_to_string));
			for &block in blocks.iter() {
				for &insn in BlockNode::get_instructions(cx, block) {
					this.process(cx, insn);
				}
			}
		});
		this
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
			let arg: ArgId = InsnNode::get_arg(cx, insn, 1);

			// invoke with const string
			// JAVA: `arg.isInsnWrap && arg is InsnWrapArg` -- `isInsnWrap` is true only for the
			// InsnWrapArg kind, so it also covers the `is` check (the arg kind is jadx-core private).
			if InsnArg::is_insn_wrap(cx, arg)
				&& InsnNode::get_type(cx, InsnWrapArg::get_wrap_insn(cx, arg)) == InsnType::CONST_STR
			{
				// JAVA: `(arg.wrapInsn as ConstStringNode).string` (cast panics like Kotlin `as`).
				let const_str: Option<JStr> = ConstStringNode::get_string(cx, InsnWrapArg::get_wrap_insn(cx, arg));
				// JAVA: `requireNotNull(constStr) { "Failed to get const String" }` (19e)
				let Some(const_str) = const_str else {
					jadx_java::jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Failed to get const String");
				};
				self.handle_string(&const_str);
			}

			// invoke with register
			// JAVA: `arg.isRegister && arg is RegisterArg` -- `isRegister` is true only for the
			// RegisterArg kind, so it also covers the `is` check.
			if InsnArg::is_register(cx, arg) {
				// JAVA: `arg.sVar.assignInsn`; a null `sVar` is an NPE (caught by `parse`'s runCatching).
				let assign: Option<InsnId> = assign_insn_of(cx, arg);
				// basic argument
				if let Some(assign) = assign.filter(|&a| is_index_insn_node(cx, a)) {
					// JAVA: `(arg.sVar.assignInsn as IndexInsnNode).index as? FieldInfo`
					// (re-reads the same, unchanged assign insn).
					let info: Option<FieldInfoId> = match IndexInsnNode::get_index(cx, assign) {
						InsnIndex::Field(f) => Some(*f),
						_ => None,
					};
					let Some(info) = info else {
						jadx_java::jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Failed to get FieldInfo from index");
					};
					self.handle_field_info(info);
				}

				// string formatted argument, for rare cases like Arrays.toString(...)
				if let Some(assign) = assign {
					if is_invoke_node(cx, assign)
						&& InvokeNode::get_invoke_type(cx, assign) == InvokeType::STATIC
						&& InsnNode::get_args_count(cx, assign) == 1
					{
						let prev_arg: ArgId = InsnNode::get_arg(cx, assign, 0);
						// JAVA: `prevArg.isRegister && prevArg is RegisterArg` (see above).
						if InsnArg::is_register(cx, prev_arg) {
							let prev_assign: Option<InsnId> = assign_insn_of(cx, prev_arg);
							if let Some(prev_assign) = prev_assign.filter(|&a| is_index_insn_node(cx, a)) {
								let info: Option<FieldInfoId> = match IndexInsnNode::get_index(cx, prev_assign) {
									InsnIndex::Field(f) => Some(*f),
									_ => None,
								};
								let Some(info) = info else {
									jadx_java::jthrow!(
										ILLEGAL_ARGUMENT_EXCEPTION,
										"Failed to get nested FieldInfo from index"
									);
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
		// JAVA: Kotlin `substringBefore/After/BeforeLast` return the whole string when the
		// delimiter is missing (19l) -> `jstr::kt_*` helpers.
		if !self.is_first_processed {
			self.cls_alias = Some(jstr::kt_substring_before_char(string, b'(' as u16));
			self.pending_alias = Some(jstr::kt_substring_before_last_char(
				&jstr::kt_substring_after_char(string, b'(' as u16),
				b'=' as u16,
			));
			self.is_first_processed = true;
		} else {
			self.pending_alias = Some(jstr::kt_substring_before_last_char(
				&jstr::kt_substring_after_string(string, &JStr::from(", ")),
				b'=' as u16,
			));
		}
	}

	fn handle_field_info(&mut self, field_info: FieldInfoId) {
		// JAVA: `requireNotNull(pendingAlias) { "No pending alias found" } to fieldInfo`
		let Some(pending_alias) = self.pending_alias.clone() else {
			jadx_java::jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "No pending alias found");
		};
		self.list.push((pending_alias, field_info));
		self.pending_alias = None;
	}

	// companion object

	/// Kotlin `companion object { fun parse(mth: MethodNode): ToStringRename? }`.
	pub fn parse(cx: &Ctx<'_>, mth: MethodId) -> Option<ToStringRename> {
		// JAVA: `kotlin.runCatching { ToStringParser(mth) }.getOrNull()` (19i).
		let parser: Option<ToStringParser> = java_try(|| Ok(ToStringParser::new(cx, mth))).ok();
		// JAVA: `if (parser?.isSuccess != true) return null`
		let parser = match parser {
			Some(p) if p.is_success() => p,
			_ => return None,
		};

		let cls = MethodNode::get_parent_class(&*cx.root, mth);
		let ToStringParser { cls_alias, list, .. } = parser;
		Some(ToStringRename {
			cls,
			cls_alias,
			fields: list
				.into_iter()
				.filter_map(|(alias, field_info)| {
					// JAVA: `cls.searchField(fieldInfo) ?: return@mapNotNull null`
					let field = ClassNode::search_field(&*cx.root, cls, field_info)?;
					Some(FieldRename { field, alias })
				})
				.collect(),
		})
	}
}

/// Kotlin `arg.sVar.assignInsn` on a `RegisterArg`.
fn assign_insn_of(cx: &Ctx<'_>, arg: ArgId) -> Option<InsnId> {
	let s_var = RegisterArg::get_s_var(cx, arg).expect("NPE: arg.sVar");
	SSAVar::get_assign_insn(cx, s_var)
}

/// Kotlin `x is IndexInsnNode`.
fn is_index_insn_node(cx: &Ctx<'_>, insn: InsnId) -> bool {
	matches!(InsnNode::get_kind(cx, insn), InsnNodeKind::IndexInsnNode(_))
}

/// Kotlin `x is InvokeNode` (includes the subclasses).
fn is_invoke_node(cx: &Ctx<'_>, insn: InsnId) -> bool {
	matches!(
		InsnNode::get_kind(cx, insn),
		InsnNodeKind::InvokeNode(_)
			| InsnNodeKind::InvokeCustomNode(_)
			| InsnNodeKind::InvokeCustomRawNode(_)
			| InsnNodeKind::InvokePolymorphicNode(_)
	)
}

fn is_start_string_builder(cx: &Ctx<'_>, inst: InsnId) -> bool {
	matches!(InsnNode::get_kind(cx, inst), InsnNodeKind::ConstructorInsn(_))
		&& ConstructorInsn::is_new_instance(cx, inst)
		&& ClassInfo::get_full_name(&*cx.root, MethodInfo::get_decl_class(&*cx.root, ConstructorInsn::get_call_mth(cx, inst)))
			== JStr::from(consts::CLASS_STRING_BUILDER)
}

fn is_append_invoke(cx: &Ctx<'_>, inst: InsnId) -> bool {
	is_invoke_node(cx, inst)
		&& ClassInfo::get_full_name(&*cx.root, MethodInfo::get_decl_class(&*cx.root, InvokeNode::get_call_mth(cx, inst)))
			== JStr::from(consts::CLASS_STRING_BUILDER)
		&& MethodInfo::get_name(&*cx.root, InvokeNode::get_call_mth(cx, inst)) == JStr::from("append")
		&& InsnNode::get_args_count(cx, inst) == 2
}

fn is_to_string(cx: &Ctx<'_>, inst: InsnId) -> bool {
	is_invoke_node(cx, inst)
		&& ClassInfo::get_full_name(&*cx.root, MethodInfo::get_decl_class(&*cx.root, InvokeNode::get_call_mth(cx, inst)))
			== JStr::from(consts::CLASS_STRING_BUILDER)
		&& MethodInfo::get_short_id(&*cx.root, InvokeNode::get_call_mth(cx, inst))
			== JStr::from(consts::MTH_TOSTRING_SIGNATURE)
}
