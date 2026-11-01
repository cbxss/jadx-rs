// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/JavaMethodProto.java

use std::fmt;
use std::sync::Arc;

use jadx_core::api::plugins::utils::utils;
use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_java::java::object::{JavaObject, ObjectIdentity};
use jadx_java::java::{JStr, JStrBuilder};

/// Java `public class JavaMethodProto implements IMethodProto` (TYPES.tsv scope `value`,
/// equality `identity`: only `toString` is overridden). Fields per OWNERSHIP.tsv: both are
/// nullable (`default null`, set only through the setters) -> `Option<JStr>` /
/// `Option<Vec<JStr>>`. Java `JavaMethodRef extends JavaMethodProto`; the Rust `JavaMethodRef`
/// reaches these members through its own embedding. `Clone` backs `IMethodProto::clone_box`
/// (protos are not mutated once their decoder hands them out).
///
/// `java_identity` (not a Java field): the stand-in for this object's Java identity, read by the
/// un-overridden `equals`/`hashCode` (`InvokePolymorphicNode.isSame` calls `proto.equals(..)`).
/// Java has no `clone()` here; the Rust `Clone` only backs `clone_box`, which stands for Java
/// sharing the same reference (`InvokePolymorphicNode.copy()`), so the identity is held in an
/// `Arc` and the copy shares it (equal to the original, same hash). Fresh in `new()`.
#[derive(Clone, Debug)]
pub struct JavaMethodProto {
	return_type: Option<JStr>,
	arg_types: Option<Vec<JStr>>,
	java_identity: Arc<ObjectIdentity>,
}

const JAVA_CLASS_NAME: &str = "jadx.plugins.input.java.data.JavaMethodProto";

impl JavaObject for JavaMethodProto {
	fn java_class_name(&self) -> &'static str {
		JAVA_CLASS_NAME
	}

	/// `System.identityHashCode(this)`: shared by `clone_box` copies (same Java reference).
	fn java_identity_hash(&self) -> i32 {
		self.java_identity.hash()
	}
}

impl Default for JavaMethodProto {
	/// Same as `new()` (fresh identity).
	fn default() -> Self {
		JavaMethodProto::new()
	}
}

impl JavaMethodProto {
	/// Java implicit default constructor `new JavaMethodProto()`.
	pub fn new() -> Self {
		JavaMethodProto {
			return_type: None,
			arg_types: None,
			java_identity: Arc::new(ObjectIdentity::new()),
		}
	}

	/// Java `public String getReturnType()`. Nullable before `setReturnType` (OWNERSHIP.tsv).
	pub fn get_return_type(&self) -> Option<JStr> {
		self.return_type.clone()
	}

	/// Java `public void setReturnType(String returnType)`.
	pub fn set_return_type(&mut self, return_type: Option<JStr>) {
		self.return_type = return_type;
	}

	/// Java `public List<String> getArgTypes()`: live view of the internal list; null before
	/// `setArgTypes` (OWNERSHIP.tsv).
	pub fn get_arg_types(&self) -> Option<&[JStr]> {
		self.arg_types.as_deref()
	}

	/// Java `public void setArgTypes(List<String> argTypes)`.
	pub fn set_arg_types(&mut self, arg_types: Option<Vec<JStr>>) {
		self.arg_types = arg_types;
	}

	/// Java `public String toString()`: `"(" + Utils.listToStr(argTypes) + ")" + returnType`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("(");
		// JAVA: Utils.listToStr(argTypes) (a null list renders "null")
		let arg_list: JStr = utils::list_to_str(self.arg_types.as_deref());
		sb.append(&arg_list);
		sb.append_str(")");
		// JAVA: + returnType (string concatenation renders null as "null")
		match &self.return_type {
			Some(s) => sb.append(s),
			None => sb.append_str("null"),
		};
		sb.build()
	}
}

impl IMethodProto for JavaMethodProto {
	/// Java `String getReturnType()`. The trait returns non-null; an unset return type is Java's
	/// NPE at the caller.
	fn get_return_type(&self) -> JStr {
		JavaMethodProto::get_return_type(self).expect("NPE: JavaMethodProto.returnType is null (not set)")
	}

	/// Java `List<String> getArgTypes()`: live view of the internal list. An unset list is Java's
	/// NPE at the caller.
	fn get_arg_types(&self) -> &[JStr] {
		JavaMethodProto::get_arg_types(self).expect("NPE: JavaMethodProto.argTypes is null (not set)")
	}

	/// Java `Object.equals` (not overridden): identity. The same Java object means the same
	/// runtime class (exactly `JavaMethodProto`; a `JavaMethodRef` is another object) and the same
	/// identity, which `clone_box` copies share. The class check comes first so the identity hash
	/// is only read on an implementor that tracks it.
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

	/// Java `String toString()` dispatched on the dynamic type.
	fn to_jstring(&self) -> JStr {
		JavaMethodProto::to_jstring(self)
	}

	/// Rust-only copy required by `IMethodProto`.
	fn clone_box(&self) -> Box<dyn IMethodProto> {
		Box::new(self.clone())
	}
}

impl fmt::Display for JavaMethodProto {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		fmt::Display::fmt(&self.to_jstring(), f)
	}
}
