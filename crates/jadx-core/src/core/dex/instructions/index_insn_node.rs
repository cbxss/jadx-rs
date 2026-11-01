// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/IndexInsnNode.java

//! Java `public class IndexInsnNode extends InsnNode`.
//!
//! PORTING.md resolved questions 2 and 5: `IndexInsnNode` is the `InsnNodeKind::IndexInsnNode`
//! kind of the body-scope `InsnNode` arena object (`InsnId`). This struct holds only the subclass
//! field; the inherited `InsnNode` / `LineAttrNode` / `AttrNode` state stays in `InsnNode`.
//! The base `InsnNode` methods overridden here (`copy`, `isSame`, `toString`) are matched on the
//! kind by the base file and delegate to the associated functions below. `super.xxx(..)` calls
//! inline the base `InsnNode` body so they do not re-dispatch to these overrides.
//!
//! `Object index` (OWNERSHIP.tsv `IndexInsnNode.index`): the stored objects are an `ArgType`
//! (CAST / CHECK_CAST / INSTANCE_OF / NEW_INSTANCE) or a `FieldInfo` (IGET / IPUT / SGET / SPUT),
//! so it is the `InsnIndex` enum. `index` is never null (no constructor call passes null).

use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::utils::insn_utils;
use crate::core::utils::utils;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{FieldInfoId, InsnId, MethodId};
use crate::java::{JStr, JStrBuilder};

/// Java `Object index` stored by `IndexInsnNode`: the value types the decoder and visitors store.
#[derive(Clone)]
pub enum InsnIndex {
	/// `ArgType` (cast / instance-of / new-instance type).
	Type(ArgType),
	/// `FieldInfo` (field access instructions), interned in the root arenas.
	Field(FieldInfoId),
}

impl InsnIndex {
	/// Java `Objects.equals(a, b)` on the stored objects: `ArgType.equals` / `FieldInfo.equals`,
	/// and always false for objects of different classes.
	pub fn java_equals(cx: &Ctx<'_>, this: &InsnIndex, o: &InsnIndex) -> bool {
		match (this, o) {
			(InsnIndex::Type(a), InsnIndex::Type(b)) => a == b,
			(InsnIndex::Field(a), InsnIndex::Field(b)) => FieldInfo::java_equals(&*cx.root, *a, *b),
			_ => false,
		}
	}

	/// Java `index.toString()` of the stored object.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		match self {
			InsnIndex::Type(t) => t.to_jstring(),
			InsnIndex::Field(f) => FieldInfo::to_jstring(&*cx.root, *f),
		}
	}
}

impl JavaToString for InsnIndex {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

/// Subclass fields of the `InsnNodeKind::IndexInsnNode` arena object.
pub struct IndexInsnNode {
	/// Java `private Object index;`
	index: InsnIndex,
}

impl IndexInsnNode {
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a IndexInsnNode {
		match &cx.body().insns[this].kind {
			InsnNodeKind::IndexInsnNode(i) => i,
			_ => panic!("ClassCastException: InsnNode cannot be cast to IndexInsnNode"),
		}
	}

	/// `data` for an insn of the body of `mth` (cross-body `isSame`).
	fn data_of<'a>(cx: &'a Ctx<'_>, mth: MethodId, this: InsnId) -> &'a IndexInsnNode {
		match &cx.body_of(mth).insns[this].kind {
			InsnNodeKind::IndexInsnNode(i) => i,
			_ => panic!("ClassCastException: InsnNode cannot be cast to IndexInsnNode"),
		}
	}

	fn data_mut<'a>(cx: &'a mut Ctx<'_>, this: InsnId) -> &'a mut IndexInsnNode {
		match &mut cx.body_mut().insns[this].kind {
			InsnNodeKind::IndexInsnNode(i) => i,
			_ => panic!("ClassCastException: InsnNode cannot be cast to IndexInsnNode"),
		}
	}

	/// Java `public IndexInsnNode(InsnType type, Object index, int argCount)`:
	/// `super(type, argCount)` then `this.index = index`.
	pub fn new(cx: &mut Ctx<'_>, insn_type: InsnType, index: InsnIndex, arg_count: i32) -> InsnId {
		let node = InsnNode::new_kind(InsnNodeKind::IndexInsnNode(IndexInsnNode { index }), insn_type, arg_count);
		cx.body_mut().insns.alloc(node)
	}

