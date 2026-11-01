// Ported from jadx-core/src/main/java/jadx/core/xmlgen/ParserStream.java

// NOTE (shared-core gap, reported): `crate::java` has no `java.io` module yet. Like the rest of the
// port (common_file_utils.rs, binary_xml_strings.rs, data_input_delegate.rs) this file uses
// `crate::java::io::{InputStream, BufferedInputStream, Charset, new_string}` with the JDK's shape:
// `InputStream` trait with JDK default methods (`read_byte_arr` -> `read_byte_arr_int_int`, no-op
// `close`, `mark_supported() -> false`, `reset` throwing IOException "mark/reset not supported"),
// `read_byte_arr_int_int` bounds-checking off/len like `Objects.checkFromIndexSize` (IOOBE);
// `new_string(&[i8], Charset)` replacing malformed input with U+FFFD like the JDK.
use crate::java::exceptions::{
	throw, EOF_EXCEPTION, INDEX_OUT_OF_BOUNDS_EXCEPTION, IO_EXCEPTION, NEGATIVE_ARRAY_SIZE_EXCEPTION, RUNTIME_EXCEPTION,
};
use crate::java::fmt::{int_to_hex_string, long_to_hex_string};
use crate::java::io::{new_string, BufferedInputStream, Charset, InputStream};
use crate::java::{JResult, JStr, JStrBuilder, JavaThrowable};

pub(crate) const STRING_CHARSET_UTF16: Charset = Charset::UTF_16LE;
pub(crate) const STRING_CHARSET_UTF8: Charset = Charset::UTF_8;

const EMPTY_INT_ARRAY: [i32; 0] = [];
const EMPTY_BYTE_ARRAY: [i8; 0] = [];

pub struct ParserStream<'a> {
	input: Box<dyn InputStream + 'a>,
	read_pos: i64,
	mark_pos: i64,
}

impl<'a> ParserStream<'a> {
	pub fn new(input_stream: Box<dyn InputStream + 'a>) -> ParserStream<'a> {
		let input: Box<dyn InputStream + 'a> = if input_stream.mark_supported() {
			input_stream
		} else {
			Box::new(BufferedInputStream::new(input_stream))
		};
		ParserStream { input, read_pos: 0, mark_pos: 0 }
	}

	pub fn get_pos(&self) -> i64 {
		self.read_pos
	}

	pub fn read_int8(&mut self) -> JResult<i32> {
		self.read_pos = self.read_pos.wrapping_add(1);
		self.input.read()
	}

	pub fn read_int16(&mut self) -> JResult<i32> {
		self.read_pos = self.read_pos.wrapping_add(2);
		let b1 = self.input.read()?;
		let b2 = self.input.read()?;
		Ok((b2 & 0xFF) << 8 | b1 & 0xFF)
	}

	pub fn read_int32(&mut self) -> JResult<i32> {
		self.read_pos = self.read_pos.wrapping_add(4);
		let in_ = &mut self.input;
		let b1 = in_.read()?;
		let b2 = in_.read()?;
		let b3 = in_.read()?;
		let b4 = in_.read()?;
		Ok(b4.wrapping_shl(24) | (b3 & 0xFF) << 16 | (b2 & 0xFF) << 8 | b1 & 0xFF)
	}

	pub fn read_u_int32(&mut self) -> JResult<i64> {
		Ok((self.read_int32()? as i64) & 0xFFFFFFFF_i64)
	}

	pub fn read_string16_fixed(&mut self, len: i32) -> JResult<JStr> {
		let str = new_string(&self.read_int8_array(len.wrapping_mul(2))?, STRING_CHARSET_UTF16);
		Ok(str.trim())
	}

	pub fn read_int32_array(&mut self, count: i32) -> JResult<Vec<i32>> {
		if count == 0 {
			return Ok(EMPTY_INT_ARRAY.to_vec());
		}
		if count < 0 {
			// JAVA: `new int[count]` throws NegativeArraySizeException(message: decimal count)
			throw(JavaThrowable::new(&NEGATIVE_ARRAY_SIZE_EXCEPTION, count.to_string()));
		}
		let mut arr = vec![0i32; count as usize];
		let mut i = 0;
		while i < count {
			arr[i as usize] = self.read_int32()?;
			i += 1;
		}
		Ok(arr)
	}

	pub fn read_int8_array(&mut self, count: i32) -> JResult<Vec<i8>> {
		if count == 0 {
			return Ok(EMPTY_BYTE_ARRAY.to_vec());
		}
		self.read_pos = self.read_pos.wrapping_add(count as i64);
		if count < 0 {
			// JAVA: `new byte[count]` throws NegativeArraySizeException(message: decimal count), after readPos += count
			throw(JavaThrowable::new(&NEGATIVE_ARRAY_SIZE_EXCEPTION, count.to_string()));
		}
		let mut arr = vec![0i8; count as usize];
		let mut pos = self.input.read_byte_arr_int_int(&mut arr, 0, count)?;
		while pos < count {
			let read = self.input.read_byte_arr_int_int(&mut arr, pos, count.wrapping_sub(pos))?;
			if read == -1 {
				let mut sb = JStrBuilder::new();
				sb.append_str("No data, can't read ").append_str(&count.to_string()).append_str(" bytes");
				return Err(JavaThrowable::new(&IO_EXCEPTION, sb.build()));
			}
			pos = pos.wrapping_add(read);
		}
		Ok(arr)
	}

