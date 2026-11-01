// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/utils/ModifiedUTF8Decoder.java

//! `public class ModifiedUTF8Decoder`: only a static method, so a free function.

use jadx_java::java::exceptions::throw;
use jadx_java::java::jstr::JStrBuilder;
use jadx_java::java::JStr;

use super::java_class_parse_exception;

/// `public static String decodeString(byte[] bytes)`.
pub fn decode_string(bytes: &[i8]) -> JStr {
	let len = bytes.len();
	// quick check if all chars are 7-bit
	let mut ascii_str = true;
	for &b in bytes {
		if (b as i32 & 0x80) != 0 {
			ascii_str = false;
			break;
		}
	}
	if ascii_str {
		// JAVA: `new String(bytes, StandardCharsets.US_ASCII)`; every byte is 7-bit here, so each
		// maps to the same UTF-16 unit.
		let units: Vec<u16> = bytes.iter().map(|&b| b as u8 as u16).collect();
		return JStr::from_utf16(&units);
	}

	// parse modified UTF-8 according jvms-4.4.7
	let mut sb = JStrBuilder::new();
	let mut i: usize = 0;
	while i < len {
		let mut x = bytes[i] as i32 & 0xff;
		// 4.4 ascii characters 1-127 (0 is encoded as 0xc0 0x80)
		if (x & 0x80) == 0 {
			// 1 byte 7-Bit ascii (Table 4.4./4.5)
			sb.append_char(x as u16);
		} else {
			if i + 1 >= len {
				throw(java_class_parse_exception::new_string(JStr::from(
					"Inconsistent byte array structure: too short",
				)));
			}
			let mut y = bytes[i + 1] as i32 & 0xff;
			// 0 is encoded as 0xc0 0x80 (jvms-4.4.7)
			if x == 0xc0 && y == 0x80 {
				sb.append_code_point(0);
				i += 1;
			} else if (x & 0xE0) == 0xC0 && (y & 0xC0) == 0x80 {
				// 2 byte char (Table 4.8./4.9 )
				sb.append_code_point(((x & 0x1f) << 6) + (y & 0x3f));
				i += 1;
			} else if i + 2 < len {
				let mut z = bytes[i + 2] as i32 & 0xff;
				if (x & 0xF0) == 0xE0 && (y & 0xC0) == 0x80 && (z & 0xC0) == 0x80 {
					// 3 byte char (Table 4.11/4.12)
					sb.append_code_point(((x & 0xf) << 12) + ((y & 0x3f) << 6) + (z & 0x3f));
					i += 2;
				} else if i + 5 < len
					&& x == 0xED // u
					&& (y & 0xF0) == 0xA0 // v
					&& (bytes[i + 3] as i32 & 0xff) == 0xED // x
					&& (bytes[i + 4] as i32 & 0xF0) == 0xA0
				// y
				{
					// 6 byte encoded Table 4.12.
					let _u = x; // 0
					let v = y; // 1
					let w = z; // 2
					x = bytes[i + 3] as i32 & 0xff;
					y = bytes[i + 4] as i32 & 0xff;
					z = bytes[i + 5] as i32 & 0xff;
					if x == 0xED && (y & 0xF0) == 0xA0 {
						sb.append_code_point(
							0x10000 + ((v & 0x0f) << 16) + ((w & 0x3f) << 10) + ((y & 0x0f) << 6) + (z & 0x3f),
						);
						i += 5;
					} else {
						throw(java_class_parse_exception::new_string(JStr::from(
							"Inconsistent byte array structure: invalid 6 bytes char",
						)));
					}
				} else {
					throw(java_class_parse_exception::new_string(JStr::from(
						"Inconsistent byte array structure: unexpected char",
					)));
				}
			}
			// JAVA: a 2-byte tail that is neither 0xc0 0x80 nor a valid 2-byte char (i + 2 >= len)
			// is silently skipped one byte at a time, exactly as in Java.
		}
		i += 1;
	}
	sb.build()
}
