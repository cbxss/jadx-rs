//! `java.io` emulation: the stream types, charsets and `Closeable` the port uses, with JDK 21/25
//! semantics (same exceptions in the same cases, same edge cases).
//!
//! - Bytes are Java `byte` (`i8`); `read()` returns `0..=255` or `-1` like Java.
//! - Java overloads follow OVERLOADS.tsv naming: `read(byte[])` → `read_byte_arr`,
//!   `read(byte[], int, int)` → `read_byte_arr_int_int`, `write(byte[], int, int)` →
//!   `write_byte_arr_int_int`, …
//! - Checked `IOException`s are `Err`; unchecked ones (`IndexOutOfBoundsException`,
//!   `IllegalArgumentException`) unwind via `throw`.
//! - A subclass that does not override a JDK method inherits the trait default, which is the body
//!   of the JDK base class (`InputStream`, `OutputStream`). `FilterInputStream`-style delegation is
//!   the `FilterInputStream` struct, or direct calls on the wrapped `in_` (`super.read()` in a
//!   `FilterInputStream` subclass is `self.in_.read()`).
//! - `File`, `PrintWriter`, `FileWriter` are not here.

use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use super::exceptions::{
	throw, JResult, JavaThrowable, ThrowableClass, ILLEGAL_ARGUMENT_EXCEPTION, INDEX_OUT_OF_BOUNDS_EXCEPTION,
	IO_EXCEPTION, OUT_OF_MEMORY_ERROR,
};
use super::fmt::int_to_hex_string;
use super::hash::identity_hash_stand_in;
use super::jstr::JStr;

// ---------------------------------------------------------------------------------------------
// Exception classes of java.io
// ---------------------------------------------------------------------------------------------

/// `java.io.EOFException`.
pub use crate::java::exceptions::EOF_EXCEPTION;
/// `java.io.UTFDataFormatException`.
pub static UTF_DATA_FORMAT_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "java.io.UTFDataFormatException", parent: Some(&IO_EXCEPTION) };
/// `java.io.FileNotFoundException`.
pub use crate::java::exceptions::FILE_NOT_FOUND_EXCEPTION;

/// `jdk.internal.util.ArraysSupport.SOFT_MAX_ARRAY_LENGTH`.
const SOFT_MAX_ARRAY_LENGTH: i32 = i32::MAX - 8;
/// `InputStream.DEFAULT_BUFFER_SIZE` (JDK 21+).
const DEFAULT_BUFFER_SIZE: i32 = 16384;
/// `InputStream.MAX_SKIP_BUFFER_SIZE`.
const MAX_SKIP_BUFFER_SIZE: i64 = 2048;

fn io_exception(msg: &str) -> JavaThrowable {
	JavaThrowable::new(&IO_EXCEPTION, msg)
}

/// `Objects.checkFromIndexSize(fromIndex, size, length)`: unchecked IndexOutOfBoundsException
/// `Range [f, f + s) out of bounds for length l`.
pub fn check_from_index_size(from_index: i32, size: i32, length: i32) {
	if (length | from_index | size) < 0 || size > length - from_index {
		throw(JavaThrowable::new(
			&INDEX_OUT_OF_BOUNDS_EXCEPTION,
			format!("Range [{}, {} + {}) out of bounds for length {}", from_index, from_index, size, length),
		));
	}
}

/// Convert a std I/O error to a Java `IOException` message (without Rust's ` (os error N)` suffix).
fn std_error_message(e: &std::io::Error) -> String {
	let s = e.to_string();
	match s.find(" (os error ") {
		Some(i) => s[..i].to_string(),
		None => s,
	}
}

fn from_std(e: std::io::Error) -> JavaThrowable {
	if e.kind() == std::io::ErrorKind::UnexpectedEof {
		return JavaThrowable::without_message(&EOF_EXCEPTION);
	}
	JavaThrowable::new(&IO_EXCEPTION, std_error_message(&e))
}

// ---------------------------------------------------------------------------------------------
// Closeable
// ---------------------------------------------------------------------------------------------

/// `java.io.Closeable` (and `AutoCloseable`): `close() throws IOException`.
pub trait Closeable {
	fn close(&mut self) -> JResult<()>;

	/// `toString()` of the implementing object, as seen through a `Closeable` (or sub-interface)
	/// reference. Default is the `Object.toString()` stand-in `java.io.Closeable@<hex>`: JAVA-NONDET
	/// (Java prints the dynamic class name and identity hash; DIVERGENCES.md "identity hash").
	/// Implementors that override Java `toString()` override this.
	fn to_jstring(&self) -> JStr {
		let addr = self as *const Self as *const () as usize;
		JStr::from(format!("java.io.Closeable@{}", int_to_hex_string(identity_hash_stand_in(addr))))
	}
}

// ---------------------------------------------------------------------------------------------
// InputStream
// ---------------------------------------------------------------------------------------------

/// `java.io.InputStream`. Implementors provide `read()` and override what the Java class
/// overrides; the defaults are the JDK `InputStream` bodies.
pub trait InputStream {
	/// `int read() throws IOException`: next byte as `0..=255`, or `-1` at end of stream.
	fn read(&mut self) -> JResult<i32>;

	/// `int read(byte[] b)`: `read(b, 0, b.length)`.
	fn read_byte_arr(&mut self, b: &mut [i8]) -> JResult<i32> {
		let len = b.len() as i32;
		self.read_byte_arr_int_int(b, 0, len)
	}

	/// `int read(byte[] b, int off, int len)`: bounds-checked (unchecked IOOBE); `0` if `len == 0`;
	/// reads byte by byte, stopping early (returning the count so far) on an `IOException` after
	/// the first byte.
	fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		check_from_index_size(off, len, b.len() as i32);
		if len == 0 {
			return Ok(0);
		}
		let c = self.read()?;
		if c == -1 {
			return Ok(-1);
		}
		b[off as usize] = c as i8;
		let mut i = 1;
		while i < len {
			match self.read() {
				Ok(-1) => break,
				Ok(c) => b[(off + i) as usize] = c as i8,
				Err(e) if e.is_instance_of(&IO_EXCEPTION) => break,
				Err(e) => return Err(e),
			}
			i += 1;
		}
		Ok(i)
	}

	/// `byte[] readAllBytes()`: `readNBytes(Integer.MAX_VALUE)`.
	fn read_all_bytes(&mut self) -> JResult<Vec<i8>> {
		self.read_n_bytes(i32::MAX)
	}

	/// `byte[] readNBytes(int len)`: up to `len` bytes until end of stream.
	/// `len < 0` → IllegalArgumentException("len < 0").
	fn read_n_bytes(&mut self, len: i32) -> JResult<Vec<i8>> {
		if len < 0 {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "len < 0"));
		}
		let mut result: Vec<i8> = Vec::new();
		let mut remaining = len;
		let mut n: i32;
		loop {
			let mut buf = vec![0i8; remaining.min(DEFAULT_BUFFER_SIZE) as usize];
			let mut nread: i32 = 0;
			loop {
				let want = (buf.len() as i32 - nread).min(remaining);
				n = self.read_byte_arr_int_int(&mut buf, nread, want)?;
				if n <= 0 {
					break;
				}
				nread += n;
				remaining -= n;
			}
			if nread > 0 {
				if SOFT_MAX_ARRAY_LENGTH - (result.len() as i32) < nread {
					throw(JavaThrowable::new(&OUT_OF_MEMORY_ERROR, "Required array size too large"));
				}
				result.extend_from_slice(&buf[..nread as usize]);
			}
			if !(n >= 0 && remaining > 0) {
				break;
			}
		}
		Ok(result)
	}

	/// `int readNBytes(byte[] b, int off, int len)`: reads until `len` bytes or end of stream.
	fn read_n_bytes_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		check_from_index_size(off, len, b.len() as i32);
		let mut n = 0;
		while n < len {
			let count = self.read_byte_arr_int_int(b, off + n, len - n)?;
			if count < 0 {
				break;
			}
			n += count;
		}
		Ok(n)
	}

	/// `long skip(long n)`: `0` for `n <= 0`; otherwise reads and discards up to `n` bytes.
	fn skip(&mut self, n: i64) -> JResult<i64> {
		let mut remaining = n;
		if n <= 0 {
			return Ok(0);
		}
		let size = MAX_SKIP_BUFFER_SIZE.min(remaining) as i32;
		let mut skip_buffer = vec![0i8; size as usize];
		while remaining > 0 {
			let nr = self.read_byte_arr_int_int(&mut skip_buffer, 0, (size as i64).min(remaining) as i32)?;
			if nr < 0 {
				break;
			}
			remaining -= nr as i64;
		}
		Ok(n - remaining)
	}

	/// `void skipNBytes(long n)`: EOFException if the end is reached first.
	fn skip_n_bytes(&mut self, mut n: i64) -> JResult<()> {
		while n > 0 {
			let ns = self.skip(n)?;
			if ns > 0 && ns <= n {
				n -= ns;
			} else if ns == 0 {
				if self.read()? == -1 {
					return Err(JavaThrowable::without_message(&EOF_EXCEPTION));
				}
				n -= 1;
			} else {
				return Err(io_exception("Unable to skip exactly"));
			}
		}
		Ok(())
	}

	/// `int available()`: `0`.
	fn available(&mut self) -> JResult<i32> {
		Ok(0)
	}

	/// `void close()`: no-op.
	fn close(&mut self) -> JResult<()> {
		Ok(())
	}

	/// `void mark(int readlimit)`: no-op.
	fn mark(&mut self, read_limit: i32) {
		let _ = read_limit;
	}

	/// `void reset()`: IOException("mark/reset not supported").
	fn reset(&mut self) -> JResult<()> {
		Err(io_exception("mark/reset not supported"))
	}

	/// `boolean markSupported()`: `false`.
	fn mark_supported(&self) -> bool {
		false
	}

	/// `long transferTo(OutputStream out)`.
	fn transfer_to(&mut self, out: &mut dyn OutputStream) -> JResult<i64> {
		let mut transferred: i64 = 0;
		let mut buffer = vec![0i8; DEFAULT_BUFFER_SIZE as usize];
		loop {
			let read = self.read_byte_arr_int_int(&mut buffer, 0, DEFAULT_BUFFER_SIZE)?;
			if read < 0 {
				break;
			}
			out.write_byte_arr_int_int(&buffer, 0, read)?;
			transferred = transferred.saturating_add(read as i64);
		}
		Ok(transferred)
	}

	/// `getClass().getName()` of the dynamic stream object. Implementors that are named in
	/// messages override it; the default is the abstract base's name.
	fn class_name(&self) -> &'static str {
		"java.io.InputStream"
	}
}

macro_rules! forward_input_stream {
	() => {
		fn read(&mut self) -> JResult<i32> {
			(**self).read()
		}
		fn read_byte_arr(&mut self, b: &mut [i8]) -> JResult<i32> {
			(**self).read_byte_arr(b)
		}
		fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
			(**self).read_byte_arr_int_int(b, off, len)
		}
		fn read_all_bytes(&mut self) -> JResult<Vec<i8>> {
			(**self).read_all_bytes()
		}
		fn read_n_bytes(&mut self, len: i32) -> JResult<Vec<i8>> {
			(**self).read_n_bytes(len)
		}
		fn read_n_bytes_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
			(**self).read_n_bytes_byte_arr_int_int(b, off, len)
		}
		fn skip(&mut self, n: i64) -> JResult<i64> {
			(**self).skip(n)
		}
		fn skip_n_bytes(&mut self, n: i64) -> JResult<()> {
			(**self).skip_n_bytes(n)
		}
		fn available(&mut self) -> JResult<i32> {
			(**self).available()
		}
		fn close(&mut self) -> JResult<()> {
			(**self).close()
		}
		fn mark(&mut self, read_limit: i32) {
			(**self).mark(read_limit)
		}
		fn reset(&mut self) -> JResult<()> {
			(**self).reset()
		}
		fn mark_supported(&self) -> bool {
			(**self).mark_supported()
		}
		fn transfer_to(&mut self, out: &mut dyn OutputStream) -> JResult<i64> {
			(**self).transfer_to(out)
		}
		fn class_name(&self) -> &'static str {
			(**self).class_name()
		}
	};
}

/// The same stream object through a box (Java reference).
impl<T: InputStream + ?Sized> InputStream for Box<T> {
	forward_input_stream!();
}

/// The same stream object through a borrowed reference (Java reference).
impl<T: InputStream + ?Sized> InputStream for &mut T {
	forward_input_stream!();
}

// ---------------------------------------------------------------------------------------------
// FilterInputStream
// ---------------------------------------------------------------------------------------------

/// `java.io.FilterInputStream`: every method delegates to `in_`, except `read(byte[])`, which is
/// `read(b, 0, b.length)` (dispatching to this stream's own 3-arg read).
pub struct FilterInputStream<'a> {
	pub in_: Box<dyn InputStream + 'a>,
}

