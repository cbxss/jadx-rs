// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/annotations/EncodedValue.java

use std::fmt;

use jadx_java::java::hash::{identity_hash_stand_in, list_hash, objects_hash};
use jadx_java::java::util::JavaEnum;
use jadx_java::java::{JStr, JStrBuilder, JavaBoxed, JavaHash};
use jadx_java::shared::Shared;

use crate::api::plugins::input::data::annotations::encoded_type::EncodedType;
use crate::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use crate::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use crate::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use crate::api::plugins::input::data::attributes::jadx_attr_type;
use crate::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;
use crate::api::plugins::input::data::i_field_ref::IFieldRef;
use crate::api::plugins::input::data::i_method_handle::IMethodHandle;
use crate::api::plugins::input::data::i_method_proto::IMethodProto;
use crate::api::plugins::input::data::i_method_ref::IMethodRef;

/// Java `Object value` of an `EncodedValue`, as an enum per `EncodedType` (OWNERSHIP.tsv).
///
/// The Java `Object` holds one of the boxed primitives, a `String`, or an input-API object. The
/// `EncodedType` tag lives in the owning `EncodedValue` and is not checked against the payload
/// here (Java does not check either: `new EncodedValue(type, value)` accepts any pair).
///
/// Payload mapping, from `EncodedValueParser` (the only dex-side producer):
/// - `ENCODED_BOOLEAN` → `Bool`, `ENCODED_BYTE` → `Byte`, `ENCODED_SHORT` → `Short`,
///   `ENCODED_CHAR` → `Char`, `ENCODED_INT` → `Int`, `ENCODED_LONG` → `Long`,
///   `ENCODED_FLOAT` → `Float`, `ENCODED_DOUBLE` → `Double`
/// - `ENCODED_STRING` → `String`, `ENCODED_TYPE` → `Type` (both `String` in Java)
/// - `ENCODED_FIELD` and `ENCODED_ENUM` → `Field` (both an `IFieldRef` in Java; the parser uses
///   `ENCODED_FIELD` for both)
/// - `ENCODED_METHOD` → `Method` (`IMethodRef`), `ENCODED_METHOD_TYPE` → `MethodType`
///   (`IMethodProto`), `ENCODED_METHOD_HANDLE` → `MethodHandle` (`IMethodHandle`)
/// - `ENCODED_ARRAY` → `Array` (`List<EncodedValue>`), `ENCODED_ANNOTATION` → `Annotation`
///   (`IAnnotation`)
/// - `ENCODED_NULL` → `Null` (the parser's `null`); the `EncodedValue.NULL` constant holds the
///   Java String `"null"` instead, see `EncodedValue::null`.
///
/// Identity-equality input-API objects are `Shared` handles (`ptr_eq` = Java `==`). `IMethodProto`
/// has value equality (`java_equals`), so it is held as `Box<dyn IMethodProto>`
/// (`get_index_as_proto` returns the same type).
pub enum EncodedVal {
	Null,
	Bool(bool),
	Byte(i8),
	Short(i16),
	Char(u16),
	Int(i32),
	Long(i64),
	Float(f32),
	Double(f64),
	String(JStr),
	Type(JStr),
	/// Java `IFieldRef`, used for both `ENCODED_FIELD` and `ENCODED_ENUM`.
	Field(Shared<dyn IFieldRef>),
	Method(Shared<dyn IMethodRef>),
	MethodType(Box<dyn IMethodProto>),
	MethodHandle(Shared<dyn IMethodHandle>),
	Array(Vec<EncodedValue>),
	Annotation(Shared<dyn IAnnotation>),
	/// Java core `jadx.core.dex.info.FieldInfo` stored by `ModVisitor.java:335` in an
	/// `ENCODED_FIELD` value; raw index of jadx-core `ir::FieldInfoId`, opaque to the input API.
	CoreFieldInfo(u32),
}

