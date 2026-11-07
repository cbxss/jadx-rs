// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/ProcessInstructionsVisitor.java

use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::jump_info::JumpInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::base_invoke_node::BaseInvokeNode;
use crate::core::dex::instructions::fill_array_insn::FillArrayInsn;
use crate::core::dex::instructions::filled_new_array_node::FilledNewArrayNode;
use crate::core::dex::instructions::goto_node::GotoNode;
use crate::core::dex::instructions::if_node::IfNode;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::java::jsr_node::JsrNode;
use crate::core::dex::instructions::switch_data::SwitchData;
use crate::core::dex::instructions::switch_insn::SwitchInsn;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::insn_utils;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, InsnId, MethodId};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::lang::aget;
use crate::java::{JResult, JStr, JStrBuilder, JavaThrowable};

/// Java annotation on the class:
/// `@JadxVisitor(name = "Process Instructions Visitor", desc = "Init instructions info",
/// runBefore = { BlockSplitter.class })`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runBefore = { BlockSplitter.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.blocks.BlockSplitter"),
	];
	JadxVisitor::new(JStr::from("Process Instructions Visitor"), JStr::from("Init instructions info"))
		.with_run_before(RUN_BEFORE)
}

/// Java `public class ProcessInstructionsVisitor extends AbstractVisitor` (stateless).
pub struct ProcessInstructionsVisitor;

impl ProcessInstructionsVisitor {
	pub fn new() -> ProcessInstructionsVisitor {
		ProcessInstructionsVisitor
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for ProcessInstructionsVisitor {
	fn default() -> Self {
		Self::new()
	}
}

// Java `Object.getClass()` for `ProcessInstructionsVisitor`.
crate::java_object!(ProcessInstructionsVisitor, "jadx.core.dex.visitors.ProcessInstructionsVisitor");

impl IDexTreeVisitor for ProcessInstructionsVisitor {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("ProcessInstructionsVisitor")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		Ok(true)
	}

	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if MethodNode::is_no_code(cx.root, mth) {
			return Ok(());
		}

		// Java: initJumps(mth, mth.getInstructions());
		init_jumps(cx, mth);
		Ok(())
	}
}

/// Java `InsnNode[] insnByOffset` = `mth.getInstructions()` (`MethodBody.instructions`). The array
/// is mutated (`removeInsn`) while other calls touch the body, so it is re-read from its owner at
/// every use instead of being held across calls. Java NPEs on a null array at first use.
fn insns<'a>(cx: &'a Ctx<'_>, mth: MethodId) -> &'a [Option<InsnId>] {
	cx.body_of(mth).instructions.as_deref().expect("NPE: insnByOffset is null")
}