impl<'a> FilterInputStream<'a> {
	pub fn new(in_: Box<dyn InputStream + 'a>) -> FilterInputStream<'a> {
		FilterInputStream { in_ }
	}
}

impl<'a> InputStream for FilterInputStream<'a> {
	fn read(&mut self) -> JResult<i32> {
		self.in_.read()
	}
	fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		self.in_.read_byte_arr_int_int(b, off, len)
	}
	fn skip(&mut self, n: i64) -> JResult<i64> {
		self.in_.skip(n)
	}
	fn available(&mut self) -> JResult<i32> {
		self.in_.available()
	}
	fn close(&mut self) -> JResult<()> {
		self.in_.close()
	}
	fn mark(&mut self, read_limit: i32) {
		self.in_.mark(read_limit)
	}
	fn reset(&mut self) -> JResult<()> {
		self.in_.reset()
	}
	fn mark_supported(&self) -> bool {
		self.in_.mark_supported()
	}
	fn class_name(&self) -> &'static str {
		"java.io.FilterInputStream"
	}
}

// ---------------------------------------------------------------------------------------------
// ByteArrayInputStream
// ---------------------------------------------------------------------------------------------

/// `java.io.ByteArrayInputStream`.
pub struct ByteArrayInputStream {
	buf: Vec<i8>,
	pos: i32,
	mark: i32,
	count: i32,
}

impl ByteArrayInputStream {
	/// `new ByteArrayInputStream(byte[] buf)`.
	pub fn new(buf: Vec<i8>) -> ByteArrayInputStream {
		let count = buf.len() as i32;
		ByteArrayInputStream { buf, pos: 0, mark: 0, count }
	}

	/// `new ByteArrayInputStream(byte[] buf, int offset, int length)`: `count` is
	/// `min(offset + length, buf.length)`; no bounds check (as in Java).
	pub fn new_offset(buf: Vec<i8>, offset: i32, length: i32) -> ByteArrayInputStream {
		let count = offset.wrapping_add(length).min(buf.len() as i32);
		ByteArrayInputStream { buf, pos: offset, mark: offset, count }
	}
}

impl InputStream for ByteArrayInputStream {
	fn read(&mut self) -> JResult<i32> {
		if self.pos < self.count {
			let b = self.buf[self.pos as usize] as i32 & 0xff;
			self.pos += 1;
			Ok(b)
		} else {
			Ok(-1)
		}
	}

	/// Note: at end of stream this returns `-1` even for `len == 0` (JDK behavior).
	fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		check_from_index_size(off, len, b.len() as i32);
		if self.pos >= self.count {
			return Ok(-1);
		}
		let avail = self.count - self.pos;
		let len = len.min(avail);
		if len <= 0 {
			return Ok(0);
		}
		let (p, o, l) = (self.pos as usize, off as usize, len as usize);
		b[o..o + l].copy_from_slice(&self.buf[p..p + l]);
		self.pos += len;
		Ok(len)
	}

	fn read_all_bytes(&mut self) -> JResult<Vec<i8>> {
		let start = self.pos.min(self.count).max(0) as usize;
		let res = self.buf[start..self.count.max(0) as usize].to_vec();
		self.pos = self.count;
		Ok(res)
	}

	fn read_n_bytes_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		let n = self.read_byte_arr_int_int(b, off, len)?;
		Ok(if n == -1 { 0 } else { n })
	}

	fn transfer_to(&mut self, out: &mut dyn OutputStream) -> JResult<i64> {
		let len = self.count - self.pos;
		if len > 0 {
			out.write_byte_arr_int_int(&self.buf, self.pos, len)?;
			self.pos = self.count;
			return Ok(len as i64);
		}
		Ok(0)
	}

	fn skip(&mut self, n: i64) -> JResult<i64> {
		let mut k = (self.count - self.pos) as i64;
		if n < k {
			k = if n < 0 { 0 } else { n };
		}
		self.pos += k as i32;
		Ok(k)
	}

	fn available(&mut self) -> JResult<i32> {
		Ok(self.count - self.pos)
	}

	fn mark_supported(&self) -> bool {
		true
	}

	fn mark(&mut self, read_limit: i32) {
		let _ = read_limit;
		self.mark = self.pos;
	}

	fn reset(&mut self) -> JResult<()> {
		self.pos = self.mark;
		Ok(())
	}

	fn class_name(&self) -> &'static str {
		"java.io.ByteArrayInputStream"
	}
}

// ---------------------------------------------------------------------------------------------
// BufferedInputStream
// ---------------------------------------------------------------------------------------------

/// `java.io.BufferedInputStream` (default buffer 8192). `close` closes the wrapped stream; any use
/// after close throws IOException("Stream closed").
pub struct BufferedInputStream<'a> {
	in_: Option<Box<dyn InputStream + 'a>>,
	buf: Option<Vec<i8>>,
	count: i32,
	pos: i32,
	markpos: i32,
	marklimit: i32,
}

impl<'a> BufferedInputStream<'a> {
	/// `new BufferedInputStream(InputStream in)`.
	pub fn new(in_: Box<dyn InputStream + 'a>) -> BufferedInputStream<'a> {
		BufferedInputStream::new_int(in_, 8192)
	}

	/// `new BufferedInputStream(InputStream in, int size)`: `size <= 0` →
	/// IllegalArgumentException("Buffer size <= 0").
	pub fn new_int(in_: Box<dyn InputStream + 'a>, size: i32) -> BufferedInputStream<'a> {
		if size <= 0 {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "Buffer size <= 0"));
		}
		BufferedInputStream {
			in_: Some(in_),
			buf: Some(vec![0i8; size as usize]),
			count: 0,
			pos: 0,
			markpos: -1,
			marklimit: 0,
		}
	}

	fn ensure_open(&self) -> JResult<()> {
		if self.buf.is_none() {
			return Err(io_exception("Stream closed"));
		}
		Ok(())
	}

	fn in_if_open(&mut self) -> JResult<&mut Box<dyn InputStream + 'a>> {
		match self.in_.as_mut() {
			Some(i) => Ok(i),
			None => Err(io_exception("Stream closed")),
		}
	}

	fn fill(&mut self) -> JResult<()> {
		self.ensure_open()?;
		let buf_len = self.buf.as_ref().map_or(0, |b| b.len() as i32);
		if self.markpos < 0 {
			self.pos = 0;
		} else if self.pos >= buf_len {
			if self.markpos > 0 {
				let sz = self.pos - self.markpos;
				let mp = self.markpos as usize;
				self.buf.as_mut().unwrap().copy_within(mp..mp + sz as usize, 0);
				self.pos = sz;
				self.markpos = 0;
			} else if buf_len >= self.marklimit {
				self.markpos = -1;
				self.pos = 0;
			} else {
				if buf_len >= SOFT_MAX_ARRAY_LENGTH {
					throw(JavaThrowable::new(&OUT_OF_MEMORY_ERROR, "Required array size too large"));
				}
				// ArraysSupport.newLength(pos, 1, pos)
				let mut nsz = (self.pos as i64 + (self.pos.max(1)) as i64).min(SOFT_MAX_ARRAY_LENGTH as i64) as i32;
				if nsz > self.marklimit {
					nsz = self.marklimit;
				}
				self.buf.as_mut().unwrap().resize(nsz as usize, 0);
			}
		}
		self.count = self.pos;
		let pos = self.pos;
		let mut buf = self.buf.take().unwrap();
		let blen = buf.len() as i32;
		let r = match self.in_.as_mut() {
			Some(i) => i.read_byte_arr_int_int(&mut buf, pos, blen - pos),
			None => Err(io_exception("Stream closed")),
		};
		self.buf = Some(buf);
		let n = r?;
		if n > 0 {
			self.count = n + pos;
		}
		Ok(())
	}

	fn read1(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		let mut avail = self.count - self.pos;
		if avail <= 0 {
			let blen = self.buf.as_ref().map_or(0, |b| b.len() as i32);
			if len >= blen && self.markpos < 0 {
				return self.in_if_open()?.read_byte_arr_int_int(b, off, len);
			}
			self.fill()?;
			avail = self.count - self.pos;
			if avail <= 0 {
				return Ok(-1);
			}
		}
		let cnt = avail.min(len);
		let (p, o) = (self.pos as usize, off as usize);
		b[o..o + cnt as usize].copy_from_slice(&self.buf.as_ref().unwrap()[p..p + cnt as usize]);
		self.pos += cnt;
		Ok(cnt)
	}
}

impl<'a> InputStream for BufferedInputStream<'a> {
	fn read(&mut self) -> JResult<i32> {
		self.ensure_open()?;
		if self.pos >= self.count {
			self.fill()?;
			if self.pos >= self.count {
				return Ok(-1);
			}
		}
		let b = self.buf.as_ref().unwrap()[self.pos as usize] as i32 & 0xff;
		self.pos += 1;
		Ok(b)
	}

	fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		self.ensure_open()?;
		let end = off.wrapping_add(len);
		if (off | len | end | (b.len() as i32).wrapping_sub(end)) < 0 {
			throw(JavaThrowable::without_message(&INDEX_OUT_OF_BOUNDS_EXCEPTION));
		} else if len == 0 {
			return Ok(0);
		}
		let mut n = 0;
		loop {
			let nread = self.read1(b, off + n, len - n)?;
			if nread <= 0 {
				return Ok(if n == 0 { nread } else { n });
			}
			n += nread;
			if n >= len {
				return Ok(n);
			}
			// if not closed but no bytes available, return
			match self.in_.as_mut() {
				Some(i) => {
					if i.available()? <= 0 {
						return Ok(n);
					}
				}
				None => {}
			}
		}
	}

	fn skip(&mut self, n: i64) -> JResult<i64> {
		self.ensure_open()?;
		if n <= 0 {
			return Ok(0);
		}
		let mut avail = (self.count - self.pos) as i64;
		if avail <= 0 {
			// If no mark position set then don't keep in buffer
			if self.markpos < 0 {
				return self.in_if_open()?.skip(n);
			}
			// Fill in buffer to save bytes for reset
			self.fill()?;
			avail = (self.count - self.pos) as i64;
			if avail <= 0 {
				return Ok(0);
			}
		}
		let skipped = avail.min(n);
		self.pos += skipped as i32;
		Ok(skipped)
	}

	fn available(&mut self) -> JResult<i32> {
		let n = self.count - self.pos;
		let avail = self.in_if_open()?.available()?;
		Ok(if n > i32::MAX - avail { i32::MAX } else { n + avail })
	}

	fn mark(&mut self, read_limit: i32) {
		self.marklimit = read_limit;
		self.markpos = self.pos;
	}

	fn reset(&mut self) -> JResult<()> {
		self.ensure_open()?;
		if self.markpos < 0 {
			return Err(io_exception("Resetting to invalid mark"));
		}
		self.pos = self.markpos;
		Ok(())
	}

	fn mark_supported(&self) -> bool {
		true
	}

	fn close(&mut self) -> JResult<()> {
		if self.buf.take().is_some() {
			if let Some(mut input) = self.in_.take() {
				return input.close();
			}
		}
		Ok(())
	}

	fn class_name(&self) -> &'static str {
		"java.io.BufferedInputStream"
	}
}

// ---------------------------------------------------------------------------------------------
// DataInput / DataInputStream
// ---------------------------------------------------------------------------------------------

/// `java.io.DataInput` (big-endian).
pub trait DataInput {
	fn read_fully_byte_arr(&mut self, b: &mut [i8]) -> JResult<()>;
	fn read_fully_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<()>;
	fn skip_bytes(&mut self, n: i32) -> JResult<i32>;
	fn read_boolean(&mut self) -> JResult<bool>;
	fn read_byte(&mut self) -> JResult<i8>;
	fn read_unsigned_byte(&mut self) -> JResult<i32>;
	fn read_short(&mut self) -> JResult<i16>;
	fn read_unsigned_short(&mut self) -> JResult<i32>;
	fn read_char(&mut self) -> JResult<u16>;
	fn read_int(&mut self) -> JResult<i32>;
	fn read_long(&mut self) -> JResult<i64>;
	fn read_float(&mut self) -> JResult<f32>;
	fn read_double(&mut self) -> JResult<f64>;
	/// `readLine()`: `None` (Java null) at end of input.
	fn read_line(&mut self) -> JResult<Option<JStr>>;
	fn read_utf(&mut self) -> JResult<JStr>;
}

/// `java.io.DataInputStream`. `readLine` may wrap the stream in a one-byte
/// `PushbackInputStream` (as the JDK does), after which `markSupported()` is false and
/// `reset()` throws.
pub struct DataInputStream<'a> {
	in_: Box<dyn InputStream + 'a>,
	/// `Some(..)` once `in` was replaced by `new PushbackInputStream(in)`; holds the pushed-back
	/// byte (`None` inside = empty buffer).
	pushback: Option<Option<i32>>,
	pushback_closed: bool,
}

