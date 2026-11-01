// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/io/LimitedInputStream.java

// `super.xxx(..)` (FilterInputStream) calls are direct calls on the wrapped `in_`, per the
// jadx_java::java::io module contract.
use jadx_java::java::exceptions::{throw, JResult, JavaThrowable, ILLEGAL_STATE_EXCEPTION};
use jadx_java::java::io::InputStream;

pub struct LimitedInputStream {
	/// `FilterInputStream.in`
	in_: Box<dyn InputStream>,
	max_size: i64,
	current_pos: i64,
	mark_pos: i64,
}

impl LimitedInputStream {
	pub fn new(in_: Box<dyn InputStream>, max_size: i64) -> LimitedInputStream {
		// JAVA: super(in);
		LimitedInputStream { in_, max_size, current_pos: 0, mark_pos: 0 }
	}

	fn add_and_check_pos(&mut self, count: i64) {
		self.current_pos = self.current_pos.wrapping_add(count);
		if self.current_pos > self.max_size {
			throw(JavaThrowable::new(&ILLEGAL_STATE_EXCEPTION, "Read limit exceeded"));
		}
	}

	pub fn read(&mut self) -> JResult<i32> {
		// JAVA: int data = super.read(); if (data != -1) addAndCheckPos(1); return data;
		let data = self.in_.read()?;
		if data != -1 {
			self.add_and_check_pos(1);
		}
		Ok(data)
	}

	/// FilterInputStream.read(byte[] b): `return read(b, 0, b.length);` (virtual dispatch, so the
	/// counting override is used).
	pub fn read_byte_arr(&mut self, b: &mut [i8]) -> JResult<i32> {
		let len = b.len() as i32;
		self.read_byte_arr_int_int(b, 0, len)
	}

	pub fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		// JAVA: int count = super.read(b, off, len); if (count > 0) addAndCheckPos(count); return count;
		let count = self.in_.read_byte_arr_int_int(b, off, len)?;
		if count > 0 {
			self.add_and_check_pos(count as i64);
		}
		Ok(count)
	}

	pub fn skip(&mut self, n: i64) -> JResult<i64> {
		// JAVA: long skipped = super.skip(n); if (skipped > 0) addAndCheckPos(skipped); return skipped;
		let skipped = self.in_.skip(n)?;
		if skipped > 0 {
			self.add_and_check_pos(skipped);
		}
		Ok(skipped)
	}

	/// FilterInputStream.close() (not overridden in Java): `in.close()`.
	pub fn close(&mut self) -> JResult<()> {
		self.in_.close()
	}

	/// FilterInputStream.available() (not overridden in Java): `in.available()`.
	pub fn available(&mut self) -> JResult<i32> {
		self.in_.available()
	}

	/// FilterInputStream.markSupported() (not overridden in Java): `in.markSupported()`.
	pub fn mark_supported(&self) -> bool {
		self.in_.mark_supported()
	}

	pub fn mark(&mut self, read_limit: i32) {
		// JAVA: super.mark(readLimit); markPos = currentPos;
		self.in_.mark(read_limit);
		self.mark_pos = self.current_pos;
	}

	pub fn reset(&mut self) -> JResult<()> {
		// JAVA: super.reset(); currentPos = markPos;
		self.in_.reset()?;
		self.current_pos = self.mark_pos;
		Ok(())
	}
}

/// `LimitedInputStream extends FilterInputStream extends InputStream`: callers hold it as an
/// `InputStream` (`new BufferedInputStream(limited)`, `return limited` as InputStream). Each
/// overridden member delegates to the inherent method.
impl InputStream for LimitedInputStream {
	fn read(&mut self) -> JResult<i32> {
		LimitedInputStream::read(self)
	}

	fn read_byte_arr(&mut self, b: &mut [i8]) -> JResult<i32> {
		LimitedInputStream::read_byte_arr(self, b)
	}

	fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		LimitedInputStream::read_byte_arr_int_int(self, b, off, len)
	}

	fn skip(&mut self, n: i64) -> JResult<i64> {
		LimitedInputStream::skip(self, n)
	}

	fn close(&mut self) -> JResult<()> {
		LimitedInputStream::close(self)
	}

	fn available(&mut self) -> JResult<i32> {
		LimitedInputStream::available(self)
	}

	fn mark_supported(&self) -> bool {
		LimitedInputStream::mark_supported(self)
	}

	fn mark(&mut self, read_limit: i32) {
		LimitedInputStream::mark(self, read_limit)
	}

	fn reset(&mut self) -> JResult<()> {
		LimitedInputStream::reset(self)
	}

	fn class_name(&self) -> &'static str {
		"jadx.zip.io.LimitedInputStream"
	}
}
