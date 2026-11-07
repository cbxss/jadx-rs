//! `java.util.zip`: `Inflater`, `InflaterInputStream`, `ZipFile`, `ZipEntry`, `CRC32`,
//! `ZipOutputStream` / `JarOutputStream` (and `java.util.jar` re-exports) and the
//! `DataFormatException` / `ZipException` classes.
//!
//! Inflate is `miniz_oxide`'s streaming inflater (raw deflate for `nowrap`, zlib otherwise).
//! `ZipFile` reads the whole archive into memory and parses the central directory the way
//! `java.util.zip.ZipFile.Source` of JDK 25 does (END search, ZIP64 END, END / CEN / extra-field
//! checks with the same messages and order, PORTING.md 28 i).
//!
//! Divergences (DIVERGENCES.md): `DataFormatException` messages come from zlib in Java
//! (`strm->msg`, e.g. "invalid block type"); miniz reports no message text, so a fixed
//! "invalid deflate data" is used. Preset dictionaries (`needsDictionary`) are not supported by
//! miniz: such zlib streams fail with `DataFormatException` instead of `needsDictionary() == true`.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use miniz_oxide::inflate::stream::{inflate as mz_inflate, InflateState};
use miniz_oxide::{DataFormat, MZError, MZFlush, MZStatus};

use super::exceptions::{
	throw, JResult, JavaThrowable, ThrowableClass, ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION, EXCEPTION,
	ILLEGAL_ARGUMENT_EXCEPTION, ILLEGAL_STATE_EXCEPTION, INDEX_OUT_OF_BOUNDS_EXCEPTION, IO_EXCEPTION,
	NO_SUCH_ELEMENT_EXCEPTION, NULL_POINTER_EXCEPTION,
};
use super::io::{InputStream, OutputStream};
use super::jstr::JStr;

/// `java.util.zip.DataFormatException extends Exception` (checked).
pub static DATA_FORMAT_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "java.util.zip.DataFormatException", parent: Some(&EXCEPTION) };

/// `java.util.zip.ZipException extends IOException` (checked).
pub static ZIP_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "java.util.zip.ZipException", parent: Some(&IO_EXCEPTION) };

/// `java.io.EOFException extends IOException` (checked). Thrown by `InflaterInputStream.fill`.
/// Belongs to `java.io`: if `io.rs` defines its own, this one should be replaced by a re-export.
pub use crate::java::exceptions::EOF_EXCEPTION;

fn as_u8(b: &[i8]) -> &[u8] {
	// SAFETY: i8 and u8 have identical size, alignment and validity.
	unsafe { std::slice::from_raw_parts(b.as_ptr() as *const u8, b.len()) }
}

fn as_i8(b: &[u8]) -> &[i8] {
	// SAFETY: i8 and u8 have identical size, alignment and validity.
	unsafe { std::slice::from_raw_parts(b.as_ptr() as *const i8, b.len()) }
}

fn as_u8_mut(b: &mut [i8]) -> &mut [u8] {
	// SAFETY: i8 and u8 have identical size, alignment and validity.
	unsafe { std::slice::from_raw_parts_mut(b.as_mut_ptr() as *mut u8, b.len()) }
}

/// Java's `off < 0 || len < 0 || off > b.length - len` range check.
fn bad_range(b_len: usize, off: i32, len: i32) -> bool {
	off < 0 || len < 0 || (off as i64) > (b_len as i64) - (len as i64)
}

// ---------------------------------------------------------------------------------------------
// Inflater
// ---------------------------------------------------------------------------------------------

/// `java.util.zip.Inflater`.
pub struct Inflater {
	/// `None` after `end()`.
	state: Option<Box<InflateState>>,
	format: DataFormat,
	/// Copy of the array passed to `setInput` (Java keeps a reference; the array is never mutated
	/// by callers while inflating).
	input: Vec<u8>,
	input_pos: usize,
	finished: bool,
	need_dict: bool,
	bytes_read: i64,
	bytes_written: i64,
}

impl Inflater {
	/// `new Inflater(boolean nowrap)`: `nowrap` = raw deflate (no zlib header / adler32).
	pub fn new(nowrap: bool) -> Inflater {
		let format = if nowrap { DataFormat::Raw } else { DataFormat::Zlib };
		Inflater {
			state: Some(InflateState::new_boxed(format)),
			format,
			input: Vec::new(),
			input_pos: 0,
			finished: false,
			need_dict: false,
			bytes_read: 0,
			bytes_written: 0,
		}
	}

	/// `setInput(byte[] input)`.
	pub fn set_input(&mut self, b: &[i8]) {
		self.input.clear();
		self.input.extend_from_slice(as_u8(b));
		self.input_pos = 0;
	}

	/// `setInput(byte[] input, int off, int len)`: `ArrayIndexOutOfBoundsException` on a bad range.
	pub fn set_input_range(&mut self, b: &[i8], off: i32, len: i32) {
		if bad_range(b.len(), off, len) {
			throw(JavaThrowable::without_message(&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION));
		}
		self.set_input(&b[off as usize..(off + len) as usize]);
	}

	/// `setInput(ByteBuffer input)`: the input is the buffer's remaining bytes
	/// (`position..limit`), read without moving the position, as in Java at `setInput` time.
	/// Divergence: Java keeps the buffer and advances its position as `inflate` consumes input;
	/// here the bytes are copied, so the caller's position stays where it was. jadx's only caller
	/// (`ZipDeflate.decompressEntryToBytes`) never reads the slice's position afterwards.
	pub fn set_input_byte_buffer(&mut self, buf: &mut super::nio::ByteBuffer) {
		let pos = buf.position();
		let mut tmp = vec![0i8; buf.remaining() as usize];
		buf.get_byte_arr(&mut tmp);
		buf.position_int(pos);
		self.set_input(&tmp);
	}

	/// `getRemaining()`: bytes left in the input buffer.
	pub fn get_remaining(&self) -> i32 {
		(self.input.len() - self.input_pos) as i32
	}

	/// `needsInput()`: the input buffer is empty.
	pub fn needs_input(&self) -> bool {
		self.input_pos >= self.input.len()
	}

	/// `needsDictionary()`.
	pub fn needs_dictionary(&self) -> bool {
		self.need_dict
	}

	/// `finished()`: end of the compressed stream reached.
	pub fn finished(&self) -> bool {
		self.finished
	}

	/// `inflate(byte[] b)`.
	pub fn inflate(&mut self, b: &mut [i8]) -> JResult<i32> {
		let len = b.len() as i32;
		self.inflate_range(b, 0, len)
	}

	/// `inflate(byte[] b, int off, int len) throws DataFormatException`. Returns 0 when more input
	/// or a dictionary is needed, or when the stream is finished. `ArrayIndexOutOfBoundsException`
	/// on a bad range; `NullPointerException("Inflater has been closed")` after `end()`.
	pub fn inflate_range(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		if bad_range(b.len(), off, len) {
			throw(JavaThrowable::without_message(&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION));
		}
		let state = match self.state.as_mut() {
			Some(s) => s,
			None => throw(JavaThrowable::new(&NULL_POINTER_EXCEPTION, "Inflater has been closed")),
		};
		if self.finished || self.need_dict || len == 0 {
			return Ok(0);
		}
		let out = &mut as_u8_mut(b)[off as usize..(off + len) as usize];
		let res = mz_inflate(state, &self.input[self.input_pos..], out, MZFlush::None);
		self.input_pos += res.bytes_consumed;
		self.bytes_read += res.bytes_consumed as i64;
		self.bytes_written += res.bytes_written as i64;
		match res.status {
			Ok(MZStatus::StreamEnd) => self.finished = true,
			Ok(MZStatus::NeedDict) => self.need_dict = true,
			Ok(MZStatus::Ok) => {}
			// Z_BUF_ERROR: no progress possible; Java returns the (zero) count.
			Err(MZError::Buf) => {}
			Err(_) => {
				return Err(JavaThrowable::new(&DATA_FORMAT_EXCEPTION, "invalid deflate data"));
			}
		}
		Ok(res.bytes_written as i32)
	}

	/// `getBytesRead()`: total compressed bytes consumed.
	pub fn get_bytes_read(&self) -> i64 {
		self.bytes_read
	}

	/// `getBytesWritten()`: total uncompressed bytes produced.
	pub fn get_bytes_written(&self) -> i64 {
		self.bytes_written
	}

	/// `reset()`: ready for a new stream; the input buffer is dropped.
	pub fn reset(&mut self) {
		match self.state.as_mut() {
			Some(s) => s.reset(self.format),
			None => throw(JavaThrowable::new(&NULL_POINTER_EXCEPTION, "Inflater has been closed")),
		}
		self.input.clear();
		self.input_pos = 0;
		self.finished = false;
		self.need_dict = false;
		self.bytes_read = 0;
		self.bytes_written = 0;
	}

	/// `end()`: releases the native state; idempotent.
	pub fn end(&mut self) {
		self.state = None;
		self.input = Vec::new();
		self.input_pos = 0;
	}
}

// ---------------------------------------------------------------------------------------------
// InflaterInputStream
// ---------------------------------------------------------------------------------------------

/// `java.util.zip.InflaterInputStream` (and, with `zip_entry_size` set, `ZipFile`'s private
/// `ZipFileInflaterInputStream`).
///
/// Java shares the `Inflater` passed to the constructor with the caller; every ported caller
/// creates it for the stream only, so it is owned here.
pub struct InflaterInputStream {
	in_: Box<dyn InputStream>,
	inf: Inflater,
	buf: Vec<i8>,
	closed: bool,
	reach_eof: bool,
	/// `usesDefaultInflater`: `close()` also ends the inflater.
	uses_default_inflater: bool,
	/// `ZipFileInflaterInputStream`: uncompressed entry size (for `available`) and the
	/// dummy-byte `fill` behaviour.
	zip_entry_size: Option<i64>,
	zip_eof: bool,
}

impl InflaterInputStream {
	/// `new InflaterInputStream(InputStream in, Inflater inf, int size)`:
	/// `IllegalArgumentException("buffer size <= 0")` when `size <= 0`.
	pub fn new(in_: Box<dyn InputStream>, inf: Inflater, size: i32) -> InflaterInputStream {
		if size <= 0 {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "buffer size <= 0"));
		}
		InflaterInputStream {
			in_,
			inf,
			buf: vec![0; size as usize],
			closed: false,
			reach_eof: false,
			uses_default_inflater: false,
			zip_entry_size: None,
			zip_eof: false,
		}
	}

	fn ensure_open(&self) -> JResult<()> {
		if self.closed {
			return Err(JavaThrowable::new(&IO_EXCEPTION, "Stream closed"));
		}
		Ok(())
	}

	/// `protected void fill() throws IOException`.
	fn fill(&mut self) -> JResult<()> {
		if self.zip_entry_size.is_some() {
			// ZipFileInflaterInputStream.fill: feed one dummy byte at the end of the entry data.
			if self.zip_eof {
				return Err(JavaThrowable::new(&EOF_EXCEPTION, "Unexpected end of ZLIB input stream"));
			}
			let cap = self.buf.len() as i32;
			let mut len = self.in_.read_byte_arr_int_int(&mut self.buf, 0, cap)?;
			if len == -1 {
				self.buf[0] = 0;
				len = 1;
				self.zip_eof = true;
			}
			self.inf.set_input_range(&self.buf, 0, len);
			return Ok(());
		}
		self.ensure_open()?;
		let cap = self.buf.len() as i32;
		let len = self.in_.read_byte_arr_int_int(&mut self.buf, 0, cap)?;
		if len == -1 {
			return Err(JavaThrowable::new(&EOF_EXCEPTION, "Unexpected end of ZLIB input stream"));
		}
		self.inf.set_input_range(&self.buf, 0, len);
		Ok(())
	}

	/// `read()`: one byte as 0..=255, or -1 at end of stream.
	pub fn read(&mut self) -> JResult<i32> {
		self.ensure_open()?;
		let mut single = [0i8; 1];
		if self.read_byte_arr_int_int(&mut single, 0, 1)? == -1 { Ok(-1) } else { Ok((single[0] as u8) as i32) }
	}

	/// `read(byte[] b, int off, int len)`.
	pub fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		self.ensure_open()?;
		if bad_range(b.len(), off, len) {
			throw(JavaThrowable::without_message(&INDEX_OUT_OF_BOUNDS_EXCEPTION));
		}
		if len == 0 {
			return Ok(0);
		}
		loop {
			let n = match self.inf.inflate_range(b, off, len) {
				Ok(n) => n,
				Err(e) if e.is_instance_of(&DATA_FORMAT_EXCEPTION) => {
					let msg = e.get_message().cloned().unwrap_or_else(|| JStr::from("Invalid ZLIB data format"));
					return Err(JavaThrowable::new(&ZIP_EXCEPTION, msg));
				}
				Err(e) => return Err(e),
			};
			if n != 0 {
				return Ok(n);
			}
			if self.inf.finished() || self.inf.needs_dictionary() {
				self.reach_eof = true;
				return Ok(-1);
			}
			if self.inf.needs_input() {
				self.fill()?;
			}
		}
	}

	/// `available()`: 0 after EOF, otherwise 1 (`ZipFileInflaterInputStream`: remaining
	/// uncompressed bytes, capped at `Integer.MAX_VALUE`).
	pub fn available(&mut self) -> JResult<i32> {
		if let Some(size) = self.zip_entry_size {
			if self.closed {
				return Ok(0);
			}
			let avail = size - self.inf.get_bytes_written();
			return Ok(if avail > i32::MAX as i64 { i32::MAX } else { avail as i32 });
		}
		self.ensure_open()?;
		if self.reach_eof {
			Ok(0)
		} else if self.inf.finished() {
			self.reach_eof = true;
			Ok(0)
		} else {
			Ok(1)
		}
	}

	/// `skip(long n)`: `IllegalArgumentException("negative skip length")` when `n < 0`.
	pub fn skip(&mut self, n: i64) -> JResult<i64> {
		if n < 0 {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "negative skip length"));
		}
		self.ensure_open()?;
		let max = n.min(i32::MAX as i64) as i32;
		let mut total: i32 = 0;
		let mut b = vec![0i8; max.min(512) as usize];
		while total < max {
			let mut len = max - total;
			if len > b.len() as i32 {
				len = b.len() as i32;
			}
			len = self.read_byte_arr_int_int(&mut b, 0, len)?;
			if len == -1 {
				self.reach_eof = true;
				break;
			}
			total += len;
		}
		Ok(total as i64)
	}

	/// `close()`: closes the underlying stream; idempotent.
	pub fn close(&mut self) -> JResult<()> {
		if !self.closed {
			if self.uses_default_inflater || self.zip_entry_size.is_some() {
				self.inf.end();
			}
			// ZipFileInflaterInputStream sets closeRequested before closing the source.
			self.closed = true;
			self.in_.close()?;
		}
		Ok(())
	}
}

