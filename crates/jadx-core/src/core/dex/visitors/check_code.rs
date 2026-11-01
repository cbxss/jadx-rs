// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/CheckCode.java

use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::utils::is_empty_t_arr;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, ClassId, InsnId, MethodId, MethodInfoId};
use crate::java::exceptions::throw;
use crate::java::{JList, JResult, JStr, JStrBuilder, JavaThrowable};

/// Java annotation on the class:
/// `@JadxVisitor(name = "CheckCode", desc = "Check and remove bad or incorrect code")`.
pub fn jadx_visitor() -> JadxVisitor {
	JadxVisitor::new(JStr::from("CheckCode"), JStr::from("Check and remove bad or incorrect code"))
}

/// Java `public class CheckCode extends AbstractVisitor` (stateless).
pub struct CheckCode;

crate::java_object!(CheckCode, "jadx.core.dex.visitors.CheckCode");

impl CheckCode {
	pub fn new() -> CheckCode {
		CheckCode
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}

	/// Java `private boolean canRemoveMethod(MethodNode mth)`.
	fn can_remove_method(&self, cx: &Ctx<'_>, mth: MethodId) -> bool {
		if MethodNode::get_use_in(&*cx.root, mth).is_empty() {
			return true;
		}
		// Java: InsnNode[] insns = mth.getInstructions(); dereferenced without a null check
		// (NPE on null). Nothing below mutates the array, so the borrow is held for the loop.
		let insns: &[Option<InsnId>] = MethodNode::get_instructions(cx, mth).expect("NPE: insns is null");
		if insns.len() == 0 {
			return true;
		}
		for &insn in insns {
			if let Some(insn) = insn.filter(|&i| InsnNode::get_type(cx, i) != InsnType::NOP) {
				if InsnNode::get_type(cx, insn) == InsnType::RETURN && InsnNode::get_args_count(cx, insn) == 0 {
					// ignore void return
				} else {
					// found useful instruction
					return false;
				}
			}
		}
		true
	}

	/// Java `public void checkInstructions(MethodNode mth)`.
	pub fn check_instructions(&self, cx: &Ctx<'_>, mth: MethodId) {
		if is_empty_t_arr(MethodNode::get_instructions(cx, mth)) {
			return;
		}
		let regs_count: i32 = MethodNode::get_regs_count(&*cx.root, mth);
		let mut list: JList<ArgId> = JList::new();
		// Java iterates mth.getInstructions() (non-null here, checked above); the body only reads.
		let insns: &[Option<InsnId>] = MethodNode::get_instructions(cx, mth).expect("NPE: instructions is null");
		for &insn_node in insns {
			let Some(insn_node) = insn_node else {
				continue;
			};
			list.clear();
			let result_arg: Option<ArgId> = InsnNode::get_result(cx, insn_node);
			if let Some(result_arg) = result_arg {
				list.add(result_arg);
			}
			InsnNode::get_register_args(cx, insn_node, &mut list);
			for &arg in list.iter() {
				let reg_num: i32 = RegisterArg::get_reg_num(cx, arg);
				if reg_num < 0 {
					let mut msg = JStrBuilder::new();
					msg.append_str("Incorrect negative register number in instruction: ");
					msg.append(&InsnNode::to_jstring(cx, insn_node));
					throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
				}
				if reg_num >= regs_count {
					let mut msg = JStrBuilder::new();
					msg.append_str("Incorrect register number in instruction: ");
					msg.append(&InsnNode::to_jstring(cx, insn_node));
					msg.append_str(", expected to be less than ");
					msg.append_str(&regs_count.to_string());
					throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
				}
			}
		}
	}
}

impl Default for CheckCode {
	fn default() -> Self {
		Self::new()
	}
}

impl IDexTreeVisitor for CheckCode {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("CheckCode")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&mut self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		Ok(true)
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		let mth_info: MethodInfoId = MethodNode::get_method_info(&*cx.root, mth);
		if MethodInfo::get_arguments_types(&*cx.root, mth_info).len() > 255 {
			// java spec don't allow more than 255 args
			if self.can_remove_method(cx, mth) {
				MethodNode::ignore_method(cx.root, mth);
			} else {
				// TODO: convert args to array
			}
		}
		self.check_instructions(cx, mth);
		Ok(())
	}
}
