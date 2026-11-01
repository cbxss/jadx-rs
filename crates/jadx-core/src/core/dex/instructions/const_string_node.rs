// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/ConstStringNode.java

//! Java `public final class ConstStringNode extends InsnNode`.
//!
//! PORTING.md resolved questions 2 and 5: `ConstStringNode` is the `InsnNodeKind::ConstStringNode`
//! kind of the body-scope `InsnNode` arena object (`InsnId`). This struct holds only the subclass
//! field; the inherited `InsnNode` / `LineAttrNode` / `AttrNode` state stays in `InsnNode`.
//! The base `InsnNode` methods overridden here (`isSame`, `copy`, `toString`) are matched on the
//! kind by the base file and delegate to the associated functions below. `super.xxx(..)` calls
//! inline the base `InsnNode` body so they do not re-dispatch to these overrides.

use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::utils::string_utils;
use crate::ir::context::Ctx;
use crate::ir::InsnId;
use crate::java::{JStr, JStrBuilder};

/// Subclass fields of the `InsnNodeKind::ConstStringNode` arena object.
pub struct ConstStringNode {
	/// Java `private final String str;`
	str: JStr,
}

impl ConstStringNode {
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a ConstStringNode {
		match &cx.body().insns[this].kind {
			InsnNodeKind::ConstStringNode(c) => c,
			_ => panic!("ClassCastException: InsnNode cannot be cast to ConstStringNode"),
		}
	}

	/// Java `public ConstStringNode(String str)`: `super(InsnType.CONST_STR, 0)` then `this.str = str`.
	pub fn new(cx: &mut Ctx<'_>, str: JStr) -> InsnId {
		let node = InsnNode::new_kind(InsnNodeKind::ConstStringNode(ConstStringNode { str }), InsnType::CONST_STR, 0);
		cx.body_mut().insns.alloc(node)
	}

	/// Java `public String getString()`.
	pub fn get_string(cx: &Ctx<'_>, this: InsnId) -> JStr {
		Self::data(cx, this).str.clone()
	}

	/// Java `@Override public InsnNode copy()`: `copyCommonParams(new ConstStringNode(str))`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let str = Self::data(cx, this).str.clone();
		let copy = Self::new(cx, str);
		InsnNode::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public boolean isSame(InsnNode obj)`.
	pub fn is_same(cx: &Ctx<'_>, this: InsnId, obj: InsnId) -> bool {
		if this == obj {
			return true;
		}
		if !matches!(&cx.body().insns[obj].kind, InsnNodeKind::ConstStringNode(_)) || !InsnNode::is_same_base(cx, this, obj) {
			return false;
		}
		// Java `str.equals(other.str)`: `str` is never null (final, constructor-set).
		Self::data(cx, this).str == Self::data(cx, obj).str
	}

	/// Java `@Override public String toString()`:
	/// `baseString() + StringUtils.getInstance().unescapeString(str) + attributesString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&InsnNode::base_string(cx, this));
		let unescaped = string_utils::get_instance().unescape_string(&Self::data(cx, this).str);
		sb.append(&unescaped);
		sb.append(&InsnNode::attributes_string(cx, this));
		sb.build()
	}
}

/// `ir::insn_tree::DetachedCopy` payload copy (PORTING.md resolved question 11f/17f): the only
/// subclass field is the immutable `str`, which holds no IDs.
impl crate::ir::insn_tree::DetachedCopy for ConstStringNode {
	fn detached_copy(&self, _m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		ConstStringNode { str: self.str.clone() }
	}
}
