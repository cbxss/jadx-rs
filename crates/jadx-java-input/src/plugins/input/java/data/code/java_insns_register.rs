// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/JavaInsnsRegister.java

//! `public class JavaInsnsRegister`: the static per-opcode `JavaInsnInfo` table. Java's
//! `static {}` block becomes one `LazyLock` that runs the registrations in Java's order (like
//! jadx-dex-input's `DexInsnInfo`); `get` hands out `&'static` references into it.

use std::sync::{Arc, LazyLock};

use jadx_input_api::api::plugins::input::insns::insn_index_type::InsnIndexType;
use jadx_input_api::api::plugins::input::insns::opcode::Opcode;
use jadx_java::java::exceptions;
use jadx_java::java::fmt::int_to_hex_string;
use jadx_java::java::JStr;

use crate::plugins::input::java::data::attributes::stack::stack_value_type::StackValueType;
use crate::plugins::input::java::data::attributes::stack::stack_value_type::StackValueType::{NARROW, WIDE};
use crate::plugins::input::java::data::code::code_decode_state::CodeDecodeState;
use crate::plugins::input::java::data::code::decoders::i_java_insn_decoder::IJavaInsnDecoder;
use crate::plugins::input::java::data::code::decoders::invoke_decoder::InvokeDecoder;
use crate::plugins::input::java::data::code::decoders::load_const_decoder::LoadConstDecoder;
use crate::plugins::input::java::data::code::decoders::lookup_switch_decoder::LookupSwitchDecoder;
use crate::plugins::input::java::data::code::decoders::table_switch_decoder::TableSwitchDecoder;
use crate::plugins::input::java::data::code::decoders::wide_decoder::WideDecoder;
use crate::plugins::input::java::data::code::java_insn_info::JavaInsnInfo;

/// A Java `IJavaInsnDecoder` reference as stored in `JavaInsnInfo` (nullable -> `Option`).
type Decoder = Option<Arc<dyn IJavaInsnDecoder + Send + Sync>>;

/// Wraps a Java lambda / method reference (`s -> ...`, `CodeDecodeState::discard`) as a decoder.
// JAVA: lambdas implement only `decode` (blanket impl in i_java_insn_decoder.rs). Every chained
// Java expression `s.a(s.b())` is split into `let v = s.b(); s.a(v)` in Java's left-to-right
// evaluation order (receiver chain first, then the argument), so no argument re-borrows `s`
// while a `&mut` call on it is pending.
fn dec<F>(f: F) -> Decoder
where
	F: Fn(&mut CodeDecodeState) + Send + Sync + 'static,
{
	Some(Arc::new(f))
}

/// Java `public static final long FLOAT_ZERO = Float.floatToIntBits(0.0f);` (int widened to long).
pub const FLOAT_ZERO: i64 = 0.0f32.to_bits() as i32 as i64;
/// Java `public static final long FLOAT_ONE = Float.floatToIntBits(1.0f);`.
pub const FLOAT_ONE: i64 = 1.0f32.to_bits() as i32 as i64;
/// Java `public static final long FLOAT_TWO = Float.floatToIntBits(2.0f);`.
pub const FLOAT_TWO: i64 = 2.0f32.to_bits() as i32 as i64;

/// Java `public static final long DOUBLE_ZERO = Double.doubleToLongBits(0.0d);`.
pub const DOUBLE_ZERO: i64 = 0.0f64.to_bits() as i64;
/// Java `public static final long DOUBLE_ONE = Double.doubleToLongBits(1.0d);`.
pub const DOUBLE_ONE: i64 = 1.0f64.to_bits() as i64;

