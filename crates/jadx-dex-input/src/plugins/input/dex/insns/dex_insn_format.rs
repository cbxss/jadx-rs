// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/insns/DexInsnFormat.java

//! `public abstract class DexInsnFormat` with one anonymous subclass per format constant.
//!
//! Per PORTING.md (subclass mechanics, resolved questions 2 and 5) the abstract class is one value
//! struct with `kind: DexInsnFormatKind`; every anonymous subclass is a variant named after the
//! constant that creates it. The anonymous subclasses live in this file, so their `decode` / `skip`
//! override bodies sit in the base methods' `match` arms (an override body still exists in exactly
//! one place). The type is `Copy` and the constants are `const`: Java never compares formats with
//! `==`, and the aliased constants (`FORMAT_22CS = FORMAT_22C`, ...) share the same kind.

use jadx_input_api::api::plugins::input::insns::custom::i_array_payload::ArrayPayload;
use jadx_input_api::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;
use jadx_input_api::api::plugins::input::insns::custom::impl_::switch_payload::SwitchPayload;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_java::java::exceptions;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::input::dex::dex_exception;
use crate::plugins::input::dex::insns::dex_insn_data::DexInsnData;
use crate::plugins::input::dex::insns::dex_opcodes;
use crate::plugins::input::dex::insns::payloads::dex_array_payload::DexArrayPayload;
use crate::plugins::input::dex::sections::section_reader::SectionReader;

/// The anonymous subclasses of `DexInsnFormat`, one per constant that instantiates one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DexInsnFormatKind {
	Format10X,
	Format12X,
	Format11N,
	Format11X,
	Format10T,
	Format20T,
	Format20BC,
	Format22X,
	Format21T,
	Format21S,
	Format21H,
	Format21C,
	Format23X,
	Format22B,
	Format22T,
	Format22S,
	Format22C,
	Format30T,
	Format32X,
	Format31I,
	Format31T,
	Format31C,
	Format35C,
	Format3RC,
	Format45CC,
	Format4RCC,
	Format51I,
	FormatPackedSwitchPayload,
	FormatSparseSwitchPayload,
	FormatFillArrayDataPayload,
}

/// Java `public abstract class DexInsnFormat`.
#[derive(Clone, Copy, Debug)]
pub struct DexInsnFormat {
	pub(crate) kind: DexInsnFormatKind,
	length: i32,
	regs_count: i32,
}

pub const FORMAT_10X: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format10X, 1, 0);

pub const FORMAT_12X: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format12X, 1, 2);

pub const FORMAT_11N: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format11N, 1, 1);

pub const FORMAT_11X: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format11X, 1, 1);

pub const FORMAT_10T: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format10T, 1, 0);

pub const FORMAT_20T: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format20T, 2, 0);

pub const FORMAT_20BC: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format20BC, 2, 0);

pub const FORMAT_22X: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format22X, 2, 2);

pub const FORMAT_21T: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format21T, 2, 1);

pub const FORMAT_21S: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format21S, 2, 1);

pub const FORMAT_21H: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format21H, 2, 1);

pub const FORMAT_21C: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format21C, 2, 1);

pub const FORMAT_23X: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format23X, 2, 3);

pub const FORMAT_22B: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format22B, 2, 2);

pub const FORMAT_22T: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format22T, 2, 2);

pub const FORMAT_22S: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format22S, 2, 2);

pub const FORMAT_22C: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format22C, 2, 2);

pub const FORMAT_22CS: DexInsnFormat = FORMAT_22C;

pub const FORMAT_30T: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format30T, 3, 0);

pub const FORMAT_32X: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format32X, 3, 2);

pub const FORMAT_31I: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format31I, 3, 1);

pub const FORMAT_31T: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format31T, 3, 1);

pub const FORMAT_31C: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format31C, 3, 1);

pub const FORMAT_35C: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format35C, 3, -1);

pub const FORMAT_35MS: DexInsnFormat = FORMAT_35C;
pub const FORMAT_35MI: DexInsnFormat = FORMAT_35C;

