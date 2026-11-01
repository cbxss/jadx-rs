// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/NewArrayNode.java

//! Java `public class NewArrayNode extends InsnNode`.
//!
//! PORTING.md resolved questions 2 and 5: `NewArrayNode` is the `InsnNodeKind::NewArrayNode`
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

/// Subclass fields of the `InsnNodeKind::NewArrayNode` arena object.
pub struct NewArrayNode {
	/// Java `private final ArgType arrType;`
	arr_type: ArgType,
}

impl NewArrayNode {
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a NewArrayNode {
		match &cx.body().insns[this].kind {
			InsnNodeKind::NewArrayNode(n) => n,
			_ => panic!("ClassCastException: InsnNode cannot be cast to NewArrayNode"),
		}
	}

	/// `data` for an insn of the body of `mth` (cross-body `isSame`).
	fn data_of<'a>(cx: &'a Ctx<'_>, mth: MethodId, this: InsnId) -> &'a NewArrayNode {
		match &cx.body_of(mth).insns[this].kind {
			InsnNodeKind::NewArrayNode(n) => n,
			_ => panic!("ClassCastException: InsnNode cannot be cast to NewArrayNode"),
		}
	}

	/// Java `public NewArrayNode(ArgType arrType, int argsCount)`:
	/// `super(InsnType.NEW_ARRAY, argsCount)` then `this.arrType = arrType`.
	pub fn new(cx: &mut Ctx<'_>, arr_type: ArgType, args_count: i32) -> InsnId {
		let node = InsnNode::new_kind(InsnNodeKind::NewArrayNode(NewArrayNode { arr_type }), InsnType::NEW_ARRAY, args_count);
		cx.body_mut().insns.alloc(node)
	}

	/// Java `public ArgType getArrayType()`.
	pub fn get_array_type(cx: &Ctx<'_>, this: InsnId) -> ArgType {
		Self::data(cx, this).arr_type.clone()
	}

	/// Java `public int getDimension()`: `arrType.getArrayDimension()`.
	pub fn get_dimension(cx: &Ctx<'_>, this: InsnId) -> i32 {
		Self::data(cx, this).arr_type.get_array_dimension()
	}

	/// Java `@Override public boolean isSame(InsnNode obj)`.
	pub fn is_same(cx: &Ctx<'_>, this: InsnId, obj: InsnId) -> bool {
		if this == obj {
			return true;
		}
		if !matches!(&cx.body().insns[obj].kind, InsnNodeKind::NewArrayNode(_)) || !InsnNode::is_same_base(cx, this, obj) {
			return false;
		}
		// Java `arrType == other.arrType`: reference identity of the `ArgType` object.
		Self::data(cx, this).arr_type.same(&Self::data(cx, obj).arr_type)
	}

	/// Java `isSame(InsnNode obj)` with `this` in the body of `this_mth` and `obj` in the body of
	/// `other_mth` (see `InsnNode::is_same_cross_body`); each side is read from its own body.
	pub fn is_same_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, obj: InsnId) -> bool {
		if this_mth == other_mth && this == obj {
			return true;
		}
		if !matches!(&cx.body_of(other_mth).insns[obj].kind, InsnNodeKind::NewArrayNode(_))
			|| !InsnNode::is_same_base_cross_body(cx, this_mth, this, other_mth, obj)
		{
			return false;
		}
		// Java `arrType == other.arrType`: reference identity of the `ArgType` object.
		Self::data_of(cx, this_mth, this).arr_type.same(&Self::data_of(cx, other_mth, obj).arr_type)
	}

	/// Java `@Override public InsnNode copy()`:
	/// `copyCommonParams(new NewArrayNode(arrType, getArgsCount()))`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let arr_type = Self::data(cx, this).arr_type.clone();
		let args_count = InsnNode::get_args_count(cx, this);
		let copy = Self::new(cx, arr_type, args_count);
		InsnNode::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public String toString()`:
	/// `super.toString() + " type: " + arrType`, where `super.toString()` is
	/// `baseString() + attributesString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&InsnNode::base_string(cx, this));
		sb.append(&InsnNode::attributes_string(cx, this));
		sb.append_str(" type: ");
		sb.append(&Self::data(cx, this).arr_type.to_jstring());
		sb.build()
	}
}

/// `ir::insn_tree::DetachedCopy` payload copy (PORTING.md resolved question 11f/17f): the only
/// subclass field is the immutable `arrType`, which holds no IDs.
impl crate::ir::insn_tree::DetachedCopy for NewArrayNode {
	fn detached_copy(&self, _m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		NewArrayNode { arr_type: self.arr_type.clone() }
	}
}
