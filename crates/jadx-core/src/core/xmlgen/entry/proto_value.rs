// Ported from jadx-core/src/main/java/jadx/core/xmlgen/entry/ProtoValue.java

use crate::java::JStr;

/// Java `ProtoValue`. TYPES.tsv: scope `value`, equality `identity` (no `equals` override).
/// `#[derive(Clone)]` deep-copies where Java's `ResourceEntry.copy` (ResourceEntry.java:29) shares
/// the reference; DIVERGENCES.md: equivalent because nothing mutates a ProtoValue after its
/// construction in jadx-core (the setters are only called by the out-of-scope aab plugin).
#[derive(Clone, Debug)]
pub struct ProtoValue {
	parent: Option<JStr>,
	name: Option<JStr>,
	value: Option<JStr>,
	type_: i32,
	named_values: Option<Vec<ProtoValue>>,
}

impl ProtoValue {
	/// Java `ProtoValue(String value)`. `value` may be null: aab `CommonProtoParser.parse(Item)`
	/// returns null for a `NULL_VALUE` primitive (CommonProtoParser.java:143) and
	/// `ResTableProtoParser.java:77` passes that result straight in.
	pub fn new_string(value: Option<JStr>) -> ProtoValue {
		ProtoValue {
			value,
			..ProtoValue::new()
		}
	}

	pub fn new() -> ProtoValue {
		ProtoValue {
			parent: None,
			name: None,
			value: None,
			type_: 0,
			named_values: None,
		}
	}

	pub fn get_type(&self) -> i32 {
		self.type_
	}

	pub fn set_type(&mut self, r#type: i32) -> &mut Self {
		self.type_ = r#type;
		self
	}

	pub fn get_value(&self) -> Option<&JStr> {
		self.value.as_ref()
	}

	pub fn get_parent(&self) -> Option<&JStr> {
		self.parent.as_ref()
	}

	/// Java `setParent(String parent)`. Null is passed when the style has no parent
	/// (CommonProtoParser.java:17-19, `parent = null`).
	pub fn set_parent(&mut self, parent: Option<JStr>) -> &mut Self {
		self.parent = parent;
		self
	}

	pub fn set_name(&mut self, name: JStr) -> &mut Self {
		self.name = Some(name);
		self
	}

	pub fn get_name(&self) -> Option<&JStr> {
		self.name.as_ref()
	}

	pub fn set_named_values(&mut self, named_values: Vec<ProtoValue>) -> &mut Self {
		self.named_values = Some(named_values);
		self
	}

	pub fn get_named_values(&self) -> Option<&[ProtoValue]> {
		self.named_values.as_deref()
	}
}
