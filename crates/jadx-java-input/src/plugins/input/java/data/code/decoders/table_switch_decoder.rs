// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/decoders/TableSwitchDecoder.java

use jadx_input_api::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;
use jadx_input_api::api::plugins::input::insns::custom::impl_::switch_payload::SwitchPayload;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_java::java::exceptions;
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::code::code_decode_state::CodeDecodeState;
use crate::plugins::input::java::data::code::decoders::i_java_insn_decoder::IJavaInsnDecoder;
use crate::plugins::input::java::data::data_reader::DataReader;

/// Java `public class TableSwitchDecoder implements IJavaInsnDecoder`.
///
/// No fields (TYPES.tsv: value, identity); Java only uses the implicit no-arg constructor
/// (`new TableSwitchDecoder()` in `JavaInsnsRegister`), so it is a unit struct with `new`.
#[derive(Debug, Default, Clone, Copy)]
pub struct TableSwitchDecoder;

impl TableSwitchDecoder {
	/// Java implicit `public TableSwitchDecoder()`.
	pub fn new() -> TableSwitchDecoder {
		TableSwitchDecoder
	}

	/// Java `private static void read(CodeDecodeState state, boolean skip)`.
	fn read(state: &mut CodeDecodeState, skip: bool) {
		// JAVA: `DataReader reader = state.reader();` copies the Java reference; a Rust
		// `DataReader` alias is the same handle (shared offset cell), so reads through it move
		// `state`'s reader exactly like Java while leaving `state` free for `&mut` calls below.
		let reader: DataReader = state.reader().alias();
		// JAVA: `JavaInsnData insn = state.insn();` is held as a reference in Java; here every use
		// re-borrows the insn through `state` (`insn_ref()` / `insn_mut()`) because `state.pop` and
		// `state.registerJump` need `&mut state` in between. Same object, same order of effects.
		let data_offset = reader.get_offset();
		let insn_offset = state.insn_ref().get_offset();
		// JAVA: `%` on int keeps the dividend's sign, same as Rust `%` on i32.
		reader.skip(3 - insn_offset % 4);
		let def_target = insn_offset.wrapping_add(reader.read_s4());
		let low = reader.read_s4();
		let high = reader.read_s4();
		let count = high.wrapping_sub(low).wrapping_add(1);
		if skip {
			reader.skip(count.wrapping_mul(4));
		} else {
			state.pop(0);
			// JAVA: `new int[count]` throws NegativeArraySizeException for a negative count.
			if count < 0 {
				jadx_java::jthrow!(exceptions::NEGATIVE_ARRAY_SIZE_EXCEPTION, "{}", count);
			}
			let capacity = reader.capacity_for(count, 4);
			let mut keys: Vec<i32> = Vec::with_capacity(capacity);
			let mut targets: Vec<i32> = Vec::with_capacity(capacity);
			let mut i = 0;
			while i < count {
				let target = insn_offset.wrapping_add(reader.read_s4());
				keys.push(low.wrapping_add(i));
				targets.push(target);
				state.register_jump(target);
				i += 1;
			}
			state.insn_mut().set_target(def_target);
			state.register_jump(def_target);
			let payload: Shared<dyn ICustomPayload> =
				Shared::new(SwitchPayload::new(count, keys.into_boxed_slice(), targets.into_boxed_slice()))
					.upcast(|a| a as _);
			state.insn_mut().set_payload(Some(payload));
		}
		state.insn_mut().set_payload_size(reader.get_offset().wrapping_sub(data_offset));
	}
}

impl IJavaInsnDecoder for TableSwitchDecoder {
	/// Java `@Override public void decode(CodeDecodeState state)`.
	fn decode(&self, state: &mut CodeDecodeState) {
		TableSwitchDecoder::read(state, false);
	}

	/// Java `@Override public void skip(CodeDecodeState state)`.
	fn skip(&self, state: &mut CodeDecodeState) {
		TableSwitchDecoder::read(state, true);
	}
}
