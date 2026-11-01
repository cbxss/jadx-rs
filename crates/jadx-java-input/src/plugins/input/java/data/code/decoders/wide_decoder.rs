// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/decoders/WideDecoder.java

use jadx_input_api::api::plugins::input::insns::opcode::Opcode;
use jadx_java::java::fmt::int_to_hex_string;

use crate::plugins::input::java::data::code::code_decode_state::CodeDecodeState;
use crate::plugins::input::java::data::code::decoders::i_java_insn_decoder::IJavaInsnDecoder;
use crate::plugins::input::java::utils::java_class_parse_exception;

const IINC: i32 = 0x84;

/// Java `public class WideDecoder implements IJavaInsnDecoder`.
pub struct WideDecoder;

impl IJavaInsnDecoder for WideDecoder {
	/// Java `public void decode(CodeDecodeState state)`.
	fn decode(&self, state: &mut CodeDecodeState) {
		let reader = state.reader().clone();
		let opcode = reader.read_u1();
		if opcode == IINC {
			let var_num = reader.read_u2();
			let const_value = reader.read_s2();
			state.local(0, var_num).local(1, var_num).lit(const_value as i64);
			state.insn().set_payload_size(5);
			state.insn().set_regs_count(2);
			state.insn().set_opcode(Opcode::ADD_INT_LIT);
			return;
		}
		let index = reader.read_u2();
		match opcode {
			0x15 | 0x17 | 0x19 => {
				// iload, fload, aload
				state.local(1, index).push_int(0);
			}

			0x16 | 0x18 => {
				// lload, dload
				state.local(1, index).push_wide(0);
			}

			0x36 | 0x37 | 0x38 | 0x39 | 0x3a => {
				// *store
				state.pop(1).local(0, index);
			}

			_ => java_class_parse_exception::throw_new(format!(
				"Unexpected opcode in 'wide': 0x{}",
				int_to_hex_string(opcode)
			)),
		}
		state.insn().set_payload_size(3);
		state.insn().set_regs_count(2);
		state.insn().set_opcode(Opcode::MOVE);
	}

	/// Java `public void skip(CodeDecodeState state)`.
	fn skip(&self, state: &mut CodeDecodeState) {
		let reader = state.reader().clone();
		let opcode = reader.read_u1();
		if opcode == IINC {
			reader.skip(4);
			state.insn().set_payload_size(5);
		} else {
			reader.skip(2);
			state.insn().set_payload_size(3);
		}
	}
}
