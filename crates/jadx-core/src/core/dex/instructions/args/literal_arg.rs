// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/args/LiteralArg.java

use crate::core::codegen::type_gen;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::primitive_type::PrimitiveType;
use crate::core::dex::instructions::args::typed::Typed;
use crate::core::utils::exceptions::jadx_runtime_exception::{self, JADX_RUNTIME_EXCEPTION};
use crate::core::utils::string_utils;
use crate::ir::context::Ctx;
use crate::ir::ArgId;
use crate::java::exceptions::{self, java_try};
use crate::java::hash::JavaHash;
use crate::java::jstr::{JStr, JStrBuilder};

/// Java `Float.intBitsToFloat(int)`.
fn int_bits_to_float(bits: i32) -> f32 {
	f32::from_bits(bits as u32)
}

/// Java `Float.floatToIntBits(float)` (NaN canonicalized to `0x7fc00000`).
fn float_to_int_bits(f: f32) -> i32 {
	if f.is_nan() { 0x7fc00000 } else { f.to_bits() as i32 }
}

/// Java `Double.longBitsToDouble(long)`.
fn long_bits_to_double(bits: i64) -> f64 {
	f64::from_bits(bits as u64)
}

/// Java `Double.doubleToLongBits(double)` (NaN canonicalized to `0x7ff8000000000000L`).
fn double_to_long_bits(d: f64) -> i64 {
	if d.is_nan() { 0x7ff8000000000000i64 } else { d.to_bits() as i64 }
}

