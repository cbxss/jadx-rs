// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/IfNode.java

//! Java `public class IfNode extends GotoNode`.
//!
//! PORTING.md resolved questions 2 and 5: `IfNode` is the `InsnNodeKind::IfNode(IfNode)` kind of
//! the body-scope `InsnNode` arena object (`InsnId`). Because Java `IfNode extends GotoNode`, this
//! struct embeds the inherited `GotoNode` subclass data (`target`) as `goto_node`, plus its own
//! fields. The base `InsnNode` / `TargetInsnNode` / `GotoNode` methods overridden here
//! (`initBlocks`, `replaceTargetBlock`, `getTarget`, `isSame`, `copy`, `toString`) are matched on
//! the kind by the base files and delegate to the associated functions below.

use std::sync::LazyLock;

use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;

use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg::{self, InsnArg};
use crate::core::dex::instructions::args::literal_arg;
use crate::core::dex::instructions::args::primitive_type::PrimitiveType;
use crate::core::dex::instructions::goto_node::GotoNode;
use crate::core::dex::instructions::if_op::IfOp;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::utils::block_utils::{get_block_by_offset, select_other};
use crate::core::utils::insn_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, InsnId, MethodId};
use crate::java::{JStr, JStrBuilder};

/// Subclass fields of the `InsnNodeKind::IfNode` arena object.
pub struct IfNode {
	/// Inherited `GotoNode` data (Java `protected final int target;`).
	pub(crate) goto_node: GotoNode,
	/// Java `protected IfOp op;`
	pub(crate) op: IfOp,
	/// Java `private BlockNode thenBlock;`
	pub(crate) then_block: Option<BlockId>,
	/// Java `private BlockNode elseBlock;`
	pub(crate) else_block: Option<BlockId>,
}

// change default types priority
/// Java `private static final ArgType WIDE_TYPE`.
static WIDE_TYPE: LazyLock<ArgType> = LazyLock::new(|| {
	arg_type::unknown(&[
		PrimitiveType::INT,
		PrimitiveType::BOOLEAN,
		PrimitiveType::OBJECT,
		PrimitiveType::ARRAY,
		PrimitiveType::BYTE,
		PrimitiveType::SHORT,
		PrimitiveType::CHAR,
	])
});

/// Java `private static final ArgType NUMBERS_TYPE`.
static NUMBERS_TYPE: LazyLock<ArgType> = LazyLock::new(|| {
	arg_type::unknown(&[PrimitiveType::INT, PrimitiveType::BYTE, PrimitiveType::SHORT, PrimitiveType::CHAR])
});

/// Java `private static ArgType narrowTypeByOp(IfOp op)`.
fn narrow_type_by_op(op: IfOp) -> ArgType {
	if op == IfOp::EQ || op == IfOp::NE {
		return WIDE_TYPE.clone();
	}
	NUMBERS_TYPE.clone()
}

impl IfNode {
	/// `(IfNode) this` field access.
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a IfNode {
		match &cx.body().insns[this].kind {
			InsnNodeKind::IfNode(d) => d,
			_ => panic!("ClassCastException: InsnNode cannot be cast to IfNode"),
		}
	}

	/// `data` for an insn of the body of `mth` (cross-body `isSame`).
	fn data_of<'a>(cx: &'a Ctx<'_>, mth: MethodId, this: InsnId) -> &'a IfNode {
		match &cx.body_of(mth).insns[this].kind {
			InsnNodeKind::IfNode(d) => d,
			_ => panic!("ClassCastException: InsnNode cannot be cast to IfNode"),
		}
	}

	/// `(IfNode) this` mutable field access.
	fn data_mut<'a>(cx: &'a mut Ctx<'_>, this: InsnId) -> &'a mut IfNode {
		match &mut cx.body_mut().insns[this].kind {
			InsnNodeKind::IfNode(d) => d,
			_ => panic!("ClassCastException: InsnNode cannot be cast to IfNode"),
		}
	}

	/// Inherited `GotoNode.target` field.
	fn target(cx: &Ctx<'_>, this: InsnId) -> i32 {
		Self::data(cx, this).goto_node.target
	}

