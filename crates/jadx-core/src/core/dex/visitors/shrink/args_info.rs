// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/shrink/ArgsInfo.java

use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::mods::ternary_insn::TernaryInsn;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::regions::conditions::if_condition::IfCondition;
use crate::core::dex::visitors::shrink::wrap_info::WrapInfo;
use crate::core::utils::empty_bit_set;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId, Shared, WeakShared};
use crate::java::util::BitSet;
use crate::java::{JList, JStr, JStrBuilder};
use crate::jthrow;

/// Java `final class ArgsInfo`.
///
/// Value type aliased between `argsList`, `inlinedInsn` and `wrappedInsns` (Java object
/// references), so instances are held as `Shared<ArgsInfo>`; Java `==` on an `ArgsInfo` is
/// `Shared::ptr_eq`. Methods that hand out `this` or may reach `this` again through `inlinedInsn`
/// chains take `this: &Shared<ArgsInfo>` and never hold its lock across calls.
///
/// `argsList` and `inlinedInsn` point back up the ownership graph (the list owns every
/// `ArgsInfo`; `inlinedInsn` is the inverse of `wrappedInsns`), so they are `WeakShared`
/// (PORTING.md rule 13b): strong handles would be Arc cycles that never free the list after
/// `CodeShrinkVisitor.shrinkBlock` returns (Java: unreachable, collected). `shrinkBlock` holds the
/// list for as long as any `ArgsInfo` is used, so every upgrade succeeds.
pub(crate) struct ArgsInfo {
	insn: InsnId,
	args_list: WeakShared<JList<Shared<ArgsInfo>>>,
	args: JList<ArgId>,
	pos: i32,
	inline_border: i32,
	inlined_insn: Option<WeakShared<ArgsInfo>>,
	wrapped_insns: Option<JList<Shared<ArgsInfo>>>,
}

impl ArgsInfo {
	/// Java `public ArgsInfo(InsnNode insn, List<ArgsInfo> argsList, int pos)`.
	pub(crate) fn new(cx: &Ctx<'_>, insn: InsnId, args_list: Shared<JList<Shared<ArgsInfo>>>, pos: i32) -> ArgsInfo {
		ArgsInfo {
			insn,
			args_list: args_list.downgrade(),
			pos,
			inline_border: pos,
			args: get_args_insn_node(cx, insn),
			inlined_insn: None,
			wrapped_insns: None,
		}
	}

	/// Java `public static List<RegisterArg> getArgs(InsnNode insn)`.
	pub(crate) fn get_args_insn_node(cx: &Ctx<'_>, insn: InsnId) -> JList<ArgId> {
		get_args_insn_node(cx, insn)
	}

	/// Java `public InsnNode getInsn()`.
	pub(crate) fn get_insn(&self) -> InsnId {
		self.insn
	}

	/// Java `List<RegisterArg> getArgs()`.
	pub(crate) fn get_args(&self) -> &[ArgId] {
		&self.args
	}

	/// Java `public BitSet getArgsSet()`.
	pub(crate) fn get_args_set(&self, cx: &Ctx<'_>) -> BitSet {
		if self.args.is_empty() && utils::is_empty_collection(self.wrapped_insns.as_deref()) {
			return empty_bit_set::empty();
		}
		let mut set = BitSet::new();
		self.fill_args_set(cx, &mut set);
		set
	}

	/// Java `private void fillArgsSet(BitSet set)`.
	fn fill_args_set(&self, cx: &Ctx<'_>, set: &mut BitSet) {
		for arg in self.args.iter() {
			set.set_int(RegisterArg::get_reg_num(cx, *arg));
		}
		let wrap_list = &self.wrapped_insns;
		if let Some(wrap_list) = wrap_list {
			for wrapped_insn in wrap_list.iter() {
				wrapped_insn.get().fill_args_set(cx, set);
			}
		}
	}

	/// Java `public WrapInfo checkInline(int assignPos, RegisterArg arg)` (returns null -> `None`).
	pub(crate) fn check_inline(this: &Shared<ArgsInfo>, cx: &Ctx<'_>, assign_pos: i32, arg: ArgId) -> Option<WrapInfo> {
		let inline_border = this.get().inline_border;
		if assign_pos >= inline_border || !ArgsInfo::can_move(this, cx, assign_pos, inline_border) {
			return None;
		}
		this.get().inline_border = assign_pos;
		Some(ArgsInfo::inline(this, assign_pos, arg))
	}

	/// Java `private boolean canMove(int from, int to)`.
	fn can_move(this: &Shared<ArgsInfo>, cx: &Ctx<'_>, from: i32, to: i32) -> bool {
		let args_list = this.get().args_list.upgrade();
		let start_info = args_list.get()[from as usize].clone();
		let start = from.wrapping_add(1);
		if start == to {
			// previous instruction or on edge of inline border
			return true;
		}
		if start > to {
			jthrow!(JADX_RUNTIME_EXCEPTION, "Invalid inline insn positions: {} - {}", start, to);
		}
		let moved_set = start_info.get().get_args_set(cx);
		// JAVA: `movedSet == EmptyBitSet.EMPTY` is a kind check (PORTING.md resolved question 5).
		let moved_set_is_empty_singleton: bool = moved_set.is_empty_kind();
		if moved_set_is_empty_singleton && InsnNode::is_const_insn(cx, start_info.get().insn) {
			return true;
		}
		let can_reorder = start_info.get().can_reorder(cx);
		let mut i = start;
		while i < to {
			let args_info = args_list.get()[i as usize].clone();
			let inlined = ArgsInfo::get_inlined_insn(&args_info);
			if inlined.is_some_and(|inlined| inlined.ptr_eq(this)) {
				i += 1;
				continue;
			}
			let cur_insn = args_info.get().insn;
			if can_reorder {
				if used_arg_assign(cx, cur_insn, &moved_set) {
					return false;
				}
			} else if !InsnNode::can_reorder(cx, cur_insn) || used_arg_assign(cx, cur_insn, &moved_set) {
				return false;
			}
			i += 1;
		}
		true
	}

