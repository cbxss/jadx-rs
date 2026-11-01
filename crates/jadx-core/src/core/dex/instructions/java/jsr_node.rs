// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/java/JsrNode.java

//! Java `public class JsrNode extends TargetInsnNode`.
//!
//! PORTING.md resolved questions 2 and 5: `JsrNode` is the `InsnNodeKind::JsrNode` kind of the
//! body-scope `InsnNode` arena object (`InsnId`). This struct holds only the subclass field
//! `target`; the inherited `TargetInsnNode` / `InsnNode` / `LineAttrNode` / `AttrNode` state stays
//! in `InsnNode`. `TargetInsnNode` does not override `copy` or `toString`, so `JsrNode`'s own
//! `copy` and `to_jstring` are the only bodies for these members.

use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::target_insn_node::TargetInsnNode;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::utils::insn_utils;
use crate::ir::context::Ctx;
use crate::ir::InsnId;
use crate::java::{JStr, JStrBuilder};

/// Subclass fields of the `InsnNodeKind::JsrNode` arena object.
pub struct JsrNode {
	/// Java `protected final int target;`
	target: i32,
}

impl JsrNode {
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a JsrNode {
		match &cx.body().insns[this].kind {
			InsnNodeKind::JsrNode(j) => j,
			_ => panic!("ClassCastException: InsnNode cannot be cast to JsrNode"),
		}
	}

	/// Java `public JsrNode(int target)`: `this(InsnType.JAVA_JSR, target, 0)`.
	pub fn new_int(cx: &mut Ctx<'_>, target: i32) -> InsnId {
		let node = Self::new_insn_type_int_int(InsnType::JAVA_JSR, target, 0);
		cx.body_mut().insns.alloc(node)
	}

	/// Java `protected JsrNode(InsnType type, int target, int argsCount)`:
	/// `super(type, argsCount)` then `this.target = target`. Returns the `super` value (the base
	/// `InsnNode` built by `TargetInsnNode::new_kind`); the public constructor allocates it.
	pub(crate) fn new_insn_type_int_int(insn_type: InsnType, target: i32, args_count: i32) -> InsnNode {
		TargetInsnNode::new_kind(InsnNodeKind::JsrNode(JsrNode { target }), insn_type, args_count)
	}

	/// Java `public int getTarget()`.
	pub fn get_target(cx: &Ctx<'_>, this: InsnId) -> i32 {
		Self::data(cx, this).target
	}

	/// Java `@Override public InsnNode copy()`: `copyCommonParams(new JsrNode(target))`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let target = Self::data(cx, this).target;
		let copy = Self::new_int(cx, target);
		InsnNode::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public String toString()`:
	/// `baseString() + " -> " + InsnUtils.formatOffset(target) + attributesString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&InsnNode::base_string(cx, this));
		sb.append_str(" -> ");
		sb.append(&insn_utils::format_offset(Self::data(cx, this).target));
		sb.append(&InsnNode::attributes_string(cx, this));
		sb.build()
	}
}

/// `ir::insn_tree::DetachedCopy` payload copy (PORTING.md resolved question 11f/17f): the only
/// subclass field is the immutable `int target`, which holds no IDs.
impl crate::ir::insn_tree::DetachedCopy for JsrNode {
	fn detached_copy(&self, _m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		JsrNode { target: self.target }
	}
}
