// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/invokedynamic/CustomLambdaCall.java

//! Java `public class CustomLambdaCall` (static utility class: no instances, no state).
//!
//! Static methods → free functions. `buildLambdaMethodCall` and its helpers allocate insns/args in
//! the method body being decoded, so they take `cx` (PORTING.md calling convention). `mth` is the
//! `MethodNode` the instruction belongs to (root scope, `MethodId`), passed explicitly as in Java.
//! `List<EncodedValue>` is the call site's value list, read-only here → `&[EncodedValue]`.

use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::i_method_handle::IMethodHandle;
use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_input_api::api::plugins::input::data::method_handle_type::MethodHandleType;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info::{self, ClassInfo};
use crate::core::dex::info::method_info::{self, MethodInfo};
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg::{self, InsnArg};
use crate::core::dex::instructions::args::named_arg::NamedArg;
use crate::core::dex::instructions::invoke_custom_node::InvokeCustomNode;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::invoke_type::InvokeType;
use crate::core::dex::instructions::invokedynamic::invoke_custom_utils;
use crate::core::dex::instructions::mods::constructor_insn::ConstructorInsn;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId, MethodId, MethodInfoId};
use crate::java::exceptions::{throw, JavaThrowable};
use crate::java::{JList, JStr, JStrBuilder};
use crate::ir::Shared;

/// Java `(IMethodHandle) value.getValue()`.
fn cast_method_handle(value: &EncodedValue) -> Shared<dyn IMethodHandle> {
	match value.get_value() {
		EncodedVal::MethodHandle(h) => h.clone(),
		// JAVA: a null value casts fine, then NPEs on the first call through it
		EncodedVal::Null => panic!("NPE: method handle value is null"),
		_ => panic!("ClassCastException: value cannot be cast to IMethodHandle"),
	}
}

/// Java `(IMethodProto) value.getValue()`.
fn cast_method_proto(value: &EncodedValue) -> &dyn IMethodProto {
	match value.get_value() {
		EncodedVal::MethodType(p) => &**p,
		// JAVA: a null value casts fine, then NPEs on the first call through it
		EncodedVal::Null => panic!("NPE: method proto value is null"),
		_ => panic!("ClassCastException: value cannot be cast to IMethodProto"),
	}
}

/// Expect LambdaMetafactory.metafactory method
///
/// Java `public static boolean isLambdaInvoke(List<EncodedValue> values)`.
pub fn is_lambda_invoke(values: &[EncodedValue]) -> bool {
	if values.len() < 6 {
		return false;
	}
	let mth_ref = &values[0];
	if mth_ref.get_type() != EncodedType::ENCODED_METHOD_HANDLE {
		return false;
	}
	let method_handle = cast_method_handle(mth_ref);
	if method_handle.get().get_type() != MethodHandleType::INVOKE_STATIC {
		return false;
	}
	let method_ref = method_handle.get().get_method_ref().expect("NPE: methodHandle.getMethodRef() is null");
	if !(method_ref.get().get_parent_class_type() == "Ljava/lang/invoke/LambdaMetafactory;") {
		return false;
	}
	let mth_name = method_ref.get().get_name();
	mth_name == "metafactory" || mth_name == "altMetafactory"
}

/// Java `public static InvokeCustomNode buildLambdaMethodCall(MethodNode mth, InsnData insn,
/// boolean isRange, List<EncodedValue> values)`.
pub fn build_lambda_method_call(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	insn: &dyn InsnData,
	is_range: bool,
	values: &[EncodedValue],
) -> InsnId {
	let call_mth_handle = cast_method_handle(&values[4]);
	let handle_type = call_mth_handle.get().get_type();
	if handle_type.is_field() {
		let mut msg = JStrBuilder::new();
		msg.append_str("Not yet supported");
		throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
	}
	let res_node = build_method_call(cx, mth, insn, is_range, values, &call_mth_handle);
	let res_reg = insn.get_result_reg();
	if res_reg != -1 {
		let ret_type = MethodNode::get_return_type(&*cx.root, mth);
		let res = insn_arg::reg_int_arg_type(cx, res_reg, Some(ret_type));
		InsnNode::set_result(cx, res_node, Some(res));
	}
	res_node
}