impl InputStream for InflaterInputStream {
	fn read(&mut self) -> JResult<i32> {
		InflaterInputStream::read(self)
	}

	fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		InflaterInputStream::read_byte_arr_int_int(self, b, off, len)
	}

	fn skip(&mut self, n: i64) -> JResult<i64> {
		InflaterInputStream::skip(self, n)
	}

	fn available(&mut self) -> JResult<i32> {
		InflaterInputStream::available(self)
	}

	fn close(&mut self) -> JResult<()> {
		InflaterInputStream::close(self)
	}

	fn mark_supported(&self) -> bool {
		false
	}

	fn mark(&mut self, _read_limit: i32) {}

	fn reset(&mut self) -> JResult<()> {
		Err(JavaThrowable::new(&IO_EXCEPTION, "mark/reset not supported"))
	}
}

// ---------------------------------------------------------------------------------------------
// ZipEntry / ZipFile
// ---------------------------------------------------------------------------------------------

const LOCSIG: u32 = 0x0403_4b50;
const CENSIG: u32 = 0x0201_4b50;
const ENDSIG: u32 = 0x0605_4b50;
const ZIP64_ENDSIG: u32 = 0x0606_4b50;
const ZIP64_LOCSIG: u32 = 0x0706_4b50;
const LOCHDR: usize = 30;
const CENHDR: usize = 46;
const ENDHDR: usize = 22;
const ZIP64_LOCHDR: usize = 20;
const ZIP64_ENDHDR: usize = 56;
const END_MAXLEN: usize = 0xFFFF + ENDHDR;
const ZIP64_MAGICVAL: i64 = 0xFFFF_FFFF;
const ZIP64_MAGICCOUNT: i64 = 0xFFFF;
const ZIP64_EXTID: u16 = 0x0001;

/// `ZipEntry.STORED`.
pub const STORED: i32 = 0;
/// `ZipEntry.DEFLATED`.
pub const DEFLATED: i32 = 8;

fn get16(b: &[u8], off: usize) -> u16 {
	u16::from_le_bytes([b[off], b[off + 1]])
}

fn get32(b: &[u8], off: usize) -> u32 {
	u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn get64(b: &[u8], off: usize) -> i64 {
	let mut a = [0u8; 8];
	a.copy_from_slice(&b[off..off + 8]);
	i64::from_le_bytes(a)
}

fn zerror(msg: impl Into<JStr>) -> JavaThrowable {
	JavaThrowable::new(&ZIP_EXCEPTION, msg)
}

/// `java.util.zip.ZipEntry`: as produced by `ZipFile` (name, sizes, method, crc, DOS time), or
/// built with `new` for `ZipOutputStream` (time, method, sizes, crc, extra).
#[derive(Clone, Debug)]
pub struct ZipEntry {
	name: JStr,
	size: i64,
	csize: i64,
	method: i32,
	crc: i64,
	/// `xdostime`: extended DOS time (low 32 bits DOS date/time, high bits extra millis), -1 unset.
	xdostime: i64,
	/// `mtime` (millis) when the time is not representable in DOS time.
	mtime: Option<i64>,
	extra: Option<Vec<i8>>,
	/// `csizeSet`: the compressed size was set explicitly.
	csize_set: bool,
	/// General purpose bit flags (set by `ZipOutputStream`).
	flag: i32,
}

/// `java.util.jar.JarEntry extends ZipEntry` (no manifest attributes / certificates here).
pub type JarEntry = ZipEntry;

/// `ZipEntry.DOSTIME_BEFORE_1980`: `(1 << 21) | (1 << 16)`.
const DOSTIME_BEFORE_1980: i64 = (1 << 21) | (1 << 16);
/// `ZipEntry.UPPER_DOSTIME_BOUND`: 128 years past 1980, in millis.
const UPPER_DOSTIME_BOUND: i64 = 128 * 365 * 24 * 60 * 60 * 1000;

impl ZipEntry {
	fn with_name(name: JStr) -> ZipEntry {
		ZipEntry {
			name,
			size: -1,
			csize: -1,
			method: -1,
			crc: -1,
			xdostime: -1,
			mtime: None,
			extra: None,
			csize_set: false,
			flag: 0,
		}
	}

	/// `new ZipEntry(String name)` / `new JarEntry(String name)`: a name longer than 0xFFFF chars
	/// → IllegalArgumentException("entry name too long").
	pub fn new(name: &JStr) -> ZipEntry {
		if name.len_utf16() > 0xFFFF {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "entry name too long"));
		}
		ZipEntry::with_name(name.clone())
	}

	/// `setTime(long time)`: local-time DOS timestamp; times outside 1980..=2099 (local year) also
	/// keep the exact `mtime`, written as an extended-timestamp extra field.
	pub fn set_time(&mut self, time: i64) {
		self.xdostime = dos_time::java_to_extended_dos_time(time);
		if self.xdostime != DOSTIME_BEFORE_1980 && time <= UPPER_DOSTIME_BOUND {
			self.mtime = None;
		} else {
			let local_year = dos_time::local_year(time);
			if (1980..=2099).contains(&local_year) {
				self.mtime = None;
			} else {
				self.mtime = Some(time);
			}
		}
	}

	/// `getTime()`: millis, or -1 if not set.
	pub fn get_time(&self) -> i64 {
		if let Some(m) = self.mtime {
			return m;
		}
		if self.xdostime != -1 { dos_time::extended_dos_to_java_time(self.xdostime) } else { -1 }
	}

	/// `setSize(long size)`: negative → IllegalArgumentException("invalid entry size").
	pub fn set_size(&mut self, size: i64) {
		if size < 0 {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "invalid entry size"));
		}
		self.size = size;
	}

	/// `setCompressedSize(long csize)`.
	pub fn set_compressed_size(&mut self, csize: i64) {
		self.csize = csize;
		self.csize_set = true;
	}

	/// `setCrc(long crc)`: outside 0..=0xFFFFFFFF → IllegalArgumentException("invalid entry crc-32").
	pub fn set_crc(&mut self, crc: i64) {
		if !(0..=0xFFFF_FFFF).contains(&crc) {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "invalid entry crc-32"));
		}
		self.crc = crc;
	}

	/// `setMethod(int method)`: not STORED/DEFLATED → IllegalArgumentException("invalid compression method").
	pub fn set_method(&mut self, method: i32) {
		if method != STORED && method != DEFLATED {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "invalid compression method"));
		}
		self.method = method;
	}

	/// `setExtra(byte[] extra)` = `setExtra0(extra, false, true)`: longer than 0xFFFF →
	/// IllegalArgumentException("invalid extra field length"); NTFS and EXTT timestamp fields set
	/// `mtime` (the ZIP64 field is only read with `doZIP64`, false here). `atime` / `ctime` are not
	/// tracked by this shim, so only the last-modified times are taken.
	pub fn set_extra(&mut self, extra: Option<Vec<i8>>) {
		if let Some(ex) = &extra {
			if ex.len() > 0xFFFF {
				throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "invalid extra field length"));
			}
			let b = as_u8(ex);
			let len = b.len();
			let mut off = 0;
			while off + 4 < len {
				let tag = get16(b, off);
				let sz = get16(b, off + 2) as usize;
				off += 4;
				if off + sz > len {
					// invalid data
					break;
				}
				match tag {
					EXTID_NTFS => {
						if sz >= 32 {
							let pos = off + 4; // reserved 4 bytes
							if get16(b, pos) == 0x0001 && get16(b, pos + 2) == 24 {
								let wtime = get64(b, pos + 4);
								if wtime != WINDOWS_TIME_NOT_AVAILABLE {
									// winTimeToFileTime: FileTime in micros; toMillis truncates.
									self.mtime = Some((wtime / 10 + WINDOWS_EPOCH_IN_MICROSECONDS) / 1000);
								}
							}
						}
					}
					EXTID_EXTT => {
						let flag = b[off];
						let sz0 = 1;
						if (flag & EXTT_FLAG_LMT) != 0 && sz0 + 4 <= sz {
							// unixTimeToFileTime(get32S(..)): seconds.
							self.mtime = Some(get32(b, off + sz0) as i32 as i64 * 1000);
						}
					}
					_ => {}
				}
				off += sz;
			}
		}
		self.extra = extra;
	}

	/// `getExtra()`.
	pub fn get_extra(&self) -> Option<Vec<i8>> {
		self.extra.clone()
	}

	/// `getName()`.
	pub fn get_name(&self) -> JStr {
		self.name.clone()
	}

	/// `getSize()`: uncompressed size, -1 if unknown.
	pub fn get_size(&self) -> i64 {
		self.size
	}

	/// `getCompressedSize()`: -1 if unknown.
	pub fn get_compressed_size(&self) -> i64 {
		self.csize
	}

	/// `getMethod()`: `STORED` or `DEFLATED`.
	pub fn get_method(&self) -> i32 {
		self.method
	}

	/// `getCrc()`.
	pub fn get_crc(&self) -> i64 {
		self.crc
	}

	/// `isDirectory()`: the name ends with `/`.
	pub fn is_directory(&self) -> bool {
		self.name.ends_with(&JStr::from("/"))
	}

	/// `toString()`: the name.
	pub fn to_jstring(&self) -> JStr {
		self.name.clone()
	}
}

/// One CEN record: the entry plus the absolute position of its LOC header.
struct CenEntry {
	entry: ZipEntry,
	loc_pos: i64,
}

/// `java.util.zip.ZipFile`. The archive bytes are read fully at construction.
pub struct ZipFile {
	name: JStr,
	data: Arc<[u8]>,
	entries: Vec<CenEntry>,
	/// `closeRequested`, shared with every stream opened from this file.
	closed: Arc<AtomicBool>,
}

struct End {
	centot: i64,
	cenlen: i64,
	cenoff: i64,
	endpos: i64,
}

