// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/JavaMethodProto.java

use jadx_core::api::plugins::utils::utils;
use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_java::java::hash::identity_hash_stand_in;
use jadx_java::java::{JStr, JStrBuilder};

/// Java `public class JavaMethodProto implements IMethodProto`.
///
/// Both fields are null until filled by `DescriptorParser` (and reset to null by
/// `JavaMethodRef.reset()`), so they are `Option`. Java does not override `equals`/`hashCode`:
/// identity. `Clone` backs `IMethodProto::clone_box`.
#[derive(Clone, Default, Debug)]
pub struct JavaMethodProto {
	return_type: Option<JStr>,
	arg_types: Option<Vec<JStr>>,
}

jadx_java::java_object!(JavaMethodProto, "jadx.plugins.input.java.data.JavaMethodProto");

impl JavaMethodProto {
	/// Java implicit `public JavaMethodProto()`.
	pub fn new() -> JavaMethodProto {
		JavaMethodProto { return_type: None, arg_types: None }
	}

	/// Java `public String getReturnType()`.
	pub fn get_return_type(&self) -> Option<&JStr> {
		self.return_type.as_ref()
	}

	/// Java `public void setReturnType(String returnType)`.
	pub fn set_return_type(&mut self, return_type: Option<JStr>) {
		self.return_type = return_type;
	}

	/// Java `public List<String> getArgTypes()`.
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
		sb.append(&utils::list_to_str(self.get_arg_types()));
		sb.append_str(")");
		sb.append_nullable(self.return_type.as_ref());
		sb.build()
	}
}

impl IMethodProto for JavaMethodProto {
	fn get_return_type(&self) -> JStr {
		JavaMethodProto::get_return_type(self).cloned().expect("NPE: JavaMethodProto.returnType")
	}

	fn get_arg_types(&self) -> &[JStr] {
		JavaMethodProto::get_arg_types(self).expect("NPE: JavaMethodProto.argTypes")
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
		JavaMethodProto::to_jstring(self)
	}

	fn clone_box(&self) -> Box<dyn IMethodProto> {
		Box::new(self.clone())
	}
}
