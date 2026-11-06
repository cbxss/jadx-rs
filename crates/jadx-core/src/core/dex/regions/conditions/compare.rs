// Ported from jadx-core/src/main/java/jadx/core/dex/regions/conditions/Compare.java

//! Java `public final class Compare`.
//!
//! TYPES.tsv: body scope, `CompareId` (stored in `MethodBody.compares`), equality `identity`
//! (Java does not override `equals`/`hashCode`, so `IfCondition` compares `Compare` by arena ID).
//! Instance methods are associated functions taking `cx` and `this: CompareId`.

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::if_node::IfNode;
use crate::core::dex::instructions::if_op::IfOp;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, CompareId, InsnId};
use crate::java::{JStr, JStrBuilder};

/// Java `public final class Compare`.
pub struct Compare {
	/// Java `private final IfNode insn`.
	insn: InsnId,
}

impl Compare {
	/// Java `public Compare(IfNode insn)`.
	pub fn new(cx: &mut Ctx, insn: InsnId) -> CompareId {
		cx.body_mut().insns[insn].add_a_flag(AFlag::HIDDEN);
		cx.body_mut().compares.alloc(Compare { insn })
	}

	/// Java `public IfOp getOp()`.
	pub fn get_op(cx: &Ctx, this: CompareId) -> IfOp {
		let insn = cx.body().compares[this].insn;
		IfNode::get_op(cx, insn)
	}

	/// Java `public InsnArg getA()`.
	pub fn get_a(cx: &Ctx, this: CompareId) -> ArgId {
		let insn = cx.body().compares[this].insn;
		InsnNode::get_arg(cx, insn, 0)
	}

	/// Java `public InsnArg getB()`.
	pub fn get_b(cx: &Ctx, this: CompareId) -> ArgId {
		let insn = cx.body().compares[this].insn;
		InsnNode::get_arg(cx, insn, 1)
	}

	/// Java `public IfNode getInsn()`.
	pub fn get_insn(cx: &Ctx, this: CompareId) -> InsnId {
		cx.body().compares[this].insn
	}

	/// Java `public Compare invert()`.
	pub fn invert(cx: &mut Ctx, this: CompareId) -> CompareId {
		let insn = cx.body().compares[this].insn;
		IfNode::invert_condition(cx, insn);
		this
	}

	/// Java `public void normalize()`.
	pub fn normalize(cx: &mut Ctx, this: CompareId) {
		let insn = cx.body().compares[this].insn;
		IfNode::normalize(cx, insn);
	}

	/// Java `@Override public String toString()`:
	/// `getA() + " " + getOp().getSymbol() + ' ' + getB()`.
	pub fn to_jstring(cx: &Ctx, this: CompareId) -> JStr {
		let a = Compare::get_a(cx, this);
		let mut sb = JStrBuilder::new();
		sb.append(&InsnArg::to_jstring(cx, a));
		sb.append_str(" ");
		let op = Compare::get_op(cx, this);
		sb.append(&op.get_symbol());
		sb.append_char(' ' as u16);
		let b = Compare::get_b(cx, this);
		sb.append(&InsnArg::to_jstring(cx, b));
		sb.build()
	}
}

/// `ir::insn_tree::DetachedCopy`: the IfNode is copied through `m.insn` (pulls the IfNode and its args, wrapped insns included, into the tree).
impl crate::ir::insn_tree::DetachedCopy for Compare {
	fn detached_copy(&self, m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		Compare { insn: m.insn(self.insn) }
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for Compare {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.insn.trace(m);
	}
}
