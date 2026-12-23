// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/decoders/LookupSwitchDecoder.java

use jadx_input_api::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;
use jadx_input_api::api::plugins::input::insns::custom::impl_::switch_payload::SwitchPayload;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_java::java::exceptions;
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::code::code_decode_state::CodeDecodeState;
use crate::plugins::input::java::data::code::decoders::i_java_insn_decoder::IJavaInsnDecoder;

/// Java `public class LookupSwitchDecoder implements IJavaInsnDecoder` (stateless).
#[derive(Clone, Copy, Debug, Default)]
pub struct LookupSwitchDecoder;

impl LookupSwitchDecoder {
	/// Java implicit default constructor.
	pub fn new() -> LookupSwitchDecoder {
		LookupSwitchDecoder
	}

	/// Java `private static void read(CodeDecodeState state, boolean skip)`.
	fn read(state: &mut CodeDecodeState, skip: bool) {
		// JAVA: `DataReader reader = state.reader()` copies the reference; `alias()` is the same
		// handle (shared data + offset cell), so it does not hold a borrow of `state`.
		let reader = state.reader().alias();
		// JAVA: `JavaInsnData insn = state.insn()` is a reference held across `state.pop(..)` /
		// `state.registerJump(..)`; in Rust each insn access re-borrows through `state.insn()`.
		let data_offset = reader.get_offset();
		let insn_offset = state.insn().get_offset();
		// JAVA: `%` on int truncates toward zero, same as Rust `i32 %`.
		reader.skip(3i32.wrapping_sub(insn_offset % 4));
		let def_target = insn_offset.wrapping_add(reader.read_s4());
		let pairs = reader.read_s4();
		if skip {
			reader.skip(pairs.wrapping_mul(8));
		} else {
			state.pop(0);
			// JAVA: `new int[pairs]` throws NegativeArraySizeException for a negative count.
			if pairs < 0 {
				jadx_java::jthrow!(exceptions::NEGATIVE_ARRAY_SIZE_EXCEPTION, "{}", pairs);
			}
			let capacity = reader.capacity_for(pairs, 8);
			let mut keys: Vec<i32> = Vec::with_capacity(capacity);
			let mut targets: Vec<i32> = Vec::with_capacity(capacity);
			let mut i = 0;
			while i < pairs {
				keys.push(reader.read_s4());
				let target = insn_offset.wrapping_add(reader.read_s4());
				targets.push(target);
				state.register_jump(target);
				i += 1;
			}
			state.insn().set_target(def_target);
			state.register_jump(def_target);
			let payload: Shared<dyn ICustomPayload> =
				Shared::new(SwitchPayload::new(pairs, keys.into_boxed_slice(), targets.into_boxed_slice()))
					.upcast(|a| a as _);
			state.insn().set_payload(Some(payload));
		}
		state.insn().set_payload_size(reader.get_offset().wrapping_sub(data_offset));
	}
}

impl IJavaInsnDecoder for LookupSwitchDecoder {
	/// Java `public void decode(CodeDecodeState state)`.
	fn decode(&self, state: &mut CodeDecodeState) {
		LookupSwitchDecoder::read(state, false);
	}

	/// Java `public void skip(CodeDecodeState state)`.
	fn skip(&self, state: &mut CodeDecodeState) {
		LookupSwitchDecoder::read(state, true);
	}
}
