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
use crate::ir::{ArgId, InsnId};
use crate::java::util::BitSet;
use crate::java::{JList, JStr, JStrBuilder};
use crate::jthrow;

/// Java `final class ArgsInfo`.
///
/// Every `ArgsInfo` lives in the one `List<ArgsInfo> argsList` that `CodeShrinkVisitor.shrinkBlock`
/// builds, at index `pos` (Java `argsList.add(new ArgsInfo(insnList.get(i), argsList, i))`), and
/// is only reachable through that list, `inlinedInsn` and `wrappedInsns`. So the list is an
/// [`ArgsList`] owned by `shrinkBlock` (PORTING.md 24f C4), an `ArgsInfo` is named by its index in
/// it, `inlinedInsn`/`wrappedInsns` hold indices, and Java `==` on two `ArgsInfo` is index
/// equality. Methods that read or write another `ArgsInfo` of the list are `ArgsList` methods
/// taking `this: u32`.
pub(crate) struct ArgsInfo {
	insn: InsnId,
	/// Java `List<RegisterArg> args`: the range `args_start..args_end` of `ArgsList.args`
	/// (written once in the constructor, never changed: Java's field is final and the list is not
	/// modified after `getArgs`).
	args_start: u32,
	args_end: u32,
	pos: i32,
	inline_border: i32,
	inlined_insn: Option<u32>,
	wrapped_insns: Option<Vec<u32>>,
}

/// Java `List<ArgsInfo> argsList` of `CodeShrinkVisitor.shrinkBlock` (index == `ArgsInfo.pos`),
/// plus the register args of every `ArgsInfo` in one buffer (`ArgsInfo.args` ranges into it).
pub(crate) struct ArgsList {
	infos: Vec<ArgsInfo>,
	args: JList<ArgId>,
}

impl ArgsList {
	/// Java `new ArrayList<>(insnCount)`.
	pub(crate) fn with_capacity(insn_count: usize) -> ArgsList {
		ArgsList {
			infos: Vec::with_capacity(insn_count),
			args: JList::new(),
		}
	}

	/// Java `argsList.add(new ArgsInfo(insn, argsList, pos))`; `pos` is the next index.
	/// Java `public ArgsInfo(InsnNode insn, List<ArgsInfo> argsList, int pos)`.
	pub(crate) fn add_new(&mut self, cx: &Ctx<'_>, insn: InsnId, pos: i32) {
		debug_assert_eq!(pos as usize, self.infos.len());
		let args_start = self.args.len() as u32;
		// Java `this.args = getArgs(insn)`.
		add_args(cx, insn, &mut self.args);
		let args_end = self.args.len() as u32;
		self.infos.push(ArgsInfo {
			insn,
			args_start,
			args_end,
			pos,
			inline_border: pos,
			inlined_insn: None,
			wrapped_insns: None,
		});
	}

	/// Java `argsList.size()`.
	pub(crate) fn size(&self) -> usize {
		self.infos.len()
	}

	/// Java `public InsnNode getInsn()`.
	pub(crate) fn get_insn(&self, this: u32) -> InsnId {
		self.infos[this as usize].insn
	}

	/// Java `List<RegisterArg> getArgs()`.
	pub(crate) fn get_args(&self, this: u32) -> &[ArgId] {
		let info = &self.infos[this as usize];
		&self.args[info.args_start as usize..info.args_end as usize]
	}

	/// Java `public BitSet getArgsSet()`.
	pub(crate) fn get_args_set(&self, cx: &Ctx<'_>, this: u32) -> BitSet {
		let info = &self.infos[this as usize];
		if info.args_start == info.args_end && utils::is_empty_collection(info.wrapped_insns.as_deref()) {
			return empty_bit_set::empty();
		}
		let mut set = BitSet::new();
		self.fill_args_set(cx, this, &mut set);
		set
	}

	/// Java `private void fillArgsSet(BitSet set)`.
	fn fill_args_set(&self, cx: &Ctx<'_>, this: u32, set: &mut BitSet) {
		for arg in self.get_args(this) {
			set.set_int(RegisterArg::get_reg_num(cx, *arg));
		}
		let wrap_list = &self.infos[this as usize].wrapped_insns;
		if let Some(wrap_list) = wrap_list {
			for wrapped_insn in wrap_list.iter() {
				self.fill_args_set(cx, *wrapped_insn, set);
			}
		}
	}

	/// Java `public WrapInfo checkInline(int assignPos, RegisterArg arg)` (returns null -> `None`).
	pub(crate) fn check_inline(&mut self, cx: &Ctx<'_>, this: u32, assign_pos: i32, arg: ArgId) -> Option<WrapInfo> {
		let inline_border = self.infos[this as usize].inline_border;
		if assign_pos >= inline_border || !self.can_move(cx, this, assign_pos, inline_border) {
			return None;
		}
		self.infos[this as usize].inline_border = assign_pos;
		Some(self.inline(this, assign_pos, arg))
	}

