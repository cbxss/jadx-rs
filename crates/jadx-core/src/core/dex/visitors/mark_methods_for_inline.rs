// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/MarkMethodsForInline.java

use jadx_input_api::api::plugins::input::data::access_flags;

use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::method_inline_attr::MethodInlineAttr;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::fixaccessmodifiers::fix_access_modifiers;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::utils::block_utils;
use crate::core::utils::list_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, AttrRef, ClassId, InsnId, MethodId, MethodInfoId, SsaVarId};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::{JList, JResult, JStr, JStrBuilder};

/// Java:
/// ```java
/// @JadxVisitor(
/// 		name = "MarkMethodsForInline",
/// 		desc = "Mark synthetic static methods for inline",
/// 		runAfter = {
/// 				FixAccessModifiers.class,
/// 				ClassModifier.class
/// 		}
/// )
/// public class MarkMethodsForInline extends AbstractVisitor
/// ```
///
/// Value class (TYPES.tsv scope `value`, identity equality), no fields.
pub struct MarkMethodsForInline;

impl MarkMethodsForInline {
	/// Implicit default constructor.
	pub fn new() -> MarkMethodsForInline {
		MarkMethodsForInline
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`
	/// (OVERLOADS.tsv: `visit_method_node`).
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		process(cx, mth);
		Ok(())
	}
}

/// Java `Object.getClass()` for `MarkMethodsForInline`.
impl crate::java::JavaObject for MarkMethodsForInline {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.MarkMethodsForInline"
	}
}

impl IDexTreeVisitor for MarkMethodsForInline {
	/// Inherited `AbstractVisitor.getName()`: `getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("MarkMethodsForInline")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// no op implementation
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Java `visit(MethodNode)` override: delegates to the inherent method.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		MarkMethodsForInline::visit_method_node(self, cx, mth)
	}
}

/// Java `public static @Nullable MethodInlineAttr process(MethodNode mth)`.
///
/// @return null if method can't be analyzed (not loaded)
///
/// `mth` can differ from the caller's current method (other passes call this for invoked
/// methods), so the body work runs on a context reborrowed for `mth`.
pub fn process(cx: &mut Ctx<'_>, mth: MethodId) -> Option<AttrRef<MethodInlineAttr>> {
	let cx = &mut cx.for_mth(mth);
	// Closure result: `Some(v)` = Java `return v` inside the try; `None` = fall out of the try.
	let r: JResult<Option<Option<AttrRef<MethodInlineAttr>>>> = java_try(|| {
		let mia: Option<AttrRef<MethodInlineAttr>> =
			cx.root.arenas.methods[mth].get::<MethodInlineAttr>(&a_type::METHOD_INLINE);
		if mia.is_some() {
			return Ok(Some(mia));
		}
		if cx.root.arenas.methods[mth].contains_a_flag(AFlag::METHOD_CANDIDATE_FOR_INLINE) {
			if MethodNode::get_basic_blocks(cx, mth).is_none() {
				return Ok(Some(None));
			}
			let inlined: Option<AttrRef<MethodInlineAttr>> = inline_mth(cx, mth);
			if inlined.is_some() {
				return Ok(Some(inlined));
			}
		}
		Ok(None)
	});
	match r {
		Ok(Some(v)) => return v,
		Ok(None) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			MethodNode::add_warn_comment_string_throwable(
				cx.root,
				mth,
				JStr::from("Method inline analysis failed"),
				e,
			);
		}
		// not an Exception (an Error): unchecked, propagate
		Err(e) => throw(e),
	}
	Some(MethodInlineAttr::inline_not_needed(cx.root, mth))
}

