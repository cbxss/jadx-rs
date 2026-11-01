// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/code/JavaInsnData.java

//! `public class JavaInsnData implements InsnData`: the reusable instruction cursor that
//! `JavaCodeReader.visitInstructions` fills for every bytecode instruction and passes to the
//! consumer (one reused insn, owned by the method's `CodeDecodeState`).
//!
//! Value class (TYPES.tsv scope `value`, equality `identity`). Field types from OWNERSHIP.tsv.
//! `state` is `Option<Box<CodeDecodeState>>`: the insn owns the state.
// JAVA: `new JavaInsnData(state); state.setInsn(insn)` makes the two reference each other. Ported
// ownership (OWNERSHIP.tsv JavaInsnData.state / CodeDecodeState.insn): the insn owns the state, and
// `CodeDecodeState.insn` is `Some` only while `decode()` / `skip()` runs. For that time the insn
// moves itself into the state (`state.set_insn(..)`), the decoder reaches it through
// `state.insn()` exactly as in Java, and afterwards the insn is moved back out and takes its state
// back (also on unwind). Outside decode/skip, `JavaCodeReader` reaches the state through
// `insn.state_mut()` (Java's `state.onInsn(..)`).

use jadx_input_api::api::plugins::input::data::i_call_site::ICallSite;
use jadx_input_api::api::plugins::input::data::i_field_ref::IFieldRef;
use jadx_input_api::api::plugins::input::data::i_method_handle::IMethodHandle;
use jadx_input_api::api::plugins::input::data::i_method_proto::IMethodProto;
use jadx_input_api::api::plugins::input::data::i_method_ref::IMethodRef;
use jadx_input_api::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_input_api::api::plugins::input::insns::insn_index_type::InsnIndexType;
use jadx_input_api::api::plugins::input::insns::opcode::Opcode;
use jadx_java::java::exceptions::{java_try, throw};
use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::{Shared, SharedRef};