impl<'a> DataInputStream<'a> {
	/// `new DataInputStream(InputStream in)`.
	pub fn new(in_: Box<dyn InputStream + 'a>) -> DataInputStream<'a> {
		DataInputStream { in_, pushback: None, pushback_closed: false }
	}

	fn pb_ensure_open(&self) -> JResult<()> {
		if self.pushback_closed {
			return Err(io_exception("Stream closed"));
		}
		Ok(())
	}

	/// `in.read()`
	fn in_read(&mut self) -> JResult<i32> {
		match &mut self.pushback {
			None => self.in_.read(),
			Some(slot) => {
				if self.pushback_closed {
					return Err(io_exception("Stream closed"));
				}
				match slot.take() {
					Some(b) => Ok(b),
					None => self.in_.read(),
				}
			}
		}
	}

	/// `in.read(b, off, len)`
	fn in_read_arr(&mut self, b: &mut [i8], mut off: i32, mut len: i32) -> JResult<i32> {
		if self.pushback.is_none() {
			return self.in_.read_byte_arr_int_int(b, off, len);
		}
		self.pb_ensure_open()?;
		check_from_index_size(off, len, b.len() as i32);
		if len == 0 {
			return Ok(0);
		}
		let mut avail = 0;
		if let Some(Some(pb)) = self.pushback {
			b[off as usize] = pb as i8;
			self.pushback = Some(None);
			avail = 1;
			off += 1;
			len -= 1;
		}
		if len > 0 {
			let r = self.in_.read_byte_arr_int_int(b, off, len)?;
			if r == -1 {
				return Ok(if avail == 0 { -1 } else { avail });
			}
			return Ok(avail + r);
		}
		Ok(avail)
	}

	/// `in.skip(n)`
	fn in_skip(&mut self, mut n: i64) -> JResult<i64> {
		if self.pushback.is_none() {
			return self.in_.skip(n);
		}
		self.pb_ensure_open()?;
		if n <= 0 {
			return Ok(0);
		}
		let mut pskip: i64 = 0;
		if let Some(Some(_)) = self.pushback {
			self.pushback = Some(None);
			pskip = 1;
			n -= 1;
		}
		if n > 0 {
			pskip += self.in_.skip(n)?;
		}
		Ok(pskip)
	}

	fn read_buf(&mut self, n: usize) -> JResult<[u8; 8]> {
		let mut b = [0i8; 8];
		self.read_fully_byte_arr_int_int(&mut b, 0, n as i32)?;
		let mut r = [0u8; 8];
		for i in 0..n {
			r[i] = b[i] as u8;
		}
		Ok(r)
	}

	fn eof() -> JavaThrowable {
		JavaThrowable::without_message(&EOF_EXCEPTION)
	}

	pub fn read_fully_byte_arr(&mut self, b: &mut [i8]) -> JResult<()> {
		let len = b.len() as i32;
		self.read_fully_byte_arr_int_int(b, 0, len)
	}

	/// `readFully(b, off, len)`: bounds-checked (unchecked IOOBE); EOFException at end.
	pub fn read_fully_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<()> {
		check_from_index_size(off, len, b.len() as i32);
		let mut n = 0;
		while n < len {
			let count = self.in_read_arr(b, off + n, len - n)?;
			if count < 0 {
				return Err(Self::eof());
			}
			n += count;
		}
		Ok(())
	}

	pub fn skip_bytes(&mut self, n: i32) -> JResult<i32> {
		let mut total: i32 = 0;
		while total < n {
			let cur = self.in_skip((n - total) as i64)? as i32;
			if cur <= 0 {
				break;
			}
			total += cur;
		}
		Ok(total)
	}

	pub fn read_boolean(&mut self) -> JResult<bool> {
		let ch = self.in_read()?;
		if ch < 0 {
			return Err(Self::eof());
		}
		Ok(ch != 0)
	}

	pub fn read_byte(&mut self) -> JResult<i8> {
		let ch = self.in_read()?;
		if ch < 0 {
			return Err(Self::eof());
		}
		Ok(ch as i8)
	}

	pub fn read_unsigned_byte(&mut self) -> JResult<i32> {
		let ch = self.in_read()?;
		if ch < 0 {
			return Err(Self::eof());
		}
		Ok(ch)
	}

	pub fn read_short(&mut self) -> JResult<i16> {
		let b = self.read_buf(2)?;
		Ok(i16::from_be_bytes([b[0], b[1]]))
	}

	pub fn read_unsigned_short(&mut self) -> JResult<i32> {
		let b = self.read_buf(2)?;
		Ok(u16::from_be_bytes([b[0], b[1]]) as i32)
	}

	pub fn read_char(&mut self) -> JResult<u16> {
		let b = self.read_buf(2)?;
		Ok(u16::from_be_bytes([b[0], b[1]]))
	}

	pub fn read_int(&mut self) -> JResult<i32> {
		let b = self.read_buf(4)?;
		Ok(i32::from_be_bytes([b[0], b[1], b[2], b[3]]))
	}

	pub fn read_long(&mut self) -> JResult<i64> {
		let b = self.read_buf(8)?;
		Ok(i64::from_be_bytes(b))
	}

	pub fn read_float(&mut self) -> JResult<f32> {
		Ok(f32::from_bits(self.read_int()? as u32))
	}

	pub fn read_double(&mut self) -> JResult<f64> {
		Ok(f64::from_bits(self.read_long()? as u64))
	}

	/// Deprecated `readLine()`: bytes as Latin-1 chars up to `\n`, `\r` or `\r\n`.
	pub fn read_line(&mut self) -> JResult<Option<JStr>> {
		let mut buf: Vec<u16> = Vec::new();
		let mut c;
		loop {
			c = self.in_read()?;
			if c == -1 || c == '\n' as i32 {
				break;
			}
			if c == '\r' as i32 {
				let c2 = self.in_read()?;
				if c2 != '\n' as i32 && c2 != -1 {
					// if (!(in instanceof PushbackInputStream)) this.in = new PushbackInputStream(in);
					// ((PushbackInputStream)in).unread(c2);
					self.pushback = Some(Some(c2 & 0xff));
				}
				break;
			}
			buf.push(c as u16);
		}
		if c == -1 && buf.is_empty() {
			return Ok(None);
		}
		Ok(Some(JStr::from_utf16(&buf)))
	}

	/// `readUTF()`: modified UTF-8 with a 2-byte length prefix.
	pub fn read_utf(&mut self) -> JResult<JStr> {
		let utflen = self.read_unsigned_short()?;
		let mut bytearr = vec![0i8; utflen as usize];
		self.read_fully_byte_arr_int_int(&mut bytearr, 0, utflen)?;
		decode_modified_utf8(&bytearr)
	}
}

/// Body of `DataInputStream.readUTF(DataInput)` after the length prefix.
fn decode_modified_utf8(bytearr: &[i8]) -> JResult<JStr> {
	let utflen = bytearr.len();
	let mut chararr: Vec<u16> = Vec::with_capacity(utflen);
	let mut count = 0usize;
	let fmt_err = |m: String| JavaThrowable::new(&UTF_DATA_FORMAT_EXCEPTION, m);
	while count < utflen {
		let c = bytearr[count] as i32 & 0xff;
		if c > 127 {
			break;
		}
		count += 1;
		chararr.push(c as u16);
	}
	while count < utflen {
		let c = bytearr[count] as i32 & 0xff;
		match c >> 4 {
			0..=7 => {
				count += 1;
				chararr.push(c as u16);
			}
			12 | 13 => {
				count += 2;
				if count > utflen {
					return Err(fmt_err("malformed input: partial character at end".to_string()));
				}
				let char2 = bytearr[count - 1] as i32;
				if (char2 & 0xC0) != 0x80 {
					return Err(fmt_err(format!("malformed input around byte {}", count)));
				}
				chararr.push((((c & 0x1F) << 6) | (char2 & 0x3F)) as u16);
			}
			14 => {
				count += 3;
				if count > utflen {
					return Err(fmt_err("malformed input: partial character at end".to_string()));
				}
				let char2 = bytearr[count - 2] as i32;
				let char3 = bytearr[count - 1] as i32;
				if (char2 & 0xC0) != 0x80 || (char3 & 0xC0) != 0x80 {
					return Err(fmt_err(format!("malformed input around byte {}", count - 1)));
				}
				chararr.push((((c & 0x0F) << 12) | ((char2 & 0x3F) << 6) | (char3 & 0x3F)) as u16);
			}
			_ => {
				return Err(fmt_err(format!("malformed input around byte {}", count)));
			}
		}
	}
	Ok(JStr::from_utf16(&chararr))
}

impl<'a> DataInput for DataInputStream<'a> {
	fn read_fully_byte_arr(&mut self, b: &mut [i8]) -> JResult<()> {
		DataInputStream::read_fully_byte_arr(self, b)
	}
	fn read_fully_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<()> {
		DataInputStream::read_fully_byte_arr_int_int(self, b, off, len)
	}
	fn skip_bytes(&mut self, n: i32) -> JResult<i32> {
		DataInputStream::skip_bytes(self, n)
	}
	fn read_boolean(&mut self) -> JResult<bool> {
		DataInputStream::read_boolean(self)
	}
	fn read_byte(&mut self) -> JResult<i8> {
		DataInputStream::read_byte(self)
	}
	fn read_unsigned_byte(&mut self) -> JResult<i32> {
		DataInputStream::read_unsigned_byte(self)
	}
	fn read_short(&mut self) -> JResult<i16> {
		DataInputStream::read_short(self)
	}
	fn read_unsigned_short(&mut self) -> JResult<i32> {
		DataInputStream::read_unsigned_short(self)
	}
	fn read_char(&mut self) -> JResult<u16> {
		DataInputStream::read_char(self)
	}
	fn read_int(&mut self) -> JResult<i32> {
		DataInputStream::read_int(self)
	}
	fn read_long(&mut self) -> JResult<i64> {
		DataInputStream::read_long(self)
	}
	fn read_float(&mut self) -> JResult<f32> {
		DataInputStream::read_float(self)
	}
	fn read_double(&mut self) -> JResult<f64> {
		DataInputStream::read_double(self)
	}
	fn read_line(&mut self) -> JResult<Option<JStr>> {
		DataInputStream::read_line(self)
	}
	fn read_utf(&mut self) -> JResult<JStr> {
		DataInputStream::read_utf(self)
	}
}

impl<'a> InputStream for DataInputStream<'a> {
	fn read(&mut self) -> JResult<i32> {
		self.in_read()
	}
	fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		self.in_read_arr(b, off, len)
	}
	fn skip(&mut self, n: i64) -> JResult<i64> {
		self.in_skip(n)
	}
	fn available(&mut self) -> JResult<i32> {
		if self.pushback.is_none() {
			return self.in_.available();
		}
		self.pb_ensure_open()?;
		let n = if let Some(Some(_)) = self.pushback { 1 } else { 0 };
		let avail = self.in_.available()?;
		Ok(if n > i32::MAX - avail { i32::MAX } else { n + avail })
	}
	fn close(&mut self) -> JResult<()> {
		if self.pushback.is_some() {
			if self.pushback_closed {
				return Ok(());
			}
			self.pushback_closed = true;
			self.pushback = Some(None);
		}
		self.in_.close()
	}
	fn mark(&mut self, read_limit: i32) {
		if self.pushback.is_none() {
			self.in_.mark(read_limit)
		}
	}
	fn reset(&mut self) -> JResult<()> {
		if self.pushback.is_none() {
			return self.in_.reset();
		}
		Err(io_exception("mark/reset not supported"))
	}
	fn mark_supported(&self) -> bool {
		self.pushback.is_none() && self.in_.mark_supported()
	}
	fn class_name(&self) -> &'static str {
		"java.io.DataInputStream"
	}
}

// ---------------------------------------------------------------------------------------------
// OutputStream
// ---------------------------------------------------------------------------------------------

/// `java.io.OutputStream`. Implementors provide `write(int)`; defaults are the JDK bodies.
pub trait OutputStream {
	/// `void write(int b)`: writes the low 8 bits.
	fn write(&mut self, b: i32) -> JResult<()>;

	/// `void write(byte[] b)`: `write(b, 0, b.length)`.
	fn write_byte_arr(&mut self, b: &[i8]) -> JResult<()> {
		let len = b.len() as i32;
		self.write_byte_arr_int_int(b, 0, len)
	}

	/// `void write(byte[] b, int off, int len)`: bounds-checked (unchecked IOOBE).
	fn write_byte_arr_int_int(&mut self, b: &[i8], off: i32, len: i32) -> JResult<()> {
		check_from_index_size(off, len, b.len() as i32);
		for i in 0..len {
			self.write(b[(off + i) as usize] as i32)?;
		}
		Ok(())
	}

	fn flush(&mut self) -> JResult<()> {
		Ok(())
	}

	fn close(&mut self) -> JResult<()> {
		Ok(())
	}
}

