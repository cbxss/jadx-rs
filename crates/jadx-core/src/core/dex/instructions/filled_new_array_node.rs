// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/FilledNewArrayNode.java

//! Java `public class FilledNewArrayNode extends InsnNode`.
//!
//! PORTING.md resolved questions 2 and 5: `FilledNewArrayNode` is the
//! `InsnNodeKind::FilledNewArrayNode(FilledNewArrayNode)` kind of the body-scope `InsnNode` arena
//! object (`InsnId`). This struct holds only the subclass field `elemType`; the inherited
//! `InsnNode` / `LineAttrNode` / `AttrNode` state stays in `InsnNode`. The base `InsnNode` methods
//! overridden here (`copy`, `isSame`, `toString`) match on the kind in the base file and delegate
//! to the associated functions below. `super.isSame(obj)` and `super.toString()` inline the base
//! `InsnNode` bodies so they do not re-dispatch to these overrides.
//!
//! `elemType` is `final` and annotated `@NotNull`, but `ReplaceNewArray` passes
//! `arrType.getArrayElement()`, which is null for a malformed `new-array` whose type is not an
//! array (OWNERSHIP.tsv override): `Option<ArgType>`, dereferenced only where Java does
//! (`getArrayType`). `ArgType` is an `Arc` handle, so Java `==` on it is `ArgType::same`.

use crate::core::dex::instructions::args::arg_type::{array_arg_type, ArgType};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::ir::context::Ctx;
use crate::ir::{InsnId, MethodId};
use crate::java::{JStr, JStrBuilder};

/// Subclass fields of the `InsnNodeKind::FilledNewArrayNode` arena object.
pub struct FilledNewArrayNode {
	/// Java `private final ArgType elemType;` (nullable, see the module doc)
	elem_type: Option<ArgType>,
}

impl FilledNewArrayNode {
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a FilledNewArrayNode {
		match &cx.body().insns[this].kind {
			InsnNodeKind::FilledNewArrayNode(f) => f,
			_ => panic!("ClassCastException: InsnNode cannot be cast to FilledNewArrayNode"),
		}
	}

	/// `data` for an insn of the body of `mth` (cross-body `isSame`).
	fn data_of<'a>(cx: &'a Ctx<'_>, mth: MethodId, this: InsnId) -> &'a FilledNewArrayNode {
		match &cx.body_of(mth).insns[this].kind {
			InsnNodeKind::FilledNewArrayNode(f) => f,
			_ => panic!("ClassCastException: InsnNode cannot be cast to FilledNewArrayNode"),
		}
	}

	/// Java `public FilledNewArrayNode(@NotNull ArgType elemType, int size)`:
	/// `super(InsnType.FILLED_NEW_ARRAY, size)` then `this.elemType = elemType`.
	pub fn new(cx: &mut Ctx<'_>, elem_type: Option<ArgType>, size: i32) -> InsnId {
		let node = InsnNode::new_kind(
			InsnNodeKind::FilledNewArrayNode(FilledNewArrayNode { elem_type }),
			InsnType::FILLED_NEW_ARRAY,
			size,
		);
		cx.body_mut().insns.alloc(node)
	}

	/// Java `public ArgType getElemType()`: returns the same (shared) handle, or null.
	pub fn get_elem_type(cx: &Ctx<'_>, this: InsnId) -> Option<ArgType> {
		Self::data(cx, this).elem_type.clone()
	}

	/// Java `public ArgType getArrayType()`: `ArgType.array(elemType)`.
	pub fn get_array_type(cx: &Ctx<'_>, this: InsnId) -> ArgType {
		// JAVA: `new ArrayArg(null)` throws in its constructor (`this.hash = arrayElement.hashCode()`)
		array_arg_type(Self::data(cx, this).elem_type.as_ref().expect(
			"NullPointerException: Cannot invoke \"jadx.core.dex.instructions.args.ArgType.hashCode()\" because \"arrayElement\" is null",
		))
	}

	/// Java `@Override public boolean isSame(InsnNode obj)`.
	pub fn is_same(cx: &Ctx<'_>, this: InsnId, obj: InsnId) -> bool {
		if this == obj {
			return true;
		}
		if !matches!(&cx.body().insns[obj].kind, InsnNodeKind::FilledNewArrayNode(_))
			|| !InsnNode::is_same_base(cx, this, obj)
		{
			return false;
		}
		let other = Self::data(cx, obj);
		// Java `elemType == other.elemType` on an ArgType: reference identity (null == null).
		same_nullable(&Self::data(cx, this).elem_type, &other.elem_type)
	}

	/// Java `isSame(InsnNode obj)` with `this` in the body of `this_mth` and `obj` in the body of
	/// `other_mth` (see `InsnNode::is_same_cross_body`); each side is read from its own body.
	pub fn is_same_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, obj: InsnId) -> bool {
		if this_mth == other_mth && this == obj {
			return true;
		}
		if !matches!(&cx.body_of(other_mth).insns[obj].kind, InsnNodeKind::FilledNewArrayNode(_))
			|| !InsnNode::is_same_base_cross_body(cx, this_mth, this, other_mth, obj)
		{
			return false;
		}
		let other = Self::data_of(cx, other_mth, obj);
		// Java `elemType == other.elemType` on an ArgType: reference identity (null == null).
		same_nullable(&Self::data_of(cx, this_mth, this).elem_type, &other.elem_type)
	}

	/// Java `@Override public InsnNode copy()`:
	/// `copyCommonParams(new FilledNewArrayNode(elemType, getArgsCount()))`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let elem_type = Self::get_elem_type(cx, this);
		let args_count = InsnNode::get_args_count(cx, this);
		let copy = Self::new(cx, elem_type, args_count);
		InsnNode::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public String toString()`:
	/// `super.toString() + " elemType: " + elemType`, where `super.toString()` is
	/// `InsnNode.toString()` = `baseString() + attributesString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&InsnNode::base_string(cx, this));
		sb.append(&InsnNode::attributes_string(cx, this));
		sb.append_str(" elemType: ");
		match &Self::data(cx, this).elem_type {
			Some(t) => {
				sb.append(&t.to_jstring());
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.build()
	}
}

/// Java `==` on two nullable `ArgType` references.
fn same_nullable(a: &Option<ArgType>, b: &Option<ArgType>) -> bool {
	match (a, b) {
		(Some(a), Some(b)) => a.same(b),
		(None, None) => true,
		_ => false,
	}
}

/// `FilledNewArrayNode` holds no arena IDs (only an `ArgType`), so a detached copy is a plain clone.
impl crate::ir::insn_tree::DetachedCopy for FilledNewArrayNode {
	fn detached_copy(&self, _m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		FilledNewArrayNode { elem_type: self.elem_type.clone() }
	}
}
