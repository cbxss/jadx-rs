// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/PhiInsn.java

//! Java `public final class PhiInsn extends InsnNode`.
//!
//! PORTING.md resolved questions 2 and 5: `PhiInsn` is the `InsnNodeKind::PhiInsn(PhiInsn)` kind
//! of the body-scope `InsnNode` arena object (`InsnId`). This struct holds only the subclass
//! fields; the inherited `InsnNode` / `LineAttrNode` / `AttrNode` state stays in `InsnNode`.
//! The base `InsnNode` methods overridden here (`getArg`, `removeArg`, `replaceArg`, `addArg`,
//! `setArg`, `copy`, `toString`) match on the kind and delegate to the associated functions
//! below. `super.xxx(..)` calls inline the base `InsnNode` body so they do not re-dispatch to
//! these overrides.

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::args::arg_type;
use crate::core::dex::instructions::args::insn_arg::{self, InsnArgKind};
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::insn_remover;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, InsnId, SsaVarId};
use crate::java::exceptions::{throw, JavaThrowable};
use crate::java::{JList, JStr, JStrBuilder};

/// Subclass fields of the `InsnNodeKind::PhiInsn` arena object.
pub struct PhiInsn {
	/// Java `private final List<BlockNode> blockBinds;`
	/// map arguments to blocks (in same order as in arguments list)
	block_binds: JList<BlockId>,
}

/// Java `(RegisterArg) arg` cast check on an argument of this insn.
fn cast_register_arg(cx: &Ctx<'_>, arg: ArgId) -> ArgId {
	match &cx.body().args[arg].kind {
		InsnArgKind::RegisterArg(_) => arg,
		other => panic!("ClassCastException: {} cannot be cast to RegisterArg", other.simple_name()),
	}
}

/// Java `x instanceof RegisterArg`.
fn is_register_arg(cx: &Ctx<'_>, arg: ArgId) -> bool {
	matches!(cx.body().args[arg].kind, InsnArgKind::RegisterArg(_))
}

impl PhiInsn {
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a PhiInsn {
		match &cx.body().insns[this].kind {
			InsnNodeKind::PhiInsn(p) => p,
			_ => panic!("ClassCastException: InsnNode cannot be cast to PhiInsn"),
		}
	}

	fn data_mut<'a>(cx: &'a mut Ctx<'_>, this: InsnId) -> &'a mut PhiInsn {
		match &mut cx.body_mut().insns[this].kind {
			InsnNodeKind::PhiInsn(p) => p,
			_ => panic!("ClassCastException: InsnNode cannot be cast to PhiInsn"),
		}
	}

	/// Java `public PhiInsn(int regNum, int predecessors)`.
	pub fn new_int_int(cx: &mut Ctx<'_>, reg_num: i32, predecessors: i32) -> InsnId {
		let this = Self::new_int(cx, predecessors);
		let res = insn_arg::reg_int_arg_type(cx, reg_num, Some(arg_type::UNKNOWN.clone()));
		InsnNode::set_result(cx, this, Some(res));
		cx.body_mut().insns[this].add_a_flag(AFlag::DONT_INLINE);
		cx.body_mut().insns[this].add_a_flag(AFlag::DONT_GENERATE);
		this
	}

	/// Java `private PhiInsn(int argsCount)`: `super(InsnType.PHI, argsCount)` then
	/// `blockBinds = new ArrayList<>(argsCount)`. Allocation is storage only.
	fn new_int(cx: &mut Ctx<'_>, args_count: i32) -> InsnId {
		// A negative argsCount already throws in `super(..)` (`new ArrayList<>(argsCount)`),
		// which `InsnNode::new_kind` reproduces; the capacity is only a hint here.
		let block_binds = JList::with_capacity(usize::try_from(args_count).unwrap_or(0));
		let node = InsnNode::new_kind(InsnNodeKind::PhiInsn(Box::new(PhiInsn { block_binds })), InsnType::PHI, args_count);
		cx.body_mut().insns.alloc(node)
	}

	/// Java `public RegisterArg bindArg(BlockNode pred)`.
	pub fn bind_arg_block_node(cx: &mut Ctx<'_>, this: InsnId, pred: BlockId) -> ArgId {
		let result = InsnNode::get_result(cx, this).expect("NPE: PhiInsn result is null");
		let reg_num = RegisterArg::get_reg_num(cx, result);
		let result = InsnNode::get_result(cx, this).expect("NPE: PhiInsn result is null");
		let init_type = RegisterArg::get_init_type(cx, result);
		let arg = insn_arg::reg_int_arg_type(cx, reg_num, init_type);
		Self::bind_arg_register_arg_block_node(cx, this, arg, pred);
		arg
	}