/// JDK 25 `ZipFile.Source.findEND()` (from the JDK 25 class file: `javap -c -p
/// 'java.util.zip.ZipFile$Source'`). The archive is scanned backwards in 128-byte blocks
/// (`READBLOCKSZ`) that overlap by `ENDHDR`, down to the first block at or above
/// `minHDR - (READBLOCKSZ - ENDHDR)`; positions below 0 are zero-filled and never match.
fn find_end(data: &[u8]) -> JResult<End> {
	const READBLOCKSZ: i64 = 128;
	let ziplen = data.len() as i64;
	if ziplen <= 0 {
		return Err(zerror("zip file is empty"));
	}
	let min_hdr: i64 = if ziplen - END_MAXLEN as i64 > 0 { ziplen - END_MAXLEN as i64 } else { 0 };
	let min_pos: i64 = min_hdr - (READBLOCKSZ - ENDHDR as i64);
	let mut pos: i64 = ziplen - READBLOCKSZ;
	while pos >= min_pos {
		let mut i: i64 = READBLOCKSZ - ENDHDR as i64;
		while i >= 0 {
			let abs = pos + i;
			if abs >= 0 && get32(data, abs as usize) == ENDSIG {
				let a = abs as usize;
				let mut end = End {
					centot: get16(data, a + 10) as i64,
					cenlen: get32(data, a + 12) as i64,
					cenoff: get32(data, a + 16) as i64,
					endpos: abs,
				};
				let comlen = get16(data, a + 20) as i64;
				let mut ok = true;
				if end.endpos + ENDHDR as i64 + comlen != ziplen {
					// ENDSIG matched, however the size of file comment in it does not match the real
					// size. One "common" cause for this problem is some "extra" bytes are padded at
					// the end of the zipfile. Let's do some extra verification, we don't care about
					// the performance in this situation.
					let cenpos = end.endpos - end.cenlen;
					let locpos = cenpos - end.cenoff;
					// readFullyAt of 4 bytes: cenpos <= endpos, so the reads stay in the file.
					let sig_at = |p: i64, sig: u32| (p as usize) + 4 <= data.len() && get32(data, p as usize) == sig;
					if cenpos < 0 || locpos < 0 || !sig_at(cenpos, CENSIG) || !sig_at(locpos, LOCSIG) {
						ok = false;
					}
				}
				if ok {
					if comlen > 0 {
						// JAVA: readFullyAt(comment, 0, comlen, endpos + ENDHDR): RandomAccessFile.readFully
						// throws a bare EOFException when the comment runs past the end of the file
						// (before the `!= comlen` "zip comment read failed" check can be reached).
						if end.endpos + ENDHDR as i64 + comlen > ziplen {
							return Err(JavaThrowable::without_message(&EOF_EXCEPTION));
						}
					}
					// ZIP64 END locator (an IOException while reading it returns `end` as is).
					if end.endpos >= ZIP64_LOCHDR as i64 && get32(data, a - ZIP64_LOCHDR) == ZIP64_LOCSIG {
						let end64pos = get64(data, a - ZIP64_LOCHDR + 8);
						if end64pos >= 0
							&& (end64pos as u64).checked_add(ZIP64_ENDHDR as u64).is_some_and(|e| e <= ziplen as u64)
							&& get32(data, end64pos as usize) == ZIP64_ENDSIG
						{
							let p = end64pos as usize;
							let cenlen64 = get64(data, p + 40);
							let cenoff64 = get64(data, p + 48);
							let centot64 = get64(data, p + 32);
							let mismatch = (cenlen64 != end.cenlen && end.cenlen != ZIP64_MAGICVAL)
								|| (cenoff64 != end.cenoff && end.cenoff != ZIP64_MAGICVAL)
								|| (centot64 != end.centot && end.centot != ZIP64_MAGICCOUNT);
							if !mismatch {
								end = End { centot: centot64, cenlen: cenlen64, cenoff: cenoff64, endpos: end64pos };
							}
						}
					}
					return Ok(end);
				}
			}
			i -= 1;
		}
		pos -= READBLOCKSZ - ENDHDR as i64;
	}
	Err(zerror("zip END header not found"))
}

/// Applies the ZIP64 extended-information extra field (CEN form) to sizes / LOC offset that are
/// stored as `0xFFFFFFFF`.
fn apply_zip64_extra(extra: &[u8], size: &mut i64, csize: &mut i64, locoff: &mut i64) {
	let mut off = 0;
	while off + 4 <= extra.len() {
		let tag = get16(extra, off);
		let sz = get16(extra, off + 2) as usize;
		off += 4;
		if off + sz > extra.len() {
			break;
		}
		if tag == ZIP64_EXTID {
			let mut p = off;
			let lim = off + sz;
			for v in [&mut *size, &mut *csize, &mut *locoff] {
				if *v == ZIP64_MAGICVAL {
					if p + 8 > lim {
						break;
					}
					*v = get64(extra, p);
					p += 8;
				}
			}
		}
		off += sz;
	}
}

/// JDK 25 `ZipFile.Source.MAX_CEN_SIZE` (`ArraysSupport.SOFT_MAX_ARRAY_LENGTH`).
const MAX_CEN_SIZE: i64 = 2_147_483_639;

/// JDK 25 `ZipFile.Source.countCENHeaders(byte[] cen)`.
fn count_cen_headers(cen: &[u8]) -> JResult<usize> {
	let mut count = 0usize;
	let mut p: i64 = 0;
	while p <= cen.len() as i64 - CENHDR as i64 {
		let u = p as usize;
		let size = (CENHDR + get16(cen, u + 28) as usize + get16(cen, u + 30) as usize + get16(cen, u + 32) as usize) as i64;
		if p > cen.len() as i64 - size {
			return Err(zerror("invalid CEN header (bad header size)"));
		}
		p += size;
		count += 1;
	}
	Ok(count)
}

/// JDK 25 `ZipFile.Source.checkZip64ExtraFieldValues(int off, int blockSize, long csize, long size,
/// long locoff, int diskNo)`.
fn check_zip64_extra_field_values(cen: &[u8], mut off: usize, mut block_size: usize, csize: i64, size: i64, locoff: i64, disk_no: u16) -> JResult<()> {
	// if ZIP64_EXTID blocksize == 0, which may occur with some older versions of Apache Ant and
	// Commons Compress, validate csize and size to make sure neither field == ZIP64_MAGICVAL
	if block_size == 0 {
		if csize == ZIP64_MAGICVAL || size == ZIP64_MAGICVAL || locoff == ZIP64_MAGICVAL || disk_no as i64 == ZIP64_MAGICCOUNT {
			return Err(zerror("Invalid CEN header (invalid zip64 extra data field size)"));
		}
		// Only validate the ZIP64_EXTID data if the block size > 0
		return Ok(());
	}
	// JAVA: isZip64ExtBlockSizeValid
	let expected = if csize == ZIP64_MAGICVAL { 8 } else { 0 }
		+ if size == ZIP64_MAGICVAL { 8 } else { 0 }
		+ if locoff == ZIP64_MAGICVAL { 8 } else { 0 }
		+ if disk_no as i64 == ZIP64_MAGICCOUNT { 4 } else { 0 };
	if expected != block_size {
		return Err(zerror("Invalid CEN header (invalid zip64 extra data field size)"));
	}
	// Check the uncompressed size is not negative
	if size == ZIP64_MAGICVAL {
		if block_size >= 8 {
			if get64(cen, off) < 0 {
				return Err(zerror("Invalid zip64 extra block size value"));
			}
			off += 8;
			block_size -= 8;
		} else {
			return Err(zerror("Invalid Zip64 extra block, missing size"));
		}
	}
	// Check the compressed size is not negative
	if csize == ZIP64_MAGICVAL {
		if block_size >= 8 {
			if get64(cen, off) < 0 {
				return Err(zerror("Invalid zip64 extra block compressed size value"));
			}
			off += 8;
			block_size -= 8;
		} else {
			return Err(zerror("Invalid Zip64 extra block, missing compressed size"));
		}
	}
	// Check the LOC offset is not negative
	if locoff == ZIP64_MAGICVAL {
		if block_size >= 8 {
			if get64(cen, off) < 0 {
				return Err(zerror("Invalid zip64 extra block LOC OFFSET value"));
			}
		} else {
			return Err(zerror("Invalid Zip64 extra block, missing LOC offset value"));
		}
	}
	Ok(())
}

/// JDK 25 `ZipFile.Source.checkExtraFields(int cenPos, int startingOffset, int extraFieldLen)`.
fn check_extra_fields(cen: &[u8], cen_pos: usize, starting_offset: usize, extra_field_len: usize) -> JResult<()> {
	// extraFieldLen is a 16-bit field: never > 0xFFFF ("invalid extra field length")
	let extra_end_offset = starting_offset + extra_field_len;
	if extra_end_offset > cen.len() {
		return Err(zerror("Invalid CEN header (extra data field size too long)"));
	}
	let mut current_offset = starting_offset;
	while current_offset + 4 <= extra_end_offset {
		let tag = get16(cen, current_offset);
		current_offset += 2;
		let tag_block_size = get16(cen, current_offset) as usize;
		current_offset += 2;
		if current_offset + tag_block_size > extra_end_offset {
			// JAVA: String.format("...tag: 0x%04x at %d)", tag, cenPos)
			return Err(zerror(format!(
				"Invalid CEN header (invalid extra data field size for tag: 0x{:04x} at {})",
				tag, cen_pos
			)));
		}
		if tag == ZIP64_EXTID {
			check_zip64_extra_field_values(
				cen,
				current_offset,
				tag_block_size,
				get32(cen, cen_pos + 20) as i64,
				get32(cen, cen_pos + 24) as i64,
				get32(cen, cen_pos + 42) as i64,
				get16(cen, cen_pos + 34),
			)?;
		}
		current_offset += tag_block_size;
	}
	Ok(())
}

/// JDK 25 `ZipFile.Source.checkAndAddEntry(int pos, int index, ZipCoder zc)`, with the entry
/// built eagerly (Java builds it lazily in `getZipEntry`). The caller advances with `nextEntryPos`.
fn check_and_add_entry(cen: &[u8], pos: usize, locpos: i64) -> JResult<CenEntry> {
	if get32(cen, pos) != CENSIG {
		return Err(zerror("invalid CEN header (bad signature)"));
	}
	let method = get16(cen, pos + 10) as i32;
	let flag = get16(cen, pos + 8);
	if flag & 1 != 0 {
		return Err(zerror("invalid CEN header (encrypted entry)"));
	}
	if method != STORED && method != DEFLATED {
		return Err(zerror(format!("invalid CEN header (bad compression method: {})", method)));
	}
	let entry_pos = pos + CENHDR;
	let nlen = get16(cen, pos + 28) as usize;
	let elen = get16(cen, pos + 30) as usize;
	let clen = get16(cen, pos + 32) as usize;
	let header_size = CENHDR + nlen + clen + elen;
	// headerSize includes the comment: an entry whose name, extra or comment runs past the CEN
	// is rejected here
	if header_size > 0xFFFF || pos as i64 > cen.len() as i64 - header_size as i64 {
		return Err(zerror("invalid CEN header (bad header size)"));
	}
	let censiz = get32(cen, pos + 20) as i64;
	let cenlen = get32(cen, pos + 24) as i64;
	let cenoff = get32(cen, pos + 42) as i64;
	if elen > 0 {
		// JAVA: `&& !DISABLE_ZIP64_EXTRA_VALIDATION` (system property, not set by jadx)
		check_extra_fields(cen, pos, entry_pos + nlen, elen)?;
	} else if censiz == ZIP64_MAGICVAL
		|| cenlen == ZIP64_MAGICVAL
		|| cenoff == ZIP64_MAGICVAL
		|| get16(cen, pos + 34) as i64 == ZIP64_MAGICCOUNT
	{
		return Err(zerror("Invalid CEN header (invalid zip64 extra len size)"));
	}
	// JAVA: try { zc.checkedHash(cen, entryPos, nlen); ...; if (clen > 0) zc.toString(cen, comment) }
	// catch (Exception e) { zerror("invalid CEN header (bad entry name or comment)") }: the UTF-8
	// coder decodes with newStringUTF8NoRepl, which throws on malformed input.
	let name = match std::str::from_utf8(&cen[entry_pos..entry_pos + nlen]) {
		Ok(s) => JStr::from(s),
		Err(_) => return Err(zerror("invalid CEN header (bad entry name or comment)")),
	};
	if clen > 0 {
		let start = entry_pos + nlen + elen;
		if std::str::from_utf8(&cen[start..start + clen]).is_err() {
			return Err(zerror("invalid CEN header (bad entry name or comment)"));
		}
	}
	let mut size = cenlen;
	let mut csize = censiz;
	let mut locoff = cenoff;
	let ext_start = entry_pos + nlen;
	if elen != 0 {
		apply_zip64_extra(&cen[ext_start..ext_start + elen], &mut size, &mut csize, &mut locoff);
	}
	Ok(CenEntry {
		entry: ZipEntry {
			size,
			csize,
			method,
			crc: get32(cen, pos + 16) as i64,
			xdostime: get32(cen, pos + 12) as i64,
			csize_set: false,
			..ZipEntry::with_name(name)
		},
		loc_pos: locpos + locoff,
	})
}

/// JDK 25 `ZipFile.Source.initCEN(int knownTotal, ZipCoder zc)`.
fn read_cen(data: &[u8], end: &End) -> JResult<Vec<CenEntry>> {
	// an END header at the start of the file: an empty zip, no CEN checks
	if end.endpos == 0 {
		return Ok(Vec::new());
	}
	if end.cenlen > end.endpos {
		return Err(zerror("invalid END header (bad central directory size)"));
	}
	let cenpos = end.endpos - end.cenlen; // position of CEN table
	// Get position of first local file (LOC) header, taking into account that there may be a
	// stub prefixed to the zip file.
	let locpos = cenpos - end.cenoff;
	if locpos < 0 {
		return Err(zerror("invalid END header (bad central directory offset)"));
	}
	if end.cenlen > MAX_CEN_SIZE {
		return Err(zerror("invalid END header (central directory size too large)"));
	}
	if end.centot < 0 || end.centot > end.cenlen / CENHDR as i64 {
		return Err(zerror("invalid END header (total entries count too large)"));
	}
	// JAVA: readFullyAt(cen, 0, cenlen, cenpos): cenpos + cenlen == endpos, inside the file
	if (cenpos as u64) + (end.cenlen as u64) > data.len() as u64 {
		return Err(JavaThrowable::without_message(&EOF_EXCEPTION));
	}
	let cen = &data[cenpos as usize..(cenpos + end.cenlen) as usize];
	// JAVA: total = Math.toIntExact(end.centot), an entries[] of total * 3; when it fills up, the
	// headers are counted (`countCENHeaders`) and the scan restarts with that total
	let mut total = end.centot as usize;
	'scan: loop {
		let mut entries = Vec::with_capacity(total.min(1 << 16));
		let limit: i64 = cen.len() as i64 - CENHDR as i64;
		let mut pos: i64 = 0;
		while pos <= limit {
			if entries.len() >= total {
				total = count_cen_headers(cen)?;
				continue 'scan;
			}
			let p = pos as usize;
			entries.push(check_and_add_entry(cen, p, locpos)?);
			// JAVA: nextEntryPos(pos, entryPos, nlen)
			pos += (CENHDR + get16(cen, p + 28) as usize + get16(cen, p + 32) as usize + get16(cen, p + 30) as usize) as i64;
		}
		if pos != cen.len() as i64 {
			return Err(zerror("invalid CEN header (bad header size)"));
		}
		return Ok(entries);
	}
}

