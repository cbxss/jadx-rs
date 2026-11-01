// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/insns/DexInsnInfo.java

//! `public class DexInsnInfo`: value class (TYPES.tsv `value`/`identity`). Instances live in the
//! static tables `INSN_INFO` / `PAYLOAD_INFO` (Java `static {}` -> one `LazyLock` that runs the
//! initializer in Java's order); `get` hands out `&'static` references to them.

use std::sync::LazyLock;

use jadx_input_api::api::plugins::input::insns::insn_index_type::InsnIndexType;
use jadx_input_api::api::plugins::input::insns::opcode::Opcode;
use jadx_java::java::fmt::int_to_hex_string;
use jadx_java::java::util::ConcurrentHashMap;
use jadx_java::java::{JStr, JStrBuilder};

use crate::plugins::input::dex::insns::dex_insn_format;
use crate::plugins::input::dex::insns::dex_insn_format::DexInsnFormat;
use crate::plugins::input::dex::insns::dex_opcodes;

/// Java `public class DexInsnInfo`.
#[derive(Clone, Copy, Debug)]
pub struct DexInsnInfo {
	opcode: i32,
	api_opcode: Opcode,
	format: DexInsnFormat,
	index_type: InsnIndexType,
}

/// Java's two static fields, initialized together by the single `static {}` block.
struct DexInsnInfoStatics {
	/// Java `private static final DexInsnInfo[] INSN_INFO` (null slots -> `None`).
	insn_info: Box<[Option<DexInsnInfo>]>,
	/// Java `private static final Map<Integer, DexInsnInfo> PAYLOAD_INFO` (lookup only).
	payload_info: ConcurrentHashMap<i32, DexInsnInfo>,
}

