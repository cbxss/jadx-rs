// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/mods/TernaryInsn.java

use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::regions::conditions::if_condition::{self, IfCondition, Mode};
use crate::core::utils::insn_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, CondId, InsnId, MethodId};
use crate::java::{JList, JStr, JStrBuilder};

/// Subclass data in `InsnNodeKind::TernaryInsn`; inherited fields live in `InsnNode`.
pub struct TernaryInsn {
	/// OWNERSHIP.tsv: `Option<CondId>` (not set by the private constructor; `copy` sets it right after).
	condition: Option<CondId>,
}

impl TernaryInsn {
	/// Java `public TernaryInsn(IfCondition condition, RegisterArg result, InsnArg th, InsnArg els)`.
	/// `result` is null at `TernaryMod.java:166`.
	pub fn new_if_condition_register_arg_insn_arg_insn_arg(
		cx: &mut Ctx<'_>,
		condition: CondId,
		result: Option<ArgId>,
		th: ArgId,
		els: ArgId,
	) -> InsnId {
		let this = Self::new(cx);
		InsnNode::set_result(cx, this, result);

		if InsnArg::is_false(cx, th) && InsnArg::is_true(cx, els) {
			// inverted
			let inverted = if_condition::invert(cx, condition);
			Self::data_mut(cx, this).condition = Some(inverted);
			InsnNode::add_arg(cx, this, els);
			InsnNode::add_arg(cx, this, th);
		} else {
			Self::data_mut(cx, this).condition = Some(condition);
			InsnNode::add_arg(cx, this, th);
			InsnNode::add_arg(cx, this, els);
		}
		Self::visit_insns_consumer(cx, this, &mut |cx: &mut Ctx<'_>, insn: InsnId| {
			InsnNode::inherit_metadata(cx, this, insn)
		});
		this
	}

	/// Java `private TernaryInsn()`: `super(InsnType.TERNARY, 2)`.
	fn new(cx: &mut Ctx<'_>) -> InsnId {
		let insn = InsnNode::new_kind(InsnNodeKind::TernaryInsn(TernaryInsn { condition: None }), InsnType::TERNARY, 2);
		cx.body_mut().insns.alloc(insn)
	}

	pub fn get_condition(cx: &Ctx<'_>, this: InsnId) -> CondId {
		Self::condition(cx, this)
	}

	pub fn simplify_condition(cx: &mut Ctx<'_>, this: InsnId) {
		let condition = Self::condition(cx, this);
		let simplified = if_condition::simplify(cx, condition);
		Self::data_mut(cx, this).condition = Some(simplified);
		if IfCondition::get_mode(cx, simplified) == Mode::NOT {
			Self::invert(cx, this);
		}
	}

	fn invert(cx: &mut Ctx<'_>, this: InsnId) {
		let condition = Self::condition(cx, this);
		let inverted = if_condition::invert(cx, condition);
		Self::data_mut(cx, this).condition = Some(inverted);
		let tmp = InsnNode::get_arg(cx, this, 0);
		let arg1 = InsnNode::get_arg(cx, this, 1);
		InsnNode::set_arg(cx, this, 0, arg1);
		InsnNode::set_arg(cx, this, 1, tmp);
	}

	/// Java `@Override public void getRegisterArgs(Collection<RegisterArg> list)`.
	pub fn get_register_args(cx: &Ctx<'_>, this: InsnId, list: &mut JList<ArgId>) {
		InsnNode::get_register_args_base(cx, this, list);
		let condition = Self::condition(cx, this);
		list.add_all(IfCondition::get_register_args(cx, condition));
	}

	/// Java `@Override public boolean replaceArg(InsnArg from, InsnArg to)`.
	pub fn replace_arg(cx: &mut Ctx<'_>, this: InsnId, from: ArgId, to: ArgId) -> bool {
		if InsnNode::replace_arg_base(cx, this, from, to) {
			return true;
		}
		let condition = Self::condition(cx, this);
		IfCondition::replace_arg(cx, condition, from, to)
	}

	/// Java `public void visitInsns(Consumer<InsnNode> visitor)` (overrides `InsnNode.visitInsns`).
	pub fn visit_insns_consumer(cx: &mut Ctx<'_>, this: InsnId, visitor: &mut dyn FnMut(&mut Ctx<'_>, InsnId)) {
		InsnNode::visit_insns_consumer_base(cx, this, visitor);
		let condition = Self::condition(cx, this);
		IfCondition::visit_insns(cx, condition, visitor);
	}

	/// Java `@Override public boolean isSame(InsnNode obj)`.
	pub fn is_same(cx: &Ctx<'_>, this: InsnId, obj: InsnId) -> bool {
		if this == obj {
			return true;
		}
		if !matches!(&cx.body().insns[obj].kind, InsnNodeKind::TernaryInsn(_)) || !InsnNode::is_same_base(cx, this, obj) {
			return false;
		}
		let this_condition = Self::condition(cx, this);
		// Java `IfCondition.equals` returns false for a null argument (instanceof check).
		let Some(that_condition) = Self::data(cx, obj).condition else {
			return false;
		};
		IfCondition::java_equals(cx, this_condition, that_condition)
	}

	/// Java `isSame(InsnNode obj)` with `this` in the body of `this_mth` and `obj` in the body of
	/// `other_mth` (see `InsnNode::is_same_cross_body`); each side is read from its own body.
	pub fn is_same_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, obj: InsnId) -> bool {
		if this_mth == other_mth && this == obj {
			return true;
		}
		if !matches!(&cx.body_of(other_mth).insns[obj].kind, InsnNodeKind::TernaryInsn(_))
			|| !InsnNode::is_same_base_cross_body(cx, this_mth, this, other_mth, obj)
		{
			return false;
		}
		let this_condition = Self::data_of(cx, this_mth, this).condition.expect("NPE: TernaryInsn.condition");
		// Java `IfCondition.equals` returns false for a null argument (instanceof check).
		let Some(that_condition) = Self::data_of(cx, other_mth, obj).condition else {
			return false;
		};
		// JAVA: return condition.equals(that.condition);
		IfCondition::java_equals_cross_body(cx, this_mth, this_condition, other_mth, that_condition)
	}

	/// Java `@Override public InsnNode copy()`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let copy = Self::new(cx);
		let condition = Self::data(cx, this).condition;
		Self::data_mut(cx, copy).condition = condition;
		InsnNode::copy_common_params(cx, this, copy)
	}

	/// Java `copy.condition = condition` from outside `copy()`: points `this` at the `IfCondition`
	/// object `condition` (shared, as Java's `copy()` leaves it). Used by `InlineMethods` to mirror
	/// a `replaceArg` on an inlined copy's condition back into the stored `MethodInlineAttr` insn.
	pub fn share_condition(cx: &mut Ctx<'_>, this: InsnId, condition: CondId) {
		Self::data_mut(cx, this).condition = Some(condition);
	}

	/// Java `@Override public void rebindArgs()`.
	pub fn rebind_args(cx: &mut Ctx<'_>, this: InsnId) {
		InsnNode::rebind_args_base(cx, this);
		let condition = Self::condition(cx, this);
		for reg in IfCondition::get_register_args(cx, condition) {
			let parent_insn = InsnArg::get_parent_insn(cx, reg);
			if let Some(parent_insn) = parent_insn {
				InsnNode::rebind_args(cx, parent_insn);
			}
		}
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&insn_utils::format_offset(InsnNode::get_offset(cx, this)));
		sb.append_str(": TERNARY ");
		match InsnNode::get_result(cx, this) {
			Some(result) => {
				sb.append(&InsnArg::to_jstring(cx, result));
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str(" = (");
		sb.append(&IfCondition::to_jstring(cx, Self::condition(cx, this)));
		sb.append_str(") ? ");
		sb.append(&InsnArg::to_jstring(cx, InsnNode::get_arg(cx, this, 0)));
		sb.append_str(" : ");
		sb.append(&InsnArg::to_jstring(cx, InsnNode::get_arg(cx, this, 1)));
		sb.build()
	}

	/// Field read of `condition`; null → NullPointerException (Java dereferences it).
	fn condition(cx: &Ctx<'_>, this: InsnId) -> CondId {
		Self::data(cx, this).condition.expect("NPE: TernaryInsn.condition")
	}

	fn data<'c>(cx: &'c Ctx<'_>, this: InsnId) -> &'c TernaryInsn {
		match &cx.body().insns[this].kind {
			InsnNodeKind::TernaryInsn(data) => data,
			_ => panic!("ClassCastException: InsnNode is not TernaryInsn"),
		}
	}

	/// `data` for an insn of the body of `mth` (cross-body `isSame`).
	fn data_of<'a>(cx: &'a Ctx<'_>, mth: MethodId, this: InsnId) -> &'a TernaryInsn {
		match &cx.body_of(mth).insns[this].kind {
			InsnNodeKind::TernaryInsn(data) => data,
			_ => panic!("ClassCastException: InsnNode is not TernaryInsn"),
		}
	}

	fn data_mut<'c>(cx: &'c mut Ctx<'_>, this: InsnId) -> &'c mut TernaryInsn {
		match &mut cx.body_mut().insns[this].kind {
			InsnNodeKind::TernaryInsn(data) => data,
			_ => panic!("ClassCastException: InsnNode is not TernaryInsn"),
		}
	}
}

/// Detached copy of the TernaryInsn payload: condition is copied into the tree through m.cond (Java copy() shares the IfCondition reference; replaceArg can mutate it through any holder, see InlineMethods::write_back_shared_conditions for the one place that matters).
impl crate::ir::insn_tree::DetachedCopy for TernaryInsn {
	fn detached_copy(&self, m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		TernaryInsn { condition: self.condition.map(|c| m.cond(c)) }
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for TernaryInsn {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.condition.trace(m);
	}
}
