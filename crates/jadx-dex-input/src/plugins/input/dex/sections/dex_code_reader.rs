// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/DexCodeReader.java

use jadx_java::java::exceptions::{self, ILLEGAL_ARGUMENT_EXCEPTION, NEGATIVE_ARRAY_SIZE_EXCEPTION};
use jadx_java::java::util::HashMap;
use jadx_java::java::JStr;
use jadx_java::jthrow;
use jadx_java::shared::Shared;

use jadx_core::core::utils::exceptions::invalid_data_exception::InvalidDataException;
use jadx_input_api::api::plugins::input::data::i_catch::ICatch;
use jadx_input_api::api::plugins::input::data::i_code_reader::ICodeReader;
use jadx_input_api::api::plugins::input::data::i_debug_info::IDebugInfo;
use jadx_input_api::api::plugins::input::data::i_try::ITry;
use jadx_input_api::api::plugins::input::data::impl_::catch_data::CatchData;
use jadx_input_api::api::plugins::input::data::impl_::try_data::TryData;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;

use crate::plugins::input::dex::dex_exception;
use crate::plugins::input::dex::dex_reader::DexReader;
use crate::plugins::input::dex::insns::dex_insn_data::DexInsnData;
use crate::plugins::input::dex::insns::dex_insn_info::DexInsnInfo;
use crate::plugins::input::dex::sections::debuginfo::debug_info_parser::DebugInfoParser;
use crate::plugins::input::dex::sections::section_reader::SectionReader;

/// Java `public class DexCodeReader implements ICodeReader`.
///
/// Value class (TYPES.tsv: scope `value`, equality `identity`).
///
/// `in` (OWNERSHIP.tsv: `SectionReader`, final) is held as its two lasting parts, the dex reader
/// and the section offset (PORTING.md 30, M-B). A `SectionReader` is fully determined by them
/// (`new SectionReader(dexReader, offset)` duplicates the dex buffer; `copy()` builds exactly
/// that), except for the buffer position. Every accessor below positions the reader
/// (`pos(..)` / `absPos(..)`) before its first read, so the position Java's `in` keeps between
/// calls is never read; each call therefore builds the reader Java would be using, and keeps it
/// for the whole call. `visitInstructions` builds one `Shared<SectionReader>` for the visit:
/// Java's `DexInsnData` decodes through `insn.getCodeData().in`, the same reader (and position)
/// the visit loop advances, so that handle is passed to `DexInsnData` with the reader.
///
/// `Clone` copies the 16 bytes (Java `copy()` gives the same state).
#[derive(Clone)]
pub struct DexCodeReader {
	dex_reader: DexReader,
	/// `in.getOffset()` (Java `in.setOffset` / the `SectionReader` constructor offset).
	offset: i32,
	mth_id: i32,
}

const _: () = assert!(std::mem::size_of::<DexCodeReader>() == 16);

impl DexCodeReader {
	/// Java `public DexCodeReader(SectionReader in)`.
	pub fn new(in_: SectionReader) -> DexCodeReader {
		DexCodeReader { dex_reader: in_.get_dex_reader().clone(), offset: in_.get_offset(), mth_id: 0 }
	}

	/// Java's `in` as it is when an accessor positions it: `new SectionReader(dexReader, offset)`.
	fn in_(&self) -> SectionReader {
		SectionReader::new_dex_reader_int(&self.dex_reader, self.offset)
	}

	/// Java `public DexCodeReader copy()` (`@Override`, covariant return).
	pub fn copy(&self) -> DexCodeReader {
		// JAVA: new DexCodeReader(in.copy()) + setMthId(getMthId())
		DexCodeReader { dex_reader: self.dex_reader.clone(), offset: self.offset, mth_id: self.mth_id }
	}

	/// Java `public void setOffset(int offset)`.
	pub fn set_offset(&mut self, offset: i32) {
		self.offset = offset;
	}

	/// Java `public int getRegistersCount()` (`@Override`).
	pub fn get_registers_count(&self) -> i32 {
		self.in_().pos(0).read_u_short()
	}

	/// Java `public int getArgsStartReg()` (`@Override`).
	pub fn get_args_start_reg(&self) -> i32 {
		-1
	}

	/// Java `public int getUnitsCount()` (`@Override`).
	pub fn get_units_count(&self) -> i32 {
		self.in_().pos(12).read_int()
	}