/// Java `private static void initJumps(MethodNode mth, InsnNode[] insnByOffset)`; the array is
/// `mth`'s instruction array (see `insns`).
fn init_jumps(cx: &mut Ctx<'_>, mth: MethodId) {
	let mut offset: i32 = 0;
	while (offset as usize) < insns(cx, mth).len() {
		let insn = insns(cx, mth)[offset as usize];
		let Some(insn) = insn else {
			offset = offset.wrapping_add(1);
			continue;
		};
		match InsnNode::get_type(cx, insn) {
			InsnType::SWITCH => {
				// Java: SwitchInsn sw = (SwitchInsn) insn;
				let sw = insn;
				if SwitchInsn::need_data(cx, sw) {
					attach_switch_data(cx, mth, offset, sw);
				}
				let def_case_offset = SwitchInsn::get_default_case_offset(cx, sw);
				if def_case_offset != -1 {
					add_jump(cx, mth, offset, def_case_offset);
				}
				// Java iterates the int[] returned by getTargets(); addJump never modifies it.
				let targets: Vec<i32> = SwitchInsn::get_targets(cx, sw).to_vec();
				for target in targets {
					add_jump(cx, mth, offset, target);
				}
			}

			InsnType::IF => {
				let next = get_next_insn_offset(cx, insns(cx, mth), offset);
				if next != -1 {
					add_jump(cx, mth, offset, next);
				}
				// Java: ((IfNode) insn).getTarget()
				let target = IfNode::get_target(cx, insn);
				add_jump(cx, mth, offset, target);
			}

			InsnType::GOTO => {
				// Java: ((GotoNode) insn).getTarget()
				let target = GotoNode::get_target(cx, insn);
				add_jump(cx, mth, offset, target);
			}

			InsnType::JAVA_JSR => {
				// Java: ((JsrNode) insn).getTarget()
				let target = JsrNode::get_target(cx, insn);
				add_jump(cx, mth, offset, target);
				let on_ret = get_next_insn_offset(cx, insns(cx, mth), offset);
				if on_ret != -1 {
					add_jump(cx, mth, offset, on_ret);
				}
			}

			InsnType::INVOKE => {
				if InsnNode::get_result(cx, insn).is_none() {
					// Java: ((BaseInvokeNode) insn).getCallMth().getReturnType()
					let call_mth = BaseInvokeNode::get_call_mth(cx, insn);
					let ret_type: ArgType = MethodInfo::get_return_type(cx.root, call_mth);
					merge_move_result(cx, mth, offset, insn, ret_type);
				}
			}

			InsnType::STR_CONCAT => {
				// invoke-custom with string concatenation translated directly to STR_CONCAT, merge next move-result
				if InsnNode::get_result(cx, insn).is_none() {
					merge_move_result(cx, mth, offset, insn, arg_type::STRING.clone());
				}
			}

			InsnType::FILLED_NEW_ARRAY => {
				// Java: ((FilledNewArrayNode) insn).getArrayType()
				let arr_type: ArgType = FilledNewArrayNode::get_array_type(cx, insn);
				merge_move_result(cx, mth, offset, insn, arr_type);
			}

			InsnType::FILL_ARRAY => {
				// Java: FillArrayInsn fillArrayInsn = (FillArrayInsn) insn;
				let fill_array_insn = insn;
				let target = FillArrayInsn::get_target(cx, fill_array_insn);
				let arr_data_insn = get_insn_at_offset(cx, insns(cx, mth), target);
				if let Some(arr_data_insn) =
					arr_data_insn.filter(|&a| InsnNode::get_type(cx, a) == InsnType::FILL_ARRAY_DATA)
				{
					// Java: fillArrayInsn.setArrayData((FillArrayData) arrDataInsn);
					FillArrayInsn::set_array_data(cx, fill_array_insn, arr_data_insn);
					remove_insn(cx, mth, arr_data_insn);
				} else {
					let mut msg = JStrBuilder::new();
					msg.append_str("Payload for fill-array not found at ");
					msg.append(&insn_utils::format_offset(target));
					throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
				}
			}

			_ => {}
		}
		offset = offset.wrapping_add(1);
	}
}

/// Java `private static void attachSwitchData(InsnNode[] insnByOffset, int offset, SwitchInsn sw)`;
/// the array is `mth`'s instruction array (see `insns`).
fn attach_switch_data(cx: &mut Ctx<'_>, mth: MethodId, offset: i32, sw: InsnId) {
	let next_insn_offset = get_next_insn_offset(cx, insns(cx, mth), offset);
	let data_target = SwitchInsn::get_data_target(cx, sw);
	let switch_data_insn = get_insn_at_offset(cx, insns(cx, mth), data_target);
	if let Some(switch_data_insn) =
		switch_data_insn.filter(|&s| InsnNode::get_type(cx, s) == InsnType::SWITCH_DATA)
	{
		// Java: SwitchData data = (SwitchData) switchDataInsn;
		let data = switch_data_insn;
		SwitchData::fix_targets(cx, data, offset);
		SwitchInsn::attach_switch_data(cx, sw, data, next_insn_offset);
		remove_insn(cx, mth, switch_data_insn);
	} else {
		let mut msg = JStrBuilder::new();
		msg.append_str("Payload for switch not found at ");
		msg.append(&insn_utils::format_offset(data_target));
		throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
	}
}

