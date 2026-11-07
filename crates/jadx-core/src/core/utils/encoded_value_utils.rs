// Ported from jadx-core/src/main/java/jadx/core/utils/EncodedValueUtils.java

//! Java `public class EncodedValueUtils` (static helpers → free functions).
//!
//! Calling convention: every helper builds instructions or literal args, which are allocated in
//! the current method body, so each takes `cx: &mut Ctx` first. Java's `RootNode root` parameter is
//! `cx.root` (it cannot be passed next to `cx`), so it is dropped, as in `insn_utils`.
//!
//! The Java `Object` result of `convertToConstValue` ("LiteralArg, String, ArgType or null") is the
//! `ConstValue` enum defined here and shared with `InsnUtils.getConstValueByArg/ByInsn`.

use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::i_method_handle::IMethodHandle;
use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_input_api::api::plugins::input::data::method_handle_type::MethodHandleType;

use crate::core::dex::info::class_info;
use crate::core::dex::info::field_info;
use crate::core::dex::info::method_info;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg;
use crate::core::dex::instructions::args::literal_arg;
use crate::core::dex::instructions::args::primitive_type::PrimitiveType;
use crate::core::dex::instructions::const_class_node::ConstClassNode;
use crate::core::dex::instructions::const_string_node::ConstStringNode;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::invoke_type::InvokeType;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, FieldInfoId, InsnId};
use crate::java::list::JList;
use crate::java::{JStr, JStrBuilder};
use crate::jthrow;
use jadx_java::shared::Shared;

/// Java `Object` constant value returned by `convertToConstValue` (and
/// `InsnUtils.getConstValueByArg/ByInsn`): "LiteralArg, String, ArgType or null" — `null` is
/// `Option::None` at the use sites.
#[derive(Clone)]
pub enum ConstValue {
	/// Java `LiteralArg` (an `InsnArg` of kind `LiteralArg` in the current body).
	Literal(ArgId),
	/// Java `String`.
	Str(JStr),
	/// Java `ArgType`.
	Type(ArgType),
}

/// Java `Float.floatToIntBits` (canonical NaN).
fn float_to_int_bits(v: f32) -> i32 {
	if v.is_nan() {
		0x7fc0_0000
	} else {
		v.to_bits() as i32
	}
}

/// Java `Double.doubleToLongBits` (canonical NaN).
fn double_to_long_bits(v: f64) -> i64 {
	if v.is_nan() {
		0x7ff8_0000_0000_0000
	} else {
		v.to_bits() as i64
	}
}

