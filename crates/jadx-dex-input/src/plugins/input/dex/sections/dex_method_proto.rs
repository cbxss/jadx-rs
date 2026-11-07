// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/DexMethodProto.java

use std::fmt;

use jadx_core::api::plugins::utils::utils;
use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_java::java::hash::list_hash;
use jadx_java::java::{JStr, JStrBuilder, JavaHash};

/// Java `public class DexMethodProto implements IMethodProto` (TYPES.tsv scope `value`,
/// equality `java`). Fields per OWNERSHIP.tsv: `argTypes: List<String>` -> `Vec<JStr>` (owned,
/// final; the constructor's list is taken by value), `returnType: String` -> `Option<JStr>` (null
/// for a NO_INDEX `return_type_idx`, `SectionReader.getMethodProto`).
/// `Clone` backs `IMethodProto::clone_box` (Java's `copy()` shares the immutable proto).
#[derive(Clone, Debug)]
pub struct DexMethodProto {
	arg_types: Vec<JStr>,
	return_type: Option<JStr>,
}

jadx_java::java_object!(DexMethodProto, "jadx.plugins.input.dex.sections.DexMethodProto");

impl DexMethodProto {
	/// Java `public DexMethodProto(List<String> argTypes, String returnType)`.
	pub fn new(arg_types: Vec<JStr>, return_type: Option<JStr>) -> Self {
		DexMethodProto {
			return_type,
			arg_types,
		}
	}

	/// Java `boolean equals(Object other)`. `other` is `Object`, so it may be any `IMethodProto`
	/// (or null: `instanceof` is then false).
	pub fn java_equals(&self, other: Option<&dyn IMethodProto>) -> bool {
		let Some(other) = other else {
			return false;
		};
		// JAVA: this == other
		if std::ptr::addr_eq(self as *const Self, other as *const dyn IMethodProto) {
			return true;
		}
		// JAVA: argTypes.equals(that.getArgTypes()) && returnType.equals(that.getReturnType())
		self.arg_types.as_slice() == other.get_arg_types()
			&& Some(self.return_type.as_ref().expect(
				"NullPointerException: Cannot invoke \"String.equals(Object)\" because \"this.returnType\" is null",
			)) == other.get_return_type().as_ref()
	}

	/// Java `int hashCode()`: `31 * argTypes.hashCode() + returnType.hashCode()`.
	pub fn java_hash(&self) -> i32 {
		list_hash(&self.arg_types).wrapping_mul(31).wrapping_add(
			self.return_type
				.as_ref()
				.expect("NullPointerException: Cannot invoke \"String.hashCode()\" because \"this.returnType\" is null")
				.java_hash(),
		)
	}

	/// Java `String toString()`: `"(" + Utils.listToStr(argTypes) + ")" + returnType`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("(");
		// JAVA: Utils.listToStr(argTypes)
		let arg_list: JStr = utils::list_to_str(Some(&self.arg_types));
		sb.append(&arg_list);
		sb.append_str(")");
		sb.append_nullable(self.return_type.as_ref());
		sb.build()
	}
}

impl IMethodProto for DexMethodProto {
	/// Java `String getReturnType()`.
	fn get_return_type(&self) -> Option<JStr> {
		self.return_type.clone()
	}

	/// Java `List<String> getArgTypes()`: live view of the internal list.
	fn get_arg_types(&self) -> &[JStr] {
		&self.arg_types
	}

	/// Java `boolean equals(Object other)` dispatched on the dynamic type.
	fn java_equals(&self, other: Option<&dyn IMethodProto>) -> bool {
		DexMethodProto::java_equals(self, other)
	}

	/// Java `int hashCode()` dispatched on the dynamic type.
	fn java_hash(&self) -> i32 {
		DexMethodProto::java_hash(self)
	}

	/// Java `String toString()` dispatched on the dynamic type.
	fn to_jstring(&self) -> JStr {
		DexMethodProto::to_jstring(self)
	}

	/// Rust-only copy (see the struct doc): protos are immutable, so a clone is observably equal.
	fn clone_box(&self) -> Box<dyn IMethodProto> {
		Box::new(self.clone())
	}
}

impl PartialEq for DexMethodProto {
	fn eq(&self, other: &Self) -> bool {
		let other: &dyn IMethodProto = other;
		self.java_equals(Some(other))
	}
}

impl Eq for DexMethodProto {}

impl JavaHash for DexMethodProto {
	fn java_hash(&self) -> i32 {
		DexMethodProto::java_hash(self)
	}
}

impl fmt::Display for DexMethodProto {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		fmt::Display::fmt(&self.to_jstring(), f)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use jadx_java::java::exceptions::{install_panic_hook, java_try};

	/// A NO_INDEX return type is kept as null: `toString` prints "null" and `hashCode` throws the
	/// NPE that `returnType.hashCode()` throws in Java.
	#[test]
	fn null_return_type_is_kept() {
		install_panic_hook();
		let proto = DexMethodProto::new(vec![JStr::from("I")], None);
		assert_eq!(IMethodProto::get_return_type(&proto), None);
		assert_eq!(proto.to_jstring(), "(I)null");
		let e = java_try(|| Ok(proto.java_hash())).unwrap_err();
		assert_eq!(e.class.simple_name(), "NullPointerException");
		assert_eq!(
			e.message.unwrap(),
			"Cannot invoke \"String.hashCode()\" because \"this.returnType\" is null"
		);
	}
}