/// Java `@Nullable private static MethodInlineAttr inlineMth(MethodNode mth)`.
fn inline_mth(cx: &mut Ctx<'_>, mth: MethodId) -> Option<AttrRef<MethodInlineAttr>> {
	let insns: JList<InsnId> = {
		let blocks = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()");
		block_utils::collect_insns_with_limit(cx, blocks, 2)
	};
	let insns_count = insns.len() as i32;
	if insns_count == 0 {
		return None;
	}
	if insns_count == 1 {
		let insn: InsnId = insns[0];
		if InsnNode::get_type(cx, insn) == InsnType::RETURN && InsnNode::get_args_count(cx, insn) == 1 {
			// synthetic field getter
			// set arg from 'return' instruction
			let arg: ArgId = InsnNode::get_arg(cx, insn, 0);
			if !InsnArg::is_insn_wrap(cx, arg) {
				return None;
			}
			let unwrapped: InsnId = InsnWrapArg::un_wrap_with_copy(cx, arg);
			return add_inline_attr(cx, mth, unwrapped, true);
		}
		// method invoke
		return add_inline_attr(cx, mth, insn, false);
	}
	if insns_count == 2 && InsnNode::get_type(cx, insns[1]) == InsnType::RETURN {
		let first_insn: InsnId = insns[0];
		let ret_insn: InsnId = insns[1];
		if InsnNode::get_args_count(cx, ret_insn) == 0 || is_synthetic_access_pattern(cx, mth, first_insn, ret_insn) {
			return add_inline_attr(cx, mth, first_insn, false);
		}
	}
	// TODO: inline field arithmetics. Disabled tests: TestAnonymousClass3a and TestAnonymousClass5
	None
}

/// Java `private static boolean isSyntheticAccessPattern(MethodNode mth, InsnNode firstInsn,
/// InsnNode retInsn)`.
fn is_synthetic_access_pattern(cx: &Ctx<'_>, mth: MethodId, first_insn: InsnId, ret_insn: InsnId) -> bool {
	let mth_regs: &[ArgId] = MethodNode::get_arg_regs(cx, mth);
	match InsnNode::get_type(cx, first_insn) {
		InsnType::IGET => {
			mth_regs.len() == 1
				&& InsnArg::is_same_var_register_arg(
					cx,
					InsnNode::get_arg(cx, ret_insn, 0),
					InsnNode::get_result(cx, first_insn),
				) && InsnArg::is_same_var_register_arg(cx, InsnNode::get_arg(cx, first_insn, 0), Some(mth_regs[0]))
		}
		InsnType::SGET => {
			mth_regs.is_empty()
				&& InsnArg::is_same_var_register_arg(
					cx,
					InsnNode::get_arg(cx, ret_insn, 0),
					InsnNode::get_result(cx, first_insn),
				)
		}

		InsnType::IPUT => {
			mth_regs.len() == 2
				&& InsnArg::is_same_var_register_arg(cx, InsnNode::get_arg(cx, ret_insn, 0), Some(mth_regs[1]))
				&& InsnArg::is_same_var_register_arg(cx, InsnNode::get_arg(cx, first_insn, 0), Some(mth_regs[1]))
				&& InsnArg::is_same_var_register_arg(cx, InsnNode::get_arg(cx, first_insn, 1), Some(mth_regs[0]))
		}
		InsnType::SPUT => {
			mth_regs.len() == 1
				&& InsnArg::is_same_var_register_arg(cx, InsnNode::get_arg(cx, ret_insn, 0), Some(mth_regs[0]))
				&& InsnArg::is_same_var_register_arg(cx, InsnNode::get_arg(cx, first_insn, 0), Some(mth_regs[0]))
		}

		InsnType::INVOKE => {
			if !InsnArg::is_same_var_register_arg(
				cx,
				InsnNode::get_arg(cx, ret_insn, 0),
				InsnNode::get_result(cx, first_insn),
			) {
				return false;
			}
			list_utils::ordered_equals(
				MethodNode::get_arg_regs(cx, mth),
				InsnNode::get_arg_list(cx, first_insn),
				|mth_arg: &ArgId, insn_arg: &ArgId| InsnArg::is_same_var_register_arg(cx, *insn_arg, Some(*mth_arg)),
			)
		}
		_ => false,
	}
}

/// Java `private static @Nullable MethodInlineAttr addInlineAttr(MethodNode mth, InsnNode insn,
/// boolean isCopy)`.
fn add_inline_attr(cx: &mut Ctx<'_>, mth: MethodId, insn: InsnId, is_copy: bool) -> Option<AttrRef<MethodInlineAttr>> {
	if !fix_visibility_of_inline_code(cx, mth, insn) {
		if is_copy {
			unbind_ssa_vars(cx, insn);
		}
		return None;
	}
	let inl_insn: InsnId = if is_copy { insn } else { InsnNode::copy_without_result(cx, insn) };
	unbind_ssa_vars(cx, inl_insn);
	Some(MethodInlineAttr::mark_for_inline(cx, mth, inl_insn))
}

