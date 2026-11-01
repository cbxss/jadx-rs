// Ported from jadx-core/src/main/java/jadx/core/codegen/json/mapping/JsonMthMapping.java

use crate::java::jstr::JStr;

/// Java `public class JsonMthMapping` (implicit default constructor; all fields start `null`).
///
/// TYPES.tsv: scope `value`, equality `identity` (Java declares no `equals`/`hashCode`).
/// OWNERSHIP.tsv: every field is `Option<JStr>` (default `null`, set by setters only).
#[derive(Debug, Clone, Default)]
pub struct JsonMthMapping {
	/// Java `private String signature`.
	signature: Option<JStr>,
	/// Java `private String name`.
	name: Option<JStr>,
	/// Java `private String alias`.
	alias: Option<JStr>,
	/// Java `private String offset`.
	offset: Option<JStr>,
}

impl JsonMthMapping {
	/// Java implicit default constructor.
	pub fn new() -> JsonMthMapping {
		JsonMthMapping::default()
	}

	/// Java `public String getSignature()`.
	pub fn get_signature(&self) -> Option<&JStr> {
		self.signature.as_ref()
	}

	/// Java `public void setSignature(String signature)`.
	pub fn set_signature(&mut self, signature: Option<JStr>) {
		self.signature = signature;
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

	/// Java `public String getOffset()`.
	pub fn get_offset(&self) -> Option<&JStr> {
		self.offset.as_ref()
	}

	/// Java `public void setOffset(String offset)`.
	pub fn set_offset(&mut self, offset: Option<JStr>) {
		self.offset = offset;
	}
}
