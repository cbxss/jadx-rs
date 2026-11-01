// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/BaseInvokeNode.java

//! Java `public abstract class BaseInvokeNode extends InsnNode`.
//!
//! PORTING.md resolved questions 2 and 5: `BaseInvokeNode` is abstract, so it has no
//! `InsnNodeKind` variant of its own and no fields. Its subclasses `InvokeNode`, `ConstructorInsn`,
//! `InvokeCustomNode`, `InvokeCustomRawNode` and `InvokePolymorphicNode` are the kinds of the
//! body-scope `InsnNode` arena object (`InsnId`); the inherited `InsnNode` / `LineAttrNode` /
//! `AttrNode` state stays in `InsnNode`.
//! The abstract methods match on the kind and delegate to the subclass associated functions in
//! the subclass files. Kinds that do not override a method (`InvokeCustomNode` and
//! `InvokeCustomRawNode` for `getCallMth`, `InvokePolymorphicNode` for all four) run the body
//! inherited from `InvokeNode`.

use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_custom_node::InvokeCustomNode;
use crate::core::dex::instructions::invoke_custom_raw_node::InvokeCustomRawNode;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::invoke_polymorphic_node::InvokePolymorphicNode;
use crate::core::dex::instructions::mods::constructor_insn::ConstructorInsn;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId, MethodInfoId};

/// Java `public abstract class BaseInvokeNode extends InsnNode`.
/// No fields of its own; values of this class are `InsnId`s, and its members are associated
/// functions taking the insn ID.
pub struct BaseInvokeNode;

impl BaseInvokeNode {
	/// Java `public BaseInvokeNode(InsnType type, int argsCount)`: `super(type, argsCount)`.
	/// The class adds no state, so this is only the `InsnNode` base construction; subclass
	/// constructors call it as their `super(..)`.
	pub(crate) fn new_kind(kind: InsnNodeKind, insn_type: InsnType, args_count: i32) -> InsnNode {
		InsnNode::new_kind(kind, insn_type, args_count)
	}

	/// Java `public abstract MethodInfo getCallMth();`
	/// Implemented by `ConstructorInsn` and `InvokeNode`; the other invoke kinds inherit `InvokeNode`'s.
	pub fn get_call_mth(cx: &Ctx<'_>, this: InsnId) -> MethodInfoId {
		match &cx.body().insns[this].kind {
			InsnNodeKind::ConstructorInsn(_) => ConstructorInsn::get_call_mth(cx, this),
			InsnNodeKind::InvokeNode(_)
			| InsnNodeKind::InvokeCustomNode(_)
			| InsnNodeKind::InvokeCustomRawNode(_)
			| InsnNodeKind::InvokePolymorphicNode(_) => InvokeNode::get_call_mth(cx, this),
			_ => unreachable!("ClassCastException: BaseInvokeNode.getCallMth on a non-invoke insn"),
		}
	}

	/// Java `@Nullable public abstract InsnArg getInstanceArg();`
	/// Implemented by `ConstructorInsn`, `InvokeNode`, `InvokeCustomNode` and `InvokeCustomRawNode`;
	/// `InvokePolymorphicNode` inherits `InvokeNode`'s.
	pub fn get_instance_arg(cx: &Ctx<'_>, this: InsnId) -> Option<ArgId> {
		match &cx.body().insns[this].kind {
			InsnNodeKind::ConstructorInsn(_) => ConstructorInsn::get_instance_arg(cx, this),
			InsnNodeKind::InvokeNode(_) | InsnNodeKind::InvokePolymorphicNode(_) => {
				InvokeNode::get_instance_arg(cx, this)
			}
			InsnNodeKind::InvokeCustomNode(_) => InvokeCustomNode::get_instance_arg(cx, this),
			InsnNodeKind::InvokeCustomRawNode(_) => InvokeCustomRawNode::get_instance_arg(cx, this),
			_ => unreachable!("ClassCastException: BaseInvokeNode.getInstanceArg on a non-invoke insn"),
		}
	}

	/// Java `public abstract boolean isStaticCall();`
	/// Implemented by `ConstructorInsn`, `InvokeNode`, `InvokeCustomNode` and `InvokeCustomRawNode`;
	/// `InvokePolymorphicNode` inherits `InvokeNode`'s.
	pub fn is_static_call(cx: &Ctx<'_>, this: InsnId) -> bool {
		match &cx.body().insns[this].kind {
			InsnNodeKind::ConstructorInsn(_) => ConstructorInsn::is_static_call(cx, this),
			InsnNodeKind::InvokeNode(_) | InsnNodeKind::InvokePolymorphicNode(_) => {
				InvokeNode::is_static_call(cx, this)
			}
			InsnNodeKind::InvokeCustomNode(_) => InvokeCustomNode::is_static_call(cx, this),
			InsnNodeKind::InvokeCustomRawNode(_) => InvokeCustomRawNode::is_static_call(cx, this),
			_ => unreachable!("ClassCastException: BaseInvokeNode.isStaticCall on a non-invoke insn"),
		}
	}

	/// Java `public abstract int getFirstArgOffset();`
	/// Return offset to match method args from {@link #getCallMth()}
	/// Implemented by `ConstructorInsn`, `InvokeNode`, `InvokeCustomNode` and `InvokeCustomRawNode`;
	/// `InvokePolymorphicNode` inherits `InvokeNode`'s.
	pub fn get_first_arg_offset(cx: &Ctx<'_>, this: InsnId) -> i32 {
		match &cx.body().insns[this].kind {
			InsnNodeKind::ConstructorInsn(_) => ConstructorInsn::get_first_arg_offset(cx, this),
			InsnNodeKind::InvokeNode(_) | InsnNodeKind::InvokePolymorphicNode(_) => {
				InvokeNode::get_first_arg_offset(cx, this)
			}
			InsnNodeKind::InvokeCustomNode(_) => InvokeCustomNode::get_first_arg_offset(cx, this),
			InsnNodeKind::InvokeCustomRawNode(_) => InvokeCustomRawNode::get_first_arg_offset(cx, this),
			_ => unreachable!("ClassCastException: BaseInvokeNode.getFirstArgOffset on a non-invoke insn"),
		}
	}
}
