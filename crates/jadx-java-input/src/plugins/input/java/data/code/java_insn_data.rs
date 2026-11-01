// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/JavaInsnData.java

use jadx_input_api::api::plugins::input::data::i_call_site::ICallSite;
use jadx_input_api::api::plugins::input::data::i_field_ref::IFieldRef;
use jadx_input_api::api::plugins::input::data::i_method_handle::IMethodHandle;
use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_input_api::api::plugins::input::data::i_method_ref::IMethodRef;
use jadx_input_api::api::plugins::input::data::impl_::call_site::CallSite;
use jadx_input_api::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_input_api::api::plugins::input::insns::insn_index_type::InsnIndexType;
use jadx_input_api::api::plugins::input::insns::opcode::Opcode;
use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::code::array_type;
use crate::plugins::input::java::data::code::code_decode_state::CodeDecodeState;
use crate::plugins::input::java::data::code::java_insn_info::JavaInsnInfo;
use crate::plugins::input::java::data::const_pool_reader::ConstPoolReader;
use crate::plugins::input::java::data::java_method_ref::JavaMethodRef;

/// Java `public class JavaInsnData implements InsnData`.
///
/// Java's `state` field (the `CodeDecodeState` this insn belongs to) is the owner here: the
/// state holds the insn (`CodeDecodeState.insn`), methods that need the state take it as
/// `state`, and the `InsnData` interface is implemented on `CodeDecodeState` (below), which is
/// the object passed to the consumer.
pub struct JavaInsnData {
	insn_info: Option<&'static JavaInsnInfo>,
	opcode: Opcode,
	decoded: bool,
	opcode_unit: i32,
	payload_size: i32,
	insn_start: i32,
	offset: i32,
	regs_count: i32,
	args_reg: Vec<i32>,
	result_reg: i32,
	literal: i64,
	target: i32,
	index: i32,
	payload: Option<Shared<dyn ICustomPayload>>,
}

impl JavaInsnData {
	/// Java `public JavaInsnData(CodeDecodeState state)`.
	pub fn new() -> JavaInsnData {
		JavaInsnData {
			insn_info: None,
			// JAVA: null until the first `setOpcode` (set before the insn is handed out)
			opcode: Opcode::NOP,
			decoded: false,
			opcode_unit: 0,
			payload_size: 0,
			insn_start: 0,
			offset: 0,
			regs_count: 0,
			args_reg: vec![0; 16],
			result_reg: 0,
			literal: 0,
			target: 0,
			index: 0,
			payload: None,
		}
	}