	/// Java `public void visitInstructions(Consumer<InsnData> insnConsumer)` (`@Override`).
	///
	/// The guard on `in` is never held across the consumer call or `skip`: both read through the
	/// same shared reader (`insn.getCodeData().in`).
	pub fn visit_instructions(&self, insn_consumer: &mut dyn FnMut(&mut dyn InsnData)) {
		let in_shared: Shared<SectionReader> = Shared::new(self.in_());
		let ext_copy = in_shared.get().copy();
		let mut insn_data = DexInsnData::new(self.clone(), in_shared.clone(), ext_copy);
		let size;
		{
			let mut in_ = in_shared.get();
			in_.pos(12);
			size = in_.read_int();
		}
		let mut offset: i32 = 0; // in code units (2 byte)
		while offset < size {
			let insn_start;
			let opcode_unit;
			{
				let mut in_ = in_shared.get();
				insn_start = in_.get_abs_pos();
				opcode_unit = in_.read_u_short();
			}
			let insn_info: Option<&'static DexInsnInfo> = DexInsnInfo::get(opcode_unit);
			insn_data.set_insn_start(insn_start);
			insn_data.set_offset(offset);
			insn_data.set_insn_info(insn_info);
			insn_data.set_opcode_unit(opcode_unit);
			insn_data.set_payload(None);
			insn_data.set_decoded(false);
			if let Some(insn_info) = insn_info {
				let format = insn_info.get_format();
				insn_data.set_regs_count(format.get_regs_count());
				insn_data.set_length(format.get_length());
			} else {
				insn_data.set_regs_count(0);
				insn_data.set_length(1);
			}

			insn_consumer(&mut insn_data);

			if !insn_data.is_decoded() {
				self.skip(&mut insn_data);
			}
			offset = offset.wrapping_add(insn_data.get_length());
		}
	}

	/// Java `public void decode(DexInsnData insn)`.
	pub fn decode(&self, insn: &mut DexInsnData) {
		// JAVA: insn.getInsnInfo().getFormat() -- NPE when insnInfo is null
		let format = insn.get_insn_info().expect("NPE: DexInsnData.insnInfo is null").get_format();
		let opcode_unit = insn.get_opcode_unit();
		// `insn.getCodeData().in`: the shared reader handle, cloned so `insn` can be borrowed mutably.
		let code_in = insn.get_code_in().clone();
		format.decode(insn, opcode_unit, &mut code_in.get());
		insn.set_decoded(true);
	}

	/// Java `public void skip(DexInsnData insn)`.
	pub fn skip(&self, insn: &mut DexInsnData) {
		let insn_info: Option<&'static DexInsnInfo> = insn.get_insn_info();
		if let Some(insn_info) = insn_info {
			let code_reader_in = insn.get_code_in().clone();
			insn_info.get_format().skip(insn, &mut code_reader_in.get());
		}
	}

	/// Java `@Nullable public IDebugInfo getDebugInfo()` (`@Override`).
	pub fn get_debug_info(&self) -> Option<Box<dyn IDebugInfo>> {
		let mut in_ = self.in_();
		let debug_off = in_.pos(8).read_int();
		if debug_off == 0 {
			return None;
		}
		if debug_off < 0 || debug_off > in_.size() {
			exceptions::throw(InvalidDataException::new(Some(JStr::from("Invalid debug info offset"))));
		}
		let regs_count = Self::registers_count_in(&mut in_);
		// JAVA: `new DebugInfoParser(in, ..)` passes the shared reader; the port passes a copy
		// (DebugInfoParser takes `SectionReader` by value).
		let parser_in = in_.copy();
		let units_count = Self::units_count_in(&mut in_);
		let mut debug_info_parser = DebugInfoParser::new(parser_in, regs_count, units_count);
		let param_types = in_.get_method_param_types(self.mth_id);
		debug_info_parser.init_mth_args(regs_count, param_types);
		Some(Box::new(debug_info_parser.process(debug_off)))
	}

	/// `getRegistersCount()` on the reader of the current call.
	fn registers_count_in(in_: &mut SectionReader) -> i32 {
		in_.pos(0).read_u_short()
	}

	/// `getUnitsCount()` on the reader of the current call.
	fn units_count_in(in_: &mut SectionReader) -> i32 {
		in_.pos(12).read_int()
	}

	/// Java `private int getTriesCount()`.
	fn get_tries_count(in_: &mut SectionReader) -> i32 {
		in_.pos(6).read_u_short()
	}

	/// Java `private int getTriesOffset()`.
	fn get_tries_offset(in_: &mut SectionReader) -> i32 {
		let tries_count = Self::get_tries_count(in_);
		if tries_count == 0 {
			return -1;
		}
		let insns_count = Self::units_count_in(in_);
		let padding = if insns_count.wrapping_rem(2) == 1 { 2 } else { 0 };
		(4 * 4i32).wrapping_add(insns_count.wrapping_mul(2)).wrapping_add(padding)
	}

