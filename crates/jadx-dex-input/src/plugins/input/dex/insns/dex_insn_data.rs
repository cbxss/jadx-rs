// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/insns/DexInsnData.java

//! `public class DexInsnData implements InsnData`: the reusable instruction cursor that
//! `DexCodeReader.visitInstructions` fills for every instruction and passes to the consumer.
//!
//! Value class (TYPES.tsv scope `value`, equality `identity`). Field types from OWNERSHIP.tsv:
//! `codeData` is an owned `DexCodeReader`; its `in` during the visit is the `code_in` handle
//! (shared with `visitInstructions`), `argsReg` is `Box<[i32]>`, `payload` is `Option<Shared<dyn ICustomPayload>>`
//! (`@Nullable`, PORTING.md resolved question 9).
//!
//! Deviations from OWNERSHIP.tsv (guide gap, `overrides.tsv` rows pending):
//! - `externalReader` / `secondExtReader` are `Shared<SectionReader>`: Java's index accessors
//!   (`getIndexAs*`, reached through `&self` `InsnData` methods) move the readers' positions.
//! - `insnInfo` is `Option<&'static DexInsnInfo>`: Java aliases the static `DexInsnInfo.get` table
//!   entry (null for unknown opcodes).

use jadx_input_api::api::plugins::input::data::i_call_site::ICallSite;
use jadx_input_api::api::plugins::input::data::i_field_ref::IFieldRef;
use jadx_input_api::api::plugins::input::data::i_method_handle::IMethodHandle;
use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_input_api::api::plugins::input::data::i_method_ref::IMethodRef;
use jadx_input_api::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_input_api::api::plugins::input::insns::insn_index_type::InsnIndexType;
use jadx_input_api::api::plugins::input::insns::opcode::Opcode;
use jadx_java::java::lang::aget;
use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::plugins::input::dex::insns::dex_insn_info::DexInsnInfo;
use crate::plugins::input::dex::insns::dex_insn_mnemonics;
use crate::plugins::input::dex::sections::dex_code_reader::DexCodeReader;
use crate::plugins::input::dex::sections::section_reader::SectionReader;

/// Java `public class DexInsnData implements InsnData`.
pub struct DexInsnData {
	/// Java `private final DexCodeReader codeData`.
	code_data: DexCodeReader,
	/// Java `codeData.in` during the visit: the reader `visitInstructions` advances, shared with
	/// it (the compact `DexCodeReader` keeps no reader between calls, PORTING.md 30 M-B).
	code_in: Shared<SectionReader>,
	/// Java `private final SectionReader externalReader`.
	external_reader: Shared<SectionReader>,
	/// Java `private final SectionReader secondExtReader`.
	second_ext_reader: Shared<SectionReader>,

	/// Java `private DexInsnInfo insnInfo` (null for unknown opcode units).
	insn_info: Option<&'static DexInsnInfo>,
	/// Java `private boolean decoded`.
	decoded: bool,
	/// Java `private int opcodeUnit`.
	opcode_unit: i32,
	/// Java `private int length`.
	length: i32,
	/// Java `private int insnStart`.
	insn_start: i32,

	/// Java `private int offset`.
	offset: i32,
	/// Java `private int[] argsReg = new int[5]`.
	args_reg: Box<[i32]>,
	/// Java `private int regsCount`.
	regs_count: i32,
	/// Java `private long literal`.
	literal: i64,
	/// Java `private int target`.
	target: i32,
	/// Java `private int index`.
	index: i32,
	/// Java `@Nullable private ICustomPayload payload`.
	payload: Option<Shared<dyn ICustomPayload>>,
}

impl DexInsnData {
	/// Java `public DexInsnData(DexCodeReader codeData, SectionReader externalReader)`;
	/// `code_in` is `codeData.in` (see the field).
	pub fn new(code_data: DexCodeReader, code_in: Shared<SectionReader>, external_reader: SectionReader) -> DexInsnData {
		let second_ext_reader = external_reader.copy();
		DexInsnData {
			code_data,
			code_in,
			external_reader: Shared::new(external_reader),
			second_ext_reader: Shared::new(second_ext_reader),
			insn_info: None,
			decoded: false,
			opcode_unit: 0,
			length: 0,
			insn_start: 0,
			offset: 0,
			args_reg: vec![0i32; 5].into_boxed_slice(),
			regs_count: 0,
			literal: 0,
			target: 0,
			index: 0,
			payload: None,
		}
	}
}

impl InsnData for DexInsnData {
	/// Java `public void decode()`.
	fn decode(&mut self) {
		if self.insn_info.is_some() && !self.decoded {
			// Java: `codeData.decode(this);` (resolved question 13d: clone the field's handle out
			// first; the clone shares `in`, so the reader position is Java's).
			let code_data = self.code_data.clone();
			code_data.decode(self);
		}
	}

