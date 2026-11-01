// Ported from jadx-core/src/main/java/jadx/core/codegen/json/cls/JsonMethod.java

//! Java `public class JsonMethod extends JsonNode`.
//!
//! PORTING.md v2.2 "Resolved questions" 2 and 5: the base `JsonNode` holds a `kind: JsonNodeKind`
//! whose `JsonMethod(JsonMethodData)` variant carries this subclass's own fields. This file holds
//! the subclass payload (`JsonMethodData`), the subclass constructor (`JsonMethod::new() ->
//! JsonNode`, Java's implicit default constructor plus `super()`), and the subclass accessors as
//! associated functions taking the base (`this: &JsonNode`). A JsonMethod value is therefore a
//! `JsonNode` whose kind is `JsonNodeKind::JsonMethod`; `JsonMethod` itself is only the namespace
//! that holds the subclass members.
//!
//! Java field types per OWNERSHIP.tsv: `signature`, `returnType`, `offset` are `Option<JStr>`
//! (default null); `arguments` is `Option<Vec<JStr>>`; `lines` is `Option<Vec<JsonCodeLine>>`.

use crate::core::codegen::json::cls::json_code_line::JsonCodeLine;
use crate::core::codegen::json::cls::json_node::{JsonNode, JsonNodeKind};
use crate::java::reflect::{JField, ToJValue};
use crate::java::JStr;

/// Subclass payload of a `JsonMethod` (its own fields, the rest are on `JsonNode`).
pub struct JsonMethodData {
	/// Java `private String signature;`
	signature: Option<JStr>,
	/// Java `private String returnType;`
	return_type: Option<JStr>,
	/// Java `private List<String> arguments;`
	arguments: Option<Vec<JStr>>,
	/// Java `private List<JsonCodeLine> lines;`
	lines: Option<Vec<JsonCodeLine>>,
	/// Java `private String offset;`
	offset: Option<JStr>,
}

/// Namespace for the Java `JsonMethod` members. Values are `JsonNode`s with kind
/// `JsonNodeKind::JsonMethod(JsonMethodData)`.
pub struct JsonMethod;

impl JsonMethod {
	/// Java implicit default constructor `public JsonMethod()`: all fields null, base `JsonNode`
	/// via `super()`.
	pub fn new() -> JsonNode {
		JsonNode::new_kind(JsonNodeKind::JsonMethod(JsonMethodData {
			signature: None,
			return_type: None,
			arguments: None,
			lines: None,
			offset: None,
		}))
	}

	/// Java implicit cast `(JsonMethod) this` for the subclass accessors: the value must be a
	/// `JsonMethod`, otherwise the Java cast would throw.
	fn data(this: &JsonNode) -> &JsonMethodData {
		match &this.kind {
			JsonNodeKind::JsonMethod(d) => d,
			_ => panic!("ClassCastException: JsonNode is not a JsonMethod"),
		}
	}

	/// Mutable counterpart of [`JsonMethod::data`] for the setters.
	fn data_mut(this: &mut JsonNode) -> &mut JsonMethodData {
		match &mut this.kind {
			JsonNodeKind::JsonMethod(d) => d,
			_ => panic!("ClassCastException: JsonNode is not a JsonMethod"),
		}
	}

	/// Java `public String getSignature()`.
	pub fn get_signature(this: &JsonNode) -> Option<JStr> {
		JsonMethod::data(this).signature.clone()
	}

	/// Java `public void setSignature(String signature)`.
	pub fn set_signature(this: &mut JsonNode, signature: Option<JStr>) {
		JsonMethod::data_mut(this).signature = signature;
	}

	/// Java `public String getReturnType()`.
	pub fn get_return_type(this: &JsonNode) -> Option<JStr> {
		JsonMethod::data(this).return_type.clone()
	}

	/// Java `public void setReturnType(String returnType)`.
	pub fn set_return_type(this: &mut JsonNode, return_type: Option<JStr>) {
		JsonMethod::data_mut(this).return_type = return_type;
	}

	/// Java `public List<String> getArguments()`: live view of the stored list (may be null).
	pub fn get_arguments(this: &JsonNode) -> Option<&[JStr]> {
		JsonMethod::data(this).arguments.as_deref()
	}

	/// Java `public void setArguments(List<String> arguments)`: the list is stored by reference
	/// in Java, so it is taken by ownership here.
	pub fn set_arguments(this: &mut JsonNode, arguments: Option<Vec<JStr>>) {
		JsonMethod::data_mut(this).arguments = arguments;
	}

	/// Java `public List<JsonCodeLine> getLines()`: live view of the stored list (may be null).
	pub fn get_lines(this: &JsonNode) -> Option<&[JsonCodeLine]> {
		JsonMethod::data(this).lines.as_deref()
	}

	/// Java `public void setLines(List<JsonCodeLine> lines)`: taken by ownership (stored by
	/// reference in Java).
	pub fn set_lines(this: &mut JsonNode, lines: Option<Vec<JsonCodeLine>>) {
		JsonMethod::data_mut(this).lines = lines;
	}

	/// Java `public String getOffset()`.
	pub fn get_offset(this: &JsonNode) -> Option<JStr> {
		JsonMethod::data(this).offset.clone()
	}

	/// Java `public void setOffset(String offset)`.
	pub fn set_offset(this: &mut JsonNode, offset: Option<JStr>) {
		JsonMethod::data_mut(this).offset = offset;
	}
}

impl JsonMethodData {
	/// Reflective view of the `JsonMethod` own fields (Gson `getDeclaredFields` order, Java
	/// declaration order); no `@SerializedName` here. The base `JsonNode` fields follow them.
	pub(crate) fn reflect_fields(&self) -> Vec<JField> {
		vec![
			JField { name: "signature", annotations: &[], value: self.signature.to_jvalue() },
			JField { name: "returnType", annotations: &[], value: self.return_type.to_jvalue() },
			JField { name: "arguments", annotations: &[], value: self.arguments.to_jvalue() },
			JField { name: "lines", annotations: &[], value: self.lines.to_jvalue() },
			JField { name: "offset", annotations: &[], value: self.offset.to_jvalue() },
		]
	}
}
