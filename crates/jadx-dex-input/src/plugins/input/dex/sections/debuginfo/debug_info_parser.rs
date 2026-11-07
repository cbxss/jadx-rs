// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/debuginfo/DebugInfoParser.java

//! `public class DebugInfoParser` (TYPES.tsv scope `value`, equality `identity`).

use jadx_input_api::api::plugins::input::data::i_local_var::ILocalVar;
use jadx_input_api::api::plugins::input::data::impl_::debug_info::DebugInfo;
use jadx_java::java::lang::{aget, aget_mut, aset};
use jadx_java::java::util::HashMap;
use jadx_java::java::{JList, JStr};

use crate::plugins::input::dex::sections::debuginfo::dex_local_var::DexLocalVar;
use crate::plugins::input::dex::sections::dex_consts;
use crate::plugins::input::dex::sections::section_reader::SectionReader;

const DBG_END_SEQUENCE: i32 = 0x00;
const DBG_ADVANCE_PC: i32 = 0x01;
const DBG_ADVANCE_LINE: i32 = 0x02;
const DBG_START_LOCAL: i32 = 0x03;
const DBG_START_LOCAL_EXTENDED: i32 = 0x04;
const DBG_END_LOCAL: i32 = 0x05;
const DBG_RESTART_LOCAL: i32 = 0x06;
const DBG_SET_PROLOGUE_END: i32 = 0x07;
const DBG_SET_EPILOGUE_BEGIN: i32 = 0x08;
const DBG_SET_FILE: i32 = 0x09;

/// the smallest special opcode
const DBG_FIRST_SPECIAL: i32 = 0x0a;
/// the smallest line number increment
const DBG_LINE_BASE: i32 = -4;
/// the number of line increments represented
const DBG_LINE_RANGE: i32 = 15;

/// Fields per OWNERSHIP.tsv.
///
/// Java aliases each ended `DexLocalVar` between `locals[]` and `resultList`. Once a var is added
/// to `resultList` (in `endVar`, only when `end()` returned `true`) Java never mutates it again:
/// `end()` on an ended var returns `false` without writing, and `start()` / `markAsParameter()`
/// are only called on a fresh var before it can be ended. So `resultList` holds a snapshot taken
/// at `endVar` time, which is observably identical; `locals` keeps owning the live var.
pub struct DebugInfoParser {
	in_: SectionReader,
	ext: SectionReader,

	/// Java `DexLocalVar[]` (elements null until set).
	locals: Box<[Option<DexLocalVar>]>,
	code_size: i32,

	result_list: Option<Vec<Box<dyn ILocalVar>>>,
	lines_map: Option<HashMap<i32, i32>>,
	source_file: Option<JStr>,

	arg_types: Option<JList<JStr>>,
	arg_regs: Option<Box<[i32]>>,
}

impl DebugInfoParser {
	/// Java `public DebugInfoParser(SectionReader in, int regsCount, int codeSize)`.
	pub fn new(in_: SectionReader, regs_count: i32, code_size: i32) -> DebugInfoParser {
		let ext = in_.copy();
		// Java `new DexLocalVar[regsCount]` (NegativeArraySizeException for a negative count).
		let regs_len = usize::try_from(regs_count).expect("NegativeArraySizeException");
		let locals: Box<[Option<DexLocalVar>]> = (0..regs_len).map(|_| None).collect();
		DebugInfoParser {
			in_,
			ext,
			locals,
			code_size,
			result_list: None,
			lines_map: None,
			source_file: None,
			arg_types: None,
			arg_regs: None,
		}
	}

	/// Java `public void initMthArgs(int regsCount, List<String> argTypes)`.
	pub fn init_mth_args(&mut self, regs_count: i32, arg_types: JList<JStr>) {
		if arg_types.is_empty() {
			self.arg_types = Some(JList::empty_list());
			return;
		}

		let args_count = arg_types.len();
		let mut arg_regs_arr: Box<[i32]> = vec![0; args_count].into_boxed_slice();
		let mut reg_num = regs_count;
		for i in (0..args_count).rev() {
			reg_num = reg_num.wrapping_sub(get_type_len(&arg_types[i]));
			arg_regs_arr[i] = reg_num;
		}
		self.arg_regs = Some(arg_regs_arr);
		self.arg_types = Some(arg_types);
	}