/// Java `static { ... }`.
static STATICS: LazyLock<DexInsnInfoStatics> = LazyLock::new(|| {
	let mut arr_storage: Vec<Option<DexInsnInfo>> = vec![None; 0x100];
	let arr: &mut [Option<DexInsnInfo>] = &mut arr_storage;
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::NOP, Opcode::NOP, dex_insn_format::FORMAT_10X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MOVE, Opcode::MOVE, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MOVE_FROM16, Opcode::MOVE, dex_insn_format::FORMAT_22X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MOVE_16, Opcode::MOVE, dex_insn_format::FORMAT_32X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MOVE_WIDE, Opcode::MOVE_WIDE, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MOVE_WIDE_FROM16, Opcode::MOVE_WIDE, dex_insn_format::FORMAT_22X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MOVE_WIDE_16, Opcode::MOVE_WIDE, dex_insn_format::FORMAT_32X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MOVE_OBJECT, Opcode::MOVE_OBJECT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MOVE_OBJECT_FROM16, Opcode::MOVE_OBJECT, dex_insn_format::FORMAT_22X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MOVE_OBJECT_16, Opcode::MOVE_OBJECT, dex_insn_format::FORMAT_32X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MOVE_RESULT, Opcode::MOVE_RESULT, dex_insn_format::FORMAT_11X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MOVE_RESULT_WIDE, Opcode::MOVE_RESULT, dex_insn_format::FORMAT_11X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MOVE_RESULT_OBJECT, Opcode::MOVE_RESULT, dex_insn_format::FORMAT_11X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MOVE_EXCEPTION, Opcode::MOVE_EXCEPTION, dex_insn_format::FORMAT_11X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::RETURN_VOID, Opcode::RETURN_VOID, dex_insn_format::FORMAT_10X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::RETURN, Opcode::RETURN, dex_insn_format::FORMAT_11X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::RETURN_WIDE, Opcode::RETURN, dex_insn_format::FORMAT_11X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::RETURN_OBJECT, Opcode::RETURN, dex_insn_format::FORMAT_11X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::CONST_4, Opcode::CONST, dex_insn_format::FORMAT_11N);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::CONST_16, Opcode::CONST, dex_insn_format::FORMAT_21S);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::CONST, Opcode::CONST, dex_insn_format::FORMAT_31I);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::CONST_HIGH16, Opcode::CONST, dex_insn_format::FORMAT_21H);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::CONST_WIDE_16, Opcode::CONST_WIDE, dex_insn_format::FORMAT_21S);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::CONST_WIDE_32, Opcode::CONST_WIDE, dex_insn_format::FORMAT_31I);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::CONST_WIDE, Opcode::CONST_WIDE, dex_insn_format::FORMAT_51I);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::CONST_WIDE_HIGH16, Opcode::CONST_WIDE, dex_insn_format::FORMAT_21H);

	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::CONST_STRING, Opcode::CONST_STRING, dex_insn_format::FORMAT_21C, InsnIndexType::STRING_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::CONST_STRING_JUMBO, Opcode::CONST_STRING, dex_insn_format::FORMAT_31C, InsnIndexType::STRING_REF);

	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::CONST_CLASS, Opcode::CONST_CLASS, dex_insn_format::FORMAT_21C, InsnIndexType::TYPE_REF);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MONITOR_ENTER, Opcode::MONITOR_ENTER, dex_insn_format::FORMAT_11X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MONITOR_EXIT, Opcode::MONITOR_EXIT, dex_insn_format::FORMAT_11X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::CHECK_CAST, Opcode::CHECK_CAST, dex_insn_format::FORMAT_21C, InsnIndexType::TYPE_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::INSTANCE_OF, Opcode::INSTANCE_OF, dex_insn_format::FORMAT_22C, InsnIndexType::TYPE_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::ARRAY_LENGTH, Opcode::ARRAY_LENGTH, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::NEW_INSTANCE, Opcode::NEW_INSTANCE, dex_insn_format::FORMAT_21C, InsnIndexType::TYPE_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::NEW_ARRAY, Opcode::NEW_ARRAY, dex_insn_format::FORMAT_22C, InsnIndexType::TYPE_REF);

	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::FILLED_NEW_ARRAY, Opcode::FILLED_NEW_ARRAY, dex_insn_format::FORMAT_35C, InsnIndexType::TYPE_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::FILLED_NEW_ARRAY_RANGE, Opcode::FILLED_NEW_ARRAY_RANGE, dex_insn_format::FORMAT_3RC, InsnIndexType::TYPE_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::FILL_ARRAY_DATA, Opcode::FILL_ARRAY_DATA, dex_insn_format::FORMAT_31T);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::THROW, Opcode::THROW, dex_insn_format::FORMAT_11X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::GOTO, Opcode::GOTO, dex_insn_format::FORMAT_10T);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::GOTO_16, Opcode::GOTO, dex_insn_format::FORMAT_20T);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::GOTO_32, Opcode::GOTO, dex_insn_format::FORMAT_30T);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::PACKED_SWITCH, Opcode::PACKED_SWITCH, dex_insn_format::FORMAT_31T);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SPARSE_SWITCH, Opcode::SPARSE_SWITCH, dex_insn_format::FORMAT_31T);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::CMPL_FLOAT, Opcode::CMPL_FLOAT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::CMPG_FLOAT, Opcode::CMPG_FLOAT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::CMPL_DOUBLE, Opcode::CMPL_DOUBLE, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::CMPG_DOUBLE, Opcode::CMPG_DOUBLE, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::CMP_LONG, Opcode::CMP_LONG, dex_insn_format::FORMAT_23X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::IF_EQ, Opcode::IF_EQ, dex_insn_format::FORMAT_22T);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::IF_NE, Opcode::IF_NE, dex_insn_format::FORMAT_22T);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::IF_LT, Opcode::IF_LT, dex_insn_format::FORMAT_22T);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::IF_GE, Opcode::IF_GE, dex_insn_format::FORMAT_22T);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::IF_GT, Opcode::IF_GT, dex_insn_format::FORMAT_22T);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::IF_LE, Opcode::IF_LE, dex_insn_format::FORMAT_22T);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::IF_EQZ, Opcode::IF_EQZ, dex_insn_format::FORMAT_21T);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::IF_NEZ, Opcode::IF_NEZ, dex_insn_format::FORMAT_21T);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::IF_LTZ, Opcode::IF_LTZ, dex_insn_format::FORMAT_21T);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::IF_GEZ, Opcode::IF_GEZ, dex_insn_format::FORMAT_21T);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::IF_GTZ, Opcode::IF_GTZ, dex_insn_format::FORMAT_21T);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::IF_LEZ, Opcode::IF_LEZ, dex_insn_format::FORMAT_21T);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::AGET, Opcode::AGET, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::AGET_WIDE, Opcode::AGET_WIDE, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::AGET_OBJECT, Opcode::AGET_OBJECT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::AGET_BOOLEAN, Opcode::AGET_BOOLEAN, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::AGET_BYTE, Opcode::AGET_BYTE, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::AGET_CHAR, Opcode::AGET_CHAR, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::AGET_SHORT, Opcode::AGET_SHORT, dex_insn_format::FORMAT_23X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::APUT, Opcode::APUT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::APUT_WIDE, Opcode::APUT_WIDE, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::APUT_OBJECT, Opcode::APUT_OBJECT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::APUT_BOOLEAN, Opcode::APUT_BOOLEAN, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::APUT_BYTE, Opcode::APUT_BYTE, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::APUT_CHAR, Opcode::APUT_CHAR, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::APUT_SHORT, Opcode::APUT_SHORT, dex_insn_format::FORMAT_23X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::IGET, Opcode::IGET, dex_insn_format::FORMAT_22C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::IGET_WIDE, Opcode::IGET, dex_insn_format::FORMAT_22C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::IGET_OBJECT, Opcode::IGET, dex_insn_format::FORMAT_22C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::IGET_BOOLEAN, Opcode::IGET, dex_insn_format::FORMAT_22C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::IGET_BYTE, Opcode::IGET, dex_insn_format::FORMAT_22C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::IGET_CHAR, Opcode::IGET, dex_insn_format::FORMAT_22C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::IGET_SHORT, Opcode::IGET, dex_insn_format::FORMAT_22C, InsnIndexType::FIELD_REF);

	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::IPUT, Opcode::IPUT, dex_insn_format::FORMAT_22C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::IPUT_WIDE, Opcode::IPUT, dex_insn_format::FORMAT_22C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::IPUT_OBJECT, Opcode::IPUT, dex_insn_format::FORMAT_22C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::IPUT_BOOLEAN, Opcode::IPUT, dex_insn_format::FORMAT_22C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::IPUT_BYTE, Opcode::IPUT, dex_insn_format::FORMAT_22C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::IPUT_CHAR, Opcode::IPUT, dex_insn_format::FORMAT_22C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::IPUT_SHORT, Opcode::IPUT, dex_insn_format::FORMAT_22C, InsnIndexType::FIELD_REF);

	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::SGET, Opcode::SGET, dex_insn_format::FORMAT_21C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::SGET_WIDE, Opcode::SGET, dex_insn_format::FORMAT_21C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::SGET_OBJECT, Opcode::SGET, dex_insn_format::FORMAT_21C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::SGET_BOOLEAN, Opcode::SGET, dex_insn_format::FORMAT_21C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::SGET_BYTE, Opcode::SGET, dex_insn_format::FORMAT_21C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::SGET_CHAR, Opcode::SGET, dex_insn_format::FORMAT_21C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::SGET_SHORT, Opcode::SGET, dex_insn_format::FORMAT_21C, InsnIndexType::FIELD_REF);

	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::SPUT, Opcode::SPUT, dex_insn_format::FORMAT_21C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::SPUT_WIDE, Opcode::SPUT, dex_insn_format::FORMAT_21C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::SPUT_OBJECT, Opcode::SPUT, dex_insn_format::FORMAT_21C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::SPUT_BOOLEAN, Opcode::SPUT, dex_insn_format::FORMAT_21C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::SPUT_BYTE, Opcode::SPUT, dex_insn_format::FORMAT_21C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::SPUT_CHAR, Opcode::SPUT, dex_insn_format::FORMAT_21C, InsnIndexType::FIELD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::SPUT_SHORT, Opcode::SPUT, dex_insn_format::FORMAT_21C, InsnIndexType::FIELD_REF);

	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::INVOKE_VIRTUAL, Opcode::INVOKE_VIRTUAL, dex_insn_format::FORMAT_35C, InsnIndexType::METHOD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::INVOKE_SUPER, Opcode::INVOKE_SUPER, dex_insn_format::FORMAT_35C, InsnIndexType::METHOD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::INVOKE_DIRECT, Opcode::INVOKE_DIRECT, dex_insn_format::FORMAT_35C, InsnIndexType::METHOD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::INVOKE_STATIC, Opcode::INVOKE_STATIC, dex_insn_format::FORMAT_35C, InsnIndexType::METHOD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::INVOKE_INTERFACE, Opcode::INVOKE_INTERFACE, dex_insn_format::FORMAT_35C, InsnIndexType::METHOD_REF);

	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::INVOKE_VIRTUAL_RANGE, Opcode::INVOKE_VIRTUAL_RANGE, dex_insn_format::FORMAT_3RC, InsnIndexType::METHOD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::INVOKE_SUPER_RANGE, Opcode::INVOKE_SUPER_RANGE, dex_insn_format::FORMAT_3RC, InsnIndexType::METHOD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::INVOKE_DIRECT_RANGE, Opcode::INVOKE_DIRECT_RANGE, dex_insn_format::FORMAT_3RC, InsnIndexType::METHOD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::INVOKE_STATIC_RANGE, Opcode::INVOKE_STATIC_RANGE, dex_insn_format::FORMAT_3RC, InsnIndexType::METHOD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::INVOKE_INTERFACE_RANGE, Opcode::INVOKE_INTERFACE_RANGE, dex_insn_format::FORMAT_3RC, InsnIndexType::METHOD_REF);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::NEG_INT, Opcode::NEG_INT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::NOT_INT, Opcode::NOT_INT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::NEG_LONG, Opcode::NEG_LONG, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::NOT_LONG, Opcode::NOT_LONG, dex_insn_format::FORMAT_12X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::NEG_FLOAT, Opcode::NEG_FLOAT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::NEG_DOUBLE, Opcode::NEG_DOUBLE, dex_insn_format::FORMAT_12X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::INT_TO_LONG, Opcode::INT_TO_LONG, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::INT_TO_FLOAT, Opcode::INT_TO_FLOAT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::INT_TO_DOUBLE, Opcode::INT_TO_DOUBLE, dex_insn_format::FORMAT_12X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::LONG_TO_INT, Opcode::LONG_TO_INT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::LONG_TO_FLOAT, Opcode::LONG_TO_FLOAT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::LONG_TO_DOUBLE, Opcode::LONG_TO_DOUBLE, dex_insn_format::FORMAT_12X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::FLOAT_TO_INT, Opcode::FLOAT_TO_INT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::FLOAT_TO_LONG, Opcode::FLOAT_TO_LONG, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::FLOAT_TO_DOUBLE, Opcode::FLOAT_TO_DOUBLE, dex_insn_format::FORMAT_12X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::DOUBLE_TO_INT, Opcode::DOUBLE_TO_INT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::DOUBLE_TO_LONG, Opcode::DOUBLE_TO_LONG, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::DOUBLE_TO_FLOAT, Opcode::DOUBLE_TO_FLOAT, dex_insn_format::FORMAT_12X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::INT_TO_BYTE, Opcode::INT_TO_BYTE, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::INT_TO_CHAR, Opcode::INT_TO_CHAR, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::INT_TO_SHORT, Opcode::INT_TO_SHORT, dex_insn_format::FORMAT_12X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::ADD_INT, Opcode::ADD_INT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SUB_INT, Opcode::SUB_INT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MUL_INT, Opcode::MUL_INT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::DIV_INT, Opcode::DIV_INT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::REM_INT, Opcode::REM_INT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::AND_INT, Opcode::AND_INT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::OR_INT, Opcode::OR_INT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::XOR_INT, Opcode::XOR_INT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SHL_INT, Opcode::SHL_INT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SHR_INT, Opcode::SHR_INT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::USHR_INT, Opcode::USHR_INT, dex_insn_format::FORMAT_23X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::ADD_LONG, Opcode::ADD_LONG, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SUB_LONG, Opcode::SUB_LONG, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MUL_LONG, Opcode::MUL_LONG, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::DIV_LONG, Opcode::DIV_LONG, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::REM_LONG, Opcode::REM_LONG, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::AND_LONG, Opcode::AND_LONG, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::OR_LONG, Opcode::OR_LONG, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::XOR_LONG, Opcode::XOR_LONG, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SHL_LONG, Opcode::SHL_LONG, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SHR_LONG, Opcode::SHR_LONG, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::USHR_LONG, Opcode::USHR_LONG, dex_insn_format::FORMAT_23X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::ADD_FLOAT, Opcode::ADD_FLOAT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SUB_FLOAT, Opcode::SUB_FLOAT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MUL_FLOAT, Opcode::MUL_FLOAT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::DIV_FLOAT, Opcode::DIV_FLOAT, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::REM_FLOAT, Opcode::REM_FLOAT, dex_insn_format::FORMAT_23X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::ADD_DOUBLE, Opcode::ADD_DOUBLE, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SUB_DOUBLE, Opcode::SUB_DOUBLE, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MUL_DOUBLE, Opcode::MUL_DOUBLE, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::DIV_DOUBLE, Opcode::DIV_DOUBLE, dex_insn_format::FORMAT_23X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::REM_DOUBLE, Opcode::REM_DOUBLE, dex_insn_format::FORMAT_23X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::ADD_INT_2ADDR, Opcode::ADD_INT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SUB_INT_2ADDR, Opcode::SUB_INT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MUL_INT_2ADDR, Opcode::MUL_INT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::DIV_INT_2ADDR, Opcode::DIV_INT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::REM_INT_2ADDR, Opcode::REM_INT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::AND_INT_2ADDR, Opcode::AND_INT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::OR_INT_2ADDR, Opcode::OR_INT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::XOR_INT_2ADDR, Opcode::XOR_INT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SHL_INT_2ADDR, Opcode::SHL_INT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SHR_INT_2ADDR, Opcode::SHR_INT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::USHR_INT_2ADDR, Opcode::USHR_INT, dex_insn_format::FORMAT_12X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::ADD_LONG_2ADDR, Opcode::ADD_LONG, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SUB_LONG_2ADDR, Opcode::SUB_LONG, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MUL_LONG_2ADDR, Opcode::MUL_LONG, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::DIV_LONG_2ADDR, Opcode::DIV_LONG, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::REM_LONG_2ADDR, Opcode::REM_LONG, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::AND_LONG_2ADDR, Opcode::AND_LONG, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::OR_LONG_2ADDR, Opcode::OR_LONG, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::XOR_LONG_2ADDR, Opcode::XOR_LONG, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SHL_LONG_2ADDR, Opcode::SHL_LONG, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SHR_LONG_2ADDR, Opcode::SHR_LONG, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::USHR_LONG_2ADDR, Opcode::USHR_LONG, dex_insn_format::FORMAT_12X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::ADD_FLOAT_2ADDR, Opcode::ADD_FLOAT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SUB_FLOAT_2ADDR, Opcode::SUB_FLOAT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MUL_FLOAT_2ADDR, Opcode::MUL_FLOAT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::DIV_FLOAT_2ADDR, Opcode::DIV_FLOAT, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::REM_FLOAT_2ADDR, Opcode::REM_FLOAT, dex_insn_format::FORMAT_12X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::ADD_DOUBLE_2ADDR, Opcode::ADD_DOUBLE, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SUB_DOUBLE_2ADDR, Opcode::SUB_DOUBLE, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MUL_DOUBLE_2ADDR, Opcode::MUL_DOUBLE, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::DIV_DOUBLE_2ADDR, Opcode::DIV_DOUBLE, dex_insn_format::FORMAT_12X);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::REM_DOUBLE_2ADDR, Opcode::REM_DOUBLE, dex_insn_format::FORMAT_12X);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::ADD_INT_LIT16, Opcode::ADD_INT_LIT, dex_insn_format::FORMAT_22S);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::RSUB_INT, Opcode::RSUB_INT, dex_insn_format::FORMAT_22S);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MUL_INT_LIT16, Opcode::MUL_INT_LIT, dex_insn_format::FORMAT_22S);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::DIV_INT_LIT16, Opcode::DIV_INT_LIT, dex_insn_format::FORMAT_22S);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::REM_INT_LIT16, Opcode::REM_INT_LIT, dex_insn_format::FORMAT_22S);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::AND_INT_LIT16, Opcode::AND_INT_LIT, dex_insn_format::FORMAT_22S);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::OR_INT_LIT16, Opcode::OR_INT_LIT, dex_insn_format::FORMAT_22S);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::XOR_INT_LIT16, Opcode::XOR_INT_LIT, dex_insn_format::FORMAT_22S);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::ADD_INT_LIT8, Opcode::ADD_INT_LIT, dex_insn_format::FORMAT_22B);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::RSUB_INT_LIT8, Opcode::RSUB_INT, dex_insn_format::FORMAT_22B);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::MUL_INT_LIT8, Opcode::MUL_INT_LIT, dex_insn_format::FORMAT_22B);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::DIV_INT_LIT8, Opcode::DIV_INT_LIT, dex_insn_format::FORMAT_22B);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::REM_INT_LIT8, Opcode::REM_INT_LIT, dex_insn_format::FORMAT_22B);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::AND_INT_LIT8, Opcode::AND_INT_LIT, dex_insn_format::FORMAT_22B);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::OR_INT_LIT8, Opcode::OR_INT_LIT, dex_insn_format::FORMAT_22B);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::XOR_INT_LIT8, Opcode::XOR_INT_LIT, dex_insn_format::FORMAT_22B);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SHL_INT_LIT8, Opcode::SHL_INT_LIT, dex_insn_format::FORMAT_22B);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::SHR_INT_LIT8, Opcode::SHR_INT_LIT, dex_insn_format::FORMAT_22B);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::USHR_INT_LIT8, Opcode::USHR_INT_LIT, dex_insn_format::FORMAT_22B);

	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::INVOKE_POLYMORPHIC, Opcode::INVOKE_POLYMORPHIC, dex_insn_format::FORMAT_45CC, InsnIndexType::METHOD_REF);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::INVOKE_POLYMORPHIC_RANGE, Opcode::INVOKE_POLYMORPHIC_RANGE, dex_insn_format::FORMAT_4RCC, InsnIndexType::METHOD_REF);

	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::INVOKE_CUSTOM, Opcode::INVOKE_CUSTOM, dex_insn_format::FORMAT_35C, InsnIndexType::CALL_SITE);
	register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(arr, dex_opcodes::INVOKE_CUSTOM_RANGE, Opcode::INVOKE_CUSTOM_RANGE, dex_insn_format::FORMAT_3RC, InsnIndexType::CALL_SITE);

	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::CONST_METHOD_HANDLE, Opcode::CONST_METHOD_HANDLE, dex_insn_format::FORMAT_21C);
	register_dex_insn_info_arr_int_opcode_dex_insn_format(arr, dex_opcodes::CONST_METHOD_TYPE, Opcode::CONST_METHOD_TYPE, dex_insn_format::FORMAT_21C);

	let mut payload_info: ConcurrentHashMap<i32, DexInsnInfo> = ConcurrentHashMap::with_capacity(3);
	register_payload(&mut payload_info, dex_opcodes::PACKED_SWITCH_PAYLOAD, Opcode::PACKED_SWITCH_PAYLOAD, dex_insn_format::FORMAT_PACKED_SWITCH_PAYLOAD);
	register_payload(&mut payload_info, dex_opcodes::SPARSE_SWITCH_PAYLOAD, Opcode::SPARSE_SWITCH_PAYLOAD, dex_insn_format::FORMAT_SPARSE_SWITCH_PAYLOAD);
	register_payload(&mut payload_info, dex_opcodes::FILL_ARRAY_DATA_PAYLOAD, Opcode::FILL_ARRAY_DATA_PAYLOAD, dex_insn_format::FORMAT_FILL_ARRAY_DATA_PAYLOAD);
	DexInsnInfoStatics {
		insn_info: arr_storage.into_boxed_slice(),
		payload_info,
	}
});

