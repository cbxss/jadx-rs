// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/SameInstructionsStrategyImpl.java

use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::nodes::reg_debug_info_attr::RegDebugInfoAttr;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::visitors::finaly::same_instructions_strategy::{SameInstructionsStrategy, SameInstructionsStrategyKind};
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId};

/// Java `public final class SameInstructionsStrategyImpl extends SameInstructionsStrategy`.
///
/// Subclass with no instance fields (PORTING.md rule 5): the subclass constructor is `new` and the
/// override bodies are associated functions taking the base (`this: &SameInstructionsStrategy`).
/// The base file dispatches `sameInsns` / `isSameArgs` here.
pub struct SameInstructionsStrategyImpl;

impl SameInstructionsStrategyImpl {
	/// Java implicit default constructor: `super()` wrapped in the base.
	pub fn new() -> SameInstructionsStrategy {
		SameInstructionsStrategy::new_kind(SameInstructionsStrategyKind::SameInstructionsStrategyImpl)
	}

	/// Java `public boolean sameInsns(InsnNode dupInsn, InsnNode fInsn)` (override).
	pub(crate) fn same_insns(this: &SameInstructionsStrategy, cx: &Ctx<'_>, dup_insn: InsnId, f_insn: InsnId) -> bool {
		if !InsnNode::is_same(cx, dup_insn, f_insn) {
			return false;
		}
		let mut i: i32 = 0;
		// JAVA: for (int i = 0; i < dupInsn.getArgsCount(); i++) — count re-read every step
		while i < InsnNode::get_args_count(cx, dup_insn) {
			let dup_arg = InsnNode::get_arg(cx, dup_insn, i);
			let f_arg = InsnNode::get_arg(cx, f_insn, i);
			if !this.is_same_args(cx, dup_arg, f_arg) {
				return false;
			}
			i = i.wrapping_add(1);
		}
		true
	}

	/// Java `public boolean isSameArgs(InsnArg dupArg, InsnArg fArg)` (override).
	pub(crate) fn is_same_args(_this: &SameInstructionsStrategy, cx: &Ctx<'_>, dup_arg: ArgId, f_arg: ArgId) -> bool {
		// JAVA: if (dupArg == null) return false; — unreachable: `dup_arg` is an `ArgId` (never null),
		// the base trait signature fixes it; callers pass `InsnNode.getArg(i)` results.
		let is_reg = InsnArg::is_register(cx, dup_arg);
		if is_reg != InsnArg::is_register(cx, f_arg) {
			return false;
		}
		if is_reg {
			// JAVA: (RegisterArg) dupArg / (RegisterArg) fArg — same ID (kind checked by isRegister())
			let dup_reg: ArgId = dup_arg;
			let f_reg: ArgId = f_arg;
			if !RegisterArg::same_code_var(cx, dup_reg, f_reg)
				&& !same_debug_info(cx, dup_reg, f_reg)
				&& assign_insn_different(cx, dup_reg, f_reg)
			{
				return false;
			}
		}
		let rem_const = InsnArg::is_const(cx, dup_arg);
		if rem_const != InsnArg::is_const(cx, f_arg) {
			return false;
		}
		!(rem_const && !InsnArg::is_same_const(cx, dup_arg, f_arg))
	}
}

/// Java `private static boolean sameDebugInfo(RegisterArg dupReg, RegisterArg fReg)`.
fn same_debug_info(cx: &Ctx<'_>, dup_reg: ArgId, f_reg: ArgId) -> bool {
	let f_dbg_info = cx.body().args[f_reg].typed.attr_node.get::<RegDebugInfoAttr>(&*a_type::REG_DEBUG_INFO);
	let dup_dbg_info = cx.body().args[dup_reg].typed.attr_node.get::<RegDebugInfoAttr>(&*a_type::REG_DEBUG_INFO);
	if f_dbg_info.is_none() || dup_dbg_info.is_none() {
		return false;
	}
	let f_dbg_info = f_dbg_info.expect("NPE: fDbgInfo");
	let dup_dbg_info = dup_dbg_info.expect("NPE: dupDbgInfo");
	// JAVA: dupDbgInfo.equals(fDbgInfo) — RegDebugInfoAttr.equals starts with `this == o`; the
	// identity check also avoids locking one Mutex twice when both handles alias the same attribute.
	if dup_dbg_info.ptr_eq(&f_dbg_info) {
		return true;
	}
	*dup_dbg_info.get() == *f_dbg_info.get()
}

/// Java `private static boolean assignInsnDifferent(RegisterArg dupReg, RegisterArg fReg)`.
fn assign_insn_different(cx: &Ctx<'_>, dup_reg: ArgId, f_reg: ArgId) -> bool {
	let assign_insn = RegisterArg::get_assign_insn(cx, f_reg);
	let dup_assign = RegisterArg::get_assign_insn(cx, dup_reg);
	let (Some(assign_insn), Some(dup_assign)) = (assign_insn, dup_assign) else {
		return true;
	};
	if !InsnNode::is_same(cx, assign_insn, dup_assign) {
		return true;
	}
	if InsnNode::is_const_insn(cx, assign_insn) && InsnNode::is_const_insn(cx, dup_assign) {
		// Do this and not deep equals since we already know that the result is the same and that the insn
		// type is the same
		// JAVA: Objects.equals(assignInsn.getArguments(), assignInsn.getArguments()) — the same list
		// object on both sides (the Java source compares it to itself), so it is always true
		let args = InsnNode::get_arguments(cx, assign_insn);
		return !(args == args);
	}
	false
}
