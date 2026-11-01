// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/JavaMethodRef.java

use std::fmt;
use std::sync::Arc;

use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_input_api::api::plugins::input::data::i_method_ref::IMethodRef;
use jadx_input_api::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;
use jadx_java::java::object::{JavaObject, ObjectIdentity};
use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::java_method_proto::JavaMethodProto;
use crate::plugins::input::java::java_class_reader::JavaClassReader;
use crate::plugins::input::java::utils::descriptor_parser;

/// Java `public class JavaMethodRef extends JavaMethodProto implements IMethodRef` (TYPES.tsv
/// scope `value`, equality `identity`: only `toString` is overridden).
///
/// JAVA: `extends JavaMethodProto` -> the superclass part is embedded as the first field
/// (`java_method_proto`, PORTING.md rule 12). The inherited public members
/// (`getReturnType`/`setReturnType`/`getArgTypes`/`setArgTypes`) are forwarded below, and
/// `java_method_proto()`/`java_method_proto_mut()` give the Java upcast `(JavaMethodProto) this`.
///
/// Fields per OWNERSHIP.tsv: `uniqId: i32`; `parentClassType`, `name`, `descr` are nullable
/// (`default null`, set only through setters) -> `Option<JStr>`. `Clone` backs
/// `IMethodProto::clone_box`.
///
/// `java_identity` (not a Java field): the stand-in for this object's own Java identity, read by
/// the un-overridden `equals`/`hashCode`. The embedded `JavaMethodProto` part has its own identity
/// field, but `this` is one Java object of runtime class `JavaMethodRef`, so this struct tracks its
/// own. `clone_box` stands for sharing the same Java reference, so the identity is held in an
/// `Arc` and copies share it. Fresh in `new()`.
#[derive(Clone, Debug)]
pub struct JavaMethodRef {
	java_method_proto: JavaMethodProto,
	uniq_id: i32,
	parent_class_type: Option<JStr>,
	name: Option<JStr>,
	descr: Option<JStr>,
	java_identity: Arc<ObjectIdentity>,
}

const JAVA_CLASS_NAME: &str = "jadx.plugins.input.java.data.JavaMethodRef";

impl JavaObject for JavaMethodRef {
	fn java_class_name(&self) -> &'static str {
		JAVA_CLASS_NAME
	}

	/// `System.identityHashCode(this)`: shared by `clone_box` copies (same Java reference).
	fn java_identity_hash(&self) -> i32 {
		self.java_identity.hash()
	}
}

impl Default for JavaMethodRef {
	/// Same as `new()` (fresh identity).
	fn default() -> Self {
		JavaMethodRef::new()
	}
}

impl JavaMethodRef {
	/// Java implicit default constructor `new JavaMethodRef()`.
	pub fn new() -> Self {
		JavaMethodRef {
			java_method_proto: JavaMethodProto::new(),
			uniq_id: 0,
			parent_class_type: None,
			name: None,
			descr: None,
			java_identity: Arc::new(ObjectIdentity::new()),
		}
	}

	/// Java upcast `(JavaMethodProto) this`.
	pub fn java_method_proto(&self) -> &JavaMethodProto {
		&self.java_method_proto
	}

	/// Java upcast `(JavaMethodProto) this` (mutable).
	pub fn java_method_proto_mut(&mut self) -> &mut JavaMethodProto {
		&mut self.java_method_proto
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
			let source: i32 = if from_const_pool { 0 } else { 0x8000 };
			// JAVA: (readerId & 0xFFFF) << 16 | source | id & 0x7FFF (`<<` and `&` bind tighter
			// than `|`); the i32 shift wraps like Java's int shift.
			self.uniq_id = (reader_id & 0xFFFF).wrapping_shl(16) | source | (id & 0x7FFF);
		}
	}

	/// Java `public String getParentClassType()`. Nullable before `setParentClassType`.
	pub fn get_parent_class_type(&self) -> Option<JStr> {
		self.parent_class_type.clone()
	}

	/// Java `public void setParentClassType(String parentClassType)`.
	pub fn set_parent_class_type(&mut self, parent_class_type: Option<JStr>) {
		self.parent_class_type = parent_class_type;
	}

	/// Java `public String getName()`. Nullable before `setName`.
	pub fn get_name(&self) -> Option<JStr> {
		self.name.clone()
	}

	/// Java `public void setName(String name)`.
	pub fn set_name(&mut self, name: Option<JStr>) {
		self.name = name;
	}

	/// Java `public String getDescriptor()`. Nullable before `setDescr`.
	pub fn get_descriptor(&self) -> Option<JStr> {
		self.descr.clone()
	}

	/// Java `public void setDescr(String descr)`.
	pub fn set_descr(&mut self, descr: Option<JStr>) {
		self.descr = descr;
	}

	/// Java inherited `JavaMethodProto.getReturnType()`.
	pub fn get_return_type(&self) -> Option<JStr> {
		self.java_method_proto.get_return_type()
	}

	/// Java inherited `JavaMethodProto.setReturnType(String)`.
	pub fn set_return_type(&mut self, return_type: Option<JStr>) {
		self.java_method_proto.set_return_type(return_type);
	}

	/// Java inherited `JavaMethodProto.getArgTypes()`: live view of the internal list.
	pub fn get_arg_types(&self) -> Option<&[JStr]> {
		self.java_method_proto.get_arg_types()
	}

	/// Java inherited `JavaMethodProto.setArgTypes(List<String>)`.
	pub fn set_arg_types(&mut self, arg_types: Option<Vec<JStr>>) {
		self.java_method_proto.set_arg_types(arg_types);
	}

	/// Java `public void reset()`.
	pub fn reset(&mut self) {
		self.set_return_type(None);
		self.set_arg_types(None);
	}

	/// Java `public void load()`.
	pub fn load(&mut self) {
		if self.get_return_type().is_none() {
			// JAVA: DescriptorParser.fillMethodProto(descr, this): `this` goes in as its
			// JavaMethodProto part. A null `descr` is Java's NPE inside the parser (`desc.charAt`).
			let descr = self.descr.clone().expect("NPE: JavaMethodRef.descr is null");
			descriptor_parser::fill_method_proto(&descr, &mut self.java_method_proto);
		}
	}

	/// Java `public String toString()`: `parentClassType + "->" + name + descr`.
	pub fn to_jstring(&self) -> JStr {
		// JAVA: string concatenation renders null as "null".
		let mut sb = JStrBuilder::new();
		match &self.parent_class_type {
			Some(s) => sb.append(s),
			None => sb.append_str("null"),
		};
		sb.append_str("->");
		match &self.name {
			Some(s) => sb.append(s),
			None => sb.append_str("null"),
		};
		match &self.descr {
			Some(s) => sb.append(s),
			None => sb.append_str("null"),
		};
		sb.build()
	}
}