	/// Java `private boolean canMove(int from, int to)`.
	fn can_move(&mut self, cx: &Ctx<'_>, this: u32, from: i32, to: i32) -> bool {
		// Java `ArgsInfo startInfo = argsList.get(from)` (the index check keeps `get`'s
		// IndexOutOfBoundsException).
		let start_info = from as u32;
		assert!((from as usize) < self.infos.len(), "IndexOutOfBoundsException: Index {} out of bounds", from);
		let start = from.wrapping_add(1);
		if start == to {
			// previous instruction or on edge of inline border
			return true;
		}
		if start > to {
			jthrow!(JADX_RUNTIME_EXCEPTION, "Invalid inline insn positions: {} - {}", start, to);
		}
		let moved_set = self.get_args_set(cx, start_info);
		// JAVA: `movedSet == EmptyBitSet.EMPTY` is a kind check (PORTING.md resolved question 5).
		let moved_set_is_empty_singleton: bool = moved_set.is_empty_kind();
		if moved_set_is_empty_singleton && InsnNode::is_const_insn(cx, self.infos[start_info as usize].insn) {
			return true;
		}
		let can_reorder = self.can_reorder(cx, start_info);
		let mut i = start;
		while i < to {
			// Java `ArgsInfo argsInfo = argsList.get(i)`.
			let args_info = i as u32;
			if self.get_inlined_insn(args_info) == Some(this) {
				i += 1;
				continue;
			}
			let cur_insn = self.infos[args_info as usize].insn;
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
	fn can_reorder(&self, cx: &Ctx<'_>, this: u32) -> bool {
		let info = &self.infos[this as usize];
		if !InsnNode::can_reorder(cx, info.insn) {
			return false;
		}
		let wrap_list = &info.wrapped_insns;
		if let Some(wrap_list) = wrap_list {
			for wrap_insn in wrap_list.iter() {
				if !self.can_reorder(cx, *wrap_insn) {
					return false;
				}
			}
		}
		true
	}

	/// Java `WrapInfo inline(int assignInsnPos, RegisterArg arg)`.
	pub(crate) fn inline(&mut self, this: u32, assign_insn_pos: i32, arg: ArgId) -> WrapInfo {
		// Java `ArgsInfo argsInfo = argsList.get(assignInsnPos)`.
		let args_info = assign_insn_pos as u32;
		self.infos[args_info as usize].inlined_insn = Some(this);
		let this_ref = &mut self.infos[this as usize];
		if this_ref.wrapped_insns.is_none() {
			let cap = (this_ref.args_end - this_ref.args_start) as usize;
			this_ref.wrapped_insns = Some(Vec::with_capacity(cap));
		}
		this_ref.wrapped_insns.as_mut().expect("NPE: wrappedInsns").push(args_info);
		let assign_insn = self.infos[args_info as usize].insn;
		WrapInfo::new(assign_insn, arg)
	}

	/// Java `ArgsInfo getInlinedInsn()` (path-compressing; null -> `None`).
	pub(crate) fn get_inlined_insn(&mut self, this: u32) -> Option<u32> {
		if let Some(inlined_insn) = self.infos[this as usize].inlined_insn {
			let parent = self.get_inlined_insn(inlined_insn);
			if let Some(parent) = parent {
				self.infos[this as usize].inlined_insn = Some(parent);
			}
		}
		self.infos[this as usize].inlined_insn
	}

	/// Java `@Override public String toString()`:
	/// `"ArgsInfo: |" + inlineBorder + " ->" + (inlinedInsn == null ? "-" : inlinedInsn.pos) + ' '
	/// + args + " : " + insn`.
	pub(crate) fn to_jstring(&self, cx: &Ctx<'_>, this: u32) -> JStr {
		let info = &self.infos[this as usize];
		let mut sb = JStrBuilder::new();
		sb.append_str("ArgsInfo: |");
		sb.append_str(&info.inline_border.to_string());
		sb.append_str(" ->");
		match info.inlined_insn {
			None => {
				sb.append_str("-");
			}
			Some(inlined) => {
				sb.append_str(&self.infos[inlined as usize].pos.to_string());
			}
		}
		sb.append_char(' ' as u16);
		// JAVA: List.toString (AbstractCollection): "[" + elements joined by ", " + "]".
		sb.append_str("[");
		for (i, arg) in self.get_args(this).iter().enumerate() {
			if i != 0 {
				sb.append_str(", ");
			}
			sb.append(&RegisterArg::to_jstring(cx, *arg));
		}
		sb.append_str("]");
		sb.append_str(" : ");
		sb.append(&InsnNode::to_jstring(cx, info.insn));
		sb.build()
	}
}

impl ArgsInfo {
	/// Java `public static List<RegisterArg> getArgs(InsnNode insn)`.
	pub(crate) fn get_args_insn_node(cx: &Ctx<'_>, insn: InsnId) -> JList<ArgId> {
		get_args_insn_node(cx, insn)
	}

	/// Java `static boolean usedArgAssign(InsnNode insn, BitSet args)`.
	pub(crate) fn used_arg_assign(cx: &Ctx<'_>, insn: InsnId, args: &BitSet) -> bool {
		used_arg_assign(cx, insn, args)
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
	// JAVA: for-each over insn.getArguments() (twice); nothing here modifies the list.
	let arguments: &[ArgId] = InsnNode::get_arguments(cx, insn);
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