/// Java `private static void register(DexInsnInfo[] arr, int opcode, Opcode apiOpcode, DexInsnFormat format)`.
fn register_dex_insn_info_arr_int_opcode_dex_insn_format(
	arr: &mut [Option<DexInsnInfo>],
	opcode: i32,
	api_opcode: Opcode,
	format: DexInsnFormat,
) {
	arr[opcode as usize] = Some(DexInsnInfo::new(opcode, api_opcode, format, InsnIndexType::NONE));
}

/// Java `private static void register(DexInsnInfo[] arr, int opcode, Opcode apiOpcode, DexInsnFormat format, InsnIndexType indexType)`.
fn register_dex_insn_info_arr_int_opcode_dex_insn_format_insn_index_type(
	arr: &mut [Option<DexInsnInfo>],
	opcode: i32,
	api_opcode: Opcode,
	format: DexInsnFormat,
	index_type: InsnIndexType,
) {
	arr[opcode as usize] = Some(DexInsnInfo::new(opcode, api_opcode, format, index_type));
}

/// Java `private static void registerPayload(int opcode, Opcode apiOpcode, DexInsnFormat format)`.
/// `PAYLOAD_INFO` is still being built inside the static initializer, so it is passed in.
fn register_payload(
	payload_info: &mut ConcurrentHashMap<i32, DexInsnInfo>,
	opcode: i32,
	api_opcode: Opcode,
	format: DexInsnFormat,
) {
	payload_info.insert(opcode, DexInsnInfo::new(opcode, api_opcode, format, InsnIndexType::NONE));
}

