// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/FillArrayInsn.java

//! Java `public final class FillArrayInsn extends InsnNode`.
//!
//! PORTING.md resolved questions 2 and 5: `FillArrayInsn` is the `InsnNodeKind::FillArrayInsn`
//! kind of the body-scope `InsnNode` arena object (`InsnId`). This struct holds only the subclass
//! fields; the inherited `InsnNode` / `LineAttrNode` / `AttrNode` state stays in `InsnNode`.
//! The base `InsnNode` methods overridden here (`isSame`, `copy`, `toString`) match on the kind
//! and delegate to the associated functions below. `super.xxx(..)` calls inline the base
//! `InsnNode` body so they do not re-dispatch to these overrides.

use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::fill_array_data::FillArrayData;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId, MethodId};
use crate::java::{JList, JStr, JStrBuilder};

/// Subclass fields of the `InsnNodeKind::FillArrayInsn` arena object.
pub struct FillArrayInsn {
	/// Java `private final int target;`
	target: i32,
	/// Java `private FillArrayData arrayData;` default null (not set in every constructor).
	/// Set by `setArrayData` from `ProcessInstructionsVisitor`; `copy()` leaves it unset.
	array_data: Option<InsnId>,
}

impl FillArrayInsn {
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a FillArrayInsn {
		match &cx.body().insns[this].kind {
			InsnNodeKind::FillArrayInsn(f) => f,
			_ => panic!("ClassCastException: InsnNode cannot be cast to FillArrayInsn"),
		}
	}

	/// `data` for an insn of the body of `mth` (cross-body `isSame`).
	fn data_of<'a>(cx: &'a Ctx<'_>, mth: MethodId, this: InsnId) -> &'a FillArrayInsn {
		match &cx.body_of(mth).insns[this].kind {
			InsnNodeKind::FillArrayInsn(f) => f,
			_ => panic!("ClassCastException: InsnNode cannot be cast to FillArrayInsn"),
		}
	}

	fn data_mut<'a>(cx: &'a mut Ctx<'_>, this: InsnId) -> &'a mut FillArrayInsn {
		match &mut cx.body_mut().insns[this].kind {
			InsnNodeKind::FillArrayInsn(f) => f,
			_ => panic!("ClassCastException: InsnNode cannot be cast to FillArrayInsn"),
		}
	}

	/// Java `arrayData` read where the Java call dereferences it (NPE when null).
	fn array_data_id(cx: &Ctx<'_>, this: InsnId) -> InsnId {
		Self::data(cx, this).array_data.expect("NPE: FillArrayInsn.arrayData is null")
	}

	/// Java `public FillArrayInsn(InsnArg arg, int target)`:
	/// `super(InsnType.FILL_ARRAY, 1)`, `this.target = target`, `addArg(arg)`.
	pub fn new(cx: &mut Ctx<'_>, arg: ArgId, target: i32) -> InsnId {
		let node = InsnNode::new_kind(
			InsnNodeKind::FillArrayInsn(FillArrayInsn { target, array_data: None }),
			InsnType::FILL_ARRAY,
			1,
		);
		let this = cx.body_mut().insns.alloc(node);
		InsnNode::add_arg(cx, this, arg);
		this
	}

	/// Java `public int getTarget()`.
	pub fn get_target(cx: &Ctx<'_>, this: InsnId) -> i32 {
		Self::data(cx, this).target
	}

	/// Java `public void setArrayData(FillArrayData arrayData)`.
	pub fn set_array_data(cx: &mut Ctx<'_>, this: InsnId, array_data: InsnId) {
		Self::data_mut(cx, this).array_data = Some(array_data);
	}