macro_rules! forward_output_stream {
	() => {
		fn write(&mut self, b: i32) -> JResult<()> {
			(**self).write(b)
		}
		fn write_byte_arr(&mut self, b: &[i8]) -> JResult<()> {
			(**self).write_byte_arr(b)
		}
		fn write_byte_arr_int_int(&mut self, b: &[i8], off: i32, len: i32) -> JResult<()> {
			(**self).write_byte_arr_int_int(b, off, len)
		}
		fn flush(&mut self) -> JResult<()> {
			(**self).flush()
		}
		fn close(&mut self) -> JResult<()> {
			(**self).close()
		}
	};
}

impl<T: OutputStream + ?Sized> OutputStream for Box<T> {
	forward_output_stream!();
}

impl<T: OutputStream + ?Sized> OutputStream for &mut T {
	forward_output_stream!();
}

// ---------------------------------------------------------------------------------------------
// ByteArrayOutputStream
// ---------------------------------------------------------------------------------------------

/// `java.io.ByteArrayOutputStream`. Inherent `write`/`write_byte_arr_int_int` declare no checked
/// exception (as in Java); the `OutputStream` impl wraps them in `Ok`.
#[derive(Default)]
pub struct ByteArrayOutputStream {
	buf: Vec<i8>,
}

impl ByteArrayOutputStream {
	/// `new ByteArrayOutputStream()`.
	pub fn new() -> ByteArrayOutputStream {
		ByteArrayOutputStream { buf: Vec::with_capacity(32) }
	}

	/// `new ByteArrayOutputStream(int size)`: `size < 0` →
	/// IllegalArgumentException("Negative initial size: " + size).
	pub fn new_int(size: i32) -> ByteArrayOutputStream {
		if size < 0 {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, format!("Negative initial size: {}", size)));
		}
		ByteArrayOutputStream { buf: Vec::with_capacity(size as usize) }
	}

	pub fn write(&mut self, b: i32) {
		self.buf.push(b as i8);
	}

	pub fn write_byte_arr_int_int(&mut self, b: &[i8], off: i32, len: i32) {
		check_from_index_size(off, len, b.len() as i32);
		self.buf.extend_from_slice(&b[off as usize..(off + len) as usize]);
	}

	/// `write(byte[] b)` (inherited from `OutputStream`, declares IOException).
	pub fn write_byte_arr(&mut self, b: &[i8]) -> JResult<()> {
		self.write_bytes(b);
		Ok(())
	}

	/// `writeBytes(byte[] b)`.
	pub fn write_bytes(&mut self, b: &[i8]) {
		self.buf.extend_from_slice(b);
	}

	/// `writeTo(OutputStream out)`.
	pub fn write_to(&self, out: &mut dyn OutputStream) -> JResult<()> {
		let len = self.buf.len() as i32;
		out.write_byte_arr_int_int(&self.buf, 0, len)
	}

	pub fn reset(&mut self) {
		self.buf.clear();
	}

	pub fn to_byte_array(&self) -> Vec<i8> {
		self.buf.clone()
	}

	pub fn size(&self) -> i32 {
		self.buf.len() as i32
	}

	/// `toString()`: decoded with the default charset (UTF-8), malformed input → U+FFFD.
	pub fn to_jstring(&self) -> JStr {
		new_string(&self.buf, Charset::UTF_8)
	}

	/// `toString(Charset)`.
	pub fn to_string_charset(&self, charset: Charset) -> JStr {
		new_string(&self.buf, charset)
	}

	/// `close()`: no effect (declares IOException).
	pub fn close(&mut self) -> JResult<()> {
		Ok(())
	}
}

impl OutputStream for ByteArrayOutputStream {
	fn write(&mut self, b: i32) -> JResult<()> {
		ByteArrayOutputStream::write(self, b);
		Ok(())
	}
	fn write_byte_arr_int_int(&mut self, b: &[i8], off: i32, len: i32) -> JResult<()> {
		ByteArrayOutputStream::write_byte_arr_int_int(self, b, off, len);
		Ok(())
	}
	fn close(&mut self) -> JResult<()> {
		Ok(())
	}
}

// ---------------------------------------------------------------------------------------------
// DataOutputStream
// ---------------------------------------------------------------------------------------------

/// `java.io.DataOutputStream` (big-endian). Owns the wrapped stream; Java code that keeps using
/// the wrapped stream (`bout.toByteArray()` while `data` is open) reaches it with `get_ref()`.
pub struct DataOutputStream<O: OutputStream> {
	out: O,
	written: i32,
	closed: bool,
}

impl<O: OutputStream> DataOutputStream<O> {
	/// `new DataOutputStream(OutputStream out)`.
	pub fn new(out: O) -> DataOutputStream<O> {
		DataOutputStream { out, written: 0, closed: false }
	}

	pub fn get_ref(&self) -> &O {
		&self.out
	}

	pub fn get_mut(&mut self) -> &mut O {
		&mut self.out
	}

	pub fn into_inner(self) -> O {
		self.out
	}

	fn inc_count(&mut self, value: i32) {
		let temp = self.written.wrapping_add(value);
		self.written = if temp < 0 { i32::MAX } else { temp };
	}

	pub fn write(&mut self, b: i32) -> JResult<()> {
		self.out.write(b)?;
		self.inc_count(1);
		Ok(())
	}

	pub fn write_byte_arr(&mut self, b: &[i8]) -> JResult<()> {
		let len = b.len() as i32;
		self.write_byte_arr_int_int(b, 0, len)
	}

	pub fn write_byte_arr_int_int(&mut self, b: &[i8], off: i32, len: i32) -> JResult<()> {
		self.out.write_byte_arr_int_int(b, off, len)?;
		self.inc_count(len);
		Ok(())
	}

	fn write_raw(&mut self, bytes: &[u8]) -> JResult<()> {
		let b: Vec<i8> = bytes.iter().map(|&x| x as i8).collect();
		self.out.write_byte_arr_int_int(&b, 0, b.len() as i32)?;
		self.inc_count(b.len() as i32);
		Ok(())
	}

	pub fn flush(&mut self) -> JResult<()> {
		self.out.flush()
	}

	pub fn write_boolean(&mut self, v: bool) -> JResult<()> {
		self.write(if v { 1 } else { 0 })
	}

	pub fn write_byte(&mut self, v: i32) -> JResult<()> {
		self.write(v)
	}

	pub fn write_short(&mut self, v: i32) -> JResult<()> {
		self.write_raw(&(v as u16).to_be_bytes())
	}

	pub fn write_char(&mut self, v: i32) -> JResult<()> {
		self.write_raw(&(v as u16).to_be_bytes())
	}

	pub fn write_int(&mut self, v: i32) -> JResult<()> {
		self.write_raw(&v.to_be_bytes())
	}

	pub fn write_long(&mut self, v: i64) -> JResult<()> {
		self.write_raw(&v.to_be_bytes())
	}

	/// `writeFloat`: `writeInt(Float.floatToIntBits(v))` (NaN canonicalized).
	pub fn write_float(&mut self, v: f32) -> JResult<()> {
		let bits = if v.is_nan() { 0x7fc0_0000u32 } else { v.to_bits() };
		self.write_int(bits as i32)
	}

	/// `writeDouble`: `writeLong(Double.doubleToLongBits(v))` (NaN canonicalized).
	pub fn write_double(&mut self, v: f64) -> JResult<()> {
		let bits = if v.is_nan() { 0x7ff8_0000_0000_0000u64 } else { v.to_bits() };
		self.write_long(bits as i64)
	}

	/// `writeBytes(String s)`: the low byte of each char.
	pub fn write_bytes(&mut self, s: &JStr) -> JResult<()> {
		let b: Vec<u8> = s.as_utf16().iter().map(|&c| c as u8).collect();
		self.write_raw(&b)
	}

	/// `writeChars(String s)`.
	pub fn write_chars(&mut self, s: &JStr) -> JResult<()> {
		let b: Vec<u8> = s.as_utf16().iter().flat_map(|c| c.to_be_bytes()).collect();
		self.write_raw(&b)
	}

	/// `size()`: bytes written so far (saturates at `Integer.MAX_VALUE`).
	pub fn size(&self) -> i32 {
		self.written
	}

	/// `FilterOutputStream.close()`: once only; flush, then close the wrapped stream even if flush
	/// failed (the flush exception wins).
	pub fn close(&mut self) -> JResult<()> {
		if self.closed {
			return Ok(());
		}
		self.closed = true;
		let flushed = self.out.flush();
		let closed = self.out.close();
		flushed?;
		closed
	}
}

impl<O: OutputStream> OutputStream for DataOutputStream<O> {
	fn write(&mut self, b: i32) -> JResult<()> {
		DataOutputStream::write(self, b)
	}
	fn write_byte_arr(&mut self, b: &[i8]) -> JResult<()> {
		DataOutputStream::write_byte_arr(self, b)
	}
	fn write_byte_arr_int_int(&mut self, b: &[i8], off: i32, len: i32) -> JResult<()> {
		DataOutputStream::write_byte_arr_int_int(self, b, off, len)
	}
	fn flush(&mut self) -> JResult<()> {
		DataOutputStream::flush(self)
	}
	fn close(&mut self) -> JResult<()> {
		DataOutputStream::close(self)
	}
}

// ---------------------------------------------------------------------------------------------
// BufferedOutputStream
// ---------------------------------------------------------------------------------------------

/// `java.io.BufferedOutputStream` (fixed buffer, default 8192 bytes; flush points as in the JDK).
pub struct BufferedOutputStream<O: OutputStream> {
	out: O,
	buf: Vec<u8>,
	cap: usize,
	/// `FilterOutputStream.closed`.
	closed: bool,
}

impl<O: OutputStream> BufferedOutputStream<O> {
	/// `new BufferedOutputStream(OutputStream out)`.
	pub fn new(out: O) -> BufferedOutputStream<O> {
		BufferedOutputStream::new_int(out, 8192)
	}

	/// `new BufferedOutputStream(OutputStream out, int size)`: `size <= 0` →
	/// IllegalArgumentException("Buffer size <= 0").
	pub fn new_int(out: O, size: i32) -> BufferedOutputStream<O> {
		if size <= 0 {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "Buffer size <= 0"));
		}
		BufferedOutputStream { out, buf: Vec::with_capacity(size as usize), cap: size as usize, closed: false }
	}

	pub fn get_ref(&self) -> &O {
		&self.out
	}

	pub fn get_mut(&mut self) -> &mut O {
		&mut self.out
	}

	fn flush_buffer(&mut self) -> JResult<()> {
		if !self.buf.is_empty() {
			// JDK: `out.write(buf, 0, count); count = 0;` -- a failed write keeps the buffered bytes.
			let b: Vec<i8> = self.buf.iter().map(|&x| x as i8).collect();
			self.out.write_byte_arr_int_int(&b, 0, b.len() as i32)?;
			self.buf.clear();
		}
		Ok(())
	}
}

impl<O: OutputStream> OutputStream for BufferedOutputStream<O> {
	fn write(&mut self, b: i32) -> JResult<()> {
		if self.buf.len() >= self.cap {
			self.flush_buffer()?;
		}
		self.buf.push(b as u8);
		Ok(())
	}

	fn write_byte_arr_int_int(&mut self, b: &[i8], off: i32, len: i32) -> JResult<()> {
		if len as usize >= self.cap && len >= 0 {
			// Large write: flush the buffer and write directly (bounds checked by `out`).
			self.flush_buffer()?;
			return self.out.write_byte_arr_int_int(b, off, len);
		}
		check_from_index_size(off, len, b.len() as i32);
		if len as usize > self.cap - self.buf.len() {
			self.flush_buffer()?;
		}
		self.buf.extend(b[off as usize..(off + len) as usize].iter().map(|&x| x as u8));
		Ok(())
	}

	fn flush(&mut self) -> JResult<()> {
		self.flush_buffer()?;
		self.out.flush()
	}

	/// `FilterOutputStream.close()`: once only; flush, then close `out` even if the flush failed
	/// (the flush exception wins).
	fn close(&mut self) -> JResult<()> {
		if self.closed {
			return Ok(());
		}
		self.closed = true;
		let flushed = OutputStream::flush(self);
		let closed = self.out.close();
		flushed?;
		closed
	}
}

impl<O: OutputStream> Closeable for BufferedOutputStream<O> {
	fn close(&mut self) -> JResult<()> {
		OutputStream::close(self)
	}
}

// ---------------------------------------------------------------------------------------------
// FileOutputStream
// ---------------------------------------------------------------------------------------------

/// `java.io.FileOutputStream`: `new FileOutputStream(File[, append])` opens (creates, truncates
/// unless appending) the file; writes go straight to the OS file; `close()` is idempotent and later
/// writes throw IOException("Stream Closed").
pub struct FileOutputStream {
	file: Option<fs::File>,
}

impl FileOutputStream {
	/// `new FileOutputStream(File file)`.
	pub fn new(file: &File) -> JResult<FileOutputStream> {
		FileOutputStream::new_file_boolean(file, false)
	}