	/// Java `public void bindArg(RegisterArg arg, BlockNode pred)`.
	pub fn bind_arg_register_arg_block_node(cx: &mut Ctx<'_>, this: InsnId, arg: ArgId, pred: BlockId) {
		// Java `blockBinds.contains(pred)`: `pred.equals(e)` for each element.
		let mut contains = false;
		for i in 0..Self::data(cx, this).block_binds.len() {
			let e = Self::data(cx, this).block_binds[i];
			if BlockNode::java_equals(cx, pred, e) {
				contains = true;
				break;
			}
		}
		if contains {
			let mut sb = JStrBuilder::new();
			sb.append_str("Duplicate predecessors in PHI insn: ");
			sb.append(&BlockNode::to_jstring(cx, pred));
			sb.append_str(", ");
			sb.append(&Self::to_jstring(cx, this));
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
		}
		// JAVA: pred == null unreachable — no Java caller passes a null bind block (PORTING.md
		// resolved question 3); the branch is kept for shape.
		if false {
			let mut sb = JStrBuilder::new();
			sb.append_str("Null bind block in PHI insn: ");
			sb.append(&Self::to_jstring(cx, this));
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
		}
		// Java `super.addArg(arg)`: base `InsnNode.addArg` body.
		cx.body_mut().insns[this].arguments.add(arg);
		InsnNode::attach_arg(cx, this, arg);
		Self::data_mut(cx, this).block_binds.add(pred);
	}

	/// Java `@Nullable public BlockNode getBlockByArg(RegisterArg arg)`.
	pub fn get_block_by_arg(cx: &Ctx<'_>, this: InsnId, arg: ArgId) -> Option<BlockId> {
		let index = InsnNode::get_arg_index(cx, this, arg);
		if index == -1 {
			return None;
		}
		Some(Self::data(cx, this).block_binds[index as usize])
	}

	/// Java `public BlockNode getBlockByArgIndex(int argIndex)`.
	pub fn get_block_by_arg_index(cx: &Ctx<'_>, this: InsnId, arg_index: i32) -> BlockId {
		Self::data(cx, this).block_binds[arg_index as usize]
	}

	/// Java `@Override @NotNull public RegisterArg getArg(int n)`: `(RegisterArg) super.getArg(n)`.
	pub fn get_arg(cx: &Ctx<'_>, this: InsnId, n: i32) -> ArgId {
		// Java `super.getArg(n)`: base `InsnNode.getArg` body (`arguments.get(n)`).
		let arg = cx.body().insns[this].arguments[n as usize];
		cast_register_arg(cx, arg)
	}

	/// Java `public @Nullable RegisterArg getArgByBlock(BlockNode block)`.
	pub fn get_arg_by_block_block_node(cx: &Ctx<'_>, this: InsnId, block: BlockId) -> Option<ArgId> {
		let mut i = 0;
		while i < Self::data(cx, this).block_binds.len() {
			if Self::data(cx, this).block_binds[i] == block {
				return Some(Self::get_arg(cx, this, i as i32));
			}
			i += 1;
		}
		None
	}

	/// Java `@Override public boolean removeArg(InsnArg arg)`.
	pub fn remove_arg_insn_arg(cx: &mut Ctx<'_>, this: InsnId, arg: ArgId) -> bool {
		let index = InsnNode::get_arg_index(cx, this, arg);
		if index == -1 {
			return false;
		}
		Self::remove_arg_int(cx, this, index);
		true
	}

	/// Java `@Override public RegisterArg removeArg(int index)`.
	pub fn remove_arg_int(cx: &mut Ctx<'_>, this: InsnId, index: i32) -> ArgId {
		// Java `super.removeArg(index)`: base `InsnNode.removeArg(int)` body.
		let removed = {
			let arg = cx.body().insns[this].arguments[index as usize];
			cx.body_mut().insns[this].arguments.remove_at(index as usize);
			insn_remover::unbind_arg_usage(cx, None, arg);
			arg
		};
		let reg = cast_register_arg(cx, removed);
		Self::data_mut(cx, this).block_binds.remove_at(index as usize);
		let s_var = RegisterArg::get_s_var(cx, reg).expect("NPE: RegisterArg.sVar is null");
		SSAVar::update_used_in_phi_list(cx, s_var);
		reg
	}

