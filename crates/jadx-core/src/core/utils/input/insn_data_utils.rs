// Ported from jadx-core/src/main/java/jadx/core/utils/input/InsnDataUtils.java

use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedVal;
use jadx_input_api::api::plugins::input::data::i_call_site::ICallSite;
use jadx_input_api::api::plugins::input::data::i_method_handle::IMethodHandle;
use jadx_input_api::api::plugins::input::data::i_method_ref::IMethodRef;
use jadx_input_api::api::plugins::input::data::impl_::call_site::CallSite;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_input_api::api::plugins::input::insns::insn_index_type::InsnIndexType;

use crate::ir::Shared;

// Java `public class InsnDataUtils`: only static methods, so they are free functions in this
// module (PORTING.md "Java → Rust patterns"). No constructor, no fields. None of the methods is
// overloaded in OVERLOADS.tsv, so each keeps its plain snake_case name. None touches a body or
// unit, so no `cx` is taken.

/// Java `@Nullable public static ICallSite getCallSite(InsnData insnData)`.
pub fn get_call_site(insn_data: &dyn InsnData) -> Option<Shared<dyn ICallSite>> {
	if insn_data.get_index_type() != InsnIndexType::CALL_SITE {
		return None;
	}
	let payload = insn_data.get_payload();
	if let Some(payload) = payload {
		// JAVA: return (ICallSite) payload;
		// The only ICallSite implementor in scope is `CallSite`; any other payload is Java's
		// ClassCastException at the cast.
		let call_site = payload
			.downcast::<CallSite>(|a| a)
			.expect("ClassCastException: payload is not ICallSite in InsnDataUtils.getCallSite()");
		return Some(call_site.upcast::<dyn ICallSite>(|a| a as _));
	}
	Some(insn_data.get_index_as_call_site())
}

/// Java `@Nullable public static IMethodRef getMethodRef(InsnData insnData)`.
pub fn get_method_ref(insn_data: &dyn InsnData) -> Option<Shared<dyn IMethodRef>> {
	if insn_data.get_index_type() != InsnIndexType::METHOD_REF {
		return None;
	}
	if insn_data.get_payload().is_some() {
		// JAVA: return (IMethodRef) payload;
		// Once ICustomPayload gains the requested hook, this becomes:
		//   let payload = insn_data.get_payload().unwrap();
		//   return Some(payload.get_ref().as_method_ref(&payload)
		//       .expect("ClassCastException: payload is not IMethodRef in InsnDataUtils.getMethodRef()"));
		todo!(
			"needs jadx-input-api ICustomPayload::as_method_ref (InsnDataUtils.java:37: (IMethodRef) payload \
			 needs a checked cast from Shared<dyn ICustomPayload> to Shared<dyn IMethodRef>; Shared::downcast \
			 takes a concrete type and the IMethodRef implementor DexMethodRef lives in jadx-dex-input, which \
			 is not a jadx-core dependency)"
		);
	}
	Some(insn_data.get_index_as_method())
}

/// Java `@Nullable public static IMethodHandle getMethodHandleAt(ICallSite callSite, int argNum)`.
///
/// `call_site` is `None` for Java's null. The lock on the call site is held only while reading
/// its values; the returned handle is a clone of the stored one (Java returns the same object).
pub fn get_method_handle_at(call_site: Option<&Shared<dyn ICallSite>>, arg_num: i32) -> Option<Shared<dyn IMethodHandle>> {
	let call_site = call_site?;
	let call_site = call_site.get();
	let values = call_site.get_values();
	if arg_num < values.len() as i32 {
		// JAVA: values.get(argNum) — a negative index is Java's IndexOutOfBoundsException
		let encoded_value = &values[arg_num as usize];
		if encoded_value.get_type() == EncodedType::ENCODED_METHOD_HANDLE {
			// JAVA: (IMethodHandle) encodedValue.getValue()
			return match encoded_value.get_value() {
				EncodedVal::MethodHandle(method_handle) => Some(method_handle.clone()),
				_ => panic!("ClassCastException: value is not IMethodHandle in InsnDataUtils.getMethodHandleAt()"),
			};
		}
	}
	None
}