impl IMethodProto for JavaMethodRef {
	/// Java `String getReturnType()` (inherited from `JavaMethodProto`). The trait returns
	/// non-null; an unloaded ref is Java's NPE at the caller (see the `IMethodRef` trait doc).
	fn get_return_type(&self) -> JStr {
		JavaMethodRef::get_return_type(self).expect("NPE: JavaMethodRef.returnType is null (not loaded)")
	}

	/// Java `List<String> getArgTypes()` (inherited): live view of the internal list.
	fn get_arg_types(&self) -> &[JStr] {
		JavaMethodRef::get_arg_types(self).expect("NPE: JavaMethodRef.argTypes is null (not loaded)")
	}

	/// Java `Object.equals` (not overridden): identity. The same Java object means the same
	/// runtime class (exactly `JavaMethodRef`) and the same identity, which `clone_box` copies
	/// share. The class check comes first so the identity hash is only read on an implementor
	/// that tracks it.
	fn java_equals(&self, other: Option<&dyn IMethodProto>) -> bool {
		match other {
			Some(other) => {
				other.java_class_name() == JAVA_CLASS_NAME
					&& other.java_identity_hash() == self.java_identity.hash()
			}
			None => false,
		}
	}

	/// Java `Object.hashCode` (not overridden): the identity hash stand-in.
	fn java_hash(&self) -> i32 {
		self.java_identity.hash()
	}

	/// Java `String toString()` dispatched on the dynamic type (`JavaMethodRef` overrides it).
	fn to_jstring(&self) -> JStr {
		JavaMethodRef::to_jstring(self)
	}

	/// Rust-only copy required by `IMethodProto`.
	fn clone_box(&self) -> Box<dyn IMethodProto> {
		Box::new(self.clone())
	}
}

impl ICustomPayload for JavaMethodRef {
	/// Rust-only interface-cast hook for Java `(IMethodRef) payload`: `JavaMethodRef implements
	/// IMethodRef`, so the cast succeeds by upcasting the handle to `self`.
	fn as_method_ref(&self, this: &Shared<dyn ICustomPayload>) -> Option<Shared<dyn IMethodRef>> {
		this.downcast::<JavaMethodRef>(|a| a as &dyn std::any::Any).map(|s| s.upcast::<dyn IMethodRef>(|a| a as _))
	}
}

impl IMethodRef for JavaMethodRef {
	/// Java `@Override public int getUniqId()`.
	fn get_uniq_id(&self) -> i32 {
		JavaMethodRef::get_uniq_id(self)
	}

	/// Java `@Override public void load()`.
	fn load(&mut self) {
		JavaMethodRef::load(self)
	}

	/// Java `@Override public String getParentClassType()`. Nullable in Java; the trait returns
	/// non-null, so null is Java's NPE at the caller.
	fn get_parent_class_type(&self) -> JStr {
		JavaMethodRef::get_parent_class_type(self).expect("NPE: JavaMethodRef.parentClassType is null")
	}

	/// Java `@Override public String getName()`. Nullable in Java; null is the caller's NPE.
	fn get_name(&self) -> JStr {
		JavaMethodRef::get_name(self).expect("NPE: JavaMethodRef.name is null")
	}
}

impl fmt::Display for JavaMethodRef {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		fmt::Display::fmt(&self.to_jstring(), f)
	}
}
