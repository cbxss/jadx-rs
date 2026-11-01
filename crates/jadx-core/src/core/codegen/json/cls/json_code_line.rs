// Ported from jadx-core/src/main/java/jadx/core/codegen/json/cls/JsonCodeLine.java

use crate::java::reflect::{JField, Reflect, ToJValue};
use crate::java::JStr;

/// Plain JSON output value. TYPES.tsv: scope `value`, equality `identity` (no `equals` override,
/// so no `PartialEq`).
///
/// Gson wire contract (written by `JsonCodeGen.process`, `GSON.toJson` with
/// `FieldNamingPolicy.LOWER_CASE_WITH_DASHES`, pretty printing, no `serializeNulls`): the object
/// has the keys `code`, `offset`, `source-line`, in that order (Java declaration order; `sourceLine`
/// becomes `source-line`), and a null field is omitted entirely. The Rust field names are not the
/// wire names; the JSON writer must emit these keys.
#[derive(Debug)]
pub struct JsonCodeLine {
	/// OWNERSHIP.tsv: `Option<JStr>`, default null (not set in every constructor).
	code: Option<JStr>,
	/// OWNERSHIP.tsv: `Option<JStr>`, default null (not set in every constructor).
	offset: Option<JStr>,
	/// OWNERSHIP.tsv: `Option<i32>`, default null (`Integer`).
	source_line: Option<i32>,
}

impl JsonCodeLine {
	/// Java implicit no-arg constructor: all fields null.
	pub fn new() -> JsonCodeLine {
		JsonCodeLine {
			code: None,
			offset: None,
			source_line: None,
		}
	}

	pub fn get_code(&self) -> Option<JStr> {
		self.code.clone()
	}

	pub fn set_code(&mut self, code: JStr) {
		self.code = Some(code);
	}

	pub fn get_offset(&self) -> Option<JStr> {
		self.offset.clone()
	}

	pub fn set_offset(&mut self, offset: JStr) {
		self.offset = Some(offset);
	}

	pub fn get_source_line(&self) -> Option<i32> {
		self.source_line
	}

	/// `@Nullable Integer sourceLine`: `JsonCodeGen` passes `lineMapping.get(line)`, which may be null.
	pub fn set_source_line(&mut self, source_line: Option<i32>) {
		self.source_line = source_line;
	}
}

/// Gson's reflective walk of `JsonCodeLine` (Java declaration order; `ToJValue` comes from the
/// blanket `impl<T: Reflect> ToJValue for T`).
impl Reflect for JsonCodeLine {
	fn get_fields(&self) -> Vec<JField> {
		vec![
			JField { name: "code", annotations: &[], value: self.code.to_jvalue() },
			JField { name: "offset", annotations: &[], value: self.offset.to_jvalue() },
			JField { name: "sourceLine", annotations: &[], value: self.source_line.to_jvalue() },
		]
	}
}
