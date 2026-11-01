// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/io/LimitedInputStream.java

// NOTE (guide gap): `jadx_java::java` has no `java.io` module yet, so there is no `InputStream`
// trait. This file names `jadx_java::java::io::InputStream` as the shape callers hold
// (`Box<dyn InputStream>`), the same as byte_buffer_backed_input_stream.rs. Its method set (read,
// read_byte_arr, read_byte_arr_int_int, skip, mark, reset, mark_supported, close, available) must be
// confirmed when the shim lands. Every `super.xxx(..)` (FilterInputStream) call is todo!() until then.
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
		todo!("LimitedInputStream.java:27: needs crate::java::io::InputStream: FilterInputStream.read()")
	}

	/// FilterInputStream.read(byte[] b): `return read(b, 0, b.length);` (virtual dispatch, so the
	/// counting override is used).
	pub fn read_byte_arr(&mut self, b: &mut [i8]) -> JResult<i32> {
		let len = b.len() as i32;
		self.read_byte_arr_int_int(b, 0, len)
	}

	pub fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		// JAVA: int count = super.read(b, off, len); if (count > 0) addAndCheckPos(count); return count;
		let _ = (b, off, len);
		todo!("LimitedInputStream.java:37: needs crate::java::io::InputStream: FilterInputStream.read(byte[], int, int)")
	}

	pub fn skip(&mut self, n: i64) -> JResult<i64> {
		// JAVA: long skipped = super.skip(n); if (skipped > 0) addAndCheckPos(skipped); return skipped;
		let _ = n;
		todo!("LimitedInputStream.java:46: needs crate::java::io::InputStream: FilterInputStream.skip(long)")
	}

	/// FilterInputStream.close() (not overridden in Java): `in.close()`.
	pub fn close(&mut self) -> JResult<()> {
		todo!("LimitedInputStream.java:7: needs crate::java::io::InputStream: FilterInputStream.close()")
	}

	/// FilterInputStream.available() (not overridden in Java): `in.available()`.
	pub fn available(&mut self) -> JResult<i32> {
		todo!("LimitedInputStream.java:7: needs crate::java::io::InputStream: FilterInputStream.available()")
	}

	/// FilterInputStream.markSupported() (not overridden in Java): `in.markSupported()`.
	pub fn mark_supported(&self) -> bool {
		todo!("LimitedInputStream.java:7: needs crate::java::io::InputStream: FilterInputStream.markSupported()")
	}

	pub fn mark(&mut self, read_limit: i32) {
		// JAVA: super.mark(readLimit); markPos = currentPos;
		let _ = read_limit;
		todo!("LimitedInputStream.java:55: needs crate::java::io::InputStream: FilterInputStream.mark(int)")
	}

	pub fn reset(&mut self) -> JResult<()> {
		// JAVA: super.reset(); currentPos = markPos;
		todo!("LimitedInputStream.java:61: needs crate::java::io::InputStream: FilterInputStream.reset()")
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
}