	/// Java `public int getOffset()`.
	fn get_offset(&self) -> i32 {
		self.offset
	}

	/// Java `public int getFileOffset()`.
	fn get_file_offset(&self) -> i32 {
		self.insn_start
	}

	/// Java `public Opcode getOpcode()`.
	fn get_opcode(&self) -> Opcode {
		let info = self.insn_info;
		match info {
			None => Opcode::UNKNOWN,
			Some(info) => info.get_api_opcode(),
		}
	}

	/// Java `public String getOpcodeMnemonic()`.
	fn get_opcode_mnemonic(&self) -> JStr {
		dex_insn_mnemonics::get(self.opcode_unit)
	}

	/// Java `public byte[] getByteCode()`.
	fn get_byte_code(&self) -> Vec<i8> {
		// JAVA: `return externalReader.getByteCode(insnStart, length * 2); // a unit is 2 bytes`
		self.external_reader.get().get_byte_code(self.insn_start, self.length.wrapping_mul(2))
	}

	/// Java `public int getRawOpcodeUnit()`.
	fn get_raw_opcode_unit(&self) -> i32 {
		self.opcode_unit
	}

	/// Java `public int getRegsCount()`.
	fn get_regs_count(&self) -> i32 {
		self.regs_count
	}

	/// Java `public int getReg(int argNum)`.
	fn get_reg(&self, arg_num: i32) -> i32 {
		// JAVA: `argsReg[argNum]`, an `int[]` read (`regsCount` can exceed its 5 slots)
		*aget(&self.args_reg, arg_num)
	}

	/// Java `public int getResultReg()`.
	fn get_result_reg(&self) -> i32 {
		-1
	}

	/// Java `public long getLiteral()`.
	fn get_literal(&self) -> i64 {
		self.literal
	}

	/// Java `public int getTarget()`.
	fn get_target(&self) -> i32 {
		self.target
	}

	/// Java `public int getIndex()`.
	fn get_index(&self) -> i32 {
		self.index
	}

	/// Not Java: the dex file's `uniqId` and the index.
	fn get_index_key(&self) -> Option<u64> {
		let dex_id = self.external_reader.get_ref().get_dex_reader().get_uniq_id();
		Some(((dex_id as u32 as u64) << 32) | self.index as u32 as u64)
	}

	/// Java `public InsnIndexType getIndexType()`.
	fn get_index_type(&self) -> InsnIndexType {
		self.insn_info.expect("NPE: DexInsnData.java:116: insnInfo").get_index_type()
	}

	/// Java `public String getIndexAsString()`.
	fn get_index_as_string(&self) -> JStr {
		// SectionReader.getString is @Nullable only for NO_INDEX (-1), which a decoded string index
		// never is (resolved question 14a); the trait returns JStr.
		self.external_reader
			.get()
			.get_string(self.index)
			.expect("NPE: DexInsnData.java:121: externalReader.getString(index)")
	}

	/// Java `public String getIndexAsType()`.
	fn get_index_as_type(&self) -> JStr {
		// SectionReader.getType is @Nullable only for NO_INDEX (-1), which a decoded type index
		// never is (resolved question 14a); the trait returns JStr.
		self.external_reader
			.get()
			.get_type(self.index)
			.expect("NPE: DexInsnData.java:126: externalReader.getType(index)")
	}

	/// Java `public IFieldRef getIndexAsField()`.
	fn get_index_as_field(&self) -> Shared<dyn IFieldRef> {
		// Java: `return externalReader.getFieldRef(index);`
		self.external_reader.get().get_field_ref(self.index)
	}

	/// Java `public IMethodRef getIndexAsMethod()`.
	fn get_index_as_method(&self) -> Shared<dyn IMethodRef> {
		let method_ref = self.external_reader.get().get_method_ref(self.index);
		Shared::new(method_ref).upcast(|a| a as _)
	}

	/// Java `public ICallSite getIndexAsCallSite()`.
	fn get_index_as_call_site(&self) -> Shared<dyn ICallSite> {
		// Java: `return externalReader.getCallSite(index, secondExtReader);`
		self.external_reader.get().get_call_site(self.index, &mut self.second_ext_reader.get())
	}

	/// Currently, protoIndex is either being stored at index or target, index for const-method-type,
	/// target for invoke-polymorphic(/range)
	fn get_index_as_proto(&self, proto_index: i32) -> Option<Box<dyn IMethodProto>> {
		let method_proto = self.external_reader.get().get_method_proto(proto_index);
		Some(Box::new(method_proto))
	}

	/// Java `public IMethodHandle getIndexAsMethodHandle()`.
	fn get_index_as_method_handle(&self) -> Option<Shared<dyn IMethodHandle>> {
		// Java: `return externalReader.getMethodHandle(index);`
		Some(self.external_reader.get().get_method_handle(self.index))
	}

