// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/InsnContainer.java

//! Java `public final class InsnContainer extends AttrNode implements IBlock`.
//!
//! Body-scope arena object addressed by `InsnContainerId` (TYPES.tsv). `IBlock` is the ref-enum
//! `BlockRef` and `IContainer` is the enum `Container` (both in their own files); this file holds
//! the `InsnContainer` members, including the `IBlock` member `getInstructions()` and the
//! `IContainer` member `baseString()` that Java overrides here.

use crate::core::dex::attributes::attr_node::{forward_attribute_node, AttrNode};
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{InsnContainerId, InsnId};
use crate::java::{JList, JStr};

/// Java `public final class InsnContainer extends AttrNode implements IBlock`.
pub struct InsnContainer {
	/// Java `extends AttrNode` (embedded base; `IAttributeNode` is forwarded through it).
	pub(crate) attr_node: AttrNode,
	/// Java `private final List<InsnNode> insns;` (OWNERSHIP.tsv: `Vec<InsnId>`). Every caller
	/// passes a fresh `ArrayList`, so this is `JList` like `BlockNode.instructions`, which keeps
	/// `BlockRef::get_instructions_mut` to one list type.
	insns: JList<InsnId>,
}

impl InsnContainer {
	/// Java `public InsnContainer(InsnNode insn)`: `new ArrayList<>(1)` holding `insn`.
	pub fn new_insn_node(cx: &mut Ctx<'_>, insn: InsnId) -> InsnContainerId {
		let mut list = Vec::with_capacity(1);
		list.push(insn);
		Self::new(cx, list)
	}

	/// Java `public InsnContainer(List<InsnNode> insns)`: Java stores the caller's list by
	/// reference. Every caller passes a fresh list it does not use again, so ownership is taken.
	pub fn new_list(cx: &mut Ctx<'_>, insns: Vec<InsnId>) -> InsnContainerId {
		Self::new(cx, insns)
	}

	/// Java implicit `super()` (AttrNode field initializers) followed by the field assignment.
	fn new(cx: &mut Ctx<'_>, insns: Vec<InsnId>) -> InsnContainerId {
		cx.body_mut().rare_mut().insn_containers.alloc(InsnContainer {
			attr_node: AttrNode::new(),
			insns: JList::from(insns),
		})
	}

	/// Java `@Override public List<InsnNode> getInstructions()`: returns the live list.
	pub fn get_instructions<'a>(cx: &'a Ctx<'_>, this: InsnContainerId) -> &'a [InsnId] {
		&cx.body().rare().insn_containers[this].insns
	}

	/// `_mut` twin of `getInstructions()`: `IBlock` callers mutate the returned list in Java
	/// (`getInstructions().add(..)`, `.clear()`, `.addAll(..)`).
	pub fn get_instructions_mut<'a>(cx: &'a mut Ctx<'_>, this: InsnContainerId) -> &'a mut JList<InsnId> {
		&mut cx.body_mut().rare_mut().insn_containers[this].insns
	}

	/// Java `@Override public String baseString()` (`IContainer.baseString`).
	pub fn base_string(_cx: &Ctx<'_>, _this: InsnContainerId) -> JStr {
		JStr::from("IC")
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(_cx: &Ctx<'_>, _this: InsnContainerId) -> JStr {
		JStr::from("InsnContainer")
	}
}

/// Java `Object.toString()` on an InsnContainer held generically (`"" + obj`).
impl JavaToString for InsnContainerId {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		InsnContainer::to_jstring(cx, *self)
	}
}

// InsnContainer extends AttrNode, so it inherits AttrNode's IAttributeNode implementation.
forward_attribute_node!(InsnContainer, attr_node);

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for InsnContainer {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.attr_node.trace(m);
		self.insns.trace(m);
	}
}
