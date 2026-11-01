// Ported from jadx-core/src/main/java/jadx/core/xmlgen/entry/ResourceEntry.java

use crate::core::xmlgen::entry::proto_value::ProtoValue;
use crate::core::xmlgen::entry::raw_named_value::RawNamedValue;
use crate::core::xmlgen::entry::raw_value::RawValue;
use crate::java::fmt::int_to_hex_string;
use crate::java::jstr::{JStr, JStrBuilder};

/// Java `public final class ResourceEntry`. TYPES.tsv: scope `value`, equality `identity` (no
/// `equals` override), so no `PartialEq` here. Java aliases entries and mutates them after
/// `ResourceStorage.add` (ResTableBinaryParser.java:407-422) and compares them by identity
/// (`ResourceStorage.replace` -> `list.indexOf`); holders keep them as `Shared<ResourceEntry>`
/// (table change reported in guide_gaps), and this struct is the inner value.
pub struct ResourceEntry {
	/// OWNERSHIP.tsv: `ResourceEntry.id`, `i32`, final.
	id: i32,
	/// OWNERSHIP.tsv: `ResourceEntry.pkgName`, `JStr`, final.
	pkg_name: JStr,
	/// OWNERSHIP.tsv: `ResourceEntry.typeName`, `JStr`, final.
	type_name: JStr,
	/// OWNERSHIP.tsv: `ResourceEntry.keyName`, `JStr`, final.
	key_name: JStr,
	/// OWNERSHIP.tsv: `ResourceEntry.config`, `JStr`, final.
	config: JStr,

	/// OWNERSHIP.tsv: `ResourceEntry.parentRef`, `i32`.
	parent_ref: i32,
	/// OWNERSHIP.tsv: `ResourceEntry.protoValue`, `Option<ProtoValue>` (default null).
	proto_value: Option<ProtoValue>,
	/// OWNERSHIP.tsv: `ResourceEntry.simpleValue`, `Option<RawValue>` (default null).
	simple_value: Option<RawValue>,
	/// OWNERSHIP.tsv: `ResourceEntry.namedValues`, `Option<Vec<RawNamedValue>>` (default null).
	named_values: Option<Vec<RawNamedValue>>,
}

impl ResourceEntry {
	/// Java `public ResourceEntry(int id, String pkgName, String typeName, String keyName, String config)`.
	pub fn new(id: i32, pkg_name: JStr, type_name: JStr, key_name: JStr, config: JStr) -> ResourceEntry {
		ResourceEntry {
			id,
			pkg_name,
			type_name,
			key_name,
			config,
			parent_ref: 0,
			proto_value: None,
			simple_value: None,
			named_values: None,
		}
	}

	/// Java `copy(String newKeyName)`. Java shares the `protoValue` / `simpleValue` / `namedValues`
	/// references with the copy.
	// JAVA: the only copy sites are ResTableBinaryParser.java:451/454 (`copyWithId`); the values
	// are set right after `buildResourceEntry` (ResTableBinaryParser.java:411/420/422) and never
	// mutated afterwards, so value clones are observably equivalent (ProtoValue derives Clone,
	// proto_value.rs).
	pub fn copy(&self, new_key_name: JStr) -> ResourceEntry {
		let mut copy = ResourceEntry::new(
			self.id,
			self.pkg_name.clone(),
			self.type_name.clone(),
			new_key_name,
			self.config.clone(),
		);
		copy.parent_ref = self.parent_ref;
		copy.proto_value = self.proto_value.clone();
		copy.simple_value = self.simple_value.clone();
		copy.named_values = self.named_values.clone();
		copy
	}

	/// Java `copyWithId(String resName)`: `copy(String.format("%s_res_0x%08x", resName, id))`.
	pub fn copy_with_id(&self, res_name: &JStr) -> ResourceEntry {
		let mut sb = JStrBuilder::new();
		sb.append(res_name);
		sb.append_str("_res_0x");
		// `%08x` on an int formats its two's-complement bits as unsigned hex.
		sb.append_str(&format!("{:08x}", self.id as u32));
		self.copy(sb.build())
	}

	/// Java `getId()`: 32 bit resource ID as defined in AOSP (package ID 8 bit, type ID 8 bit,
	/// entry ID 16 bit). See `make_resid()` in ResourceUtils.h.
	pub fn get_id(&self) -> i32 {
		self.id
	}

	/// Java `getPkgName()`.
	pub fn get_pkg_name(&self) -> &JStr {
		&self.pkg_name
	}

	/// Java `getTypeName()`.
	pub fn get_type_name(&self) -> &JStr {
		&self.type_name
	}

	/// Java `getKeyName()`.
	pub fn get_key_name(&self) -> &JStr {
		&self.key_name
	}

	/// Java `getConfig()`.
	pub fn get_config(&self) -> &JStr {
		&self.config
	}

	/// Java `setParentRef(int parentRef)`.
	pub fn set_parent_ref(&mut self, parent_ref: i32) {
		self.parent_ref = parent_ref;
	}

	/// Java `getParentRef()`.
	pub fn get_parent_ref(&self) -> i32 {
		self.parent_ref
	}

	/// Java `getProtoValue()` (may be null).
	pub fn get_proto_value(&self) -> Option<&ProtoValue> {
		self.proto_value.as_ref()
	}

	/// Java `setProtoValue(ProtoValue protoValue)`.
	/// Only caller (aab plugin, ResTableProtoParser.java:81) never passes null.
	pub fn set_proto_value(&mut self, proto_value: ProtoValue) {
		self.proto_value = Some(proto_value);
	}

	/// Java `getSimpleValue()` (may be null).
	pub fn get_simple_value(&self) -> Option<&RawValue> {
		self.simple_value.as_ref()
	}

	/// Java `setSimpleValue(RawValue simpleValue)`. Callers never pass null
	/// (ResTableBinaryParser.java:411/422).
	pub fn set_simple_value(&mut self, simple_value: RawValue) {
		self.simple_value = Some(simple_value);
	}

	/// Java `setNamedValues(List<RawNamedValue> namedValues)`. Callers never pass null
	/// (ResTableBinaryParser.java:420).
	pub fn set_named_values(&mut self, named_values: Vec<RawNamedValue>) {
		self.named_values = Some(named_values);
	}

	/// Java `getNamedValues()` (may be null; callers that dereference it unwrap = Java NPE).
	pub fn get_named_values(&self) -> Option<&[RawNamedValue]> {
		self.named_values.as_deref()
	}

	/// Java `toString()`:
	/// `"  0x" + Integer.toHexString(id) + " (" + id + ')' + config + " = " + typeName + '.' + keyName`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("  0x");
		sb.append_str(&int_to_hex_string(self.id));
		sb.append_str(" (");
		sb.append_str(&self.id.to_string());
		sb.append_str(")");
		sb.append(&self.config);
		sb.append_str(" = ");
		sb.append(&self.type_name);
		sb.append_str(".");
		sb.append(&self.key_name);
		sb.build()
	}
}

crate::java_to_string_no_cx!(ResourceEntry);
