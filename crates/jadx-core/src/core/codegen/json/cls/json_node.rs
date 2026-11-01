// Ported from jadx-core/src/main/java/jadx/core/codegen/json/cls/JsonNode.java

//! Java `public class JsonNode` — base of `JsonClass`, `JsonField` and `JsonMethod`.
//!
//! PORTING.md v2.2 "Resolved questions" 2 and 5 (base class with subclasses): one struct with a
//! `kind: JsonNodeKind` field. The variants are the subclass simple names; each carries that
//! subclass's own data (defined in the subclass file: `json_class.rs`, `json_field.rs`,
//! `json_method.rs`). The base instance itself is `JsonNodeKind::JsonNode` (the class is
//! instantiable: it has an implicit default constructor).
//!
//! The base members below touch only the base fields, so none of them `match` on the kind.
//! Fields per OWNERSHIP.tsv: `name`, `alias`, `declaration` are `Option<JStr>` (default null);
//! `accessFlags` is `i32`.
//!
//! Serialization contract (Java `JsonCodeGen.GSON`, `GsonUtils.defaultGsonBuilder()` with
//! `FieldNamingPolicy.LOWER_CASE_WITH_DASHES`): the JSON writer is reflection-based, so the base
//! fields come out under the keys `name`, `alias`, `declaration` and `access-flags`. Null values
//! are omitted (`serializeNulls` is not set). Gson writes a subclass's own fields before the
//! superclass fields, so every subclass payload key precedes these four base keys. The writer
//! must keep that order.

use crate::java::JStr;

// Subclass payloads, defined in their own ported files (PORTING.md rule 5).
use crate::core::codegen::json::cls::json_class::JsonClassData;
use crate::core::codegen::json::cls::json_field::JsonFieldData;
use crate::core::codegen::json::cls::json_method::JsonMethodData;

/// Runtime class of a `JsonNode` value (Java: `JsonNode` or one of its subclasses).
///
/// JSON output (Gson, see the module docs): each variant's payload fields are written first, then
/// the base keys `name`, `alias`, `declaration`, `access-flags`. The payload types own their own
/// key names (`@SerializedName` in Java) in their subclass files.
pub enum JsonNodeKind {
	/// Java `JsonNode` itself.
	JsonNode,
	/// Java `JsonClass extends JsonNode`.
	JsonClass(JsonClassData),
	/// Java `JsonField extends JsonNode`.
	JsonField(JsonFieldData),
	/// Java `JsonMethod extends JsonNode`.
	JsonMethod(JsonMethodData),
}

/// Java `public class JsonNode`.
///
/// Gson mapping of the base fields (field order matches the Java declaration order, which is also
/// the order used for the base keys in the output): `name` → `name`, `alias` → `alias`,
/// `declaration` → `declaration`, `accessFlags` → `access-flags`. A `None` value is omitted from
/// the JSON. Subclass fields are written before these.
pub struct JsonNode {
	/// Runtime class (subclass payload lives in the kind variant).
	pub(crate) kind: JsonNodeKind,
	/// Java `private String name;` (JSON key `name`, omitted when null)
	name: Option<JStr>,
	/// Java `private String alias;` (JSON key `alias`, omitted when null)
	alias: Option<JStr>,
	/// Java `private String declaration;` (JSON key `declaration`, omitted when null)
	declaration: Option<JStr>,
	/// Java `private int accessFlags;` (JSON key `access-flags`)
	access_flags: i32,
}

impl JsonNode {
	/// Java implicit default constructor `public JsonNode()`, with the base kind.
	pub fn new() -> JsonNode {
		JsonNode::new_kind(JsonNodeKind::JsonNode)
	}

	/// Base-class constructor used by subclass constructors (Java `super()`): every field takes
	/// its Java default (`null` / `0`).
	pub(crate) fn new_kind(kind: JsonNodeKind) -> JsonNode {
		JsonNode {
			kind,
			name: None,
			alias: None,
			declaration: None,
			access_flags: 0,
		}
	}

	/// Java `public String getName()`.
	pub fn get_name(&self) -> Option<JStr> {
		self.name.clone()
	}

	/// Java `public void setName(String name)`.
	pub fn set_name(&mut self, name: Option<JStr>) {
		self.name = name;
	}

	/// Java `public String getAlias()`.
	pub fn get_alias(&self) -> Option<JStr> {
		self.alias.clone()
	}

	/// Java `public void setAlias(String alias)`.
	pub fn set_alias(&mut self, alias: Option<JStr>) {
		self.alias = alias;
	}

	/// Java `public String getDeclaration()`.
	pub fn get_declaration(&self) -> Option<JStr> {
		self.declaration.clone()
	}

	/// Java `public void setDeclaration(String declaration)`.
	pub fn set_declaration(&mut self, declaration: Option<JStr>) {
		self.declaration = declaration;
	}

	/// Java `public int getAccessFlags()`.
	pub fn get_access_flags(&self) -> i32 {
		self.access_flags
	}

	/// Java `public void setAccessFlags(int accessFlags)`.
	pub fn set_access_flags(&mut self, access_flags: i32) {
		self.access_flags = access_flags;
	}
}