impl Clone for EncodedVal {
	/// Java copies the reference; `Shared` handles clone the same way, and `MethodType` uses the
	/// Rust-only `clone_box` (protos are immutable, see `IMethodProto`).
	fn clone(&self) -> Self {
		match self {
			EncodedVal::Null => EncodedVal::Null,
			EncodedVal::Bool(v) => EncodedVal::Bool(*v),
			EncodedVal::Byte(v) => EncodedVal::Byte(*v),
			EncodedVal::Short(v) => EncodedVal::Short(*v),
			EncodedVal::Char(v) => EncodedVal::Char(*v),
			EncodedVal::Int(v) => EncodedVal::Int(*v),
			EncodedVal::Long(v) => EncodedVal::Long(*v),
			EncodedVal::Float(v) => EncodedVal::Float(*v),
			EncodedVal::Double(v) => EncodedVal::Double(*v),
			EncodedVal::String(v) => EncodedVal::String(v.clone()),
			EncodedVal::Type(v) => EncodedVal::Type(v.clone()),
			EncodedVal::Field(v) => EncodedVal::Field(v.clone()),
			EncodedVal::Method(v) => EncodedVal::Method(v.clone()),
			EncodedVal::MethodType(v) => EncodedVal::MethodType(v.clone_box()),
			EncodedVal::MethodHandle(v) => EncodedVal::MethodHandle(v.clone()),
			EncodedVal::Array(v) => EncodedVal::Array(v.clone()),
			EncodedVal::Annotation(v) => EncodedVal::Annotation(v.clone()),
			EncodedVal::CoreFieldInfo(v) => EncodedVal::CoreFieldInfo(*v),
		}
	}
}

impl PartialEq for EncodedVal {
	/// Java `Objects.equals(value, that.getValue())`: `null` equals only `null`, boxed values use
	/// their wrapper `equals` (`Float`/`Double` by `floatToIntBits`/`doubleToLongBits`), strings by
	/// content, `List` by element `equals`, and the input-API objects by their Java `equals`:
	/// `IFieldRef`, `IMethodRef`, `IMethodHandle` and `IAnnotation` have identity equality
	/// (`ptr_eq`), `IMethodProto` dispatches to `java_equals`.
	fn eq(&self, other: &EncodedVal) -> bool {
		match (self, other) {
			(EncodedVal::Null, EncodedVal::Null) => true,
			(EncodedVal::Bool(a), EncodedVal::Bool(b)) => a == b,
			(EncodedVal::Byte(a), EncodedVal::Byte(b)) => a == b,
			(EncodedVal::Short(a), EncodedVal::Short(b)) => a == b,
			(EncodedVal::Char(a), EncodedVal::Char(b)) => a == b,
			(EncodedVal::Int(a), EncodedVal::Int(b)) => a == b,
			(EncodedVal::Long(a), EncodedVal::Long(b)) => a == b,
			// JAVA: Float.equals / Double.equals (floatToIntBits / doubleToLongBits)
			(EncodedVal::Float(a), EncodedVal::Float(b)) => {
				JavaBoxed::Float(*a) == JavaBoxed::Float(*b)
			}
			(EncodedVal::Double(a), EncodedVal::Double(b)) => {
				JavaBoxed::Double(*a) == JavaBoxed::Double(*b)
			}
			(EncodedVal::String(a), EncodedVal::String(b)) => a == b,
			(EncodedVal::Type(a), EncodedVal::Type(b)) => a == b,
			(EncodedVal::Field(a), EncodedVal::Field(b)) => a.ptr_eq(b),
			(EncodedVal::Method(a), EncodedVal::Method(b)) => a.ptr_eq(b),
			(EncodedVal::MethodType(a), EncodedVal::MethodType(b)) => a.java_equals(Some(&**b)),
			(EncodedVal::MethodHandle(a), EncodedVal::MethodHandle(b)) => a.ptr_eq(b),
			(EncodedVal::Array(a), EncodedVal::Array(b)) => a == b,
			(EncodedVal::Annotation(a), EncodedVal::Annotation(b)) => a.ptr_eq(b),
			// JAVA: FieldInfo.equals (name, type, declClass). FieldInfo instances are interned by
			// root.getInfoStorage().getField, so equal ids <=> equal values.
			(EncodedVal::CoreFieldInfo(a), EncodedVal::CoreFieldInfo(b)) => a == b,
			_ => false,
		}
	}
}

impl Eq for EncodedVal {}

