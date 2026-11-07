// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/invokedynamic/CustomRawCall.java

//! Java `public class CustomRawCall` (static utility class: no instances, no state).
//!
//! Static methods → free functions. `build` allocates insns and args in the method body being
//! decoded, so it takes `cx` (PORTING.md calling convention). Java's `RootNode root = mth.root()`
//! is `cx.root`: `MethodNode.root()` returns the caller's root (`MethodNode::root(root, this)`).
//! `List<EncodedValue>` is the call site's value list, read-only here → `&[EncodedValue]`.

use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::i_method_handle::IMethodHandle;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;

use crate::core::dex::info::class_info;
use crate::core::dex::info::method_info;
use crate::core::dex::instructions::args::arg_type;
use crate::core::dex::instructions::args::insn_arg;
use crate::core::dex::instructions::const_string_node::ConstStringNode;
use crate::core::dex::instructions::invoke_custom_raw_node::InvokeCustomRawNode;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::invokedynamic::invoke_custom_utils;
use crate::core::dex::instructions::invokedynamic::invoke_custom_utils::{MethodProtoValue, NPE_FROM_METHOD_PROTO};
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::utils::encoded_value_utils::{build_lookup_arg, convert_to_insn_arg};
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId, MethodId, Shared};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::{JList, JStr, JStrBuilder};
use crate::jthrow;

/// Java `public static InsnNode build(MethodNode mth, InsnData insn, boolean isRange,
/// List<EncodedValue> values)`.
///
/// Show `invoke-custom` similar to polymorphic call.
pub fn build(cx: &mut Ctx<'_>, mth: MethodId, insn: &dyn InsnData, is_range: bool, values: &[EncodedValue]) -> InsnId {
	// JAVA: (IMethodHandle) values.get(0).getValue(): a null casts fine and NPEs only at
	// `resolveHandle.getType()`, after buildArgs (which may add warn comments) has run
	let resolve_handle: Option<Shared<dyn IMethodHandle>> = match values[0].get_value() {
		EncodedVal::MethodHandle(h) => Some(h.clone()),
		EncodedVal::Null => None,
		other => other.throw_class_cast("jadx.api.plugins.input.data.IMethodHandle"),
	};
	// JAVA: (String) values.get(1).getValue()
	let invoke_name: Option<JStr> = match values[1].get_value() {
		EncodedVal::String(s) | EncodedVal::Type(s) => Some(s.clone()),
		// JAVA: (String) null casts fine and becomes a null MethodInfo name (no throw here)
		EncodedVal::Null => None,
		other => other.throw_class_cast("java.lang.String"),
	};
	// JAVA: (IMethodProto) values.get(2).getValue(): an ENCODED_METHOD ref casts too
	// (`IMethodRef extends IMethodProto`), and a null NPEs only inside fromMethodProto
	let invoke_proto = MethodProtoValue::cast(&values[2]);
	let resolve_args = build_args(cx, mth, values);

	let resolve_handle = resolve_handle.expect(
		"NullPointerException: Cannot invoke \"jadx.api.plugins.input.data.IMethodHandle.getType()\" because \"resolveHandle\" is null",
	);
	if resolve_handle.get().get_type().is_field() {
		jthrow!(JADX_RUNTIME_EXCEPTION, "Field handle not yet supported");
	}

	// JAVA: RootNode root = mth.root();
	// JAVA: MethodInfo.fromRef(root, resolveHandle.getMethodRef()): a null ref NPEs inside fromRef
	let resolve_method_ref = resolve_handle
		.get()
		.get_method_ref()
		.expect("NPE: resolveHandle.getMethodRef() is null");
	let resolve_mth = method_info::from_ref(cx.root, &mut *resolve_method_ref.get());
	let resolve_invoke_type = invoke_custom_utils::convert_invoke_type(resolve_handle.get().get_type());
	let resolve = InvokeNode::new_method_info_invoke_type_int(
		cx,
		resolve_mth,
		resolve_invoke_type,
		resolve_args.len() as i32,
	);
	for arg in resolve_args.into_items() {
		InsnNode::add_arg(cx, resolve, arg);
	}

	// type will be known at runtime
	let invoke_cls = class_info::from_type(cx.root, &arg_type::OBJECT);
	let invoke_mth = invoke_proto
		.with(|p| method_info::from_method_proto(cx.root, invoke_cls, invoke_name, p.expect(NPE_FROM_METHOD_PROTO)));
	let custom_raw_node = InvokeCustomRawNode::new_invoke_node_method_info_insn_data_boolean(
		cx,
		resolve,
		invoke_mth,
		insn,
		is_range,
	);
	// JAVA: the caller's list is stored by reference; the caller's copy is not read after this call
	InvokeCustomRawNode::set_call_site_values(cx, custom_raw_node, Some(JList::from(values.to_vec())));
	custom_raw_node
}

/// Java `private static List<InsnArg> buildArgs(MethodNode mth, List<EncodedValue> values)`.
fn build_args(cx: &mut Ctx<'_>, mth: MethodId, values: &[EncodedValue]) -> JList<ArgId> {
	let values_count = values.len();
	let mut list: JList<ArgId> = JList::with_capacity(values_count);
	// JAVA: RootNode root = mth.root();
	// use `java.lang.invoke.MethodHandles.lookup()` as first arg
	list.add(build_lookup_arg(cx));
	for i in 1..values_count {
		let value = &values[i];
		match java_try(|| Ok(convert_to_insn_arg(cx, value))) {
			Ok(arg) => list.add(arg),
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				// JAVA: mth.addWarnComment("Failed to build arg in invoke-custom insn: " + value, e);
				let mut warn = JStrBuilder::new();
				warn.append_str("Failed to build arg in invoke-custom insn: ");
				warn.append(&value.to_jstring());
				MethodNode::add_warn_comment_string_throwable(cx.root, mth, warn.build(), e);
				// JAVA: list.add(InsnArg.wrapArg(new ConstStringNode(value.toString())));
				let str_insn = ConstStringNode::new(cx, Some(value.to_jstring()));
				list.add(insn_arg::wrap_arg(cx, str_insn));
			}
			// not an `Exception` (an `Error`): Java's catch does not apply, keep unwinding
			Err(e) => throw(e),
		}
	}
	list
}