/// Java `private static void mergeMoveResult(InsnNode[] insnByOffset, int offset, InsnNode insn,
/// ArgType resType)`; the array is `mth`'s instruction array (see `insns`).
fn merge_move_result(cx: &mut Ctx<'_>, mth: MethodId, offset: i32, insn: InsnId, res_type: ArgType) {
	let next_insn_offset = get_next_insn_offset(cx, insns(cx, mth), offset);
	if next_insn_offset == -1 {
		return;
	}
	// getNextInsnOffset only returns offsets of non-null entries
	let next_insn = insns(cx, mth)[next_insn_offset as usize].expect("NPE: nextInsn");
	if InsnNode::get_type(cx, next_insn) != InsnType::MOVE_RESULT {
		return;
	}
	let move_res = InsnNode::get_result(cx, next_insn);
	let dup = RegisterArg::duplicate_arg_type(cx, move_res.expect("NPE: moveRes.duplicate(resType)"), Some(res_type));
	InsnNode::set_result(cx, insn, Some(dup));
	InsnNode::copy_attributes_from_insn_node(cx, insn, next_insn);
	remove_insn(cx, mth, next_insn);
}

/// Java `private static void addJump(MethodNode mth, InsnNode[] insnByOffset, int offset, int target)`;
/// the array is `mth`'s instruction array (see `insns`).
fn add_jump(cx: &mut Ctx<'_>, mth: MethodId, offset: i32, target: i32) {
	match java_try(|| {
		// Java: `insnByOffset[target]` (ProcessInstructionsVisitor.java:153), an `InsnNode[]`:
		// ArrayIndexOutOfBoundsException (negative/too large index) or NPE (gap), both caught.
		let target_insn = (*aget(insns(cx, mth), target)).expect("NPE: insnByOffset[target] is null");
		cx.body_of_mut(mth).insns[target_insn]
			.add_attr_i_jadx_attr_type_t(&a_type::JUMP, JumpInfo::new(offset, target));
		Ok(())
	}) {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			let mut msg = JStrBuilder::new();
			msg.append_str("Failed to set jump: ");
			msg.append(&insn_utils::format_offset(offset));
			msg.append_str(" -> ");
			msg.append(&insn_utils::format_offset(target));
			MethodNode::add_error(cx.root, mth, msg.build(), e);
		}
		// not an Exception (an Error): unchecked, propagate
		Err(e) => throw(e),
	}
}

/// Java `public static int getNextInsnOffset(InsnNode[] insnByOffset, int offset)`.
pub fn get_next_insn_offset(cx: &Ctx<'_>, insn_by_offset: &[Option<InsnId>], offset: i32) -> i32 {
	let len = insn_by_offset.len() as i32;
	let mut i = offset.wrapping_add(1);
	while i < len {
		let insn_node = insn_by_offset[i as usize];
		if let Some(insn_node) = insn_node {
			if InsnNode::get_type(cx, insn_node) != InsnType::NOP {
				return i;
			}
		}
		i = i.wrapping_add(1);
	}
	-1
}

/// Java `@Nullable private static InsnNode getInsnAtOffset(InsnNode[] insnByOffset, int offset)`.
fn get_insn_at_offset(cx: &Ctx<'_>, insn_by_offset: &[Option<InsnId>], offset: i32) -> Option<InsnId> {
	let len = insn_by_offset.len() as i32;
	let mut i = offset;
	while i < len {
		// Java: `insnByOffset[i]` (ProcessInstructionsVisitor.java:174), an `InsnNode[]`: a negative
		// offset throws ArrayIndexOutOfBoundsException here
		let insn_node = *aget(insn_by_offset, i);
		if let Some(insn_node) = insn_node {
			if InsnNode::get_type(cx, insn_node) != InsnType::NOP {
				return Some(insn_node);
			}
		}
		i = i.wrapping_add(1);
	}
	None
}

/// Java `private static void removeInsn(InsnNode[] insnByOffset, InsnNode insn)`; the array is
/// `mth`'s instruction array (see `insns`).
fn remove_insn(cx: &mut Ctx<'_>, mth: MethodId, insn: InsnId) {
	let offset = InsnNode::get_offset(cx, insn);
	cx.body_of_mut(mth).instructions.as_deref_mut().expect("NPE: insnByOffset is null")[offset as usize] = None;
}
