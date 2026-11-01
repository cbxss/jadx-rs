// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/JavaMethodRef.java

use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_input_api::api::plugins::input::data::i_method_ref::IMethodRef;
use jadx_input_api::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;
use jadx_java::java::hash::identity_hash_stand_in;
use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::java_method_proto::JavaMethodProto;
use crate::plugins::input::java::java_class_reader::JavaClassReader;
use crate::plugins::input::java::utils::descriptor_parser;

/// Java `public class JavaMethodRef extends JavaMethodProto implements IMethodRef`.
///
/// The superclass part is embedded as the first field (PORTING.md resolved question 12).
/// String fields are null until set (`Option`). Identity equality (not overridden).
#[derive(Clone, Default, Debug)]
pub struct JavaMethodRef {
	java_method_proto: JavaMethodProto,
	uniq_id: i32,
	parent_class_type: Option<JStr>,
	name: Option<JStr>,
	descr: Option<JStr>,
}

jadx_java::java_object!(JavaMethodRef, "jadx.plugins.input.java.data.JavaMethodRef");

impl JavaMethodRef {
	/// Java implicit `public JavaMethodRef()`.
	pub fn new() -> JavaMethodRef {
		JavaMethodRef::default()
	}

	/// Java `public int getUniqId()`.
	pub fn get_uniq_id(&self) -> i32 {
		self.uniq_id
	}

	/// Java `public void initUniqId(JavaClassReader clsReader, int id, boolean fromConstPool)`.
	pub fn init_uniq_id(&mut self, cls_reader: &JavaClassReader, id: i32, from_const_pool: bool) {
		let reader_id = cls_reader.get_id();
		if reader_id > 0xFFFF || id > 0x7FFF {
			// loaded more than 65535 classes or more than 32767 methods in this class -> disable caching
			self.uniq_id = 0;
		} else {
			let source = if from_const_pool { 0 } else { 0x8000 };
			self.uniq_id = (reader_id & 0xFFFF) << 16 | source | id & 0x7FFF;
		}
	}

	/// Java `public String getParentClassType()`.
	pub fn get_parent_class_type(&self) -> Option<&JStr> {
		self.parent_class_type.as_ref()
	}

	/// Java `public void setParentClassType(String parentClassType)`.
	pub fn set_parent_class_type(&mut self, parent_class_type: Option<JStr>) {
		self.parent_class_type = parent_class_type;
	}

	/// Java `public String getName()`.
	pub fn get_name(&self) -> Option<&JStr> {
		self.name.as_ref()
	}

	/// Java `public void setName(String name)`.
	pub fn set_name(&mut self, name: Option<JStr>) {
		self.name = name;
	}

	/// Java `public String getDescriptor()`.
	pub fn get_descriptor(&self) -> Option<&JStr> {
		self.descr.as_ref()
	}

	/// Java `public void setDescr(String descr)`.
	pub fn set_descr(&mut self, descr: Option<JStr>) {
		self.descr = descr;
	}

	/// Java `public void reset()`.
	pub fn reset(&mut self) {
		self.java_method_proto.set_return_type(None);
		self.java_method_proto.set_arg_types(None);
	}

	/// Java `public void load()`.
	pub fn load(&mut self) {
		if self.java_method_proto.get_return_type().is_none() {
			let descr = self.descr.clone().expect("NPE: JavaMethodRef.descr");
			descriptor_parser::fill_method_proto(&descr, &mut self.java_method_proto);
		}
	}

	/// Java inherited `JavaMethodProto` part (`super`).
	pub fn proto(&self) -> &JavaMethodProto {
		&self.java_method_proto
	}

	/// Java `public String toString()`: `parentClassType + "->" + name + descr`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_nullable(self.parent_class_type.as_ref());
		sb.append_str("->");
		sb.append_nullable(self.name.as_ref());
		sb.append_nullable(self.descr.as_ref());
		sb.build()
	}
}

impl IMethodProto for JavaMethodRef {
	fn get_return_type(&self) -> JStr {
		self.java_method_proto.get_return_type().cloned().expect("NPE: JavaMethodRef.returnType (not loaded)")
	}

	fn get_arg_types(&self) -> &[JStr] {
		self.java_method_proto.get_arg_types().expect("NPE: JavaMethodRef.argTypes (not loaded)")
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

	fn to_jstring(&self) -> JStr {
		JavaMethodRef::to_jstring(self)
	}

	fn clone_box(&self) -> Box<dyn IMethodProto> {
		Box::new(self.clone())
	}
}

impl ICustomPayload for JavaMethodRef {
	/// Rust-only interface-cast hook for Java `(IMethodRef) payload`.
	fn as_method_ref(&self, this: &Shared<dyn ICustomPayload>) -> Option<Shared<dyn IMethodRef>> {
		this.downcast::<JavaMethodRef>(|a| a as &dyn std::any::Any).map(|s| s.upcast::<dyn IMethodRef>(|a| a as _))
	}
}

impl IMethodRef for JavaMethodRef {
	fn get_uniq_id(&self) -> i32 {
		JavaMethodRef::get_uniq_id(self)
	}

	fn load(&mut self) {
		JavaMethodRef::load(self)
	}

	fn get_parent_class_type(&self) -> JStr {
		self.parent_class_type.clone().expect("NPE: JavaMethodRef.parentClassType")
	}

	fn get_name(&self) -> JStr {
		self.name.clone().expect("NPE: JavaMethodRef.name")
	}
}
