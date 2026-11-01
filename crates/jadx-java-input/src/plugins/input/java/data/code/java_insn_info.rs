// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/JavaInsnInfo.java

use jadx_input_api::api::plugins::input::insns::insn_index_type::InsnIndexType;
use jadx_input_api::api::plugins::input::insns::opcode::Opcode;
use jadx_java::java::fmt::int_to_hex_string;
use jadx_java::java::JStr;

use crate::plugins::input::java::data::code::decoders::i_java_insn_decoder::IJavaInsnDecoder;

/// Java `public class JavaInsnInfo`.
pub struct JavaInsnInfo {
	opcode: i32,
	name: &'static str,
	payload_size: i32,
	regs_count: i32,
	api_opcode: Opcode,
	index_type: InsnIndexType,
	decoder: Option<Box<dyn IJavaInsnDecoder>>,
}

impl JavaInsnInfo {
	/// Java `public JavaInsnInfo(int opcode, String name, int payloadSize, int regsCount, Opcode
	/// apiOpcode, InsnIndexType indexType, IJavaInsnDecoder decoder)`.
	pub fn new(
		opcode: i32,
		name: &'static str,
		payload_size: i32,
		regs_count: i32,
		api_opcode: Opcode,
		index_type: InsnIndexType,
		decoder: Option<Box<dyn IJavaInsnDecoder>>,
	) -> JavaInsnInfo {
		JavaInsnInfo { opcode, name, payload_size, regs_count, api_opcode, index_type, decoder }
	}

	/// Java `public int getOpcode()`.
	pub fn get_opcode(&self) -> i32 {
		self.opcode
	}

	/// Java `public String getName()`.
	pub fn get_name(&self) -> &'static str {
		self.name
	}

	/// Java `public int getPayloadSize()`.
	pub fn get_payload_size(&self) -> i32 {
		self.payload_size
	}

	/// Java `public int getRegsCount()`.
	pub fn get_regs_count(&self) -> i32 {
		self.regs_count
	}

	/// Java `public Opcode getApiOpcode()`.
	pub fn get_api_opcode(&self) -> Opcode {
		self.api_opcode
	}

	/// Java `public InsnIndexType getIndexType()`.
	pub fn get_index_type(&self) -> InsnIndexType {
		self.index_type
	}

	/// Java `public IJavaInsnDecoder getDecoder()`.
	pub fn get_decoder(&self) -> Option<&dyn IJavaInsnDecoder> {
		self.decoder.as_deref()
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		JStr::from(format!("0x{}: {}", int_to_hex_string(self.opcode), self.name))
	}
}
