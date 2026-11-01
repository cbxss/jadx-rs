//! `java.util.zip`: `Inflater`, `InflaterInputStream`, `ZipFile`, `ZipEntry` and the
//! `DataFormatException` / `ZipException` classes.
//!
//! Inflate is `miniz_oxide`'s streaming inflater (raw deflate for `nowrap`, zlib otherwise).
//! `ZipFile` reads the whole archive into memory and parses the central directory the way
//! `java.util.zip.ZipFile.Source` does (END search, ZIP64 END, CEN checks with the same messages).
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
use super::io::InputStream;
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

/// `java.util.zip.ZipEntry` (as produced by `ZipFile`: name, sizes, method, crc).
#[derive(Clone, Debug)]
pub struct ZipEntry {
	name: JStr,
	size: i64,
	csize: i64,
	method: i32,
	crc: i64,
}

impl ZipEntry {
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

fn find_end(data: &[u8]) -> JResult<End> {
	let ziplen = data.len();
	if ziplen == 0 {
		return Err(zerror("zip file is empty"));
	}
	if ziplen >= ENDHDR {
		let min_hdr = ziplen.saturating_sub(END_MAXLEN);
		let mut i = ziplen - ENDHDR;
		loop {
			if get32(data, i) == ENDSIG {
				let mut end = End {
					centot: get16(data, i + 10) as i64,
					cenlen: get32(data, i + 12) as i64,
					cenoff: get32(data, i + 16) as i64,
					endpos: i as i64,
				};
				let comlen = get16(data, i + 20) as usize;
				let mut ok = true;
				if i + ENDHDR + comlen != ziplen {
					// Comment length mismatch: verify that CEN and LOC signatures are where END says.
					let cenpos = end.endpos - end.cenlen;
					let locpos = cenpos - end.cenoff;
					let sig_at = |p: i64, sig: u32| p >= 0 && (p as usize) + 4 <= ziplen && get32(data, p as usize) == sig;
					if !(sig_at(cenpos, CENSIG) && sig_at(locpos, LOCSIG)) {
						ok = false;
					}
				}
				if ok {
					// ZIP64 END locator.
					if i >= ZIP64_LOCHDR && get32(data, i - ZIP64_LOCHDR) == ZIP64_LOCSIG {
						let end64pos = get64(data, i - ZIP64_LOCHDR + 8);
						if end64pos >= 0
							&& (end64pos as usize).checked_add(ZIP64_ENDHDR).is_some_and(|e| e <= ziplen)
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
			if i == min_hdr {
				break;
			}
			i -= 1;
		}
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

fn read_cen(data: &[u8], end: &End) -> JResult<Vec<CenEntry>> {
	let cenpos = end.endpos - end.cenlen;
	let locpos = cenpos - end.cenoff;
	if locpos < 0 {
		return Err(zerror("invalid END header (bad central directory offset)"));
	}
	if cenpos < 0 || (cenpos as u64) + (end.cenlen as u64) + (ENDHDR as u64) > data.len() as u64 {
		return Err(zerror("read CEN tables failed"));
	}
	let cen = &data[cenpos as usize..(cenpos + end.cenlen) as usize + ENDHDR];
	let limit = cen.len() - ENDHDR;
	let mut entries = Vec::with_capacity(end.centot.clamp(0, 1 << 16) as usize);
	let mut pos = 0usize;
	while pos + CENHDR <= limit {
		if get32(cen, pos) != CENSIG {
			return Err(zerror("invalid CEN header (bad signature)"));
		}
		let flag = get16(cen, pos + 8);
		let method = get16(cen, pos + 10) as i32;
		let nlen = get16(cen, pos + 28) as usize;
		let elen = get16(cen, pos + 30) as usize;
		let clen = get16(cen, pos + 32) as usize;
		if flag & 1 != 0 {
			return Err(zerror("invalid CEN header (encrypted entry)"));
		}
		if method != STORED && method != DEFLATED {
			return Err(zerror(format!("invalid CEN header (bad compression method: {})", method)));
		}
		let entry_pos = pos + CENHDR;
		if entry_pos + nlen > limit {
			return Err(zerror("invalid CEN header (bad header size)"));
		}
		let name = match std::str::from_utf8(&cen[entry_pos..entry_pos + nlen]) {
			Ok(s) => JStr::from(s),
			Err(_) => return Err(zerror("invalid CEN header (bad entry name)")),
		};
		let mut size = get32(cen, pos + 24) as i64;
		let mut csize = get32(cen, pos + 20) as i64;
		let mut locoff = get32(cen, pos + 42) as i64;
		let ext_start = entry_pos + nlen;
		if elen != 0 && ext_start + elen <= cen.len() {
			apply_zip64_extra(&cen[ext_start..ext_start + elen], &mut size, &mut csize, &mut locoff);
		}
		entries.push(CenEntry {
			entry: ZipEntry { name, size, csize, method, crc: get32(cen, pos + 16) as i64 },
			loc_pos: locpos + locoff,
		});
		pos += CENHDR + nlen + elen + clen;
	}
	if pos + ENDHDR != cen.len() {
		return Err(zerror("invalid CEN header (bad header size)"));
	}
	Ok(entries)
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
}
