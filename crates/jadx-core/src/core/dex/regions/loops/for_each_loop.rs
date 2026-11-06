// Ported from jadx-core/src/main/java/jadx/core/dex/regions/loops/ForEachLoop.java

//! Java `public final class ForEachLoop extends LoopType`.
//!
//! PORTING.md resolved question 5 (subclass mechanics): `LoopType` is one value struct whose
//! `kind: LoopTypeKind` names the subclass; `LoopTypeKind::ForEachLoop(ForEachLoop)` carries this
//! file's data. The subclass constructor `ForEachLoop::new(..)` returns the `LoopType` base (Java's
//! `super()` is `LoopType::new_kind`). The subclass methods are plain methods on the payload, since
//! Java declares them on `ForEachLoop` only; a caller holding a `LoopType` reaches them through a
//! `match` on `LoopTypeKind::ForEachLoop` (Java's cast).
//!
//! `varArgInsn` / `iterableArgInsn` are `InsnNode` fields (OWNERSHIP.tsv: `body-value`, `InsnId`,
//! final, never null), so they are stored as `InsnId`. Creating those instructions needs the method
//! body, so the constructor takes `cx`. `ForEachLoop` is a `value` type (TYPES.tsv) with identity
//! equality (no `equals` override), so there is no `PartialEq`, `Clone` or `to_jstring` here.

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::loop_info::LoopInfo;
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::regions::loops::loop_region::LoopRegion;
use crate::core::dex::regions::loops::loop_type::{LoopType, LoopTypeKind};
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId, RegionId};

/// Java `ForEachLoop` payload. Inherited `LoopType` state lives in the base `LoopType`; this struct
/// is only the `LoopTypeKind::ForEachLoop` variant data.
pub struct ForEachLoop {
	/// Java `private final InsnNode varArgInsn`.
	var_arg_insn: InsnId,
	/// Java `private final InsnNode iterableArgInsn`.
	iterable_arg_insn: InsnId,
}

impl ForEachLoop {
	/// Java `public ForEachLoop(RegisterArg varArg, InsnArg iterableArg)`: implicit `super()`
	/// (`LoopType()`), then the field initializers in order, then the constructor body. Returns the
	/// `LoopType` base holding this kind.
	pub fn new(cx: &mut Ctx<'_>, var_arg: ArgId, iterable_arg: ArgId) -> LoopType {
		// store for-each args in fake instructions to
		// save code semantics and allow args manipulations like args inlining
		let var_arg_insn = InsnNode::new_insn_type_int(cx, InsnType::REGION_ARG, 0);
		cx.body_mut().insns[var_arg_insn].add_a_flag(AFlag::DONT_INLINE);
		let var_dup = RegisterArg::duplicate(cx, var_arg);
		InsnNode::set_result(cx, var_arg_insn, Some(var_dup));

		let iterable_arg_insn = InsnNode::new_insn_type_int(cx, InsnType::REGION_ARG, 1);
		cx.body_mut().insns[iterable_arg_insn].add_a_flag(AFlag::DONT_INLINE);
		let iterable_dup = InsnArg::duplicate(cx, iterable_arg);
		InsnNode::add_arg(cx, iterable_arg_insn, iterable_dup);

		let this = ForEachLoop { var_arg_insn, iterable_arg_insn };

		// will be declared at codegen
		let var = this.get_var_arg(cx);
		let s_var = RegisterArg::get_s_var(cx, var).expect("NPE: varArg.getSVar()");
		let code_var = SSAVar::get_code_var(cx, s_var);
		CodeVar::set_declared(cx, code_var, true);

		LoopType::new_kind(LoopTypeKind::ForEachLoop(this))
	}

	/// Java `public void injectFakeInsns(LoopRegion loopRegion)`.
	pub fn inject_fake_insns(&self, cx: &mut Ctx<'_>, loop_region: RegionId) {
		let info = LoopRegion::get_info(cx, loop_region);
		let pre_header = LoopInfo::get_pre_header(cx, info);
		BlockNode::get_instructions_mut(cx, pre_header).add(self.iterable_arg_insn);
		// JAVA: loopRegion.getHeader() is @Nullable in OWNERSHIP.tsv; Java dereferences it unchecked
		let header = LoopRegion::get_header(cx, loop_region).expect("NPE: loopRegion.getHeader()");
		BlockNode::get_instructions_mut(cx, header).insert(0, self.var_arg_insn);
	}

	/// Java `public RegisterArg getVarArg()`.
	pub fn get_var_arg(&self, cx: &Ctx<'_>) -> ArgId {
		// JAVA: result is set in the constructor (never null)
		InsnNode::get_result(cx, self.var_arg_insn).expect("NPE: varArgInsn.getResult()")
	}

	/// Java `public InsnArg getIterableArg()`.
	pub fn get_iterable_arg(&self, cx: &Ctx<'_>) -> ArgId {
		InsnNode::get_arg(cx, self.iterable_arg_insn, 0)
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for ForEachLoop {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.var_arg_insn.trace(m);
		self.iterable_arg_insn.trace(m);
	}
}