/// Java `public static LiteralArg make(long value, ArgType type)`.
pub fn make(cx: &mut Ctx, value: i64, r#type: Option<ArgType>) -> ArgId {
	LiteralArg::new(cx, value, r#type)
}

/// Java `public static LiteralArg makeWithFixedType(long value, ArgType type)`.
pub fn make_with_fixed_type(cx: &mut Ctx, value: i64, r#type: Option<ArgType>) -> ArgId {
	let fixed = fix_literal_type(cx, value, r#type);
	LiteralArg::new(cx, value, fixed)
}

/// Java `private static ArgType fixLiteralType(long value, ArgType type)`.
fn fix_literal_type(_cx: &Ctx, value: i64, r#type: Option<ArgType>) -> Option<ArgType> {
	if value == 0
		|| r#type.as_ref().expect("NPE: LiteralArg type is null").is_type_known()
		|| r#type.as_ref().expect("NPE: LiteralArg type is null").contains(PrimitiveType::LONG)
		|| r#type.as_ref().expect("NPE: LiteralArg type is null").contains(PrimitiveType::DOUBLE)
	{
		return r#type;
	}
	if value == 1 {
		return Some(arg_type::NARROW_NUMBERS.clone());
	}
	if value < 0 {
		return Some(arg_type::NARROW_NEG_NUMBERS.clone());
	}
	Some(arg_type::NARROW_NUMBERS_NO_BOOL.clone())
}

/// Java `public static LiteralArg litFalse()`.
pub fn lit_false(cx: &mut Ctx) -> ArgId {
	LiteralArg::new(cx, 0, Some(arg_type::BOOLEAN.clone()))
}

/// Java `public static LiteralArg litTrue()`.
pub fn lit_true(cx: &mut Ctx) -> ArgId {
	LiteralArg::new(cx, 1, Some(arg_type::BOOLEAN.clone()))
}

/// Java `public final class LiteralArg extends InsnArg`.
///
/// TYPES.tsv: scope `body`, Rust type `ArgId`, equality `java`. PORTING.md "class hierarchy":
/// this struct is the subclass data of the `InsnArg` arena object, stored in
/// `InsnArgKind::LiteralArg`; the inherited `InsnArg`/`Typed`/`AttrNode` fields live in the
/// enclosing `InsnArg` struct (`cx.body().args[this]`).
pub struct LiteralArg {
	/// Java `private final long literal`.
	/// OWNERSHIP.tsv `LiteralArg.literal`: `i64`.
	literal: i64,
}

impl LiteralArg {
	/// Read the `LiteralArg` data of the arg `this`. Java code only reaches these methods
	/// on a `LiteralArg` instance, so another kind here is a ClassCastException.
	fn data<'c>(cx: &'c Ctx<'_>, this: ArgId) -> &'c LiteralArg {
		match &cx.body().args[this].kind {
			InsnArgKind::LiteralArg(l) => l,
			_ => panic!("ClassCastException: InsnArg is not LiteralArg"),
		}
	}

	/// Java inherited field `type` (`Typed.type`), read directly. May be null in general
	/// (OWNERSHIP.tsv `Typed.type`: `Option<ArgType>`; `setType(null)` is allowed).
	fn type_field(cx: &Ctx, this: ArgId) -> Option<ArgType> {
		cx.body().args[this].typed.type_.clone()
	}

	/// Java `private LiteralArg(long value, ArgType type)`.
	/// Allocates the new arg in the current method body's `args` arena (storage only; no list
	/// registration, as in Java). `parentInsn` starts null and the `AttrNode` part empty, from
	/// the implicit `InsnArg`/`Typed`/`AttrNode` super constructors.
	/// Java short-circuits `type.isObject()` for zero, allowing a null type in that case.
	fn new(cx: &mut Ctx, value: i64, r#type: Option<ArgType>) -> ArgId {
		if value != 0 && r#type.as_ref().expect("NPE: LiteralArg type is null").is_object() {
			let mut sb = JStrBuilder::new();
			sb.append_str("Wrong literal type: ");
			sb.append(&r#type.as_ref().expect("NPE: LiteralArg type is null").to_jstring());
			sb.append_str(" for value: ");
			sb.append_str(&value.to_string());
			exceptions::throw(jadx_runtime_exception::new_string(Some(sb.build())));
		}
		// Java: this.literal = value;
		// Implicit `InsnArg`/`Typed`/`AttrNode` super constructors: null parentInsn, empty attrs.
		let mut arg = InsnArg {
			typed: Typed::new(),
			parent_insn: None,
			kind: InsnArgKind::LiteralArg(LiteralArg { literal: value }),
		};
		// Java: this.type = type;
		arg.typed.type_ = r#type;
		cx.body_mut().args.alloc(arg)
	}

	/// Java `public long getLiteral()`.
	pub fn get_literal(cx: &Ctx, this: ArgId) -> i64 {
		LiteralArg::data(cx, this).literal
	}

	/// Java `public long getLiteral()`, read from the payload directly, so a caller holding a
	/// `&LiteralArg` taken from any method body (not only `cx.body()`) can use it.
	pub fn literal(&self) -> i64 {
		self.literal
	}

	/// Java `@Override public void setType(ArgType type)`: `super.setType(type);`
	pub fn set_type(cx: &mut Ctx, this: ArgId, r#type: Option<ArgType>) {
		cx.body_mut().args[this].typed.set_type(r#type);
	}

	/// Java `@Override public boolean isLiteral()` (overrides `InsnArg.isLiteral`).
	pub fn is_literal(_cx: &Ctx, _this: ArgId) -> bool {
		true
	}

	/// Java `@Override public boolean isZeroLiteral()` (overrides `InsnArg.isZeroLiteral`).
	pub fn is_zero_literal(cx: &Ctx, this: ArgId) -> bool {
		LiteralArg::data(cx, this).literal == 0
	}

	/// Java `public boolean isInteger()`.
	/// Java `switch (type.getPrimitiveType())`: a null `type` NPEs, and a null primitive type
	/// (unknown types: `ArgType.getPrimitiveType()` returns null) NPEs in the enum switch.
	pub fn is_integer(cx: &Ctx, this: ArgId) -> bool {
		let r#type = LiteralArg::type_field(cx, this).expect("NPE: LiteralArg.type is null");
		match r#type.get_primitive_type().expect("NPE: switch on null PrimitiveType") {
			PrimitiveType::INT
			| PrimitiveType::BYTE
			| PrimitiveType::CHAR
			| PrimitiveType::SHORT
			| PrimitiveType::LONG => true,
			_ => false,
		}
	}

	/// Java `public boolean isNegative()`.
	pub fn is_negative(cx: &Ctx, this: ArgId) -> bool {
		let literal = LiteralArg::data(cx, this).literal;
		if LiteralArg::is_integer(cx, this) {
			return literal < 0;
		}
		let r#type = LiteralArg::type_field(cx, this);
		// Java `type == ArgType.FLOAT`: identity; a null `type` is simply not identical.
		if r#type.as_ref().is_some_and(|t| ArgType::same(t, &arg_type::FLOAT)) {
			let val = int_bits_to_float(literal as i32);
			return val < 0.0 && val.is_finite();
		}
		if r#type.as_ref().is_some_and(|t| ArgType::same(t, &arg_type::DOUBLE)) {
			let val = long_bits_to_double(literal);
			return val < 0.0 && val.is_finite();
		}
		false
	}

	/// Java `@Nullable public LiteralArg negate()`.
	pub fn negate(cx: &mut Ctx, this: ArgId) -> Option<ArgId> {
		let literal = LiteralArg::data(cx, this).literal;
		let r#type = LiteralArg::type_field(cx, this);
		let neg: i64;
		if LiteralArg::is_integer(cx, this) {
			neg = literal.wrapping_neg();
		} else if r#type.as_ref().is_some_and(|t| ArgType::same(t, &arg_type::FLOAT)) {
			let val = int_bits_to_float(literal as i32);
			// Java: int result of floatToIntBits widened (sign-extended) to long.
			neg = float_to_int_bits(-val) as i64;
		} else if r#type.as_ref().is_some_and(|t| ArgType::same(t, &arg_type::DOUBLE)) {
			let val = long_bits_to_double(literal);
			neg = double_to_long_bits(-val);
		} else {
			return None;
		}
		Some(LiteralArg::new(cx, neg, r#type))
	}

	/// Java `@Override public InsnArg duplicate()`:
	/// `return copyCommonParams(new LiteralArg(literal, type));`
	pub fn duplicate(cx: &mut Ctx, this: ArgId) -> ArgId {
		let literal = LiteralArg::data(cx, this).literal;
		let r#type = LiteralArg::type_field(cx, this);
		let copy = LiteralArg::new(cx, literal, r#type);
		InsnArg::copy_common_params(cx, this, copy)
	}

	/// Java `@Override public int hashCode()`:
	/// `(int) (literal ^ literal >>> 32) + 31 * getType().hashCode()`.
	pub fn hash_code(cx: &Ctx, this: ArgId) -> i32 {
		let literal = LiteralArg::data(cx, this).literal;
		let type_hash =
			LiteralArg::type_field(cx, this).expect("NPE: LiteralArg.getType() is null").java_hash();
		literal.java_hash().wrapping_add(31i32.wrapping_mul(type_hash))
	}

	/// Java `@Override public boolean equals(Object o)`.
	pub fn java_equals(cx: &Ctx, this: ArgId, o: ArgId) -> bool {
		if this == o {
			return true;
		}
		let that = match &cx.body().args[o].kind {
			InsnArgKind::LiteralArg(l) => l,
			_ => return false,
		};
		let this_literal = LiteralArg::data(cx, this).literal;
		if this_literal != that.literal {
			return false;
		}
		// Java `getType().equals(that.getType())`: NPE on a null own type; false on a null other.
		let this_type = LiteralArg::type_field(cx, this).expect("NPE: LiteralArg.getType() is null");
		match LiteralArg::type_field(cx, o) {
			Some(that_type) => this_type == that_type,
			None => false,
		}
	}

	/// Java `@Override public String toShortString()`: `Long.toString(literal)`.
	pub fn to_short_string(cx: &Ctx, this: ArgId) -> JStr {
		JStr::from(LiteralArg::data(cx, this).literal.to_string())
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(cx: &Ctx, this: ArgId) -> JStr {
		let literal = LiteralArg::data(cx, this).literal;
		let r#type = LiteralArg::type_field(cx, this);
		let result = java_try(|| {
			let value = type_gen::literal_to_string_long_arg_type_string_utils_boolean_boolean(
				literal,
				r#type.as_ref(),
				string_utils::get_instance(),
				true,
				false,
			);
			// Java `getType().equals(ArgType.BOOLEAN)`: NPE on a null type (not caught below).
			let own = r#type.as_ref().expect("NPE: LiteralArg.getType() is null");
			if ArgType::eq(own, &arg_type::BOOLEAN) &&(value == "true" || value == "false") {
				return Ok(value);
			}
			let mut sb = JStrBuilder::new();
			sb.append_char(b'(' as u16);
			sb.append(&value);
			sb.append_char(b' ' as u16);
			append_type(&mut sb, r#type.as_ref());
			sb.append_char(b')' as u16);
			Ok(sb.build())
		});
		match result {
			Ok(v) => v,
			Err(ex) if ex.is_instance_of(&JADX_RUNTIME_EXCEPTION) => {
				// can't convert literal to string
				let mut sb = JStrBuilder::new();
				sb.append_str("(");
				sb.append_str(&literal.to_string());
				sb.append_char(b' ' as u16);
				append_type(&mut sb, r#type.as_ref());
				sb.append_char(b')' as u16);
				sb.build()
			}
			// JAVA: other exceptions propagate; only unchecked ones can occur here, so this
			// re-throw unwinds as in Java.
			Err(ex) => exceptions::throw(ex),
		}
	}
}

/// Java string concatenation of the `type` field: `null` when null, else `type.toString()`.
fn append_type(sb: &mut JStrBuilder, r#type: Option<&ArgType>) {
	match r#type {
		Some(t) => {
			sb.append(&t.to_jstring());
		}
		None => {
			sb.append_str("null");
		}
	}
}

/// Detached copy of the `LiteralArg` subclass data (PORTING.md insn trees): `literal` is a plain
/// value, so no ids need remapping.
impl crate::ir::insn_tree::DetachedCopy for LiteralArg {
	fn detached_copy(&self, _m: &mut dyn crate::ir::insn_tree::IdMap) -> Self {
		LiteralArg { literal: self.literal }
	}
}
