// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/ArithNode.java

//! Java `public class ArithNode extends InsnNode`.
//!
//! PORTING.md resolved questions 2 and 5: `ArithNode` is the `InsnNodeKind::ArithNode` kind of
//! the body-scope `InsnNode` arena object (`InsnId`). This struct holds only the subclass field;
//! the inherited `InsnNode` / `LineAttrNode` / `AttrNode` state stays in `InsnNode`.
//! The base `InsnNode` methods overridden here (`isSame`, `copy`, `toString`) are matched on the
//! kind by the base file and delegate to the associated functions below. `super.xxx(..)` calls
//! use the base `InsnNode` bodies (`*_base`) so they do not re-dispatch to these overrides.
//! Java static methods (`build`, `buildLit`, `fixResultType`, `fixArgType`) are free functions.

use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg::{self, InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::literal_arg::LiteralArg;
use crate::core::dex::instructions::arith_op::ArithOp;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::insn_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId, MethodId};
use crate::java::{JStr, JStrBuilder};
use crate::jthrow;

/// Java `public static ArithNode build(InsnData insn, ArithOp op, ArgType type)`.
pub fn build(cx: &mut Ctx<'_>, insn: &dyn InsnData, op: ArithOp, type_: &ArgType) -> InsnId {
	let res_arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(fix_result_type(op, type_)));
	let arg_type = fix_arg_type(op, type_);
	match insn.get_regs_count() {
		2 => {
			let a = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type.clone()));
			let b = insn_arg::reg_insn_data_int_arg_type(cx, insn, 1, Some(arg_type));
			ArithNode::new(cx, op, Some(res_arg), a, b)
		}
		3 => {
			let a = insn_arg::reg_insn_data_int_arg_type(cx, insn, 1, Some(arg_type.clone()));
			let b = insn_arg::reg_insn_data_int_arg_type(cx, insn, 2, Some(arg_type));
			ArithNode::new(cx, op, Some(res_arg), a, b)
		}
		_ => {
			// JAVA: "" + insn -> InsnData.toString()
			let insn_str: JStr = insn.to_jstring();
			jthrow!(JADX_RUNTIME_EXCEPTION, "Unexpected registers count in {}", insn_str);
		}
	}
}

/// Java `public static ArithNode buildLit(InsnData insn, ArithOp op, ArgType type)`.
pub fn build_lit(cx: &mut Ctx<'_>, insn: &dyn InsnData, op: ArithOp, type_: &ArgType) -> InsnId {
	let res_arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(fix_result_type(op, type_)));
	let arg_type = fix_arg_type(op, type_);
	let lit_arg = insn_arg::lit_insn_data_arg_type(cx, insn, Some(arg_type.clone()));
	match insn.get_regs_count() {
		1 => {
			let a = insn_arg::reg_insn_data_int_arg_type(cx, insn, 0, Some(arg_type));
			ArithNode::new(cx, op, Some(res_arg), a, lit_arg)
		}
		2 => {
			let a = insn_arg::reg_insn_data_int_arg_type(cx, insn, 1, Some(arg_type));
			ArithNode::new(cx, op, Some(res_arg), a, lit_arg)
		}
		_ => {
			// JAVA: "" + insn -> InsnData.toString()
			let insn_str: JStr = insn.to_jstring();
			jthrow!(JADX_RUNTIME_EXCEPTION, "Unexpected registers count in {}", insn_str);
		}
	}
}

/// Java `private static ArgType fixResultType(ArithOp op, ArgType type)`.
fn fix_result_type(op: ArithOp, type_: &ArgType) -> ArgType {
	// Java `type == ArgType.INT`: identity.
	if type_.same(&arg_type::INT) && op.is_bit_op() {
		return arg_type::INT_BOOLEAN.clone();
	}
	type_.clone()
}