/// Java `private static void unbindSsaVars(InsnNode insn)`.
fn unbind_ssa_vars(cx: &mut Ctx<'_>, insn: InsnId) {
	InsnNode::visit_args_consumer(cx, insn, &mut |cx: &mut Ctx<'_>, arg: ArgId| {
		if InsnArg::is_register(cx, arg) {
			let reg: ArgId = arg;
			let ssa_var: Option<SsaVarId> = RegisterArg::get_s_var(cx, reg);
			if let Some(ssa_var) = ssa_var {
				SSAVar::remove_use(cx, ssa_var, reg);
				RegisterArg::reset_ssa_var(cx, reg);
			}
		}
	});
}

/// Java `private static boolean fixVisibilityOfInlineCode(MethodNode mth, InsnNode insn)`.
fn fix_visibility_of_inline_code(cx: &mut Ctx<'_>, mth: MethodId, insn: InsnId) -> bool {
	let new_vis_flag: i32 = access_flags::PUBLIC; // TODO: calculate more precisely
	let insn_type: InsnType = InsnNode::get_type(cx, insn);
	if insn_type == InsnType::INVOKE {
		// Java `(InvokeNode) insn`: InvokeNode and its subclasses.
		match &cx.body().insns[insn].kind {
			InsnNodeKind::InvokeNode(..)
			| InsnNodeKind::InvokeCustomNode(..)
			| InsnNodeKind::InvokeCustomRawNode(..)
			| InsnNodeKind::InvokePolymorphicNode(..) => {}
			_ => panic!("ClassCastException: InsnNode cannot be cast to InvokeNode"),
		}
		let invoke: InsnId = insn;
		let call_mth: MethodInfoId = InvokeNode::get_call_mth(cx, invoke);
		let call_mth_node: Option<MethodId> = cx.root.resolve_method(call_mth);
		// JAVA: callMthNode.root() is the same RootNode as mth.root()
		if let Some(call_mth_node) = call_mth_node {
			if !cx.root.get_args().is_respect_bytecode_acc_modifiers() {
				fix_access_modifiers::change_visibility(cx.root, CodeNodeRef::Method(call_mth_node), new_vis_flag);
			}
		}
		return true;
	}
	if insn_type == InsnType::ONE_ARG {
		let arg: ArgId = InsnNode::get_arg(cx, insn, 0);
		if !InsnArg::is_insn_wrap(cx, arg) {
			return false;
		}
		let wrap_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, arg);
		return fix_visibility_of_inline_code(cx, mth, wrap_insn);
	}
	if matches!(cx.body().insns[insn].kind, InsnNodeKind::IndexInsnNode(..)) {
		let index_obj: &InsnIndex = IndexInsnNode::get_index(cx, insn);
		if matches!(index_obj, InsnIndex::Field(..)) {
			// field access must be already fixed in ModVisitor.fixFieldUsage method
			return true;
		}
	}
	let mut msg = JStrBuilder::new();
	msg.append_str("Can't inline method, not implemented redirect type for insn: ");
	msg.append(&InsnNode::to_jstring(cx, insn));
	MethodNode::add_debug_comment(cx.root, mth, msg.build());
	false
}

/// Java `@JadxVisitor` annotation on the class (elements as quoted in the class doc above);
/// read by `JadxVisitorsOrderTest` (see jadx_visitor.rs).
pub fn jadx_visitor() -> crate::core::dex::visitors::jadx_visitor::JadxVisitor {
	// JAVA: runAfter = { FixAccessModifiers.class, ClassModifier.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.fixaccessmodifiers.FixAccessModifiers"),
		crate::java::JClass::of("jadx.core.dex.visitors.ClassModifier"),
	];
	crate::core::dex::visitors::jadx_visitor::JadxVisitor::new(JStr::from("MarkMethodsForInline"), JStr::from("Mark synthetic static methods for inline"))
		.with_run_after(RUN_AFTER)
}
