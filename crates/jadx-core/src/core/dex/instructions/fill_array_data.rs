// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/FillArrayData.java

//! Java `public final class FillArrayData extends InsnNode`.
//!
//! PORTING.md resolved questions 2 and 5: `FillArrayData` is the `InsnNodeKind::FillArrayData`
//! kind of the body-scope `InsnNode` arena object (`InsnId`). This struct holds only the subclass
//! fields; the inherited `InsnNode` / `LineAttrNode` / `AttrNode` state stays in `InsnNode`.
//! The base `InsnNode` methods overridden here (`isSame`, `copy`, `toString`) are matched on the
//! kind by the base file and delegate to the associated functions below. `super.xxx(..)` calls
//! inline the base `InsnNode` body so they do not re-dispatch to these overrides.

use std::sync::LazyLock;

use jadx_input_api::api::plugins::input::insns::custom::i_array_payload::{ArrayPayload, IArrayPayload};

use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg;
use crate::core::dex::instructions::args::primitive_type::PrimitiveType;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId, MethodId, Shared};
use crate::java::exceptions::{throw, ILLEGAL_ARGUMENT_EXCEPTION};
use crate::java::{JList, JStr, JStrBuilder, JavaThrowable};

/// Java `private static final ArgType ONE_BYTE_TYPE`.
static ONE_BYTE_TYPE: LazyLock<ArgType> =
	LazyLock::new(|| arg_type::unknown(&[PrimitiveType::BYTE, PrimitiveType::BOOLEAN]));
/// Java `private static final ArgType TWO_BYTES_TYPE`.
static TWO_BYTES_TYPE: LazyLock<ArgType> =
	LazyLock::new(|| arg_type::unknown(&[PrimitiveType::SHORT, PrimitiveType::CHAR]));
/// Java `private static final ArgType FOUR_BYTES_TYPE`.
static FOUR_BYTES_TYPE: LazyLock<ArgType> =
	LazyLock::new(|| arg_type::unknown(&[PrimitiveType::INT, PrimitiveType::FLOAT]));
/// Java `private static final ArgType EIGHT_BYTES_TYPE`.
static EIGHT_BYTES_TYPE: LazyLock<ArgType> =
	LazyLock::new(|| arg_type::unknown(&[PrimitiveType::LONG, PrimitiveType::DOUBLE]));

/// Subclass fields of the `InsnNodeKind::FillArrayData` arena object.
pub struct FillArrayData {
	/// Java `private final Object data;` (OWNERSHIP.tsv: `ArrayPayload`, a `byte[]`/`short[]`/
	/// `int[]`/`long[]` by elemSize). A shared handle: `isSame` compares `data == other.data` by
	/// identity and `copy()` aliases the same array.
	data: Shared<ArrayPayload>,
	/// Java `private final int size;`
	size: i32,
	/// Java `private final int elemSize;`
	elem_size: i32,
	/// Java `private ArgType elemType;`
	elem_type: ArgType,
}

/// Java `data.getClass()` rendered by string concatenation (`Class.toString()`).
fn data_class_string(data: &ArrayPayload) -> &'static str {
	match data {
		ArrayPayload::I8(_) => "class [B",
		ArrayPayload::I16(_) => "class [S",
		ArrayPayload::I32(_) => "class [I",
		ArrayPayload::I64(_) => "class [J",
	}
}

/// Java `Arrays.toString(xxx[])` for a primitive integer array.
fn arrays_to_string<T: ToString>(a: &[T]) -> JStr {
	let mut b = JStrBuilder::new();
	b.append_char('[' as u16);
	let mut first = true;
	for e in a {
		if !first {
			b.append_str(", ");
		}
		first = false;
		b.append_str(&e.to_string());
	}
	b.append_char(']' as u16);
	b.build()
}

impl FillArrayData {
	fn data<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a FillArrayData {
		match &cx.body().insns[this].kind {
			InsnNodeKind::FillArrayData(f) => f,
			_ => panic!("ClassCastException: InsnNode cannot be cast to FillArrayData"),
		}
	}

	/// `data` for an insn of the body of `mth` (cross-body `isSame`).
	fn data_of<'a>(cx: &'a Ctx<'_>, mth: MethodId, this: InsnId) -> &'a FillArrayData {
		match &cx.body_of(mth).insns[this].kind {
			InsnNodeKind::FillArrayData(f) => f,
			_ => panic!("ClassCastException: InsnNode cannot be cast to FillArrayData"),
		}
	}

	fn data_mut<'a>(cx: &'a mut Ctx<'_>, this: InsnId) -> &'a mut FillArrayData {
		match &mut cx.body_mut().insns[this].kind {
			InsnNodeKind::FillArrayData(f) => f,
			_ => panic!("ClassCastException: InsnNode cannot be cast to FillArrayData"),
		}
	}

