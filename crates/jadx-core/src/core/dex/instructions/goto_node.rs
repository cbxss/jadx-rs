// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/GotoNode.java

//! Java `public class GotoNode extends TargetInsnNode`.
//!
//! PORTING.md resolved questions 2 and 5: `GotoNode` is the `InsnNodeKind::GotoNode(GotoNode)`
//! kind of the body-scope `InsnNode` arena object (`InsnId`). This struct holds only the subclass
//! field `target`; the inherited `TargetInsnNode` / `InsnNode` / `LineAttrNode` / `AttrNode` state
//! stays in `InsnNode`. The base `InsnNode` methods overridden here (`copy`, `toString`) match on
//! the kind by the base file and delegate to the associated functions below. `super.toString()`
//! inlines the base `InsnNode` body (`baseString() + attributesString()`) so it does not
//! re-dispatch to this override.
//!
//! `IfNode extends GotoNode` in Java. The protected constructor takes the subclass kind as a
//! closure that wraps the base data, so `IfNode` can build its own kind around the inherited
//! `target` field.

use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::utils::insn_utils;
use crate::ir::context::Ctx;
use crate::ir::InsnId;
use crate::java::{JStr, JStrBuilder};

/// Subclass fields of the `InsnNodeKind::GotoNode` arena object.
pub struct GotoNode {
	/// Java `protected final int target;`
	pub(crate) target: i32,
}

impl GotoNode {
	/// Reads the inherited `target` field of the `GotoNode` (`this.target`).
	/// Java `((GotoNode) insn).getTarget()` on a `GotoNode` kind reads the field directly.
	fn target_of(cx: &Ctx<'_>, this: InsnId) -> i32 {
		match &cx.body().insns[this].kind {
			InsnNodeKind::GotoNode(g) => g.target,
			// Java: IfNode extends GotoNode and inherits `target`. The IfNode kind has to carry the
			// GotoNode base data; decided by the IfNode.java port (guide_gaps).
			InsnNodeKind::IfNode(_) => {
				todo!("GotoNode.java:25: IfNode extends GotoNode; inherited target needs IfNode kind to embed GotoNode data")
			}
			_ => panic!("ClassCastException: InsnNode cannot be cast to GotoNode"),
		}
	}

	/// Java `protected GotoNode(InsnType type, int target, int argsCount)`: `super(type, argsCount)`
	/// then `this.target = target`. Returns the base `InsnNode` value; `make_kind` wraps the
	/// `GotoNode` base data in the kind of the constructing class (`GotoNode` itself, or a subclass
	/// such as `IfNode`).
	pub(crate) fn new_insn_type_int_int(
		make_kind: impl FnOnce(GotoNode) -> InsnNodeKind,
		insn_type: InsnType,
		target: i32,
		args_count: i32,
	) -> InsnNode {
		InsnNode::new_kind(make_kind(GotoNode { target }), insn_type, args_count)
	}

	/// Java `public GotoNode(int target)`: `this(InsnType.GOTO, target, 0)`.
	pub fn new_int(cx: &mut Ctx<'_>, target: i32) -> InsnId {
		let node = Self::new_insn_type_int_int(InsnNodeKind::GotoNode, InsnType::GOTO, target, 0);
		cx.body_mut().insns.alloc(node)
	}

	/// Java `public int getTarget()`.
	pub fn get_target(cx: &Ctx<'_>, this: InsnId) -> i32 {
		Self::target_of(cx, this)
	}

	/// Java `@Override public InsnNode copy()`: `copyCommonParams(new GotoNode(target))`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let target = Self::target_of(cx, this);
		let copy = Self::new_int(cx, target);
		InsnNode::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public String toString()`:
	/// `super.toString() + "-> " + InsnUtils.formatOffset(target)`, where `super.toString()` is
	/// `InsnNode.toString()` = `baseString() + attributesString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&InsnNode::base_string(cx, this));
		sb.append(&InsnNode::attributes_string(cx, this));
		sb.append_str("-> ");
		sb.append(&insn_utils::format_offset(Self::target_of(cx, this)));
		sb.build()
	}
}
