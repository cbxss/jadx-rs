// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/TargetInsnNode.java

//! Java `public abstract class TargetInsnNode extends InsnNode`.
//!
//! PORTING.md resolved questions 2 and 5: `TargetInsnNode` is abstract, so it has no
//! `InsnNodeKind` variant of its own and no fields. Its subclasses `GotoNode`, `IfNode`,
//! `SwitchInsn` and `JsrNode` are the kinds of the body-scope `InsnNode` arena object (`InsnId`);
//! the inherited `InsnNode` / `LineAttrNode` / `AttrNode` state stays in `InsnNode`.
//! The overridden methods (`initBlocks`, `replaceTargetBlock`) match on the kind and delegate to
//! the subclass associated functions in the subclass files. Kinds that do not override them
//! (`GotoNode`, `JsrNode`) run the empty base body.

use crate::core::dex::instructions::if_node::IfNode;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::switch_insn::SwitchInsn;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::ir::context::Ctx;
use crate::ir::{BlockId, InsnId};

/// Java `public abstract class TargetInsnNode extends InsnNode`.
/// No fields of its own; values of this class are `InsnId`s, and its members are associated
/// functions taking the insn ID.
pub struct TargetInsnNode;

impl TargetInsnNode {
	/// Java `public TargetInsnNode(InsnType type, int argsCount)`: `super(type, argsCount)`.
	/// The class adds no state, so this is only the `InsnNode` base construction; subclass
	/// constructors call it as their `super(..)`.
	pub(crate) fn new_kind(kind: InsnNodeKind, insn_type: InsnType, args_count: i32) -> InsnNode {
		InsnNode::new_kind(kind, insn_type, args_count)
	}

	/// Java `public void initBlocks(BlockNode curBlock) {}`.
	/// Overridden by `IfNode` and `SwitchInsn`; `GotoNode` and `JsrNode` keep the empty body.
	pub fn init_blocks(cx: &mut Ctx<'_>, this: InsnId, cur_block: BlockId) {
		if matches!(cx.body().insns[this].kind, InsnNodeKind::IfNode(_)) {
			IfNode::init_blocks(cx, this, cur_block);
		} else if matches!(cx.body().insns[this].kind, InsnNodeKind::SwitchInsn(_)) {
			SwitchInsn::init_blocks(cx, this, cur_block);
		}
	}

	/// Java `public boolean replaceTargetBlock(BlockNode origin, BlockNode replace) { return false; }`.
	/// Overridden by `IfNode` and `SwitchInsn`; `GotoNode` and `JsrNode` keep `return false`.
	pub fn replace_target_block(cx: &mut Ctx<'_>, this: InsnId, origin: BlockId, replace: BlockId) -> bool {
		if matches!(cx.body().insns[this].kind, InsnNodeKind::IfNode(_)) {
			return IfNode::replace_target_block(cx, this, origin, replace);
		}
		if matches!(cx.body().insns[this].kind, InsnNodeKind::SwitchInsn(_)) {
			return SwitchInsn::replace_target_block(cx, this, origin, replace);
		}
		false
	}
}