pub const FORMAT_3RC: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format3RC, 3, -1);

pub const FORMAT_3RMS: DexInsnFormat = FORMAT_3RC;
pub const FORMAT_3RMI: DexInsnFormat = FORMAT_3RC;

pub const FORMAT_45CC: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format45CC, 4, -1);

pub const FORMAT_4RCC: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format4RCC, 4, -1);

pub const FORMAT_51I: DexInsnFormat = DexInsnFormat::new_kind(DexInsnFormatKind::Format51I, 5, 1);

pub const FORMAT_PACKED_SWITCH_PAYLOAD: DexInsnFormat =
	DexInsnFormat::new_kind(DexInsnFormatKind::FormatPackedSwitchPayload, -1, -1);

pub const FORMAT_SPARSE_SWITCH_PAYLOAD: DexInsnFormat =
	DexInsnFormat::new_kind(DexInsnFormatKind::FormatSparseSwitchPayload, -1, -1);

pub const FORMAT_FILL_ARRAY_DATA_PAYLOAD: DexInsnFormat =
	DexInsnFormat::new_kind(DexInsnFormatKind::FormatFillArrayDataPayload, -1, -1);

/// Java `new int[size]` (and friends): a negative size throws `NegativeArraySizeException`
/// (message: the size).
fn new_array_len(size: i32) -> usize {
	if size < 0 {
		jadx_java::jthrow!(exceptions::NEGATIVE_ARRAY_SIZE_EXCEPTION, "{}", size);
	}
	size as usize
}

impl DexInsnFormat {
	/// Java `protected DexInsnFormat(int length, int regsCount)` (the `super(..)` of every
	/// anonymous subclass).
	pub(crate) const fn new_kind(kind: DexInsnFormatKind, length: i32, regs_count: i32) -> DexInsnFormat {
		DexInsnFormat { kind, length, regs_count }
	}

	/// Java `protected void readRegsList(DexInsnData insn, int opcodeUnit, SectionReader in)`.
	fn read_regs_list(&self, insn: &mut DexInsnData, opcode_unit: i32, in_: &mut SectionReader) {
		let regs_count1 = nibble3(opcode_unit);
		let index = in_.read_u_short();
		let rs = in_.read_u_short();

		let regs = insn.get_args_reg_mut();
		regs[0] = nibble0(rs);
		regs[1] = nibble1(rs);
		regs[2] = nibble2(rs);
		regs[3] = nibble3(rs);
		regs[4] = nibble2(opcode_unit);

		insn.set_regs_count(regs_count1);
		insn.set_index(index);
	}

	/// Java `protected void readRegsRange(DexInsnData insn, int opcodeUnit, SectionReader in)`.
	fn read_regs_range(&self, insn: &mut DexInsnData, opcode_unit: i32, in_: &mut SectionReader) {
		let regs_count = byte1(opcode_unit);
		let index = in_.read_u_short();
		let start_reg = in_.read_u_short();

		// Java keeps a local `regs` that is either the current array or a new one that is
		// immediately stored into `insn`; writing through `get_args_reg_mut` afterwards is the
		// same array in both cases.
		if (insn.get_args_reg().len() as i32) < regs_count {
			let regs = vec![0i32; new_array_len(regs_count)].into_boxed_slice();
			insn.set_args_reg(regs);
		}
		let regs = insn.get_args_reg_mut();
		let mut reg_num = start_reg;
		let mut i = 0;
		while i < regs_count {
			regs[i as usize] = reg_num;
			reg_num = reg_num.wrapping_add(1);
			i += 1;
		}
		insn.set_regs_count(regs_count);
		insn.set_index(index);
	}