	/// `new FileOutputStream(String name)`.
	pub fn new_string(name: &JStr) -> JResult<FileOutputStream> {
		FileOutputStream::new_file_boolean(&File::new(name), false)
	}

	/// `new FileOutputStream(File file, boolean append)`: invalid path →
	/// FileNotFoundException("Invalid file path"); open failure / directory →
	/// FileNotFoundException("<path> (<reason>)").
	pub fn new_file_boolean(file: &File, append: bool) -> JResult<FileOutputStream> {
		let Some(path) = file.os_path() else {
			return Err(JavaThrowable::new(&FILE_NOT_FOUND_EXCEPTION, "Invalid file path".to_string()));
		};
		let not_found = |reason: &str| {
			JavaThrowable::new(&FILE_NOT_FOUND_EXCEPTION, format!("{} ({})", file.get_path(), reason))
		};
		if path.is_dir() {
			return Err(not_found("Is a directory"));
		}
		let mut opts = fs::OpenOptions::new();
		opts.write(true).create(true);
		if append {
			opts.append(true);
		} else {
			opts.truncate(true);
		}
		match opts.open(&path) {
			Ok(f) => Ok(FileOutputStream { file: Some(f) }),
			Err(e) => Err(not_found(&std_error_message(&e))),
		}
	}

	fn file(&mut self) -> JResult<&mut fs::File> {
		self.file.as_mut().ok_or_else(|| io_exception("Stream Closed"))
	}
}

impl OutputStream for FileOutputStream {
	fn write(&mut self, b: i32) -> JResult<()> {
		use std::io::Write;
		self.file()?.write_all(&[b as u8]).map_err(from_std)
	}

	fn write_byte_arr_int_int(&mut self, b: &[i8], off: i32, len: i32) -> JResult<()> {
		use std::io::Write;
		check_from_index_size(off, len, b.len() as i32);
		let f = self.file()?;
		let tmp: Vec<u8> = b[off as usize..(off + len) as usize].iter().map(|&x| x as u8).collect();
		f.write_all(&tmp).map_err(from_std)
	}

	fn close(&mut self) -> JResult<()> {
		self.file = None;
		Ok(())
	}
}

impl Closeable for FileOutputStream {
	fn close(&mut self) -> JResult<()> {
		OutputStream::close(self)
	}
}

// ---------------------------------------------------------------------------------------------
// BufferedReader
// ---------------------------------------------------------------------------------------------

/// `java.io.BufferedReader` over decoded text (`new BufferedReader(new StringReader(s))` or
/// `new BufferedReader(new InputStreamReader(in, cs))`).
///
/// The stream form decodes the whole input on the first read (Java decodes in 8192-char
/// chunks, so an `IOException` from the stream can surface at a later `readLine` in Java).
pub struct BufferedReader<'a> {
	in_: Option<Box<dyn InputStream + 'a>>,
	charset: Charset,
	decoded: bool,
	text: Vec<u16>,
	pos: usize,
	skip_lf: bool,
	closed: bool,
	/// `markedChar` (None = unmarked; Java's INVALIDATED state is detected in `reset` by
	/// comparing the distance read against `read_ahead_limit`).
	mark_pos: Option<usize>,
	/// `markedSkipLF`.
	marked_skip_lf: bool,
	/// `readAheadLimit`.
	read_ahead_limit: usize,
}

impl<'a> BufferedReader<'a> {
	/// `new BufferedReader(new StringReader(text))`.
	pub fn from_jstr(text: &JStr) -> BufferedReader<'static> {
		BufferedReader {
			in_: None,
			charset: Charset::UTF_8,
			decoded: true,
			text: text.as_utf16().to_vec(),
			pos: 0,
			skip_lf: false,
			closed: false,
			mark_pos: None,
			marked_skip_lf: false,
			read_ahead_limit: 0,
		}
	}

	/// `new BufferedReader(new InputStreamReader(in, charset))`: malformed input → U+FFFD.
	pub fn new_input_stream_reader(in_: Box<dyn InputStream + 'a>, charset: Charset) -> BufferedReader<'a> {
		BufferedReader {
			in_: Some(in_),
			charset,
			decoded: false,
			text: Vec::new(),
			pos: 0,
			skip_lf: false,
			closed: false,
			mark_pos: None,
			marked_skip_lf: false,
			read_ahead_limit: 0,
		}
	}

	/// `ensureOpen()`.
	fn ensure_open(&self) -> JResult<()> {
		if self.closed {
			return Err(io_exception("Stream closed"));
		}
		Ok(())
	}

	fn fill(&mut self) -> JResult<()> {
		self.ensure_open()?;
		if !self.decoded {
			let bytes = self.in_.as_mut().expect("stream reader without stream").read_all_bytes()?;
			self.text = new_string(&bytes, self.charset).as_utf16().to_vec();
			self.decoded = true;
		}
		Ok(())
	}

	/// `readLine()`: a line ends at `\n`, `\r` or `\r\n`; `None` at end of input.
	pub fn read_line(&mut self) -> JResult<Option<JStr>> {
		self.fill()?;
		if self.skip_lf {
			self.skip_lf = false;
			if self.pos < self.text.len() && self.text[self.pos] == b'\n' as u16 {
				self.pos += 1;
			}
		}
		if self.pos >= self.text.len() {
			return Ok(None);
		}
		let start = self.pos;
		while self.pos < self.text.len() {
			let c = self.text[self.pos];
			if c == b'\n' as u16 || c == b'\r' as u16 {
				let line = JStr::from_utf16(&self.text[start..self.pos]);
				self.pos += 1;
				if c == b'\r' as u16 {
					self.skip_lf = true;
				}
				return Ok(Some(line));
			}
			self.pos += 1;
		}
		Ok(Some(JStr::from_utf16(&self.text[start..])))
	}

	/// `read(char[] cbuf, int off, int len)`: `Objects.checkFromIndexSize` bounds check, 0 for
	/// `len == 0`, -1 at end of input, else up to `len` UTF-16 units (a pending `\n` after a
	/// `\r` ending the previous `readLine` is skipped first).
	pub fn read_char_arr_int_int(&mut self, cbuf: &mut [u16], off: i32, len: i32) -> JResult<i32> {
		self.ensure_open()?;
		check_from_index_size(off, len, cbuf.len() as i32);
		if len == 0 {
			return Ok(0);
		}
		self.fill()?;
		if self.skip_lf {
			self.skip_lf = false;
			if self.pos < self.text.len() && self.text[self.pos] == b'\n' as u16 {
				self.pos += 1;
			}
		}
		if self.pos >= self.text.len() {
			return Ok(-1);
		}
		let n = (len as usize).min(self.text.len() - self.pos);
		let off = off as usize;
		cbuf[off..off + n].copy_from_slice(&self.text[self.pos..self.pos + n]);
		self.pos += n;
		Ok(n as i32)
	}

	/// `markSupported()`.
	pub fn mark_supported(&self) -> bool {
		true
	}

	/// `mark(int readAheadLimit)`: negative limit → IllegalArgumentException (checked before
	/// `ensureOpen`, as in Java).
	pub fn mark(&mut self, read_ahead_limit: i32) -> JResult<()> {
		if read_ahead_limit < 0 {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "Read-ahead limit < 0"));
		}
		self.ensure_open()?;
		self.read_ahead_limit = read_ahead_limit as usize;
		self.mark_pos = Some(self.pos);
		self.marked_skip_lf = self.skip_lf;
		Ok(())
	}

	/// `reset()`: IOException "Stream not marked" without a mark, "Mark invalid" once more than
	/// `readAheadLimit` chars were read past the mark (the whole text is buffered here, so the
	/// invalidation Java performs in `fill()` is checked at reset time).
	pub fn reset(&mut self) -> JResult<()> {
		self.ensure_open()?;
		let mark = match self.mark_pos {
			None => return Err(io_exception("Stream not marked")),
			Some(m) => m,
		};
		if self.pos - mark > self.read_ahead_limit {
			return Err(io_exception("Mark invalid"));
		}
		self.pos = mark;
		self.skip_lf = self.marked_skip_lf;
		Ok(())
	}

	/// `close()`: closes the underlying stream (once).
	pub fn close(&mut self) -> JResult<()> {
		if self.closed {
			return Ok(());
		}
		self.closed = true;
		self.text = Vec::new();
		if let Some(mut in_) = self.in_.take() {
			return in_.close();
		}
		Ok(())
	}
}

// ---------------------------------------------------------------------------------------------
// RandomAccessFile
// ---------------------------------------------------------------------------------------------

/// `java.io.RandomAccessFile` (the read side the port uses). The Java `File` argument is any
/// path; `File` implementors pass their path.
pub struct RandomAccessFile {
	file: Option<fs::File>,
	/// Opened with a "rw*" mode (decides `getChannel()` writability).
	rw: bool,
}

impl RandomAccessFile {
	/// `new RandomAccessFile(File file, String mode)`: illegal mode → IllegalArgumentException;
	/// open failure → FileNotFoundException("<path> (<reason>)").
	pub fn new(path: impl AsRef<Path>, mode: &str) -> JResult<RandomAccessFile> {
		let path = path.as_ref();
		let write = match mode {
			"r" => false,
			"rw" | "rws" | "rwd" => true,
			_ => throw(JavaThrowable::new(
				&ILLEGAL_ARGUMENT_EXCEPTION,
				format!("Illegal mode \"{}\" must be one of \"r\", \"rw\", \"rws\", or \"rwd\"", mode),
			)),
		};
		let not_found = |reason: &str| {
			JavaThrowable::new(&FILE_NOT_FOUND_EXCEPTION, format!("{} ({})", path.display(), reason))
		};
		if path.is_dir() {
			return Err(not_found("Is a directory"));
		}
		let r = fs::OpenOptions::new().read(true).write(write).create(write).open(path);
		match r {
			Ok(f) => Ok(RandomAccessFile { file: Some(f), rw: write }),
			Err(e) => Err(not_found(&std_error_message(&e))),
		}
	}

	fn file(&mut self) -> JResult<&mut fs::File> {
		self.file.as_mut().ok_or_else(|| io_exception("Stream Closed"))
	}

	/// `length()`.
	pub fn length(&mut self) -> JResult<i64> {
		let f = self.file()?;
		Ok(f.metadata().map_err(from_std)?.len() as i64)
	}

	/// `getFilePointer()`.
	pub fn get_file_pointer(&mut self) -> JResult<i64> {
		let f = self.file()?;
		Ok(f.stream_position().map_err(from_std)? as i64)
	}

	/// `seek(long pos)`: negative → IOException("Negative seek offset").
	pub fn seek(&mut self, pos: i64) -> JResult<()> {
		if pos < 0 {
			return Err(io_exception("Negative seek offset"));
		}
		let f = self.file()?;
		f.seek(SeekFrom::Start(pos as u64)).map_err(from_std)?;
		Ok(())
	}

	/// `read()`.
	pub fn read(&mut self) -> JResult<i32> {
		let f = self.file()?;
		let mut b = [0u8; 1];
		loop {
			match f.read(&mut b) {
				Ok(0) => return Ok(-1),
				Ok(_) => return Ok(b[0] as i32),
				Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
				Err(e) => return Err(from_std(e)),
			}
		}
	}

	/// `read(byte[] b, int off, int len)`: bounds-checked (unchecked IOOBE); `0` for `len == 0`.
	pub fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		check_from_index_size(off, len, b.len() as i32);
		if len == 0 {
			return Ok(0);
		}
		let f = self.file()?;
		// PORTING.md 31 c (review of 31 a M3): one `read` straight into `b[off..off+len]`, as Java's
		// native `readBytes` fills the caller's array; no `len`-byte temporary and copy. Same single
		// read call, same count, `-1` at EOF; on error nothing was read (POSIX `read` returns -1).
		let dst = crate::java::nio::as_u8_mut(&mut b[off as usize..off as usize + len as usize]);
		let n = loop {
			match f.read(dst) {
				Ok(n) => break n,
				Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
				Err(e) => return Err(from_std(e)),
			}
		};
		if n == 0 {
			return Ok(-1);
		}
		Ok(n as i32)
	}

	pub fn read_byte_arr(&mut self, b: &mut [i8]) -> JResult<i32> {
		let len = b.len() as i32;
		self.read_byte_arr_int_int(b, 0, len)
	}

	/// `readFully(byte[] b)`.
	pub fn read_fully_byte_arr(&mut self, b: &mut [i8]) -> JResult<()> {
		let len = b.len() as i32;
		self.read_fully_byte_arr_int_int(b, 0, len)
	}

	/// `readFully(byte[] b, int off, int len)`: EOFException at end of file.
	pub fn read_fully_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<()> {
		let mut n = 0;
		loop {
			let count = self.read_byte_arr_int_int(b, off + n, len - n)?;
			if count < 0 {
				return Err(JavaThrowable::without_message(&EOF_EXCEPTION));
			}
			n += count;
			if n >= len {
				break;
			}
		}
		Ok(())
	}

	/// `close()`: idempotent.
	pub fn close(&mut self) -> JResult<()> {
		self.file = None;
		Ok(())
	}

	/// `getChannel()`: a `FileChannel` on the same open file (a duplicated descriptor, so the file
	/// position is shared with this object, as in Java); readable, writable iff opened "rw*".
	/// Divergences (no output effect in jadx, which calls it once on an open file and closes both):
	/// each call returns a new channel instead of Java's cached one; closing the channel does not
	/// close this file or vice versa; on a closed file this throws `IOException("Stream Closed")`
	/// where Java returns an already-closed channel; a failed descriptor dup is an `IOException`.
	pub fn get_channel(&mut self) -> JResult<super::nio::channels::FileChannel> {
		let rw = self.rw;
		let f = self.file()?;
		let dup = f.try_clone().map_err(from_std)?;
		Ok(super::nio::channels::FileChannel::from_std_file(dup, true, rw))
	}
}

