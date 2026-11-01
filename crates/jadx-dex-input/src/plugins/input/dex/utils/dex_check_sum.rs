// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/utils/DexCheckSum.java

use jadx_java::java::exceptions::throw;
use jadx_java::java::zip::Adler32;
use jadx_java::java::{JStr, JStrBuilder};

use crate::plugins::input::dex::dex_exception::new_string;
use crate::plugins::input::dex::utils::data_reader::read_u4;

// Java class `DexCheckSum`: only static methods, so it is a module of free functions.

/// Java `public static void verify(String fileName, byte[] content, int offset)`.
/// Throws the unchecked `DexException` (unwinds).
pub fn verify(file_name: &JStr, content: &[i8], offset: i32) {
	if offset.wrapping_add(32).wrapping_add(4) > content.len() as i32 {
		let msg = JStrBuilder::new()
			.append_str("Dex file truncated, can't read file length, file: ")
			.append(file_name)
			.build();
		throw(new_string(msg));
	}
	let len = read_u4(content, offset.wrapping_add(32));
	if offset.wrapping_add(len) > content.len() as i32 {
		let msg = JStrBuilder::new()
			.append_str("Dex file truncated, length in header: ")
			.append_str(&len.to_string())
			.append_str(", file: ")
			.append(file_name)
			.build();
		throw(new_string(msg));
	}
	let checksum = read_u4(content, offset.wrapping_add(8));
	let mut adler32 = Adler32::new();
	adler32.update(content, offset.wrapping_add(12), len.wrapping_sub(12));
	let file_checksum: i32 = adler32.get_value() as i32;
	if checksum != file_checksum {
		// JAVA: String.format("Bad dex file checksum: 0x%08x, expected: 0x%08x, file: %s", ...)
		// `%08x` of an int is its unsigned 32-bit two's-complement hex, zero-padded to 8 digits.
		let msg = JStrBuilder::new()
			.append_str("Bad dex file checksum: 0x")
			.append_str(&format!("{:08x}", file_checksum as u32))
			.append_str(", expected: 0x")
			.append_str(&format!("{:08x}", checksum as u32))
			.append_str(", file: ")
			.append(file_name)
			.build();
		throw(new_string(msg));
	}
}
