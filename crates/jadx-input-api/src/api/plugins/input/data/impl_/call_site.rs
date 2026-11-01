// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/impl/CallSite.java

use std::fmt;

use jadx_java::java::{JStr, JStrBuilder};

use crate::api::plugins::input::data::annotations::encoded_type::EncodedType;
use crate::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use crate::api::plugins::input::data::i_call_site::ICallSite;
use crate::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;

/// Java `public class CallSite implements ICallSite`.
///
/// Value class (TYPES.tsv: scope `value`, equality `identity`); no `equals`/`hashCode` override,
/// so no `PartialEq` or `JavaHash` is derived.
///
/// OWNERSHIP.tsv: `private final List<EncodedValue> values` -> `Vec<EncodedValue>`. The only
/// constructors that call it (`SectionReader.parseEncodedArray`, `ConstPoolReader`) pass a freshly
/// built list, so the vector is taken by value rather than aliased.
pub struct CallSite {
	values: Vec<EncodedValue>,
}

impl CallSite {
	/// Java `public CallSite(List<EncodedValue> values)`. Single constructor, so it is `new`
	/// (no entry in OVERLOADS.tsv).
	pub fn new(values: Vec<EncodedValue>) -> CallSite {
		CallSite { values }
	}

	/// Java `@Override public void load()`.
	///
	/// For each value: `ENCODED_METHOD_HANDLE` loads the `IMethodHandle` value, `ENCODED_METHOD`
	/// loads the `IMethodRef` value, other types do nothing (Java switch without `default`).
	/// The handles are shared objects (`Shared`), so their `load()` is reached through `get()`.
	/// A value whose payload does not match its type is the Java `ClassCastException`.
	pub fn load(&mut self) {
		for value in self.values.iter() {
			match value.get_type() {
				EncodedType::ENCODED_METHOD_HANDLE => match value.get_value() {
					// JAVA: ((IMethodHandle) value.getValue()).load()
					EncodedVal::MethodHandle(method_handle) => method_handle.get().load(),
					_ => panic!("ClassCastException: value is not IMethodHandle in CallSite.load()"),
				},
				EncodedType::ENCODED_METHOD => match value.get_value() {
					// JAVA: ((IMethodRef) value.getValue()).load()
					EncodedVal::Method(method_ref) => method_ref.get().load(),
					_ => panic!("ClassCastException: value is not IMethodRef in CallSite.load()"),
				},
				_ => {}
			}
		}
	}

	/// Java `@Override public String toString()`: `"CallSite{" + values + '}'`.
	///
	/// `values` is a `List`, so `String.valueOf(values)` is `AbstractCollection.toString()`:
	/// `[` + each element's `String.valueOf` joined by `", "` + `]` (an empty list gives `[]`).
	/// Each element prints through `EncodedValue::to_jstring`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("CallSite{");
		// JAVA: values -> String.valueOf(List) -> AbstractCollection.toString()
		sb.append_str("[");
		for (i, value) in self.values.iter().enumerate() {
			if i > 0 {
				sb.append_str(", ");
			}
			let value_text: JStr = value.to_jstring();
			sb.append(&value_text);
		}
		sb.append_str("]");
		sb.append_char('}' as u16);
		sb.build()
	}
}

/// Java `CallSite implements ICallSite` (which extends `ICustomPayload`). `ICustomPayload`
/// declares no members, so the supertrait impl is empty.
impl ICustomPayload for CallSite {}

impl ICallSite for CallSite {
	/// Java `@Override public List<EncodedValue> getValues()`: returns the internal list
	/// (live view), so it is a slice.
	fn get_values(&self) -> &[EncodedValue] {
		&self.values
	}

	/// Java `@Override public void load()`.
	fn load(&mut self) {
		// Inherent method takes priority over the trait method of the same name.
		CallSite::load(self)
	}
}

impl fmt::Display for CallSite {
	/// Root-free leaf type: delegates to `to_jstring` (PORTING.md "toString").
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
