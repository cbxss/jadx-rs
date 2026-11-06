// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/EnumMapAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::ir::context::{Attr, Ctx};
use crate::ir::FieldId;
use crate::java::util::HashMap;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::java::hash::JavaHash;
use crate::java::fmt::map_to_string;
use crate::java::object::object_to_string;
use crate::java::{JStr, JStrBuilder, JavaBoxed, ObjectIdentity};

/// Java `public static class KeyValueMap`.
///
/// Fields per OWNERSHIP.tsv: `map: Map<Object,Object>` (final, owned) -> `java_util::HashMap<i32, FieldId>`
/// (overrides.tsv: keys are the `int` literals from `add`, values are `FieldNode` roots).
pub struct KeyValueMap {
	map: HashMap<i32, FieldId>,
	/// Not a Java field: identity hash stand-in for the inherited `Object.toString()` (rendered by
	/// `EnumMapAttr.toString()`).
	java_identity: ObjectIdentity,
}

impl KeyValueMap {
	/// Java implicit constructor with field initializer `new HashMap<>()`.
	pub fn new() -> KeyValueMap {
		KeyValueMap { map: HashMap::new(), java_identity: ObjectIdentity::new() }
	}

	/// Java `public Object get(Object key)`: `return map.get(key);`.
	///
	/// Only `Integer` keys are ever stored (overrides.tsv), so any other `Object` key is absent and
	/// returns `None`, the same as Java's `null`.
	pub fn get(&self, key: &JavaBoxed) -> Option<FieldId> {
		match key {
			JavaBoxed::Integer(i) => self.map.get(i).copied(),
			_ => None,
		}
	}

	/// Java package-private `void put(Object key, Object value)`: `map.put(key, value);`.
	///
	/// Narrowed to the `int` key per overrides.tsv (`put(int literal, FieldNode)`).
	pub(crate) fn put(&mut self, key: i32, value: FieldId) {
		self.map.insert(key, value);
	}
}

/// Java `HashMap<FieldNode, ..>` key: hash = FieldNode.hashCode() (fieldInfo.hashCode()), precomputed
/// (FieldInfo is final); equality = FieldNode identity (one FieldNode per FieldInfo).
#[derive(Clone, Copy)]
struct FieldNodeKey {
	id: FieldId,
	java_hash: i32,
}

impl FieldNodeKey {
	fn of(root: &RootNode, id: FieldId) -> FieldNodeKey {
		FieldNodeKey { id, java_hash: FieldNode::java_hash(root, id) }
	}
}

impl PartialEq for FieldNodeKey {
	fn eq(&self, o: &Self) -> bool {
		self.id == o.id
	}
}

impl Eq for FieldNodeKey {}

impl std::hash::Hash for FieldNodeKey {
	fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
		self.id.hash(h)
	}
}

impl JavaHash for FieldNodeKey {
	fn java_hash(&self) -> i32 {
		self.java_hash
	}
}

/// Java `public class EnumMapAttr implements IJadxAttribute`.
///
/// Stored as `AttrRef<EnumMapAttr>` (TYPES.tsv: equality `identity`, no `equals` / `hashCode`
/// override, so no `PartialEq` is derived).
///
/// Fields per OWNERSHIP.tsv: `fieldsMap: Map<FieldNode,KeyValueMap>` (`@Nullable`, owned) ->
/// `Option<java_util::HashMap<FieldNodeKey, KeyValueMap>>`. `FieldNode` keys are root-scope IDs
/// wrapped with their precomputed `FieldNode.hashCode()` so iteration order matches Java.
pub struct EnumMapAttr {
	fields_map: Option<HashMap<FieldNodeKey, KeyValueMap>>,
}

impl EnumMapAttr {
	/// Java implicit default constructor (`fieldsMap` is left null).
	pub fn new() -> EnumMapAttr {
		EnumMapAttr { fields_map: None }
	}

	/// Java `@Nullable public KeyValueMap getMap(FieldNode field)`.
	///
	/// Returns `None` when `fieldsMap` is null or has no entry for `field`.
	pub fn get_map(&self, root: &RootNode, field: FieldId) -> Option<&KeyValueMap> {
		// JAVA: if (fieldsMap == null) { return null; }
		// JAVA: return fieldsMap.get(field);
		self.fields_map.as_ref()?.get(&FieldNodeKey::of(root, field))
	}

