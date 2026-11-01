// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/annotations/IAnnotation.java

use jadx_java::java::util::LinkedHashMap;
use jadx_java::java::JStr;
use jadx_java::java::object::JavaObject;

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
/// `getValues()` returns the implementor's internal map (live view) ->
/// `&LinkedHashMap<JStr, EncodedValue>` (OWNERSHIP.tsv `JadxAnnotation.values`: every Java producer
/// builds `new LinkedHashMap<>` — AnnotationsParser.java:147, JavaAnnotationsAttr.java:51 — and
/// AnnotationGen iterates in insertion order).
///
/// `toString()` is not declared by `IAnnotation.java`, but Java's virtual `Object.toString()` on an
/// `IAnnotation` reaches output (`EncodedValue.toString()` for `ENCODED_ANNOTATION`,
/// `AnnotationsAttr.toString()` over its map values), so the trait exposes it as `to_jstring`.
/// Supertrait `JavaObject` per PORTING.md "Identity hash and class names" (erased values, rule 17a
/// pattern as in `IJadxAttribute`): `AnnotationGen.java:194` prints `value.getClass()` of an
/// `EncodedValue` holding this object, so the concrete Java class name must be reachable. Each
/// implementor writes its own `java_object!` line.
pub trait IAnnotation: JavaObject + Send + Sync {
	/// Java `String getAnnotationClass()`: annotation type descriptor (`JStr` = Java `String`).
	fn get_annotation_class(&self) -> JStr;

	/// Java `AnnotationVisibility getVisibility()`.
	///
	/// `None` is Java's `null`: nested (encoded) annotations are parsed with `readVisibility=false`
	/// (AnnotationsParser.java:140-153), so their visibility is a real null. OWNERSHIP.tsv
	/// `JadxAnnotation.visibility` -> `Option<AnnotationVisibility>`; callers compare
	/// `== Some(AnnotationVisibility::SYSTEM)` (resolved question 14c).
	fn get_visibility(&self) -> Option<AnnotationVisibility>;

	/// Java `Map<String, EncodedValue> getValues()`: element name -> value.
	fn get_values(&self) -> &LinkedHashMap<JStr, EncodedValue>;

	/// Mutable twin of `get_values` (same Java `getValues()`): Java callers mutate the returned
	/// live view (ModVisitor.replaceConstsInAnnotationsAttr / replaceConstValue call
	/// `entry.setValue(...)` on `annotation.getValues().entrySet()`), so `&mut` access is needed.
	fn get_values_mut(&mut self) -> &mut LinkedHashMap<JStr, EncodedValue>;

	/// Java `default @Nullable EncodedValue getDefaultValue()`: `getValues().get("value")`.
	///
	/// `None` is Java's `null` (no element named `value`). Default method: implementors inherit it.
	fn get_default_value(&self) -> Option<&EncodedValue> {
		self.get_values().get(&JStr::from("value"))
	}

	/// Java `toString()` of the implementor (virtual `Object.toString()`; not declared in
	/// `IAnnotation.java`). Needed because callers print an `IAnnotation` with `+`/`toString()`
	/// (EncodedValue.java:62, AnnotationsAttr.toString). `JavaToString` (`ir::context`) is in
	/// jadx-core and `jadx-input-api` cannot name it, so this is a cx-free method.
	///
	/// Implementors' text:
	/// - `JadxAnnotation`: `"Annotation{" + visibility + ", type=" + type + ", values=" + values + '}'`.
	///
	/// Plugin implementors outside the Rust tree: Java's default `Object.toString()` prints
	/// `ClassName@hash`, which Rust cannot reproduce; a plugin must print its own text here.
	/// Recorded in `DIVERGENCES.md` (to add).
	fn to_jstring(&self) -> JStr;
}