/// Java `private static final JavaInsnInfo[] INSN_INFO` (null slots -> `None`), filled by the
/// Java `static {}` block.
static INSN_INFO: LazyLock<Box<[Option<JavaInsnInfo>]>> = LazyLock::new(|| {
	let mut arr_storage: Vec<Option<JavaInsnInfo>> = vec![None; 0xCA];
	let arr: &mut [Option<JavaInsnInfo>] = &mut arr_storage;
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x00, "nop", 0, 0, Opcode::NOP, None);

	const_insn(arr, 0x01, "aconst_null", Opcode::CONST, 0);
	const_insn(arr, 0x02, "iconst_m1", Opcode::CONST, -1);
	const_insn(arr, 0x03, "iconst_0", Opcode::CONST, 0);
	const_insn(arr, 0x04, "iconst_1", Opcode::CONST, 1);
	const_insn(arr, 0x05, "iconst_2", Opcode::CONST, 2);
	const_insn(arr, 0x06, "iconst_3", Opcode::CONST, 3);
	const_insn(arr, 0x07, "iconst_4", Opcode::CONST, 4);
	const_insn(arr, 0x08, "iconst_5", Opcode::CONST, 5);

	const_insn(arr, 0x09, "lconst_0", Opcode::CONST_WIDE, 0);
	const_insn(arr, 0x0a, "lconst_1", Opcode::CONST_WIDE, 1);

	const_insn(arr, 0x0b, "fconst_0", Opcode::CONST, FLOAT_ZERO);
	const_insn(arr, 0x0c, "fconst_1", Opcode::CONST, FLOAT_ONE);
	const_insn(arr, 0x0d, "fconst_2", Opcode::CONST, FLOAT_TWO);

	const_insn(arr, 0x0e, "dconst_0", Opcode::CONST_WIDE, DOUBLE_ZERO);
	const_insn(arr, 0x0f, "dconst_1", Opcode::CONST_WIDE, DOUBLE_ONE);

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x10, "bipush", 1, 2, Opcode::CONST, dec(|s| {
		let v = s.s1();
		s.lit(i64::from(v)).push_int(0);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x11, "sipush", 2, 2, Opcode::CONST, dec(|s| {
		let v = s.s2();
		s.lit(i64::from(v)).push_int(0);
	}));

	load_const(arr, 0x12, "ldc", false);
	load_const(arr, 0x13, "ldc_w", true);
	load_const(arr, 0x14, "ldc2_w", true);

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x15, "iload", 1, 2, Opcode::MOVE, dec(|s| {
		let v = s.u1();
		s.local(1, v).push_int(0);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x16, "lload", 1, 2, Opcode::MOVE_WIDE, dec(|s| {
		let v = s.u1();
		s.local(1, v).push_wide(0);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x17, "fload", 1, 2, Opcode::MOVE, dec(|s| {
		let v = s.u1();
		s.local(1, v).push_int(0);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x18, "dload", 1, 2, Opcode::MOVE_WIDE, dec(|s| {
		let v = s.u1();
		s.local(1, v).push_wide(0);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x19, "aload", 1, 2, Opcode::MOVE, dec(|s| {
		let v = s.u1();
		s.local(1, v).push_int(0);
	}));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x1a, "iload_0", 0, 2, Opcode::MOVE, dec(|s| { s.local(1, 0).push_int(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x1b, "iload_1", 0, 2, Opcode::MOVE, dec(|s| { s.local(1, 1).push_int(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x1c, "iload_2", 0, 2, Opcode::MOVE, dec(|s| { s.local(1, 2).push_int(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x1d, "iload_3", 0, 2, Opcode::MOVE, dec(|s| { s.local(1, 3).push_int(0); }));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x1e, "lload_0", 0, 2, Opcode::MOVE_WIDE, dec(|s| { s.local(1, 0).push_wide(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x1f, "lload_1", 0, 2, Opcode::MOVE_WIDE, dec(|s| { s.local(1, 1).push_wide(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x20, "lload_2", 0, 2, Opcode::MOVE_WIDE, dec(|s| { s.local(1, 2).push_wide(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x21, "lload_3", 0, 2, Opcode::MOVE_WIDE, dec(|s| { s.local(1, 3).push_wide(0); }));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x22, "fload_0", 0, 2, Opcode::MOVE, dec(|s| { s.local(1, 0).push_int(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x23, "fload_1", 0, 2, Opcode::MOVE, dec(|s| { s.local(1, 1).push_int(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x24, "fload_2", 0, 2, Opcode::MOVE, dec(|s| { s.local(1, 2).push_int(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x25, "fload_3", 0, 2, Opcode::MOVE, dec(|s| { s.local(1, 3).push_int(0); }));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x26, "dload_0", 0, 2, Opcode::MOVE_WIDE, dec(|s| { s.local(1, 0).push_wide(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x27, "dload_1", 0, 2, Opcode::MOVE_WIDE, dec(|s| { s.local(1, 1).push_wide(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x28, "dload_2", 0, 2, Opcode::MOVE_WIDE, dec(|s| { s.local(1, 2).push_wide(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x29, "dload_3", 0, 2, Opcode::MOVE_WIDE, dec(|s| { s.local(1, 3).push_wide(0); }));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x2a, "aload_0", 0, 2, Opcode::MOVE, dec(|s| { s.local(1, 0).push_int(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x2b, "aload_1", 0, 2, Opcode::MOVE, dec(|s| { s.local(1, 1).push_int(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x2c, "aload_2", 0, 2, Opcode::MOVE, dec(|s| { s.local(1, 2).push_int(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x2d, "aload_3", 0, 2, Opcode::MOVE, dec(|s| { s.local(1, 3).push_int(0); }));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x2e, "iaload", 0, 3, Opcode::AGET, aget());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x2f, "laload", 0, 3, Opcode::AGET_WIDE, aget_wide());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x30, "faload", 0, 3, Opcode::AGET, aget());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x31, "daload", 0, 3, Opcode::AGET_WIDE, aget_wide());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x32, "aaload", 0, 3, Opcode::AGET_OBJECT, aget());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x33, "baload", 0, 3, Opcode::AGET_BYTE_BOOLEAN, aget());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x34, "caload", 0, 3, Opcode::AGET_CHAR, aget());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x35, "saload", 0, 3, Opcode::AGET_SHORT, aget());

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x36, "istore", 1, 2, Opcode::MOVE, dec(|s| {
		let s = s.pop(1);
		let v = s.u1();
		s.local(0, v);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x37, "lstore", 1, 2, Opcode::MOVE_WIDE, dec(|s| {
		let s = s.pop(1);
		let v = s.u1();
		s.local(0, v);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x38, "fstore", 1, 2, Opcode::MOVE, dec(|s| {
		let s = s.pop(1);
		let v = s.u1();
		s.local(0, v);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x39, "dstore", 1, 2, Opcode::MOVE_WIDE, dec(|s| {
		let s = s.pop(1);
		let v = s.u1();
		s.local(0, v);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x3a, "astore", 1, 2, Opcode::MOVE, dec(|s| {
		let s = s.pop(1);
		let v = s.u1();
		s.local(0, v);
	}));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x3b, "istore_0", 0, 2, Opcode::MOVE, dec(|s| { s.pop(1).local(0, 0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x3c, "istore_1", 0, 2, Opcode::MOVE, dec(|s| { s.pop(1).local(0, 1); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x3d, "istore_2", 0, 2, Opcode::MOVE, dec(|s| { s.pop(1).local(0, 2); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x3e, "istore_3", 0, 2, Opcode::MOVE, dec(|s| { s.pop(1).local(0, 3); }));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x3f, "lstore_0", 0, 2, Opcode::MOVE_WIDE, dec(|s| { s.pop(1).local(0, 0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x40, "lstore_1", 0, 2, Opcode::MOVE_WIDE, dec(|s| { s.pop(1).local(0, 1); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x41, "lstore_2", 0, 2, Opcode::MOVE_WIDE, dec(|s| { s.pop(1).local(0, 2); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x42, "lstore_3", 0, 2, Opcode::MOVE_WIDE, dec(|s| { s.pop(1).local(0, 3); }));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x43, "fstore_0", 0, 2, Opcode::MOVE, dec(|s| { s.pop(1).local(0, 0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x44, "fstore_1", 0, 2, Opcode::MOVE, dec(|s| { s.pop(1).local(0, 1); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x45, "fstore_2", 0, 2, Opcode::MOVE, dec(|s| { s.pop(1).local(0, 2); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x46, "fstore_3", 0, 2, Opcode::MOVE, dec(|s| { s.pop(1).local(0, 3); }));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x47, "dstore_0", 0, 2, Opcode::MOVE_WIDE, dec(|s| { s.pop(1).local(0, 0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x48, "dstore_1", 0, 2, Opcode::MOVE_WIDE, dec(|s| { s.pop(1).local(0, 1); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x49, "dstore_2", 0, 2, Opcode::MOVE_WIDE, dec(|s| { s.pop(1).local(0, 2); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x4a, "dstore_3", 0, 2, Opcode::MOVE_WIDE, dec(|s| { s.pop(1).local(0, 3); }));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x4b, "astore_0", 0, 2, Opcode::MOVE, dec(|s| { s.pop(1).local(0, 0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x4c, "astore_1", 0, 2, Opcode::MOVE, dec(|s| { s.pop(1).local(0, 1); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x4d, "astore_2", 0, 2, Opcode::MOVE, dec(|s| { s.pop(1).local(0, 2); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x4e, "astore_3", 0, 2, Opcode::MOVE, dec(|s| { s.pop(1).local(0, 3); }));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x4f, "iastore", 0, 3, Opcode::APUT, aput());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x50, "lastore", 0, 3, Opcode::APUT_WIDE, aput());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x51, "fastore", 0, 3, Opcode::APUT, aput());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x52, "dastore", 0, 3, Opcode::APUT_WIDE, aput());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x53, "aastore", 0, 3, Opcode::APUT_OBJECT, aput());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x54, "bastore", 0, 3, Opcode::APUT_BYTE_BOOLEAN, aput());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x55, "castore", 0, 3, Opcode::APUT_CHAR, aput());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x56, "sastore", 0, 3, Opcode::APUT_SHORT, aput());

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x57, "pop", 0, 0, Opcode::NOP, dec(|s| s.discard()));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x58, "pop2", 0, 0, Opcode::NOP, dec(|s| s.discard_word()));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x59, "dup", 0, 2, Opcode::MOVE, dec(|s| {
		let s = s.peek(1);
		let t = s.peek_type(1);
		s.push_int_stack_value_type(0, t);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x5a, "dup_x1", 0, 6, Opcode::MOVE_MULTI, dec(|s| {
		let t = s.peek_type(1);
		s.push_int_stack_value_type(0, t)
			.peek_from(1, 1)
			.peek_from(1, 2)
			.peek_from(2, 3)
			.peek_from(2, 4)
			.peek_from(0, 5);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x5b, "dup_x2", 0, 8, Opcode::MOVE_MULTI, dec(|s| {
		let t = s.peek_type(1);
		s.push_int_stack_value_type(0, t)
			.peek_from(1, 1)
			.peek_from(1, 2)
			.peek_from(2, 3)
			.peek_from(2, 4)
			.peek_from(3, 5)
			.peek_from(3, 6)
			.peek_from(0, 7);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x5c, "dup2", 0, 4, Opcode::MOVE_MULTI, dec(|s| {
		if s.peek_type(0) == NARROW {
			s.peek_from(0, 3).peek_from(1, 1).push_int_stack_value_type(0, NARROW).push_int_stack_value_type(2, NARROW);
		} else {
			let s = s.peek(1);
			let t = s.peek_type(1);
			s.push_int_stack_value_type(0, t);
		}
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x5d, "dup2_x1", 0, 10, Opcode::MOVE_MULTI, dec(dup2x1));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x5e, "dup2_x2", 0, 12, Opcode::MOVE_MULTI, dec(dup2x2));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x5f, "swap", 0, 6, Opcode::MOVE_MULTI, dec(|s| {
		s.peek_from(-1, 0)
			.peek_from(1, 1)
			.peek_from(1, 2)
			.peek_from(0, 3)
			.peek_from(0, 4)
			.peek_from(-1, 5);
	}));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x60, "iadd", 0, 3, Opcode::ADD_INT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x61, "ladd", 0, 3, Opcode::ADD_LONG, two_regs_with_result(StackValueType::WIDE));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x62, "fadd", 0, 3, Opcode::ADD_FLOAT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x63, "dadd", 0, 3, Opcode::ADD_DOUBLE, two_regs_with_result(StackValueType::WIDE));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x64, "isub", 0, 3, Opcode::SUB_INT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x65, "lsub", 0, 3, Opcode::SUB_LONG, two_regs_with_result(StackValueType::WIDE));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x66, "fsub", 0, 3, Opcode::SUB_FLOAT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x67, "dsub", 0, 3, Opcode::SUB_DOUBLE, two_regs_with_result(StackValueType::WIDE));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x68, "imul", 0, 3, Opcode::MUL_INT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x69, "lmul", 0, 3, Opcode::MUL_LONG, two_regs_with_result(StackValueType::WIDE));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x6a, "fmul", 0, 3, Opcode::MUL_FLOAT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x6b, "dmul", 0, 3, Opcode::MUL_DOUBLE, two_regs_with_result(StackValueType::WIDE));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x6c, "idiv", 0, 3, Opcode::DIV_INT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x6d, "ldiv", 0, 3, Opcode::DIV_LONG, two_regs_with_result(StackValueType::WIDE));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x6e, "fdiv", 0, 3, Opcode::DIV_FLOAT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x6f, "ddiv", 0, 3, Opcode::DIV_DOUBLE, two_regs_with_result(StackValueType::WIDE));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x70, "irem", 0, 3, Opcode::REM_INT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x71, "lrem", 0, 3, Opcode::REM_LONG, two_regs_with_result(StackValueType::WIDE));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x72, "frem", 0, 3, Opcode::REM_FLOAT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x73, "drem", 0, 3, Opcode::REM_DOUBLE, two_regs_with_result(StackValueType::WIDE));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x74, "ineg", 0, 2, Opcode::NEG_INT, one_reg_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x75, "lneg", 0, 2, Opcode::NEG_LONG, one_reg_with_result(StackValueType::WIDE));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x76, "fneg", 0, 2, Opcode::NEG_FLOAT, one_reg_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x77, "dneg", 0, 2, Opcode::NEG_DOUBLE, one_reg_with_result(StackValueType::WIDE));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x78, "ishl", 0, 3, Opcode::SHL_INT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x79, "lshl", 0, 3, Opcode::SHL_LONG, two_regs_with_result(StackValueType::WIDE));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x7a, "ishr", 0, 3, Opcode::SHR_INT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x7b, "lshr", 0, 3, Opcode::SHR_LONG, two_regs_with_result(StackValueType::WIDE));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x7c, "iushr", 0, 3, Opcode::USHR_INT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x7d, "lushr", 0, 3, Opcode::USHR_LONG, two_regs_with_result(StackValueType::WIDE));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x7e, "iand", 0, 3, Opcode::AND_INT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x7f, "land", 0, 3, Opcode::AND_LONG, two_regs_with_result(StackValueType::WIDE));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x80, "ior", 0, 3, Opcode::OR_INT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x81, "lor", 0, 3, Opcode::OR_LONG, two_regs_with_result(StackValueType::WIDE));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x82, "ixor", 0, 3, Opcode::XOR_INT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x83, "lxor", 0, 3, Opcode::XOR_LONG, two_regs_with_result(StackValueType::WIDE));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x84, "iinc", 2, 2, Opcode::ADD_INT_LIT, dec(|s| {
		let var_num = s.u1();
		let s = s.local(0, var_num).local(1, var_num);
		let v = s.reader().read_s1();
		s.lit(i64::from(v));
	}));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x85, "i2l", 0, 2, Opcode::INT_TO_LONG, one_reg_with_result(StackValueType::WIDE));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x86, "i2f", 0, 2, Opcode::INT_TO_FLOAT, one_reg_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x87, "i2d", 0, 2, Opcode::INT_TO_DOUBLE, one_reg_with_result(StackValueType::WIDE));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x88, "l2i", 0, 2, Opcode::LONG_TO_INT, one_reg_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x89, "l2f", 0, 2, Opcode::LONG_TO_FLOAT, one_reg_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x8a, "l2d", 0, 2, Opcode::LONG_TO_DOUBLE, one_reg_with_result(StackValueType::WIDE));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x8b, "f2i", 0, 2, Opcode::FLOAT_TO_INT, one_reg_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x8c, "f2l", 0, 2, Opcode::FLOAT_TO_LONG, one_reg_with_result(StackValueType::WIDE));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x8d, "f2d", 0, 2, Opcode::FLOAT_TO_DOUBLE, one_reg_with_result(StackValueType::WIDE));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x8e, "d2i", 0, 2, Opcode::DOUBLE_TO_INT, one_reg_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x8f, "d2l", 0, 2, Opcode::DOUBLE_TO_LONG, one_reg_with_result(StackValueType::WIDE));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x90, "d2f", 0, 2, Opcode::DOUBLE_TO_FLOAT, one_reg_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x91, "i2b", 0, 2, Opcode::INT_TO_BYTE, one_reg_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x92, "i2c", 0, 2, Opcode::INT_TO_CHAR, one_reg_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x93, "i2s", 0, 2, Opcode::INT_TO_SHORT, one_reg_with_result(StackValueType::NARROW));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x94, "lcmp", 0, 3, Opcode::CMP_LONG, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x95, "fcmpl", 0, 3, Opcode::CMPL_FLOAT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x96, "fcmpg", 0, 3, Opcode::CMPG_FLOAT, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x97, "dcmpl", 0, 3, Opcode::CMPL_DOUBLE, two_regs_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x98, "dcmpg", 0, 3, Opcode::CMPG_DOUBLE, two_regs_with_result(StackValueType::NARROW));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x99, "ifeq", 2, 1, Opcode::IF_EQZ, zero_cmp());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x9a, "ifne", 2, 1, Opcode::IF_NEZ, zero_cmp());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x9b, "iflt", 2, 1, Opcode::IF_LTZ, zero_cmp());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x9c, "ifge", 2, 1, Opcode::IF_GEZ, zero_cmp());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x9d, "ifgt", 2, 1, Opcode::IF_GTZ, zero_cmp());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x9e, "ifle", 2, 1, Opcode::IF_LEZ, zero_cmp());

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0x9f, "if_icmpeq", 2, 2, Opcode::IF_EQ, cmp());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xa0, "if_icmpne", 2, 2, Opcode::IF_NE, cmp());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xa1, "if_icmplt", 2, 2, Opcode::IF_LT, cmp());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xa2, "if_icmpge", 2, 2, Opcode::IF_GE, cmp());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xa3, "if_icmpgt", 2, 2, Opcode::IF_GT, cmp());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xa4, "if_icmple", 2, 2, Opcode::IF_LE, cmp());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xa5, "if_acmpeq", 2, 2, Opcode::IF_EQ, cmp());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xa6, "if_acmpne", 2, 2, Opcode::IF_NE, cmp());

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xa7, "goto", 2, 0, Opcode::GOTO, dec(|s| {
		let v = s.s2();
		s.jump(v);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xa8, "jsr", 2, 1, Opcode::JAVA_JSR, dec(|s| {
		let s = s.push_int(0);
		let v = s.s2();
		s.jump(v);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xa9, "ret", 1, 1, Opcode::JAVA_RET, dec(|s| {
		let v = s.u1();
		s.local(0, v);
	}));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xaa, "tableswitch", -1, 1, Opcode::PACKED_SWITCH, Some(Arc::new(TableSwitchDecoder::new())));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xab, "lookupswitch", -1, 1, Opcode::SPARSE_SWITCH, Some(Arc::new(LookupSwitchDecoder::new())));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xac, "ireturn", 0, 1, Opcode::RETURN, dec(|s| { s.pop(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xad, "lreturn", 0, 1, Opcode::RETURN, dec(|s| { s.pop(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xae, "freturn", 0, 1, Opcode::RETURN, dec(|s| { s.pop(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xaf, "dreturn", 0, 1, Opcode::RETURN, dec(|s| { s.pop(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xb0, "areturn", 0, 1, Opcode::RETURN, dec(|s| { s.pop(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xb1, "return", 0, 0, Opcode::RETURN_VOID, None);

	register_java_insn_info_arr_int_string_int_int_opcode_insn_index_type_i_java_insn_decoder(arr, 0xb2, "getstatic", 2, 1, Opcode::SGET, InsnIndexType::FIELD_REF, dec(|s| {
		let v = s.u2();
		let s = s.idx(v);
		let t = s.field_type();
		s.push_int_stack_value_type(0, t);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_insn_index_type_i_java_insn_decoder(arr, 0xb3, "putstatic", 2, 1, Opcode::SPUT, InsnIndexType::FIELD_REF, dec(|s| {
		let v = s.u2();
		s.idx(v).pop(0);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_insn_index_type_i_java_insn_decoder(arr, 0xb4, "getfield", 2, 2, Opcode::IGET, InsnIndexType::FIELD_REF, dec(|s| {
		let v = s.u2();
		let s = s.idx(v).pop(1);
		let t = s.field_type();
		s.push_int_stack_value_type(0, t);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_insn_index_type_i_java_insn_decoder(arr, 0xb5, "putfield", 2, 2, Opcode::IPUT, InsnIndexType::FIELD_REF, dec(|s| {
		let v = s.u2();
		s.idx(v).pop(0).pop(1);
	}));

	invoke(arr, 0xb6, "invokevirtual", 2, Opcode::INVOKE_VIRTUAL);
	invoke(arr, 0xb7, "invokespecial", 2, Opcode::INVOKE_SPECIAL);
	invoke(arr, 0xb8, "invokestatic", 2, Opcode::INVOKE_STATIC);
	invoke(arr, 0xb9, "invokeinterface", 4, Opcode::INVOKE_INTERFACE);
	invoke(arr, 0xba, "invokedynamic", 4, Opcode::INVOKE_CUSTOM);

	register_java_insn_info_arr_int_string_int_int_opcode_insn_index_type_i_java_insn_decoder(arr, 0xbb, "new", 2, 1, Opcode::NEW_INSTANCE, InsnIndexType::TYPE_REF, dec(|s| {
		let v = s.u2();
		s.idx(v).push_int(0);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_insn_index_type_i_java_insn_decoder(arr, 0xbc, "newarray", 1, 2, Opcode::NEW_ARRAY, InsnIndexType::TYPE_REF, dec(|s| {
		let v = s.u1();
		s.idx(v).pop(1).push_int(0).lit(1);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_insn_index_type_i_java_insn_decoder(arr, 0xbd, "anewarray", 2, 2, Opcode::NEW_ARRAY, InsnIndexType::TYPE_REF, dec(|s| {
		let v = s.u2();
		s.idx(v).pop(1).push_int(0).lit(1);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xbe, "arraylength", 0, 2, Opcode::ARRAY_LENGTH, one_reg_with_result(StackValueType::NARROW));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xbf, "athrow", 0, 1, Opcode::THROW, dec(|s| { s.pop(0).clear(); }));

	register_java_insn_info_arr_int_string_int_int_opcode_insn_index_type_i_java_insn_decoder(arr, 0xc0, "checkcast", 2, 2, Opcode::CHECK_CAST, InsnIndexType::TYPE_REF, dec(|s| {
		let v = s.u2();
		s.idx(v).pop(1).push_int(0);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_insn_index_type_i_java_insn_decoder(arr, 0xc1, "instanceof", 2, 2, Opcode::INSTANCE_OF, InsnIndexType::TYPE_REF, dec(|s| {
		let v = s.u2();
		s.idx(v).pop(1).push_int(0);
	}));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xc2, "monitorenter", 0, 1, Opcode::MONITOR_ENTER, dec(|s| { s.pop(0); }));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xc3, "monitorexit", 0, 1, Opcode::MONITOR_EXIT, dec(|s| { s.pop(0); }));

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xc4, "wide", -1, -1, Opcode::NOP, Some(Arc::new(WideDecoder::new())));

	register_java_insn_info_arr_int_string_int_int_opcode_insn_index_type_i_java_insn_decoder(arr, 0xc5, "multianewarray", 3, -1, Opcode::NEW_ARRAY, InsnIndexType::TYPE_REF, new_array_multi());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xc6, "ifnull", 2, 1, Opcode::IF_EQZ, zero_cmp());
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xc7, "ifnonnull", 2, 1, Opcode::IF_NEZ, zero_cmp());

	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xc8, "goto_w", 4, 0, Opcode::GOTO, dec(|s| {
		let v = s.reader().read_s4();
		s.jump(v);
	}));
	register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(arr, 0xc9, "jsr_w", 4, 1, Opcode::JAVA_JSR, dec(|s| {
		let s = s.push_int(0);
		let v = s.reader().read_s4();
		s.jump(v);
	}));


	arr_storage.into_boxed_slice()
});

/// Java `private static void dup2x1(CodeDecodeState s)`.
fn dup2x1(s: &mut CodeDecodeState) {
	if s.peek_type(0) == NARROW {
		s.insert(2, NARROW);
		s.insert(2, NARROW);
		s.peek_from(0, 0).peek_from(2, 1);
		s.peek_from(1, 2).peek_from(3, 3);
		s.peek_from(2, 4).peek_from(4, 5);
		s.peek_from(3, 6).peek_from(0, 7);
		s.peek_from(4, 8).peek_from(1, 9);
	} else {
		s.insn().set_regs_count(6);
		s.insert(1, WIDE);
		s.peek_from(0, 0).peek_from(1, 1);
		s.peek_from(1, 2).peek_from(2, 3);
		s.peek_from(2, 4).peek_from(0, 5);
	}
}

/// Java `private static void dup2x2(CodeDecodeState s)`.
fn dup2x2(s: &mut CodeDecodeState) {
	if s.peek_type(0) == NARROW {
		s.insert(2, NARROW);
		s.insert(2, NARROW);
		s.peek_from(0, 0).peek_from(2, 1);
		s.peek_from(1, 2).peek_from(3, 3);
		s.peek_from(2, 4).peek_from(4, 5);
		s.peek_from(3, 6).peek_from(5, 7);
		s.peek_from(4, 8).peek_from(0, 9);
		s.peek_from(5, 10).peek_from(1, 11);
	} else {
		s.insn().set_regs_count(8);
		s.insert(2, WIDE);
		s.peek_from(0, 0).peek_from(1, 1);
		s.peek_from(1, 2).peek_from(2, 3);
		s.peek_from(2, 4).peek_from(3, 5);
		s.peek_from(3, 6).peek_from(0, 7);
	}
}

/// Java `private static IJavaInsnDecoder newArrayMulti()`.
fn new_array_multi() -> Decoder {
	dec(|s| {
		let v = s.u2();
		s.idx(v);
		let dim = s.u1();
		// JAVA: `JavaInsnData insn = s.insn();` is a held reference; each use re-borrows it
		// through `s.insn()` (same object).
		// operand is already the full array type (like new-array): literal 0 = no wrapping; the
		// dimension count is carried by regsCount
		s.insn().set_literal(0);
		s.insn().set_regs_count(dim.wrapping_add(1));
		let mut i = dim;
		while i > 0 {
			s.pop(i);
			i -= 1;
		}
		s.push_int(0);
	})
}

/// Java `private static IJavaInsnDecoder oneRegWithResult(StackValueType type)`.
fn one_reg_with_result(r#type: StackValueType) -> Decoder {
	dec(move |s| {
		s.pop(1).push_int_stack_value_type(0, r#type);
	})
}

/// Java `private static IJavaInsnDecoder twoRegsWithResult(StackValueType type)`.
fn two_regs_with_result(r#type: StackValueType) -> Decoder {
	dec(move |s| {
		s.pop(2).pop(1).push_int_stack_value_type(0, r#type);
	})
}

/// Java `private static IJavaInsnDecoder aget()`.
fn aget() -> Decoder {
	dec(|s| {
		s.pop(2).pop(1).push_int(0);
	})
}

/// Java `private static IJavaInsnDecoder agetWide()`.
fn aget_wide() -> Decoder {
	dec(|s| {
		s.pop(2).pop(1).push_wide(0);
	})
}

/// Java `private static IJavaInsnDecoder aput()`.
fn aput() -> Decoder {
	dec(|s| {
		s.pop(0).pop(2).pop(1);
	})
}

/// Java `private static IJavaInsnDecoder zeroCmp()`.
fn zero_cmp() -> Decoder {
	dec(|s| {
		let s = s.pop(0);
		let v = s.s2();
		s.jump(v);
	})
}

/// Java `private static IJavaInsnDecoder cmp()`.
fn cmp() -> Decoder {
	dec(|s| {
		let s = s.pop(1).pop(0);
		let v = s.s2();
		s.jump(v);
	})
}

/// Java `private static void invoke(JavaInsnInfo[] arr, int opcode, String name, int payloadSize, Opcode apiOpcode)`.
fn invoke(arr: &mut [Option<JavaInsnInfo>], opcode: i32, name: &str, payload_size: i32, api_opcode: Opcode) {
	let index_type = if api_opcode == Opcode::INVOKE_CUSTOM {
		InsnIndexType::CALL_SITE
	} else {
		InsnIndexType::METHOD_REF
	};
	register_java_insn_info_arr_int_string_int_int_opcode_insn_index_type_i_java_insn_decoder(
		arr,
		opcode,
		name,
		payload_size,
		-1,
		api_opcode,
		index_type,
		Some(Arc::new(InvokeDecoder::new(payload_size, api_opcode))),
	);
}

/// Java `private static void constInsn(JavaInsnInfo[] arr, int opcode, String name, Opcode apiOpcode, long literal)`.
fn const_insn(arr: &mut [Option<JavaInsnInfo>], opcode: i32, name: &str, api_opcode: Opcode, literal: i64) {
	register_java_insn_info_arr_int_string_int_int_opcode_insn_index_type_i_java_insn_decoder(
		arr,
		opcode,
		name,
		0,
		1,
		api_opcode,
		InsnIndexType::NONE,
		dec(move |state| {
			state.insn().set_literal(literal);
			state.push_int_stack_value_type(0, if api_opcode == Opcode::CONST_WIDE { StackValueType::WIDE } else { NARROW });
		}),
	);
}

/// Java `private static void loadConst(JavaInsnInfo[] arr, int opcode, String name, boolean wide)`.
fn load_const(arr: &mut [Option<JavaInsnInfo>], opcode: i32, name: &str, wide: bool) {
	register_java_insn_info_arr_int_string_int_int_opcode_insn_index_type_i_java_insn_decoder(
		arr,
		opcode,
		name,
		if wide { 2 } else { 1 },
		2,
		Opcode::CONST,
		InsnIndexType::NONE,
		Some(Arc::new(LoadConstDecoder::new(wide))),
	);
}

/// Java `private static void register(JavaInsnInfo[] arr, int opcode, String name, int payloadSize,
/// int regsCount, Opcode apiOpcode, IJavaInsnDecoder decoder)`.
fn register_java_insn_info_arr_int_string_int_int_opcode_i_java_insn_decoder(
	arr: &mut [Option<JavaInsnInfo>],
	opcode: i32,
	name: &str,
	payload_size: i32,
	regs_count: i32,
	api_opcode: Opcode,
	decoder: Decoder,
) {
	register_java_insn_info_arr_int_string_int_int_opcode_insn_index_type_i_java_insn_decoder(
		arr,
		opcode,
		name,
		payload_size,
		regs_count,
		api_opcode,
		InsnIndexType::NONE,
		decoder,
	);
}

/// Java `private static void register(JavaInsnInfo[] arr, int opcode, String name, int payloadSize,
/// int regsCount, Opcode apiOpcode, InsnIndexType indexType, IJavaInsnDecoder decoder)`.
#[allow(clippy::too_many_arguments)]
fn register_java_insn_info_arr_int_string_int_int_opcode_insn_index_type_i_java_insn_decoder(
	arr: &mut [Option<JavaInsnInfo>],
	opcode: i32,
	name: &str,
	payload_size: i32,
	regs_count: i32,
	api_opcode: Opcode,
	index_type: InsnIndexType,
	decoder: Decoder,
) {
	// JAVA: thrown from the static initializer (ExceptionInInitializerError in Java); here it
	// unwinds out of the `LazyLock` initializer at first use.
	if arr[opcode as usize].is_some() {
		jadx_java::jthrow!(exceptions::ILLEGAL_STATE_EXCEPTION, "Duplicate opcode init: 0x{}", int_to_hex_string(opcode));
	}
	arr[opcode as usize] = Some(JavaInsnInfo::new(
		opcode,
		JStr::from(name),
		payload_size,
		regs_count,
		api_opcode,
		index_type,
		decoder,
	));
}

/// Java `@Nullable public static JavaInsnInfo get(int opcode)`.
// JAVA: `INSN_INFO[opcode]` (JavaInsnsRegister.java:415), an array of length 0xCA: an
// out-of-range opcode (a `readU1` value 0xCA..0xFF) throws ArrayIndexOutOfBoundsException.
pub fn get(opcode: i32) -> Option<&'static JavaInsnInfo> {
	let insn_info: &'static [Option<JavaInsnInfo>] = &INSN_INFO;
	jadx_java::java::lang::aget(insn_info, opcode).as_ref()
}