	/// Java `@Nullable public ICustomPayload getPayload()`.
	fn get_payload(&self) -> Option<Shared<dyn ICustomPayload>> {
		self.payload.clone()
	}

	/// Java `public String toString()` (trait-level, so `&dyn InsnData` callers reach it).
	fn to_jstring(&self) -> JStr {
		DexInsnData::to_jstring(self)
	}
}

impl DexInsnData {
	/// Java `public int[] getArgsReg()`: live view of the internal array.
	pub fn get_args_reg(&self) -> &[i32] {
		&self.args_reg
	}

	/// Mutable twin of `getArgsReg()`: Java callers (insn formats) write registers into the array.
	pub fn get_args_reg_mut(&mut self) -> &mut [i32] {
		&mut self.args_reg
	}

	/// Java `public void setArgsReg(int[] argsReg)`.
	pub fn set_args_reg(&mut self, args_reg: Box<[i32]>) {
		self.args_reg = args_reg;
	}

	/// Java `public void setRegsCount(int regsCount)`.
	pub fn set_regs_count(&mut self, regs_count: i32) {
		self.regs_count = regs_count;
	}

	/// Java `public int getLength()`.
	pub fn get_length(&self) -> i32 {
		self.length
	}

	/// Java `public void setLength(int length)`.
	pub fn set_length(&mut self, length: i32) {
		self.length = length;
	}

	/// Java `public void setInsnStart(int start)`.
	pub fn set_insn_start(&mut self, start: i32) {
		self.insn_start = start;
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

	/// Java `public boolean isDecoded()`.
	pub fn is_decoded(&self) -> bool {
		self.decoded
	}

	/// Java `public void setDecoded(boolean decoded)`.
	pub fn set_decoded(&mut self, decoded: bool) {
		self.decoded = decoded;
	}

	/// Java `public void setOffset(int offset)`.
	pub fn set_offset(&mut self, offset: i32) {
		self.offset = offset;
	}

	/// Java `public DexInsnInfo getInsnInfo()`.
	pub fn get_insn_info(&self) -> Option<&'static DexInsnInfo> {
		self.insn_info
	}

	/// Java `public void setInsnInfo(DexInsnInfo insnInfo)` (`visitInstructions` passes null for
	/// unknown opcode units).
	pub fn set_insn_info(&mut self, insn_info: Option<&'static DexInsnInfo>) {
		self.insn_info = insn_info;
	}

	/// Java `public DexCodeReader getCodeData()`.
	///
	/// In Java, calling a positioning accessor of it (`getRegistersCount`, `getUnitsCount`,
	/// `getTries`, `getDebugInfo`) during the visit would move the shared `in` and break the visit
	/// loop; here those accessors build their own reader (PORTING.md 30 M-B). No consumer calls
	/// them during a visit; operand reads go through `get_code_in`.
	pub fn get_code_data(&self) -> &DexCodeReader {
		&self.code_data
	}

	/// Mutable twin of `getCodeData()`.
	pub fn get_code_data_mut(&mut self) -> &mut DexCodeReader {
		&mut self.code_data
	}

	/// Java `getCodeData().in`: the reader of the running `visitInstructions`.
	pub fn get_code_in(&self) -> &Shared<SectionReader> {
		&self.code_in
	}

	/// Java `public int getOpcodeUnit()`.
	pub fn get_opcode_unit(&self) -> i32 {
		self.opcode_unit
	}

	/// Java `public void setOpcodeUnit(int opcodeUnit)`.
	pub fn set_opcode_unit(&mut self, opcode_unit: i32) {
		self.opcode_unit = opcode_unit;
	}

	/// Java `public void setPayload(ICustomPayload payload)` (`visitInstructions` passes null).
	pub fn set_payload(&mut self, payload: Option<Shared<dyn ICustomPayload>>) {
		self.payload = payload;
	}

	/// Java `public String toString()`. Also exposed via `InsnData::to_jstring`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		// Java `String.format("0x%04X", offset)`: Rust `{:X}` on i32 is two's complement, like Java.
		sb.append_str(&format!("0x{:04X}", self.offset));
		sb.append_str(": ").append(&self.get_opcode().to_jstring());
		if self.insn_info.is_none() {
			sb.append_str(&format!("(0x{:04X})", self.opcode_unit));
		} else {
			let regs_count = self.get_regs_count();
			if self.is_decoded() {
				sb.append_char(b' ' as u16);
				let mut i = 0;
				while i < regs_count {
					if i != 0 {
						sb.append_str(", ");
					}
					// JAVA: `argsReg[i]`, an `int[]` read
					sb.append_str("r").append_str(&aget(&self.args_reg, i).to_string());
					i += 1;
				}
			}
		}
		sb.build()
	}
}

impl std::fmt::Display for DexInsnData {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		std::fmt::Display::fmt(&self.to_jstring(), f)
	}
}
