// Ported from jadx-core/src/main/java/jadx/core/codegen/json/cls/JsonClass.java

//! Java `public class JsonClass extends JsonNode`.
//!
//! PORTING.md v2.2 "Resolved questions" 2 and 5: the base `JsonNode` (json_node.rs) holds a
//! `kind: JsonNodeKind` whose `JsonClass(JsonClassData)` variant carries this subclass's own
//! fields. This file holds the subclass payload (`JsonClassData`), the subclass constructor
//! (`JsonClass::new() -> JsonNode`, Java's implicit default constructor plus `super()`), and the
//! subclass accessors as associated functions taking the base (`this: &JsonNode`). A JsonClass
//! value is therefore a `JsonNode` whose kind is `JsonNodeKind::JsonClass`; `JsonClass` itself is
//! only the namespace that holds the subclass members.
//!
//! Field types per OWNERSHIP.tsv: `pkg`, `type`, `superClass`, `dex` are `Option<JStr>`;
//! `interfaces`, `imports` are `Option<Vec<JStr>>`; `fields`, `methods`, `innerClasses` are lists
//! of `JsonField` / `JsonMethod` / `JsonClass` values, which in Rust are all `JsonNode` values of
//! the matching kind, so they are `Option<Vec<JsonNode>>`.
//!
//! Gson output contract (JsonCodeGen.java:40-43 + 57, `GSON.toJson(jsonCls)` with
//! `FieldNamingPolicy.LOWER_CASE_WITH_DASHES`; there is no serializer here yet, so whoever writes
//! it must reproduce this): keys are `pkg` -> "package", `superClass` -> "extends",
//! `interfaces` -> "implements" (`@SerializedName`), `innerClasses` -> "inner-classes" (naming
//! policy); `type`, `dex`, `fields`, `methods`, `imports` keep their names. Order is the subclass
//! fields in declaration order (package, type, extends, implements, dex, fields, methods,
//! inner-classes, imports), then the `JsonNode` base fields (name, alias, declaration,
//! access-flags). Null (`None`) fields are omitted (serializeNulls off); an empty list prints as
//! `[]`; nested nodes recurse with the same rules. Keep the field declaration order below as is.

use crate::core::codegen::json::cls::json_node::{JsonNode, JsonNodeKind};
use crate::java::reflect::{Annotation, JField, ToJValue};
use crate::java::JStr;

/// Subclass payload of a `JsonClass` (its own fields; the rest are on `JsonNode`).
pub struct JsonClassData {
	/// Java `@SerializedName("package") private String pkg;`
	pkg: Option<JStr>,
	/// Java `private String type; // class, interface, enum`
	type_: Option<JStr>,
	/// Java `@SerializedName("extends") private String superClass;`
	super_class: Option<JStr>,
	/// Java `@SerializedName("implements") private List<String> interfaces;`
	interfaces: Option<Vec<JStr>>,
	/// Java `private String dex;`
	dex: Option<JStr>,

	/// Java `private List<JsonField> fields;` (each element a `JsonNode` of kind `JsonField`).
	fields: Option<Vec<JsonNode>>,
	/// Java `private List<JsonMethod> methods;` (each element a `JsonNode` of kind `JsonMethod`).
	methods: Option<Vec<JsonNode>>,
	/// Java `private List<JsonClass> innerClasses;` (each element a `JsonNode` of kind `JsonClass`).
	inner_classes: Option<Vec<JsonNode>>,

	/// Java `private List<String> imports;`
	imports: Option<Vec<JStr>>,
}

/// Namespace for the Java `JsonClass` members. Values are `JsonNode`s with kind
/// `JsonNodeKind::JsonClass(JsonClassData)`.
pub struct JsonClass;

impl JsonClass {
	/// Java implicit default constructor `public JsonClass()`: all fields null, base `JsonNode`
	/// via `super()`.
	pub fn new() -> JsonNode {
		JsonNode::new_kind(JsonNodeKind::JsonClass(JsonClassData {
			pkg: None,
			type_: None,
			super_class: None,
			interfaces: None,
			dex: None,
			fields: None,
			methods: None,
			inner_classes: None,
			imports: None,
		}))
	}

	/// Java implicit cast `(JsonClass) this` for the subclass accessors: the value must be a
	/// `JsonClass`, otherwise the Java cast would throw.
	fn data(this: &JsonNode) -> &JsonClassData {
		match &this.kind {
			JsonNodeKind::JsonClass(d) => d,
			_ => panic!("ClassCastException: JsonNode is not a JsonClass"),
		}
	}

	/// Mutable counterpart of [`JsonClass::data`] for the setters and `_mut` getters.
	fn data_mut(this: &mut JsonNode) -> &mut JsonClassData {
		match &mut this.kind {
			JsonNodeKind::JsonClass(d) => d,
			_ => panic!("ClassCastException: JsonNode is not a JsonClass"),
		}
	}

	/// Java `public String getType()`.
	pub fn get_type(this: &JsonNode) -> Option<JStr> {
		JsonClass::data(this).type_.clone()
	}

	/// Java `public void setType(String type)`.
	pub fn set_type(this: &mut JsonNode, type_: Option<JStr>) {
		JsonClass::data_mut(this).type_ = type_;
	}

	/// Java `public String getSuperClass()`.
	pub fn get_super_class(this: &JsonNode) -> Option<JStr> {
		JsonClass::data(this).super_class.clone()
	}

	/// Java `public void setSuperClass(String superClass)`.
	pub fn set_super_class(this: &mut JsonNode, super_class: Option<JStr>) {
		JsonClass::data_mut(this).super_class = super_class;
	}

	/// Java `public List<String> getInterfaces()`: live view of the stored list (may be null).
	pub fn get_interfaces(this: &JsonNode) -> Option<&[JStr]> {
		JsonClass::data(this).interfaces.as_deref()
	}