impl ZipFile {
	/// `new ZipFile(File file)`: `ZipException` for a malformed archive, `IOException` when the
	/// file cannot be read. `ZipFile(File)` callers pass the `File`'s path.
	pub fn new(file: impl AsRef<Path>) -> JResult<ZipFile> {
		let path = file.as_ref();
		let name = JStr::from(path.to_string_lossy().into_owned());
		let data: Vec<u8> = std::fs::read(path).map_err(|e| {
			JavaThrowable::new(&IO_EXCEPTION, format!("{} ({})", path.display(), e))
		})?;
		ZipFile::from_bytes(name, data)
	}

	/// An archive from in-memory bytes (no Java equivalent; `name` is what `getName()` returns).
	pub fn from_bytes(name: JStr, data: Vec<u8>) -> JResult<ZipFile> {
		let end = find_end(&data)?;
		let entries = read_cen(&data, &end)?;
		Ok(ZipFile { name, data: Arc::from(data), entries, closed: Arc::new(AtomicBool::new(false)) })
	}

	fn ensure_open(&self) {
		if self.closed.load(Ordering::SeqCst) {
			throw(JavaThrowable::new(&ILLEGAL_STATE_EXCEPTION, "zip file closed"));
		}
	}

	/// `getName()`: the path of the archive.
	pub fn get_name(&self) -> JStr {
		self.name.clone()
	}

	/// `size()`: number of entries; `IllegalStateException("zip file closed")` after `close()`.
	pub fn size(&self) -> i32 {
		self.ensure_open();
		self.entries.len() as i32
	}

	/// `entries()`: entries in central-directory order; `IllegalStateException` after `close()`.
	pub fn entries(&self) -> ZipEntries {
		self.ensure_open();
		ZipEntries { entries: self.entries.iter().map(|e| e.entry.clone()).collect(), idx: 0 }
	}

	fn find_pos(&self, name: &JStr) -> Option<&CenEntry> {
		// Java's hash chain finds the most recently added (last in CEN order) duplicate first.
		self.entries.iter().rev().find(|e| &e.entry.name == name)
	}

	/// `getEntry(String name)`: `None` when absent.
	pub fn get_entry(&self, name: &JStr) -> Option<ZipEntry> {
		self.ensure_open();
		self.find_pos(name).map(|e| e.entry.clone())
	}

	/// `getInputStream(ZipEntry entry)`: looked up by name. `IllegalStateException` after
	/// `close()`. Java returns `null` for an entry not in this archive; that case throws
	/// `NullPointerException` here (ported callers dereference the result immediately).
	pub fn get_input_stream(&self, entry: &ZipEntry) -> JResult<Box<dyn InputStream>> {
		self.ensure_open();
		let cen = match self.find_pos(&entry.name) {
			Some(c) => c,
			None => throw(JavaThrowable::new(
				&NULL_POINTER_EXCEPTION,
				"ZipFile.getInputStream returned null (entry not found)",
			)),
		};
		let e = &cen.entry;
		let zfin = ZipFileInputStream {
			data: self.data.clone(),
			zip_closed: self.closed.clone(),
			pos: cen.loc_pos,
			rem: e.csize,
			data_offset_ready: false,
		};
		match e.method {
			STORED => Ok(Box::new(zfin)),
			DEFLATED => {
				let mut size = e.size + 2;
				if size > 65536 {
					size = 8192;
				}
				if size <= 0 {
					size = 4096;
				}
				let mut s = InflaterInputStream::new(Box::new(zfin), Inflater::new(true), size as i32);
				s.zip_entry_size = Some(e.size);
				Ok(Box::new(s))
			}
			_ => Err(zerror("invalid compression method")),
		}
	}

	/// `close()`: later reads from streams opened on this file fail with
	/// `ZipException("ZipFile closed")`; idempotent.
	pub fn close(&mut self) -> JResult<()> {
		self.closed.store(true, Ordering::SeqCst);
		Ok(())
	}
}

/// `Enumeration<? extends ZipEntry>` returned by `ZipFile.entries()`.
pub struct ZipEntries {
	entries: Vec<ZipEntry>,
	idx: usize,
}

impl ZipEntries {
	/// `hasMoreElements()`.
	pub fn has_more_elements(&self) -> bool {
		self.idx < self.entries.len()
	}

	/// `nextElement()`: `NoSuchElementException` when exhausted.
	pub fn next_element(&mut self) -> ZipEntry {
		if !self.has_more_elements() {
			throw(JavaThrowable::without_message(&NO_SUCH_ELEMENT_EXCEPTION));
		}
		self.idx += 1;
		self.entries[self.idx - 1].clone()
	}
}

impl Iterator for ZipEntries {
	type Item = ZipEntry;
	fn next(&mut self) -> Option<ZipEntry> {
		if self.has_more_elements() { Some(self.next_element()) } else { None }
	}
}

/// `ZipFile.ZipFileInputStream`: the raw (stored or compressed) bytes of one entry.
struct ZipFileInputStream {
	data: Arc<[u8]>,
	zip_closed: Arc<AtomicBool>,
	/// LOC position until the data offset is resolved, then the current data position.
	pos: i64,
	rem: i64,
	data_offset_ready: bool,
}

impl ZipFileInputStream {
	fn ensure_open_or_zip_exception(&self) -> JResult<()> {
		if self.zip_closed.load(Ordering::SeqCst) {
			return Err(zerror("ZipFile closed"));
		}
		Ok(())
	}

	/// `initDataOffset()`: skip the LOC header.
	fn init_data_offset(&mut self) -> JResult<()> {
		if self.data_offset_ready {
			return Ok(());
		}
		let p = self.pos;
		if p < 0 || (p as u64) + LOCHDR as u64 > self.data.len() as u64 {
			return Err(zerror("ZipFile error reading zip file"));
		}
		let loc = &self.data[p as usize..p as usize + LOCHDR];
		if get32(loc, 0) != LOCSIG {
			return Err(zerror("ZipFile invalid LOC header (bad signature)"));
		}
		self.pos = p + LOCHDR as i64 + get16(loc, 26) as i64 + get16(loc, 28) as i64;
		self.data_offset_ready = true;
		Ok(())
	}
}

impl InputStream for ZipFileInputStream {
	fn read(&mut self) -> JResult<i32> {
		let mut b = [0i8; 1];
		if self.read_byte_arr_int_int(&mut b, 0, 1)? == 1 { Ok((b[0] as u8) as i32) } else { Ok(-1) }
	}

	fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		self.ensure_open_or_zip_exception()?;
		self.init_data_offset()?;
		if self.rem == 0 {
			return Ok(-1);
		}
		if bad_range(b.len(), off, len) {
			throw(JavaThrowable::without_message(&INDEX_OUT_OF_BOUNDS_EXCEPTION));
		}
		let mut len = len as i64;
		if len > self.rem {
			len = self.rem;
		}
		if len <= 0 {
			return Ok(0);
		}
		if self.pos < 0 {
			return Err(JavaThrowable::new(&IO_EXCEPTION, "Negative seek offset"));
		}
		let start = self.pos as usize;
		if start >= self.data.len() {
			return Ok(-1);
		}
		let n = (len as usize).min(self.data.len() - start);
		as_u8_mut(&mut b[off as usize..off as usize + n]).copy_from_slice(&self.data[start..start + n]);
		self.pos += n as i64;
		self.rem -= n as i64;
		Ok(n as i32)
	}

	fn skip(&mut self, n: i64) -> JResult<i64> {
		self.ensure_open_or_zip_exception()?;
		self.init_data_offset()?;
		let n = if n > self.rem { self.rem } else { n };
		self.pos += n;
		self.rem -= n;
		Ok(n)
	}

	fn available(&mut self) -> JResult<i32> {
		Ok(if self.rem > i32::MAX as i64 { i32::MAX } else { self.rem as i32 })
	}

	fn close(&mut self) -> JResult<()> {
		self.rem = 0;
		Ok(())
	}
}

/// `java.util.zip.Adler32`.
#[derive(Clone, Debug)]
pub struct Adler32 {
	adler: u32,
}

impl Default for Adler32 {
	fn default() -> Self {
		Adler32::new()
	}
}

impl Adler32 {
	const BASE: u32 = 65521;

	/// `new Adler32()`.
	pub fn new() -> Adler32 {
		Adler32 { adler: 1 }
	}

	/// `update(byte[] b, int off, int len)`; `Preconditions.checkFromIndexSize` failures throw
	/// `ArrayIndexOutOfBoundsException` like the JDK.
	pub fn update(&mut self, b: &[i8], off: i32, len: i32) {
		if (off | len) < 0 || len > (b.len() as i32).wrapping_sub(off) {
			throw(JavaThrowable::new(
				&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION,
				format!("Range [{off}, {off} + {len}) out of bounds for length {}", b.len()),
			));
		}
		let mut a = self.adler & 0xffff;
		let mut s2 = self.adler >> 16;
		for chunk in b[off as usize..(off + len) as usize].chunks(5552) {
			for &x in chunk {
				a += (x as u8) as u32;
				s2 += a;
			}
			a %= Self::BASE;
			s2 %= Self::BASE;
		}
		self.adler = (s2 << 16) | a;
	}

	/// `update(byte[] b)`.
	pub fn update_bytes(&mut self, b: &[i8]) {
		self.update(b, 0, b.len() as i32);
	}

	/// `reset()`.
	pub fn reset(&mut self) {
		self.adler = 1;
	}

	/// `getValue()`.
	pub fn get_value(&self) -> i64 {
		self.adler as i64
	}
}

// ---------------------------------------------------------------------------------------------
// CRC32
// ---------------------------------------------------------------------------------------------

/// `java.util.zip.CRC32` (IEEE 802.3 polynomial, as zlib's `crc32`).
#[derive(Clone, Debug, Default)]
pub struct CRC32 {
	crc: u32,
}

fn crc32_table() -> &'static [u32; 256] {
	use std::sync::OnceLock;
	static TABLE: OnceLock<[u32; 256]> = OnceLock::new();
	TABLE.get_or_init(|| {
		let mut t = [0u32; 256];
		for (n, slot) in t.iter_mut().enumerate() {
			let mut c = n as u32;
			for _ in 0..8 {
				c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
			}
			*slot = c;
		}
		t
	})
}

impl CRC32 {
	/// `new CRC32()`.
	pub fn new() -> CRC32 {
		CRC32 { crc: 0 }
	}

	fn update_u8(&mut self, b: &[u8]) {
		let t = crc32_table();
		let mut c = !self.crc;
		for &x in b {
			c = t[((c ^ x as u32) & 0xFF) as usize] ^ (c >> 8);
		}
		self.crc = !c;
	}

	/// `update(int b)`: the low 8 bits.
	pub fn update_int(&mut self, b: i32) {
		self.update_u8(&[b as u8]);
	}

	/// `update(byte[] b, int off, int len)`: bad range → ArrayIndexOutOfBoundsException.
	pub fn update(&mut self, b: &[i8], off: i32, len: i32) {
		if bad_range(b.len(), off, len) {
			// Preconditions.checkFromIndexSize(off, len, b.length, Preconditions.AIOOBE_FORMATTER)
			throw(JavaThrowable::new(
				&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION,
				format!("Range [{off}, {off} + {len}) out of bounds for length {}", b.len()),
			));
		}
		self.update_u8(as_u8(&b[off as usize..(off + len) as usize]));
	}

	/// `update(byte[] b)`.
	pub fn update_bytes(&mut self, b: &[i8]) {
		self.update_u8(as_u8(b));
	}

	/// `reset()`.
	pub fn reset(&mut self) {
		self.crc = 0;
	}

	/// `getValue()`.
	pub fn get_value(&self) -> i64 {
		self.crc as i64
	}
}

// ---------------------------------------------------------------------------------------------
// DOS time (java.util.zip.ZipUtils), in the default time zone
// ---------------------------------------------------------------------------------------------

mod dos_time {
	use chrono::{DateTime, Datelike, Local, NaiveDate, NaiveDateTime, TimeDelta, TimeZone, Timelike};

	use super::DOSTIME_BEFORE_1980;

