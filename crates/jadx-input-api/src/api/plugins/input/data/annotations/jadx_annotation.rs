// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/annotations/JadxAnnotation.java

use std::fmt;

use jadx_java::java::util::LinkedHashMap;
use jadx_java::java::{JStr, JStrBuilder};

use crate::api::plugins::input::data::annotations::annotation_visibility::AnnotationVisibility;
use crate::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use crate::api::plugins::input::data::annotations::i_annotation::IAnnotation;

/// Java `public class JadxAnnotation implements IAnnotation`.
///
/// Fields (OWNERSHIP.tsv): `visibility: AnnotationVisibility` -> `Option<AnnotationVisibility>`
/// (real null: nested annotations parsed with `readVisibility=false`, AnnotationsParser.java:140-153),
/// `type: String` -> `JStr` (Rust name `type_`, `type` is a keyword),
/// `values: Map<String, EncodedValue>` -> `java::util::LinkedHashMap<JStr, EncodedValue>`
/// (both producers, AnnotationsParser.readAnnotation and JavaAnnotationsAttr.readAnnotation,
/// build a `java.util.LinkedHashMap`). All `final`;
/// `type` and `values` never null.
///
/// Equality is identity (TYPES.tsv `identity`): no `PartialEq`, no `JavaHash`.
/// Single constructor, so `new`. No overloads in OVERLOADS.tsv.
/// No `cx`/`root`: this is an input-API data class.
pub struct JadxAnnotation {
	visibility: Option<AnnotationVisibility>,
	type_: JStr,
	values: LinkedHashMap<JStr, EncodedValue>,
}

impl JadxAnnotation {
	/// Java `public JadxAnnotation(AnnotationVisibility visibility, String type, Map<String, EncodedValue> values)`.
	///
	/// The map is stored by reference in Java; the dex input hands over ownership, so it is taken
	/// by value (PORTING.md: caller-supplied list stored by reference -> take ownership).
	pub fn new(
		visibility: Option<AnnotationVisibility>,
		type_: JStr,
		values: LinkedHashMap<JStr, EncodedValue>,
	) -> JadxAnnotation {
		JadxAnnotation { visibility, type_, values }
	}

	/// Java `public String toString()`:
	/// `"Annotation{" + visibility + ", type=" + type + ", values=" + values + '}'`.
	/// `values` is concatenated through `AbstractMap.toString()`: `"{" + key=value entries joined
	/// by ", " + "}"`, `"{}"` when empty, entries in insertion order
	/// (`LinkedHashMap` iteration order).
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("Annotation{");
		// JAVA: string concatenation of a nullable enum renders "null" for null.
		match &self.visibility {
			Some(v) => sb.append(&v.to_jstring()),
			None => sb.append_str("null"),
		};
		sb.append_str(", type=");
		sb.append(&self.type_);
		sb.append_str(", values=");
		sb.append_char('{' as u16);
		for (i, (key, value)) in self.values.iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			sb.append(key);
			sb.append_char('=' as u16);
			sb.append(&value.to_jstring());
		}
		sb.append_char('}' as u16);
		sb.append_char('}' as u16);
		sb.build()
	}
}

jadx_java::java_object!(JadxAnnotation, "jadx.api.plugins.input.data.annotations.JadxAnnotation");

impl IAnnotation for JadxAnnotation {
	/// Java `public String getAnnotationClass() { return type; }`.
	fn get_annotation_class(&self) -> JStr {
		self.type_.clone()
	}

	/// Java `public AnnotationVisibility getVisibility() { return visibility; }`.
	/// `None` is Java's `null` (OWNERSHIP.tsv `JadxAnnotation.visibility`).
	fn get_visibility(&self) -> Option<AnnotationVisibility> {
		self.visibility
	}

	/// Java `public Map<String, EncodedValue> getValues() { return values; }`.
	/// Live view of the internal map.
	fn get_values(&self) -> &LinkedHashMap<JStr, EncodedValue> {
		&self.values
	}

	/// Java `getValues()` used as a mutable live view (callers mutate the returned map, e.g.
	/// `entry.setValue(...)` in ModVisitor.replaceConstsInAnnotationsAttr / replaceConstValue).
	fn get_values_mut(&mut self) -> &mut LinkedHashMap<JStr, EncodedValue> {
		&mut self.values
	}

	/// Java `Object.toString()` dispatched through an `IAnnotation` reference; delegates to the
	/// inherent `to_jstring` (inherent methods win path resolution, so this does not recurse).
	fn to_jstring(&self) -> JStr {
		JadxAnnotation::to_jstring(self)
	}
}

impl fmt::Display for JadxAnnotation {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
