// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/attributes/types/SignatureAttr.java

use std::fmt;

use jadx_java::java::{JStr, JStrBuilder};

use crate::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use crate::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use crate::api::plugins::input::data::attributes::jadx_attr_type;
use crate::api::plugins::input::data::attributes::pinned_attribute::PinnedAttribute;

/// Java `public class SignatureAttr extends PinnedAttribute`.
///
/// Class with one `private final String signature` (OWNERSHIP.tsv: `Option<JStr>`): null when a
/// class file's Signature attribute has utf8 index 0 (`ConstPoolReader.getUtf8(0)`), or a dex
/// `dalvik/annotation/Signature` value is a single ENCODED_NULL (`extractSignature`); readers
/// (`SignatureParser.getSignature`) treat it as no signature. The superclass `PinnedAttribute` has no fields, so it adds nothing to the struct.
/// Stored as `AttrRef<SignatureAttr>` (TYPES.tsv: equality `identity`, no `equals`/`hashCode`
/// override, so no `PartialEq` is derived).
pub struct SignatureAttr {
	signature: Option<JStr>,
}

jadx_java::java_object!(SignatureAttr, "jadx.api.plugins.input.data.attributes.types.SignatureAttr");

impl SignatureAttr {
	/// Java `public SignatureAttr(String signature)`. Single constructor, so the name is `new`.
	pub fn new(signature: Option<JStr>) -> SignatureAttr {
		SignatureAttr { signature }
	}

	/// Java `public String getSignature()`.
	pub fn get_signature(&self) -> Option<&JStr> {
		self.signature.as_ref()
	}

	/// Java `public String toString()`: `"SIGNATURE: " + signature`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("SIGNATURE: ");
		sb.append_nullable(self.signature.as_ref());
		sb.build()
	}
}

impl IJadxAttribute for SignatureAttr {
	/// Java `public IJadxAttrType<? extends IJadxAttribute> getAttrType() { return JadxAttrType.SIGNATURE; }`.
	fn get_attr_type(&self) -> AttrTypeKey {
		*jadx_attr_type::SIGNATURE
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

impl fmt::Display for SignatureAttr {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	/// A null signature (class-file utf8 index 0) is kept; `toString` prints "null".
	#[test]
	fn null_signature_is_kept() {
		let attr = SignatureAttr::new(None);
		assert!(attr.get_signature().is_none());
		assert_eq!(attr.to_jstring(), "SIGNATURE: null");
	}
}
