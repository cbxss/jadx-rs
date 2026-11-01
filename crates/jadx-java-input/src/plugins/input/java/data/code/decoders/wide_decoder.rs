// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/decoders/WideDecoder.java

use jadx_input_api::api::plugins::input::insns::opcode::Opcode;
use jadx_java::java::exceptions;
use jadx_java::java::JStr;

use crate::plugins::input::java::data::code::code_decode_state::CodeDecodeState;
use crate::plugins::input::java::data::code::decoders::i_java_insn_decoder::IJavaInsnDecoder;
use crate::plugins::input::java::utils::java_class_parse_exception;

/// Java `private static final int IINC = 0x84`.
const IINC: i32 = 0x84;

/// Java `public class WideDecoder implements IJavaInsnDecoder` (stateless).
#[derive(Clone, Copy, Debug, Default)]
pub struct WideDecoder;

impl WideDecoder {
	/// Java implicit default constructor.
	pub fn new() -> WideDecoder {
		WideDecoder
	}
}

impl IJavaInsnDecoder for WideDecoder {
	/// Java `public void decode(CodeDecodeState state)`.
	fn decode(&self, state: &mut CodeDecodeState) {
		// JAVA: `DataReader reader = state.reader()` copies the reference; `DataReader::alias()`
		// returns the same handle (shared offset cell), so it does not hold a borrow of `state`.
		let reader = state.reader().alias();
		// JAVA: `JavaInsnData insn = state.insn()` is a held reference; in Rust each insn access
		// re-borrows through `state.insn()`.
		let opcode = reader.read_u1();
		if opcode == IINC {
			let var_num = reader.read_u2();
			let const_value = reader.read_s2();
			// JAVA: `lit(long)` receives the int widened to long.
			state.local(0, var_num).local(1, var_num).lit(const_value as i64);
			state.insn().set_payload_size(5);
			state.insn().set_regs_count(2);
			state.insn().set_opcode(Opcode::ADD_INT_LIT);
			return;
		}
		let index = reader.read_u2();
		match opcode {
			// iload, fload, aload
			0x15 | 0x17 | 0x19 => {
				state.local(1, index).push_int(0);
			}

			// lload, dload
			0x16 | 0x18 => {
				state.local(1, index).push_wide(0);
			}

			// *store
			0x36 | 0x37 | 0x38 | 0x39 | 0x3a => {
				state.pop(1).local(0, index);
			}

			_ => {
				// JAVA: `Integer.toHexString(opcode)`; `opcode` is a u1 (0..=255, non-negative),
				// so lowercase `{:x}` matches.
				exceptions::throw(java_class_parse_exception::new_string(JStr::from(format!(
					"Unexpected opcode in 'wide': 0x{:x}",
					opcode
				))));
			}
		}
		state.insn().set_payload_size(3);
		state.insn().set_regs_count(2);
		state.insn().set_opcode(Opcode::MOVE);
	}

	/// Java `public void skip(CodeDecodeState state)`.
	fn skip(&self, state: &mut CodeDecodeState) {
		let reader = state.reader().alias();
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