impl Closeable for RandomAccessFile {
	fn close(&mut self) -> JResult<()> {
		RandomAccessFile::close(self)
	}
}

// ---------------------------------------------------------------------------------------------
// FileInputStream
// ---------------------------------------------------------------------------------------------

/// `java.io.FileInputStream` (read side): `new FileInputStream(File)` opens the file; reads go to
/// the OS file; `close()` is idempotent and later reads throw IOException("Stream Closed").
pub struct FileInputStream {
	file: Option<fs::File>,
}

impl FileInputStream {
	/// `new FileInputStream(File file)`: invalid path → FileNotFoundException("Invalid file path");
	/// open failure / directory → FileNotFoundException("<path> (<reason>)").
	pub fn new(file: &File) -> JResult<FileInputStream> {
		let Some(path) = file.os_path() else {
			return Err(JavaThrowable::new(&FILE_NOT_FOUND_EXCEPTION, "Invalid file path".to_string()));
		};
		let not_found = |reason: &str| {
			JavaThrowable::new(&FILE_NOT_FOUND_EXCEPTION, format!("{} ({})", file.get_path(), reason))
		};
		if path.is_dir() {
			return Err(not_found("Is a directory"));
		}
		match fs::File::open(&path) {
			Ok(f) => Ok(FileInputStream { file: Some(f) }),
			Err(e) => Err(not_found(&std_error_message(&e))),
		}
	}

	fn file(&mut self) -> JResult<&mut fs::File> {
		self.file.as_mut().ok_or_else(|| io_exception("Stream Closed"))
	}
}

impl InputStream for FileInputStream {
	fn read(&mut self) -> JResult<i32> {
		let f = self.file()?;
		let mut b = [0u8; 1];
		loop {
			match f.read(&mut b) {
				Ok(0) => return Ok(-1),
				Ok(_) => return Ok(b[0] as i32),
				Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
				Err(e) => return Err(from_std(e)),
			}
		}
	}

	fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		check_from_index_size(off, len, b.len() as i32);
		if len == 0 {
			return Ok(0);
		}
		let f = self.file()?;
		let mut tmp = vec![0u8; len as usize];
		let n = loop {
			match f.read(&mut tmp) {
				Ok(n) => break n,
				Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
				Err(e) => return Err(from_std(e)),
			}
		};
		if n == 0 {
			return Ok(-1);
		}
		for i in 0..n {
			b[off as usize + i] = tmp[i] as i8;
		}
		Ok(n as i32)
	}

	/// `skip(n)`: JDK `skip0` seeks (`lseek(fd, n, SEEK_CUR)`) and returns `end - cur`, so it may
	/// go past EOF and a negative `n` moves backwards; a failed seek (before offset 0, or on a
	/// pipe) is an IOException.
	fn skip(&mut self, n: i64) -> JResult<i64> {
		let f = self.file()?;
		let cur = f.stream_position().map_err(from_std)? as i64;
		let end = f.seek(SeekFrom::Current(n)).map_err(from_std)? as i64;
		Ok(end - cur)
	}

	fn available(&mut self) -> JResult<i32> {
		let f = self.file()?;
		let len = f.metadata().map_err(from_std)?.len() as i64;
		let pos = f.stream_position().map_err(from_std)? as i64;
		Ok((len - pos).clamp(0, i32::MAX as i64) as i32)
	}

	fn close(&mut self) -> JResult<()> {
		self.file = None;
		Ok(())
	}

	fn class_name(&self) -> &'static str {
		"java.io.FileInputStream"
	}
}

impl Closeable for FileInputStream {
	fn close(&mut self) -> JResult<()> {
		InputStream::close(self)
	}
}

// ---------------------------------------------------------------------------------------------
// Charsets: new String(bytes, cs) / String.getBytes(cs)
// ---------------------------------------------------------------------------------------------

/// `java.nio.charset.StandardCharsets` members the port uses.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Charset {
	UTF_8,
	UTF_16LE,
	US_ASCII,
}

impl Charset {
	/// `Charset.name()`.
	pub fn name(self) -> &'static str {
		match self {
			Charset::UTF_8 => "UTF-8",
			Charset::UTF_16LE => "UTF-16LE",
			Charset::US_ASCII => "US-ASCII",
		}
	}
}

const REPL: u16 = 0xFFFD;

/// `new String(byte[] bytes, Charset cs)`: malformed input is replaced with U+FFFD exactly as the
/// JDK decoders do.
pub fn new_string(bytes: &[i8], charset: Charset) -> JStr {
	let units = match charset {
		Charset::UTF_8 => decode_utf8(bytes),
		Charset::UTF_16LE => decode_utf16le(bytes),
		Charset::US_ASCII => bytes.iter().map(|&b| if b >= 0 { b as u16 } else { REPL }).collect(),
	};
	JStr::from_utf16(&units)
}

/// `String.getBytes(Charset cs)`: unmappable input (lone surrogates; non-ASCII for US-ASCII) is
/// replaced with the charset's replacement (`?` for UTF-8/US-ASCII, U+FFFD for UTF-16LE).
pub fn get_bytes(s: &JStr, charset: Charset) -> Vec<i8> {
	get_bytes_reserve(s, charset, 0)
}

/// Appends the UTF-8 encoding of `units` to `out`: the bytes of `get_bytes(.., UTF_8)` (a lone
/// surrogate gives `?`), with ASCII runs copied as a whole.
pub fn append_utf8(units: super::jstr::JStrUnits<'_>, out: &mut Vec<u8>) {
	use super::jstr::JStrUnits;
	match units {
		JStrUnits::Latin1(b) if b.is_ascii() => out.extend_from_slice(b),
		JStrUnits::Latin1(b) => {
			let mut rest = b;
			while !rest.is_empty() {
				let ascii = rest.iter().position(|&c| c >= 0x80).unwrap_or(rest.len());
				out.extend_from_slice(&rest[..ascii]);
				rest = &rest[ascii..];
				while let Some((&c, tail)) = rest.split_first().filter(|(c, _)| **c >= 0x80) {
					out.extend_from_slice(&[0xC0 | (c >> 6), 0x80 | (c & 0x3F)]);
					rest = tail;
				}
			}
		}
		JStrUnits::Utf16(u) => {
			let mut rest = u;
			while !rest.is_empty() {
				let ascii = rest.iter().position(|&c| c >= 0x80).unwrap_or(rest.len());
				out.extend(rest[..ascii].iter().map(|&c| c as u8));
				rest = &rest[ascii..];
				let other = rest.iter().position(|&c| c < 0x80).unwrap_or(rest.len());
				for c in char::decode_utf16(rest[..other].iter().copied()) {
					match c {
						Ok(c) => out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
						Err(_) => out.push(b'?'),
					}
				}
				rest = &rest[other..];
			}
		}
	}
}

/// PORTING.md 31 a M2: `get_bytes` whose buffer has room for `extra` more bytes, so a caller that
/// appends a suffix (`PrintWriter.println`'s line separator) does not reallocate and copy the
/// whole encoded string. Same bytes as `get_bytes`.
pub fn get_bytes_reserve(s: &JStr, charset: Charset, extra: usize) -> Vec<i8> {
	// PORTING.md §32 D5: a LATIN1 string encodes from its bytes (no widened copy); same bytes as
	// the unit loop below (a LATIN1 unit is never a surrogate).
	if let super::jstr::JStrUnits::Latin1(b) = s.units() {
		if charset != Charset::UTF_16LE {
			let mut out: Vec<u8> = Vec::with_capacity(b.len() + extra);
			for &c in b {
				if c < 0x80 {
					out.push(c);
				} else if charset == Charset::UTF_8 {
					out.push(0xC0 | (c >> 6));
					out.push(0x80 | (c & 0x3F));
				} else {
					out.push(b'?');
				}
			}
			return out.into_iter().map(|b| b as i8).collect();
		}
	}
	let u = &*s.as_utf16();
	let mut out: Vec<u8> = Vec::with_capacity(u.len() + extra);
	let mut i = 0;
	while i < u.len() {
		let c = u[i];
		i += 1;
		let is_high = (0xD800..0xDC00).contains(&c);
		let is_low = (0xDC00..0xE000).contains(&c);
		let paired = is_high && i < u.len() && (0xDC00..0xE000).contains(&u[i]);
		match charset {
			Charset::UTF_8 => {
				if c < 0x80 {
					out.push(c as u8);
				} else if c < 0x800 {
					out.push(0xC0 | (c >> 6) as u8);
					out.push(0x80 | (c & 0x3F) as u8);
				} else if is_high || is_low {
					if paired {
						let cp = 0x10000 + (((c as u32) - 0xD800) << 10) + ((u[i] as u32) - 0xDC00);
						i += 1;
						out.push(0xF0 | (cp >> 18) as u8);
						out.push(0x80 | ((cp >> 12) & 0x3F) as u8);
						out.push(0x80 | ((cp >> 6) & 0x3F) as u8);
						out.push(0x80 | (cp & 0x3F) as u8);
					} else {
						out.push(b'?');
					}
				} else {
					out.push(0xE0 | (c >> 12) as u8);
					out.push(0x80 | ((c >> 6) & 0x3F) as u8);
					out.push(0x80 | (c & 0x3F) as u8);
				}
			}
			Charset::UTF_16LE => {
				if paired {
					out.extend_from_slice(&c.to_le_bytes());
					out.extend_from_slice(&u[i].to_le_bytes());
					i += 1;
				} else if is_high || is_low {
					out.extend_from_slice(&REPL.to_le_bytes());
				} else {
					out.extend_from_slice(&c.to_le_bytes());
				}
			}
			Charset::US_ASCII => {
				if c < 0x80 {
					out.push(c as u8);
				} else {
					if paired {
						i += 1;
					}
					out.push(b'?');
				}
			}
		}
	}
	out.into_iter().map(|b| b as i8).collect()
}

