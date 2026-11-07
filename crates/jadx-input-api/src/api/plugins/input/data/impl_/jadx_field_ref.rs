// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/impl/JadxFieldRef.java

use jadx_java::java::{JStr, JStrBuilder};

use crate::api::plugins::input::data::i_field_ref::IFieldRef;

/// Java `public class JadxFieldRef implements IFieldRef`.
///
/// Plain value class with no `equals`/`hashCode` (TYPES.tsv: equality `identity`), so no
/// `PartialEq`/`JavaHash` is derived.
///
/// OWNERSHIP.tsv: all three `String` fields are `Option<JStr>` ("default null (not set in every
/// constructor)"): the no-arg constructor leaves them unset, which is Java `null`.
///
/// Nullability decision (one place): the `IFieldRef` getters return a non-null `JStr` (trait
/// signature in `i_field_ref.rs`). Java's getters return the field as-is, so a `null` is only
/// an NPE where the caller dereferences it. Here, an unset field makes the getter panic at the
/// call (`expect`), so a caller that would only pass the null along or test it with `== null`
/// panics where Java does not. Only the no-arg constructor produces this state, and no Java
/// call site uses it. Divergence to add to `DIVERGENCES.md` (JadxFieldRef getters); not yet recorded.
/// `to_jstring` reads the fields directly and prints `null` as Java does.
pub struct JadxFieldRef {
	parent_class_type: Option<JStr>,
	name: Option<JStr>,
	/// Java field `type`; `type` is a Rust keyword, so it is `type_`.
	type_: Option<JStr>,
}

// JAVA: public JadxFieldRef() {}
// JAVA: public JadxFieldRef(String parentClassType, String name, String type) {...}
// Overloaded constructors (OVERLOADS.tsv): `new` and `new_string_string_string`.
impl JadxFieldRef {
	/// Java `public JadxFieldRef()`: all fields stay `null`.
	pub fn new() -> JadxFieldRef {
		JadxFieldRef {
			parent_class_type: None,
			name: None,
			type_: None,
		}
	}

	/// Java `public JadxFieldRef(String parentClassType, String name, String type)`.
	pub fn new_string_string_string(parent_class_type: JStr, name: JStr, type_: JStr) -> JadxFieldRef {
		JadxFieldRef {
			parent_class_type: Some(parent_class_type),
			name: Some(name),
			type_: Some(type_),
		}
	}
}

jadx_java::java_object!(JadxFieldRef, "jadx.api.plugins.input.data.impl.JadxFieldRef");

// One `impl IFieldRef` block for the whole trait (a trait can be implemented only once per type).
// Java's members are interleaved (getter, setter, getter, setter, ..., toString); the setters
// follow in the inherent `impl JadxFieldRef` below, and `toString` is the trait's `to_jstring`.
impl IFieldRef for JadxFieldRef {
	// JAVA: @Override public String getParentClassType() { return parentClassType; }
	/// Panics when the field is unset (Java returns `null`); see the struct doc.
	fn get_parent_class_type(&self) -> JStr {
		self.parent_class_type
			.clone()
			.expect("NullPointerException: JadxFieldRef.parentClassType is null")
	}

	// JAVA: @Override public String getName() { return name; }
	/// Panics when the field is unset (Java returns `null`); see the struct doc.
	fn get_name(&self) -> JStr {
		self.name
			.clone()
			.expect("NullPointerException: JadxFieldRef.name is null")
	}

	// JAVA: @Override public String getType() { return type; }
	/// Panics when the field is unset (Java returns `null`); see the struct doc.
	fn get_type(&self) -> JStr {
		self.type_
			.clone()
			.expect("NullPointerException: JadxFieldRef.type is null")
	}

	/// Java `@Override public String toString() { return parentClassType + "->" + name + ":" + type; }`.
	///
	/// String concatenation of a `null` field prints `"null"`; the fields are read directly
	/// (not through the getters), as Java does.
	fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		match &self.parent_class_type {
			Some(s) => {
				sb.append(s);
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str("->");
		match &self.name {
			Some(s) => {
				sb.append(s);
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str(":");
		match &self.type_ {
			Some(s) => {
				sb.append(s);
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.build()
	}
}

impl JadxFieldRef {
	/// Java `public void setParentClassType(String parentClassType)`.
	/// Takes `JStr`, not `Option<JStr>`: no Java code passes `null` here (PORTING.md rule 3).
	pub fn set_parent_class_type(&mut self, parent_class_type: JStr) {
		self.parent_class_type = Some(parent_class_type);
	}

	/// Java `public void setName(String name)`.
	/// Takes `JStr`, not `Option<JStr>`: no Java code passes `null` here (PORTING.md rule 3).
	pub fn set_name(&mut self, name: JStr) {
		self.name = Some(name);
	}

	/// Java `public void setType(String type)`.
	/// Takes `JStr`, not `Option<JStr>`: no Java code passes `null` here (PORTING.md rule 3).
	pub fn set_type(&mut self, type_: JStr) {
		self.type_ = Some(type_);
	}
}
