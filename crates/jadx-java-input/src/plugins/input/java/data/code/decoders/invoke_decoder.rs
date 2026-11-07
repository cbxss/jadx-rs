// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/decoders/InvokeDecoder.java

use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_input_api::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_input_api::api::plugins::input::insns::opcode::Opcode;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::code::code_decode_state::CodeDecodeState;
use crate::plugins::input::java::data::code::decoders::i_java_insn_decoder::IJavaInsnDecoder;

/// Java `public class InvokeDecoder implements IJavaInsnDecoder`.
///
/// TYPES.tsv: scope `value`, equality `identity`; only `final` primitive/enum fields, so a plain
/// immutable value struct (held in `JavaInsnsRegister`'s static table).
pub struct InvokeDecoder {
	payload_size: i32,
	api_opcode: Opcode,
}

impl InvokeDecoder {
	/// Java `public InvokeDecoder(int payloadSize, Opcode apiOpcode)`.
	pub fn new(payload_size: i32, api_opcode: Opcode) -> Self {
		InvokeDecoder { payload_size, api_opcode }
	}

	/// Java `private int getRegsCountForType(String type)`.
	fn get_regs_count_for_type(&self, r#type: &JStr) -> i32 {
		let c = r#type.char_at(0);
		if c == u16::from(b'J') || c == u16::from(b'D') {
			return 2;
		}
		1
	}
}

/// Java `(IMethodProto) value.getValue()`.
fn cast_method_proto(value: &EncodedValue) -> &dyn IMethodProto {
	match value.get_value() {
		EncodedVal::MethodType(p) => &**p,
		// JAVA: a null value casts fine, then NPEs on the first call through it
		EncodedVal::Null => panic!("NPE: method proto value is null"),
		_ => panic!("ClassCastException: value cannot be cast to IMethodProto"),
	}
}

impl IJavaInsnDecoder for InvokeDecoder {
	/// Java `public void decode(CodeDecodeState state)`.
	fn decode(&self, state: &mut CodeDecodeState) {
		let reader = state.reader();
		let mth_idx = reader.read_s2();
		if self.payload_size == 4 {
			reader.skip(2);
		}
		state.insn().set_index(mth_idx);
		let instance_call: bool;
		// JAVA: `IMethodProto mthProto` is read only for its arg types and return type; they are
		// copied out so no guard on the call site / method ref outlives this block while `state`
		// is mutated below (protos are immutable once built, so the copy is observably the same).
		let arg_types: Vec<JStr>;
		let return_type: Option<JStr>;
		if self.api_opcode == Opcode::INVOKE_CUSTOM {
			// JAVA: `insn.getIndexAsCallSite()` is `state.clsData().getConstPoolReader()
			// .getCallSite(index)`; while a decoder runs the insn lives inside the state and has no
			// state of its own, so read the pool through the state (as LoadConstDecoder does).
			let call_site = state.cls_data().get_ref().get_const_pool_reader().get_call_site(mth_idx);
			let insn = state.insn();
			let payload: Shared<dyn ICustomPayload> = call_site.clone().upcast(|a| a as _);
			insn.set_payload(Some(payload));
			{
				let call_site_ref = call_site.get_ref();
				// JAVA: List.get(2) -> IndexOutOfBoundsException on a short list (slice panic here)
				let mth_proto = cast_method_proto(&call_site_ref.get_values()[2]);
				arg_types = mth_proto.get_arg_types().to_vec();
				return_type = mth_proto.get_return_type();
			}
			instance_call = false; // 'this' arg already included in proto args
		} else {
			// JAVA: `insn.getIndexAsMethod()`; read through the state (see INVOKE_CUSTOM above).
			let mth_ref = state.cls_data().get_ref().get_const_pool_reader().get_method_ref(mth_idx);
			let insn = state.insn();
			mth_ref.get().load();
			let payload: Shared<dyn ICustomPayload> = mth_ref.clone().upcast(|a| a as _);
			insn.set_payload(Some(payload));
			{
				// JAVA: `mthProto = mthRef` (IMethodRef extends IMethodProto)
				let mth_proto = mth_ref.get_ref();
				arg_types = mth_proto.get_arg_types().to_vec();
				return_type = mth_proto.get_return_type();
			}
			instance_call = self.api_opcode != Opcode::INVOKE_STATIC;
		}

		let insn = state.insn();
		let mut args_count = arg_types.len() as i32;
		if instance_call {
			args_count += 1;
		}
		insn.set_regs_count(args_count * 2); // allocate twice of the size for worst case
		let regs = insn.get_regs_array_mut();

		// calculate actual count of registers
		// set '1' in regs to be filled with stack values later, '0' for skip
		let mut regs_count: i32 = 0;
		if instance_call {
			regs[regs_count as usize] = 1;
			regs_count += 1;
		}
		for r#type in &arg_types {
			let size = self.get_regs_count_for_type(r#type);
			regs[regs_count as usize] = 1;
			regs_count += 1;
			if size == 2 {
				regs[regs_count as usize] = 0;
				regs_count += 1;
			}
		}
		insn.set_regs_count(regs_count);
		let mut i = regs_count - 1;
		while i >= 0 {
			// JAVA: `regs` aliases the insn's array and `state.pop(i)` writes into it, so the
			// array is re-read through the insn each iteration instead of holding a borrow.
			if state.insn().get_regs_array()[i as usize] == 1 {
				state.pop(i);
			}
			i -= 1;
		}
		// JAVA: `returnType.equals("V")` on a null return type
		let return_type: JStr = return_type
			.expect("NullPointerException: Cannot invoke \"String.equals(Object)\" because \"returnType\" is null");
		if return_type != "V" {
			let result_reg = state.push_string(&return_type);
			state.insn().set_result_reg(result_reg);
		} else {
			state.insn().set_result_reg(-1);
		}
	}
}