/// Java `private static ArgType fixArgType(ArithOp op, ArgType type)`.
fn fix_arg_type(op: ArithOp, type_: &ArgType) -> ArgType {
	// Java `type == ArgType.INT`: identity.
	if type_.same(&arg_type::INT) && op.is_bit_op() {
		return arg_type::NARROW_NUMBERS_NO_FLOAT.clone();
	}
	type_.clone()
}

/// Subclass fields of the `InsnNodeKind::ArithNode` arena object.
pub struct ArithNode {
	/// Java `private final ArithOp op;`
	op: ArithOp,
}

impl ArithNode {
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a ArithNode {
		match &cx.body().insns[this].kind {
			InsnNodeKind::ArithNode(a) => a,
			_ => panic!("ClassCastException: InsnNode cannot be cast to ArithNode"),
		}
	}

	/// `data` for an insn of the body of `mth` (cross-body `isSame`).
	fn data_of<'a>(cx: &'a Ctx<'_>, mth: MethodId, this: InsnId) -> &'a ArithNode {
		match &cx.body_of(mth).insns[this].kind {
			InsnNodeKind::ArithNode(a) => a,
			_ => panic!("ClassCastException: InsnNode cannot be cast to ArithNode"),
		}
	}

	/// Java `public ArithNode(ArithOp op, @Nullable RegisterArg res, InsnArg a, InsnArg b)`:
	/// `super(InsnType.ARITH, 2)`, `this.op = op`, `setResult(res)`, `addArg(a)`, `addArg(b)`.
	pub fn new(cx: &mut Ctx<'_>, op: ArithOp, res: Option<ArgId>, a: ArgId, b: ArgId) -> InsnId {
		let node = InsnNode::new_kind(InsnNodeKind::ArithNode(ArithNode { op }), InsnType::ARITH, 2);
		let this = cx.body_mut().insns.alloc(node);
		InsnNode::set_result(cx, this, res);
		InsnNode::add_arg(cx, this, a);
		InsnNode::add_arg(cx, this, b);
		this
	}

	/// Java `public static ArithNode oneArgOp(ArithOp op, InsnArg res, InsnArg a)`:
	/// create one argument arithmetic instructions (a+=2). Result is not set (null).
	pub fn one_arg_op(cx: &mut Ctx<'_>, op: ArithOp, res: ArgId, a: ArgId) -> InsnId {
		let insn = Self::new(cx, op, None, res, a);
		cx.body_mut().insns[insn].add_a_flag(AFlag::ARITH_ONEARG);
		insn
	}

	/// Java `public ArithOp getOp()`.
	pub fn get_op(cx: &Ctx<'_>, this: InsnId) -> ArithOp {
		Self::data(cx, this).op
	}

	/// Java `@Override public boolean isSame(InsnNode obj)`.
	pub fn is_same(cx: &Ctx<'_>, this: InsnId, obj: InsnId) -> bool {
		if this == obj {
			return true;
		}
		if !matches!(&cx.body().insns[obj].kind, InsnNodeKind::ArithNode(_)) || !InsnNode::is_same_base(cx, this, obj) {
			return false;
		}
		let other = obj;
		Self::data(cx, this).op == Self::data(cx, other).op && Self::is_same_literal(cx, this, other)
	}

	/// Java `private boolean isSameLiteral(ArithNode other)`.
	fn is_same_literal(cx: &Ctx<'_>, this: InsnId, other: InsnId) -> bool {
		let this_second = InsnNode::get_arg(cx, this, 1);
		let other_second = InsnNode::get_arg(cx, other, 1);
		if InsnArg::is_literal(cx, this_second) != InsnArg::is_literal(cx, other_second) {
			return false;
		}
		if !InsnArg::is_literal(cx, this_second) {
			// both not literals
			return true;
		}
		// both literals
		let this_lit = LiteralArg::get_literal(cx, this_second);
		let other_lit = LiteralArg::get_literal(cx, other_second);
		this_lit == other_lit
	}