	/// Java `@Override public boolean isSame(InsnNode obj)`.
	pub fn is_same(cx: &Ctx<'_>, this: InsnId, obj: InsnId) -> bool {
		if this == obj {
			return true;
		}
		if !matches!(cx.body().insns[obj].kind, InsnNodeKind::FillArrayInsn(_)) || !InsnNode::is_same_base(cx, this, obj) {
			return false;
		}
		// Java `Objects.equals(arrayData, other.arrayData)`: `InsnNode.equals` is `Object` identity.
		Self::data(cx, this).array_data == Self::data(cx, obj).array_data
	}

	/// Java `isSame(InsnNode obj)` with `this` in the body of `this_mth` and `obj` in the body of
	/// `other_mth` (see `InsnNode::is_same_cross_body`); each side is read from its own body.
	pub fn is_same_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, obj: InsnId) -> bool {
		if this_mth == other_mth && this == obj {
			return true;
		}
		if !matches!(&cx.body_of(other_mth).insns[obj].kind, InsnNodeKind::FillArrayInsn(_))
			|| !InsnNode::is_same_base_cross_body(cx, this_mth, this, other_mth, obj)
		{
			return false;
		}
		// Java `Objects.equals(arrayData, other.arrayData)`: `InsnNode.equals` is `Object` identity,
		// so two non-null insns are equal only when they are the same insn of the same body.
		match (Self::data_of(cx, this_mth, this).array_data, Self::data_of(cx, other_mth, obj).array_data) {
			(None, None) => true,
			(Some(a), Some(b)) => this_mth == other_mth && a == b,
			_ => false,
		}
	}

	/// Java `@Override public InsnNode copy()`:
	/// `copyCommonParams(new FillArrayInsn(getArg(0), target))`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let arg = InsnNode::get_arg(cx, this, 0);
		let target = Self::data(cx, this).target;
		let copy = Self::new(cx, arg, target);
		InsnNode::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public String toString()`:
	/// `super.toString() + ", data: " + arrayData`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&InsnNode::base_string(cx, this));
		sb.append(&InsnNode::attributes_string(cx, this));
		sb.append_str(", data: ");
		// Java string concatenation of a null reference is "null".
		match Self::data(cx, this).array_data {
			Some(array_data) => {
				sb.append(&InsnNode::to_jstring(cx, array_data));
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.build()
	}

	/// Java `public int getSize()`: `arrayData.getSize()`.
	pub fn get_size(cx: &Ctx<'_>, this: InsnId) -> i32 {
		FillArrayData::get_size(cx, Self::array_data_id(cx, this))
	}

	/// Java `public ArgType getElementType()`: `arrayData.getElementType()`.
	pub fn get_element_type(cx: &Ctx<'_>, this: InsnId) -> ArgType {
		FillArrayData::get_element_type(cx, Self::array_data_id(cx, this))
	}

	/// Java `public List<LiteralArg> getLiteralArgs(ArgType elType)`:
	/// `arrayData.getLiteralArgs(elType)`.
	pub fn get_literal_args(cx: &mut Ctx<'_>, this: InsnId, el_type: &ArgType) -> JList<ArgId> {
		let array_data = Self::array_data_id(cx, this);
		FillArrayData::get_literal_args(cx, array_data, el_type.clone())
	}

	/// Java `public String dataToString()`: `Objects.toString(arrayData)`.
	pub fn data_to_string(cx: &Ctx<'_>, this: InsnId) -> JStr {
		match Self::data(cx, this).array_data {
			Some(array_data) => InsnNode::to_jstring(cx, array_data),
			None => {
				let mut sb = JStrBuilder::new();
				sb.append_str("null");
				sb.build()
			}
		}
	}
}

/// `arrayData` references a separate `FillArrayData` insn of the body (not owned by this insn),
/// so it is kept as-is and reported as a body reference.
impl crate::ir::insn_tree::DetachedCopy for FillArrayInsn {
	fn detached_copy(&self, m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		if self.array_data.is_some() {
			m.body_ref("FillArrayInsn.arrayData");
		}
		FillArrayInsn { target: self.target, array_data: self.array_data }
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for FillArrayInsn {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.array_data.trace(m);
	}
}
