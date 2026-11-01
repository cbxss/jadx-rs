//! `java.lang.reflect` stand-in (PORTING.md v2.3 "External libraries"): the runtime view of a
//! class's instance fields that Gson and JCommander read and write reflectively.
//!
//! A class that Java (de)serializes reflectively implements [`Reflect`]. `get_fields` lists the
//! fields in Gson / `getDeclaredFields` order: own declared fields in declaration order, then the
//! superclass's, and so on up the chain. Static and transient fields are left out (Gson's
//! `Excluder` skips them; JCommander never sees them either). Names are the Java field names
//! (camelCase); a naming policy is applied by the consumer (Gson), and `@SerializedName` overrides
//! it.
//!
//! ```ignore
//! impl Reflect for JsonClassData { fn get_fields(&self) -> Vec<JField> { vec![
//!     JField { name: "pkg", annotations: &[Annotation::SerializedName("package")], value: self.pkg.to_jvalue() },
//!     JField { name: "type", annotations: &[], value: self.type_.to_jvalue() },
//! ] } }
//! ```
//!
//! Writing back (`Field.set`) is `Reflect::set_field(java_name, value)`; implementors use
//! `crate::java::ext::gson::assign(&mut self.x, v)` per field so Gson's reading rules apply.

use super::jstr::JStr;
use super::list::JList;
use super::util::{EnumSet, HashMap, JavaEnum, LinkedHashMap};

/// The value of a field, as the reflective consumers see it (Java's boxed `Object` view).
#[derive(Clone, Debug, PartialEq)]
pub enum JValue {
	/// Java `null`.
	Null,
	/// `boolean` / `Boolean`.
	Bool(bool),
	/// `int` / `Integer` (also `short`/`byte`, which Gson writes the same way).
	Int(i32),
	/// `long` / `Long`.
	Long(i64),
	/// `String`.
	Str(JStr),
	/// An enum constant: its `name()`, or its `@SerializedName` value (what Gson writes).
	Enum(&'static str),
	/// A JSON number literal kept as text (Gson's `LazilyParsedNumber`). Produced by the Gson
	/// reader, since the target type is only known at `set_field`; written back verbatim.
	Number(JStr),
	/// `Collection` / array.
	List(Vec<JValue>),
	/// `Map<String, ?>` in the map's iteration order. Keys are not renamed by a naming policy.
	Map(Vec<(JStr, JValue)>),
	/// A reflectively walked object: its fields in `Reflect::get_fields` order.
	Object(Vec<JField>),
}

impl JValue {
	pub fn is_null(&self) -> bool {
		matches!(self, JValue::Null)
	}
}

/// Mirrors JCommander's `@Parameter` / `@DynamicParameter` attributes that jadx uses.
#[derive(Clone, Copy, Debug)]
pub struct ParameterAnn {
	pub names: &'static [&'static str],
	pub description: &'static str,
	pub hidden: bool,
	pub help: bool,
	pub default_value_description: &'static str,
	/// `arity()`; `-1` = JCommander's default (derived from the field type).
	pub arity: i32,
	/// The ported `IStringConverter::convert` of `converter = X.class`, if any.
	pub converter: Option<fn(&JStr) -> JValue>,
}