	/// Java `public abstract void decode(DexInsnData insn, int opcodeUnit, SectionReader in)`;
	/// each arm is the override body of the anonymous subclass behind that constant.
	// GAP (phase 4): Java callers pass `insn.getCodeData().in` as `in`, a reader owned by `insn`, so
	// `&mut insn` and `&mut in_` alias at the call site (DexCodeReader.java:97). Resolve by moving the
	// reader out of `insn` around the call, or by borrowing it inside each arm; keep Java read order.
	pub fn decode(&self, insn: &mut DexInsnData, opcode_unit: i32, in_: &mut SectionReader) {
		match self.kind {
			DexInsnFormatKind::Format10X => {
				// no op
			}
			DexInsnFormatKind::Format12X => {
				let regs = insn.get_args_reg_mut();
				regs[0] = nibble2(opcode_unit);
				regs[1] = nibble3(opcode_unit);
			}
			DexInsnFormatKind::Format11N => {
				let regs = insn.get_args_reg_mut();
				regs[0] = nibble2(opcode_unit);
				insn.set_literal(signed_nibble3(opcode_unit) as i64);
			}
			DexInsnFormatKind::Format11X => {
				let regs = insn.get_args_reg_mut();
				regs[0] = byte1(opcode_unit);
			}
			DexInsnFormatKind::Format10T => {
				let target = insn.get_offset().wrapping_add(signed_byte1(opcode_unit));
				insn.set_target(target);
			}
			DexInsnFormatKind::Format20T => {
				let target = insn.get_offset().wrapping_add(in_.read_short());
				insn.set_target(target);
			}
			DexInsnFormatKind::Format20BC => {
				insn.set_literal(byte1(opcode_unit) as i64);
				insn.set_index(in_.read_u_short());
			}
			DexInsnFormatKind::Format22X => {
				let regs = insn.get_args_reg_mut();
				regs[0] = byte1(opcode_unit);
				regs[1] = in_.read_u_short();
			}
			DexInsnFormatKind::Format21T => {
				let regs = insn.get_args_reg_mut();
				regs[0] = byte1(opcode_unit);
				let target = insn.get_offset().wrapping_add(in_.read_short());
				insn.set_target(target);
			}
			DexInsnFormatKind::Format21S => {
				let regs = insn.get_args_reg_mut();
				regs[0] = byte1(opcode_unit);
				insn.set_literal(in_.read_short() as i64);
			}
			DexInsnFormatKind::Format21H => {
				let regs = insn.get_args_reg_mut();
				regs[0] = byte1(opcode_unit);

				let mut literal: i64 = in_.read_short() as i64;
				literal = literal.wrapping_shl(if byte0(opcode_unit) == dex_opcodes::CONST_HIGH16 { 16 } else { 48 });
				insn.set_literal(literal);
			}
			DexInsnFormatKind::Format21C => {
				let regs = insn.get_args_reg_mut();
				regs[0] = byte1(opcode_unit);
				insn.set_index(in_.read_u_short());
			}
			DexInsnFormatKind::Format23X => {
				let regs = insn.get_args_reg_mut();
				regs[0] = byte1(opcode_unit);
				let next = in_.read_u_short();
				regs[1] = byte0(next);
				regs[2] = byte1(next);
			}
			DexInsnFormatKind::Format22B => {
				let regs = insn.get_args_reg_mut();
				regs[0] = byte1(opcode_unit);
				let next = in_.read_u_short();
				regs[1] = byte0(next);
				insn.set_literal(signed_byte1(next) as i64);
			}
			DexInsnFormatKind::Format22T => {
				let regs = insn.get_args_reg_mut();
				regs[0] = nibble2(opcode_unit);
				regs[1] = nibble3(opcode_unit);
				let target = insn.get_offset().wrapping_add(in_.read_short());
				insn.set_target(target);
			}
			DexInsnFormatKind::Format22S => {
				let regs = insn.get_args_reg_mut();
				regs[0] = nibble2(opcode_unit);
				regs[1] = nibble3(opcode_unit);
				insn.set_literal(in_.read_short() as i64);
			}
			DexInsnFormatKind::Format22C => {
				let regs = insn.get_args_reg_mut();
				regs[0] = nibble2(opcode_unit);
				regs[1] = nibble3(opcode_unit);
				insn.set_index(in_.read_u_short());
				insn.set_literal(0i64);
			}
			DexInsnFormatKind::Format30T => {
				let target = insn.get_offset().wrapping_add(in_.read_int());
				insn.set_target(target);
			}
			DexInsnFormatKind::Format32X => {
				let regs = insn.get_args_reg_mut();
				regs[0] = in_.read_u_short();
				regs[1] = in_.read_u_short();
			}
			DexInsnFormatKind::Format31I => {
				let regs = insn.get_args_reg_mut();
				regs[0] = byte1(opcode_unit);
				insn.set_literal(in_.read_int() as i64);
			}
			DexInsnFormatKind::Format31T => {
				let regs = insn.get_args_reg_mut();
				regs[0] = byte1(opcode_unit);
				let target = insn.get_offset().wrapping_add(in_.read_int());
				insn.set_target(target);
			}
			DexInsnFormatKind::Format31C => {
				let regs = insn.get_args_reg_mut();
				regs[0] = byte1(opcode_unit);
				insn.set_index(in_.read_int());
			}
			DexInsnFormatKind::Format35C => {
				self.read_regs_list(insn, opcode_unit, in_);
			}
			DexInsnFormatKind::Format3RC => {
				self.read_regs_range(insn, opcode_unit, in_);
			}
			DexInsnFormatKind::Format45CC => {
				self.read_regs_list(insn, opcode_unit, in_);
				insn.set_target(in_.read_u_short());
			}
			DexInsnFormatKind::Format4RCC => {
				self.read_regs_range(insn, opcode_unit, in_);
				insn.set_target(in_.read_u_short());
			}
			DexInsnFormatKind::Format51I => {
				let regs = insn.get_args_reg_mut();
				regs[0] = byte1(opcode_unit);
				insn.set_literal(in_.read_long());
			}
			DexInsnFormatKind::FormatPackedSwitchPayload => {
				let size = in_.read_u_short();
				let first_key = in_.read_int();
				let mut keys = vec![0i32; new_array_len(size)];
				let mut targets = vec![0i32; new_array_len(size)];
				let mut i = 0;
				while i < size {
					targets[i as usize] = in_.read_int();
					keys[i as usize] = first_key.wrapping_add(i);
					i += 1;
				}
				let payload: Shared<dyn ICustomPayload> =
					Shared::new(SwitchPayload::new(size, keys.into_boxed_slice(), targets.into_boxed_slice()))
						.upcast(|a| a as _);
				insn.set_payload(Some(payload));
				insn.set_length(size.wrapping_mul(2).wrapping_add(4));
			}
			DexInsnFormatKind::FormatSparseSwitchPayload => {
				let size = in_.read_u_short();
				let mut keys = vec![0i32; new_array_len(size)];
				let mut i = 0;
				while i < size {
					keys[i as usize] = in_.read_int();
					i += 1;
				}
				let mut targets = vec![0i32; new_array_len(size)];
				let mut i = 0;
				while i < size {
					targets[i as usize] = in_.read_int();
					i += 1;
				}
				let payload: Shared<dyn ICustomPayload> =
					Shared::new(SwitchPayload::new(size, keys.into_boxed_slice(), targets.into_boxed_slice()))
						.upcast(|a| a as _);
				insn.set_payload(Some(payload));
				insn.set_length(size.wrapping_mul(4).wrapping_add(2));
			}
			DexInsnFormatKind::FormatFillArrayDataPayload => {
				let elem_size = in_.read_u_short();
				let size = in_.read_int();
				let data: ArrayPayload;
				match elem_size {
					1 => {
						data = ArrayPayload::I8(in_.read_byte_array(size).into_boxed_slice());
						if size.wrapping_rem(2) != 0 {
							in_.read_u_byte();
						}
					}
					2 => {
						new_array_len(size);
						let mut array: Vec<i16> = Vec::with_capacity(in_.capacity_for(size, 2));
						let mut i = 0;
						while i < size {
							array.push(in_.read_short() as i16);
							i += 1;
						}
						data = ArrayPayload::I16(array.into_boxed_slice());
					}
					4 => {
						new_array_len(size);
						let mut array: Vec<i32> = Vec::with_capacity(in_.capacity_for(size, 4));
						let mut i = 0;
						while i < size {
							array.push(in_.read_int());
							i += 1;
						}
						data = ArrayPayload::I32(array.into_boxed_slice());
					}
					8 => {
						new_array_len(size);
						let mut array: Vec<i64> = Vec::with_capacity(in_.capacity_for(size, 8));
						let mut i = 0;
						while i < size {
							array.push(in_.read_long());
							i += 1;
						}
						data = ArrayPayload::I64(array.into_boxed_slice());
					}
					0 => {
						data = ArrayPayload::I8(Vec::<i8>::new().into_boxed_slice());
					}
					_ => exceptions::throw(dex_exception::new_string(JStr::from(format!(
						"Unexpected element size in FILL_ARRAY_DATA_PAYLOAD: {}",
						elem_size
					)))),
				}
				insn.set_length(size.wrapping_mul(elem_size).wrapping_add(1).wrapping_div(2).wrapping_add(4));
				let payload: Shared<dyn ICustomPayload> =
					Shared::new(DexArrayPayload::new(size, elem_size, Shared::new(data))).upcast(|a| a as _);
				insn.set_payload(Some(payload));
			}
		}
	}

