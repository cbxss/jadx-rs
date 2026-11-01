// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/attributes/types/SourceFileAttr.java

use std::fmt;

use jadx_java::java::{JStr, JStrBuilder};

use crate::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use crate::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use crate::api::plugins::input::data::attributes::jadx_attr_type;
use crate::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

/// Java `public class SourceFileAttr extends PinnedAttribute`.
///
/// Class with one `private final String fileName`. It is a real, observed null
/// (overrides.tsv row: `JavaSourceFileAttr.reader()` passes `ConstPoolReader.getUtf8(0)`, which
/// returns null; `toString()` renders it as `"SOURCE:null"` and core consumers receive it), so it
/// is `Option<JStr>` end to end (PORTING.md rule 3c). The superclass `PinnedAttribute` has no
/// fields, so it adds nothing to the struct.
/// Stored as `AttrRef<SourceFileAttr>` (TYPES.tsv: equality `identity`, no `equals`/`hashCode`
/// override, so no `PartialEq` is derived).
pub struct SourceFileAttr {
	file_name: Option<JStr>,
}

jadx_java::java_object!(SourceFileAttr, "jadx.api.plugins.input.data.attributes.types.SourceFileAttr");

impl SourceFileAttr {
	/// Java `public SourceFileAttr(String fileName)`. Single constructor, so the name is `new`.
	pub fn new(file_name: Option<JStr>) -> SourceFileAttr {
		SourceFileAttr { file_name }
	}

	/// Java `public String getFileName()`. Returns the stored value unchanged, which may be null.
	pub fn get_file_name(&self) -> Option<&JStr> {
		self.file_name.as_ref()
	}

	/// Java `public String toString()`: `"SOURCE:" + fileName` (a null `fileName` renders as
	/// `"null"`).
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("SOURCE:");
		sb.append_nullable(self.file_name.as_ref());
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
