// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/decoders/LoadConstDecoder.java

use jadx_input_api::api::plugins::input::insns::opcode::Opcode;

use crate::plugins::input::java::data::attributes::stack::stack_value_type::StackValueType;
use crate::plugins::input::java::data::code::code_decode_state::CodeDecodeState;
use crate::plugins::input::java::data::code::decoders::i_java_insn_decoder::IJavaInsnDecoder;
use crate::plugins::input::java::data::constant_type::ConstantType;
use crate::plugins::input::java::utils::java_class_parse_exception;

/// Java `public class LoadConstDecoder implements IJavaInsnDecoder`.
pub struct LoadConstDecoder {
	wide: bool,
}

impl LoadConstDecoder {
	/// Java `public LoadConstDecoder(boolean wide)`.
	pub fn new(wide: bool) -> LoadConstDecoder {
		LoadConstDecoder { wide }
	}
}

impl IJavaInsnDecoder for LoadConstDecoder {
	/// Java `public void decode(CodeDecodeState state)`.
	fn decode(&self, state: &mut CodeDecodeState) {
		let reader = state.reader().clone();
		let index: i32 = if self.wide { reader.read_u2() } else { reader.read_u1() };
		let cls_data = state.cls_data().clone();
		let const_pool_reader = cls_data.get_const_pool_reader();
		let const_type = const_pool_reader.jump_to_const(index);
		match const_type {
			ConstantType::INTEGER | ConstantType::FLOAT => {
				// JAVA: insn.setLiteral(constPoolReader.readU4()) -- int widened to long (sign-extended)
				state.insn().set_literal(const_pool_reader.read_u4() as i64);
				state.insn().set_opcode(Opcode::CONST);
				state.push_int_stack_value_type(0, StackValueType::NARROW);
			}

			ConstantType::LONG | ConstantType::DOUBLE => {
				state.insn().set_literal(const_pool_reader.read_u8());
				state.insn().set_opcode(Opcode::CONST_WIDE);
				state.push_int_stack_value_type(0, StackValueType::WIDE);
			}

			ConstantType::STRING => {
				state.insn().set_index(const_pool_reader.read_u2());
				state.insn().set_opcode(Opcode::CONST_STRING);
				state.push_int_stack_value_type(0, StackValueType::NARROW);
			}

			ConstantType::UTF8 => {
				state.insn().set_index(index);
				state.insn().set_opcode(Opcode::CONST_STRING);
				state.push_int_stack_value_type(0, StackValueType::NARROW);
			}

			ConstantType::CLASS => {
				state.insn().set_index(index);
				state.insn().set_opcode(Opcode::CONST_CLASS);
				state.push_int_stack_value_type(0, StackValueType::NARROW);
			}

			_ => java_class_parse_exception::throw_new(format!("Unsupported constant type: {}", const_type.name())),
		}
	}
}