/// Return constant literal from {@code jadx.api.plugins.input.data.annotations.EncodedValue}
///
/// @return LiteralArg, String, ArgType or null
///
/// Java `@Nullable public static Object convertToConstValue(EncodedValue encodedValue)`.
pub fn convert_to_const_value(cx: &mut Ctx<'_>, encoded_value: Option<&EncodedValue>) -> Option<ConstValue> {
	let Some(encoded_value) = encoded_value else {
		return None;
	};
	let value = encoded_value.get_value();
	match encoded_value.get_type() {
		EncodedType::ENCODED_NULL => Some(ConstValue::Literal(insn_arg::lit_long_arg_type(
			cx,
			0,
			Some(arg_type::OBJECT.clone()),
		))),
		EncodedType::ENCODED_BOOLEAN => {
			// Java `Boolean.TRUE.equals(value)`: false for any non-Boolean payload.
			if matches!(value, EncodedVal::Bool(true)) {
				Some(ConstValue::Literal(literal_arg::lit_true(cx)))
			} else {
				Some(ConstValue::Literal(literal_arg::lit_false(cx)))
			}
		}
		EncodedType::ENCODED_BYTE => {
			let v = match value {
				EncodedVal::Byte(v) => *v,
				EncodedVal::Null => panic!("NPE: (Byte) null unboxed"),
				_ => panic!("ClassCastException: EncodedValue value is not a Byte"),
			};
			Some(ConstValue::Literal(insn_arg::lit_long_arg_type(cx, v as i64, Some(arg_type::BYTE.clone()))))
		}
		EncodedType::ENCODED_SHORT => {
			let v = match value {
				EncodedVal::Short(v) => *v,
				EncodedVal::Null => panic!("NPE: (Short) null unboxed"),
				_ => panic!("ClassCastException: EncodedValue value is not a Short"),
			};
			Some(ConstValue::Literal(insn_arg::lit_long_arg_type(cx, v as i64, Some(arg_type::SHORT.clone()))))
		}
		EncodedType::ENCODED_CHAR => {
			let v = match value {
				EncodedVal::Char(v) => *v,
				EncodedVal::Null => panic!("NPE: (Character) null unboxed"),
				_ => panic!("ClassCastException: EncodedValue value is not a Character"),
			};
			Some(ConstValue::Literal(insn_arg::lit_long_arg_type(cx, v as i64, Some(arg_type::CHAR.clone()))))
		}
		EncodedType::ENCODED_INT => {
			let v = match value {
				EncodedVal::Int(v) => *v,
				EncodedVal::Null => panic!("NPE: (Integer) null unboxed"),
				_ => panic!("ClassCastException: EncodedValue value is not an Integer"),
			};
			Some(ConstValue::Literal(insn_arg::lit_long_arg_type(cx, v as i64, Some(arg_type::INT.clone()))))
		}
		EncodedType::ENCODED_LONG => {
			let v = match value {
				EncodedVal::Long(v) => *v,
				EncodedVal::Null => panic!("NPE: (Long) null unboxed"),
				_ => panic!("ClassCastException: EncodedValue value is not a Long"),
			};
			Some(ConstValue::Literal(insn_arg::lit_long_arg_type(cx, v, Some(arg_type::LONG.clone()))))
		}
		EncodedType::ENCODED_FLOAT => {
			let v = match value {
				EncodedVal::Float(v) => *v,
				EncodedVal::Null => panic!("NPE: (Float) null unboxed"),
				_ => panic!("ClassCastException: EncodedValue value is not a Float"),
			};
			// Java widens the int bits to long (sign extension).
			Some(ConstValue::Literal(insn_arg::lit_long_arg_type(
				cx,
				float_to_int_bits(v) as i64,
				Some(arg_type::FLOAT.clone()),
			)))
		}
		EncodedType::ENCODED_DOUBLE => {
			let v = match value {
				EncodedVal::Double(v) => *v,
				EncodedVal::Null => panic!("NPE: (Double) null unboxed"),
				_ => panic!("ClassCastException: EncodedValue value is not a Double"),
			};
			Some(ConstValue::Literal(insn_arg::lit_long_arg_type(
				cx,
				double_to_long_bits(v),
				Some(arg_type::DOUBLE.clone()),
			)))
		}
		EncodedType::ENCODED_STRING => {
			// noinspection RedundantCast
			match value {
				EncodedVal::String(s) => Some(ConstValue::Str(s.clone())),
				EncodedVal::Null => None,
				_ => panic!("ClassCastException: EncodedValue value is not a String"),
			}
		}

		EncodedType::ENCODED_TYPE => {
			let s = match value {
				EncodedVal::Type(s) => s,
				EncodedVal::Null => panic!("NPE: ArgType.parse(null)"),
				_ => panic!("ClassCastException: EncodedValue value is not a String"),
			};
			Some(ConstValue::Type(arg_type::parse_string(s)))
		}

		_ => None,
	}
}

