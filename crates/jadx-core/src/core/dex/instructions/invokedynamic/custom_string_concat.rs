// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/invokedynamic/CustomStringConcat.java

//! Java `public class CustomStringConcat` (static utility class: no instances, no state).
//!
//! Static methods → free functions. `buildStringConcat` and its helpers allocate insns/args in
//! the method body being decoded, so they take `cx` (PORTING.md calling convention).
//! `List<EncodedValue>` is the call site's value list, read-only here → `&[EncodedValue]`
//! (`ICallSite::get_values`).

use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::method_handle_type::MethodHandleType;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::jadx_error::JadxError;
use crate::core::dex::instructions::args::arg_type;
use crate::core::dex::instructions::args::insn_arg;
use crate::core::dex::instructions::const_class_node::ConstClassNode;
use crate::core::dex::instructions::const_string_node::ConstStringNode;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::utils::encoded_value_utils::{self, ConstValue};
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::{JStr, JStrBuilder, JavaThrowable};

/// Java `public static boolean isStringConcat(List<EncodedValue> values)`.
pub fn is_string_concat(values: &[EncodedValue]) -> bool {
	if values.len() < 4 {
		return false;
	}
	// JAVA: (IMethodHandle) values.get(0).getValue()
	let method_handle = match values[0].get_value() {
		EncodedVal::MethodHandle(h) => h.clone(),
		// JAVA: a null value casts fine, then NPEs on methodHandle.getType()
		EncodedVal::Null => panic!("NPE: methodHandle is null"),
		_ => panic!("ClassCastException: value cannot be cast to IMethodHandle"),
	};
	if method_handle.get().get_type() != MethodHandleType::INVOKE_STATIC {
		return false;
	}
	let method_ref = method_handle.get().get_method_ref();
	let method_ref = method_ref.expect("NPE: methodHandle.getMethodRef() is null");
	if !(method_ref.get().get_name() == "makeConcatWithConstants") {
		return false;
	}
	if !(method_ref.get().get_parent_class_type() == "Ljava/lang/invoke/StringConcatFactory;") {
		return false;
	}
	// JAVA: Objects.equals(values.get(1).getValue(), "makeConcatWithConstants"): true only for a
	// String value (ENCODED_STRING and ENCODED_TYPE both hold a Java String) with equal content.
	let name_matches = match values[1].get_value() {
		EncodedVal::String(s) | EncodedVal::Type(s) => *s == "makeConcatWithConstants",
		_ => false,
	};
	if !name_matches {
		return false;
	}
	if values[3].get_type() != EncodedType::ENCODED_STRING {
		return false;
	}
	true
}

/// Java `public static InsnNode buildStringConcat(InsnData insn, boolean isRange,
/// List<EncodedValue> values)`. `is_range` is unused, as in Java.
pub fn build_string_concat(cx: &mut Ctx<'_>, insn: &dyn InsnData, is_range: bool, values: &[EncodedValue]) -> InsnId {
	let _ = is_range;
	match java_try(|| {
		let args_count = (values.len() as i32).wrapping_sub(3).wrapping_add(insn.get_regs_count());
		let concat = InsnNode::new_insn_type_int(cx, InsnType::STR_CONCAT, args_count);
		// JAVA: (String) values.get(3).getValue()
		let recipe: JStr = match values[3].get_value() {
			EncodedVal::String(s) | EncodedVal::Type(s) => s.clone(),
			// JAVA: (String) null is null, then NPE on recipe.length()
			EncodedVal::Null => panic!("NPE: recipe is null"),
			_ => panic!("ClassCastException: value cannot be cast to String"),
		};
		process_recipe(cx, &recipe, concat, values, insn);
		let res_reg = insn.get_result_reg();
		if res_reg != -1 {
			let res = insn_arg::reg_int_arg_type(cx, res_reg, Some(arg_type::STRING.clone()));
			InsnNode::set_result(cx, concat, Some(res));
		}
		Ok(concat)
	}) {
		Ok(concat) => concat,
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			let nop = InsnNode::new_insn_type_int(cx, InsnType::NOP, 0);
			cx.body_mut().insns[nop].add_a_flag(AFlag::SYNTHETIC);
			let mut msg = JStrBuilder::new();
			msg.append_str("Failed to process dynamic string concat: ");
			match e.get_message() {
				Some(m) => {
					msg.append(m);
				}
				None => {
					msg.append_str("null");
				}
			}
			cx.body_mut().insns[nop]
				.add_attr_i_jadx_attr_type_t(&a_type::JADX_ERROR, JadxError::new(msg.build(), Some(e)));
			nop
		}
		// not an `Exception` (an `Error`): Java's catch does not apply, keep unwinding
		Err(e) => throw(e),
	}
}