impl JavaHash for EncodedVal {
	/// Java `value.hashCode()` as used by `Objects.hash`. Input-API objects with identity hashes
	/// (`Object.hashCode()`) use the identity stand-in: Java's value differs per JVM run
	/// (JAVA-NONDET, DIVERGENCES.md "identity hash").
	fn java_hash(&self) -> i32 {
		match self {
			// JAVA: Objects.hash treats a null element as 0
			EncodedVal::Null => 0,
			EncodedVal::Bool(v) => v.java_hash(),
			EncodedVal::Byte(v) => v.java_hash(),
			EncodedVal::Short(v) => v.java_hash(),
			EncodedVal::Char(v) => v.java_hash(),
			EncodedVal::Int(v) => v.java_hash(),
			EncodedVal::Long(v) => v.java_hash(),
			EncodedVal::Float(v) => v.java_hash(),
			EncodedVal::Double(v) => v.java_hash(),
			EncodedVal::String(v) => v.java_hash(),
			EncodedVal::Type(v) => v.java_hash(),
			// JAVA: identity hashCode (IFieldRef has no hashCode override)
			EncodedVal::Field(v) => identity_hash_stand_in(v.identity()),
			// JAVA: identity hashCode (IMethodRef has no hashCode override)
			EncodedVal::Method(v) => identity_hash_stand_in(v.identity()),
			EncodedVal::MethodType(v) => v.java_hash(),
			// JAVA: identity hashCode (IMethodHandle has no hashCode override)
			EncodedVal::MethodHandle(v) => identity_hash_stand_in(v.identity()),
			EncodedVal::Array(v) => list_hash(v),
			// JAVA: identity hashCode (JadxAnnotation has no hashCode override)
			EncodedVal::Annotation(v) => identity_hash_stand_in(v.identity()),
			// JAVA: FieldInfo.hashCode() = 31*(31*name.hashCode() + type.hashCode()) +
			// declClass.hashCode(); needs the jadx-core root (opaque id here), so the interned id
			// stands in (consistent with equals, value differs from Java).
			EncodedVal::CoreFieldInfo(v) => identity_hash_stand_in(*v as usize),
		}
	}
}

impl EncodedVal {
	/// Java `String.valueOf(value)` for the `Object value` of an `EncodedValue`.
	///
	/// Boxed primitives print through `JavaBoxed` (`Float.toString`, `Double.toString`,
	/// `Character.toString`, decimal integers). `List` prints as `AbstractCollection.toString()`:
	/// `"[" + elements joined by ", " + "]"`, each element through `EncodedValue.toString()`.
	pub fn to_jstring(&self) -> JStr {
		match self {
			EncodedVal::Null => JStr::from("null"),
			EncodedVal::Bool(v) => JavaBoxed::Boolean(*v).to_jstring(),
			EncodedVal::Byte(v) => JavaBoxed::Byte(*v).to_jstring(),
			EncodedVal::Short(v) => JavaBoxed::Short(*v).to_jstring(),
			EncodedVal::Char(v) => JavaBoxed::Character(*v).to_jstring(),
			EncodedVal::Int(v) => JavaBoxed::Integer(*v).to_jstring(),
			EncodedVal::Long(v) => JavaBoxed::Long(*v).to_jstring(),
			EncodedVal::Float(v) => JavaBoxed::Float(*v).to_jstring(),
			EncodedVal::Double(v) => JavaBoxed::Double(*v).to_jstring(),
			EncodedVal::String(v) => v.clone(),
			EncodedVal::Type(v) => v.clone(),
			// JAVA: IFieldRef.toString() of the implementor
			EncodedVal::Field(v) => v.get().to_jstring(),
			// JAVA: IMethodRef.toString() of the implementor (inherited from IMethodProto)
			EncodedVal::Method(v) => v.get().to_jstring(),
			// JAVA: IMethodProto.toString() of the implementor
			EncodedVal::MethodType(v) => v.to_jstring(),
			// JAVA: IMethodHandle.toString() of the implementor
			EncodedVal::MethodHandle(v) => v.get().to_jstring(),
			EncodedVal::Array(list) => {
				// JAVA: AbstractCollection.toString() of the List<EncodedValue>
				let mut sb = JStrBuilder::new();
				sb.append_str("[");
				for (i, value) in list.iter().enumerate() {
					if i > 0 {
						sb.append_str(", ");
					}
					sb.append(&value.to_jstring());
				}
				sb.append_str("]");
				sb.build()
			}
			// JAVA: toString() of the IAnnotation implementor (JadxAnnotation.toString).
			EncodedVal::Annotation(v) => v.get().to_jstring(),
			// JAVA: FieldInfo.toString() = declClass + "." + name + ' ' + type. That needs the
			// jadx-core root to resolve the id, which this cx-free input-API method has not;
			// core code must render CoreFieldInfo through its Ctx. Cx-free fallback only.
			EncodedVal::CoreFieldInfo(v) => {
				let mut sb = JStrBuilder::new();
				sb.append_str("FieldInfo#");
				sb.append(&JavaBoxed::Long(*v as i64).to_jstring());
				sb.build()
			}
		}
	}
}