	/// Java `public void skip(DexInsnData insn, SectionReader in)`; the payload formats override
	/// it (their arms below), every other format runs the base body.
	pub fn skip(&self, insn: &mut DexInsnData, in_: &mut SectionReader) {
		match self.kind {
			DexInsnFormatKind::FormatPackedSwitchPayload => {
				let size = in_.read_u_short();
				in_.skip(4i32.wrapping_add(size.wrapping_mul(4)));
				insn.set_length(size.wrapping_mul(2).wrapping_add(4));
			}
			DexInsnFormatKind::FormatSparseSwitchPayload => {
				let size = in_.read_u_short();
				in_.skip(size.wrapping_mul(8));
				insn.set_length(size.wrapping_mul(4).wrapping_add(2));
			}
			DexInsnFormatKind::FormatFillArrayDataPayload => {
				let elem_size = in_.read_u_short();
				let size = in_.read_int();
				if elem_size == 1 {
					in_.skip(size.wrapping_add(size.wrapping_rem(2)));
				} else {
					in_.skip(size.wrapping_mul(elem_size));
				}
				insn.set_length(size.wrapping_mul(elem_size).wrapping_add(1).wrapping_div(2).wrapping_add(4));
			}
			_ => {
				let len = self.length;
				if len == 1 {
					return;
				}
				in_.skip(len.wrapping_sub(1).wrapping_mul(2));
			}
		}
	}