	pub fn skip(&mut self, count: i64) -> JResult<i64> {
		self.read_pos = self.read_pos.wrapping_add(count);
		let mut pos = self.input.skip(count)?;
		while pos < count {
			let skipped = self.input.skip(count.wrapping_sub(pos))?;
			if skipped == 0 {
				let mut sb = JStrBuilder::new();
				sb.append_str("No data, can't skip ").append_str(&count.to_string()).append_str(" bytes");
				return Err(JavaThrowable::new(&IO_EXCEPTION, sb.build()));
			}
			pos = pos.wrapping_add(skipped);
		}
		Ok(pos)
	}

	pub fn check_int8(&mut self, expected: i32, error: &JStr) -> JResult<()> {
		let v = self.read_int8()?;
		if v != expected {
			self.throw_exception(error, expected, v)?;
		}
		Ok(())
	}

	pub fn check_int16(&mut self, expected: i32, error: &JStr) -> JResult<()> {
		let v = self.read_int16()?;
		if v != expected {
			self.throw_exception(error, expected, v)?;
		}
		Ok(())
	}

	fn throw_exception(&self, error: &JStr, expected: i32, actual: i32) -> JResult<()> {
		let mut sb = JStrBuilder::new();
		sb.append(error)
			.append_str(", expected: 0x")
			.append_str(&int_to_hex_string(expected))
			.append_str(", actual: 0x")
			.append_str(&int_to_hex_string(actual))
			.append_str(", offset: 0x")
			.append_str(&long_to_hex_string(self.get_pos()));
		Err(JavaThrowable::new(&IO_EXCEPTION, sb.build()))
	}

	pub fn check_pos(&self, expected_offset: i64, error: &JStr) -> JResult<()> {
		if self.get_pos() != expected_offset {
			let mut sb = JStrBuilder::new();
			sb.append(error)
				.append_str(", expected offset: 0x")
				.append_str(&long_to_hex_string(expected_offset))
				.append_str(", actual: 0x")
				.append_str(&long_to_hex_string(self.get_pos()));
			return Err(JavaThrowable::new(&IO_EXCEPTION, sb.build()));
		}
		Ok(())
	}

	pub fn skip_to_pos(&mut self, expected_offset: i64, error: &JStr) -> JResult<()> {
		let pos = self.get_pos();
		if pos > expected_offset {
			let mut sb = JStrBuilder::new();
			sb.append(error)
				.append_str(", expected offset not reachable: 0x")
				.append_str(&long_to_hex_string(expected_offset))
				.append_str(", actual: 0x")
				.append_str(&long_to_hex_string(self.get_pos()));
			return Err(JavaThrowable::new(&IO_EXCEPTION, sb.build()));
		}
		if pos < expected_offset {
			self.skip(expected_offset.wrapping_sub(pos))?;
		}
		self.check_pos(expected_offset, error)
	}

	pub fn mark(&mut self, len: i32) {
		if !self.input.mark_supported() {
			// JAVA: depends on the delegate's own markSupported(); message uses Class.toString(),
			// i.e. "class <fqcn>" (e.g. "class java.io.BufferedInputStream").
			let mut sb = JStrBuilder::new();
			sb.append_str("Mark not supported for input stream ").append_str("class ").append_str(self.input.class_name());
			throw(JavaThrowable::new(&RUNTIME_EXCEPTION, sb.build()));
		}
		self.input.mark(len);
		self.mark_pos = self.read_pos;
	}

	pub fn reset(&mut self) -> JResult<()> {
		self.input.reset()?;
		self.read_pos = self.mark_pos;
		Ok(())
	}

	pub fn read_fully_byte_arr(&mut self, b: &mut [i8]) -> JResult<()> {
		let len = b.len() as i32;
		self.read_fully_byte_arr_int_int(b, 0, len)
	}

	pub fn read_fully_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<()> {
		self.read_pos = self.read_pos.wrapping_add(len as i64);
		if len < 0 {
			throw(JavaThrowable::without_message(&INDEX_OUT_OF_BOUNDS_EXCEPTION));
		}
		let mut n = 0i32;
		while n < len {
			let count = self.input.read_byte_arr_int_int(b, off.wrapping_add(n), len.wrapping_sub(n))?;
			if count < 0 {
				// JAVA: checked `throw new EOFException()` (parent IOException) -> Err(..) once it exists
				return Err(JavaThrowable::without_message(&EOF_EXCEPTION));
			}
			n = n.wrapping_add(count);
		}
		Ok(())
	}

	pub fn read(&mut self) -> JResult<i32> {
		self.input.read()
	}

	pub fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		self.input.read_byte_arr_int_int(b, off, len)
	}

	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("pos: 0x").append_str(&long_to_hex_string(self.read_pos));
		sb.build()
	}
}

crate::java_to_string_no_cx!(ParserStream<'_>);

/// `ParserStream extends InputStream`: the overridden members delegate to the inherent methods.
impl<'a> InputStream for ParserStream<'a> {
	fn read(&mut self) -> JResult<i32> {
		ParserStream::read(self)
	}

	fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		ParserStream::read_byte_arr_int_int(self, b, off, len)
	}

	fn skip(&mut self, n: i64) -> JResult<i64> {
		ParserStream::skip(self, n)
	}

	fn mark_supported(&self) -> bool {
		// JAVA: not overridden; InputStream.markSupported() returns false
		false
	}

	fn mark(&mut self, readlimit: i32) {
		ParserStream::mark(self, readlimit)
	}

	fn reset(&mut self) -> JResult<()> {
		ParserStream::reset(self)
	}

	fn class_name(&self) -> &'static str {
		"jadx.core.xmlgen.ParserStream"
	}
}