impl DexInsnInfo {
	/// Java `@Nullable public static DexInsnInfo get(int opcodeUnit)`.
	pub fn get(opcode_unit: i32) -> Option<&'static DexInsnInfo> {
		let statics: &'static DexInsnInfoStatics = &STATICS;
		let opcode = opcode_unit & 0xFF;
		if opcode == 0 && opcode_unit != 0 {
			return statics.payload_info.get(&opcode_unit);
		}
		statics.insn_info[opcode as usize].as_ref()
	}

	/// Java `public DexInsnInfo(int opcode, Opcode apiOpcode, DexInsnFormat format, InsnIndexType indexType)`.
	pub fn new(opcode: i32, api_opcode: Opcode, format: DexInsnFormat, index_type: InsnIndexType) -> DexInsnInfo {
		DexInsnInfo {
			opcode,
			api_opcode,
			format,
			index_type,
		}
	}

	/// Java `public int getOpcode()`.
	pub fn get_opcode(&self) -> i32 {
		self.opcode
	}

	/// Java `public Opcode getApiOpcode()`.
	pub fn get_api_opcode(&self) -> Opcode {
		self.api_opcode
	}

	/// Java `public DexInsnFormat getFormat()`.
	pub fn get_format(&self) -> DexInsnFormat {
		self.format
	}

	/// Java `public InsnIndexType getIndexType()`.
	pub fn get_index_type(&self) -> InsnIndexType {
		self.index_type
	}

	/// Java `toString()`: `String.format("0x%X :%d%d", opcode, format.getLength(), format.getRegsCount())`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("0x");
		// `%X` of an int: two's-complement hex, upper case (same digits as Integer.toHexString).
		sb.append_str(&int_to_hex_string(self.opcode).to_ascii_uppercase());
		sb.append_str(" :");
		sb.append_str(&self.format.get_length().to_string());
		sb.append_str(&self.format.get_regs_count().to_string());
		sb.build()
	}
}

impl std::fmt::Display for DexInsnInfo {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