	/// `javaEpochToLocalDateTime(time)`; `None` outside chrono's range.
	fn local(time: i64) -> Option<NaiveDateTime> {
		DateTime::from_timestamp_millis(time).map(|t| t.with_timezone(&Local).naive_local())
	}

	pub(super) fn local_year(time: i64) -> i32 {
		local(time).map_or(i32::MIN, |l| l.year())
	}

	/// `javaToDosTime(LocalDateTime)`: int arithmetic, masked to 32 bits.
	fn java_to_dos_time(ldt: &NaiveDateTime) -> i64 {
		let year = ldt.year().wrapping_sub(1980);
		let v = year.wrapping_shl(25)
			| (ldt.month() as i32) << 21
			| (ldt.day() as i32) << 16
			| (ldt.hour() as i32) << 11
			| (ldt.minute() as i32) << 5
			| (ldt.second() as i32) >> 1;
		v as u32 as i64
	}

	/// `ZipUtils.javaToExtendedDosTime(long time)`.
	pub(super) fn java_to_extended_dos_time(time: i64) -> i64 {
		match local(time) {
			Some(ldt) if ldt.year() >= 1980 => java_to_dos_time(&ldt) + ((time % 2000) << 32),
			_ => DOSTIME_BEFORE_1980,
		}
	}

	/// Epoch millis of a local date-time: `ldt.toEpochSecond(rules.getOffset(ldt))` (overlap →
	/// earlier offset; gap → the offset before the transition).
	fn local_to_millis(ldt: &NaiveDateTime) -> i64 {
		let offset = match Local.offset_from_local_datetime(ldt).earliest() {
			Some(o) => o,
			None => Local.offset_from_local_datetime(&(*ldt - TimeDelta::hours(3))).earliest().unwrap_or_else(|| {
				Local.offset_from_utc_datetime(ldt)
			}),
		};
		let secs = ldt.and_utc().timestamp() - offset.local_minus_utc() as i64;
		secs * 1000
	}

	/// `ZipUtils.dosToJavaTime(long dtime)`; out-of-range fields are normalised like the
	/// deprecated `new Date(y, m, d, h, mi, s)` the JDK falls back to.
	fn dos_to_java_time(dtime: i64) -> i64 {
		let year = (((dtime >> 25) & 0x7f) + 1980) as i32;
		let month = ((dtime >> 21) & 0x0f) as i64;
		let day = ((dtime >> 16) & 0x1f) as i64;
		let hour = ((dtime >> 11) & 0x1f) as i64;
		let minute = ((dtime >> 5) & 0x3f) as i64;
		let second = ((dtime << 1) & 0x3e) as i64;
		let base = NaiveDate::from_ymd_opt(year, 1, 1).unwrap();
		let date = if month == 0 {
			NaiveDate::from_ymd_opt(year - 1, 12, 1).unwrap()
		} else {
			base.checked_add_months(chrono::Months::new((month - 1) as u32)).unwrap()
		};
		let ldt = date.and_hms_opt(0, 0, 0).unwrap()
			+ TimeDelta::days(day - 1)
			+ TimeDelta::hours(hour)
			+ TimeDelta::minutes(minute)
			+ TimeDelta::seconds(second);
		local_to_millis(&ldt)
	}

	/// `ZipUtils.extendedDosToJavaTime(long xdostime)`.
	pub(super) fn extended_dos_to_java_time(xdostime: i64) -> i64 {
		dos_to_java_time(xdostime) + (xdostime >> 32)
	}
}

// ---------------------------------------------------------------------------------------------
// ZipOutputStream / JarOutputStream
// ---------------------------------------------------------------------------------------------

const EXTSIG: u32 = 0x0807_4b50;
const EXTID_EXTT: u16 = 0x5455;
const EXTT_FLAG_LMT: u8 = 0x1;
/// `ZipConstants64.EXTID_NTFS`.
const EXTID_NTFS: u16 = 0x000a;
/// `ZipUtils.WINDOWS_TIME_NOT_AVAILABLE`.
const WINDOWS_TIME_NOT_AVAILABLE: i64 = i64::MIN;
/// `ZipUtils.WINDOWS_EPOCH_IN_MICROSECONDS`.
const WINDOWS_EPOCH_IN_MICROSECONDS: i64 = -11_644_473_600_000_000;
const USE_UTF8: i32 = 0x800;
const JAR_MAGIC: u16 = 0xCAFE;
/// `Deflater.DEFAULT_COMPRESSION`.
pub const DEFAULT_COMPRESSION: i32 = -1;

#[derive(Clone)]
struct XEntry {
	entry: ZipEntry,
	offset: i64,
}

/// `java.util.zip.ZipOutputStream`.
///
/// Divergences (DIVERGENCES.md): DEFLATED entry data is buffered until `closeEntry()` and then
/// compressed by `miniz_oxide` at the same level (the compressed bytes differ from zlib's; the
/// archive structure, headers, flags, data descriptors and messages are the JDK's). Per-entry ZIP64
/// extra fields (entries or offsets ≥ 4 GiB) and NTFS timestamps (times past 2106) are not
/// written; the ZIP64 END records for ≥ 65535 entries are.
pub struct ZipOutputStream<O: OutputStream> {
	out: O,
	xentries: Vec<XEntry>,
	names: std::collections::HashSet<JStr>,
	/// JAVA: `current` — index of the current entry in `xentries` (added before `writeLOC`).
	current: Option<usize>,
	/// Uncompressed data of the current DEFLATED entry.
	pending: Vec<u8>,
	/// The finished Deflater's state `(bytesRead, bytesWritten)`; `None` until the current
	/// DEFLATED entry's data has been compressed and written (cleared by `def.reset()`).
	deflated: Option<(i64, i64)>,
	crc: CRC32,
	written: i64,
	locoff: i64,
	comment: Option<Vec<u8>>,
	method: i32,
	level: i32,
	finished: bool,
	closed: bool,
}

fn name_bytes(s: &JStr) -> Vec<u8> {
	super::io::get_bytes(s, super::io::Charset::UTF_8).iter().map(|&b| b as u8).collect()
}

/// `version(e)`: 20 for DEFLATED, 10 for STORED.
fn version(e: &ZipEntry) -> JResult<u16> {
	match e.method {
		DEFLATED => Ok(20),
		STORED => Ok(10),
		_ => Err(zerror("unsupported compression method")),
	}
}

/// `getExtraLen(extra)`: length without EXTT and ZIP64 fields.
fn get_extra_len(extra: Option<&[u8]>) -> usize {
	let Some(extra) = extra else { return 0 };
	let len = extra.len();
	let mut skipped = 0;
	let mut off = 0;
	while off + 4 <= len {
		let tag = get16(extra, off);
		let sz = get16(extra, off + 2) as usize;
		if off + 4 + sz > len {
			break;
		}
		if tag == EXTID_EXTT || tag == ZIP64_EXTID {
			skipped += sz + 4;
		}
		off += sz + 4;
	}
	len - skipped
}

impl<O: OutputStream> ZipOutputStream<O> {
	/// `new ZipOutputStream(OutputStream out)` (UTF-8 names).
	pub fn new(out: O) -> ZipOutputStream<O> {
		ZipOutputStream {
			out,
			xentries: Vec::new(),
			names: std::collections::HashSet::new(),
			current: None,
			pending: Vec::new(),
			deflated: None,
			crc: CRC32::new(),
			written: 0,
			locoff: 0,
			comment: None,
			method: DEFLATED,
			level: DEFAULT_COMPRESSION,
			finished: false,
			closed: false,
		}
	}

	pub fn get_ref(&self) -> &O {
		&self.out
	}

	pub fn get_mut(&mut self) -> &mut O {
		&mut self.out
	}

	fn ensure_open(&self) -> JResult<()> {
		if self.closed {
			return Err(JavaThrowable::new(&IO_EXCEPTION, "Stream closed"));
		}
		Ok(())
	}