	/// Java `private boolean canReorder()`.
	fn can_reorder(&self, cx: &Ctx<'_>) -> bool {
		if !InsnNode::can_reorder(cx, self.insn) {
			return false;
		}
		let wrap_list = &self.wrapped_insns;
		if let Some(wrap_list) = wrap_list {
			for wrap_insn in wrap_list.iter() {
				if !wrap_insn.get().can_reorder(cx) {
					return false;
				}
			}
		}
		true
	}

	/// Java `static boolean usedArgAssign(InsnNode insn, BitSet args)`.
	pub(crate) fn used_arg_assign(cx: &Ctx<'_>, insn: InsnId, args: &BitSet) -> bool {
		used_arg_assign(cx, insn, args)
	}

	/// Java `WrapInfo inline(int assignInsnPos, RegisterArg arg)`.
	pub(crate) fn inline(this: &Shared<ArgsInfo>, assign_insn_pos: i32, arg: ArgId) -> WrapInfo {
		let args_list = this.get().args_list.upgrade();
		let args_info = args_list.get()[assign_insn_pos as usize].clone();
		args_info.get().inlined_insn = Some(this.downgrade());
		{
			let mut this_ref = this.get();
			if this_ref.wrapped_insns.is_none() {
				let cap = this_ref.args.len();
				this_ref.wrapped_insns = Some(JList::with_capacity(cap));
			}
			this_ref.wrapped_insns.as_mut().expect("NPE: wrappedInsns").add(args_info.clone());
		}
		let assign_insn = args_info.get().insn;
		WrapInfo::new(assign_insn, arg)
	}

	/// Java `ArgsInfo getInlinedInsn()` (path-compressing; null -> `None`).
	pub(crate) fn get_inlined_insn(this: &Shared<ArgsInfo>) -> Option<Shared<ArgsInfo>> {
		let inlined_insn = this.get().inlined_insn.as_ref().map(WeakShared::upgrade);
		if let Some(inlined_insn) = inlined_insn {
			let parent = ArgsInfo::get_inlined_insn(&inlined_insn);
			if let Some(parent) = parent {
				this.get().inlined_insn = Some(parent.downgrade());
			}
		}
		this.get().inlined_insn.as_ref().map(WeakShared::upgrade)
	}

	/// Java `@Override public String toString()`:
	/// `"ArgsInfo: |" + inlineBorder + " ->" + (inlinedInsn == null ? "-" : inlinedInsn.pos) + ' '
	/// + args + " : " + insn`.
	pub(crate) fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("ArgsInfo: |");
		sb.append_str(&self.inline_border.to_string());
		sb.append_str(" ->");
		match &self.inlined_insn {
			None => {
				sb.append_str("-");
			}
			Some(inlined) => {
				sb.append_str(&inlined.upgrade().get().pos.to_string());
			}
		}
		sb.append_char(' ' as u16);
		// JAVA: List.toString (AbstractCollection): "[" + elements joined by ", " + "]".
		sb.append_str("[");
		for (i, arg) in self.args.iter().enumerate() {
			if i != 0 {
				sb.append_str(", ");
			}
			sb.append(&RegisterArg::to_jstring(cx, *arg));
		}
		sb.append_str("]");
		sb.append_str(" : ");
		sb.append(&InsnNode::to_jstring(cx, self.insn));
		sb.build()
	}
}

/// Java `public static List<RegisterArg> getArgs(InsnNode insn)`.
pub(crate) fn get_args_insn_node(cx: &Ctx<'_>, insn: InsnId) -> JList<ArgId> {
	let mut args: JList<ArgId> = JList::new();
	add_args(cx, insn, &mut args);
	args
}

/// Java `private static void addArgs(InsnNode insn, List<RegisterArg> args)`.
fn add_args(cx: &Ctx<'_>, insn: InsnId, args: &mut JList<ArgId>) {
	if InsnNode::get_type(cx, insn) == InsnType::TERNARY {
		let condition = TernaryInsn::get_condition(cx, insn);
		args.add_all(IfCondition::get_register_args(cx, condition));
	}
	let arguments: Vec<ArgId> = InsnNode::get_arguments(cx, insn).to_vec();
	for arg in arguments.iter() {
		if InsnArg::is_register(cx, *arg) {
			args.add(*arg);
		}
	}
	for arg in arguments.iter() {
		if InsnArg::is_insn_wrap(cx, *arg) {
			add_args(cx, InsnWrapArg::get_wrap_insn(cx, *arg), args);
		}
	}
}

/// Java `static boolean usedArgAssign(InsnNode insn, BitSet args)`.
pub(crate) fn used_arg_assign(cx: &Ctx<'_>, insn: InsnId, args: &BitSet) -> bool {
	if args.is_empty() {
		return false;
	}
	let result = InsnNode::get_result(cx, insn);
	let Some(result) = result else {
		return false;
	};
	args.get_int(RegisterArg::get_reg_num(cx, result))
}
