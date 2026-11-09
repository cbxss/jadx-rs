// Hand-written shared code for jadx-kotlin-metadata: kotlin.metadata.internal BitEncoding.decodeBytes (d1 strings -> bytes)
//
// `org.jetbrains.kotlin.metadata.jvm.deserialization.BitEncoding.decodeBytes` and
// `utfEncoding.kt` `stringsToBytes` (Kotlin v2.3.10). Each UTF-16 unit is narrowed to a byte with
// Java's `(byte) c`. The `assert` in `combineStringArrayIntoBytes` is off in production JVMs.

use jadx_java::java::exceptions::{JavaThrowable, ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION};
use jadx_java::java::{JResult, JStr};

/// `UTF8_MODE_MARKER` (`0.toChar()`).
pub const UTF8_MODE_MARKER: u16 = 0;
/// `_8TO7_MODE_MARKER` (`(char) -1`).
const _8TO7_MODE_MARKER: u16 = 0xffff;

/// `BitEncoding.decodeBytes(data)`.
pub fn decode_bytes(data: &[JStr]) -> JResult<Vec<u8>> {
	let owned: Vec<std::borrow::Cow<'_, [u16]>> = data.iter().map(|s| s.as_utf16()).collect();
	let mut units: Vec<&[u16]> = owned.iter().map(|u| &**u).collect();
	if let Some(first) = units.first().copied() {
		if !first.is_empty() {
			let possible_marker = first[0];
			if possible_marker == UTF8_MODE_MARKER {
				units[0] = &first[1..];
				return Ok(strings_to_bytes(&units));
			}
			if possible_marker == _8TO7_MODE_MARKER {
				units[0] = &first[1..];
			}
		}
	}
	let mut bytes = strings_to_bytes(&units);
	// Adding 0x7f modulo max byte value is equivalent to subtracting 1 the same modulo, which is
	// inverse to what happens in encodeBytes
	add_modulo_byte(&mut bytes, 0x7f);
	decode_7to8(&bytes)
}

/// `stringsToBytes(strings)` / `combineStringArrayIntoBytes(data)` (identical: `(byte) c`).
fn strings_to_bytes(strings: &[&[u16]]) -> Vec<u8> {
	let mut result = Vec::with_capacity(strings.iter().map(|s| s.len()).sum());
	for s in strings {
		result.extend(s.iter().map(|c| *c as u8));
	}
	result
}

fn add_modulo_byte(data: &mut [u8], increment: i32) {
	for b in data.iter_mut() {
		*b = (((*b as i8 as i32) + increment) & 0x7f) as u8;
	}
}

/// `decode7to8(data)`.
fn decode_7to8(data: &[u8]) -> JResult<Vec<u8>> {
	// floor(7 * data.length / 8)
	let result_length = (7i64 * data.len() as i64 / 8) as usize;
	let mut result = vec![0u8; result_length];
	let at = |i: usize| -> JResult<i32> {
		data.get(i).map(|b| *b as i8 as i32).ok_or_else(|| {
			JavaThrowable::new(
				&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION,
				format!("Index {} out of bounds for length {}", i, data.len()),
			)
		})
	};
	let mut byte_index = 0usize;
	let mut bit = 0i32;
	for r in result.iter_mut() {
		let first_part = ((at(byte_index)? & 0xff) as u32 >> bit) as i32;
		byte_index += 1;
		let second_part = (at(byte_index)? & ((1 << (bit + 1)) - 1)) << (7 - bit);
		*r = (first_part + second_part) as u8;
		if bit == 6 {
			byte_index += 1;
			bit = 0;
		} else {
			bit += 1;
		}
	}
	Ok(result)
}

#[cfg(test)]
mod tests {
	use super::*;

	/// `encode8to7` + `addModuloByte(1)` + one string (inverse used by the compiler with
	/// `-Dkotlin.jvm.serialization.use8to7=true`).
	fn encode_8to7(data: &[u8]) -> JStr {
		let result_length = (data.len() * 8 + 6) / 7;
		let mut result = vec![0u8; result_length];
		let (mut byte_index, mut bit) = (0usize, 0u32);
		for i in 0..result_length - 1 {
			if bit == 0 {
				result[i] = data[byte_index] & 0x7f;
				bit = 7;
				continue;
			}
			let first_part = (data[byte_index] as u32) >> bit;
			let new_bit = (bit + 7) & 7;
			byte_index += 1;
			let second_part = ((data[byte_index] as u32) & ((1 << new_bit) - 1)) << (8 - bit);
			result[i] = (first_part + second_part) as u8;
			bit = new_bit;
		}
		result[result_length - 1] = ((data[byte_index] as u32) >> bit) as u8;
		let units: Vec<u16> = std::iter::once(_8TO7_MODE_MARKER).chain(result.iter().map(|b| ((b + 1) & 0x7f) as u16)).collect();
		JStr::from_utf16(&units)
	}

	#[test]
	fn utf8_mode() {
		let d1 = vec![JStr::from_utf16(&[0, 0x08, 0xff, 0x80]), JStr::from_utf16(&[0x101])];
		assert_eq!(decode_bytes(&d1).unwrap(), vec![0x08, 0xff, 0x80, 0x01]);
		assert_eq!(decode_bytes(&[]).unwrap(), Vec::<u8>::new());
	}

	#[test]
	fn mode_8to7_round_trip() {
		let data: Vec<u8> = (0..=255u8).chain([0, 1, 2, 3, 0xfe]).collect();
		assert_eq!(decode_bytes(&[encode_8to7(&data)]).unwrap(), data);
	}
}
