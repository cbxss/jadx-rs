// Ported from jadx-core/src/main/java/jadx/core/xmlgen/entry/RawValue.java

use crate::java::fmt::int_to_hex_string;
use crate::java::jstr::{JStr, JStrBuilder};

/// Java `RawValue`: final `dataType` / `data` fields (OWNERSHIP.tsv: `i32`, final). TYPES.tsv:
/// scope `value`, equality `identity` (no `equals` override), so no `PartialEq` here.
#[derive(Clone, Debug)]
pub struct RawValue {
	/// OWNERSHIP.tsv: `RawValue.dataType`, `i32`, final.
	data_type: i32,
	/// OWNERSHIP.tsv: `RawValue.data`, `i32`, final.
	data: i32,
}

impl RawValue {
	/// Java `public RawValue(int dataType, int data)`.
	pub fn new(data_type: i32, data: i32) -> RawValue {
		RawValue { data_type, data }
	}

	/// Java `getDataType()`.
	pub fn get_data_type(&self) -> i32 {
		self.data_type
	}

	/// Java `getData()`.
	pub fn get_data(&self) -> i32 {
		self.data
	}

	/// Java `toString()`: `"RawValue: type=0x" + Integer.toHexString(dataType) + ", value=" + data`.
	pub fn to_jstring(&self) -> JStr {
		let mut result = JStrBuilder::new();
		result.append_str("RawValue: type=0x");
		result.append_str(&int_to_hex_string(self.data_type));
		result.append_str(", value=");
		result.append_str(&self.data.to_string());
		result.build()
	}
}

crate::java_to_string_no_cx!(RawValue);