/// JDK `String.decodeUTF8_UTF16(.., doReplace = true)`.
fn decode_utf8(src: &[i8]) -> Vec<u16> {
	let sl = src.len();
	let mut dst: Vec<u16> = Vec::with_capacity(sl);
	let mut sp = 0usize;
	let not_cont = |b: i32| (b & 0xc0) != 0x80;
	let is_malformed3 = |b1: i32, b2: i32, b3: i32| (b1 == -32 /* 0xe0 */ && (b2 & 0xe0) == 0x80) || not_cont(b2) || not_cont(b3);
	let is_malformed3_2 = |b1: i32, b2: i32| (b1 == -32 && (b2 & 0xe0) == 0x80) || not_cont(b2);
	let is_malformed4 = |b2: i32, b3: i32, b4: i32| not_cont(b2) || not_cont(b3) || not_cont(b4);
	let is_malformed4_2 =
		|b1: i32, b2: i32| (b1 == 0xf0 && (b2 < 0x90 || b2 > 0xbf)) || (b1 == 0xf4 && (b2 & 0xf0) != 0x80) || not_cont(b2);
	let malformed3 = |sp: usize| -> usize {
		let b1 = src[sp] as i32;
		let b2 = src[sp + 1] as i32;
		if (b1 == -32 && (b2 & 0xe0) == 0x80) || not_cont(b2) { 1 } else { 2 }
	};
	let malformed4 = |sp: usize| -> usize {
		let b1 = src[sp] as i32 & 0xff;
		let b2 = src[sp + 1] as i32 & 0xff;
		if b1 > 0xf4
			|| (b1 == 0xf0 && (b2 < 0x90 || b2 > 0xbf))
			|| (b1 == 0xf4 && (b2 & 0xf0) != 0x80)
			|| not_cont(b2)
		{
			return 1;
		}
		if not_cont(src[sp + 2] as i32) {
			return 2;
		}
		3
	};
	while sp < sl {
		let b1 = src[sp] as i32;
		sp += 1;
		if b1 >= 0 {
			dst.push(b1 as u16);
		} else if (b1 >> 5) == -2 && (b1 & 0x1e) != 0 {
			if sp < sl {
				let b2 = src[sp] as i32;
				sp += 1;
				if not_cont(b2) {
					dst.push(REPL);
					sp -= 1;
				} else {
					dst.push((((b1 << 6) ^ b2) ^ ((0xC0u8 as i8 as i32) << 6 ^ (0x80u8 as i8 as i32))) as u16);
				}
				continue;
			}
			dst.push(REPL);
			break;
		} else if (b1 >> 4) == -2 {
			if sp + 1 < sl {
				let b2 = src[sp] as i32;
				let b3 = src[sp + 1] as i32;
				if is_malformed3(b1, b2, b3) {
					dst.push(REPL);
					sp -= 1;
					sp += malformed3(sp);
				} else {
					let c = ((b1 << 12)
						^ (b2 << 6) ^ (b3
						^ (((0xE0u8 as i8 as i32) << 12) ^ ((0x80u8 as i8 as i32) << 6) ^ (0x80u8 as i8 as i32))))
						as u16;
					if (0xD800..0xE000).contains(&c) {
						dst.push(REPL);
						sp += 2;
					} else {
						dst.push(c);
						sp += 2;
					}
				}
				continue;
			}
			if sp < sl && is_malformed3_2(b1, src[sp] as i32) {
				dst.push(REPL);
				continue;
			}
			dst.push(REPL);
			break;
		} else if (b1 >> 3) == -2 {
			if sp + 2 < sl {
				let b2 = src[sp] as i32;
				let b3 = src[sp + 1] as i32;
				let b4 = src[sp + 2] as i32;
				let uc = (b1 << 18)
					^ (b2 << 12) ^ (b3 << 6)
					^ (b4
						^ (((0xF0u8 as i8 as i32) << 18)
							^ ((0x80u8 as i8 as i32) << 12)
							^ ((0x80u8 as i8 as i32) << 6)
							^ (0x80u8 as i8 as i32)));
				if is_malformed4(b2, b3, b4) || !(0x10000..0x110000).contains(&uc) {
					dst.push(REPL);
					sp -= 1;
					sp += malformed4(sp);
				} else {
					let u = (uc - 0x10000) as u32;
					dst.push(0xD800 + (u >> 10) as u16);
					dst.push(0xDC00 + (u & 0x3FF) as u16);
					sp += 3;
				}
				continue;
			}
			let b1u = b1 & 0xff;
			if b1u > 0xf4 || (sp < sl && is_malformed4_2(b1u, src[sp] as i32 & 0xff)) {
				dst.push(REPL);
				continue;
			}
			sp += 1;
			dst.push(REPL);
			if sp < sl && not_cont(src[sp] as i32) {
				continue;
			}
			break;
		} else {
			dst.push(REPL);
		}
	}
	dst
}

/// JDK `UTF_16LE` decoder (REPLACE): unpaired surrogates → U+FFFD, a trailing odd byte → U+FFFD.
fn decode_utf16le(src: &[i8]) -> Vec<u16> {
	let mut dst: Vec<u16> = Vec::with_capacity(src.len() / 2 + 1);
	let mut i = 0usize;
	let unit = |i: usize| (src[i] as u8 as u16) | ((src[i + 1] as u8 as u16) << 8);
	while i + 1 < src.len() {
		let c = unit(i);
		if (0xD800..0xDC00).contains(&c) {
			if i + 3 < src.len() {
				let c2 = unit(i + 2);
				if (0xDC00..0xE000).contains(&c2) {
					dst.push(c);
					dst.push(c2);
					i += 4;
				} else {
					// malformedForLength(4): the unit after the high surrogate is consumed too
					dst.push(REPL);
					i += 4;
				}
			} else {
				// high surrogate at end of input (possibly followed by an odd byte)
				dst.push(REPL);
				i = src.len();
			}
		} else if (0xDC00..0xE000).contains(&c) {
			dst.push(REPL);
			i += 2;
		} else {
			dst.push(c);
			i += 2;
		}
	}
	if i < src.len() {
		dst.push(REPL);
	}
	dst
}

#[cfg(test)]
mod tests {
	// Expected values were produced by the same calls on OpenJDK 25.
	use super::*;
	use crate::java::exceptions::java_try;

	struct NoMark {
		d: Vec<i8>,
		p: usize,
	}
	impl NoMark {
		fn new(d: &[i8]) -> NoMark {
			NoMark { d: d.to_vec(), p: 0 }
		}
	}
	impl InputStream for NoMark {
		fn read(&mut self) -> JResult<i32> {
			if self.p < self.d.len() {
				self.p += 1;
				Ok(self.d[self.p - 1] as i32 & 0xff)
			} else {
				Ok(-1)
			}
		}
	}

	struct Fail(i32);
	impl InputStream for Fail {
		fn read(&mut self) -> JResult<i32> {
			self.0 += 1;
			if self.0 <= 2 { Ok(7) } else { Err(io_exception("boom")) }
		}
	}

	fn msg(e: &JavaThrowable) -> String {
		e.to_string()
	}

	fn unchecked<T>(f: impl FnOnce() -> T) -> String {
		match java_try(|| Ok(f())) {
			Ok(_) => "no exception".to_string(),
			Err(e) => msg(&e),
		}
	}

	#[test]
	fn byte_array_input_stream() {
		let mut b = ByteArrayInputStream::new(vec![1, 2, 3]);
		assert_eq!(b.skip(-5).unwrap(), 0);
		assert_eq!(b.skip(10).unwrap(), 3);
		assert_eq!(b.read_byte_arr_int_int(&mut [0; 2], 0, 0).unwrap(), -1);
		assert_eq!(b.available().unwrap(), 0);
		assert_eq!(
			unchecked(|| ByteArrayInputStream::new(vec![0; 3]).read_byte_arr_int_int(&mut [0; 2], 1, 2)),
			"java.lang.IndexOutOfBoundsException: Range [1, 1 + 2) out of bounds for length 2"
		);
		let mut b2 = ByteArrayInputStream::new_offset(vec![1, 2, 3, 4, 5], 1, 2);
		assert_eq!((b2.read().unwrap(), b2.read().unwrap(), b2.read().unwrap()), (2, 3, -1));
		let mut b3 = ByteArrayInputStream::new(vec![1, 2, 3, 4]);
		b3.read().unwrap();
		b3.mark(0);
		assert_eq!(b3.read_all_bytes().unwrap(), vec![2, 3, 4]);
		b3.reset().unwrap();
		assert_eq!(b3.read().unwrap(), 2);
	}

	#[test]
	fn buffered_input_stream_mark_reset() {
		let mut bi = BufferedInputStream::new_int(Box::new(NoMark::new(&[10, 11, 12, 13, 14, 15, 16])), 2);
		bi.read().unwrap();
		bi.mark(1);
		assert_eq!((bi.read().unwrap(), bi.read().unwrap(), bi.read().unwrap()), (11, 12, 13));
		assert_eq!(msg(&bi.reset().unwrap_err()), "java.io.IOException: Resetting to invalid mark");

		let mut bi = BufferedInputStream::new_int(Box::new(NoMark::new(&[10, 11, 12, 13, 14, 15, 16])), 2);
		bi.mark(5);
		let mut x = [0i8; 4];
		assert_eq!(bi.read_byte_arr(&mut x).unwrap(), 2);
		assert_eq!(x, [10, 11, 0, 0]);
		bi.reset().unwrap();
		assert_eq!(bi.read().unwrap(), 10);
		assert_eq!(bi.skip(3).unwrap(), 1);
		assert_eq!(bi.read().unwrap(), 12);
	}

	#[test]
	fn buffered_input_stream_close_and_bounds() {
		let mut bi = BufferedInputStream::new(Box::new(NoMark::new(&[1, 2, 3, 4, 5])));
		let mut y = [0i8; 10];
		assert_eq!(bi.read_byte_arr_int_int(&mut y, 0, 10).unwrap(), 5);
		assert_eq!(bi.available().unwrap(), 0);
		bi.close().unwrap();
		assert_eq!(msg(&bi.read().unwrap_err()), "java.io.IOException: Stream closed");
		bi.close().unwrap();
		assert_eq!(msg(&bi.available().unwrap_err()), "java.io.IOException: Stream closed");

		let mut bi = BufferedInputStream::new(Box::new(NoMark::new(&[1, 2, 3])));
		assert_eq!(msg(&bi.reset().unwrap_err()), "java.io.IOException: Resetting to invalid mark");
		assert_eq!(unchecked(|| bi.read_byte_arr_int_int(&mut [0; 2], -1, 1)), "java.lang.IndexOutOfBoundsException");
		assert!(bi.mark_supported());
		assert_eq!(bi.class_name(), "java.io.BufferedInputStream");
		assert_eq!(
			unchecked(|| BufferedInputStream::new_int(Box::new(NoMark::new(&[])), 0)),
			"java.lang.IllegalArgumentException: Buffer size <= 0"
		);
	}

	#[test]
	fn input_stream_defaults() {
		assert_eq!(Fail(0).read_byte_arr(&mut [0; 5]).unwrap(), 2);
		assert_eq!(unchecked(|| Fail(0).read_n_bytes(-1)), "java.lang.IllegalArgumentException: len < 0");
		assert_eq!(NoMark::new(&[1, 2, 3]).read_all_bytes().unwrap(), vec![1, 2, 3]);
		assert_eq!(NoMark::new(&[1, 2, 3]).skip(5).unwrap(), 3);
		assert_eq!(NoMark::new(&[1, 2, 3]).read_n_bytes(2).unwrap(), vec![1, 2]);
		assert_eq!(msg(&NoMark::new(&[]).reset().unwrap_err()), "java.io.IOException: mark/reset not supported");
		assert!(!NoMark::new(&[]).mark_supported());
		assert_eq!(msg(&NoMark::new(&[1]).skip_n_bytes(2).unwrap_err()), "java.io.EOFException");
		let mut out = ByteArrayOutputStream::new();
		assert_eq!(NoMark::new(&[4, 5]).transfer_to(&mut out).unwrap(), 2);
		assert_eq!(out.to_byte_array(), vec![4, 5]);
	}

	#[test]
	fn data_input_stream_read_line_pushback() {
		let bytes: Vec<i8> = b"a\rb\r\nc\n\nd\r".iter().map(|&b| b as i8).collect();
		let mut di = DataInputStream::new(Box::new(ByteArrayInputStream::new(bytes)));
		assert!(di.mark_supported());
		let mut lines = Vec::new();
		while let Some(l) = di.read_line().unwrap() {
			lines.push(l.to_string_lossy());
		}
		assert_eq!(lines, ["a", "b", "c", "", "d"]);
		assert!(!di.mark_supported());

		let bytes: Vec<i8> = b"x\ryz".iter().map(|&b| b as i8).collect();
		let mut di = DataInputStream::new(Box::new(ByteArrayInputStream::new(bytes)));
		assert_eq!(di.read_line().unwrap().unwrap(), "x");
		assert_eq!(InputStream::available(&mut di).unwrap(), 2);
		assert_eq!(InputStream::read(&mut di).unwrap(), 121);
		assert!(!di.mark_supported());
		assert_eq!(msg(&InputStream::reset(&mut di).unwrap_err()), "java.io.IOException: mark/reset not supported");
	}

	#[test]
	fn data_input_stream_numbers() {
		let mut di =
			DataInputStream::new(Box::new(ByteArrayInputStream::new(vec![-128, 1, -1, -2, 0, 0, 0, 5, 1])));
		assert_eq!(di.read_short().unwrap(), -32767);
		assert_eq!(di.read_unsigned_short().unwrap(), 65534);
		assert_eq!(di.read_int().unwrap(), 5);
		assert_eq!(msg(&di.read_int().unwrap_err()), "java.io.EOFException");
		assert_eq!(DataInputStream::new(Box::new(ByteArrayInputStream::new(vec![0; 3]))).skip_bytes(5).unwrap(), 3);
		let mut di = DataInputStream::new(Box::new(ByteArrayInputStream::new(vec![0x3f, -128, 0, 0])));
		assert_eq!(di.read_float().unwrap(), 1.0);
	}

	#[test]
	fn data_input_stream_read_utf() {
		let cases: &[(&[u8], &str)] = &[
			(&[0, 2, 0xc3, 0xa9], "ok:00e9"),
			(&[0, 1, 0xc3], "java.io.UTFDataFormatException: malformed input: partial character at end"),
			(&[0, 2, 0xc3, 0x41], "java.io.UTFDataFormatException: malformed input around byte 2"),
			(&[0, 3, 0x41, 0xe2, 0x82], "java.io.UTFDataFormatException: malformed input: partial character at end"),
			(&[0, 3, 0xe2, 0x41, 0x82], "java.io.UTFDataFormatException: malformed input around byte 2"),
			(&[0, 2, 0x41, 0xf0], "java.io.UTFDataFormatException: malformed input around byte 1"),
			(&[0, 4, 0x41, 0xe2, 0x82, 0xac], "ok:0041 20ac"),
			(&[0, 5], "java.io.EOFException"),
		];
		for (bytes, expected) in cases {
			let v: Vec<i8> = bytes.iter().map(|&b| b as i8).collect();
			let got = match DataInputStream::new(Box::new(ByteArrayInputStream::new(v))).read_utf() {
				Ok(s) => {
					format!("ok:{}", s.as_utf16().iter().map(|c| format!("{:04x}", c)).collect::<Vec<_>>().join(" "))
				}
				Err(e) => msg(&e),
			};
			assert_eq!(&got, expected);
		}
	}

