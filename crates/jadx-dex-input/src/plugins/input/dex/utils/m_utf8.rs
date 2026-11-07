// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/utils/MUtf8.java

//! `public class MUtf8` (static utility, no instances): decoder for DEX "modified UTF-8" strings.

use std::sync::Arc;

use jadx_java::java::lang::aset;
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
	// Java `new char[len]`: a negative length throws NegativeArraySizeException.
	// The `char[]` is the string's own shared buffer (one allocation, 24g C7); only a string that
	// ends early (`k < len`, malformed input) is copied out, as `new String(out, 0, k)` does.
	let mut buf: Arc<[u16]> =
		std::iter::repeat_n(0u16, usize::try_from(len).expect("NegativeArraySizeException")).collect();
	let out: &mut [u16] = Arc::get_mut(&mut buf).expect("fresh buffer is unique");
	let mut k: i32 = 0;
	loop {
		let a: i32 = in_.read_u_byte() & 0xff;
		if a == 0 {
			if k as usize == out.len() {
				return JStr::from_arc(buf);
			}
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