	/// Java `public FillArrayData(IArrayPayload payload)`:
	/// `this(payload.getData(), payload.getSize(), payload.getElementSize())`.
	pub fn new_i_array_payload(cx: &mut Ctx<'_>, payload: &dyn IArrayPayload) -> InsnId {
		let data = payload.get_data();
		let size = payload.get_size();
		let elem_size = payload.get_element_size();
		Self::new_object_int_int(cx, data, size, elem_size)
	}

	/// Java `private FillArrayData(Object data, int size, int elemSize)`:
	/// `super(InsnType.FILL_ARRAY_DATA, 0)`, then the fields, then
	/// `this.elemType = getElementType(elemSize)` (which may throw).
	fn new_object_int_int(cx: &mut Ctx<'_>, data: Shared<ArrayPayload>, size: i32, elem_size: i32) -> InsnId {
		// `super(..)` has no observable side effect, so computing elemType first is equivalent.
		let elem_type = get_element_type_int(elem_size);
		let node = InsnNode::new_kind(
			InsnNodeKind::FillArrayData(Box::new(FillArrayData { data, size, elem_size, elem_type })),
			InsnType::FILL_ARRAY_DATA,
			0,
		);
		cx.body_mut().insns.alloc(node)
	}

	/// Java `public Object getData()`: the same array reference.
	pub fn get_data(cx: &Ctx<'_>, this: InsnId) -> Shared<ArrayPayload> {
		Self::data(cx, this).data.clone()
	}

	/// Java `public int getSize()`.
	pub fn get_size(cx: &Ctx<'_>, this: InsnId) -> i32 {
		Self::data(cx, this).size
	}

	/// Java `public ArgType getElementType()`.
	pub fn get_element_type(cx: &Ctx<'_>, this: InsnId) -> ArgType {
		Self::data(cx, this).elem_type.clone()
	}

	/// Java `public List<LiteralArg> getLiteralArgs(ArgType type)`.
	pub fn get_literal_args(cx: &mut Ctx<'_>, this: InsnId, type_: ArgType) -> JList<ArgId> {
		let (size, elem_size, array) = {
			let d = Self::data(cx, this);
			(d.size, d.elem_size, d.data.clone())
		};
		if size < 0 {
			// JAVA: new ArrayList<>(size) with a negative capacity (reachable for elemSize 0: the
			// dex payload keeps the raw signed size, DexInsnFormat.java:340-342)
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, format!("Illegal Capacity: {}", size)));
		}
		let mut list: JList<ArgId> = JList::with_capacity(size as usize);
		// Collect the primitive values first so the array guard is not held across `lit` calls.
		let values: Vec<i64> = {
			let a = array.get();
			match elem_size {
				1 => match &*a {
					ArrayPayload::I8(v) => v.iter().map(|&b| b as i64).collect(),
					_ => panic!("ClassCastException: {} cannot be cast to class [B", data_class_string(&a)),
				},
				2 => match &*a {
					ArrayPayload::I16(v) => v.iter().map(|&b| b as i64).collect(),
					_ => panic!("ClassCastException: {} cannot be cast to class [S", data_class_string(&a)),
				},
				4 => match &*a {
					ArrayPayload::I32(v) => v.iter().map(|&b| b as i64).collect(),
					_ => panic!("ClassCastException: {} cannot be cast to class [I", data_class_string(&a)),
				},
				8 => match &*a {
					ArrayPayload::I64(v) => v.to_vec(),
					_ => panic!("ClassCastException: {} cannot be cast to class [J", data_class_string(&a)),
				},
				_ => {
					let mut sb = JStrBuilder::new();
					sb.append_str("Unknown type: ");
					sb.append_str(data_class_string(&a));
					sb.append_str(", expected: ");
					sb.append(&type_.to_jstring());
					let msg = sb.build();
					drop(a);
					throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg));
				}
			}
		};
		for b in values {
			let lit = insn_arg::lit_long_arg_type(cx, b, Some(type_.clone()));
			list.add(lit);
		}
		list
	}

	/// Java `@Override public boolean isSame(InsnNode obj)`.
	pub fn is_same(cx: &Ctx<'_>, this: InsnId, obj: InsnId) -> bool {
		if this == obj {
			return true;
		}
		if !matches!(&cx.body().insns[obj].kind, InsnNodeKind::FillArrayData(_))
			|| !InsnNode::is_same_base(cx, this, obj)
		{
			return false;
		}
		let d = Self::data(cx, this);
		let other = Self::data(cx, obj);
		d.elem_type == other.elem_type && d.data.ptr_eq(&other.data)
	}

	/// Java `isSame(InsnNode obj)` with `this` in the body of `this_mth` and `obj` in the body of
	/// `other_mth` (see `InsnNode::is_same_cross_body`); each side is read from its own body.
	pub fn is_same_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, obj: InsnId) -> bool {
		if this_mth == other_mth && this == obj {
			return true;
		}
		if !matches!(&cx.body_of(other_mth).insns[obj].kind, InsnNodeKind::FillArrayData(_))
			|| !InsnNode::is_same_base_cross_body(cx, this_mth, this, other_mth, obj)
		{
			return false;
		}
		let d = Self::data_of(cx, this_mth, this);
		let other = Self::data_of(cx, other_mth, obj);
		d.elem_type == other.elem_type && d.data.ptr_eq(&other.data)
	}

	/// Java `@Override public InsnNode copy()`.
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let (data, size, elem_size, elem_type) = {
			let d = Self::data(cx, this);
			(d.data.clone(), d.size, d.elem_size, d.elem_type.clone())
		};
		let copy = Self::new_object_int_int(cx, data, size, elem_size);
		Self::data_mut(cx, copy).elem_type = elem_type;
		InsnNode::copy_common_params(cx, this, copy)
	}

	/// Java `public String dataToString()`.
	pub fn data_to_string(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let d = Self::data(cx, this);
		let a = d.data.get();
		match d.elem_size {
			1 => match &*a {
				ArrayPayload::I8(v) => arrays_to_string(v),
				_ => panic!("ClassCastException: {} cannot be cast to class [B", data_class_string(&a)),
			},
			2 => match &*a {
				ArrayPayload::I16(v) => arrays_to_string(v),
				_ => panic!("ClassCastException: {} cannot be cast to class [S", data_class_string(&a)),
			},
			4 => match &*a {
				ArrayPayload::I32(v) => arrays_to_string(v),
				_ => panic!("ClassCastException: {} cannot be cast to class [I", data_class_string(&a)),
			},
			8 => match &*a {
				ArrayPayload::I64(v) => arrays_to_string(v),
				_ => panic!("ClassCastException: {} cannot be cast to class [J", data_class_string(&a)),
			},
			_ => JStr::from("?"),
		}
	}

	/// Java `@Override public String toString()`: `super.toString() + ", data: " + dataToString()`.
	/// `super.toString()` is the base `InsnNode.toString()`: `baseString() + attributesString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&InsnNode::base_string(cx, this));
		sb.append(&InsnNode::attributes_string(cx, this));
		sb.append_str(", data: ");
		sb.append(&Self::data_to_string(cx, this));
		sb.build()
	}
}

