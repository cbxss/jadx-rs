// Ported from jadx-core/src/main/java/jadx/core/codegen/json/mapping/JsonClsMapping.java

use crate::core::codegen::json::mapping::json_field_mapping::JsonFieldMapping;
use crate::core::codegen::json::mapping::json_mth_mapping::JsonMthMapping;
use crate::java::JStr;

/// Java `public class JsonClsMapping` (implicit default constructor; every field starts `null`
/// or `false`).
///
/// TYPES.tsv: scope `value`, equality `identity` (Java declares no `equals`/`hashCode`).
/// OWNERSHIP.tsv: `name`, `alias`, `json`, `topClass` are `Option<JStr>`; `inner` is `bool`;
/// `fields` and `methods` are `Option<Vec<..>>` (default `null`, set by setters).
#[derive(Debug, Clone, Default)]
pub struct JsonClsMapping {
	/// Java `private String name`.
	name: Option<JStr>,
	/// Java `private String alias`.
	alias: Option<JStr>,
	/// Java `private String json`.
	json: Option<JStr>,
	/// Java `private boolean inner`.
	inner: bool,
	/// Java `private String topClass`.
	top_class: Option<JStr>,
	/// Java `private List<JsonFieldMapping> fields`.
	fields: Option<Vec<JsonFieldMapping>>,
	/// Java `private List<JsonMthMapping> methods`.
	methods: Option<Vec<JsonMthMapping>>,
}

impl JsonClsMapping {
	/// Java implicit default constructor.
	pub fn new() -> JsonClsMapping {
		JsonClsMapping::default()
	}

	/// Java `public String getName()`.
	pub fn get_name(&self) -> Option<&JStr> {
		self.name.as_ref()
	}

	/// Java `public void setName(String name)`.
	pub fn set_name(&mut self, name: Option<JStr>) {
		self.name = name;
	}

	/// Java `public String getAlias()`.
	pub fn get_alias(&self) -> Option<&JStr> {
		self.alias.as_ref()
	}

	/// Java `public void setAlias(String alias)`.
	pub fn set_alias(&mut self, alias: Option<JStr>) {
		self.alias = alias;
	}

	/// Java `public String getJson()`.
	pub fn get_json(&self) -> Option<&JStr> {
		self.json.as_ref()
	}

	/// Java `public void setJson(String json)`.
	pub fn set_json(&mut self, json: Option<JStr>) {
		self.json = json;
	}

	/// Java `public boolean isInner()`.
	pub fn is_inner(&self) -> bool {
		self.inner
	}

	/// Java `public void setInner(boolean inner)`.
	pub fn set_inner(&mut self, inner: bool) {
		self.inner = inner;
	}

	/// Java `public String getTopClass()`.
	pub fn get_top_class(&self) -> Option<&JStr> {
		self.top_class.as_ref()
	}

	/// Java `public void setTopClass(String topClass)`.
	pub fn set_top_class(&mut self, top_class: Option<JStr>) {
		self.top_class = top_class;
	}

	/// Java `public List<JsonFieldMapping> getFields()`.
	/// `None` is Java's `null`.
	pub fn get_fields(&self) -> Option<&[JsonFieldMapping]> {
		self.fields.as_deref()
	}

	/// Java `public void setFields(List<JsonFieldMapping> fields)`: stores the list by reference
	/// (ownership moves in).
	pub fn set_fields(&mut self, fields: Option<Vec<JsonFieldMapping>>) {
		self.fields = fields;
	}

	/// Mutable twin of `getFields()` for Java callers that call `add` on the returned list
	/// (`JsonMappingGen.addFields`). `None` is Java's `null` (the caller's `add` would NPE).
	pub fn get_fields_mut(&mut self) -> Option<&mut Vec<JsonFieldMapping>> {
		self.fields.as_mut()
	}

	/// Java `public List<JsonMthMapping> getMethods()`.
	/// `None` is Java's `null`.
	pub fn get_methods(&self) -> Option<&[JsonMthMapping]> {
		self.methods.as_deref()
	}

	/// Java `public void setMethods(List<JsonMthMapping> methods)`: stores the list by reference
	/// (ownership moves in).
	pub fn set_methods(&mut self, methods: Option<Vec<JsonMthMapping>>) {
		self.methods = methods;
	}

	/// Mutable twin of `getMethods()` for Java callers that call `add` on the returned list
	/// (`JsonMappingGen.addMethods`). `None` is Java's `null` (the caller's `add` would NPE).
	pub fn get_methods_mut(&mut self) -> Option<&mut Vec<JsonMthMapping>> {
		self.methods.as_mut()
	}
}