	/// Java `public Object getIndex()`.
	pub fn get_index<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a InsnIndex {
		&Self::data(cx, this).index
	}

	/// Java `public void updateIndex(Object index)`.
	pub fn update_index(cx: &mut Ctx<'_>, this: InsnId, index: InsnIndex) {
		Self::data_mut(cx, this).index = index;
	}

	/// Java `public ArgType getIndexAsType()`: `(ArgType) index`.
	pub fn get_index_as_type(cx: &Ctx<'_>, this: InsnId) -> ArgType {
		match Self::get_index(cx, this) {
			InsnIndex::Type(t) => t.clone(),
			InsnIndex::Field(_) => panic!("ClassCastException: index cannot be cast to ArgType"),
		}
	}

	/// Java `@Override public IndexInsnNode copy()`:
	/// `copyCommonParams(new IndexInsnNode(insnType, index, getArgsCount()))`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let insn_type = InsnNode::get_type(cx, this);
		let index = Self::get_index(cx, this).clone();
		let args_count = InsnNode::get_args_count(cx, this);
		let copy = Self::new(cx, insn_type, index, args_count);
		InsnNode::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public boolean isSame(InsnNode obj)`.
	pub fn is_same(cx: &Ctx<'_>, this: InsnId, obj: InsnId) -> bool {
		if this == obj {
			return true;
		}
		if !matches!(&cx.body().insns[obj].kind, InsnNodeKind::IndexInsnNode(_)) || !InsnNode::is_same_base(cx, this, obj) {
			return false;
		}
		let other = Self::data(cx, obj);
		// Java `Objects.equals(index, other.index)`
		InsnIndex::java_equals(cx, &Self::data(cx, this).index, &other.index)
	}

	/// Java `isSame(InsnNode obj)` with `this` in the body of `this_mth` and `obj` in the body of
	/// `other_mth` (see `InsnNode::is_same_cross_body`); each side is read from its own body.
	pub fn is_same_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, obj: InsnId) -> bool {
		if this_mth == other_mth && this == obj {
			return true;
		}
		if !matches!(&cx.body_of(other_mth).insns[obj].kind, InsnNodeKind::IndexInsnNode(_))
			|| !InsnNode::is_same_base_cross_body(cx, this_mth, this, other_mth, obj)
		{
			return false;
		}
		let other = Self::data_of(cx, other_mth, obj);
		// Java `Objects.equals(index, other.index)`: the index values are root-scope (`ArgType`,
		// interned `FieldInfoId`), so they compare the same from either body.
		InsnIndex::java_equals(cx, &Self::data_of(cx, this_mth, this).index, &other.index)
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let insn_type = InsnNode::get_type(cx, this);
		match insn_type {
			InsnType::CAST | InsnType::CHECK_CAST => {
				let mut sb = JStrBuilder::new();
				sb.append(&insn_utils::format_offset(InsnNode::get_offset(cx, this)));
				sb.append_str(": ");
				sb.append(&insn_type.to_jstring());
				sb.append_char(b' ' as u16);
				if let Some(result) = InsnNode::get_result(cx, this) {
					sb.append(&InsnArg::to_jstring(cx, result));
					sb.append_str(" = ");
				}
				sb.append_char(b'(' as u16);
				sb.append(&insn_utils::index_to_string(cx, Self::get_index(cx, this)));
				sb.append_str(") ");
				sb.append(&utils::list_to_string_iterable(cx, InsnNode::get_arguments(cx, this)));
				sb.build()
			}
			_ => {
				// Java `super.toString()`: `baseString() + attributesString()`, inlined.
				let mut sb = JStrBuilder::new();
				sb.append(&InsnNode::base_string(cx, this));
				sb.append(&InsnNode::attributes_string(cx, this));
				sb.append_char(b' ' as u16);
				sb.append(&insn_utils::index_to_string(cx, Self::get_index(cx, this)));
				sb.build()
			}
		}
	}
}

/// `IndexInsnNode` holds no body-scoped arena IDs (`InsnIndex` is an `ArgType` or a root-scoped
/// `FieldInfoId`), so a detached copy is a plain clone.
impl crate::ir::insn_tree::DetachedCopy for IndexInsnNode {
	fn detached_copy(&self, _m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		IndexInsnNode { index: self.index.clone() }
	}
}