	fn insn_info(&self) -> &'static JavaInsnInfo {
		self.insn_info.expect("NPE: JavaInsnData.insnInfo")
	}

	/// Java `public void decode()`.
	pub fn decode(state: &mut CodeDecodeState) {
		let decoder = state.insn.insn_info().get_decoder();
		if let Some(decoder) = decoder {
			decoder.decode(state);
			state.decoded();
		}
		state.insn.decoded = true;
	}

	/// Java `public void skip()`.
	pub fn skip(state: &mut CodeDecodeState) {
		let decoder = state.insn.insn_info().get_decoder();
		if let Some(decoder) = decoder {
			decoder.skip(state);
		}
	}

	/// Java `public int getOffset()`.
	pub fn get_offset(&self) -> i32 {
		self.offset
	}

	/// Java `public int getFileOffset()`.
	pub fn get_file_offset(&self) -> i32 {
		self.insn_start
	}

	/// Java `public Opcode getOpcode()`.
	pub fn get_opcode(&self) -> Opcode {
		self.opcode
	}

	/// Java `public void setOpcode(Opcode opcode)`.
	pub fn set_opcode(&mut self, opcode: Opcode) {
		self.opcode = opcode;
	}

	/// Java `public String getOpcodeMnemonic()`.
	pub fn get_opcode_mnemonic(&self) -> JStr {
		JStr::from(self.insn_info().get_name())
	}

	/// Java `public byte[] getByteCode()`.
	pub fn get_byte_code(state: &CodeDecodeState) -> Vec<i8> {
		let reader = state.reader();
		let start_offset = reader.get_offset();
		// JAVA: try { .. } finally { reader.absPos(startOffset); }
		let r = jadx_java::java::exceptions::java_try(|| {
			reader.abs_pos(state.insn.insn_start);
			Ok(reader.read_bytes(1 + state.insn.payload_size))
		});
		reader.abs_pos(start_offset);
		match r {
			Ok(v) => v,
			Err(e) => jadx_java::java::exceptions::throw(e),
		}
	}

	/// Java `public InsnIndexType getIndexType()`.
	pub fn get_index_type(&self) -> InsnIndexType {
		self.insn_info().get_index_type()
	}

	/// Java `public int getRawOpcodeUnit()`.
	pub fn get_raw_opcode_unit(&self) -> i32 {
		self.opcode_unit
	}

	/// Java `public int getRegsCount()`.
	pub fn get_regs_count(&self) -> i32 {
		self.regs_count
	}

	/// Java `public int getReg(int argNum)`.
	pub fn get_reg(&self, arg_num: i32) -> i32 {
		self.args_reg[arg_num as usize]
	}

	/// Java `public int getResultReg()`.
	pub fn get_result_reg(&self) -> i32 {
		self.result_reg
	}

	/// Java `public void setResultReg(int resultReg)`.
	pub fn set_result_reg(&mut self, result_reg: i32) {
		self.result_reg = result_reg;
	}

	/// Java `public long getLiteral()`.
	pub fn get_literal(&self) -> i64 {
		self.literal
	}

	/// Java `public int getTarget()`.
	pub fn get_target(&self) -> i32 {
		self.target
	}

	/// Java `public int getIndex()`.
	pub fn get_index(&self) -> i32 {
		self.index
	}

	/// Java `public int getPayloadSize()`.
	pub fn get_payload_size(&self) -> i32 {
		self.payload_size
	}

	/// Java `public String getIndexAsString()`.
	pub fn get_index_as_string(state: &CodeDecodeState) -> Option<JStr> {
		Self::const_pool_reader(state).get_utf8(state.insn.index)
	}

	/// Java `public String getIndexAsType()`.
	pub fn get_index_as_type(state: &CodeDecodeState) -> JStr {
		if state.insn.insn_info().get_opcode() == 0xbc {
			// newarray
			return array_type::by_value(state.insn.index);
		}
		Self::const_pool_reader(state).get_class(state.insn.index)
	}

	/// Java `public IFieldRef getIndexAsField()`.
	pub fn get_index_as_field(state: &CodeDecodeState) -> Shared<dyn IFieldRef> {
		Self::const_pool_reader(state).get_field_ref(state.insn.index)
	}

	/// Java `public IMethodRef getIndexAsMethod()` (concrete type kept for `setPayload`).
	pub fn get_index_as_method(state: &CodeDecodeState) -> Shared<JavaMethodRef> {
		Self::const_pool_reader(state).get_method_ref(state.insn.index)
	}

	/// Java `public ICallSite getIndexAsCallSite()` (concrete type kept for `setPayload`).
	pub fn get_index_as_call_site(state: &CodeDecodeState) -> Shared<CallSite> {
		Self::const_pool_reader(state).get_call_site(state.insn.index)
	}

	/// Java `public @Nullable ICustomPayload getPayload()`.
	pub fn get_payload(&self) -> Option<Shared<dyn ICustomPayload>> {
		self.payload.clone()
	}

	/// Java `public void setInsnInfo(JavaInsnInfo insnInfo)`.
	pub fn set_insn_info(&mut self, insn_info: &'static JavaInsnInfo) {
		self.insn_info = Some(insn_info);
	}

	/// Java `public boolean isDecoded()`.
	pub fn is_decoded(&self) -> bool {
		self.decoded
	}

	/// Java `public void setDecoded(boolean decoded)`.
	pub fn set_decoded(&mut self, decoded: bool) {
		self.decoded = decoded;
	}

	/// Java `public void setOpcodeUnit(int opcodeUnit)`.
	pub fn set_opcode_unit(&mut self, opcode_unit: i32) {
		self.opcode_unit = opcode_unit;
	}

	/// Java `public void setPayloadSize(int payloadSize)`.
	pub fn set_payload_size(&mut self, payload_size: i32) {
		self.payload_size = payload_size;
	}

	/// Java `public void setInsnStart(int insnStart)`.
	pub fn set_insn_start(&mut self, insn_start: i32) {
		self.insn_start = insn_start;
	}

	/// Java `public void setOffset(int offset)`.
	pub fn set_offset(&mut self, offset: i32) {
		self.offset = offset;
	}

	/// Java `public void setArgReg(int arg, int reg)`.
	pub fn set_arg_reg(&mut self, arg: i32, reg: i32) {
		self.args_reg[arg as usize] = reg;
	}

	/// Java `public void setRegsCount(int regsCount)`.
	pub fn set_regs_count(&mut self, regs_count: i32) {
		self.regs_count = regs_count;
		if (self.args_reg.len() as i32) < regs_count {
			self.args_reg = vec![0; regs_count as usize];
		}
	}

	/// Java `public int[] getRegsArray()`.
	pub fn get_regs_array(&mut self) -> &mut [i32] {
		&mut self.args_reg
	}

	/// Java `public void setLiteral(long literal)`.
	pub fn set_literal(&mut self, literal: i64) {
		self.literal = literal;
	}

	/// Java `public void setTarget(int target)`.
	pub fn set_target(&mut self, target: i32) {
		self.target = target;
	}

	/// Java `public void setIndex(int index)`.
	pub fn set_index(&mut self, index: i32) {
		self.index = index;
	}

	/// Java `public void setPayload(ICustomPayload payload)`.
	pub fn set_payload(&mut self, payload: Option<Shared<dyn ICustomPayload>>) {
		self.payload = payload;
	}

	/// Java `public ConstPoolReader constPoolReader()`.
	pub fn const_pool_reader(state: &CodeDecodeState) -> &ConstPoolReader {
		state.cls_data().get_const_pool_reader()
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str(&format!("0x{:04X}", self.offset));
		sb.append_str(": ").append_str(self.get_opcode().name());
		match self.insn_info {
			None => {
				sb.append_str(&format!("(0x{:04X})", self.opcode_unit));
			}
			Some(_) => {
				let regs_count = self.get_regs_count();
				if self.is_decoded() {
					sb.append_char(' ' as u16);
					for i in 0..regs_count {
						if i != 0 {
							sb.append_str(", ");
						}
						sb.append_str("r").append_str(&self.args_reg[i as usize].to_string());
					}
				}
			}
		}
		sb.build()
	}
}