use crate::plugins::input::java::data::code::array_type;
use crate::plugins::input::java::data::code::code_decode_state::CodeDecodeState;
use crate::plugins::input::java::data::code::java_insn_info::JavaInsnInfo;
use crate::plugins::input::java::data::const_pool_reader::ConstPoolReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaInsnData implements InsnData`.
pub struct JavaInsnData {
	/// Java `private final CodeDecodeState state` (owned; `None` only while this insn's contents
	/// are moved into `state.insn` during `decode()` / `skip()`).
	state: Option<Box<CodeDecodeState>>,

	/// Java `private JavaInsnInfo insnInfo` (null until the first `setInsnInfo`).
	insn_info: Option<JavaInsnInfo>,
	/// Java `private Opcode opcode` (null until the first `setOpcode`).
	opcode: Option<Opcode>,
	/// Java `private boolean decoded`.
	decoded: bool,
	/// Java `private int opcodeUnit`.
	opcode_unit: i32,
	/// Java `private int payloadSize`.
	payload_size: i32,
	/// Java `private int insnStart`.
	insn_start: i32,
	/// Java `private int offset`.
	offset: i32,
	/// Java `private int regsCount`.
	regs_count: i32,
	/// Java `private int[] argsReg = new int[16]`.
	args_reg: Box<[i32]>,
	/// Java `private int resultReg`.
	result_reg: i32,
	/// Java `private long literal`.
	literal: i64,
	/// Java `private int target`.
	target: i32,
	/// Java `private int index`.
	index: i32,
	/// Java `@Nullable private ICustomPayload payload`.
	payload: Option<Shared<dyn ICustomPayload>>,
}

impl JavaInsnData {
	/// Java `public JavaInsnData(CodeDecodeState state)`.
	pub fn new(state: Box<CodeDecodeState>) -> JavaInsnData {
		JavaInsnData::with_state(Some(state))
	}

	/// Field initializers shared by `new` and the stand-in left behind by `run_with_state`.
	fn with_state(state: Option<Box<CodeDecodeState>>) -> JavaInsnData {
		JavaInsnData {
			state,
			insn_info: None,
			opcode: None,
			decoded: false,
			opcode_unit: 0,
			payload_size: 0,
			insn_start: 0,
			offset: 0,
			regs_count: 0,
			args_reg: vec![0i32; 16].into_boxed_slice(),
			result_reg: 0,
			literal: 0,
			target: 0,
			index: 0,
			payload: None,
		}
	}

	/// The `state` field.
	pub fn state(&self) -> &CodeDecodeState {
		self.state.as_deref().expect("NPE: JavaInsnData.state")
	}

	/// The `state` field, mutable (`JavaCodeReader` calls `state.onInsn(..)` through it).
	pub fn state_mut(&mut self) -> &mut CodeDecodeState {
		self.state.as_deref_mut().expect("NPE: JavaInsnData.state")
	}

	/// Runs `f` on the state while the state holds this insn (Java: `decoder.decode(state)` /
	/// `decoder.skip(state)` with `state.insn() == this`). The insn moves itself into
	/// `state.insn` for the call, and is moved back (with its state) afterwards, also on unwind.
	fn run_with_state(&mut self, f: impl FnOnce(&mut CodeDecodeState)) {
		/// Restores the insn and its state into `slot` when dropped.
		struct Restore<'a> {
			slot: &'a mut JavaInsnData,
			state: Option<Box<CodeDecodeState>>,
		}
		impl Drop for Restore<'_> {
			fn drop(&mut self) {
				if let Some(mut state) = self.state.take() {
					if let Some(insn) = state.take_insn() {
						*self.slot = insn;
					}
					self.slot.state = Some(state);
				}
			}
		}

		let mut state = self.state.take().expect("NPE: JavaInsnData.state");
		let insn = std::mem::replace(self, JavaInsnData::with_state(None));
		state.set_insn(insn);
		let mut guard = Restore { slot: self, state: Some(state) };
		if let Some(state) = guard.state.as_deref_mut() {
			f(state);
		}
	}

	/// The non-null `insnInfo` (Java dereferences it without a check).
	fn insn_info(&self) -> &JavaInsnInfo {
		self.insn_info.as_ref().expect("NPE: JavaInsnData.insnInfo")
	}

	/// Java `public void skip()`.
	pub fn skip(&mut self) {
		// JAVA: `IJavaInsnDecoder decoder = insnInfo.getDecoder();` (handle cloned out: the decoder
		// writes this insn through `state.insn()`).
		let decoder = self.insn_info().get_decoder().cloned();
		if let Some(decoder) = decoder {
			self.run_with_state(|state| decoder.skip(state));
		}
	}

	/// Java `public int getPayloadSize()`.
	pub fn get_payload_size(&self) -> i32 {
		self.payload_size
	}

	/// Java `public void setOpcode(Opcode opcode)`.
	pub fn set_opcode(&mut self, opcode: Opcode) {
		self.opcode = Some(opcode);
	}

	/// Java `public void setResultReg(int resultReg)`.
	pub fn set_result_reg(&mut self, result_reg: i32) {
		self.result_reg = result_reg;
	}

	/// Java `public void setInsnInfo(JavaInsnInfo insnInfo)`.
	pub fn set_insn_info(&mut self, insn_info: JavaInsnInfo) {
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
			// JAVA: `new int[regsCount]` (zero-filled; previous registers are dropped).
			self.args_reg = vec![0i32; regs_count as usize].into_boxed_slice();
		}
	}

	/// Java `public int[] getRegsArray()`: live view of the internal array.
	pub fn get_regs_array(&self) -> &[i32] {
		&self.args_reg
	}

	/// Mutable twin of `getRegsArray()`: Java callers (`InvokeDecoder`) write into the array.
	pub fn get_regs_array_mut(&mut self) -> &mut [i32] {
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

	/// Java `public void setPayload(ICustomPayload payload)` (`visitInstructions` passes null).
	pub fn set_payload(&mut self, payload: Option<Shared<dyn ICustomPayload>>) {
		self.payload = payload;
	}

	/// Java `public ConstPoolReader constPoolReader()`.
	// JAVA: `state.clsData().getConstPoolReader()`; `clsData()` is a `Shared` handle, so the
	// reader is reached through a shared guard on the class data (derefs to `ConstPoolReader`).
	pub fn const_pool_reader(&self) -> ConstPoolReaderRef<'_> {
		ConstPoolReaderRef { cls_data: self.state().cls_data().get_ref() }
	}

	/// Java `public String toString()`. Also exposed via `InsnData::to_jstring`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		// Java `String.format("0x%04X", offset)`: Rust `{:X}` on i32 is two's complement, like Java.
		sb.append_str(&format!("0x{:04X}", self.offset));
		// JAVA: `append(getOpcode())` renders a null opcode as "null".
		let opcode = self.opcode.map(|o| o.to_jstring());
		sb.append_str(": ").append_nullable(opcode.as_ref());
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
					sb.append_str("r").append_str(&self.args_reg[i as usize].to_string());
					i += 1;
				}
			}
		}
		sb.build()
	}
}

/// Shared guard on the owning class data, dereferencing to its `ConstPoolReader`
/// (the value Java's `constPoolReader()` returns).
pub struct ConstPoolReaderRef<'a> {
	cls_data: SharedRef<'a, JavaClassData>,
}

impl std::ops::Deref for ConstPoolReaderRef<'_> {
	type Target = ConstPoolReader;
	fn deref(&self) -> &ConstPoolReader {
		self.cls_data.get_const_pool_reader()
	}
}

impl InsnData for JavaInsnData {
	/// Java `public void decode()`.
	fn decode(&mut self) {
		// JAVA: `IJavaInsnDecoder decoder = insnInfo.getDecoder();` (handle cloned out: the decoder
		// writes this insn through `state.insn()`).
		let decoder = self.insn_info().get_decoder().cloned();
		if let Some(decoder) = decoder {
			self.run_with_state(|state| {
				decoder.decode(state);
				state.decoded();
			});
		}
		self.decoded = true;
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
		// JAVA: null only before the first `setOpcode`; `visitInstructions` sets it before any read.
		self.opcode.expect("NPE: JavaInsnData.opcode")
	}

	/// Java `public String getOpcodeMnemonic()`.
	fn get_opcode_mnemonic(&self) -> JStr {
		self.insn_info().get_name().clone()
	}

	/// Java `public byte[] getByteCode()`.
	fn get_byte_code(&self) -> Vec<i8> {
		let reader = self.state().reader();
		let start_offset = reader.get_offset();
		// JAVA: try { absPos(insnStart); return readBytes(1 + payloadSize); }
		// finally { absPos(startOffset); }
		let result = java_try(|| {
			reader.abs_pos(self.insn_start);
			Ok(reader.read_bytes(1i32.wrapping_add(self.payload_size)))
		});
		reader.abs_pos(start_offset);
		match result {
			Ok(bytes) => bytes.into_vec(),
			Err(e) => throw(e),
		}
	}

	/// Java `public InsnIndexType getIndexType()`.
	fn get_index_type(&self) -> InsnIndexType {
		self.insn_info().get_index_type()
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
		self.args_reg[arg_num as usize]
	}

	/// Java `public int getResultReg()`.
	fn get_result_reg(&self) -> i32 {
		self.result_reg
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

	/// Java `public String getIndexAsString()`.
	fn get_index_as_string(&self) -> JStr {
		// JAVA: returns `getUtf8(index)` (null for index 0); `InsnData` declares this return
		// non-null, so the NPE is raised here.
		self.const_pool_reader().get_utf8(self.index).expect("NPE: JavaInsnData.getIndexAsString() returns null")
	}

	/// Java `public String getIndexAsType()`.
	fn get_index_as_type(&self) -> JStr {
		if self.insn_info().get_opcode() == 0xbc {
			// newarray
			return array_type::by_value(self.index);
		}
		// JAVA: `getClass` is `@Nullable` but never returns null (it throws NPE first).
		self.const_pool_reader().get_class(self.index).expect("NPE: JavaInsnData.getIndexAsType() returns null")
	}

	/// Java `public IFieldRef getIndexAsField()`.
	fn get_index_as_field(&self) -> Shared<dyn IFieldRef> {
		self.const_pool_reader().get_field_ref(self.index)
	}

	/// Java `public IMethodRef getIndexAsMethod()`.
	fn get_index_as_method(&self) -> Shared<dyn IMethodRef> {
		self.const_pool_reader().get_method_ref(self.index)
	}

	/// Java `public ICallSite getIndexAsCallSite()`.
	fn get_index_as_call_site(&self) -> Shared<dyn ICallSite> {
		self.const_pool_reader().get_call_site(self.index)
	}

	/// Java `public IMethodProto getIndexAsProto(int protoIndex) { return null; }`.
	fn get_index_as_proto(&self, _proto_index: i32) -> Option<Box<dyn IMethodProto>> {
		None
	}

	/// Java `public IMethodHandle getIndexAsMethodHandle() { return null; }`.
	fn get_index_as_method_handle(&self) -> Option<Shared<dyn IMethodHandle>> {
		None
	}

	/// Java `@Nullable public ICustomPayload getPayload()`.
	fn get_payload(&self) -> Option<Shared<dyn ICustomPayload>> {
		self.payload.clone()
	}

	/// Java `public String toString()` (trait-level, so `&dyn InsnData` callers reach it).
	fn to_jstring(&self) -> JStr {
		JavaInsnData::to_jstring(self)
	}
}

impl std::fmt::Display for JavaInsnData {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		std::fmt::Display::fmt(&self.to_jstring(), f)
	}
}
