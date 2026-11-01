// Ported from jadx-core/src/main/java/jadx/core/dex/attributes/nodes/EnumMapAttr.java

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_type;
use crate::ir::context::{Attr, Ctx};
use crate::ir::FieldId;
use crate::java::util::HashMap;
use crate::java::{JStr, JavaBoxed};

/// Java `public static class KeyValueMap`.
///
/// Fields per OWNERSHIP.tsv: `map: Map<Object,Object>` (final, owned) -> `java_util::HashMap<i32, FieldId>`
/// (overrides.tsv: keys are the `int` literals from `add`, values are `FieldNode` roots).
pub struct KeyValueMap {
	map: HashMap<i32, FieldId>,
}

impl KeyValueMap {
	/// Java implicit constructor with field initializer `new HashMap<>()`.
	pub fn new() -> KeyValueMap {
		KeyValueMap { map: HashMap::new() }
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

/// Java `public class EnumMapAttr implements IJadxAttribute`.
///
/// Stored as `AttrRef<EnumMapAttr>` (TYPES.tsv: equality `identity`, no `equals` / `hashCode`
/// override, so no `PartialEq` is derived).
///
/// Fields per OWNERSHIP.tsv: `fieldsMap: Map<FieldNode,KeyValueMap>` (`@Nullable`, owned) ->
/// `Option<java_util::HashMap<FieldId, KeyValueMap>>`. `FieldNode` keys are root-scope IDs.
pub struct EnumMapAttr {
	fields_map: Option<HashMap<FieldId, KeyValueMap>>,
}

impl EnumMapAttr {
	/// Java implicit default constructor (`fieldsMap` is left null).
	pub fn new() -> EnumMapAttr {
		EnumMapAttr { fields_map: None }
	}

	/// Java `@Nullable public KeyValueMap getMap(FieldNode field)`.
	///
	/// Returns `None` when `fieldsMap` is null or has no entry for `field`.
	pub fn get_map(&self, field: FieldId) -> Option<&KeyValueMap> {
		todo!(
			"EnumMapAttr.java:30-35: getMap needs HashMap<FieldId, KeyValueMap>::get, which requires FieldId: JavaHash; FieldNode.hashCode() is fieldInfo.hashCode() (FieldNode.java:143-144), root-derived, so no root-free JavaHash impl exists for FieldId"
		)
	}

	/// Java `public void add(FieldNode field, Object key, Object value)`.
	///
	/// `key` narrowed to `i32` per overrides.tsv (`KeyValueMap.put(int literal, FieldNode)`); the only
	/// Java caller (`FixSwitchOverEnum.addToEnumMap`) passes an `int` literal.
	pub fn add(&mut self, field: FieldId, key: i32, value: FieldId) {
		todo!(
			"EnumMapAttr.java:37-47: add needs HashMap<FieldId, KeyValueMap>::get_mut/insert, which requires FieldId: JavaHash (see get_map)"
		)
	}

	/// Java `public boolean isEmpty()`: `return fieldsMap == null || fieldsMap.isEmpty();`.
	pub fn is_empty(&self) -> bool {
		todo!(
			"EnumMapAttr.java:49-51: isEmpty needs HashMap::is_empty, which requires FieldId: JavaHash (see get_map)"
		)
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
		todo!(
			"EnumMapAttr.java:59-61: toString iterates HashMap<FieldId, KeyValueMap>, which requires FieldId: JavaHash (see get_map); KeyValueMap uses Object.toString (identity hash, JAVA-NONDET)"
		)
	}
}

impl IJadxAttribute for EnumMapAttr {
	/// Java `@Override public AType<EnumMapAttr> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		EnumMapAttr::get_attr_type(self)
	}

	/// Inherited IJadxAttribute.java:17-19 (toAttrString) delegates to EnumMapAttr.toString()
	/// (EnumMapAttr.java:59-61), which needs cx to render the FieldNode keys. The input-API trait is
	/// cx-free, so core rendering goes through `Attr::to_attr_string_cx` below.
	fn to_attr_string(&self) -> JStr {
		todo!(
			"IJadxAttribute.java:17-19: toAttrString() delegates to toString() (EnumMapAttr.java:60), which needs cx to render FieldNode keys; the cx-free input-API trait method cannot run it. Core callers must use Attr::to_attr_string_cx"
		)
	}
}

/// Core attribute view (context.rs `Attr`): `IJadxAttribute.toAttrString()` -> `this.toString()`
/// with cx, i.e. `to_jstring(cx)`.
impl Attr for EnumMapAttr {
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

/// Java `Object.getClass()` for `EnumMapAttr$KeyValueMap`. Its `Object.toString()` needs the
/// identity hash, which is not tracked (JAVA-NONDET), so the default `java_identity_hash` applies.
impl crate::java::JavaObject for KeyValueMap {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.attributes.nodes.EnumMapAttr$KeyValueMap"
	}
}