/// Java `public static InsnArg convertToInsnArg(RootNode root, EncodedValue value)`.
pub fn convert_to_insn_arg(cx: &mut Ctx<'_>, value: &EncodedValue) -> ArgId {
	let obj = value.get_value();
	match value.get_type() {
		EncodedType::ENCODED_NULL
		| EncodedType::ENCODED_BYTE
		| EncodedType::ENCODED_SHORT
		| EncodedType::ENCODED_CHAR
		| EncodedType::ENCODED_INT
		| EncodedType::ENCODED_LONG
		| EncodedType::ENCODED_FLOAT
		| EncodedType::ENCODED_DOUBLE => {
			// Java `(InsnArg) convertToConstValue(value)`: always a LiteralArg for these types.
			match convert_to_const_value(cx, Some(value)) {
				Some(ConstValue::Literal(arg)) => return arg,
				_ => panic!("ClassCastException: convertToConstValue result is not an InsnArg"),
			}
		}

		EncodedType::ENCODED_BOOLEAN => {
			let b = match obj {
				EncodedVal::Bool(b) => *b,
				EncodedVal::Null => panic!("NPE: (Boolean) null unboxed"),
				_ => panic!("ClassCastException: EncodedValue value is not a Boolean"),
			};
			return insn_arg::lit_long_arg_type(cx, if b { 0 } else { 1 }, Some(arg_type::BOOLEAN.clone()));
		}
		EncodedType::ENCODED_STRING => {
			let s = match obj {
				EncodedVal::String(s) => Some(s.clone()),
				// JAVA: new ConstStringNode((String) null)
				EncodedVal::Null => None,
				_ => panic!("ClassCastException: EncodedValue value is not a String"),
			};
			let insn = ConstStringNode::new(cx, s);
			return insn_arg::wrap_arg(cx, insn);
		}
		EncodedType::ENCODED_TYPE => {
			let s = match obj {
				EncodedVal::Type(s) => s,
				EncodedVal::Null => panic!("NPE: ArgType.parse(null)"),
				_ => panic!("ClassCastException: EncodedValue value is not a String"),
			};
			let insn = ConstClassNode::new(cx, arg_type::parse_string(s));
			return insn_arg::wrap_arg(cx, insn);
		}
		EncodedType::ENCODED_METHOD_TYPE => {
			let proto: &dyn IMethodProto = match obj {
				EncodedVal::MethodType(p) => &**p,
				EncodedVal::Null => panic!("NPE: null IMethodProto"),
				_ => panic!("ClassCastException: EncodedValue value is not an IMethodProto"),
			};
			let insn = build_method_type(cx, proto);
			return insn_arg::wrap_arg(cx, insn);
		}
		EncodedType::ENCODED_METHOD_HANDLE => {
			let handle = match obj {
				EncodedVal::MethodHandle(h) => h,
				EncodedVal::Null => panic!("NPE: null IMethodHandle"),
				_ => panic!("ClassCastException: EncodedValue value is not an IMethodHandle"),
			};
			let insn = build_method_handle(cx, handle);
			return insn_arg::wrap_arg(cx, insn);
		}

		_ => {}
	}
	jthrow!(JADX_RUNTIME_EXCEPTION, "Unsupported type for raw invoke-custom: {}", value.get_type().to_jstring());
}

/// Java `private static InvokeNode buildMethodType(RootNode root, IMethodProto methodProto)`.
fn build_method_type(cx: &mut Ctx<'_>, method_proto: &dyn IMethodProto) -> InsnId {
	let ret_type = arg_type::parse_string_nullable(method_proto.get_return_type().as_ref());
	let arg_types: JList<ArgType> = utils::collection_map(method_proto.get_arg_types(), |t| arg_type::parse_string(t));
	let mut call_types: JList<ArgType> = JList::with_capacity(1 + arg_types.len());
	call_types.add(ret_type);
	call_types.add_all(arg_types.iter().cloned());
	let mth_type = arg_type::object(&JStr::from("java.lang.invoke.MethodType"));
	let cls = class_info::from_type(cx.root, &mth_type);
	let call_types_size = call_types.len() as i32;
	let mth = method_info::from_details(cx.root, cls, JStr::from("methodType"), call_types.clone(), mth_type);
	let invoke = InvokeNode::new_method_info_invoke_type_int(cx, mth, InvokeType::STATIC, call_types_size);
	for type_ in call_types.iter() {
		let arg_insn: InsnId;
		if type_.is_primitive() {
			let prim = type_.get_primitive_type().expect("NPE: primitive ArgType without PrimitiveType");
			let field = get_type_field(cx, prim);
			arg_insn = IndexInsnNode::new(cx, InsnType::SGET, InsnIndex::Field(field), 0);
		} else {
			arg_insn = ConstClassNode::new(cx, type_.clone());
		}
		let wrapped = insn_arg::wrap_arg(cx, arg_insn);
		InsnNode::add_arg(cx, invoke, wrapped);
	}
	invoke
}

/// Java `public static FieldInfo getTypeField(RootNode root, PrimitiveType type)`.
///
/// Touches only root data, but keeps the `cx` convention of this file (Java's `root` is
/// `cx.root`); `ClassInfo.fromType(root, null)` for OBJECT/ARRAY is the Java NPE.
pub fn get_type_field(cx: &mut Ctx<'_>, type_: PrimitiveType) -> FieldInfoId {
	let box_type = type_.get_box_type().expect("NPE: PrimitiveType.getBoxType() is null");
	let box_cls = class_info::from_type(cx.root, &box_type);
	field_info::from(cx.root, box_cls, JStr::from("TYPE"), box_type)
}