/// Java `@NotNull private static InvokeCustomNode buildMethodCall(MethodNode mth, InsnData insn,
/// boolean isRange, List<EncodedValue> values, IMethodHandle callMthHandle)`.
fn build_method_call(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	insn: &dyn InsnData,
	is_range: bool,
	values: &[EncodedValue],
	call_mth_handle: &Shared<dyn IMethodHandle>,
) -> InsnId {
	// JAVA: RootNode root = mth.root(); → cx.root
	let lambda_proto = cast_method_proto(&values[2]);
	let mth_parent_cls = MethodNode::get_parent_class(&*cx.root, mth);
	let mth_parent_cls_info = ClassNode::get_class_info(&*cx.root, mth_parent_cls);
	let lambda_info = method_info::from_method_proto(cx.root, mth_parent_cls_info, JStr::from(""), lambda_proto);

	let method_handle_type = call_mth_handle.get().get_type();
	let invoke_custom_node =
		InvokeCustomNode::new_method_info_insn_data_boolean_boolean(cx, lambda_info, insn, false, is_range);
	InvokeCustomNode::set_handle_type(cx, invoke_custom_node, Some(method_handle_type));

	let lambda_ret_type = MethodInfo::get_return_type(&*cx.root, lambda_info);
	let impl_cls = class_info::from_type(cx.root, &lambda_ret_type);
	// JAVA: (String) values.get(1).getValue()
	let impl_name: JStr = match values[1].get_value() {
		EncodedVal::String(s) | EncodedVal::Type(s) => s.clone(),
		// JAVA: (String) null casts fine and becomes a null MethodInfo name; Rust names are non-null
		EncodedVal::Null => panic!("NPE: implName is null"),
		_ => panic!("ClassCastException: value cannot be cast to String"),
	};
	let impl_proto = cast_method_proto(&values[3]);
	let impl_mth_info = method_info::from_method_proto(cx.root, impl_cls, impl_name, impl_proto);
	InvokeCustomNode::set_impl_mth_info(cx, invoke_custom_node, Some(impl_mth_info));

	let call_method_ref = call_mth_handle.get().get_method_ref().expect("NPE: callMthHandle.getMethodRef() is null");
	let call_mth_info = method_info::from_ref(cx.root, &mut *call_method_ref.get());
	let invoke_node = build_invoke_node(cx, method_handle_type, invoke_custom_node, call_mth_info);

	if method_handle_type == MethodHandleType::INVOKE_CONSTRUCTOR {
		let ctr_insn = ConstructorInsn::new_method_node_invoke_node(cx, mth, invoke_node);
		InvokeCustomNode::set_call_insn(cx, invoke_custom_node, Some(ctr_insn));
	} else {
		InvokeCustomNode::set_call_insn(cx, invoke_custom_node, Some(invoke_node));
	}

	let call_mth = cx.root.resolve_method(call_mth_info);
	if let Some(call_mth) = call_mth {
		let call_insn =
			InvokeCustomNode::get_call_insn(cx, invoke_custom_node).expect("NPE: invokeCustomNode.getCallInsn() is null");
		// JAVA: invokeCustomNode.getCallInsn().addAttr(callMth);
		let _ = call_insn;
		// (resolved question 17g) once MethodDetailsAttr exists:
		// cx.body_mut().insns[call_insn].add_attr_i_jadx_attribute(MethodDetails::Mth(call_mth).into_attr());
		todo!(
			"needs i_method_details.rs::MethodDetailsAttr + MethodDetails::into_attr (PORTING 17g; \
			 CustomLambdaCall.java:97: invokeCustomNode.getCallInsn().addAttr(callMth))"
		);
		#[allow(unreachable_code)]
		{
			let call_mth_parent = MethodNode::get_parent_class(&*cx.root, call_mth);
			if MethodNode::get_access_flags(&*cx.root, call_mth).is_synthetic()
				&& ClassNode::java_equals(&*cx.root, call_mth_parent, mth_parent_cls)
			{
				// inline only synthetic methods from same class
				cx.root.arenas.methods[call_mth].add_a_flag(AFlag::DONT_GENERATE);
				InvokeCustomNode::set_inline_insn(cx, invoke_custom_node, true);
			}
		}
	}
	if !InvokeCustomNode::is_inline_insn(cx, invoke_custom_node) {
		let effective_mth_proto = cast_method_proto(&values[5]);
		let args: JList<ArgType> =
			utils::collection_map(effective_mth_proto.get_arg_types(), |t| arg_type::parse_string(t));
		let same_args = *args == *MethodInfo::get_arguments_types(&*cx.root, call_mth_info);
		InvokeCustomNode::set_use_ref(cx, invoke_custom_node, same_args);
	}

	// prevent args inlining into not generated invoke custom node
	let arguments: Vec<ArgId> = InsnNode::get_arguments(cx, invoke_custom_node).to_vec();
	for arg in arguments {
		cx.body_mut().args[arg].add_a_flag(AFlag::DONT_INLINE);
	}
	invoke_custom_node
}

/// Java `@NotNull private static InvokeNode buildInvokeNode(MethodHandleType methodHandleType,
/// InvokeCustomNode invokeCustomNode, MethodInfo callMthInfo)`.
fn build_invoke_node(
	cx: &mut Ctx<'_>,
	method_handle_type: MethodHandleType,
	invoke_custom_node: InsnId,
	call_mth_info: MethodInfoId,
) -> InsnId {
	let invoke_type = invoke_custom_utils::convert_invoke_type(method_handle_type);
	let mut call_args_count = MethodInfo::get_args_count(&*cx.root, call_mth_info);
	let instance_call = invoke_type != InvokeType::STATIC;
	if instance_call {
		call_args_count = call_args_count.wrapping_add(1);
	}
	let invoke_node = InvokeNode::new_method_info_invoke_type_int(cx, call_mth_info, invoke_type, call_args_count);

	// copy insn args
	let args_count = InsnNode::get_args_count(cx, invoke_custom_node);
	for i in 0..args_count {
		let arg = InsnNode::get_arg(cx, invoke_custom_node, i);
		let dup = InsnArg::duplicate(cx, arg);
		InsnNode::add_arg(cx, invoke_node, dup);
	}
	if call_args_count > args_count {
		// fill remaining args with NamedArg
		let mut call_arg_num = args_count;
		if instance_call {
			call_arg_num -= 1; // start from instance type
		}
		let call_arg_types: Vec<ArgType> = MethodInfo::get_arguments_types(&*cx.root, call_mth_info).to_vec();
		for i in args_count..call_args_count {
			let arg_type: ArgType;
			if call_arg_num < 0 {
				// instance arg type
				let decl_class = MethodInfo::get_decl_class(&*cx.root, call_mth_info);
				arg_type = ClassInfo::get_type(&*cx.root, decl_class);
			} else {
				arg_type = call_arg_types[call_arg_num as usize].clone();
				call_arg_num += 1;
			}
			let mut name = JStrBuilder::new();
			name.append_str("v");
			name.append_str(&i.to_string());
			let named = NamedArg::new(cx, name.build(), arg_type);
			InsnNode::add_arg(cx, invoke_node, named);
		}
	}
	invoke_node
}
