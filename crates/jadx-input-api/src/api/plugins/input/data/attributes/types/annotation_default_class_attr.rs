// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/attributes/types/AnnotationDefaultClassAttr.java

use std::fmt;

use jadx_java::java::util::LinkedHashMap;
use jadx_java::java::{JStr, JStrBuilder};

use crate::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use crate::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use crate::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use crate::api::plugins::input::data::attributes::jadx_attr_type;
use crate::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

/// Java `public class AnnotationDefaultClassAttr extends PinnedAttribute`.
///
/// Class with one `private final Map<String, EncodedValue> values` (OWNERSHIP.tsv: `Map<String,
/// EncodedValue>`, Rust `java_util::LinkedHashMap<JStr, EncodedValue>`, so `java::util::LinkedHashMap`;
/// the map comes from `defAnnotation.getValues()`, a `LinkedHashMap` built by AnnotationsParser). The map
/// is non-null, so it is not `Option`. The superclass `PinnedAttribute` has no fields, so it adds
/// nothing to the struct. Stored as `AttrRef<AnnotationDefaultClassAttr>` (TYPES.tsv: equality
/// `identity`, no `equals`/`hashCode` override, so no `PartialEq` is derived).
pub struct AnnotationDefaultClassAttr {
	values: LinkedHashMap<JStr, EncodedValue>,
}

jadx_java::java_object!(AnnotationDefaultClassAttr, "jadx.api.plugins.input.data.attributes.types.AnnotationDefaultClassAttr");

impl AnnotationDefaultClassAttr {
	/// Java `public AnnotationDefaultClassAttr(Map<String, EncodedValue> values)`. Single
	/// constructor, so the name is `new`. The map is taken by value, as the Java field is only
	/// assigned from the parameter.
	pub fn new(values: LinkedHashMap<JStr, EncodedValue>) -> AnnotationDefaultClassAttr {
		AnnotationDefaultClassAttr { values }
	}

	/// Java `public Map<String, EncodedValue> getValues()`: the internal map (live view), returned
	/// by reference (PORTING.md "getter returning an internal list").
	pub fn get_values(&self) -> &LinkedHashMap<JStr, EncodedValue> {
		&self.values
	}

	/// Java `public String toString()`: `"ANNOTATION_DEFAULT_CLASS: " + values`, where `values` is
	/// concatenated through `AbstractMap.toString()`: `"{" + key=value entries joined by ", " +
	/// "}"`, with `"{}"` for an empty map. Entries iterate in insertion order, as Java's
	/// `LinkedHashMap` does. Keys are `String`s and values are non-null `EncodedValue`s (the dex input never
	/// puts a null value), so each entry's `toString` is used directly, with no `"null"` branch.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("ANNOTATION_DEFAULT_CLASS: ");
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
		sb.build()
	}
}

impl IJadxAttribute for AnnotationDefaultClassAttr {
	/// Java `public IJadxAttrType<? extends IJadxAttribute> getAttrType() { return
	/// JadxAttrType.ANNOTATION_DEFAULT_CLASS; }`.
	fn get_attr_type(&self) -> AttrTypeKey {
		*jadx_attr_type::ANNOTATION_DEFAULT_CLASS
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

impl fmt::Display for AnnotationDefaultClassAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