/// Java `JavaInsnData implements InsnData`, on the owning state (see the struct doc).
impl InsnData for CodeDecodeState {
	fn decode(&mut self) {
		JavaInsnData::decode(self)
	}

	fn get_offset(&self) -> i32 {
		self.insn.get_offset()
	}

	fn get_file_offset(&self) -> i32 {
		self.insn.get_file_offset()
	}

	fn get_opcode(&self) -> Opcode {
		self.insn.get_opcode()
	}

	fn get_opcode_mnemonic(&self) -> JStr {
		self.insn.get_opcode_mnemonic()
	}

	fn get_byte_code(&self) -> Vec<i8> {
		JavaInsnData::get_byte_code(self)
	}

	fn get_index_type(&self) -> InsnIndexType {
		self.insn.get_index_type()
	}

	fn get_raw_opcode_unit(&self) -> i32 {
		self.insn.get_raw_opcode_unit()
	}

	fn get_regs_count(&self) -> i32 {
		self.insn.get_regs_count()
	}

	fn get_reg(&self, arg_num: i32) -> i32 {
		self.insn.get_reg(arg_num)
	}

	fn get_result_reg(&self) -> i32 {
		self.insn.get_result_reg()
	}

	fn get_literal(&self) -> i64 {
		self.insn.get_literal()
	}

	fn get_target(&self) -> i32 {
		self.insn.get_target()
	}

	fn get_index(&self) -> i32 {
		self.insn.get_index()
	}

	fn get_index_as_string(&self) -> JStr {
		JavaInsnData::get_index_as_string(self).expect("NPE: JavaInsnData.getIndexAsString() returned null")
	}

	fn get_index_as_type(&self) -> JStr {
		JavaInsnData::get_index_as_type(self)
	}

	fn get_index_as_field(&self) -> Shared<dyn IFieldRef> {
		JavaInsnData::get_index_as_field(self)
	}

	fn get_index_as_method(&self) -> Shared<dyn IMethodRef> {
		JavaInsnData::get_index_as_method(self).upcast(|a| a as _)
	}

	fn get_index_as_call_site(&self) -> Shared<dyn ICallSite> {
		JavaInsnData::get_index_as_call_site(self).upcast(|a| a as _)
	}

	/// Java `public IMethodProto getIndexAsProto(int protoIndex)`: `return null;`
	fn get_index_as_proto(&self, proto_index: i32) -> Box<dyn IMethodProto> {
		panic!("NPE: JavaInsnData.getIndexAsProto() returns null")
	}

	/// Java `public IMethodHandle getIndexAsMethodHandle()`: `return null;`
	fn get_index_as_method_handle(&self) -> Shared<dyn IMethodHandle> {
		panic!("NPE: JavaInsnData.getIndexAsMethodHandle() returns null")
	}

	fn get_payload(&self) -> Option<Shared<dyn ICustomPayload>> {
		self.insn.get_payload()
	}

	fn to_jstring(&self) -> JStr {
		self.insn.to_jstring()
	}
}