/// Java `private static ArgType getElementType(int elementWidthUnit)`.
fn get_element_type_int(element_width_unit: i32) -> ArgType {
	match element_width_unit {
		1 | 0 => ONE_BYTE_TYPE.clone(),
		2 => TWO_BYTES_TYPE.clone(),
		4 => FOUR_BYTES_TYPE.clone(),
		8 => EIGHT_BYTES_TYPE.clone(),
		_ => {
			let mut sb = JStrBuilder::new();
			sb.append_str("Unknown array element width: ");
			sb.append_str(&element_width_unit.to_string());
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()))
		}
	}
}

/// `FillArrayData` holds no arena IDs; the payload is a shared handle, aliased like Java's
/// `copy()` which passes the same `data` array reference.
impl crate::ir::insn_tree::DetachedCopy for FillArrayData {
	fn detached_copy(&self, _m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		FillArrayData {
			data: self.data.clone(),
			size: self.size,
			elem_size: self.elem_size,
			elem_type: self.elem_type.clone(),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::api::jadx_args::JadxArgs;
	use crate::core::dex::nodes::root_node::RootNode;
	use crate::ir::context::{MethodBody, Unit};
	use crate::ir::{ClassId, Epoch, UnitId};
	use crate::java::exceptions::java_try;

	/// `new ArrayList<>(size)` runs before the elemSize switch (FillArrayData.java:68): an elemSize 0
	/// payload with a negative size throws IllegalArgumentException, not the default branch's
	/// JadxRuntimeException.
	#[test]
	#[allow(deprecated)]
	fn negative_size_is_illegal_capacity() {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let m = MethodId(0);
		let mut unit = Unit::new(UnitId(0), ClassId(0));
		unit.put_body(&mut root.arenas.method_body_slot, m, Some(Box::new(MethodBody::new(Epoch(0)))));
		let mut cx = Ctx::new(&mut root, &mut unit, Some(m));
		let data = Shared::new(ArrayPayload::I8(Box::new([])));
		let neg = FillArrayData::new_object_int_int(&mut cx, data.clone(), -3, 0);
		let e = java_try(|| Ok(FillArrayData::get_literal_args(&mut cx, neg, ONE_BYTE_TYPE.clone()))).unwrap_err();
		assert!(e.is_instance_of(&ILLEGAL_ARGUMENT_EXCEPTION));
		assert_eq!(e.get_message().unwrap().to_string(), "Illegal Capacity: -3");
		// size 0 still reaches the default branch
		let zero = FillArrayData::new_object_int_int(&mut cx, data, 0, 0);
		let e = java_try(|| Ok(FillArrayData::get_literal_args(&mut cx, zero, ONE_BYTE_TYPE.clone()))).unwrap_err();
		assert!(e.is_instance_of(&JADX_RUNTIME_EXCEPTION));
	}
}
