// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/ConstClassNode.java

//! Java `public final class ConstClassNode extends InsnNode`.
//!
//! PORTING.md resolved questions 2 and 5: `ConstClassNode` is the `InsnNodeKind::ConstClassNode`
//! kind of the body-scope `InsnNode` arena object (`InsnId`). This struct holds only the subclass
//! field; the inherited `InsnNode` / `LineAttrNode` / `AttrNode` state stays in `InsnNode`.
//! The base `InsnNode` methods overridden here (`isSame`, `copy`, `toString`) are matched on the
//! kind by the base file and delegate to the associated functions below. `super.xxx(..)` calls
//! inline the base `InsnNode` body so they do not re-dispatch to these overrides.

use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::ir::context::Ctx;
use crate::ir::{InsnId, MethodId};
use crate::java::{JStr, JStrBuilder};

/// Subclass fields of the `InsnNodeKind::ConstClassNode` arena object.
pub struct ConstClassNode {
	/// Java `private final ArgType clsType;`
	cls_type: ArgType,
}

impl ConstClassNode {
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a ConstClassNode {
		match &cx.body().insns[this].kind {
			InsnNodeKind::ConstClassNode(c) => c,
			_ => panic!("ClassCastException: InsnNode cannot be cast to ConstClassNode"),
		}
	}

	/// `data` for an insn of the body of `mth` (cross-body `isSame`).
	fn data_of<'a>(cx: &'a Ctx<'_>, mth: MethodId, this: InsnId) -> &'a ConstClassNode {
		match &cx.body_of(mth).insns[this].kind {
			InsnNodeKind::ConstClassNode(c) => c,
			_ => panic!("ClassCastException: InsnNode cannot be cast to ConstClassNode"),
		}
	}

	/// Java `public ConstClassNode(ArgType clsType)`: `super(InsnType.CONST_CLASS, 0)` then `this.clsType = clsType`.
	pub fn new(cx: &mut Ctx<'_>, cls_type: ArgType) -> InsnId {
		let node = InsnNode::new_kind(InsnNodeKind::ConstClassNode(ConstClassNode { cls_type }), InsnType::CONST_CLASS, 0);
		cx.body_mut().insns.alloc(node)
	}

	/// Java `public ArgType getClsType()`.
	pub fn get_cls_type(cx: &Ctx<'_>, this: InsnId) -> ArgType {
		Self::data(cx, this).cls_type.clone()
	}

	/// Java `@Override public InsnNode copy()`: `copyCommonParams(new ConstClassNode(clsType))`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let cls_type = Self::data(cx, this).cls_type.clone();
		let copy = Self::new(cx, cls_type);
		InsnNode::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public boolean isSame(InsnNode obj)`.
	pub fn is_same(cx: &Ctx<'_>, this: InsnId, obj: InsnId) -> bool {
		if this == obj {
			return true;
		}
		if !matches!(&cx.body().insns[obj].kind, InsnNodeKind::ConstClassNode(_)) || !InsnNode::is_same_base(cx, this, obj) {
			return false;
		}
		// Java `clsType.equals(other.clsType)`: `clsType` is never null (final, constructor-set).
		Self::data(cx, this).cls_type == Self::data(cx, obj).cls_type
	}

	/// Java `isSame(InsnNode obj)` with `this` in the body of `this_mth` and `obj` in the body of
	/// `other_mth` (see `InsnNode::is_same_cross_body`); each side is read from its own body.
	pub fn is_same_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, obj: InsnId) -> bool {
		if this_mth == other_mth && this == obj {
			return true;
		}
		if !matches!(&cx.body_of(other_mth).insns[obj].kind, InsnNodeKind::ConstClassNode(_))
			|| !InsnNode::is_same_base_cross_body(cx, this_mth, this, other_mth, obj)
		{
			return false;
		}
		// Java `clsType.equals(other.clsType)`: `clsType` is never null (final, constructor-set).
		Self::data_of(cx, this_mth, this).cls_type == Self::data_of(cx, other_mth, obj).cls_type
	}

	/// Java `@Override public String toString()`:
	/// `super.toString() + ' ' + clsType + ".class"`, where `super.toString()` is
	/// `baseString() + attributesString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&InsnNode::base_string(cx, this));
		sb.append(&InsnNode::attributes_string(cx, this));
		sb.append_char(b' ' as u16);
		sb.append(&Self::data(cx, this).cls_type.to_jstring());
		sb.append_str(".class");
		sb.build()
	}
}

/// `ConstClassNode` holds no arena IDs (only an `ArgType`), so a detached copy is a plain clone.
impl crate::ir::insn_tree::DetachedCopy for ConstClassNode {
	fn detached_copy(&self, _m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		ConstClassNode { cls_type: self.cls_type.clone() }
	}
}
