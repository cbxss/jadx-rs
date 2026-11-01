// Ported from jadx-core/src/main/java/jadx/core/xmlgen/BinaryXMLStrings.java

use crate::core::xmlgen::parser_stream::{STRING_CHARSET_UTF16, STRING_CHARSET_UTF8};
use crate::java::exceptions::ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION;
use crate::java::io::new_string;
use crate::java::nio::{ByteBuffer, ByteOrder};
use crate::java::util::Arrays;
use crate::java::util::HashMap;
use crate::java::JStr;
use crate::jthrow;

pub const INVALID_STRING_PLACEHOLDER: &str = "\u{27E8}STRING_DECODE_ERROR\u{27E9}";

#[derive(Clone)]
pub struct BinaryXMLStrings {
	string_count: i32,

	strings_start: i64,

	buffer: ByteBuffer,

	is_utf8: bool,

	// This cache include strings that have been overridden by the deobfuscator.
	cache: HashMap<i32, JStr>,
}

impl BinaryXMLStrings {
	pub fn new() -> BinaryXMLStrings {
		let string_count = 0;
		let strings_start = 0;
		let buffer: ByteBuffer = ByteBuffer::allocate(0).order(ByteOrder::LITTLE_ENDIAN);
		let is_utf8 = false;
		BinaryXMLStrings { string_count, strings_start, buffer, is_utf8, cache: HashMap::new() }
	}

	pub fn new_int_long_byte_arr_boolean(
		string_count: i32,
		strings_start: i64,
		buffer: Vec<i8>,
		is_utf8: bool,
	) -> BinaryXMLStrings {
		let buffer: ByteBuffer = ByteBuffer::wrap(buffer).order(ByteOrder::LITTLE_ENDIAN);
		BinaryXMLStrings { string_count, strings_start, buffer, is_utf8, cache: HashMap::new() }
	}

	pub fn get(&mut self, id: i32) -> JStr {
		let cached = self.cache.get(&id).cloned();
		if let Some(cached) = cached {
			return cached;
		}

		let limit: i32 = self.buffer.limit();
		if id.wrapping_mul(4) >= limit.wrapping_sub(3) {
			return JStr::from(INVALID_STRING_PLACEHOLDER);
		}

		// Java: a negative index (id < 0) throws IndexOutOfBoundsException from getInt.
		let off: i32 = self.buffer.get_int_int(id.wrapping_mul(4));
		if off < 0 {
			// read unsigned offset value is larger than Integer.MAX_VALUE
			// In reality this should only happen in obfuscated APKs with invalid offsets
			return JStr::from(INVALID_STRING_PLACEHOLDER);
		}
		let offset: i64 = self.strings_start.wrapping_add(off as i64);
		let str_array: &[i8] = self.buffer.array();
		let extracted: JStr;
		if self.is_utf8 {
			extracted = extract_string8(str_array, offset as i32);
		} else {
			// don't trust specified string length, read until \0
			// stringsOffset can be same for different indexes
			extracted = extract_string16(str_array, offset as i32);
		}
		self.cache.insert(id, extracted.clone());
		extracted
	}

	pub fn put(&mut self, id: i32, content: JStr) {
		self.cache.insert(id, content);
	}

	pub fn size(&self) -> i32 {
		self.string_count
	}
}

fn extract_string8(str_array: &[i8], offset: i32) -> JStr {
	if offset >= str_array.len() as i32 {
		return JStr::from(INVALID_STRING_PLACEHOLDER);
	}
	let mut start = offset.wrapping_add(skip_str_len8(str_array, offset));
	let mut len = aget(str_array, start) as i32;
	start = start.wrapping_add(1);
	if len == 0 {
		return JStr::new();
	}
	if (len & 0x80) != 0 {
		len = ((len & 0x7F) << 8) | (aget(str_array, start) as i32 & 0xFF);
		start = start.wrapping_add(1);
	}
	let arr: Vec<i8> = Arrays::copy_of_range(str_array, start, start.wrapping_add(len));
	new_string(&arr, STRING_CHARSET_UTF8)
}

fn extract_string16(str_array: &[i8], offset: i32) -> JStr {
	if offset.wrapping_add(2) >= str_array.len() as i32 {
		return JStr::from(INVALID_STRING_PLACEHOLDER);
	}

	let len = str_array.len() as i32;
	let start = offset.wrapping_add(skip_str_len16(str_array, offset));
	let mut end = start;
	loop {
		if end.wrapping_add(1) >= len {
			break;
		}
		if aget(str_array, end) == 0 && aget(str_array, end.wrapping_add(1)) == 0 {
			break;
		}
		end = end.wrapping_add(2);
	}
	let arr: Vec<i8> = Arrays::copy_of_range(str_array, start, end);
	new_string(&arr, STRING_CHARSET_UTF16)
}

fn skip_str_len8(str_array: &[i8], offset: i32) -> i32 {
	if (aget(str_array, offset) as i32 & 0x80) == 0 { 1 } else { 2 }
}

fn skip_str_len16(str_array: &[i8], offset: i32) -> i32 {
	if (aget(str_array, offset.wrapping_add(1)) as i32 & 0x80) == 0 { 2 } else { 4 }
}

/// Java `byte[]` element read: an index out of range in either direction throws
/// ArrayIndexOutOfBoundsException with the JDK's message.
fn aget(arr: &[i8], i: i32) -> i8 {
	if i < 0 || i as usize >= arr.len() {
		jthrow!(ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION, "Index {} out of bounds for length {}", i, arr.len());
	}
	arr[i as usize]
}
