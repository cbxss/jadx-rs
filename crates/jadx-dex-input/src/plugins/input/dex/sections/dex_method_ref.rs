// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/DexMethodRef.java

use std::fmt;

use jadx_core::api::plugins::utils::utils;
use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_input_api::api::plugins::input::data::i_method_ref::IMethodRef;
use jadx_input_api::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;
use jadx_java::java::fmt::int_to_hex_string;
use jadx_java::java::hash::identity_hash_stand_in;
use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::plugins::input::dex::dex_reader::DexReader;
use crate::plugins::input::dex::sections::section_reader::SectionReader;

/// Java `public class DexMethodRef implements IMethodRef` (TYPES.tsv scope `value`, equality
/// `identity`). Fields per OWNERSHIP.tsv: the lazily loaded strings/list are nullable
/// (`assigned null` in `reset()` and before `load()`), `sectionReader` is nullable (`assigned null`
/// after loading). `Clone` backs `IMethodProto::clone_box`.
#[derive(Clone, Default)]
pub struct DexMethodRef {
	uniq_id: i32,
	name: Option<JStr>,
	parent_class_type: Option<JStr>,
	return_type: Option<JStr>,
	arg_types: Option<Vec<JStr>>,

	// lazy loading info
	dex_idx: i32,
	section_reader: Option<SectionReader>,
}

jadx_java::java_object!(DexMethodRef, "jadx.plugins.input.dex.sections.DexMethodRef");

impl DexMethodRef {
	/// Java implicit default constructor `new DexMethodRef()`.
	pub fn new() -> Self {
		DexMethodRef {
			uniq_id: 0,
			name: None,
			parent_class_type: None,
			return_type: None,
			arg_types: None,
			dex_idx: 0,
			section_reader: None,
		}
	}

	/// Java `public void initUniqId(DexReader dexReader, int idx)`.
	pub fn init_uniq_id(&mut self, dex_reader: &DexReader, idx: i32) {
		self.uniq_id = ((dex_reader.get_uniq_id() & 0xFFFF) << 16) | (idx & 0xFFFF);
	}

	/// Java `public void load()`.
	pub fn load(&mut self) {
		// JAVA: if (sectionReader != null) { sectionReader.loadMethodRef(this, dexIdx); sectionReader = null; }
		// The reader is taken out before the call (borrow rules); `loadMethodRef` never reads
		// `methodRef.sectionReader`, so clearing it first is observably the same.
		if let Some(mut section_reader) = self.section_reader.take() {
			let dex_idx = self.dex_idx;
			section_reader.load_method_ref(self, dex_idx);
		}
	}

	/// Java `public void setDexIdx(int dexIdx)`.
	pub fn set_dex_idx(&mut self, dex_idx: i32) {
		self.dex_idx = dex_idx;
	}

	/// Java `public void setSectionReader(SectionReader sectionReader)`.
	pub fn set_section_reader(&mut self, section_reader: Option<SectionReader>) {
		self.section_reader = section_reader;
	}

	/// Java `public int getUniqId()`.
	pub fn get_uniq_id(&self) -> i32 {
		self.uniq_id
	}

	/// Java `public void reset()`.
	pub fn reset(&mut self) {
		self.name = None;
		self.parent_class_type = None;
		self.return_type = None;
		self.arg_types = None;
	}

	/// Java `public String getParentClassType()`. Nullable before `load()` (OWNERSHIP.tsv).
	pub fn get_parent_class_type(&self) -> Option<JStr> {
		self.parent_class_type.clone()
	}

	/// Java `public void setParentClassType(String parentClassType)`.
	pub fn set_parent_class_type(&mut self, parent_class_type: Option<JStr>) {
		self.parent_class_type = parent_class_type;
	}

	/// Java `public String getName()`. Nullable before `load()` (OWNERSHIP.tsv).
	pub fn get_name(&self) -> Option<JStr> {
		self.name.clone()
	}

	/// Java `public void setName(String name)`.
	pub fn set_name(&mut self, name: Option<JStr>) {
		self.name = name;
	}

	/// Java `public String getReturnType()`. Nullable before `load()` (OWNERSHIP.tsv).
	pub fn get_return_type(&self) -> Option<JStr> {
		self.return_type.clone()
	}

	/// Java `public void setReturnType(String returnType)`.
	pub fn set_return_type(&mut self, return_type: Option<JStr>) {
		self.return_type = return_type;
	}

