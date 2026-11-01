// Ported from jadx-core/src/main/java/jadx/core/codegen/json/mapping/JsonFieldMapping.java

use crate::java::JStr;

/// Java `class JsonFieldMapping` (implicit public no-argument constructor).
///
/// TYPES.tsv: scope `value`, equality `identity`, so no `PartialEq` is derived.
/// Both fields are nullable (OWNERSHIP.tsv: default null, not set in every constructor).
///
/// `Clone` is an extra over Java (Java has no copy method on this class). It is kept because the
/// sibling `JsonClsMapping` derives `Clone` over `Vec<JsonFieldMapping>`; no Java path copies it.
#[derive(Debug, Clone, Default)]
pub struct JsonFieldMapping {
	name: Option<JStr>,
	alias: Option<JStr>,
}

impl JsonFieldMapping {
	/// Java's implicit public no-argument constructor.
	pub fn new() -> JsonFieldMapping {
		JsonFieldMapping::default()
	}

	/// Java `String getName()`.
	pub fn get_name(&self) -> Option<&JStr> {
		self.name.as_ref()
	}

	/// Java `void setName(String name)`.
	pub fn set_name(&mut self, name: Option<JStr>) {
		self.name = name;
	}

	/// Java `String getAlias()`.
	pub fn get_alias(&self) -> Option<&JStr> {
		self.alias.as_ref()
	}

	/// Java `void setAlias(String alias)`.
	pub fn set_alias(&mut self, alias: Option<JStr>) {
		self.alias = alias;
	}
}
