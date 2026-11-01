// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/InvokeCustomBuilder.java

//! Java `public class InvokeCustomBuilder` (static utility class: no instances, no state).
//!
//! The only member, `build`, is a static method → a free function. It allocates insns and args in
//! the method body being decoded, so it takes `cx` (PORTING.md calling convention). `mth` is the
//! `MethodNode` the instruction belongs to (root scope, `MethodId`); it is passed explicitly, as in
//! Java, and used for `mth.addWarn(..)`.
//! `List<EncodedValue>` is the call site's value list, read-only here → `&[EncodedValue]`.

use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::jadx_error::JadxError;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invokedynamic::custom_lambda_call;
use crate::core::dex::instructions::invokedynamic::custom_raw_call;
use crate::core::dex::instructions::invokedynamic::custom_string_concat;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::input::insn_data_utils::get_call_site;
use crate::core::utils::utils::{
	get_stack_trace_throwable, list_to_string_iterable_string_function,
	list_to_string_string_builder_iterable_string_function,
};
use crate::ir::context::Ctx;
use crate::ir::{InsnId, MethodId};
use crate::java::exceptions::{java_try, throw, JavaThrowable, EXCEPTION};
use crate::java::{JStr, JStrBuilder};

/// Java `public static InsnNode build(MethodNode mth, InsnData insn, boolean isRange)`.
pub fn build(cx: &mut Ctx<'_>, mth: MethodId, insn: &dyn InsnData, is_range: bool) -> InsnId {
	match java_try(|| {
		let call_site = match get_call_site(insn) {
			Some(call_site) => call_site,
			None => {
				// JAVA: "Failed to get call site for insn: " + insn
				let insn_str: JStr = todo!(
					"InvokeCustomBuilder.java:26: `\"...\" + insn` needs InsnData.toString(), but the InsnData \
					 trait declares no to_jstring (only DexInsnData has an inherent one)"
				);
				let mut msg = JStrBuilder::new();
				msg.append_str("Failed to get call site for insn: ").append(&insn_str);
				throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()))
			}
		};
		// JAVA: callSite.load(); List<EncodedValue> values = callSite.getValues();
		// The values are copied out of the call site so no lock is held across the calls below.
		call_site.get().load();
		let values: Vec<EncodedValue> = call_site.get().get_values().to_vec();
		if custom_lambda_call::is_lambda_invoke(&values) {
			return Ok(custom_lambda_call::build_lambda_method_call(cx, mth, insn, is_range, &values));
		}
		if custom_string_concat::is_string_concat(&values) {
			return Ok(custom_string_concat::build_string_concat(cx, insn, is_range, &values));
		}
		match java_try(|| Ok(custom_raw_call::build(cx, mth, insn, is_range, &values))) {
			Ok(node) => Ok(node),
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				// JAVA: mth.addWarn("Failed to decode invoke-custom: \n" + Utils.listToString(values, "\n")
				//           + ",\n exception: " + Utils.getStackTrace(e));
				let mut warn = JStrBuilder::new();
				warn.append_str("Failed to decode invoke-custom: \n");
				warn.append(&list_to_string_iterable_string_function(&values, &JStr::from("\n"), |v: &EncodedValue| {
					v.to_jstring()
				}));
				warn.append_str(",\n exception: ");
				warn.append(&get_stack_trace_throwable(&e));
				MethodNode::add_warn(&mut *cx.root, mth, warn.build());

				let nop = InsnNode::new_insn_type_int(cx, InsnType::NOP, 0);
				cx.body_mut().insns[nop].add_a_flag(AFlag::SYNTHETIC);
				// JAVA: new JadxError("Failed to decode invoke-custom: " + values, e)
				let mut err = JStrBuilder::new();
				err.append_str("Failed to decode invoke-custom: ");
				err.append(&list_to_jstring(&values));
				cx.body_mut().insns[nop].add_attr_i_jadx_attr_type_t(&a_type::JADX_ERROR, JadxError::new(err.build(), Some(e)));
				Ok(nop)
			}
			// not an `Exception` (an `Error`): Java's catch does not apply, keep unwinding
			Err(e) => throw(e),
		}
	}) {
		Ok(node) => node,
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			// JAVA: throw new JadxRuntimeException("'invoke-custom' instruction processing error: " + e.getMessage(), e);
			let mut msg = JStrBuilder::new();
			msg.append_str("'invoke-custom' instruction processing error: ");
			match e.get_message() {
				Some(m) => {
					msg.append(m);
				}
				None => {
					msg.append_str("null");
				}
			}
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()).with_cause(e))
		}
		// not an `Exception` (an `Error`): Java's catch does not apply, keep unwinding
		Err(e) => throw(e),
	}
}

/// Java `List<EncodedValue>.toString()` (`AbstractCollection.toString()`): `"[" + elements joined
/// by ", " + "]"`, each element through `EncodedValue.toString()`.
fn list_to_jstring(values: &[EncodedValue]) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_str("[");
	list_to_string_string_builder_iterable_string_function(&mut sb, values, &JStr::from(", "), |v: &EncodedValue| {
		v.to_jstring()
	});
	sb.append_str("]");
	sb.build()
}
