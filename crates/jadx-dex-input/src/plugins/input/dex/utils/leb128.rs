// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/utils/Leb128.java

//! `public final class Leb128` (static utility, no instances): a module of free functions.

use jadx_java::java::exceptions::throw;
use jadx_java::java::JStr;

use crate::plugins::input::dex::dex_exception::new_string;
use crate::plugins::input::dex::sections::section_reader::SectionReader;

/// Java `public static int readSignedLeb128(SectionReader in)`.
/// Throws the unchecked `DexException` (unwinds).
pub fn read_signed_leb128(in_: &mut SectionReader) -> i32 {
	let mut result: i32 = 0;
	let mut cur: i32;
	let mut count: i32 = 0;
	let mut sign_bits: i32 = -1;
	loop {
		cur = in_.read_u_byte();
		result |= (cur & 0x7f).wrapping_shl(count.wrapping_mul(7) as u32);
		sign_bits = sign_bits.wrapping_shl(7);
		count = count.wrapping_add(1);
		if !(((cur & 0x80) == 0x80) && count < 5) {
			break;
		}
	}

	if (cur & 0x80) == 0x80 {
		throw(new_string(JStr::from("Invalid LEB128 sequence")));
	}
	// Sign extend if appropriate
	if ((sign_bits >> 1) & result) != 0 {
		result |= sign_bits;
	}
	result
}

/// Java `public static int readUnsignedLeb128(SectionReader in)`.
/// Throws the unchecked `DexException` (unwinds).
pub fn read_unsigned_leb128(in_: &mut SectionReader) -> i32 {
	let mut result: i32 = 0;
	let mut cur: i32;
	let mut count: i32 = 0;
	loop {
		cur = in_.read_u_byte();
		result |= (cur & 0x7f).wrapping_shl(count.wrapping_mul(7) as u32);
		count = count.wrapping_add(1);
		if !(((cur & 0x80) == 0x80) && count < 5) {
			break;
		}
	}

	if (cur & 0x80) == 0x80 {
		throw(new_string(JStr::from("Invalid LEB128 sequence")));
	}
	result
}
