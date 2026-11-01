// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/attributes/types/AnnotationDefaultAttr.java

use std::fmt;

use jadx_java::java::{JStr, JStrBuilder};

use crate::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use crate::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use crate::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use crate::api::plugins::input::data::attributes::jadx_attr_type;
use crate::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

/// Java `public class AnnotationDefaultAttr extends PinnedAttribute`.
///
/// Class with one `private final EncodedValue value` (OWNERSHIP.tsv: final, non-null, owner scope
/// `pinned-attr`, Rust type `EncodedValue`, so held by value, not `Option`). The superclass
/// `PinnedAttribute` has no fields, so it adds nothing to the struct. Stored as
/// `AttrRef<AnnotationDefaultAttr>` (TYPES.tsv: equality `identity`, no `equals`/`hashCode`
/// override, so no `PartialEq` is derived).
pub struct AnnotationDefaultAttr {
	value: EncodedValue,
}

jadx_java::java_object!(AnnotationDefaultAttr, "jadx.api.plugins.input.data.attributes.types.AnnotationDefaultAttr");

impl AnnotationDefaultAttr {
	/// Java `public AnnotationDefaultAttr(EncodedValue value)`. Single constructor, so the name is
	/// `new`.
	pub fn new(value: EncodedValue) -> AnnotationDefaultAttr {
		AnnotationDefaultAttr { value }
	}

	/// Java `public EncodedValue getValue()`.
	pub fn get_value(&self) -> &EncodedValue {
		&self.value
	}

	/// Java `public String toString()`: `"ANNOTATION_DEFAULT: " + value`.
	///
	/// `value` is non-null in the table, so no `"null"` branch is needed. The concatenation calls
	/// `EncodedValue.toString()`, ported as `to_jstring`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("ANNOTATION_DEFAULT: ");
		sb.append(&self.value.to_jstring());
		sb.build()
	}
}

impl IJadxAttribute for AnnotationDefaultAttr {
	/// Java `public IJadxAttrType<? extends IJadxAttribute> getAttrType() { return JadxAttrType.ANNOTATION_DEFAULT; }`.
	fn get_attr_type(&self) -> AttrTypeKey {
		*jadx_attr_type::ANNOTATION_DEFAULT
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

impl fmt::Display for AnnotationDefaultAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
