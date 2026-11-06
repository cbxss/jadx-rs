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
use crate::ir::{InsnId, MethodId};
use crate::java::{JStr, JStrBuilder};

/// Subclass fields of the `InsnNodeKind::ConstStringNode` arena object.
pub struct ConstStringNode {
	/// Java `private final String str;`
	/// OWNERSHIP.tsv override `Option<JStr>`: a real null is possible
	/// (`(String) CONSTANT_VALUE.getValue()` at ProcessKotlinInternals.java:166).
	str: Option<JStr>,
}

impl ConstStringNode {
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a ConstStringNode {
		match &cx.body().insns[this].kind {
			InsnNodeKind::ConstStringNode(c) => c,
			_ => panic!("ClassCastException: InsnNode cannot be cast to ConstStringNode"),
		}
	}

	/// `data` for an insn of the body of `mth` (cross-body `isSame`).
	fn data_of<'a>(cx: &'a Ctx<'_>, mth: MethodId, this: InsnId) -> &'a ConstStringNode {
		match &cx.body_of(mth).insns[this].kind {
			InsnNodeKind::ConstStringNode(c) => c,
			_ => panic!("ClassCastException: InsnNode cannot be cast to ConstStringNode"),
		}
	}

	/// Java `public ConstStringNode(String str)`: `super(InsnType.CONST_STR, 0)` then `this.str = str`.
	pub fn new(cx: &mut Ctx<'_>, str: Option<JStr>) -> InsnId {
		let node = InsnNode::new_kind(InsnNodeKind::ConstStringNode(Box::new(ConstStringNode { str })), InsnType::CONST_STR, 0);
		cx.body_mut().insns.alloc(node)
	}

	/// Java `public String getString()`.
	pub fn get_string(cx: &Ctx<'_>, this: InsnId) -> Option<JStr> {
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
		// JAVA: return str.equals(other.str);
		// Java dereferences `str` here, so a null `str` throws NPE; a null `other.str` gives false.
		let this_str = Self::data(cx, this).str.as_ref().expect("NPE: ConstStringNode.str is null in isSame");
		Self::data(cx, obj).str.as_ref() == Some(this_str)
	}

	/// Java `isSame(InsnNode obj)` with `this` in the body of `this_mth` and `obj` in the body of
	/// `other_mth` (see `InsnNode::is_same_cross_body`); each side is read from its own body.
	pub fn is_same_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, obj: InsnId) -> bool {
		if this_mth == other_mth && this == obj {
			return true;
		}
		if !matches!(&cx.body_of(other_mth).insns[obj].kind, InsnNodeKind::ConstStringNode(_))
			|| !InsnNode::is_same_base_cross_body(cx, this_mth, this, other_mth, obj)
		{
			return false;
		}
		// JAVA: return str.equals(other.str);
		let this_str = Self::data_of(cx, this_mth, this).str.as_ref().expect("NPE: ConstStringNode.str is null in isSame");
		Self::data_of(cx, other_mth, obj).str.as_ref() == Some(this_str)
	}

	/// Java `@Override public String toString()`:
	/// `baseString() + StringUtils.getInstance().unescapeString(str) + attributesString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&InsnNode::base_string(cx, this));
		// Java `unescapeString(null)` calls `str.length()` and throws NPE.
		let str = Self::data(cx, this).str.as_ref().expect("NPE: StringUtils.unescapeString(null)");
		let unescaped = string_utils::get_instance().unescape_string(str);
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