	/// Java `isSame(InsnNode obj)` with `this` in the body of `this_mth` and `obj` in the body of
	/// `other_mth` (see `InsnNode::is_same_cross_body`).
	pub fn is_same_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, obj: InsnId) -> bool {
		if this_mth == other_mth && this == obj {
			return true;
		}
		if !matches!(&cx.body_of(other_mth).insns[obj].kind, InsnNodeKind::ArithNode(_))
			|| !InsnNode::is_same_base_cross_body(cx, this_mth, this, other_mth, obj)
		{
			return false;
		}
		let other = obj;
		Self::data_of(cx, this_mth, this).op == Self::data_of(cx, other_mth, other).op
			&& Self::is_same_literal_cross_body(cx, this_mth, this, other_mth, other)
	}

	/// Java `private boolean isSameLiteral(ArithNode other)`, each side read from its own body.
	fn is_same_literal_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, other: InsnId) -> bool {
		let this_body = cx.body_of(this_mth);
		let other_body = cx.body_of(other_mth);
		// Java `getArg(1)`: ArithNode does not override getArg (base `arguments.get(1)`).
		let this_second = this_body.insns[this].arguments[1];
		let other_second = other_body.insns[other].arguments[1];
		// Java `isLiteral()`: only LiteralArg overrides it (with true).
		let this_is_lit = matches!(this_body.args[this_second].kind, InsnArgKind::LiteralArg(_));
		let other_is_lit = matches!(other_body.args[other_second].kind, InsnArgKind::LiteralArg(_));
		if this_is_lit != other_is_lit {
			return false;
		}
		if !this_is_lit {
			// both not literals
			return true;
		}
		// both literals
		// JAVA: ((LiteralArg) thisSecond).getLiteral() == ((LiteralArg) otherSecond).getLiteral()
		let lit = |k: &InsnArgKind| match k {
			InsnArgKind::LiteralArg(l) => l.literal(),
			_ => unreachable!("checked isLiteral above"),
		};
		lit(&this_body.args[this_second].kind) == lit(&other_body.args[other_second].kind)
	}

	/// Java `@Override public InsnNode copy()`:
	/// `copyCommonParams(new ArithNode(op, null, getArg(0).duplicate(), getArg(1).duplicate()))`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let op = Self::data(cx, this).op;
		let arg0 = InsnNode::get_arg(cx, this, 0);
		let a = InsnArg::duplicate(cx, arg0);
		let arg1 = InsnNode::get_arg(cx, this, 1);
		let b = InsnArg::duplicate(cx, arg1);
		let copy = Self::new(cx, op, None, a, b);
		InsnNode::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&insn_utils::format_offset(InsnNode::get_offset(cx, this)));
		sb.append_str(": ARITH ");
		let op = Self::data(cx, this).op;
		if cx.body().insns[this].contains_a_flag(AFlag::ARITH_ONEARG) {
			sb.append(&InsnArg::to_jstring(cx, InsnNode::get_arg(cx, this, 0)));
			sb.append_char(u16::from(b' '));
			sb.append(&op.get_symbol());
			sb.append_str("= ");
			sb.append(&InsnArg::to_jstring(cx, InsnNode::get_arg(cx, this, 1)));
		} else {
			let result = InsnNode::get_result(cx, this);
			if let Some(result) = result {
				sb.append(&InsnArg::to_jstring(cx, result));
				sb.append_str(" = ");
			}
			sb.append(&InsnArg::to_jstring(cx, InsnNode::get_arg(cx, this, 0)));
			sb.append_char(u16::from(b' '));
			sb.append(&op.get_symbol());
			sb.append_char(u16::from(b' '));
			sb.append(&InsnArg::to_jstring(cx, InsnNode::get_arg(cx, this, 1)));
		}

		InsnNode::append_attributes(cx, this, &mut sb);
		sb.build()
	}
}

/// Detached copy of the subclass payload (`op` only; no body IDs to remap).
impl crate::ir::insn_tree::DetachedCopy for ArithNode {
	fn detached_copy(&self, _m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		ArithNode { op: self.op }
	}
}