	/// Java `public void setInterfaces(List<String> interfaces)`: stored by reference in Java,
	/// taken by ownership here.
	pub fn set_interfaces(this: &mut JsonNode, interfaces: Option<Vec<JStr>>) {
		JsonClass::data_mut(this).interfaces = interfaces;
	}

	/// Java `public List<JsonField> getFields()`: live view of the stored list (may be null).
	pub fn get_fields(this: &JsonNode) -> Option<&[JsonNode]> {
		JsonClass::data(this).fields.as_deref()
	}

	/// Mutable twin of [`JsonClass::get_fields`] (PORTING.md Resolved question 1) for Java callers
	/// that mutate the returned list (`getFields().add(..)` in JsonCodeGen). `None` is Java's null list;
	/// the caller `.expect("NullPointerException")`s it.
	pub fn get_fields_mut(this: &mut JsonNode) -> Option<&mut Vec<JsonNode>> {
		JsonClass::data_mut(this).fields.as_mut()
	}

	/// Java `public void setFields(List<JsonField> fields)`: taken by ownership.
	pub fn set_fields(this: &mut JsonNode, fields: Option<Vec<JsonNode>>) {
		JsonClass::data_mut(this).fields = fields;
	}

	/// Java `public List<JsonMethod> getMethods()`: live view of the stored list (may be null).
	pub fn get_methods(this: &JsonNode) -> Option<&[JsonNode]> {
		JsonClass::data(this).methods.as_deref()
	}

	/// Mutable twin of [`JsonClass::get_methods`] (PORTING.md Resolved question 1) for Java callers
	/// that mutate the returned list (`getMethods().add(..)` in JsonCodeGen). `None` is Java's null list;
	/// the caller `.expect("NullPointerException")`s it.
	pub fn get_methods_mut(this: &mut JsonNode) -> Option<&mut Vec<JsonNode>> {
		JsonClass::data_mut(this).methods.as_mut()
	}

	/// Java `public void setMethods(List<JsonMethod> methods)`: taken by ownership.
	pub fn set_methods(this: &mut JsonNode, methods: Option<Vec<JsonNode>>) {
		JsonClass::data_mut(this).methods = methods;
	}

	/// Java `public List<JsonClass> getInnerClasses()`: live view of the stored list (may be null).
	pub fn get_inner_classes(this: &JsonNode) -> Option<&[JsonNode]> {
		JsonClass::data(this).inner_classes.as_deref()
	}

	/// Mutable twin of [`JsonClass::get_inner_classes`] (PORTING.md Resolved question 1) for Java callers
	/// that mutate the returned list (`getInnerClasses().add(..)` in JsonCodeGen). `None` is Java's null list;
	/// the caller `.expect("NullPointerException")`s it.
	pub fn get_inner_classes_mut(this: &mut JsonNode) -> Option<&mut Vec<JsonNode>> {
		JsonClass::data_mut(this).inner_classes.as_mut()
	}

	/// Java `public void setInnerClasses(List<JsonClass> innerClasses)`: taken by ownership.
	pub fn set_inner_classes(this: &mut JsonNode, inner_classes: Option<Vec<JsonNode>>) {
		JsonClass::data_mut(this).inner_classes = inner_classes;
	}

	/// Java `public String getPkg()`.
	pub fn get_pkg(this: &JsonNode) -> Option<JStr> {
		JsonClass::data(this).pkg.clone()
	}

	/// Java `public void setPkg(String pkg)`.
	pub fn set_pkg(this: &mut JsonNode, pkg: Option<JStr>) {
		JsonClass::data_mut(this).pkg = pkg;
	}

	/// Java `public String getDex()`.
	pub fn get_dex(this: &JsonNode) -> Option<JStr> {
		JsonClass::data(this).dex.clone()
	}

	/// Java `public void setDex(String dex)`.
	pub fn set_dex(this: &mut JsonNode, dex: Option<JStr>) {
		JsonClass::data_mut(this).dex = dex;
	}

	/// Java `public List<String> getImports()`: live view of the stored list (may be null).
	pub fn get_imports(this: &JsonNode) -> Option<&[JStr]> {
		JsonClass::data(this).imports.as_deref()
	}

	/// Java `public void setImports(List<String> imports)`: taken by ownership.
	pub fn set_imports(this: &mut JsonNode, imports: Option<Vec<JStr>>) {
		JsonClass::data_mut(this).imports = imports;
	}
}

impl JsonClassData {
	/// Reflective view of the `JsonClass` own fields (Gson `getDeclaredFields` order, Java
	/// declaration order) with their `@SerializedName` annotations. The base `JsonNode` fields
	/// follow them in `Reflect::get_fields` for `JsonNode` (json_node.rs).
	pub(crate) fn reflect_fields(&self) -> Vec<JField> {
		vec![
			JField { name: "pkg", annotations: &[Annotation::SerializedName("package")], value: self.pkg.to_jvalue() },
			JField { name: "type", annotations: &[], value: self.type_.to_jvalue() },
			JField { name: "superClass", annotations: &[Annotation::SerializedName("extends")], value: self.super_class.to_jvalue() },
			JField { name: "interfaces", annotations: &[Annotation::SerializedName("implements")], value: self.interfaces.to_jvalue() },
			JField { name: "dex", annotations: &[], value: self.dex.to_jvalue() },
			JField { name: "fields", annotations: &[], value: self.fields.to_jvalue() },
			JField { name: "methods", annotations: &[], value: self.methods.to_jvalue() },
			JField { name: "innerClasses", annotations: &[], value: self.inner_classes.to_jvalue() },
			JField { name: "imports", annotations: &[], value: self.imports.to_jvalue() },
		]
	}
}