	/// Java `@Nullable public RegisterArg getArgBySsaVar(SSAVar ssaVar)`.
	pub fn get_arg_by_ssa_var(cx: &Ctx<'_>, this: InsnId, ssa_var: SsaVarId) -> Option<ArgId> {
		if InsnNode::get_args_count(cx, this) == 0 {
			return None;
		}
		for &insn_arg in InsnNode::get_arguments(cx, this) {
			let reg = cast_register_arg(cx, insn_arg);
			if RegisterArg::get_s_var(cx, reg) == Some(ssa_var) {
				return Some(reg);
			}
		}
		None
	}

	/// Java `@Nullable public RegisterArg getArgByBlock(IBlock block)`.
	pub fn get_arg_by_block_i_block(cx: &Ctx<'_>, this: InsnId, block: BlockRef) -> Option<ArgId> {
		if InsnNode::get_args_count(cx, this) == 0 {
			return None;
		}
		// Java `blockBinds.indexOf(block)`: `block.equals(e)` for each element.
		let mut index: i32 = -1;
		for i in 0..Self::data(cx, this).block_binds.len() {
			let e = Self::data(cx, this).block_binds[i];
			if BlockRef::java_equals(cx, block.clone(), BlockRef::BlockNode(e)) {
				index = i as i32;
				break;
			}
		}
		if index == -1 {
			return None;
		}
		Some(Self::get_arg(cx, this, index))
	}

	/// Java `@Override public boolean replaceArg(InsnArg from, InsnArg to)`.
	pub fn replace_arg(cx: &mut Ctx<'_>, this: InsnId, from: ArgId, to: ArgId) -> bool {
		if !is_register_arg(cx, from) || !is_register_arg(cx, to) {
			return false;
		}

		let arg_index = InsnNode::get_arg_index(cx, this, from);
		if arg_index == -1 {
			return false;
		}
		let to_s_var = RegisterArg::get_s_var(cx, to).expect("NPE: RegisterArg.sVar is null");
		SSAVar::add_used_in_phi(cx, to_s_var, this);
		// Java `super.setArg(argIndex, to)`: base `InsnNode.setArg` body.
		cx.body_mut().insns[this].arguments.set(arg_index as usize, to);
		InsnNode::attach_arg(cx, this, to);

		insn_remover::unbind_arg_usage(cx, None, from);
		let from_s_var = RegisterArg::get_s_var(cx, from).expect("NPE: RegisterArg.sVar is null");
		SSAVar::update_used_in_phi_list(cx, from_s_var);
		true
	}

	/// Java `@Override public void addArg(InsnArg arg)`.
	pub fn add_arg(_cx: &mut Ctx<'_>, _this: InsnId, _arg: ArgId) {
		throw(JavaThrowable::new(
			&JADX_RUNTIME_EXCEPTION,
			"Direct addArg is forbidden for PHI insn, bindArg must be used",
		));
	}

	/// Java `@Override public void setArg(int n, InsnArg arg)`.
	pub fn set_arg(_cx: &mut Ctx<'_>, _this: InsnId, _n: i32, _arg: ArgId) {
		throw(JavaThrowable::new(
			&JADX_RUNTIME_EXCEPTION,
			"Direct setArg is forbidden for PHI insn, bindArg must be used",
		));
	}

	/// Java `@Override public InsnNode copy()`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let args_count = InsnNode::get_args_count(cx, this);
		let copy = Self::new_int(cx, args_count);
		InsnNode::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public String toString()`:
	/// `baseString() + " binds: " + blockBinds + attributesString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&InsnNode::base_string(cx, this));
		sb.append_str(" binds: ");
		// Java `AbstractCollection.toString()`: "[e1, e2, ...]".
		sb.append_char(u16::from(b'['));
		let binds = &Self::data(cx, this).block_binds;
		for (i, &b) in binds.iter().enumerate() {
			if i != 0 {
				sb.append_str(", ");
			}
			sb.append(&BlockNode::to_jstring(cx, b));
		}
		sb.append_char(u16::from(b']'));
		sb.append(&InsnNode::attributes_string(cx, this));
		sb.build()
	}
}

/// Detached copy of the subclass fields (`InsnTree` snapshots): `blockBinds` holds body
/// `BlockId`s that do not belong to the copied tree, so they are kept as-is and reported as a
/// body reference (only when non-empty: an empty list carries no body IDs).
impl crate::ir::insn_tree::DetachedCopy for PhiInsn {
	fn detached_copy(&self, m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		if !self.block_binds.is_empty() {
			m.body_ref("PhiInsn.blockBinds");
		}
		PhiInsn { block_binds: self.block_binds.clone() }
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for PhiInsn {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.block_binds.trace(m);
	}
}
