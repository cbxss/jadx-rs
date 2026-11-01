// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/JavaInsnInfo.java

//! `public class JavaInsnInfo`: immutable per-opcode descriptor (TYPES.tsv `value`/`identity`).
//! Instances live in the static `JavaInsnsRegister.INSN_INFO` table, like jadx-dex-input's
//! `DexInsnInfo`.

use std::sync::Arc;

use jadx_input_api::api::plugins::input::insns::insn_index_type::InsnIndexType;
use jadx_input_api::api::plugins::input::insns::opcode::Opcode;
use jadx_java::java::fmt::int_to_hex_string;
use jadx_java::java::{JStr, JStrBuilder};

use crate::plugins::input::java::data::code::decoders::i_java_insn_decoder::IJavaInsnDecoder;

/// Java `public class JavaInsnInfo`.
// JAVA: `decoder` is nullable (`register(arr, 0x00, "nop", ..., null)`) -> `Option`. Decoders are
// stateless lambdas / immutable objects held by a static table, so the handle is a `Sync`
// `Arc<dyn ..>` (the table stays a `LazyLock`) instead of `Shared<dyn ..>`.
#[derive(Clone)]
pub struct JavaInsnInfo {
	opcode: i32,
	name: JStr,
	payload_size: i32,
	regs_count: i32,
	api_opcode: Opcode,
	index_type: InsnIndexType,
	decoder: Option<Arc<dyn IJavaInsnDecoder + Send + Sync>>,
}

impl JavaInsnInfo {
	/// Java `public JavaInsnInfo(int opcode, String name, int payloadSize, int regsCount, Opcode apiOpcode,
	/// InsnIndexType indexType, IJavaInsnDecoder decoder)`.
	#[allow(clippy::too_many_arguments)]
	pub fn new(
		opcode: i32,
		name: JStr,
		payload_size: i32,
		regs_count: i32,
		api_opcode: Opcode,
		index_type: InsnIndexType,
		decoder: Option<Arc<dyn IJavaInsnDecoder + Send + Sync>>,
	) -> JavaInsnInfo {
		JavaInsnInfo {
			opcode,
			name,
			payload_size,
			regs_count,
			api_opcode,
			index_type,
			decoder,
		}
	}

	/// Java `public int getOpcode()`.
	pub fn get_opcode(&self) -> i32 {
		self.opcode
	}

	/// Java `public String getName()`.
	pub fn get_name(&self) -> &JStr {
		&self.name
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

	/// Java `public IJavaInsnDecoder getDecoder()` (nullable).
	pub fn get_decoder(&self) -> Option<&Arc<dyn IJavaInsnDecoder + Send + Sync>> {
		self.decoder.as_ref()
	}

	/// Java `toString()`: `"0x" + Integer.toHexString(opcode) + ": " + name`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("0x");
		sb.append_str(&int_to_hex_string(self.opcode));
		sb.append_str(": ");
		sb.append(&self.name);
		sb.build()
	}
}

impl std::fmt::Display for JavaInsnInfo {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		write!(f, "{}", self.to_jstring())
	}
}
