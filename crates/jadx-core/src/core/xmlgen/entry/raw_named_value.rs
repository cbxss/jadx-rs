// Ported from jadx-core/src/main/java/jadx/core/xmlgen/entry/RawNamedValue.java

use crate::core::xmlgen::entry::raw_value::RawValue;
use crate::java::jstr::{JStr, JStrBuilder};

/// Java `RawNamedValue`: final `nameRef` / `rawValue` fields (OWNERSHIP.tsv: `i32`, and `RawValue`
/// by value). TYPES.tsv: scope `value`, equality `identity` (no `equals` override), so no
/// `PartialEq` here.
#[derive(Clone, Debug)]
pub struct RawNamedValue {
	/// OWNERSHIP.tsv: `RawNamedValue.nameRef`, `i32`, final.
	name_ref: i32,
	/// OWNERSHIP.tsv: `RawNamedValue.rawValue`, `RawValue`, final.
	raw_value: RawValue,
}

impl RawNamedValue {
	/// Java `public RawNamedValue(int nameRef, RawValue rawValue)`.
	pub fn new(name_ref: i32, raw_value: RawValue) -> RawNamedValue {
		RawNamedValue { name_ref, raw_value }
	}

	/// Java `getNameRef()`.
	pub fn get_name_ref(&self) -> i32 {
		self.name_ref
	}

	/// Java `getRawValue()`.
	pub fn get_raw_value(&self) -> &RawValue {
		&self.raw_value
	}

	/// Java `toString()`: `"RawNamedValue{nameRef=" + nameRef + ", rawValue=" + rawValue + '}'`.
	pub fn to_jstring(&self) -> JStr {
		let mut result = JStrBuilder::new();
		result.append_str("RawNamedValue{nameRef=");
		result.append_str(&self.name_ref.to_string());
		result.append_str(", rawValue=");
		result.append(&self.raw_value.to_jstring());
		result.append_str("}");
		result.build()
	}
}

crate::java_to_string_no_cx!(RawNamedValue);
