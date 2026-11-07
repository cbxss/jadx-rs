// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/attributes/types/ExceptionsAttr.java

use std::fmt;

use jadx_java::java::{JStr, JStrBuilder};

use crate::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use crate::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use crate::api::plugins::input::data::attributes::jadx_attr_type;
use crate::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

/// Java `public class ExceptionsAttr extends PinnedAttribute`.
///
/// Class with one `private final List<String> list` (OWNERSHIP.tsv: `Vec<Option<JStr>>`, the
/// caller's list is taken by value). An element is null when a dex `dalvik/annotation/Throws`
/// array holds an ENCODED_NULL (`DexAnnotationsConvert`, `(String) null`); consumers that parse it
/// throw there. The superclass `PinnedAttribute` has no fields, so it adds nothing to the
/// struct. Stored as `AttrRef<ExceptionsAttr>` (TYPES.tsv: equality `identity`, no `equals` /
/// `hashCode` override, so no `PartialEq` is derived).
pub struct ExceptionsAttr {
	list: Vec<Option<JStr>>,
}

jadx_java::java_object!(ExceptionsAttr, "jadx.api.plugins.input.data.attributes.types.ExceptionsAttr");

impl ExceptionsAttr {
	/// Java `public ExceptionsAttr(List<String> list)`. Single constructor, so the name is `new`.
	pub fn new(list: Vec<Option<JStr>>) -> ExceptionsAttr {
		ExceptionsAttr { list }
	}

	/// Java `public List<String> getList()`: the internal list (live view), returned as a slice
	/// (PORTING.md rule 6 / getters returning an internal list).
	pub fn get_list(&self) -> &[Option<JStr>] {
		&self.list
	}

	/// Java `public String toString()`: `"EXCEPTIONS:" + list`, where `list` is concatenated through
	/// `AbstractCollection.toString()`: `"[" + elements joined by ", " + "]"`. The elements are
	/// `String`s, so each one is appended as-is, a null one as `"null"`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("EXCEPTIONS:");
		sb.append_char('[' as u16);
		for (i, exc) in self.list.iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			sb.append_nullable(exc.as_ref());
		}
		sb.append_char(']' as u16);
		sb.build()
	}
}

impl IJadxAttribute for ExceptionsAttr {
	/// Java `public IJadxAttrType<ExceptionsAttr> getAttrType() { return JadxAttrType.EXCEPTIONS; }`.
	fn get_attr_type(&self) -> AttrTypeKey {
		*jadx_attr_type::EXCEPTIONS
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

impl fmt::Display for ExceptionsAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// A null entry (dex Throws array element ENCODED_NULL) is kept; `toString` prints "null".
	#[test]
	fn null_entry_is_kept() {
		let attr = ExceptionsAttr::new(vec![Some(JStr::from("La/B;")), None]);
		assert_eq!(attr.get_list().len(), 2);
		assert_eq!(attr.to_jstring(), "EXCEPTIONS:[La/B;, null]");
	}
}
