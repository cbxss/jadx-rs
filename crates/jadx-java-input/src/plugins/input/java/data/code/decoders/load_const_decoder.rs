// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/decoders/LoadConstDecoder.java

use jadx_input_api::api::plugins::input::insns::opcode::Opcode;
use jadx_java::java::exceptions;
use jadx_java::java::JStr;

use crate::plugins::input::java::data::attributes::stack::stack_value_type::StackValueType;
use crate::plugins::input::java::data::code::code_decode_state::CodeDecodeState;
use crate::plugins::input::java::data::code::decoders::i_java_insn_decoder::IJavaInsnDecoder;
use crate::plugins::input::java::data::constant_type::ConstantType;
use crate::plugins::input::java::utils::java_class_parse_exception;

/// Java `public class LoadConstDecoder implements IJavaInsnDecoder`.
///
/// TYPES.tsv: scope `value`, equality `identity`; only a `final boolean` field, so a plain
/// immutable value struct (held in `JavaInsnsRegister`'s static table).
#[derive(Clone, Copy, Debug)]
pub struct LoadConstDecoder {
	wide: bool,
}

impl LoadConstDecoder {
	/// Java `public LoadConstDecoder(boolean wide)`.
	pub fn new(wide: bool) -> LoadConstDecoder {
		LoadConstDecoder { wide }
	}
}

/// What the constant-pool read in `decode` produced, before it is written into the insn.
enum LoadedConst {
	/// `insn.setLiteral(..)` + `Opcode.CONST` + narrow push.
	Narrow(i64),
	/// `insn.setLiteral(..)` + `Opcode.CONST_WIDE` + wide push.
	Wide(i64),
	/// `insn.setIndex(..)` + the given opcode (`CONST_STRING` / `CONST_CLASS`) + narrow push.
	Index(i32, Opcode),
}

impl IJavaInsnDecoder for LoadConstDecoder {
	/// Java `public void decode(CodeDecodeState state)`.
	fn decode(&self, state: &mut CodeDecodeState) {
		let index: i32 = {
			let reader = state.reader();
			if self.wide {
				reader.read_u2()
			} else {
				reader.read_u1()
			}
		};
		// JAVA: `ConstPoolReader constPoolReader = insn.constPoolReader()` is held while `insn` is
		// mutated in each case; here all const-pool reads happen first (inside this block) and the
		// insn/stack writes after, so no borrow of the reader overlaps `&mut state`. The const pool
		// reads touch only the const pool's `DataReader`, never the insn or the stack, so the
		// observable order of effects is unchanged.
		// JAVA: `insn.constPoolReader()` is `state.clsData().getConstPoolReader()` on this same
		// state; while a decoder runs the insn lives inside the state and has no state of its own,
		// so read the pool through the state directly. The insn is dereferenced first (NPE order).
		let loaded = {
			state.insn_ref();
			let cls_data = state.cls_data().get_ref();
			let const_pool_reader = cls_data.get_const_pool_reader();
			let const_type: ConstantType = const_pool_reader.jump_to_const(index);
			match const_type {
				// JAVA: `setLiteral(long)` receives the `int` from `readU4()` sign-extended.
				ConstantType::INTEGER | ConstantType::FLOAT => {
					LoadedConst::Narrow(const_pool_reader.read_u4() as i64)
				}

				ConstantType::LONG | ConstantType::DOUBLE => LoadedConst::Wide(const_pool_reader.read_u8()),

				ConstantType::STRING => LoadedConst::Index(const_pool_reader.read_u2(), Opcode::CONST_STRING),

				ConstantType::UTF8 => LoadedConst::Index(index, Opcode::CONST_STRING),

				ConstantType::CLASS => LoadedConst::Index(index, Opcode::CONST_CLASS),

				_ => {
					// JAVA: string concat of an enum uses `toString()`, i.e. `name()`.
					exceptions::throw(java_class_parse_exception::new_string(JStr::from(format!(
						"Unsupported constant type: {}",
						const_type.name()
					))));
				}
			}
		};
		match loaded {
			LoadedConst::Narrow(literal) => {
				state.insn().set_literal(literal);
				state.insn().set_opcode(Opcode::CONST);
				state.push_int_stack_value_type(0, StackValueType::NARROW);
			}
			LoadedConst::Wide(literal) => {
				state.insn().set_literal(literal);
				state.insn().set_opcode(Opcode::CONST_WIDE);
				state.push_int_stack_value_type(0, StackValueType::WIDE);
			}
			LoadedConst::Index(idx, opcode) => {
				state.insn().set_index(idx);
				state.insn().set_opcode(opcode);
				state.push_int_stack_value_type(0, StackValueType::NARROW);
			}
		}
	}
}