/// Build `MethodHandles.lookup().find{type}(methodCls, methodName, methodType)`
///
/// Java `private static InsnNode buildMethodHandle(RootNode root, IMethodHandle methodHandle)`.
fn build_method_handle(cx: &mut Ctx<'_>, method_handle: &Shared<dyn IMethodHandle>) -> InsnId {
	let handle_type = method_handle.get().get_type();
	if handle_type.is_field() {
		// TODO: lookup for field
		let mut sb = JStrBuilder::new();
		sb.append_str("FIELD:");
		match method_handle.get().get_field_ref() {
			Some(field_ref) => sb.append(&field_ref.get().to_jstring()),
			None => sb.append_str("null"),
		};
		return ConstStringNode::new(cx, Some(sb.build()));
	}
	let method_ref = method_handle.get().get_method_ref().expect("NPE: IMethodHandle.getMethodRef() is null");
	method_ref.get().load();

	let lookup_cls = class_info::from_name(cx.root, &JStr::from("java.lang.invoke.MethodHandles.Lookup"));
	let find_method_name = get_find_method_name(handle_type);
	// Java `Arrays.asList(...)`.
	let mut find_args: JList<ArgType> = JList::new();
	find_args.add(arg_type::CLASS.clone());
	find_args.add(arg_type::STRING.clone());
	find_args.add(arg_type::object(&JStr::from("java.lang.invoke.MethodType")));
	let find_ret = arg_type::object(&JStr::from("java.lang.invoke.MethodHandle"));
	let find_method = method_info::from_details(cx.root, lookup_cls, find_method_name, find_args, find_ret);

	let invoke = InvokeNode::new_method_info_invoke_type_int(cx, find_method, InvokeType::DIRECT, 4);
	let lookup_arg = build_lookup_arg(cx);
	InsnNode::add_arg(cx, invoke, lookup_arg);
	let parent_cls_type = method_ref.get().get_parent_class_type();
	let cls_insn = ConstClassNode::new(cx, arg_type::object(&parent_cls_type));
	let cls_arg = insn_arg::wrap_arg(cx, cls_insn);
	InsnNode::add_arg(cx, invoke, cls_arg);
	let name = method_ref.get().get_name();
	let name_insn = ConstStringNode::new(cx, Some(name));
	let name_arg = insn_arg::wrap_arg(cx, name_insn);
	InsnNode::add_arg(cx, invoke, name_arg);
	let mth_type_insn = {
		let guard = method_ref.get();
		let proto: &dyn IMethodProto = &*guard;
		build_method_type(cx, proto)
	};
	let mth_type_arg = insn_arg::wrap_arg(cx, mth_type_insn);
	InsnNode::add_arg(cx, invoke, mth_type_arg);
	invoke
}

/// Java `public static InsnArg buildLookupArg(RootNode root)`.
pub fn build_lookup_arg(cx: &mut Ctx<'_>) -> ArgId {
	let lookup_type = arg_type::object(&JStr::from("java.lang.invoke.MethodHandles.Lookup"));
	let cls = class_info::from_name(cx.root, &JStr::from("java.lang.invoke.MethodHandles"));
	let mth = method_info::from_details(cx.root, cls, JStr::from("lookup"), JList::empty_list(), lookup_type);
	let invoke = InvokeNode::new_method_info_invoke_type_int(cx, mth, InvokeType::STATIC, 0);
	insn_arg::wrap_arg(cx, invoke)
}

/// Java `private static String getFindMethodName(MethodHandleType type)`.
fn get_find_method_name(type_: MethodHandleType) -> JStr {
	match type_ {
		MethodHandleType::INVOKE_STATIC => JStr::from("findStatic"),
		MethodHandleType::INVOKE_CONSTRUCTOR => JStr::from("findConstructor"),
		MethodHandleType::INVOKE_INSTANCE | MethodHandleType::INVOKE_DIRECT | MethodHandleType::INVOKE_INTERFACE => {
			JStr::from("findVirtual")
		}

		_ => {
			let mut sb = JStrBuilder::new();
			sb.append_str("<");
			sb.append(&type_.to_jstring());
			sb.append_char('>' as u16);
			sb.build()
		}
	}
}