/// Java `public class EncodedValue extends PinnedAttribute`.
///
/// Two `final` fields (OWNERSHIP.tsv): `type` → `type_` (Rust keyword), and `value: Object` →
/// `EncodedVal`. `PinnedAttribute` has no fields. Equality and hash are value-based (TYPES.tsv
/// `java`), so `PartialEq`/`Eq`/`JavaHash` are implemented; `Clone` copies the value.
#[derive(Clone)]
pub struct EncodedValue {
	type_: EncodedType,
	value: EncodedVal,
}

impl EncodedVal {
	/// Java `getValue().getClass().getName()`: the class of the boxed value, `None` for null.
	/// Producers box as `EncodedValueParser` / java-input `EncodedValueReader` / `ModVisitor` do:
	/// primitives as their wrapper class, both `String` and `Type` as `java.lang.String`, an array
	/// as the `java.util.ArrayList` they build, input-API objects as their implementor class.
	pub fn java_value_class_name(&self) -> Option<&'static str> {
		use jadx_java::java::JavaObject;
		Some(match self {
			EncodedVal::Null => return None,
			EncodedVal::Bool(_) => "java.lang.Boolean",
			EncodedVal::Byte(_) => "java.lang.Byte",
			EncodedVal::Short(_) => "java.lang.Short",
			EncodedVal::Char(_) => "java.lang.Character",
			EncodedVal::Int(_) => "java.lang.Integer",
			EncodedVal::Long(_) => "java.lang.Long",
			EncodedVal::Float(_) => "java.lang.Float",
			EncodedVal::Double(_) => "java.lang.Double",
			EncodedVal::String(_) | EncodedVal::Type(_) => "java.lang.String",
			EncodedVal::Field(f) => f.get_ref().java_class_name(),
			EncodedVal::Method(m) => m.get_ref().java_class_name(),
			EncodedVal::MethodType(p) => p.java_class_name(),
			EncodedVal::MethodHandle(h) => h.get_ref().java_class_name(),
			EncodedVal::Array(_) => "java.util.ArrayList",
			EncodedVal::Annotation(a) => a.get_ref().java_class_name(),
			EncodedVal::CoreFieldInfo(_) => "jadx.core.dex.info.FieldInfo",
		})
	}

	/// Java `(To) value` failing: a non-null value of another class throws ClassCastException with
	/// HotSpot's message (`java::lang::class_cast_message`). Callers handle `Null` first, since a
	/// Java null casts to any reference type.
	pub fn throw_class_cast(&self, to: &str) -> ! {
		let from = self.java_value_class_name().expect("a null value casts to any type in Java");
		jadx_java::java::lang::throw_class_cast(from, to)
	}
}

jadx_java::java_object!(EncodedValue, "jadx.api.plugins.input.data.annotations.EncodedValue");

impl EncodedValue {
	/// Java `public EncodedValue(EncodedType type, Object value)`. Single constructor, so `new`.
	pub fn new(type_: EncodedType, value: EncodedVal) -> EncodedValue {
		EncodedValue { type_, value }
	}

	/// Java `public static final EncodedValue NULL = new EncodedValue(EncodedType.ENCODED_NULL,
	/// "null")`.
	///
	/// A function, not a `LazyLock` static (PORTING.md rule 5 for a value-type singleton):
	/// `EncodedVal` holds `Shared<dyn ..>` handles, which are not `Sync`, so a static would not
	/// compile. The Java value is the String `"null"`, not a Java `null`, so `NULL.getValue()` is
	/// `EncodedVal::String("null")`. Java's `==` against `NULL` (`CollectConstValues`) is a kind
	/// check in the core port: the parser returns this value for every `ENCODED_NULL`.
	pub fn null() -> EncodedValue {
		EncodedValue::new(EncodedType::ENCODED_NULL, EncodedVal::String(JStr::from("null")))
	}

	/// Java `public EncodedType getType() { return type; }`.
	pub fn get_type(&self) -> EncodedType {
		self.type_
	}

	/// Java `public Object getValue() { return value; }`.
	pub fn get_value(&self) -> &EncodedVal {
		&self.value
	}