	/// `setComment(String comment)`: over 0xFFFF bytes → IllegalArgumentException("ZIP file comment too long.").
	pub fn set_comment(&mut self, comment: Option<&JStr>) {
		let bytes = comment.map(name_bytes);
		if bytes.as_ref().is_some_and(|b| b.len() > 0xFFFF) {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "ZIP file comment too long."));
		}
		self.comment = bytes;
	}

	/// `setMethod(int method)`: default method for entries that do not set one.
	pub fn set_method(&mut self, method: i32) {
		if method != DEFLATED && method != STORED {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "invalid compression method"));
		}
		self.method = method;
	}

	/// `setLevel(int level)`: 0..=9 or `DEFAULT_COMPRESSION`.
	pub fn set_level(&mut self, level: i32) {
		if !(0..=9).contains(&level) && level != DEFAULT_COMPRESSION {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "invalid compression level"));
		}
		self.level = level;
	}

	fn write_raw(&mut self, b: &[u8]) -> JResult<()> {
		self.out.write_byte_arr(as_i8(b))?;
		self.written += b.len() as i64;
		Ok(())
	}

	fn write_short(&mut self, v: i64) -> JResult<()> {
		self.write_raw(&(v as u16).to_le_bytes())
	}

	fn write_int(&mut self, v: i64) -> JResult<()> {
		self.write_raw(&(v as u32).to_le_bytes())
	}

	fn write_long(&mut self, v: i64) -> JResult<()> {
		self.write_raw(&v.to_le_bytes())
	}

	/// `putNextEntry(ZipEntry e)`: closes the current entry, defaults time (now) and method,
	/// then writes the LOC header.
	pub fn put_next_entry(&mut self, mut e: ZipEntry) -> JResult<()> {
		self.ensure_open()?;
		if self.current.is_some() {
			self.close_entry()?;
		}
		if e.xdostime == -1 {
			// by default, do NOT use extended timestamps in extra data, for now.
			e.set_time(super::lang::System::current_time_millis());
		}
		if e.method == -1 {
			e.method = self.method;
		}
		e.flag = 0;
		match e.method {
			DEFLATED => {
				if e.size == -1 || e.csize == -1 || e.crc == -1 || !e.csize_set {
					e.flag = 8;
				}
			}
			STORED => {
				if e.size == -1 {
					e.size = e.csize;
				} else if e.csize == -1 {
					e.csize = e.size;
				} else if e.size != e.csize {
					return Err(zerror("STORED entry where compressed != uncompressed size"));
				}
				if e.size == -1 || e.crc == -1 {
					return Err(zerror("STORED entry missing size, compressed size, or crc-32"));
				}
			}
			_ => return Err(zerror("unsupported compression method")),
		}
		if !self.names.insert(e.name.clone()) {
			return Err(zerror(format!("duplicate entry: {}", e.name)));
		}
		e.flag |= USE_UTF8;
		// JAVA: current = new XEntry(e, written); xentries.add(current); writeLOC(current);
		let idx = self.xentries.len();
		self.xentries.push(XEntry { entry: e, offset: self.written });
		self.current = Some(idx);
		let x = self.xentries[idx].clone();
		self.write_loc(&x)?;
		Ok(())
	}

	/// `closeEntry()`: finishes the current entry's data (and data descriptor).
	pub fn close_entry(&mut self) -> JResult<()> {
		self.ensure_open()?;
		let Some(idx) = self.current else { return Ok(()) };
		let crc = self.crc.get_value();
		let method = self.xentries[idx].entry.method;
		match method {
			DEFLATED => {
				// JAVA: def.finish(); while (!def.finished()) deflate(); — a finished Deflater
				// writes nothing more when closeEntry is retried after a failed check.
				let (bytes_read, bytes_written) = match self.deflated {
					Some(v) => v,
					None => {
						let level = if self.level == DEFAULT_COMPRESSION { 6 } else { self.level as u8 };
						let data = std::mem::take(&mut self.pending);
						let compressed = miniz_oxide::deflate::compress_to_vec(&data, level);
						self.write_raw(&compressed)?;
						let v = (data.len() as i64, compressed.len() as i64);
						self.deflated = Some(v);
						v
					}
				};
				let e = &mut self.xentries[idx].entry;
				if e.flag & 8 == 0 {
					// verify size, compressed size, and crc-32 settings
					if e.size != bytes_read {
						return Err(zerror(format!(
							"invalid entry size (expected {} but got {} bytes)",
							e.size, bytes_read
						)));
					}
					if e.csize != bytes_written {
						return Err(zerror(format!(
							"invalid entry compressed size (expected {} but got {} bytes)",
							e.csize, bytes_written
						)));
					}
					if e.crc != crc {
						return Err(zerror(format!(
							"invalid entry CRC-32 (expected 0x{} but got 0x{})",
							super::fmt::long_to_hex_string(e.crc),
							super::fmt::long_to_hex_string(crc)
						)));
					}
				} else {
					e.size = bytes_read;
					e.csize = bytes_written;
					e.crc = crc;
					let (c, cs, s) = (e.crc, e.csize, e.size);
					self.write_int(EXTSIG as i64)?;
					self.write_int(c)?;
					self.write_int(cs)?;
					self.write_int(s)?;
				}
				// JAVA: def.reset();
				self.deflated = None;
			}
			STORED => {
				let e = &self.xentries[idx].entry;
				let got = self.written - self.locoff;
				if e.size != got {
					return Err(zerror(format!("invalid entry size (expected {} but got {} bytes)", e.size, got)));
				}
				if e.crc != crc {
					return Err(zerror(format!(
						"invalid entry crc-32 (expected 0x{} but got 0x{})",
						super::fmt::long_to_hex_string(e.crc),
						super::fmt::long_to_hex_string(crc)
					)));
				}
			}
			_ => return Err(zerror("invalid compression method")),
		}
		self.crc.reset();
		self.current = None;
		Ok(())
	}

	/// `finish()`: closes the current entry and writes the central directory; the underlying
	/// stream stays open.
	pub fn finish(&mut self) -> JResult<()> {
		self.ensure_open()?;
		if self.finished {
			return Ok(());
		}
		if self.current.is_some() {
			self.close_entry()?;
		}
		let off = self.written;
		let xentries = std::mem::take(&mut self.xentries);
		for x in &xentries {
			self.write_cen(x)?;
		}
		let count = xentries.len() as i64;
		self.xentries = xentries;
		self.write_end(off, self.written - off, count)?;
		self.finished = true;
		Ok(())
	}

	fn write_loc(&mut self, x: &XEntry) -> JResult<()> {
		let e = &x.entry;
		let flag = e.flag;
		let name = name_bytes(&e.name);
		let extra: Option<Vec<u8>> = e.extra.as_ref().map(|v| as_u8(v).to_vec());
		let mut elen = get_extra_len(extra.as_deref());
		let umtime = e.mtime.map(|m| m / 1000); // fileTimeToUnixTime: ftime.to(SECONDS) truncates
		if umtime.is_some() {
			elen += 4 + 1 + 4;
		}
		self.write_int(LOCSIG as i64)?;
		if flag & 8 == 8 {
			self.write_short(version(e)? as i64)?;
			self.write_short(flag as i64)?;
			self.write_short(e.method as i64)?;
			self.write_int(e.xdostime)?;
			self.write_int(0)?;
			self.write_int(0)?;
			self.write_int(0)?;
		} else {
			self.write_short(version(e)? as i64)?;
			self.write_short(flag as i64)?;
			self.write_short(e.method as i64)?;
			self.write_int(e.xdostime)?;
			self.write_int(e.crc)?;
			self.write_int(e.csize)?;
			self.write_int(e.size)?;
		}
		self.write_short(name.len() as i64)?;
		self.write_short(elen as i64)?;
		self.write_raw(&name)?;
		if let Some(t) = umtime {
			self.write_extt(t)?;
		}
		self.write_extra(extra.as_deref())?;
		self.locoff = self.written;
		Ok(())
	}

	fn write_extt(&mut self, umtime: i64) -> JResult<()> {
		self.write_short(EXTID_EXTT as i64)?;
		self.write_short(5)?;
		self.write_raw(&[EXTT_FLAG_LMT])?;
		self.write_int(umtime)
	}

	/// `writeExtra(extra)`: the extra data without EXTT and ZIP64 fields.
	fn write_extra(&mut self, extra: Option<&[u8]>) -> JResult<()> {
		let Some(extra) = extra else { return Ok(()) };
		let len = extra.len();
		let mut off = 0;
		while off + 4 <= len {
			let tag = get16(extra, off);
			let sz = get16(extra, off + 2) as usize;
			if off + 4 + sz > len {
				return self.write_raw(&extra[off..]);
			}
			if tag != EXTID_EXTT && tag != ZIP64_EXTID {
				self.write_raw(&extra[off..off + sz + 4])?;
			}
			off += sz + 4;
		}
		if off < len {
			self.write_raw(&extra[off..])?;
		}
		Ok(())
	}

	fn write_cen(&mut self, x: &XEntry) -> JResult<()> {
		let e = &x.entry;
		let version = version(e)? as i64;
		let name = name_bytes(&e.name);
		let extra: Option<Vec<u8>> = e.extra.as_ref().map(|v| as_u8(v).to_vec());
		let mut elen = get_extra_len(extra.as_deref());
		let umtime = e.mtime.map(|m| m / 1000); // fileTimeToUnixTime: ftime.to(SECONDS) truncates
		if umtime.is_some() {
			elen += 4 + 1 + 4;
		}
		self.write_int(CENSIG as i64)?;
		self.write_short(version)?; // version made by
		self.write_short(version)?; // version needed to extract
		self.write_short(e.flag as i64)?;
		self.write_short(e.method as i64)?;
		self.write_int(e.xdostime)?;
		self.write_int(e.crc)?;
		self.write_int(e.csize)?;
		self.write_int(e.size)?;
		self.write_short(name.len() as i64)?;
		self.write_short(elen as i64)?;
		self.write_short(0)?; // comment length
		self.write_short(0)?; // starting disk number
		self.write_short(0)?; // internal file attributes (unused)
		self.write_int(0)?; // external file attributes (unused)
		self.write_int(x.offset)?;
		self.write_raw(&name)?;
		if let Some(t) = umtime {
			self.write_extt(t)?;
		}
		self.write_extra(extra.as_deref())
	}

	fn write_end(&mut self, off: i64, len: i64, entries: i64) -> JResult<()> {
		let mut has_zip64 = false;
		let mut xlen = len;
		let mut xoff = off;
		if xlen >= ZIP64_MAGICVAL {
			xlen = ZIP64_MAGICVAL;
			has_zip64 = true;
		}
		if xoff >= ZIP64_MAGICVAL {
			xoff = ZIP64_MAGICVAL;
			has_zip64 = true;
		}
		let mut count = entries;
		if count >= ZIP64_MAGICCOUNT {
			has_zip64 = true;
			count = ZIP64_MAGICCOUNT;
		}
		if has_zip64 {
			let off64 = self.written;
			// zip64 end of central directory record
			self.write_int(ZIP64_ENDSIG as i64)?;
			self.write_long(ZIP64_ENDHDR as i64 - 12)?;
			self.write_short(45)?;
			self.write_short(45)?;
			self.write_int(0)?;
			self.write_int(0)?;
			self.write_long(entries)?;
			self.write_long(entries)?;
			self.write_long(len)?;
			self.write_long(off)?;
			// zip64 end of central directory locator
			self.write_int(ZIP64_LOCSIG as i64)?;
			self.write_int(0)?;
			self.write_long(off64)?;
			self.write_int(1)?;
		}
		self.write_int(ENDSIG as i64)?;
		self.write_short(0)?;
		self.write_short(0)?;
		self.write_short(count)?;
		self.write_short(count)?;
		self.write_int(xlen)?;
		self.write_int(xoff)?;
		match self.comment.clone() {
			Some(c) => {
				self.write_short(c.len() as i64)?;
				self.write_raw(&c)
			}
			None => self.write_short(0),
		}
	}
}

impl<O: OutputStream> OutputStream for ZipOutputStream<O> {
	fn write(&mut self, b: i32) -> JResult<()> {
		let buf = [b as i8];
		self.write_byte_arr_int_int(&buf, 0, 1)
	}

	/// `write(byte[] b, int off, int len)`: entry data (no entry → ZipException("no current ZIP entry")).
	fn write_byte_arr_int_int(&mut self, b: &[i8], off: i32, len: i32) -> JResult<()> {
		self.ensure_open()?;
		if bad_range(b.len(), off, len) {
			throw(JavaThrowable::without_message(&INDEX_OUT_OF_BOUNDS_EXCEPTION));
		} else if len == 0 {
			return Ok(());
		}
		let Some(idx) = self.current else {
			return Err(zerror("no current ZIP entry"));
		};
		let data = &b[off as usize..(off + len) as usize];
		match self.xentries[idx].entry.method {
			DEFLATED => self.pending.extend_from_slice(as_u8(data)),
			STORED => {
				let size = self.xentries[idx].entry.size;
				if self.written - self.locoff + len as i64 > size {
					return Err(zerror("attempt to write past end of STORED entry"));
				}
				self.write_raw(as_u8(data))?;
			}
			_ => return Err(zerror("invalid compression method")),
		}
		self.crc.update_u8(as_u8(data));
		Ok(())
	}

	fn flush(&mut self) -> JResult<()> {
		self.out.flush()
	}

	/// `close()`: `finish()` then closes the underlying stream; later calls do nothing.
	fn close(&mut self) -> JResult<()> {
		if self.closed {
			return Ok(());
		}
		let finished = self.finish();
		let closed = self.out.close();
		self.closed = true;
		finished?;
		closed
	}
}

impl<O: OutputStream> super::io::Closeable for ZipOutputStream<O> {
	fn close(&mut self) -> JResult<()> {
		OutputStream::close(self)
	}
}

/// `java.util.jar.JarOutputStream`: a `ZipOutputStream` whose first entry carries the JAR magic
/// extra field (`0xCAFE`, length 0).
pub struct JarOutputStream<O: OutputStream> {
	zip: ZipOutputStream<O>,
	first_entry: bool,
}

impl<O: OutputStream> JarOutputStream<O> {
	/// `new JarOutputStream(OutputStream out)`.
	pub fn new(out: O) -> JarOutputStream<O> {
		JarOutputStream { zip: ZipOutputStream::new(out), first_entry: true }
	}

	/// `putNextEntry(ZipEntry ze)`.
	pub fn put_next_entry(&mut self, mut ze: ZipEntry) -> JResult<()> {
		if self.first_entry {
			// Make sure that extra field data for first JAR entry includes JAR magic number id.
			let has_magic = ze.extra.as_ref().is_some_and(|e| has_magic(as_u8(e)));
			if !has_magic {
				let mut edata: Vec<i8> = Vec::with_capacity(4 + ze.extra.as_ref().map_or(0, |e| e.len()));
				edata.extend_from_slice(as_i8(&JAR_MAGIC.to_le_bytes()));
				edata.extend_from_slice(&[0, 0]);
				if let Some(e) = &ze.extra {
					edata.extend_from_slice(e);
				}
				ze.set_extra(Some(edata));
			}
			self.first_entry = false;
		}
		self.zip.put_next_entry(ze)
	}

	pub fn close_entry(&mut self) -> JResult<()> {
		self.zip.close_entry()
	}

	pub fn finish(&mut self) -> JResult<()> {
		self.zip.finish()
	}

	pub fn set_comment(&mut self, comment: Option<&JStr>) {
		self.zip.set_comment(comment)
	}

	pub fn set_method(&mut self, method: i32) {
		self.zip.set_method(method)
	}

	pub fn set_level(&mut self, level: i32) {
		self.zip.set_level(level)
	}

	pub fn get_ref(&self) -> &O {
		self.zip.get_ref()
	}
}

/// `JarOutputStream.hasMagic(byte[] edata)`.
fn has_magic(edata: &[u8]) -> bool {
	let mut i = 0;
	while i + 4 <= edata.len() {
		if get16(edata, i) == JAR_MAGIC {
			return true;
		}
		i += get16(edata, i + 2) as usize + 4;
	}
	false
}

impl<O: OutputStream> OutputStream for JarOutputStream<O> {
	fn write(&mut self, b: i32) -> JResult<()> {
		self.zip.write(b)
	}
	fn write_byte_arr_int_int(&mut self, b: &[i8], off: i32, len: i32) -> JResult<()> {
		self.zip.write_byte_arr_int_int(b, off, len)
	}
	fn flush(&mut self) -> JResult<()> {
		OutputStream::flush(&mut self.zip)
	}
	fn close(&mut self) -> JResult<()> {
		OutputStream::close(&mut self.zip)
	}
}

impl<O: OutputStream> super::io::Closeable for JarOutputStream<O> {
	fn close(&mut self) -> JResult<()> {
		OutputStream::close(self)
	}
}

/// `java.util.jar`: reached as `crate::java::util::jar::{JarEntry, JarOutputStream}`.
pub mod jar {
	pub use super::{JarEntry, JarOutputStream};
}

#[cfg(test)]
mod tests {
	#[test]
	fn adler32_known_value() {
		let mut a = super::Adler32::new();
		let data: Vec<i8> = b"Wikipedia".iter().map(|&b| b as i8).collect();
		a.update_bytes(&data);
		assert_eq!(a.get_value(), 0x11E6_0398);
	}

	use super::*;
	use crate::java::exceptions::java_try;

	fn raw_hello() -> Vec<u8> {
		miniz_oxide::deflate::compress_to_vec(b"hello hello hello\n", 6)
	}

	fn i8s(b: &[u8]) -> Vec<i8> {
		b.iter().map(|&x| x as i8).collect()
	}

	#[test]
	fn inflater_raw_roundtrip() {
		let comp = raw_hello();
		let mut inf = Inflater::new(true);
		assert!(inf.needs_input());
		inf.set_input(&i8s(&comp));
		let mut out = vec![0i8; 18];
		assert_eq!(inf.inflate(&mut out).unwrap(), 18);
		assert!(inf.finished());
		assert_eq!(as_u8(&out), b"hello hello hello\n");
		assert_eq!(inf.inflate(&mut out).unwrap(), 0);
		assert_eq!(inf.get_bytes_written(), 18);
		inf.end();
		inf.end();
	}