	/// Java `public void add(FieldNode field, Object key, Object value)`.
	///
	/// `key` narrowed to `i32` per overrides.tsv (`KeyValueMap.put(int literal, FieldNode)`); the only
	/// Java caller (`FixSwitchOverEnum.addToEnumMap`) passes an `int` literal.
	pub fn add(&mut self, root: &RootNode, field: FieldId, key: i32, value: FieldId) {
		// JAVA: KeyValueMap map = getMap(field);
		// JAVA: if (map == null) { map = new KeyValueMap(); if (fieldsMap == null) { fieldsMap = new HashMap<>(); } fieldsMap.put(field, map); }
		let k = FieldNodeKey::of(root, field);
		let fields_map = self.fields_map.get_or_insert_with(HashMap::new);
		if !fields_map.contains_key(&k) {
			fields_map.insert(k, KeyValueMap::new());
		}
		// JAVA: map.put(key, value);
		fields_map.get_mut(&k).expect("just inserted").put(key, value);
	}

	/// Java `public boolean isEmpty()`: `return fieldsMap == null || fieldsMap.isEmpty();`.
	pub fn is_empty(&self) -> bool {
		match &self.fields_map {
			None => true,
			Some(m) => m.is_empty(),
		}
	}

	/// Java `@Override public AType<EnumMapAttr> getAttrType()`: `return AType.ENUM_MAP;`.
	pub fn get_attr_type(&self) -> AttrTypeKey {
		*a_type::ENUM_MAP
	}

	/// Java `@Override public String toString()`: `"Enum fields map: " + fieldsMap`.
	///
	/// Intended body: `null` renders as `null`; otherwise `AbstractMap.toString()` with each key
	/// rendered by `FieldNode.toString()` (`FieldNode::to_jstring(&*cx.root, field)`) and each value
	/// rendered by `Object.toString()` (`EnumMapAttr$KeyValueMap@<identity hash>`, JAVA-NONDET).
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		// JAVA: return "Enum fields map: " + fieldsMap;
		// JAVA-NONDET: KeyValueMap values render Object.toString() (identity hash). Entry order follows FieldNode.hashCode() (fieldInfo.hashCode()) as in Java.
		let map_str = match &self.fields_map {
			None => JStr::from("null"),
			Some(m) => map_to_string(m.iter(), |k| FieldNode::to_jstring(&*cx.root, k.id), |v| object_to_string(v)),
		};
		let mut sb = JStrBuilder::new();
		sb.append_str("Enum fields map: ");
		sb.append(&map_str);
		sb.build()
	}
}

impl IJadxAttribute for EnumMapAttr {
	/// Java `@Override public AType<EnumMapAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		EnumMapAttr::get_attr_type(self)
	}
	// Inherited IJadxAttribute.toAttrString() -> toString() needs cx (FieldNode keys); per PORTING
	// rule 17a core attributes leave the cx-free `to_attr_string` at its default and render via
	// `Attr::to_attr_string_cx` below.
}

/// Core attribute view (context.rs `Attr`): `IJadxAttribute.toAttrString()` -> `this.toString()`
/// with cx, i.e. `to_jstring(cx)`.
impl Attr for EnumMapAttr {
	fn trace(&self, _m: &mut crate::ir::sweep::Marker) {}
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

/// Java `Object.getClass()` for `EnumMapAttr` (required by the core `Attr` view).
impl crate::java::JavaObject for EnumMapAttr {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.attributes.nodes.EnumMapAttr"
	}
}

/// Java `Object.getClass()` / identity hash for `EnumMapAttr$KeyValueMap` (its inherited
/// `Object.toString()` is rendered by `EnumMapAttr.toString()`, JAVA-NONDET).
impl crate::java::JavaObject for KeyValueMap {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.attributes.nodes.EnumMapAttr$KeyValueMap"
	}

	fn java_identity_hash(&self) -> i32 {
		self.java_identity.hash()
	}
}
