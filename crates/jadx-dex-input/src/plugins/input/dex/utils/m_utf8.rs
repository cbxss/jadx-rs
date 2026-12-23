// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/utils/MUtf8.java

//! `public class MUtf8` (static utility, no instances): decoder for DEX "modified UTF-8" strings.

use jadx_java::java::lang::{array_len, aset};
use jadx_java::java::JStr;
use jadx_java::jthrow;

use crate::plugins::input::dex::dex_exception::DEX_EXCEPTION;
use crate::plugins::input::dex::sections::section_reader::SectionReader;

/// `public static String decode(SectionReader in)`.
///
/// No checked exceptions: `DexException` (unchecked) unwinds via `jthrow!`.
/// `in` is a Rust keyword, so the parameter is `in_`.
pub fn decode(in_: &mut SectionReader) -> JStr {
	let len = in_.read_uleb128();
	// Java `new char[len]`: a negative length throws NegativeArraySizeException (message: the length).
	// PORTING.md §32 D5: the `char[]` is a temporary (on the stack up to 256 chars) and the string
	// is built from its first `k` chars by `new String(out, 0, k)`, which stores it compact
	// (LATIN1 when every char is <= 0xFF), as Java does.
	let n = array_len(len);
	let mut stack = [0u16; 256];
	let mut heap: Vec<u16>;
	let out: &mut [u16] = if n <= stack.len() {
		&mut stack[..n]
	} else {
		// every char takes at least one byte
		heap = vec![0u16; in_.capacity_for(len, 1)];
		&mut heap
	};
	let mut k: i32 = 0;
	loop {
		let a: i32 = in_.read_u_byte() & 0xff;
		if a == 0 {
			return JStr::from_utf16(&out[..k as usize]);
		}
		// JAVA: `out[k] = a` (MUtf8.java:17) and the stores at :25 and :33 index the `char[len]`:
		// a string longer than its declared utf16 size throws ArrayIndexOutOfBoundsException.
		aset(out, k, a as u16);
		if a < 0x80 {
			k += 1;
		} else if (a & 0xE0) == 0xC0 {
			let b = in_.read_u_byte();
			if (b & 0xC0) != 0x80 {
				jthrow!(DEX_EXCEPTION, "Bad second byte");
			}
			aset(out, k, (((a & 0x1F) << 6) | (b & 0x3F)) as u16);
			k += 1;
		} else if (a & 0xF0) == 0xE0 {
			let b = in_.read_u_byte();
			let c = in_.read_u_byte();
			if ((b & 0xC0) != 0x80) || ((c & 0xC0) != 0x80) {
				jthrow!(DEX_EXCEPTION, "Bad second or third byte");
			}
			aset(out, k, (((a & 0x0F) << 12) | ((b & 0x3F) << 6) | (c & 0x3F)) as u16);
			k += 1;
		} else {
			jthrow!(DEX_EXCEPTION, "Bad byte");
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::plugins::input::dex::dex_reader::DexReader;
	use jadx_java::java::exceptions::{java_try, NEGATIVE_ARRAY_SIZE_EXCEPTION};

	/// A dex header (endian tag, and an empty map list after the data) followed by `data` at 0x70.
	fn reader(data: &[u8]) -> SectionReader {
		let mut bytes = vec![0u8; 0x70];
		bytes[..8].copy_from_slice(b"dex\n035\0");
		bytes[0x28..0x2C].copy_from_slice(&0x12345678i32.to_le_bytes());
		let map_list_off = (0x70 + data.len() as i32 + 3) & !3;
		bytes[0x34..0x38].copy_from_slice(&map_list_off.to_le_bytes());
		bytes.extend_from_slice(data);
		bytes.resize(map_list_off as usize + 4, 0);
		let dex = DexReader::new(0, JStr::from("t.dex"), bytes, 0);
		let mut r = SectionReader::new_dex_reader_int(&dex, 0);
		r.abs_pos(0x70);
		r
	}

	/// A declared utf16 length of -5 (uleb128 `FB FF FF FF 0F`): Java's `new char[len]` throws
	/// `java.lang.NegativeArraySizeException: -5` (JDK 25).
	#[test]
	fn negative_length_is_nase_with_length() {
		let e = java_try(|| {
			decode(&mut reader(&[0xFB, 0xFF, 0xFF, 0xFF, 0x0F, 0]));
			Ok(())
		})
		.unwrap_err();
		assert!(e.is_instance_of(&NEGATIVE_ARRAY_SIZE_EXCEPTION));
		assert_eq!(e.get_message().unwrap().to_string(), "-5");
		let mut ok = reader(&[2, b'h', b'i', 0]);
		assert_eq!(decode(&mut ok).to_string(), "hi");
	}
}
