// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/decoders/InvokeDecoder.java

use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedVal;
use jadx_input_api::api::plugins::input::data::i_call_site::ICallSite;
use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_input_api::api::plugins::input::insns::opcode::Opcode;
use jadx_java::java::JStr;

use crate::plugins::input::java::data::code::code_decode_state::CodeDecodeState;
use crate::plugins::input::java::data::code::decoders::i_java_insn_decoder::IJavaInsnDecoder;
use crate::plugins::input::java::data::code::java_insn_data::JavaInsnData;

/// Java `public class InvokeDecoder implements IJavaInsnDecoder`.
pub struct InvokeDecoder {
	payload_size: i32,
	api_opcode: Opcode,
}

impl InvokeDecoder {
	/// Java `public InvokeDecoder(int payloadSize, Opcode apiOpcode)`.
	pub fn new(payload_size: i32, api_opcode: Opcode) -> InvokeDecoder {
		InvokeDecoder { payload_size, api_opcode }
	}

	/// Java `private int getRegsCountForType(String type)`.
	fn get_regs_count_for_type(&self, type_: &JStr) -> i32 {
		let c = type_.char_at(0);
		if c == 'J' as u16 || c == 'D' as u16 {
			return 2;
		}
		1
	}
}

impl IJavaInsnDecoder for InvokeDecoder {
	/// Java `public void decode(CodeDecodeState state)`.
	fn decode(&self, state: &mut CodeDecodeState) {
		let reader = state.reader().clone();
		let mth_idx = reader.read_s2();
		if self.payload_size == 4 {
			reader.skip(2);
		}
		state.insn().set_index(mth_idx);
		let instance_call: bool;
		// JAVA: IMethodProto mthProto -- the call site's proto value or the method ref itself;
		// only its arg types and return type are read below.
		let arg_types: Vec<JStr>;
		let return_type: JStr;
		if self.api_opcode == Opcode::INVOKE_CUSTOM {
			let call_site = JavaInsnData::get_index_as_call_site(state);
			state.insn().set_payload(Some(call_site.clone().upcast(|a| a as _)));
			{
				let call_site = call_site.get_ref();
				// JAVA: (IMethodProto) callSite.getValues().get(2).getValue()
				let mth_proto: &dyn IMethodProto = match call_site.get_values()[2].get_value() {
					EncodedVal::MethodType(p) => &**p,
					_ => panic!("ClassCastException: call site value 2 is not IMethodProto"),
				};
				arg_types = mth_proto.get_arg_types().to_vec();
				return_type = mth_proto.get_return_type();
			}
			instance_call = false; // 'this' arg already included in proto args
		} else {
			let mth_ref = JavaInsnData::get_index_as_method(state);
			mth_ref.get().load();
			state.insn().set_payload(Some(mth_ref.clone().upcast(|a| a as _)));
			{
				let mth_proto = mth_ref.get_ref();
				arg_types = IMethodProto::get_arg_types(&*mth_proto).to_vec();
				return_type = IMethodProto::get_return_type(&*mth_proto);
			}
			instance_call = self.api_opcode != Opcode::INVOKE_STATIC;
		}

		let mut args_count = arg_types.len() as i32;
		if instance_call {
			args_count += 1;
		}
		state.insn().set_regs_count(args_count * 2); // allocate twice of the size for worst case

		// calculate actual count of registers
		// set '1' in regs to be filled with stack values later, '0' for skip
		let mut regs_count: i32 = 0;
		{
			let regs = state.insn().get_regs_array();
			if instance_call {
				regs[regs_count as usize] = 1;
				regs_count += 1;
			}
			for type_ in &arg_types {
				let size = self.get_regs_count_for_type(type_);
				regs[regs_count as usize] = 1;
				regs_count += 1;
				if size == 2 {
					regs[regs_count as usize] = 0;
					regs_count += 1;
				}
			}
		}
		state.insn().set_regs_count(regs_count);
		let mut i = regs_count - 1;
		while i >= 0 {
			if state.insn().get_regs_array()[i as usize] == 1 {
				state.pop(i);
			}
			i -= 1;
		}
		if return_type != JStr::from("V") {
			let result_reg = state.push_string(&return_type);
			state.insn().set_result_reg(result_reg);
		} else {
			state.insn().set_result_reg(-1);
		}
	}
}
