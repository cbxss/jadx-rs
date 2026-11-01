//! Boxed primitives and `String` held as `Object` (map keys, `Object value` parameters).
//!
//! `JavaBoxed` reproduces `equals`/`hashCode`/`toString` of the wrapper classes: different
//! wrapper classes are never equal (`Integer(1)` ≠ `Long(1)`), and `Float`/`Double` compare by
//! `floatToIntBits`/`doubleToLongBits` (NaN equals NaN, `0.0` ≠ `-0.0`).
//! `value instanceof Integer` → `matches!(v, JavaBoxed::Integer(_))`; unboxing → `if let`.
//! A Java `Object` that can also hold non-boxed kinds (types, fields, arrays, …) is a site enum
//! with a `Boxed(JavaBoxed)` variant (PORTING.md, `OBJECT_TYPE` flag).

use super::fmt;
use super::hash::JavaHash;
use super::jstr::JStr;

#[derive(Clone, Debug)]
pub enum JavaBoxed {
	Boolean(bool),
	Character(u16),
	Byte(i8),
	Short(i16),
	Integer(i32),
	Long(i64),
	Float(f32),
	Double(f64),
	String(JStr),
}

fn float_bits(f: f32) -> u32 {
	if f.is_nan() { 0x7fc00000 } else { f.to_bits() }
}

fn double_bits(d: f64) -> u64 {
	if d.is_nan() { 0x7ff8000000000000 } else { d.to_bits() }
}

impl PartialEq for JavaBoxed {
	fn eq(&self, other: &Self) -> bool {
		use JavaBoxed::*;
		match (self, other) {
			(Boolean(a), Boolean(b)) => a == b,
			(Character(a), Character(b)) => a == b,
			(Byte(a), Byte(b)) => a == b,
			(Short(a), Short(b)) => a == b,
			(Integer(a), Integer(b)) => a == b,
			(Long(a), Long(b)) => a == b,
			(Float(a), Float(b)) => float_bits(*a) == float_bits(*b),
			(Double(a), Double(b)) => double_bits(*a) == double_bits(*b),
			(String(a), String(b)) => a == b,
			_ => false,
		}
	}
}

impl Eq for JavaBoxed {}

impl JavaHash for JavaBoxed {
	fn java_hash(&self) -> i32 {
		use JavaBoxed::*;
		match self {
			Boolean(v) => v.java_hash(),
			Character(v) => v.java_hash(),
			Byte(v) => v.java_hash(),
			Short(v) => v.java_hash(),
			Integer(v) => v.java_hash(),
			Long(v) => v.java_hash(),
			Float(v) => v.java_hash(),
			Double(v) => v.java_hash(),
			String(v) => v.java_hash(),
		}
	}
}

impl JavaBoxed {
	/// `String.valueOf(obj)` / `obj.toString()`.
	pub fn to_jstring(&self) -> JStr {
		use JavaBoxed::*;
		match self {
			Boolean(v) => JStr::from(if *v { "true" } else { "false" }),
			Character(c) => JStr::from_utf16(&[*c]),
			Byte(v) => JStr::from(v.to_string().as_str()),
			Short(v) => JStr::from(v.to_string().as_str()),
			Integer(v) => JStr::from(v.to_string().as_str()),
			Long(v) => JStr::from(v.to_string().as_str()),
			Float(v) => JStr::from(fmt::float_to_string(*v).as_str()),
			Double(v) => JStr::from(fmt::double_to_string(*v).as_str()),
			String(s) => s.clone(),
		}
	}

	/// `getClass().getSimpleName()`.
	pub fn simple_class_name(&self) -> &'static str {
		use JavaBoxed::*;
		match self {
			Boolean(_) => "Boolean",
			Character(_) => "Character",
			Byte(_) => "Byte",
			Short(_) => "Short",
			Integer(_) => "Integer",
			Long(_) => "Long",
			Float(_) => "Float",
			Double(_) => "Double",
			String(_) => "String",
		}
	}
}

#[cfg(test)]
mod tests {
	use super::JavaBoxed::*;
	use super::*;

	#[test]
	fn wrapper_equality_like_java() {
		assert_ne!(Integer(1), Long(1));
		assert_eq!(Float(f32::NAN), Float(-f32::NAN));
		assert_ne!(Double(0.0), Double(-0.0));
		assert_eq!(Character(65).java_hash(), 65);
		assert_eq!(Long(-1).java_hash(), 0);
		assert_eq!(Double(1.0).to_jstring(), JStr::from("1.0"));
		assert_eq!(Boolean(true).java_hash(), 1231);
	}
}