/// A runtime-retained annotation on a field.
#[derive(Clone, Copy, Debug)]
pub enum Annotation {
	/// Gson `@SerializedName(value)`.
	SerializedName(&'static str),
	/// A marker annotation by simple name, e.g. `Custom("JadxConfigExclude")`.
	Custom(&'static str),
	/// JCommander `@Parameter`.
	Parameter(&'static ParameterAnn),
	/// JCommander `@DynamicParameter`.
	DynamicParameter(&'static ParameterAnn),
}

/// Marker annotations compare by value; `@Parameter` data by identity of its `static`.
impl PartialEq for Annotation {
	fn eq(&self, other: &Annotation) -> bool {
		match (self, other) {
			(Annotation::SerializedName(a), Annotation::SerializedName(b)) => a == b,
			(Annotation::Custom(a), Annotation::Custom(b)) => a == b,
			(Annotation::Parameter(a), Annotation::Parameter(b)) => std::ptr::eq(*a, *b),
			(Annotation::DynamicParameter(a), Annotation::DynamicParameter(b)) => std::ptr::eq(*a, *b),
			_ => false,
		}
	}
}

/// `java.lang.reflect.Field` together with its current value on one object.
#[derive(Clone, Debug, PartialEq)]
pub struct JField {
	/// `Field.getName()`: the Java field name.
	pub name: &'static str,
	pub annotations: &'static [Annotation],
	pub value: JValue,
}

impl JField {
	/// `field.getAnnotation(A.class) != null` for a marker annotation.
	pub fn has_annotation(&self, a: &Annotation) -> bool {
		self.annotations.contains(a)
	}

	/// `@SerializedName` value, if present.
	pub fn serialized_name(&self) -> Option<&'static str> {
		self.annotations.iter().find_map(|a| match a {
			Annotation::SerializedName(n) => Some(*n),
			_ => None,
		})
	}
}

/// A class whose instance fields are read (and possibly written) reflectively.
pub trait Reflect {
	/// `getDeclaredFields()` up the superclass chain, own fields first (Gson's order), with the
	/// current values. Static and transient fields are not listed.
	fn get_fields(&self) -> Vec<JField>;

	/// `Field.set(this, v)` by Java field name. Classes that are only serialized keep the default.
	fn set_field(&mut self, name: &str, v: JValue) {
		let _ = (name, v);
		unreachable!("read-only")
	}
}

/// Boxing a field value into the reflective view (what `Field.get` returns, as Gson sees it).
pub trait ToJValue {
	fn to_jvalue(&self) -> JValue;
}

impl ToJValue for JValue {
	fn to_jvalue(&self) -> JValue {
		self.clone()
	}
}

impl ToJValue for JStr {
	fn to_jvalue(&self) -> JValue {
		JValue::Str(self.clone())
	}
}

impl ToJValue for i32 {
	fn to_jvalue(&self) -> JValue {
		JValue::Int(*self)
	}
}

impl ToJValue for i16 {
	fn to_jvalue(&self) -> JValue {
		JValue::Int(*self as i32)
	}
}

impl ToJValue for i8 {
	fn to_jvalue(&self) -> JValue {
		JValue::Int(*self as i32)
	}
}

impl ToJValue for i64 {
	fn to_jvalue(&self) -> JValue {
		JValue::Long(*self)
	}
}

impl ToJValue for bool {
	fn to_jvalue(&self) -> JValue {
		JValue::Bool(*self)
	}
}

impl<T: ToJValue> ToJValue for Option<T> {
	fn to_jvalue(&self) -> JValue {
		match self {
			Some(v) => v.to_jvalue(),
			None => JValue::Null,
		}
	}
}

impl<T: ToJValue> ToJValue for [T] {
	fn to_jvalue(&self) -> JValue {
		JValue::List(self.iter().map(ToJValue::to_jvalue).collect())
	}
}

impl<T: ToJValue> ToJValue for Vec<T> {
	fn to_jvalue(&self) -> JValue {
		self.as_slice().to_jvalue()
	}
}

impl<T: ToJValue> ToJValue for JList<T> {
	fn to_jvalue(&self) -> JValue {
		(**self).to_jvalue()
	}
}

impl<T: ToJValue> ToJValue for HashMap<JStr, T> {
	fn to_jvalue(&self) -> JValue {
		JValue::Map(self.iter().map(|(k, v)| (k.clone(), v.to_jvalue())).collect())
	}
}

impl<T: ToJValue> ToJValue for LinkedHashMap<JStr, T> {
	fn to_jvalue(&self) -> JValue {
		JValue::Map(self.iter().map(|(k, v)| (k.clone(), v.to_jvalue())).collect())
	}
}

impl<E: JavaEnum + ToJValue> ToJValue for EnumSet<E> {
	fn to_jvalue(&self) -> JValue {
		JValue::List(self.iter().map(|e| e.to_jvalue()).collect())
	}
}

/// Every `Reflect` class is written as a nested object.
impl<T: Reflect> ToJValue for T {
	fn to_jvalue(&self) -> JValue {
		JValue::Object(self.get_fields())
	}
}

/// Gson's enum adapter for a ported Java enum (`ToJValue` + `gson::FromJValue`). The enum must
/// implement `JavaEnum` and have the inherent `fn name(self) -> &'static str` (PORTING.md resolved
/// question 8). Constants with `@SerializedName` are listed as `"JAVA_NAME" => "serialized"`.
///
/// Reading looks the string up by serialized name (`name()` or `@SerializedName`), then by
/// `toString()`; ported enums whose `toString()` differs from `name()` list that too with
/// `to_string: |e| ...`. An unknown string reads as Java `null`.
///
/// ```ignore
/// java_enum_jvalue!(DecompilationMode);
/// java_enum_jvalue!(Mode, "SIMPLE" => "simple-x");
/// ```
#[macro_export]
macro_rules! java_enum_jvalue {
	($t:ty $(, $jname:literal => $sname:literal)* $(,)?) => {
		$crate::java_enum_jvalue!(@impl $t, |_e: $t| None::<$crate::java::jstr::JStr> $(, $jname => $sname)*);
	};
	($t:ty, to_string: $ts:expr $(, $jname:literal => $sname:literal)* $(,)?) => {
		$crate::java_enum_jvalue!(@impl $t, |e: $t| Some(($ts)(e)) $(, $jname => $sname)*);
	};
	(@impl $t:ty, $ts:expr $(, $jname:literal => $sname:literal)*) => {
		impl $t {
			#[doc(hidden)]
			fn __gson_serialized_name(self) -> &'static str {
				let n: &'static str = self.name();
				$(if n == $jname { return $sname; })*
				n
			}
		}
		impl $crate::java::reflect::ToJValue for $t {
			fn to_jvalue(&self) -> $crate::java::reflect::JValue {
				$crate::java::reflect::JValue::Enum(self.__gson_serialized_name())
			}
		}
		impl $crate::java::ext::gson::FromJValue for $t {
			fn from_jvalue_nullable(v: $crate::java::reflect::JValue) -> Option<Self> {
				let s = $crate::java::ext::gson::read_enum_name(v)?;
				let to_string = $ts;
				for &e in <$t as $crate::java::util::JavaEnum>::VALUES {
					if s == e.__gson_serialized_name() {
						return Some(e);
					}
				}
				for &e in <$t as $crate::java::util::JavaEnum>::VALUES {
					let ts: Option<$crate::java::jstr::JStr> = to_string(e);
					if let Some(ts) = ts {
						if ts == s {
							return Some(e);
						}
					}
				}
				None
			}
		}
	};
}

#[cfg(test)]
mod tests {
	use super::*;

	struct Base {
		name: Option<JStr>,
		access_flags: i32,
	}
	struct Sub {
		pkg: Option<JStr>,
		list: Vec<JStr>,
		base: Base,
	}
	impl Reflect for Sub {
		fn get_fields(&self) -> Vec<JField> {
			vec![
				JField { name: "pkg", annotations: &[Annotation::SerializedName("package")], value: self.pkg.to_jvalue() },
				JField { name: "list", annotations: &[], value: self.list.to_jvalue() },
				JField { name: "name", annotations: &[], value: self.base.name.to_jvalue() },
				JField { name: "accessFlags", annotations: &[], value: self.base.access_flags.to_jvalue() },
			]
		}
	}

	#[test]
	fn reflect_values() {
		let s = Sub { pkg: None, list: vec![JStr::from("a")], base: Base { name: Some(JStr::from("n")), access_flags: 3 } };
		let f = s.get_fields();
		assert_eq!(f[0].serialized_name(), Some("package"));
		assert!(f[0].has_annotation(&Annotation::SerializedName("package")));
		assert_eq!(f[0].value, JValue::Null);
		assert_eq!(f[1].value, JValue::List(vec![JValue::Str(JStr::from("a"))]));
		assert_eq!(f[3].value, JValue::Int(3));
		match vec![s].to_jvalue() {
			JValue::List(items) => assert!(matches!(&items[0], JValue::Object(fs) if fs.len() == 4)),
			_ => panic!(),
		}
	}
}
