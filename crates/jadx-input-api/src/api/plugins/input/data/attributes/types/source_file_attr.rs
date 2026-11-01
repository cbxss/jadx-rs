// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/attributes/types/SourceFileAttr.java

use std::fmt;

use jadx_java::java::{JStr, JStrBuilder};

use crate::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use crate::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use crate::api::plugins::input::data::attributes::jadx_attr_type;
use crate::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

/// Java `public class SourceFileAttr extends PinnedAttribute`.
///
/// Class with one `private final String fileName` (OWNERSHIP.tsv: non-null, so `JStr`, not
/// `Option`). The superclass `PinnedAttribute` has no fields, so it adds nothing to the struct.
/// Stored as `AttrRef<SourceFileAttr>` (TYPES.tsv: equality `identity`, no `equals`/`hashCode`
/// override, so no `PartialEq` is derived).
pub struct SourceFileAttr {
	file_name: JStr,
}

jadx_java::java_object!(SourceFileAttr, "jadx.api.plugins.input.data.attributes.types.SourceFileAttr");

impl SourceFileAttr {
	/// Java `public SourceFileAttr(String fileName)`. Single constructor, so the name is `new`.
	pub fn new(file_name: JStr) -> SourceFileAttr {
		SourceFileAttr { file_name }
	}

	/// Java `public String getFileName()`.
	pub fn get_file_name(&self) -> &JStr {
		&self.file_name
	}

	/// Java `public String toString()`: `"SOURCE:" + fileName`.
	///
	/// `fileName` is non-null in the table, so no `"null"` branch is needed.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("SOURCE:");
		sb.append(&self.file_name);
		sb.build()
	}
}

impl IJadxAttribute for SourceFileAttr {
	/// Java `public IJadxAttrType<SourceFileAttr> getAttrType() { return JadxAttrType.SOURCE_FILE; }`.
	fn get_attr_type(&self) -> AttrTypeKey {
		*jadx_attr_type::SOURCE_FILE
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

impl fmt::Display for SourceFileAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