	/// Java `public DebugInfo process(int debugOff)`.
	pub fn process(&mut self, debug_off: i32) -> DebugInfo {
		self.in_.abs_pos(debug_off);

		let mut vars_info_found = false;
		self.result_list = Some(Vec::new());
		self.lines_map = Some(HashMap::new());

		let mut addr: i32 = 0;
		let mut line: i32 = self.in_.read_uleb128();
		let params_count = self.in_.read_uleb128();
		let args_count = self.arg_types.as_ref().expect("NPE: argTypes").len() as i32;

		for i in 0..params_count {
			let name_id = self.in_.read_uleb128p1();
			let name = self.ext.get_string(name_id);
			if let Some(name) = name {
				if i < args_count {
					let reg = *aget(self.arg_regs.as_ref().expect("NPE: argRegs"), i);
					let type_ = self.arg_types.as_ref().expect("NPE: argTypes")[i as usize].clone();
					let param_var = DexLocalVar::new_int_string_string(reg, Some(name), Some(type_));
					self.start_var(param_var, addr);
					// Java calls `paramVar.markAsParameter()` on the same object now held in
					// `locals[regNum]` (set by `startVar`).
					aget_mut(&mut self.locals, reg).as_mut().expect("NPE: paramVar").mark_as_parameter();
					vars_info_found = true;
				}
			}
		}
		loop {
			let c = self.in_.read_u_byte();
			if c == DBG_END_SEQUENCE {
				break;
			}
			match c {
				DBG_ADVANCE_PC => {
					let addr_inc = self.in_.read_uleb128();
					addr = self.addr_change(addr, addr_inc);
				}
				DBG_ADVANCE_LINE => {
					line = line.wrapping_add(self.in_.read_sleb128());
				}
				DBG_START_LOCAL => {
					let reg_num = self.in_.read_uleb128();
					let name_id = self.in_.read_uleb128().wrapping_sub(1);
					let type_ = self.in_.read_uleb128().wrapping_sub(1);
					let var = DexLocalVar::new_section_reader_int_int_int_int(
						&mut self.ext,
						reg_num,
						name_id,
						type_,
						dex_consts::NO_INDEX,
					);
					self.start_var(var, addr);
					vars_info_found = true;
				}
				DBG_START_LOCAL_EXTENDED => {
					let reg_num = self.in_.read_uleb128();
					let name_id = self.in_.read_uleb128p1();
					let type_ = self.in_.read_uleb128p1();
					let sign = self.in_.read_uleb128p1();
					let var = DexLocalVar::new_section_reader_int_int_int_int(&mut self.ext, reg_num, name_id, type_, sign);
					self.start_var(var, addr);
					vars_info_found = true;
				}
				DBG_RESTART_LOCAL => {
					let reg_num = self.in_.read_uleb128();
					self.restart_var(reg_num, addr);
					vars_info_found = true;
				}
				DBG_END_LOCAL => {
					let reg_num = self.in_.read_uleb128();
					if aget(&self.locals, reg_num).is_some() {
						self.end_var(reg_num, addr);
					}
					vars_info_found = true;
				}
				DBG_SET_PROLOGUE_END | DBG_SET_EPILOGUE_BEGIN => {
					// do nothing
				}
				DBG_SET_FILE => {
					let idx = self.in_.read_uleb128().wrapping_sub(1);
					self.source_file = self.ext.get_string(idx);
				}
				_ => {
					let adjusted_op_code = c.wrapping_sub(DBG_FIRST_SPECIAL);
					let addr_inc = adjusted_op_code.wrapping_div(DBG_LINE_RANGE);
					addr = self.addr_change(addr, addr_inc);
					line = line.wrapping_add(DBG_LINE_BASE.wrapping_add(adjusted_op_code.wrapping_rem(DBG_LINE_RANGE)));
					self.set_line(addr, line);
				}
			}
		}
		if vars_info_found {
			for i in 0..self.locals.len() {
				let not_ended = match &self.locals[i] {
					Some(var) => !var.is_end(),
					None => false,
				};
				if not_ended {
					self.end_var(i as i32, self.code_size.wrapping_sub(1));
				}
			}
		}
		// Java passes the field objects by reference and keeps them; nothing reads them again
		// before the next `process` call reassigns both, so they are moved out here.
		DebugInfo::new(
			self.lines_map.take().expect("NPE: linesMap"),
			self.result_list.take().expect("NPE: resultList"),
		)
	}

