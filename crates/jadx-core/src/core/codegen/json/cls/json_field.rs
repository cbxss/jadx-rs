// Ported from jadx-core/src/main/java/jadx/core/codegen/json/cls/JsonField.java

//! Java `public class JsonField extends JsonNode`.
//!
//! PORTING.md v2.2 "Resolved questions" 2 and 5: the subclass constructor and its payload live in
//! this file; the base `JsonNode` (json_node.rs) holds `kind: JsonNodeKind::JsonField(JsonFieldData)`.
//! The subclass has no methods of its own (its only member is the package-private field `type`,
//! with no accessors), and its implicit default constructor is the only constructor.

use crate::core::codegen::json::cls::json_node::{JsonNode, JsonNodeKind};
use crate::java::reflect::{JField, ToJValue};
use crate::java::JStr;

/// Subclass payload of `JsonField` (Java instance fields that are not in `JsonNode`).
pub struct JsonFieldData {
	/// Java `String type;` (package-private, no accessors).
	/// OWNERSHIP.tsv: `Option<JStr>`, default null (not set in every constructor).
	/// Java never reads or writes this field anywhere in jadx (only `JsonClass` has its own
	/// `type`), so it stays `None` for every `JsonField`.
	pub(crate) type_: Option<JStr>,
}

/// Java `public class JsonField extends JsonNode`.
pub struct JsonField;

impl JsonField {
	/// Java implicit default constructor `public JsonField()`: `super()` then `type` stays null.
	pub fn new() -> JsonNode {
		JsonNode::new_kind(JsonNodeKind::JsonField(JsonFieldData { type_: None }))
	}
}

impl JsonFieldData {
	/// Reflective view of the `JsonField` own fields (Gson `getDeclaredFields` order): the
	/// package-private `type` (non-transient, so Gson lists it; always null, so omitted on output).
	pub(crate) fn reflect_fields(&self) -> Vec<JField> {
		vec![JField { name: "type", annotations: &[], value: self.type_.to_jvalue() }]
	}
}
