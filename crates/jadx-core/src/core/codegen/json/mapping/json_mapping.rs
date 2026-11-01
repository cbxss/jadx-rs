// Ported from jadx-core/src/main/java/jadx/core/codegen/json/mapping/JsonMapping.java

use crate::core::codegen::json::mapping::json_cls_mapping::JsonClsMapping;

/// Java `public class JsonMapping` (implicit default constructor; `classes` starts `null`).
///
/// TYPES.tsv: scope `value`, equality `identity` (Java declares no `equals`/`hashCode`).
/// OWNERSHIP.tsv: `classes` is `Option<Vec<JsonClsMapping>>` (default null, set by the setter).
#[derive(Debug, Default)]
pub struct JsonMapping {
	/// Java `private List<JsonClsMapping> classes`.
	classes: Option<Vec<JsonClsMapping>>,
}

impl JsonMapping {
	/// Java implicit default constructor.
	pub fn new() -> JsonMapping {
		JsonMapping::default()
	}

	/// Java `public List<JsonClsMapping> getClasses()`.
	/// `None` is Java's `null`.
	pub fn get_classes(&self) -> Option<&[JsonClsMapping]> {
		self.classes.as_deref()
	}

	/// Java `public void setClasses(List<JsonClsMapping> classes)`: stores the list by reference
	/// (ownership moves in).
	pub fn set_classes(&mut self, classes: Vec<JsonClsMapping>) {
		self.classes = Some(classes);
	}

	/// Mutable twin of `getClasses()` for Java callers that call `add` on the returned list
	/// (`JsonMappingGen`). `None` is Java's `null` (the caller's `add` would NPE).
	pub fn get_classes_mut(&mut self) -> Option<&mut Vec<JsonClsMapping>> {
		self.classes.as_mut()
	}
}