	/// Java `public List<String> getArgTypes()`: live view of the internal list; null before
	/// `load()` (OWNERSHIP.tsv).
	pub fn get_arg_types(&self) -> Option<&[JStr]> {
		self.arg_types.as_deref()
	}

	/// Java `public void setArgTypes(List<String> argTypes)`.
	pub fn set_arg_types(&mut self, arg_types: Option<Vec<JStr>>) {
		self.arg_types = arg_types;
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		if self.name.is_none() {
			// not loaded
			return JStr::from(int_to_hex_string(self.uniq_id).as_str());
		}
		// JAVA: getParentClassType() + "->" + getName() + '(' + Utils.listToStr(getArgTypes()) + ")" + getReturnType()
		// String concatenation renders null as "null".
		let mut sb = JStrBuilder::new();
		match self.get_parent_class_type() {
			Some(s) => sb.append(&s),
			None => sb.append_str("null"),
		};
		sb.append_str("->");
		match self.get_name() {
			Some(s) => sb.append(&s),
			None => sb.append_str("null"),
		};
		sb.append_char('(' as u16);
		// JAVA: Utils.listToStr(getArgTypes())
		let arg_list: JStr = utils::list_to_str(self.get_arg_types());
		sb.append(&arg_list);
		sb.append_str(")");
		match self.get_return_type() {
			Some(s) => sb.append(&s),
			None => sb.append_str("null"),
		};
		sb.build()
	}
}

impl IMethodProto for DexMethodRef {
	/// Java `String getReturnType()`. The trait returns non-null; unloaded is Java's NPE at the
	/// caller (see the `IMethodRef` trait doc).
	fn get_return_type(&self) -> JStr {
		DexMethodRef::get_return_type(self).expect("NPE: DexMethodRef.returnType is null (not loaded)")
	}

	/// Java `List<String> getArgTypes()`: live view of the internal list.
	fn get_arg_types(&self) -> &[JStr] {
		DexMethodRef::get_arg_types(self).expect("NPE: DexMethodRef.argTypes is null (not loaded)")
	}

	/// Java `Object.equals` (not overridden): identity.
	fn java_equals(&self, other: Option<&dyn IMethodProto>) -> bool {
		match other {
			Some(other) => std::ptr::addr_eq(self as *const Self, other as *const dyn IMethodProto),
			None => false,
		}
	}

	/// Java `Object.hashCode` (not overridden): identity hash stand-in.
	fn java_hash(&self) -> i32 {
		identity_hash_stand_in(self as *const Self as usize)
	}

	/// Java `String toString()` dispatched on the dynamic type.
	fn to_jstring(&self) -> JStr {
		DexMethodRef::to_jstring(self)
	}

	/// Rust-only copy required by `IMethodProto`.
	fn clone_box(&self) -> Box<dyn IMethodProto> {
		Box::new(self.clone())
	}
}

impl ICustomPayload for DexMethodRef {
	/// Rust-only interface-cast hook for Java `(IMethodRef) payload`: `DexMethodRef implements
	/// IMethodRef`, so the cast succeeds by upcasting the handle to `self`.
	fn as_method_ref(&self, this: &Shared<dyn ICustomPayload>) -> Option<Shared<dyn IMethodRef>> {
		this.downcast::<DexMethodRef>(|a| a as &dyn std::any::Any).map(|s| s.upcast::<dyn IMethodRef>(|a| a as _))
	}
}

impl IMethodRef for DexMethodRef {
	/// Java `@Override public int getUniqId()`.
	fn get_uniq_id(&self) -> i32 {
		DexMethodRef::get_uniq_id(self)
	}

	/// Java `@Override public void load()`.
	fn load(&mut self) {
		DexMethodRef::load(self)
	}

	/// Java `@Override public String getParentClassType()`.
	fn get_parent_class_type(&self) -> JStr {
		DexMethodRef::get_parent_class_type(self)
			.expect("NPE: DexMethodRef.parentClassType is null (not loaded)")
	}

	/// Java `@Override public String getName()`.
	fn get_name(&self) -> JStr {
		DexMethodRef::get_name(self).expect("NPE: DexMethodRef.name is null (not loaded)")
	}
}

impl fmt::Display for DexMethodRef {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		fmt::Display::fmt(&self.to_jstring(), f)
	}
}