	/// Java `private int addrChange(int addr, int addrInc)`.
	fn addr_change(&self, addr: i32, addr_inc: i32) -> i32 {
		std::cmp::min(addr.wrapping_add(addr_inc), self.code_size.wrapping_sub(1))
	}

	/// Java `private void setLine(int offset, int line)`.
	fn set_line(&mut self, offset: i32, line: i32) {
		self.lines_map.as_mut().expect("NPE: linesMap").insert(offset, line);
	}

	/// Java `private void restartVar(int regNum, int addr)`.
	fn restart_var(&mut self, reg_num: i32, addr: i32) {
		if aget(&self.locals, reg_num).is_some() {
			self.end_var(reg_num, addr);
			let prev = aget(&self.locals, reg_num).as_ref().expect("NPE: prev");
			let new_var = DexLocalVar::new_int_string_string_string(
				reg_num,
				prev.get_name().cloned(),
				prev.get_type().cloned(),
				prev.get_signature().cloned(),
			);
			self.start_var(new_var, addr);
		}
	}

	/// Java `private void startVar(DexLocalVar newVar, int addr)`.
	fn start_var(&mut self, mut new_var: DexLocalVar, addr: i32) {
		let reg_num = new_var.get_reg_num();
		if aget(&self.locals, reg_num).is_some() {
			self.end_var(reg_num, addr);
		}
		new_var.start(addr);
		aset(&mut self.locals, reg_num, Some(new_var));
	}

	/// Java `private void endVar(DexLocalVar var, int addr)`.
	///
	/// Every Java call site passes `locals[regNum]` (non-null), so the var is addressed by its
	/// register slot here.
	fn end_var(&mut self, reg_num: i32, addr: i32) {
		let var = aget_mut(&mut self.locals, reg_num).as_mut().expect("NPE: var");
		if var.end(addr) {
			// JAVA: Java adds the same object held in `locals[regNum]`; a snapshot is pushed instead
			// of a `Shared<DexLocalVar>` handle (see the struct comment for why no later mutation can
			// be observed). Deliberate deviation from the aliasing rule, flagged for sign-off.
			let snapshot = snapshot_ended_var(var);
			self.result_list.as_mut().expect("NPE: resultList").push(Box::new(snapshot));
		}
	}
}

/// Java `public static int getTypeLen(String type)`.
pub fn get_type_len(type_: &JStr) -> i32 {
	match type_.char_at(0) {
		c if c == 'J' as u16 || c == 'D' as u16 => 2,
		_ => 1,
	}
}

/// Not a Java member: a field-for-field copy of an ended var (see the struct comment on why the
/// copy is indistinguishable from Java's alias). Rebuilt via the public API: `start(startOffset)`
/// restores `startOffset` (incl. the `-1` parameter marker), `end(endOffset)` sets `isEnd`.
fn snapshot_ended_var(var: &DexLocalVar) -> DexLocalVar {
	let mut copy = DexLocalVar::new_int_string_string_string(
		var.get_reg_num(),
		var.get_name().cloned(),
		var.get_type().cloned(),
		var.get_signature().cloned(),
	);
	copy.start(var.get_start_offset());
	copy.end(var.get_end_offset());
	copy
}