/// Java `StringBuilder.appendCodePoint(int)`.
fn append_code_point(sb: &mut JStrBuilder, cp: i32) {
	if cp >= 0x10000 {
		let v = cp - 0x10000;
		sb.append_char((0xD800 + (v >> 10)) as u16);
		sb.append_char((0xDC00 + (v & 0x3FF)) as u16);
	} else {
		sb.append_char(cp as u16);
	}
}

/// Java `private static void processRecipe(String recipe, InsnNode concat, List<EncodedValue>
/// values, InsnData insn)`.
fn process_recipe(cx: &mut Ctx<'_>, recipe: &JStr, concat: InsnId, values: &[EncodedValue], insn: &dyn InsnData) {
	let len = recipe.len_utf16() as i32;
	let mut offset: i32 = 0;
	let mut arg_num: i32 = 0;
	let mut const_num: usize = 4;
	let mut sb = JStrBuilder::new();
	while offset < len {
		let cp = recipe.code_point_at(offset);
		// JAVA: Character.charCount(cp)
		offset += if cp >= 0x10000 { 2 } else { 1 };
		let arg_tag = cp == 1;
		let const_tag = cp == 2;
		if arg_tag || const_tag {
			if sb.len_utf16() != 0 {
				let str_insn = ConstStringNode::new(cx, Some(sb.build()));
				let arg = insn_arg::wrap_arg(cx, str_insn);
				InsnNode::add_arg(cx, concat, arg);
				sb.set_length(0);
			}
			if arg_tag {
				let n = arg_num;
				arg_num += 1;
				let arg = insn_arg::reg_insn_data_int_arg_type(cx, insn, n, Some(arg_type::UNKNOWN.clone()));
				InsnNode::add_arg(cx, concat, arg);
			} else {
				let n = const_num;
				const_num += 1;
				let const_arg = build_insn_arg_from_encoded_value(cx, &values[n]);
				InsnNode::add_arg(cx, concat, const_arg);
			}
		} else {
			append_code_point(&mut sb, cp);
		}
	}
	if sb.len_utf16() != 0 {
		let str_insn = ConstStringNode::new(cx, Some(sb.build()));
		let arg = insn_arg::wrap_arg(cx, str_insn);
		InsnNode::add_arg(cx, concat, arg);
	}
}

/// Java `private static InsnArg buildInsnArgFromEncodedValue(EncodedValue encodedValue)`.
fn build_insn_arg_from_encoded_value(cx: &mut Ctx<'_>, encoded_value: &EncodedValue) -> ArgId {
	let value = encoded_value_utils::convert_to_const_value(cx, Some(encoded_value));
	let value = match value {
		None => return insn_arg::lit_long_arg_type(cx, 0, Some(arg_type::UNKNOWN.clone())),
		Some(v) => v,
	};
	#[allow(unreachable_patterns)]
	match value {
		ConstValue::Literal(lit) => lit,
		ConstValue::Type(t) => {
			let cls_insn = ConstClassNode::new(cx, t);
			insn_arg::wrap_arg(cx, cls_insn)
		}
		ConstValue::Str(s) => {
			let str_insn = ConstStringNode::new(cx, Some(s));
			insn_arg::wrap_arg(cx, str_insn)
		}
		// JAVA: convertToConstValue documents "LiteralArg, String, ArgType or null"; kept for any
		// other ConstValue variant.
		_ => {
			let mut msg = JStrBuilder::new();
			msg.append_str("Can't build insn arg from encoded value: ");
			msg.append(&encoded_value.to_jstring());
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()))
		}
	}
}