	/// Java `public String toString()`.
	///
	/// - `ENCODED_NULL` → `"null"`
	/// - `ENCODED_ARRAY` → `"[" + value + "]"`
	/// - `ENCODED_STRING` → `{STRING: "value"}`
	/// - otherwise → `"{" + type.toString().substring(8) + ": " + value + '}'`, so `ENCODED_INT`
	///   prints as `{INT: 5}` (the `ENCODED_` prefix is 8 characters)
	pub fn to_jstring(&self) -> JStr {
		match self.type_ {
			EncodedType::ENCODED_NULL => JStr::from("null"),
			EncodedType::ENCODED_ARRAY => {
				let mut sb = JStrBuilder::new();
				sb.append_str("[");
				sb.append(&self.value.to_jstring());
				sb.append_str("]");
				sb.build()
			}
			EncodedType::ENCODED_STRING => {
				let mut sb = JStrBuilder::new();
				sb.append_str("{STRING: \"");
				sb.append(&self.value.to_jstring());
				sb.append_str("\"}");
				sb.build()
			}
			_ => {
				let mut sb = JStrBuilder::new();
				sb.append_char('{' as u16);
				// JAVA: type.toString().substring(8)
				sb.append(&self.type_.to_jstring().substring_from(8));
				sb.append_str(": ");
				sb.append(&self.value.to_jstring());
				sb.append_char('}' as u16);
				sb.build()
			}
		}
	}
}

impl PartialEq for EncodedValue {
	/// Java `equals`: same `type` (enum identity) and `Objects.equals` on the values. The
	/// `getClass() != o.getClass()` check is always false here (no subclasses).
	fn eq(&self, other: &EncodedValue) -> bool {
		self.type_ == other.get_type() && self.value == *other.get_value()
	}
}

impl Eq for EncodedValue {}

impl JavaHash for EncodedValue {
	/// Java `Objects.hash(getType(), getValue())`. The enum's `hashCode()` is identity-based
	/// (TYPES.tsv `enum(identity-hash)`), so the ordinal stands in for it (JAVA-NONDET,
	/// DIVERGENCES.md "identity hash").
	fn java_hash(&self) -> i32 {
		objects_hash(&[identity_hash_stand_in(self.type_.ordinal()), self.value.java_hash()])
	}
}

impl IJadxAttribute for EncodedValue {
	/// Java `public JadxAttrType<EncodedValue> getAttrType() { return JadxAttrType.CONSTANT_VALUE; }`.
	fn get_attr_type(&self) -> AttrTypeKey {
		*jadx_attr_type::CONSTANT_VALUE
	}

	/// Inherited `final` `PinnedAttribute.keepLoaded()` (returns `true`), delegated per the
	/// `PinnedAttribute` port.
	fn keep_loaded(&self) -> bool {
		PinnedAttribute::keep_loaded()
	}

	/// Java `IJadxAttribute.toAttrString()` default: `this.toString()`, which this class overrides.
	fn to_attr_string(&self) -> JStr {
		self.to_jstring()
	}
}

impl fmt::Display for EncodedValue {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}

#[cfg(test)]
mod class_cast_tests {
	use super::*;
	use jadx_java::java::exceptions::{java_try, CLASS_CAST_EXCEPTION};

	fn cce(v: EncodedVal, to: &str) -> String {
		let e = java_try(|| -> jadx_java::java::JResult<()> { v.throw_class_cast(to) }).unwrap_err();
		assert!(e.is_instance_of(&CLASS_CAST_EXCEPTION));
		e.get_message().unwrap().to_string()
	}

	/// JDK 25 texts for the boxed value classes (`java -cp out M`, PORTING.md 28 g).
	#[test]
	fn boxed_value_class_cast_messages() {
		assert_eq!(
			cce(EncodedVal::Int(3), "jadx.api.plugins.input.data.IMethodHandle"),
			"class java.lang.Integer cannot be cast to class jadx.api.plugins.input.data.IMethodHandle (java.lang.Integer is in module java.base of loader 'bootstrap'; jadx.api.plugins.input.data.IMethodHandle is in unnamed module of loader 'app')"
		);
		assert_eq!(
			cce(EncodedVal::Array(Vec::new()), "java.lang.String"),
			"class java.util.ArrayList cannot be cast to class java.lang.String (java.util.ArrayList and java.lang.String are in module java.base of loader 'bootstrap')"
		);
		assert_eq!(EncodedVal::Type(JStr::from("La;")).java_value_class_name(), Some("java.lang.String"));
		assert_eq!(EncodedVal::Char(1).java_value_class_name(), Some("java.lang.Character"));
		assert_eq!(EncodedVal::Null.java_value_class_name(), None);
	}
}