	#[test]
	fn inflater_byte_buffer_input() {
		// ZipDeflate.decompressEntryToBytes shape: junk prefix, slice at data start, limit = size.
		let comp = raw_hello();
		let mut data = vec![7i8, 7, 7];
		data.extend(i8s(&comp));
		data.push(9);
		let mut buf = super::super::nio::ByteBuffer::wrap(data);
		buf.position_int(3);
		let mut entry = buf.slice();
		entry.limit_int(comp.len() as i32);
		let mut inf = Inflater::new(true);
		inf.set_input_byte_buffer(&mut entry);
		assert_eq!(inf.get_remaining(), comp.len() as i32);
		assert_eq!(entry.position(), 0);
		let mut out = vec![0i8; 18];
		assert_eq!(inf.inflate(&mut out).unwrap(), 18);
		assert_eq!(as_u8(&out), b"hello hello hello\n");
		inf.end();
	}

	#[test]
	fn inflater_zlib_format() {
		let comp = miniz_oxide::deflate::compress_to_vec_zlib(b"abcabcabc", 6);
		let mut inf = Inflater::new(false);
		inf.set_input(&i8s(&comp));
		let mut out = vec![0i8; 32];
		assert_eq!(inf.inflate(&mut out).unwrap(), 9);
		assert!(inf.finished());
	}

	#[test]
	fn inflater_needs_input_returns_zero() {
		let mut inf = Inflater::new(true);
		let mut out = vec![0i8; 8];
		assert_eq!(inf.inflate(&mut out).unwrap(), 0);
		assert!(inf.needs_input());
		assert!(!inf.finished());
	}

	#[test]
	fn inflater_bad_data_is_data_format_exception() {
		let mut inf = Inflater::new(true);
		// BTYPE = 11 (reserved) -> invalid block type.
		inf.set_input(&[0x07i8, 0, 0, 0]);
		let mut out = vec![0i8; 8];
		let e = inf.inflate(&mut out).unwrap_err();
		assert!(e.is_instance_of(&DATA_FORMAT_EXCEPTION));
	}

	#[test]
	fn inflater_closed_and_range_errors() {
		let mut inf = Inflater::new(true);
		let e = java_try(|| {
			let mut out = vec![0i8; 4];
			inf.inflate_range(&mut out, 2, 3)
		})
		.unwrap_err();
		assert!(e.is_instance_of(&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION));
		inf.end();
		let e = java_try(|| inf.inflate(&mut [0i8; 4])).unwrap_err();
		assert!(e.is_instance_of(&NULL_POINTER_EXCEPTION));
		assert_eq!(e.get_message().unwrap(), "Inflater has been closed");
	}

	struct Bytes {
		b: Vec<i8>,
		pos: usize,
	}

	impl InputStream for Bytes {
		fn read(&mut self) -> JResult<i32> {
			if self.pos >= self.b.len() {
				return Ok(-1);
			}
			self.pos += 1;
			Ok((self.b[self.pos - 1] as u8) as i32)
		}

		fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
			if self.pos >= self.b.len() {
				return Ok(-1);
			}
			let n = (len as usize).min(self.b.len() - self.pos);
			b[off as usize..off as usize + n].copy_from_slice(&self.b[self.pos..self.pos + n]);
			self.pos += n;
			Ok(n as i32)
		}
	}

	#[test]
	fn inflater_input_stream_small_buffer() {
		let data: Vec<u8> = (0..5000u32).map(|i| (i % 251) as u8).collect();
		let comp = miniz_oxide::deflate::compress_to_vec(&data, 6);
		let mut s = InflaterInputStream::new(Box::new(Bytes { b: i8s(&comp), pos: 0 }), Inflater::new(true), 7);
		let mut out = Vec::new();
		let mut buf = [0i8; 100];
		loop {
			let n = s.read_byte_arr_int_int(&mut buf, 0, 100).unwrap();
			if n == -1 {
				break;
			}
			out.extend_from_slice(as_u8(&buf[..n as usize]));
		}
		assert_eq!(out, data);
		assert_eq!(s.available().unwrap(), 0);
		assert_eq!(s.read().unwrap(), -1);
		s.close().unwrap();
		let e = s.read().unwrap_err();
		assert!(e.is_instance_of(&IO_EXCEPTION));
		assert_eq!(e.get_message().unwrap(), "Stream closed");
	}

	#[test]
	fn inflater_input_stream_truncated_is_eof() {
		let comp = raw_hello();
		let trunc = &comp[..comp.len() / 2];
		let mut s = InflaterInputStream::new(Box::new(Bytes { b: i8s(trunc), pos: 0 }), Inflater::new(true), 4096);
		let mut buf = [0i8; 100];
		let mut r = Ok(0);
		for _ in 0..10 {
			r = s.read_byte_arr_int_int(&mut buf, 0, 100);
			if r.is_err() {
				break;
			}
		}
		let e = r.unwrap_err();
		assert!(e.is_instance_of(&EOF_EXCEPTION));
		assert_eq!(e.get_message().unwrap(), "Unexpected end of ZLIB input stream");
	}

	#[test]
	fn inflater_input_stream_bad_size_and_skip() {
		let e = java_try(|| Ok(InflaterInputStream::new(Box::new(Bytes { b: vec![], pos: 0 }), Inflater::new(true), 0)))
			.err()
			.unwrap();
		assert!(e.is_instance_of(&ILLEGAL_ARGUMENT_EXCEPTION));
		let comp = raw_hello();
		let mut s = InflaterInputStream::new(Box::new(Bytes { b: i8s(&comp), pos: 0 }), Inflater::new(true), 64);
		assert_eq!(s.skip(6).unwrap(), 6);
		assert_eq!(s.read().unwrap(), b'h' as i32);
		assert_eq!(s.skip(1000).unwrap(), 11);
		let e = java_try(|| s.skip(-1)).unwrap_err();
		assert!(e.is_instance_of(&ILLEGAL_ARGUMENT_EXCEPTION));
	}

	/// Builds a zip with one stored and one deflated entry.
	fn build_zip(prefix: &[u8]) -> Vec<u8> {
		let mut z = prefix.to_vec();
		let mut cen = Vec::new();
		let files: [(&str, u16, &[u8]); 3] =
			[("a.txt", 0, b"stored!"), ("dir/", 0, b""), ("b.txt", 8, b"deflated deflated deflated")];
		let base = prefix.len();
		for (name, method, content) in files {
			let comp = if method == 8 { miniz_oxide::deflate::compress_to_vec(content, 6) } else { content.to_vec() };
			let off = (z.len() - base) as u32;
			z.extend_from_slice(&LOCSIG.to_le_bytes());
			z.extend_from_slice(&[20, 0, 0, 0]);
			z.extend_from_slice(&method.to_le_bytes());
			z.extend_from_slice(&[0; 8]); // time, date, crc
			z.extend_from_slice(&(comp.len() as u32).to_le_bytes());
			z.extend_from_slice(&(content.len() as u32).to_le_bytes());
			z.extend_from_slice(&(name.len() as u16).to_le_bytes());
			z.extend_from_slice(&0u16.to_le_bytes());
			z.extend_from_slice(name.as_bytes());
			z.extend_from_slice(&comp);
			cen.extend_from_slice(&CENSIG.to_le_bytes());
			cen.extend_from_slice(&[20, 0, 20, 0, 0, 0]);
			cen.extend_from_slice(&method.to_le_bytes());
			cen.extend_from_slice(&[0; 8]);
			cen.extend_from_slice(&(comp.len() as u32).to_le_bytes());
			cen.extend_from_slice(&(content.len() as u32).to_le_bytes());
			cen.extend_from_slice(&(name.len() as u16).to_le_bytes());
			cen.extend_from_slice(&[0; 12]); // elen, clen, disk, iattr, eattr
			cen.extend_from_slice(&off.to_le_bytes());
			cen.extend_from_slice(name.as_bytes());
		}
		let cenoff = (z.len() - base) as u32;
		z.extend_from_slice(&cen);
		z.extend_from_slice(&ENDSIG.to_le_bytes());
		z.extend_from_slice(&[0; 4]);
		z.extend_from_slice(&3u16.to_le_bytes());
		z.extend_from_slice(&3u16.to_le_bytes());
		z.extend_from_slice(&(cen.len() as u32).to_le_bytes());
		z.extend_from_slice(&cenoff.to_le_bytes());
		z.extend_from_slice(&0u16.to_le_bytes());
		z
	}

	fn read_all(s: &mut dyn InputStream) -> Vec<u8> {
		let mut out = Vec::new();
		let mut buf = [0i8; 5];
		loop {
			let n = s.read_byte_arr_int_int(&mut buf, 0, 5).unwrap();
			if n == -1 {
				return out;
			}
			out.extend_from_slice(as_u8(&buf[..n as usize]));
		}
	}

	#[test]
	fn zip_file_entries_and_streams() {
		for prefix in [&b""[..], &b"PREPENDED-STUB"[..]] {
			let mut zf = ZipFile::from_bytes(JStr::from("t.zip"), build_zip(prefix)).unwrap();
			assert_eq!(zf.size(), 3);
			let mut en = zf.entries();
			let a = en.next_element();
			let d = en.next_element();
			let b = en.next_element();
			assert!(!en.has_more_elements());
			let e = java_try(|| Ok(en.next_element())).err().unwrap();
			assert!(e.is_instance_of(&NO_SUCH_ELEMENT_EXCEPTION));
			assert_eq!(a.get_name(), "a.txt");
			assert_eq!(a.get_size(), 7);
			assert_eq!(a.get_compressed_size(), 7);
			assert!(!a.is_directory());
			assert!(d.is_directory());
			assert_eq!(b.get_size(), 26);
			assert_eq!(b.get_method(), DEFLATED);
			assert_eq!(read_all(&mut *zf.get_input_stream(&a).unwrap()), b"stored!");
			assert_eq!(read_all(&mut *zf.get_input_stream(&b).unwrap()), b"deflated deflated deflated");
			let mut open = zf.get_input_stream(&a).unwrap();
			zf.close().unwrap();
			let e = open.read().unwrap_err();
			assert!(e.is_instance_of(&ZIP_EXCEPTION));
			let e = java_try(|| Ok(zf.entries())).err().unwrap();
			assert!(e.is_instance_of(&ILLEGAL_STATE_EXCEPTION));
			assert_eq!(e.get_message().unwrap(), "zip file closed");
		}
	}

	#[test]
	fn zip_file_errors() {
		let e = ZipFile::from_bytes(JStr::from("e"), vec![]).err().unwrap();
		assert_eq!(e.get_message().unwrap(), "zip file is empty");
		let e = ZipFile::from_bytes(JStr::from("e"), vec![1u8; 100]).err().unwrap();
		assert!(e.is_instance_of(&ZIP_EXCEPTION));
		assert_eq!(e.get_message().unwrap(), "zip END header not found");
		let mut z = build_zip(b"");
		// Set the encrypted flag on the first CEN record.
		let cen = z.windows(4).position(|w| w == CENSIG.to_le_bytes()).unwrap();
		z[cen + 8] = 1;
		let e = ZipFile::from_bytes(JStr::from("e"), z).err().unwrap();
		assert_eq!(e.get_message().unwrap(), "invalid CEN header (encrypted entry)");
		let e = ZipFile::new("/nonexistent/x.zip").err().unwrap();
		assert!(e.is_instance_of(&IO_EXCEPTION));
	}

	/// One CEN test entry: `(name, extra, comment, csize, size, disk)`; `None` sizes are the data length.
	struct T<'a> {
		name: &'a [u8],
		extra: Vec<u8>,
		comment: &'a [u8],
		csize: Option<u32>,
		size: Option<u32>,
		disk: u16,
	}

	fn t(name: &[u8]) -> T<'_> {
		T { name, extra: Vec::new(), comment: b"", csize: None, size: None, disk: 0 }
	}

	/// Stored entries with data "hi", then an END record (`centot`, `cenlen`, `cenoff`, `comlen`
	/// overridable), its comment and trailing bytes.
	fn build_cen_zip(
		entries: &[T<'_>],
		centot: Option<u16>,
		cenlen: Option<u32>,
		cenoff: Option<u32>,
		comment: &[u8],
		comlen: Option<u16>,
		trailing: &[u8],
	) -> Vec<u8> {
		let data = b"hi";
		let mut z = Vec::new();
		let mut cen = Vec::new();
		for e in entries {
			let off = z.len() as u32;
			z.extend_from_slice(&LOCSIG.to_le_bytes());
			z.extend_from_slice(&[20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
			z.extend_from_slice(&2u32.to_le_bytes());
			z.extend_from_slice(&2u32.to_le_bytes());
			z.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
			z.extend_from_slice(&0u16.to_le_bytes());
			z.extend_from_slice(e.name);
			z.extend_from_slice(data);
			cen.extend_from_slice(&CENSIG.to_le_bytes());
			cen.extend_from_slice(&[20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
			cen.extend_from_slice(&e.csize.unwrap_or(2).to_le_bytes());
			cen.extend_from_slice(&e.size.unwrap_or(2).to_le_bytes());
			cen.extend_from_slice(&(e.name.len() as u16).to_le_bytes());
			cen.extend_from_slice(&(e.extra.len() as u16).to_le_bytes());
			cen.extend_from_slice(&(e.comment.len() as u16).to_le_bytes());
			cen.extend_from_slice(&e.disk.to_le_bytes());
			cen.extend_from_slice(&[0; 6]);
			cen.extend_from_slice(&off.to_le_bytes());
			cen.extend_from_slice(e.name);
			cen.extend_from_slice(&e.extra);
			cen.extend_from_slice(e.comment);
		}
		let off = z.len() as u32;
		z.extend_from_slice(&cen);
		let n = centot.unwrap_or(entries.len() as u16);
		z.extend_from_slice(&ENDSIG.to_le_bytes());
		z.extend_from_slice(&[0; 4]);
		z.extend_from_slice(&n.to_le_bytes());
		z.extend_from_slice(&n.to_le_bytes());
		z.extend_from_slice(&cenlen.unwrap_or(cen.len() as u32).to_le_bytes());
		z.extend_from_slice(&cenoff.unwrap_or(off).to_le_bytes());
		z.extend_from_slice(&comlen.unwrap_or(comment.len() as u16).to_le_bytes());
		z.extend_from_slice(comment);
		z.extend_from_slice(trailing);
		z
	}

	fn zip64(tag_size: u16, vals: &[i64]) -> Vec<u8> {
		let mut v = vec![1, 0];
		v.extend_from_slice(&tag_size.to_le_bytes());
		for x in vals {
			v.extend_from_slice(&x.to_le_bytes());
		}
		v
	}

	/// `new ZipFile(f)` result as JDK 25 prints it: `OK <names>` or the exception's `toString()`.
	fn open(z: Vec<u8>) -> String {
		match ZipFile::from_bytes(JStr::from("t.zip"), z) {
			Ok(zf) => {
				let mut s = String::from("OK ");
				let mut en = zf.entries();
				while en.has_more_elements() {
					s.push_str(&en.next_element().get_name().to_string());
					s.push(',');
				}
				s
			}
			Err(e) => e.to_string(),
		}
	}

	/// JDK 25 `ZipFile.Source.findEND` / `initCEN` / `checkAndAddEntry` / `checkExtraFields`. Each
	/// expected string is what OpenJDK 25.0.4 printed for the same archive (built by an equivalent
	/// script, opened with `new ZipFile(file)`).
	#[test]
	fn jdk25_end_and_cen_checks() {
		let one = |e: T<'_>| build_cen_zip(&[e], None, None, None, b"", None, b"");
		let ze = "java.util.zip.ZipException: ";
		assert_eq!(open(one(t(b"a.txt"))), "OK a.txt,");
		assert_eq!(open(build_cen_zip(&[t(b"a.txt")], None, None, None, b"abc", Some(10), b"")), "java.io.EOFException");
		assert_eq!(
			open(build_cen_zip(&[t(b"a.txt")], None, Some(0x10000), None, b"", None, b"")),
			format!("{ze}invalid END header (bad central directory size)")
		);
		assert_eq!(
			open(build_cen_zip(&[t(b"a.txt")], None, None, Some(0x1000), b"", None, b"")),
			format!("{ze}invalid END header (bad central directory offset)")
		);
		assert_eq!(open(one(t(b"a\xff.txt"))), format!("{ze}invalid CEN header (bad entry name or comment)"));
		assert_eq!(
			open(one(T { comment: b"x\xc3", ..t(b"a.txt") })),
			format!("{ze}invalid CEN header (bad entry name or comment)")
		);
		assert_eq!(
			open(one(T { extra: zip64(8, &[5]), ..t(b"a.txt") })),
			format!("{ze}Invalid CEN header (invalid zip64 extra data field size)")
		);
		assert_eq!(open(one(T { csize: Some(0xFFFF_FFFF), extra: zip64(8, &[2]), ..t(b"a.txt") })), "OK a.txt,");
		assert_eq!(
			open(one(T { size: Some(0xFFFF_FFFF), extra: zip64(8, &[-1]), ..t(b"a.txt") })),
			format!("{ze}Invalid zip64 extra block size value")
		);
		assert_eq!(
			open(one(T { size: Some(0xFFFF_FFFF), extra: zip64(0, &[]), ..t(b"a.txt") })),
			format!("{ze}Invalid CEN header (invalid zip64 extra data field size)")
		);
		assert_eq!(
			open(one(T { csize: Some(0xFFFF_FFFF), ..t(b"a.txt") })),
			format!("{ze}Invalid CEN header (invalid zip64 extra len size)")
		);
		assert_eq!(open(one(T { disk: 0xFFFF, ..t(b"a.txt") })), format!("{ze}Invalid CEN header (invalid zip64 extra len size)"));
		let mut bad_tag = vec![0x34, 0x12, 9, 0];
		bad_tag.extend_from_slice(b"ab");
		assert_eq!(
			open(build_cen_zip(&[t(b"a.txt"), T { extra: bad_tag, ..t(b"a.txt") }], None, None, None, b"", None, b"")),
			format!("{ze}Invalid CEN header (invalid extra data field size for tag: 0x1234 at 51)")
		);
		assert_eq!(
			open(build_cen_zip(&[t(b"a.txt")], Some(5), None, None, b"", None, b"")),
			format!("{ze}invalid END header (total entries count too large)")
		);
		assert_eq!(open(build_cen_zip(&[t(b"a"), t(b"b"), t(b"c")], Some(1), None, None, b"", None, b"")), "OK a,b,c,");
		assert_eq!(open(build_cen_zip(&[t(b"a"), t(b"b")], Some(0), None, None, b"", None, b"")), "OK a,b,");
		assert_eq!(open(build_cen_zip(&[t(b"a.txt")], None, None, None, b"", None, b"GARBAGE")), "OK a.txt,");
		let mut end_only = ENDSIG.to_le_bytes().to_vec();
		end_only.extend_from_slice(&[0; 18]);
		assert_eq!(open(end_only.clone()), "OK ");
		// END at offset 0 with a non-empty CEN: JDK treats it as an empty zip
		end_only[8] = 1;
		end_only[10] = 1;
		end_only[12] = 46;
		assert_eq!(open(end_only), "OK ");
		// a name length running past the CEN
		let mut z = one(t(b"a.txt"));
		let c = z.windows(4).position(|w| w == CENSIG.to_le_bytes()).unwrap();
		z[c + 28] = 20;
		assert_eq!(open(z), format!("{ze}invalid CEN header (bad header size)"));
	}
}

#[cfg(test)]
mod writer_tests {
	use super::*;
	use crate::java::exceptions::java_try;
	use crate::java::io::ByteArrayOutputStream;

	fn hex(b: &[i8]) -> String {
		b.iter().map(|&x| format!("{:02x}", x as u8)).collect()
	}

	fn read_entry(z: &ZipFile, name: &str) -> Vec<u8> {
		let e = z.get_entry(&JStr::from(name)).unwrap();
		let mut s = z.get_input_stream(&e).unwrap();
		let mut out = Vec::new();
		let mut buf = [0i8; 7];
		loop {
			let n = s.read_byte_arr_int_int(&mut buf, 0, 7).unwrap();
			if n == -1 {
				return out;
			}
			out.extend_from_slice(as_u8(&buf[..n as usize]));
		}
	}

	#[test]
	fn crc32_known_value() {
		let mut c = CRC32::new();
		c.update_bytes(as_i8(b"abc"));
		assert_eq!(c.get_value(), 0x352441c2);
		c.reset();
		c.update(as_i8(b"xabcx"), 1, 3);
		assert_eq!(c.get_value(), 0x352441c2);
	}

	#[test]
	fn jar_bytes_match_jdk() {
		// OpenJDK 25 output (any TZ: both times are before 1980) for:
		//   JarOutputStream j; STORED "a/B.class" "abc" time 0; "old" (DEFLATED, empty) time -5000;
		//   setComment("hi"); close().
		let expected = "504b03040a000008000000002100c2412435030000000300000009000d00612f422e636c617373555405000100000000feca0000616263504b030414000808080000002100000000000000000000000000030009006f6c645554050001fbffffff0300504b0708000000000200000000000000504b01020a000a000008000000002100c2412435030000000300000009000d000000000000000000000000000000612f422e636c617373555405000100000000feca0000504b01021400140008080800000021000000000002000000000000000300090000000000000000000000370000006f6c645554050001fbffffff504b050600000000020002007e0000007300000002006869";
		let mut j = JarOutputStream::new(ByteArrayOutputStream::new());
		let mut s = JarEntry::new(&JStr::from("a/B.class"));
		s.set_method(STORED);
		s.set_size(3);
		s.set_crc(0x352441c2);
		s.set_time(0);
		j.put_next_entry(s).unwrap();
		j.write_byte_arr(as_i8(b"abc")).unwrap();
		let mut o = ZipEntry::new(&JStr::from("old"));
		o.set_time(-5000);
		assert_eq!(o.get_time(), -5000);
		j.put_next_entry(o).unwrap();
		j.close_entry().unwrap();
		j.set_comment(Some(&JStr::from("hi")));
		OutputStream::close(&mut j).unwrap();
		assert_eq!(hex(&j.get_ref().to_byte_array()), expected);
	}

	#[test]
	fn zip_round_trip_through_zip_file() {
		let mut z = ZipOutputStream::new(ByteArrayOutputStream::new());
		let text = b"deflated deflated deflated deflated deflated".repeat(50);
		let mut e = ZipEntry::new(&JStr::from("dir/b.txt"));
		e.set_time(1_700_000_000_123);
		assert_eq!(e.get_time(), 1_700_000_000_123);
		z.put_next_entry(e).unwrap();
		z.write_byte_arr(as_i8(&text[..10])).unwrap();
		z.write_byte_arr(as_i8(&text[10..])).unwrap();
		z.put_next_entry(ZipEntry::new(&JStr::from("empty"))).unwrap();
		z.put_next_entry(ZipEntry::new(&JStr::from("ü.txt"))).unwrap();
		z.write(b'x' as i32).unwrap();
		OutputStream::close(&mut z).unwrap();
		let bytes: Vec<u8> = as_u8(&z.get_ref().to_byte_array()).to_vec();
		let zf = ZipFile::from_bytes(JStr::from("t.zip"), bytes).unwrap();
		assert_eq!(zf.size(), 3);
		let names: Vec<String> = zf.entries().map(|e| e.get_name().to_string()).collect();
		assert_eq!(names, ["dir/b.txt", "empty", "ü.txt"]);
		let b = zf.get_entry(&JStr::from("dir/b.txt")).unwrap();
		assert_eq!(b.get_method(), DEFLATED);
		assert_eq!(b.get_size(), text.len() as i64);
		assert!(b.get_compressed_size() < text.len() as i64);
		let mut c = CRC32::new();
		c.update_bytes(as_i8(&text));
		assert_eq!(b.get_crc(), c.get_value());
		assert_eq!(b.get_time(), 1_700_000_000_000);
		assert_eq!(read_entry(&zf, "dir/b.txt"), text);
		assert_eq!(read_entry(&zf, "empty"), b"");
		assert_eq!(read_entry(&zf, "ü.txt"), b"x");
	}

	#[test]
	fn writer_errors_match_jdk() {
		let msg = |r: JResult<()>| r.unwrap_err().get_message().unwrap().to_string();
		let mut z = ZipOutputStream::new(ByteArrayOutputStream::new());
		assert_eq!(msg(z.write(1)), "no current ZIP entry");
		z.put_next_entry(ZipEntry::new(&JStr::from("a"))).unwrap();
		assert_eq!(msg(z.put_next_entry(ZipEntry::new(&JStr::from("a")))), "duplicate entry: a");

		let mut z = ZipOutputStream::new(ByteArrayOutputStream::new());
		OutputStream::close(&mut z).unwrap();
		assert_eq!(z.get_ref().size(), 22);
		OutputStream::close(&mut z).unwrap();
		assert_eq!(msg(z.put_next_entry(ZipEntry::new(&JStr::from("a")))), "Stream closed");
		assert_eq!(msg(z.write(1)), "Stream closed");

		let stored = |size: Option<i64>| {
			let mut q = ZipEntry::new(&JStr::from("q"));
			q.set_method(STORED);
			if let Some(s) = size {
				q.set_size(s);
				q.set_crc(0);
			}
			q
		};
		let mut z = ZipOutputStream::new(ByteArrayOutputStream::new());
		assert_eq!(msg(z.put_next_entry(stored(None))), "STORED entry missing size, compressed size, or crc-32");
		let mut z = ZipOutputStream::new(ByteArrayOutputStream::new());
		z.put_next_entry(stored(Some(1))).unwrap();
		z.write(1).unwrap();
		assert_eq!(msg(z.write(2)), "attempt to write past end of STORED entry");
		let mut z = ZipOutputStream::new(ByteArrayOutputStream::new());
		z.put_next_entry(stored(Some(1))).unwrap();
		z.write(1).unwrap();
		assert_eq!(msg(z.close_entry()), "invalid entry crc-32 (expected 0x0 but got 0xa505df1b)");

		let e = java_try(|| Ok(ZipEntry::new(&JStr::from("x")).set_crc(-1))).unwrap_err();
		assert_eq!(e.get_message().unwrap(), "invalid entry crc-32");
	}
}
