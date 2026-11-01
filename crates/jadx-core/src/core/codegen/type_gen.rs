// Ported from jadx-core/src/main/java/jadx/core/codegen/TypeGen.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::literal_arg::LiteralArg;
use crate::core::dex::instructions::args::primitive_type::PrimitiveType;
use crate::core::dex::nodes::i_dex_node::IDexNode;
use crate::api::data::i_rename_node::IRenameNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::exceptions::jadx_runtime_exception;
use crate::core::utils::string_utils::{self, StringUtils};
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::ArgId;
use crate::java::exceptions;
use crate::java::fmt as jfmt;
use crate::java::{JList, JStr, JStrBuilder};

// Java: private static final Logger LOG = LoggerFactory.getLogger(TypeGen.class);
// -> `tracing` macros at the call sites.

// Java: private TypeGen() {} -- utility class, no instances; static methods are free functions.

/// Java `Float.intBitsToFloat(int)`.
fn int_bits_to_float(bits: i32) -> f32 {
	f32::from_bits(bits as u32)
}

/// Java `Double.longBitsToDouble(long)`.
fn long_bits_to_double(bits: i64) -> f64 {
	f64::from_bits(bits as u64)
}

/// Java `public static String signature(ArgType type)`.
pub fn signature(r#type: &ArgType) -> JStr {
	// Java switch/compare on `getPrimitiveType()`; null (unknown type) compares unequal to
	// OBJECT/ARRAY and then NPEs on `stype.getShortName()`.
	let stype = r#type.get_primitive_type();
	if stype == Some(PrimitiveType::OBJECT) {
		return utils::make_qualified_object_name(&r#type.get_object());
	}
	if stype == Some(PrimitiveType::ARRAY) {
		let mut sb = JStrBuilder::new();
		sb.append_char(b'[' as u16);
		sb.append(&signature(&r#type.get_array_element().expect("NPE: ArgType.getArrayElement() is null")));
		return sb.build();
	}
	stype.expect("NPE: ArgType.getPrimitiveType() is null").get_short_name()
}

/// Java `public static List<String> signatures(List<ArgType> types)`.
pub fn signatures(types: &[ArgType]) -> JList<JStr> {
	utils::collection_map(types, |t| signature(t))
}

/// Java `public static String literalToString(LiteralArg arg, IDexNode dexNode, boolean fallback)`.
///
/// Convert literal arg to string (preferred method)
pub fn literal_to_string_literal_arg_i_dex_node_boolean<N: IDexNode>(
	cx: &Ctx,
	arg: ArgId,
	dex_node: <N as IRenameNode>::Id,
	fallback: bool,
) -> JStr {
	let lit = LiteralArg::get_literal(cx, arg);
	let r#type = cx.body().args[arg].typed.type_.clone();
	let root: &RootNode = &*cx.root;
	let string_utils = <N as IDexNode>::root(root, dex_node).get_string_utils();
	let cast = cx.body().args[arg].typed.attr_node.contains_a_flag(AFlag::EXPLICIT_PRIMITIVE_TYPE);
	literal_to_string_long_arg_type_string_utils_boolean_boolean(lit, r#type.as_ref(), string_utils, fallback, cast)
}

/// Java `public static String literalToString(long lit, ArgType type, IDexNode dexNode, boolean fallback)`.
///
/// Convert literal value to string according to value type
///
/// @throws JadxRuntimeException for incorrect type or literal value
pub fn literal_to_string_long_arg_type_i_dex_node_boolean<N: IDexNode>(
	root: &RootNode,
	lit: i64,
	r#type: Option<&ArgType>,
	dex_node: <N as IRenameNode>::Id,
	fallback: bool,
) -> JStr {
	literal_to_string_long_arg_type_string_utils_boolean_boolean(
		lit,
		r#type,
		<N as IDexNode>::root(root, dex_node).get_string_utils(),
		fallback,
		false,
	)
}

/// Java `public static String literalToString(long lit, ArgType type, StringUtils stringUtils,
/// boolean fallback, boolean cast)`.
pub fn literal_to_string_long_arg_type_string_utils_boolean_boolean(
	lit: i64,
	r#type: Option<&ArgType>,
	string_utils: &StringUtils,
	fallback: bool,
	cast: bool,
) -> JStr {
	if r#type.is_none() || !r#type.unwrap().is_type_known() {
		let n = JStr::from(lit.to_string());
		if fallback && lit.wrapping_abs() > 100 {
			let mut sb = JStrBuilder::new();
			sb.append(&n).append_str("(0x").append_str(&jfmt::long_to_hex_string(lit));
			if r#type.is_none() || r#type.unwrap().contains(PrimitiveType::FLOAT) {
				sb.append_str(", float:").append_str(&jfmt::float_to_string(int_bits_to_float(lit as i32)));
			}
			if r#type.is_none() || r#type.unwrap().contains(PrimitiveType::DOUBLE) {
				sb.append_str(", double:").append_str(&jfmt::double_to_string(long_bits_to_double(lit)));
			}
			sb.append_char(b')' as u16);
			return sb.build();
		}
		return n;
	}
	let r#type = r#type.unwrap();

	// Java `switch (type.getPrimitiveType())`: a null enum NPEs.
	match r#type.get_primitive_type().expect("NPE: ArgType.getPrimitiveType() is null") {
		PrimitiveType::BOOLEAN => {
			if lit == 0 {
				JStr::from("false")
			} else {
				JStr::from("true")
			}
		}
		PrimitiveType::CHAR => string_utils.unescape_char_char_boolean(lit as u16, cast),
		PrimitiveType::BYTE => string_utils.format_byte(lit, cast),
		PrimitiveType::SHORT => string_utils.format_short(lit, cast),
		PrimitiveType::INT => string_utils.format_integer(lit, cast),
		PrimitiveType::LONG => string_utils.format_long(lit, cast),
		PrimitiveType::FLOAT => string_utils::format_float(int_bits_to_float(lit as i32)),
		PrimitiveType::DOUBLE => string_utils::format_double(long_bits_to_double(lit)),

		PrimitiveType::OBJECT | PrimitiveType::ARRAY => {
			if lit != 0 {
				tracing::warn!("Wrong object literal: {} for type: {}", lit, r#type.to_jstring());
				return JStr::from(lit.to_string());
			}
			JStr::from("null")
		}

		_ => {
			let mut sb = JStrBuilder::new();
			sb.append_str("Unknown type in literalToString: ").append(&r#type.to_jstring());
			exceptions::throw(jadx_runtime_exception::new_string(Some(sb.build())));
		}
	}
}

/// Java `@Nullable public static String literalToRawString(LiteralArg arg)`.
pub fn literal_to_raw_string(cx: &Ctx, arg: ArgId) -> Option<JStr> {
	let r#type = cx.body().args[arg].typed.type_.clone();
	let Some(r#type) = r#type else {
		return None;
	};
	let lit = LiteralArg::get_literal(cx, arg);
	// Java `switch (type.getPrimitiveType())`: a null enum NPEs.
	match r#type.get_primitive_type().expect("NPE: ArgType.getPrimitiveType() is null") {
		PrimitiveType::BOOLEAN => {
			if lit == 0 {
				Some(JStr::from("false"))
			} else {
				Some(JStr::from("true"))
			}
		}
		PrimitiveType::CHAR => Some(JStr::from_utf16(&[lit as u16])),

		PrimitiveType::BYTE | PrimitiveType::SHORT | PrimitiveType::INT | PrimitiveType::LONG => {
			Some(JStr::from(lit.to_string()))
		}

		PrimitiveType::FLOAT => Some(JStr::from(jfmt::float_to_string(int_bits_to_float(lit as i32)))),
		PrimitiveType::DOUBLE => Some(JStr::from(jfmt::double_to_string(long_bits_to_double(lit)))),

		PrimitiveType::OBJECT | PrimitiveType::ARRAY => {
			if lit != 0 {
				tracing::warn!("Wrong object literal: {} for type: {}", lit, r#type.to_jstring());
				return Some(JStr::from(lit.to_string()));
			}
			Some(JStr::from("null"))
		}

		_ => None,
	}
}