	/// Java `public IfNode(InsnData insn, IfOp op)`.
	pub fn new_insn_data_if_op(cx: &mut Ctx<'_>, insn: &dyn InsnData, op: IfOp) -> InsnId {
		// super(InsnType.IF, insn.getTarget(), 2); this.op = op;
		let this = Self::alloc(cx, op, insn.get_target());
		let arg_type = narrow_type_by_op(op);
		let reg0 = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type.clone()));
		InsnNode::add_arg(cx, this, reg0);
		if insn.get_regs_count() == 1 {
			let lit = insn_arg::lit_long_arg_type(cx, 0, Some(arg_type));
			InsnNode::add_arg(cx, this, lit);
		} else {
			let reg1 = insn_arg::reg_insn_data_int_arg_type(cx, insn, 1, Some(arg_type));
			InsnNode::add_arg(cx, this, reg1);
		}
		this
	}

	/// Java `public IfNode(IfOp op, int targetOffset, InsnArg arg1, InsnArg arg2)`.
	pub fn new_if_op_int_insn_arg_insn_arg(
		cx: &mut Ctx<'_>,
		op: IfOp,
		target_offset: i32,
		arg1: ArgId,
		arg2: ArgId,
	) -> InsnId {
		let this = Self::new_if_op_int(cx, op, target_offset);
		InsnNode::add_arg(cx, this, arg1);
		InsnNode::add_arg(cx, this, arg2);
		this
	}

	/// Java `private IfNode(IfOp op, int targetOffset)`.
	fn new_if_op_int(cx: &mut Ctx<'_>, op: IfOp, target_offset: i32) -> InsnId {
		Self::alloc(cx, op, target_offset)
	}

	/// `super(InsnType.IF, target, 2); this.op = op;` shared by both constructor paths.
	fn alloc(cx: &mut Ctx<'_>, op: IfOp, target: i32) -> InsnId {
		let node = GotoNode::new_insn_type_int_int(
			|goto_node| InsnNodeKind::IfNode(Box::new(IfNode { goto_node, op, then_block: None, else_block: None })),
			InsnType::IF,
			target,
			2,
		);
		cx.body_mut().insns.alloc(node)
	}

	/// Java `public IfOp getOp()`.
	pub fn get_op(cx: &Ctx<'_>, this: InsnId) -> IfOp {
		Self::data(cx, this).op
	}

	/// Java `public void invertCondition()`.
	pub fn invert_condition(cx: &mut Ctx<'_>, this: InsnId) {
		let d = Self::data_mut(cx, this);
		d.op = d.op.invert();
		let tmp = d.then_block;
		d.then_block = d.else_block;
		d.else_block = tmp;
	}

	/// Change 'a != false' to 'a == true'
	/// Java `public void normalize()`.
	pub fn normalize(cx: &mut Ctx<'_>, this: InsnId) {
		if Self::get_op(cx, this) == IfOp::NE && InsnArg::is_false(cx, InsnNode::get_arg(cx, this, 1)) {
			let arg0 = InsnNode::get_arg(cx, this, 0);
			let lit_true = literal_arg::lit_true(cx);
			Self::change_condition(cx, this, IfOp::EQ, arg0, lit_true);
		}
	}

	/// Java `public void changeCondition(IfOp op, InsnArg arg1, InsnArg arg2)`.
	pub fn change_condition(cx: &mut Ctx<'_>, this: InsnId, op: IfOp, arg1: ArgId, arg2: ArgId) {
		Self::data_mut(cx, this).op = op;
		InsnNode::set_arg(cx, this, 0, arg1);
		InsnNode::set_arg(cx, this, 1, arg2);
	}

	/// Java `@Override public void initBlocks(BlockNode curBlock)`.
	pub fn init_blocks(cx: &mut Ctx<'_>, this: InsnId, cur_block: BlockId) {
		let target = Self::target(cx, this);
		let successors = BlockNode::get_successors(cx, cur_block);
		let then_block = get_block_by_offset(cx, target, successors);
		let else_block = if successors.len() == 1 {
			then_block
		} else {
			select_other(cx, then_block, successors)
		};
		let d = Self::data_mut(cx, this);
		d.then_block = Some(then_block);
		d.else_block = Some(else_block);
	}

	/// Java `@Override public boolean replaceTargetBlock(BlockNode origin, BlockNode replace)`.
	pub fn replace_target_block(cx: &mut Ctx<'_>, this: InsnId, origin: BlockId, replace: BlockId) -> bool {
		let d = Self::data_mut(cx, this);
		let mut replaced = false;
		if d.then_block == Some(origin) {
			d.then_block = Some(replace);
			replaced = true;
		}
		if d.else_block == Some(origin) {
			d.else_block = Some(replace);
			replaced = true;
		}
		replaced
	}

	/// Java `public BlockNode getThenBlock()`.
	pub fn get_then_block(cx: &Ctx<'_>, this: InsnId) -> Option<BlockId> {
		Self::data(cx, this).then_block
	}

	/// Java `public BlockNode getElseBlock()`.
	pub fn get_else_block(cx: &Ctx<'_>, this: InsnId) -> Option<BlockId> {
		Self::data(cx, this).else_block
	}

	/// Java `@Override public int getTarget()`.
	pub fn get_target(cx: &Ctx<'_>, this: InsnId) -> i32 {
		match Self::data(cx, this).then_block {
			None => Self::target(cx, this),
			Some(then_block) => BlockNode::get_start_offset(cx, then_block),
		}
	}

	/// Java `@Override public boolean isSame(InsnNode obj)`.
	pub fn is_same(cx: &Ctx<'_>, this: InsnId, obj: InsnId) -> bool {
		if this == obj {
			return true;
		}
		// super.isSame(obj): GotoNode does not override isSame, so this is InsnNode's body.
		if !matches!(cx.body().insns[obj].kind, InsnNodeKind::IfNode(_)) || !InsnNode::is_same_base(cx, this, obj) {
			return false;
		}
		Self::data(cx, this).op == Self::data(cx, obj).op
	}

	/// Java `isSame(InsnNode obj)` with `this` in the body of `this_mth` and `obj` in the body of
	/// `other_mth` (see `InsnNode::is_same_cross_body`); each side is read from its own body.
	pub fn is_same_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, obj: InsnId) -> bool {
		if this_mth == other_mth && this == obj {
			return true;
		}
		if !matches!(&cx.body_of(other_mth).insns[obj].kind, InsnNodeKind::IfNode(_))
			|| !InsnNode::is_same_base_cross_body(cx, this_mth, this, other_mth, obj)
		{
			return false;
		}
		Self::data_of(cx, this_mth, this).op == Self::data_of(cx, other_mth, obj).op
	}

	/// Java `@Override public InsnNode copy()`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let op = Self::data(cx, this).op;
		let target = Self::target(cx, this);
		let copy = Self::new_if_op_int(cx, op, target);
		let then_block = Self::data(cx, this).then_block;
		let else_block = Self::data(cx, this).else_block;
		let d = Self::data_mut(cx, copy);
		d.then_block = then_block;
		d.else_block = else_block;
		InsnNode::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let node = &cx.body().insns[this];
		let d = Self::data(cx, this);
		let mut sb = JStrBuilder::new();
		sb.append(&insn_utils::format_offset(node.offset));
		sb.append_str(": ");
		sb.append(&insn_utils::insn_type_to_string(node.insn_type));
		sb.append(&InsnArg::to_jstring(cx, InsnNode::get_arg(cx, this, 0)));
		sb.append_char(u16::from(b' '));
		sb.append(&d.op.get_symbol());
		sb.append_char(u16::from(b' '));
		sb.append(&InsnArg::to_jstring(cx, InsnNode::get_arg(cx, this, 1)));
		sb.append_str("  -> ");
		match d.then_block {
			Some(then_block) => {
				sb.append(&BlockNode::to_jstring(cx, then_block));
			}
			None => {
				sb.append(&insn_utils::format_offset(d.goto_node.target));
			}
		}
		sb.append(&InsnNode::attributes_string(cx, this));
		sb.build()
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for IfNode {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.then_block.trace(m);
		self.else_block.trace(m);
	}
}
