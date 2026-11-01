// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/annotations/IAnnotation.java

use jadx_java::java::util::HashMap;
use jadx_java::java::JStr;

use crate::api::plugins::input::data::annotations::annotation_visibility::AnnotationVisibility;
use crate::api::plugins::input::data::annotations::encoded_value::EncodedValue;

/// Java `public interface IAnnotation`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity`, implementor `JadxAnnotation`, Rust column empty.
/// Per PORTING.md "Handles the tables leave implicit" (item 9), an identity-equality interface with
/// an empty Rust column is held as `Shared<dyn IAnnotation>`; this file defines only the trait.
/// Identity is not overridden here: `equals`/`hashCode` are Object identity, so there is no
/// `java_equals`/`JavaHash` for the trait.
///
/// No fields and no constants. None of the members is overloaded in OVERLOADS.tsv, so each keeps
/// its plain snake_case name. No `cx`/`root` is needed: these are input-API data accessors.
///
/// `getValues()` returns the implementor's internal map (live view) -> `&HashMap<JStr, EncodedValue>`
/// (OWNERSHIP.tsv `JadxAnnotation.values`).
///
/// `toString()` is not declared by `IAnnotation.java`; no member is added for it.
pub trait IAnnotation {
	/// Java `String getAnnotationClass()`: annotation type descriptor (`JStr` = Java `String`).
	fn get_annotation_class(&self) -> JStr;

	/// Java `AnnotationVisibility getVisibility()`.
	fn get_visibility(&self) -> AnnotationVisibility;

	/// Java `Map<String, EncodedValue> getValues()`: element name -> value.
	fn get_values(&self) -> &HashMap<JStr, EncodedValue>;

	/// Java `default @Nullable EncodedValue getDefaultValue()`: `getValues().get("value")`.
	///
	/// `None` is Java's `null` (no element named `value`). Default method: implementors inherit it.
	fn get_default_value(&self) -> Option<&EncodedValue> {
		self.get_values().get(&JStr::from("value"))
	}
}
