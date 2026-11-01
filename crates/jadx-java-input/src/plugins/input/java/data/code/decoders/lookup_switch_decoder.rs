// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/decoders/LookupSwitchDecoder.java

use jadx_input_api::api::plugins::input::insns::custom::impl_::switch_payload::SwitchPayload;
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::code::code_decode_state::CodeDecodeState;
use crate::plugins::input::java::data::code::decoders::i_java_insn_decoder::IJavaInsnDecoder;

/// Java `public class LookupSwitchDecoder implements IJavaInsnDecoder`.
pub struct LookupSwitchDecoder;

impl IJavaInsnDecoder for LookupSwitchDecoder {
	fn decode(&self, state: &mut CodeDecodeState) {
		read(state, false);
	}

	fn skip(&self, state: &mut CodeDecodeState) {
		read(state, true);
	}
}

/// Java `private static void read(CodeDecodeState state, boolean skip)`.
fn read(state: &mut CodeDecodeState, skip: bool) {
	let reader = state.reader().clone();
	let data_offset = reader.get_offset();
	let insn_offset = state.insn().get_offset();
	reader.skip(3 - insn_offset % 4);
	let def_target = insn_offset.wrapping_add(reader.read_s4());
	let pairs = reader.read_s4();
	if skip {
		reader.skip(pairs.wrapping_mul(8));
	} else {
		state.pop(0);
		let mut keys: Vec<i32> = vec![0; pairs as usize];
		let mut targets: Vec<i32> = vec![0; pairs as usize];
		for i in 0..pairs as usize {
			keys[i] = reader.read_s4();
			let target = insn_offset.wrapping_add(reader.read_s4());
			targets[i] = target;
			state.register_jump(target);
		}
		state.insn().set_target(def_target);
		state.register_jump(def_target);
		let payload = SwitchPayload::new(pairs, keys.into_boxed_slice(), targets.into_boxed_slice());
		state.insn().set_payload(Some(Shared::new(payload).upcast(|a| a as _)));
	}
	state.insn().set_payload_size(reader.get_offset() - data_offset);
}