	#[test]
	fn data_output_stream() {
		let mut d = DataOutputStream::new(ByteArrayOutputStream::new());
		d.write_short(0x12345).unwrap();
		d.write_int(-2).unwrap();
		d.write_long(1).unwrap();
		d.write_float(f32::NAN).unwrap();
		d.write(0x1ff).unwrap();
		d.write_boolean(true).unwrap();
		d.write_bytes(&JStr::from("\u{0141}A")).unwrap();
		d.write_chars(&JStr::from("\u{0141}")).unwrap();
		let hex: String = d.get_ref().to_byte_array().iter().map(|b| format!("{:02x}", *b as u8)).collect();
		assert_eq!(hex, "2345fffffffe00000000000000017fc00000ff0141410141");
		assert_eq!(d.size(), 24);
		d.close().unwrap();
		d.close().unwrap();
	}

	#[test]
	fn byte_array_output_stream() {
		assert_eq!(
			unchecked(|| ByteArrayOutputStream::new_int(-1)),
			"java.lang.IllegalArgumentException: Negative initial size: -1"
		);
		let mut bo = ByteArrayOutputStream::new();
		assert_eq!(
			unchecked(|| bo.write_byte_arr_int_int(&[0; 2], 1, 5)),
			"java.lang.IndexOutOfBoundsException: Range [1, 1 + 5) out of bounds for length 2"
		);
		bo.write_byte_arr(&[-61, -87, -1]).unwrap();
		assert_eq!(&*bo.to_jstring().as_utf16(), &[0xe9, 0xfffd]);
		assert_eq!(bo.size(), 3);
		bo.reset();
		assert_eq!(bo.size(), 0);
	}

	#[test]
	fn buffered_reader_read_line() {
		let mut br = BufferedReader::from_jstr(&JStr::from("a\r\n\rb\n\nc"));
		let mut lines = Vec::new();
		while let Some(l) = br.read_line().unwrap() {
			lines.push(l.to_string_lossy());
		}
		assert_eq!(lines, ["a", "", "b", "", "c"]);
		assert_eq!(BufferedReader::from_jstr(&JStr::from("")).read_line().unwrap(), None);
		let mut br = BufferedReader::from_jstr(&JStr::from("\n"));
		assert_eq!(br.read_line().unwrap().unwrap(), "");
		assert_eq!(br.read_line().unwrap(), None);

		let bytes: Vec<i8> = "x\u{e9}\ny".bytes().map(|b| b as i8).collect();
		let mut br = BufferedReader::new_input_stream_reader(Box::new(ByteArrayInputStream::new(bytes)), Charset::UTF_8);
		assert_eq!(br.read_line().unwrap().unwrap(), "x\u{e9}");
		assert_eq!(br.read_line().unwrap().unwrap(), "y");
		assert_eq!(br.read_line().unwrap(), None);
		br.close().unwrap();
		assert_eq!(msg(&br.read_line().unwrap_err()), "java.io.IOException: Stream closed");
	}

	#[test]
	fn buffered_reader_read_mark_reset() {
		let mut br = BufferedReader::from_jstr(&JStr::from("ab\r\ncd"));
		assert_eq!(msg(&br.reset().unwrap_err()), "java.io.IOException: Stream not marked");
		br.mark(16).unwrap();
		let mut buf = [0u16; 8];
		assert_eq!(br.read_char_arr_int_int(&mut buf, 1, 0).unwrap(), 0);
		assert_eq!(br.read_char_arr_int_int(&mut buf, 0, 8).unwrap(), 6);
		assert_eq!(&buf[..6], &*JStr::from("ab\r\ncd").as_utf16());
		assert_eq!(br.read_char_arr_int_int(&mut buf, 0, 8).unwrap(), -1);
		br.reset().unwrap();
		assert_eq!(br.read_line().unwrap().unwrap(), "ab");
		br.mark(1).unwrap();
		assert_eq!(br.read_char_arr_int_int(&mut buf, 0, 8).unwrap(), 2);
		assert_eq!(&buf[..2], &*JStr::from("cd").as_utf16());
		assert_eq!(msg(&br.reset().unwrap_err()), "java.io.IOException: Mark invalid");
		br.close().unwrap();
		assert_eq!(msg(&br.mark(1).unwrap_err()), "java.io.IOException: Stream closed");
	}

	#[test]
	fn random_access_file() {
		assert_eq!(
			msg(&RandomAccessFile::new("/nonexistent/x", "r").err().unwrap()),
			"java.io.FileNotFoundException: /nonexistent/x (No such file or directory)"
		);
		let dir = std::env::temp_dir();
		assert_eq!(
			msg(&RandomAccessFile::new(&dir, "r").err().unwrap()),
			format!("java.io.FileNotFoundException: {} (Is a directory)", dir.display())
		);
		assert_eq!(
			unchecked(|| RandomAccessFile::new("/tmp/x", "q")),
			"java.lang.IllegalArgumentException: Illegal mode \"q\" must be one of \"r\", \"rw\", \"rws\", or \"rwd\""
		);
		let path = dir.join(format!("jadx_java_io_raf_{}", std::process::id()));
		fs::write(&path, [1u8, 2, 3, 0xff]).unwrap();
		let mut raf = RandomAccessFile::new(&path, "r").unwrap();
		assert_eq!(raf.length().unwrap(), 4);
		let mut b = [0i8; 4];
		raf.read_fully_byte_arr(&mut b).unwrap();
		assert_eq!(b, [1, 2, 3, -1]);
		assert_eq!(raf.read().unwrap(), -1);
		raf.seek(1).unwrap();
		assert_eq!(msg(&raf.read_fully_byte_arr(&mut [0; 4]).unwrap_err()), "java.io.EOFException");
		let mut fc = raf.get_channel().unwrap();
		assert_eq!(fc.size().unwrap(), 4);
		fc.close().unwrap();
		raf.close().unwrap();
		assert_eq!(msg(&raf.get_channel().unwrap_err()), "java.io.IOException: Stream Closed");
		assert_eq!(msg(&raf.length().unwrap_err()), "java.io.IOException: Stream Closed");
		raf.close().unwrap();
		let _ = fs::remove_file(&path);
	}

	#[test]
	fn charsets() {
		// new String(bytes, UTF_8): JDK replacement counts
		let d = |b: &[u8], cs| new_string(&b.iter().map(|&x| x as i8).collect::<Vec<_>>(), cs).as_utf16().to_vec();
		assert_eq!(d(&[0xed, 0xa0, 0x80], Charset::UTF_8), [0xfffd]); // encoded surrogate: one U+FFFD
		assert_eq!(d(&[0xe0, 0x80, 0x41], Charset::UTF_8), [0xfffd, 0xfffd, 0x41]);
		assert_eq!(d(&[0xf0, 0x9f, 0x98, 0x80], Charset::UTF_8), [0xd83d, 0xde00]);
		assert_eq!(d(&[0xe2, 0x82], Charset::UTF_8), [0xfffd]);
		assert_eq!(d(&[0x41, 0x00, 0x3c, 0xd8, 0x00, 0xef], Charset::UTF_16LE), [0x41, 0xfffd]);
		assert_eq!(d(&[0x00, 0xdc, 0x41], Charset::UTF_16LE), [0xfffd, 0xfffd]);
		assert_eq!(d(&[0x41, 0x80], Charset::US_ASCII), [0x41, 0xfffd]);
		// getBytes
		let e = |u: &[u16], cs| get_bytes(&JStr::from_utf16(u), cs).iter().map(|&b| b as u8).collect::<Vec<_>>();
		assert_eq!(e(&[0xd800, 0x41], Charset::UTF_8), b"?A");
		assert_eq!(e(&[0xd83d, 0xde00], Charset::UTF_8), [0xf0, 0x9f, 0x98, 0x80]);
		assert_eq!(e(&[0xdc00], Charset::UTF_16LE), [0xfd, 0xff]);
		assert_eq!(e(&[0xd83d, 0xde00, 0xe9], Charset::US_ASCII), b"??");
	}

	#[test]
	fn closeable_default_to_jstring() {
		struct C;
		impl Closeable for C {
			fn close(&mut self) -> JResult<()> {
				Ok(())
			}
		}
		assert!(C.to_jstring().to_string_lossy().starts_with("java.io.Closeable@"));
	}
}

pub use super::file::{File, IO_ERROR};

#[cfg(test)]
mod output_stream_tests {
	use super::*;
	use crate::java::exceptions::java_try;

	#[test]
	fn file_and_buffered_output_streams() {
		let dir = std::env::temp_dir().join(format!("jadx-java-fos-{}", std::process::id()));
		std::fs::create_dir_all(&dir).unwrap();
		let p = dir.join("a.bin");
		let f = File::from_path(&p);
		{
			let mut out = BufferedOutputStream::new_int(FileOutputStream::new(&f).unwrap(), 4);
			out.write(1).unwrap();
			out.write_byte_arr(&[2, 3]).unwrap();
			assert_eq!(std::fs::read(&p).unwrap(), b"");
			out.write_byte_arr(&[4, 5, 6, 7, 8]).unwrap(); // >= buffer: flush, then direct
			assert_eq!(std::fs::read(&p).unwrap(), [1, 2, 3, 4, 5, 6, 7, 8]);
			out.write(9).unwrap();
			OutputStream::close(&mut out).unwrap();
			OutputStream::close(&mut out).unwrap();
			let e = out.get_mut().write(1).unwrap_err();
			assert_eq!(e.get_message().unwrap(), "Stream Closed");
		}
		assert_eq!(std::fs::read(&p).unwrap(), [1, 2, 3, 4, 5, 6, 7, 8, 9]);
		let mut app = FileOutputStream::new_file_boolean(&f, true).unwrap();
		app.write(10).unwrap();
		assert_eq!(std::fs::read(&p).unwrap().len(), 10);
		let e = FileOutputStream::new(&File::from_path(&dir)).err().unwrap();
		assert!(e.is_instance_of(&FILE_NOT_FOUND_EXCEPTION));
		assert!(e.get_message().unwrap().to_string().ends_with(" (Is a directory)"));
		let e = java_try(|| Ok(drop(BufferedOutputStream::new_int(ByteArrayOutputStream::new(), 0)))).unwrap_err();
		assert_eq!(e.get_message().unwrap(), "Buffer size <= 0");

		let q = dir.join("b.bin");
		let mut nos = crate::java::file::files::new_output_stream(&q).unwrap();
		nos.write_byte_arr(&[1, 2]).unwrap();
		nos.close().unwrap();
		assert!(nos.write(3).is_err());
		assert_eq!(std::fs::read(&q).unwrap(), [1, 2]);
		let e = crate::java::file::files::new_output_stream(&dir.join("missing/c.bin")).err().unwrap();
		assert_eq!(e.class.name, "java.nio.file.NoSuchFileException");
		std::fs::remove_dir_all(&dir).unwrap();
	}
}

#[cfg(test)]
mod m2_tests {
	//! PORTING.md 31 a M2: `get_bytes_reserve` = `get_bytes` plus spare capacity.
	use super::*;

	#[test]
	fn m2_get_bytes_reserve_same_bytes() {
		let cases: [&[u16]; 9] = [
			&[0xE9, 0xFF, 0x61, 0x62, 0x80, 0x7F],
			&[0x61, 0xDC00, 0xD800, 0x62, 0x7FF, 0x800, 0xFFFF, 0x63],
			&[0xD83D, 0x61, 0xDE00],
			&[],
			&[0x61, 0x62],
			&[0xE9, 0x4E2D],
			&[0xD83D, 0xDE00, 0x61],
			&[0xD800, 0xD800, 0xDC00, 0xDC00],
			&[0x61, 0xD800],
		];
		for u in cases {
			let s = JStr::from_utf16(u);
			for cs in [Charset::UTF_8, Charset::UTF_16LE, Charset::US_ASCII] {
				let b = get_bytes_reserve(&s, cs, 2);
				assert_eq!(b, get_bytes(&s, cs));
				if cs == Charset::UTF_8 {
					let mut out = Vec::new();
					append_utf8(s.units(), &mut out);
					assert_eq!(out.iter().map(|&b| b as i8).collect::<Vec<i8>>(), b);
				}
				if u.iter().all(|&c| c < 0x80) && cs != Charset::UTF_16LE {
					assert!(b.capacity() >= b.len() + 2);
				}
			}
		}
	}
}