	/// Java `public List<ITry> getTries()` (`@Override`).
	///
	/// Java returns `Collections.emptyList()` when there are no tries; the `ICodeReader` trait
	/// returns an owned `Vec`, so the empty case is an empty `Vec` (callers only read it).
	pub fn get_tries(&self) -> Vec<Shared<dyn ITry>> {
		let mut in_ = self.in_();
		let tries_offset = Self::get_tries_offset(&mut in_);
		if tries_offset == -1 {
			return Vec::new();
		}
		let tries_count = Self::get_tries_count(&mut in_);
		let ext_copy = in_.copy();
		let catch_handlers: HashMap<i32, Shared<dyn ICatch>> =
			Self::get_catch_handlers(&mut in_, tries_offset.wrapping_add(8i32.wrapping_mul(tries_count)), ext_copy);
		in_.pos(tries_offset);
		let mut tries_list: Vec<Shared<dyn ITry>> = Vec::with_capacity(tries_count as usize);
		for _i in 0..tries_count {
			let start_addr;
			let insns_count;
			let handler_off;
			{
				start_addr = in_.read_int();
				insns_count = in_.read_u_short();
				handler_off = in_.read_u_short();
			}
			let catch_handler: Option<&Shared<dyn ICatch>> = catch_handlers.get(&handler_off);
			let catch_handler = match catch_handler {
				Some(h) => h.clone(),
				None => exceptions::throw(dex_exception::new_string(JStr::from(format!(
					"Catch handler not found by byte offset: {}",
					handler_off
				)))),
			};
			let try_data = TryData::new(
				start_addr,
				start_addr.wrapping_add(insns_count).wrapping_sub(1),
				catch_handler,
			);
			tries_list.push(Shared::new(try_data).upcast(|a| a as _));
		}
		tries_list
	}

	/// Java `private Map<Integer, ICatch> getCatchHandlers(int offset, SectionReader ext)`.
	///
	/// The map is lookup-only (`getTries` calls `get`), so Java's iteration order never matters.
	fn get_catch_handlers(in_: &mut SectionReader, offset: i32, mut ext: SectionReader) -> HashMap<i32, Shared<dyn ICatch>> {
		let byte_offset_start;
		let size;
		{
			in_.pos(offset);
			byte_offset_start = in_.get_abs_pos();
			size = in_.read_uleb128();
		}
		if size < 0 {
			// JAVA: new HashMap<>(size) throws for a negative initial capacity
			jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Illegal initial capacity: {}", size);
		}
		let mut map: HashMap<i32, Shared<dyn ICatch>> = HashMap::with_capacity(size as usize);
		for _i in 0..size {
			let byte_index;
			let size_and_type;
			{
				byte_index = in_.get_abs_pos().wrapping_sub(byte_offset_start);
				size_and_type = in_.read_sleb128();
			}
			let handlers_len = size_and_type.wrapping_abs();
			if handlers_len < 0 {
				// JAVA: new int[handlersLen] with Math.abs(Integer.MIN_VALUE)
				jthrow!(NEGATIVE_ARRAY_SIZE_EXCEPTION, "{}", handlers_len);
			}
			let mut addr: Vec<i32> = vec![0; handlers_len as usize];
			let mut types: Vec<Option<JStr>> = vec![None; handlers_len as usize];
			for h in 0..handlers_len as usize {
				let type_idx = in_.read_uleb128();
				types[h] = ext.get_type(type_idx);
				addr[h] = in_.read_uleb128();
			}
			let catch_all_addr;
			if size_and_type <= 0 {
				catch_all_addr = in_.read_uleb128();
			} else {
				catch_all_addr = -1;
			}
			let catch_data = CatchData::new(addr.into_boxed_slice(), types.into_boxed_slice(), catch_all_addr);
			map.insert(byte_index, Shared::new(catch_data).upcast(|a| a as _));
		}
		map
	}

	/// Java `public int getCodeOffset()` (`@Override`).
	pub fn get_code_offset(&self) -> i32 {
		self.offset
	}

	/// Java `public void setMthId(int mthId)`.
	pub fn set_mth_id(&mut self, mth_id: i32) {
		self.mth_id = mth_id;
	}

	/// Java `public int getMthId()`.
	pub fn get_mth_id(&self) -> i32 {
		self.mth_id
	}
}

/// The `ICodeReader` overrides; each delegates to the inherent method above (inherent methods take
/// priority over trait methods of the same name).
impl ICodeReader for DexCodeReader {
	fn copy(&self) -> Box<dyn ICodeReader> {
		Box::new(DexCodeReader::copy(self))
	}

	fn visit_instructions(&mut self, insn_consumer: &mut dyn FnMut(&mut dyn InsnData)) {
		DexCodeReader::visit_instructions(self, insn_consumer)
	}

	fn get_registers_count(&mut self) -> i32 {
		DexCodeReader::get_registers_count(self)
	}

	fn get_args_start_reg(&mut self) -> i32 {
		DexCodeReader::get_args_start_reg(self)
	}

	fn get_units_count(&mut self) -> i32 {
		DexCodeReader::get_units_count(self)
	}

	fn get_debug_info(&mut self) -> Option<Box<dyn IDebugInfo>> {
		DexCodeReader::get_debug_info(self)
	}

	fn get_code_offset(&mut self) -> i32 {
		DexCodeReader::get_code_offset(self)
	}

	fn get_tries(&mut self) -> Vec<Shared<dyn ITry>> {
		DexCodeReader::get_tries(self)
	}
}