	/// Java `public int getLength()`.
	pub fn get_length(&self) -> i32 {
		self.length
	}

	/// Java `public int getRegsCount()`.
	pub fn get_regs_count(&self) -> i32 {
		self.regs_count
	}
}

/// Java `private static int byte0(int value)`.
fn byte0(value: i32) -> i32 {
	value & 0xFF
}

/// Java `private static int byte1(int value)`.
fn byte1(value: i32) -> i32 {
	(value >> 8) & 0xFF
}

/// Java `private static int signedByte1(int value)`: `(byte) (value >> 8)`.
fn signed_byte1(value: i32) -> i32 {
	(value >> 8) as i8 as i32
}

/// Java `private static int nibble0(int value)`.
fn nibble0(value: i32) -> i32 {
	value & 0xF
}

/// Java `private static int nibble1(int value)`.
fn nibble1(value: i32) -> i32 {
	(value >> 4) & 0xF
}

/// Java `private static int nibble2(int value)`.
fn nibble2(value: i32) -> i32 {
	(value >> 8) & 0xF
}

/// Java `private static int nibble3(int value)`.
fn nibble3(value: i32) -> i32 {
	(value >> 12) & 0xF
}

/// Java `private static int signedNibble3(int value)`.
fn signed_nibble3(value: i32) -> i32 {
	(((value >> 12) & 0xF).wrapping_shl(28)) >> 28
}
