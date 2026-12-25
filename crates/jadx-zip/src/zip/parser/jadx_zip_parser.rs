// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/parser/JadxZipParser.java

// NOTE (guide gap): `jadx_java::java` has no `java.io` / `java.nio` modules yet. Shapes used here:
// - `jadx_java::java::io::{File, InputStream, Closeable, RandomAccessFile}`: `File` as an owned value
//   (`to_jstring()` = Java `File.toString()` = path), `InputStream` as `Box<dyn InputStream>`,
//   `Closeable` with `fn close(&mut self) -> JResult<()>` (same as `i_zip_parser.rs`).
// - `jadx_java::java::nio::{ByteBuffer, ByteOrder}` and `jadx_java::java::nio::channels::FileChannel`:
//   the JDK `ByteBuffer` methods are named by the OVERLOADS.tsv convention (no-arg overload keeps the
//   plain name, others get the parameter suffix): `position()` / `position_int(i32)`,
//   `limit()` / `limit_int(i32)`, `get()` / `get_byte_arr(&mut [i8])`, `get_int()`, `get_short()`,
//   `slice()`, `order(ByteOrder)`, `ByteBuffer::wrap(Box<[i8]>)`, and
//   `RandomAccessFile::get_channel()`.
//
// `LOG` (slf4j) is `tracing`, per PORTING.md.
use jadx_java::java::exceptions::{java_try, throw, JResult, JavaThrowable, EXCEPTION, ILLEGAL_STATE_EXCEPTION, IO_EXCEPTION, RUNTIME_EXCEPTION};
use jadx_java::java::io::{Closeable, File, InputStream, RandomAccessFile};
use jadx_java::java::nio::channels::FileChannel;
use jadx_java::java::nio::ByteBuffer;
use jadx_java::java::util::HashSet;
use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::zip::fallback::fallback_zip_parser::FallbackZipParser;
use crate::zip::i_zip_entry::IZipEntry;
use crate::zip::i_zip_parser::IZipParser;
use crate::zip::io::byte_buffer_backed_input_stream::ByteBufferBackedInputStream;
use crate::zip::io::limited_input_stream::LimitedInputStream;
use crate::zip::parser::jadx_zip_entry::JadxZipEntry;
use crate::zip::parser::zip_deflate;
use crate::zip::security::i_jadx_zip_security::IJadxZipSecurity;
use crate::zip::zip_content::ZipContent;
use crate::zip::zip_reader_flags::ZipReaderFlags;
use crate::zip::zip_reader_options::ZipReaderOptions;

const LOCAL_FILE_HEADER_START: i8 = 0x50;
const LOCAL_FILE_HEADER_SIGN: i32 = 0x04034b50;
// JAVA: declared but unused in Java too.
#[allow(dead_code)]
const CD_SIGN: i32 = 0x02014b50;
const END_OF_CD_SIGN: i32 = 0x06054b50;

/// Java `public final class JadxZipParser implements IZipParser`.
///
/// Custom and simple zip parser to fight tampering.
/// Many zip features aren't supported:
/// - Compression methods other than STORE or DEFLATE
/// - Zip64
/// - Checksum verification
/// - Multi file archives
///
/// TYPES.tsv: scope `value`, equality `identity`. Field types from OWNERSHIP.tsv. `zipSecurity`:
/// OWNERSHIP.tsv row `JadxZipParser.zipSecurity` gives `IJadxZipSecurity` (`value`), and the
/// TYPES.tsv row for `jadx.zip.security.IJadxZipSecurity` is an identity interface with an empty
/// Rust column, so PORTING.md rule 9 makes the concrete type `Shared<dyn IJadxZipSecurity>`. It is
/// also what `ZipReaderOptions::get_zip_security()` returns (the same object Java aliases).
/// `options`: OWNERSHIP.tsv `ZipReaderOptions` (`value`). Java aliases the caller's final, never
/// mutated options object; this field holds a copy built from the same security handle and flags.
/// Holders of the parser: `JadxZipEntry.parser` as `Shared<JadxZipParser>` and
/// `ZipContent.zipParser` as `Shared<dyn IZipParser>` (same allocation, upcast).
pub struct JadxZipParser {
	zip_file: File,
	options: ZipReaderOptions,
	zip_security: Shared<dyn IJadxZipSecurity>,
	// JAVA: Java aliases `options.getFlags()`; the set is final and never mutated, so a clone of
	// it is observably the same.
	flags: HashSet<ZipReaderFlags>,
	verify: bool,
	use_limited_data_stream: bool,

	file: Option<RandomAccessFile>,
	file_channel: Option<FileChannel>,
	byte_buffer: Option<ByteBuffer>,
	/// Not Java: the file's size when `release_memory` dropped `byte_buffer`.
	released_size: Option<i32>,

	end_of_cd_start: i32,

	fallback_zip_content: Option<ZipContent>,
}

impl JadxZipParser {
	/// Java `public JadxZipParser(File zipFile, ZipReaderOptions options)`.
	// JAVA: `this.options = options` aliases the caller's object. `ZipReaderOptions` has no
	// `Clone`, so the copy is rebuilt from the same `Shared` security handle and a clone of the
	// final, never mutated flags set; observably the same.
	pub fn new(zip_file: File, options: &ZipReaderOptions) -> JadxZipParser {
		let zip_security = options.get_zip_security();
		let flags = options.get_flags().clone();
		let verify = options.get_flags().contains(&ZipReaderFlags::REPORT_TAMPERING);
		let use_limited_data_stream = zip_security.get().use_limited_data_stream();
		let options = ZipReaderOptions::new(options.get_zip_security(), options.get_flags().clone());
		JadxZipParser {
			zip_file,
			options,
			zip_security,
			flags,
			verify,
			use_limited_data_stream,
			file: None,
			file_channel: None,
			byte_buffer: None,
			released_size: None,
			end_of_cd_start: -2,
			fallback_zip_content: None,
		}
	}

	/// Java `public boolean canOpen()`.
	pub fn can_open(&mut self) -> bool {
		let r = java_try(|| {
			self.load()?;
			let eocd_start = self.search_end_of_cd_start()?;
			let buf = self.get_buffer();
			buf.position_int(eocd_start.wrapping_add(4));
			let disk_num = read_u2(buf);
			if disk_num != 0xFFFF {
				// Zip64 not supported
				return Ok(true);
			}
			Ok(false)
		});
		match r {
			Ok(true) => return true,
			Ok(false) => {}
			// JAVA: catch (Exception e)
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				tracing::warn!(error = %e, "Jadx parser can't open zip file: {}", self.zip_file.to_jstring());
			}
			Err(e) => throw(e),
		}
		match java_try(|| self.close()) {
			Ok(()) => {}
			// JAVA: catch (Exception e)
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				tracing::warn!(error = %e, "Failed to close jadx parser, zip file: {}", self.zip_file.to_jstring());
			}
			Err(e) => throw(e),
		}
		false
	}

	/// Java `private boolean isValidEntry(JadxZipEntry zipEntry)`.
	fn is_valid_entry(&self, zip_entry: &JadxZipEntry) -> bool {
		let valid_entry = self.zip_security.get().is_valid_entry(zip_entry);
		if !valid_entry {
			tracing::warn!("Zip entry '{}' is invalid and excluded from processing", zip_entry.to_jstring());
		}
		valid_entry
	}

	/// Java `private ByteBuffer getBuffer()`: the live buffer object (position changes are seen by
	/// later calls).
	fn get_buffer(&mut self) -> &mut ByteBuffer {
		if self.byte_buffer.is_none() && self.released_size.is_some() {
			self.reload();
		}
		match self.byte_buffer.as_mut() {
			Some(buf) => buf,
			None => {
				let mut sb = JStrBuilder::new();
				sb.append_str("File not opened: ");
				sb.append(&self.zip_file.to_jstring());
				throw(JavaThrowable::new(&RUNTIME_EXCEPTION, sb.build()))
			}
		}
	}

	/// Not Java: drops the copy of the file in memory (a mapped file has none). Only for an opened
	/// parser; `get_buffer` loads the file again when an entry is read later.
	pub(crate) fn release_memory(&mut self) {
		if let Some(buf) = self.byte_buffer.as_ref().filter(|b| !b.is_direct()) {
			self.released_size = Some(buf.capacity());
			self.byte_buffer = None;
		}
	}

	#[cold]
	fn reload(&mut self) {
		let size = self.released_size.take();
		let r = self.load();
		let same_size = self.byte_buffer.as_ref().map(|b| b.capacity()) == size;
		if r.is_err() || !same_size {
			self.byte_buffer = None;
			self.released_size = size;
			let mut sb = JStrBuilder::new();
			sb.append_str("Zip file changed or can't be read again: ");
			sb.append(&self.zip_file.to_jstring());
			let e = JavaThrowable::new(&RUNTIME_EXCEPTION, sb.build());
			throw(match r {
				Err(cause) => e.with_cause(cause),
				Ok(()) => e,
			})
		}
	}

	/// Java `private void load() throws IOException`.
	fn load(&mut self) -> JResult<()> {
		if self.byte_buffer.is_some() {
			// already loaded
			return Ok(());
		}
		// JAVA: RandomAccessFile raFile = new RandomAccessFile(zipFile, "r");
		// (the JDK opens `file.getPath()`)
		let mut ra_file: RandomAccessFile =
			RandomAccessFile::new(std::path::PathBuf::from(self.zip_file.get_path().to_string()), "r")?;
		// JAVA: long size = raFile.length();
		let size: i64 = ra_file.length()?;
		if size >= i32::MAX as i64 {
			return Err(JavaThrowable::new(&IO_EXCEPTION, "Zip file is too big"));
		}
		let file_len = size as i32;
		if file_len < 100 * 1024 * 1024 {
			// load files smaller than 100MB directly into memory
			// PORTING.md 31 a M3: the array is allocated once, as the buffer's shared backing array
			// (before: a `Box<[i8]>` that `ByteBuffer.wrap` copied into an `Arc`).
			let mut bytes: std::sync::Arc<[i8]> = jadx_java::java::nio::new_zeroed_byte_array(file_len as usize);
			// JAVA: raFile.readFully(bytes);
			ra_file.read_fully_byte_arr(std::sync::Arc::get_mut(&mut bytes).expect("new array is unshared"))?;
			// JAVA: byteBuffer = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN);
			self.byte_buffer = Some(ByteBuffer::wrap(bytes).order(jadx_java::java::nio::ByteOrder::LITTLE_ENDIAN));
			// JAVA: raFile.close();
			ra_file.close()?;
		} else {
			// for big files - use a memory mapped file
			// JAVA: file = raFile; fileChannel = raFile.getChannel();
			// JAVA: byteBuffer = fileChannel.map(FileChannel.MapMode.READ_ONLY, 0, fileChannel.size());
			// JAVA: byteBuffer.order(ByteOrder.LITTLE_ENDIAN);
			self.file = Some(ra_file);
			let file_channel: FileChannel = self.file.as_mut().expect("file just set").get_channel()?;
			let fc_size = file_channel.size()?;
			let buf = file_channel.map(jadx_java::java::nio::channels::MapMode::READ_ONLY, 0, fc_size)?;
			self.file_channel = Some(file_channel);
			self.byte_buffer = Some(buf.order(jadx_java::java::nio::ByteOrder::LITTLE_ENDIAN));
		}
		Ok(())
	}

	/// Java `private List<IZipEntry> searchLocalFileHeaders(int maxEntriesCount)`.
	fn search_local_file_headers(&mut self, this: &Shared<JadxZipParser>, max_entries_count: i32) -> Vec<Shared<dyn IZipEntry>> {
		let mut entries: Vec<Shared<dyn IZipEntry>> = Vec::new();
		loop {
			let start = self.search_entry_start();
			if start == -1 {
				return entries;
			}
			let zip_entry = self.load_file_entry(this, start);
			if self.is_valid_entry(&zip_entry) {
				entries.push(Shared::new(zip_entry).upcast(|a| a as _));
				if (entries.len() as i32) > max_entries_count {
					throw(JavaThrowable::new(
						&ILLEGAL_STATE_EXCEPTION,
						format!("Max entries count limit exceeded: {}", entries.len()),
					));
				}
			}
		}
	}

	/// Java `private List<IZipEntry> loadFromCentralDirs(int maxEntriesCount) throws IOException`.
	fn load_from_central_dirs(&mut self, this: &Shared<JadxZipParser>, max_entries_count: i32) -> JResult<Vec<Shared<dyn IZipEntry>>> {
		let eocd_start = self.search_end_of_cd_start()?;
		if eocd_start < 0 {
			throw(JavaThrowable::new(&RUNTIME_EXCEPTION, "End of central directory not found"));
		}
		let buf = self.get_buffer();
		buf.position_int(eocd_start.wrapping_add(10));
		let entries_count = read_u2(buf);
		buf.position_int(eocd_start.wrapping_add(16));
		let cd_offset = buf.get_int();

		if entries_count > max_entries_count {
			throw(JavaThrowable::new(
				&ILLEGAL_STATE_EXCEPTION,
				format!("Max entries count limit exceeded: {}", entries_count),
			));
		}
		let mut entries: Vec<Shared<dyn IZipEntry>> = Vec::with_capacity(entries_count as usize);
		self.get_buffer().position_int(cd_offset);
		for _i in 0..entries_count {
			let zip_entry = self.load_cd_entry(this);
			if self.is_valid_entry(&zip_entry) {
				entries.push(Shared::new(zip_entry).upcast(|a| a as _));
			}
		}
		Ok(entries)
	}

	/// Java `private JadxZipEntry loadCDEntry()`.
	fn load_cd_entry(&mut self, this: &Shared<JadxZipParser>) -> JadxZipEntry {
		let buf = self.get_buffer();
		let start = buf.position();
		buf.position_int(start.wrapping_add(28));
		let file_name_len = read_u2(buf);
		let extra_field_len = read_u2(buf);
		let comment_len = read_u2(buf);
		buf.position_int(start.wrapping_add(42));
		let file_entry_start = buf.get_int();
		let entry_end = start
			.wrapping_add(46)
			.wrapping_add(file_name_len)
			.wrapping_add(extra_field_len)
			.wrapping_add(comment_len);
		let mut entry = self.load_file_entry(this, file_entry_start);
		if self.verify {
			compare_cd_and_lfh(self.get_buffer(), start, &entry);
		}
		if !entry.is_sizes_valid() {
			entry = self.fix_entry_from_cd(this, entry, start);
		}
		self.get_buffer().position_int(entry_end);
		entry
	}

	/// Java `private JadxZipEntry fixEntryFromCD(JadxZipEntry entry, int start)`.
	fn fix_entry_from_cd(&mut self, this: &Shared<JadxZipParser>, entry: JadxZipEntry, start: i32) -> JadxZipEntry {
		let buf = self.get_buffer();
		buf.position_int(start.wrapping_add(10));
		let compr_method = read_u2(buf);
		buf.position_int(start.wrapping_add(20));
		let compr_size = buf.get_int();
		let un_compr_size = buf.get_int();
		JadxZipEntry::new(
			this.clone(),
			entry.get_name(),
			start,
			entry.get_data_start(),
			compr_method,
			compr_size as i64,
			un_compr_size as i64,
		)
	}
}

/// Java `private static void compareCDAndLFH(ByteBuffer buf, int start, JadxZipEntry entry)`.
fn compare_cd_and_lfh(buf: &mut ByteBuffer, start: i32, entry: &JadxZipEntry) {
	buf.position_int(start.wrapping_add(10));
	let compr_method = read_u2(buf);
	if compr_method != entry.get_compress_method() {
		tracing::warn!(
			"Compression method differ in CD {} and LFH {} for {}",
			compr_method,
			entry.get_compress_method(),
			entry.to_jstring()
		);
	}
	buf.position_int(start.wrapping_add(20));
	let compr_size = buf.get_int();
	let un_compr_size = buf.get_int();
	if compr_size as i64 != entry.get_compressed_size() {
		tracing::warn!(
			"Compressed size differ in CD {} and LFH {} for {}",
			compr_size,
			entry.get_compressed_size(),
			entry.to_jstring()
		);
	}
	if un_compr_size as i64 != entry.get_uncompressed_size() {
		tracing::warn!(
			"Uncompressed size differ in CD {} and LFH {} for {}",
			un_compr_size,
			entry.get_uncompressed_size(),
			entry.to_jstring()
		);
	}
}

impl JadxZipParser {
	/// Java `private JadxZipEntry loadFileEntry(int start)`. `this` is Java's `this`, stored in the
	/// new entry.
	fn load_file_entry(&mut self, this: &Shared<JadxZipParser>, start: i32) -> JadxZipEntry {
		let buf = self.get_buffer();
		buf.position_int(start.wrapping_add(8));
		let compr_method = read_u2(buf);
		buf.position_int(start.wrapping_add(18));
		let compr_size = buf.get_int();
		let un_compr_size = buf.get_int();
		let file_name_len = read_u2(buf);
		let extra_field_len = read_u2(buf);
		let file_name = read_string(buf, file_name_len);
		let data_start = start.wrapping_add(30).wrapping_add(file_name_len).wrapping_add(extra_field_len);
		buf.position_int(data_start.wrapping_add(compr_size));
		JadxZipEntry::new(
			this.clone(),
			file_name,
			start,
			data_start,
			compr_method,
			compr_size as i64,
			un_compr_size as i64,
		)
	}

	/// Java `private int searchEndOfCDStart() throws IOException`.
	fn search_end_of_cd_start(&mut self) -> JResult<i32> {
		if self.end_of_cd_start != -2 {
			return Ok(self.end_of_cd_start);
		}
		let buf = self.get_buffer();
		let mut pos = buf.limit().wrapping_sub(22);
		let min_pos = std::cmp::max(0, pos.wrapping_sub(0xffff));
		loop {
			buf.position_int(pos);
			let sign = buf.get_int();
			if sign == END_OF_CD_SIGN {
				self.end_of_cd_start = pos;
				return Ok(pos);
			}
			pos = pos.wrapping_sub(1);
			if pos < min_pos {
				return Err(JavaThrowable::new(&IO_EXCEPTION, "End of central directory record not found"));
			}
		}
	}

	/// Java `private int searchEntryStart()`.
	fn search_entry_start(&mut self) -> i32 {
		let buf = self.get_buffer();
		loop {
			let start = buf.position();
			if start.wrapping_add(4) > buf.limit() {
				return -1;
			}
			let b = buf.get();
			if b == LOCAL_FILE_HEADER_START {
				buf.position_int(start);
				let sign = buf.get_int();
				if sign == LOCAL_FILE_HEADER_SIGN {
					return start;
				}
			}
		}
	}

	/// Java `synchronized InputStream getInputStream(JadxZipEntry entry)` (package-private).
	// JAVA: synchronized(this) — the `Shared` guard the caller holds plays that role.
	pub(crate) fn get_input_stream(&mut self, entry: &JadxZipEntry) -> Box<dyn InputStream> {
		if self.verify {
			verify_entry(entry);
		}
		let stream: Box<dyn InputStream>;
		if entry.get_compress_method() == 8 {
			match java_try(|| Ok(zip_deflate::decompress_entry_to_stream(self.get_buffer(), entry))) {
				Ok(s) => stream = s,
				// JAVA: catch (Exception e)
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					self.entry_parse_failed(entry, e);
					return self.use_fallback_parser(entry).get().get_input_stream();
				}
				Err(e) => throw(e),
			}
		} else {
			// treat any other compression methods values as UNCOMPRESSED
			let data_start = entry.get_data_start();
			let size = entry.get_uncompressed_size() as i32;
			stream = buffer_to_stream(self.get_buffer(), data_start, size);
		}
		if self.use_limited_data_stream {
			return Box::new(LimitedInputStream::new(stream, entry.get_uncompressed_size()));
		}
		stream
	}

	/// Java `synchronized byte[] getBytes(JadxZipEntry entry)` (package-private).
	// JAVA: synchronized(this)
	pub(crate) fn get_bytes(&mut self, entry: &JadxZipEntry) -> Box<[i8]> {
		if self.verify {
			verify_entry(entry);
		}
		if entry.get_compress_method() == 8 {
			match java_try(|| zip_deflate::decompress_entry_to_bytes(self.get_buffer(), entry)) {
				Ok(bytes) => return bytes,
				// JAVA: catch (Exception e)
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					self.entry_parse_failed(entry, e);
					return self.use_fallback_parser(entry).get().get_bytes();
				}
				Err(e) => throw(e),
			}
		}
		// treat any other compression methods values as UNCOMPRESSED
		let data_start = entry.get_data_start();
		let size = entry.get_uncompressed_size() as i32;
		buffer_to_bytes(self.get_buffer(), data_start, size)
	}
}

impl JadxZipParser {
	/// Not Java: see `IZipEntry::get_first_bytes`. Runs `verifyEntry` as `getBytes` does.
	pub(crate) fn get_first_bytes(&mut self, entry: &JadxZipEntry, n: usize) -> Option<Vec<i8>> {
		if self.verify {
			verify_entry(entry);
		}
		if entry.get_compress_method() != 8 {
			return None;
		}
		zip_deflate::decompress_entry_start(self.get_buffer(), entry, n)
	}

	/// Not Java (PORTING.md §33 E1): for an uncompressed entry of a mapped (big, >= 100 MB) zip, a
	/// read-only buffer over the entry's bytes in the mapping, instead of the `byte[]` copy
	/// `getBytes` makes. Same bytes as `getBytes` returns: position 0, limit = capacity = size,
	/// BIG_ENDIAN (as `ByteBuffer.wrap(getBytes())`). `None` (caller uses `getBytes`) for a
	/// deflated entry, a heap-loaded zip, or a range `getBytes` would reject, so every failure
	/// still takes Java's path. Runs `verifyEntry` exactly as `getBytes` does when it answers.
	pub(crate) fn get_stored_view(&mut self, entry: &JadxZipEntry) -> Option<ByteBuffer> {
		if entry.get_compress_method() == 8 {
			return None;
		}
		let buf = self.byte_buffer.as_ref()?;
		if !buf.is_direct() {
			return None;
		}
		let start = entry.get_data_start();
		let size = entry.get_uncompressed_size() as i32;
		if start < 0 || size < 0 || (start as i64) + (size as i64) > buf.limit() as i64 {
			return None;
		}
		if self.verify {
			verify_entry(entry);
		}
		let mut d = buf.duplicate();
		d.limit_int(start + size);
		d.position_int(start);
		Some(d.slice())
	}
}

/// Java `private static void verifyEntry(JadxZipEntry entry)`.
fn verify_entry(entry: &JadxZipEntry) {
	let compress_method = entry.get_compress_method();
	if compress_method == 0 {
		if entry.get_compressed_size() != entry.get_uncompressed_size() {
			tracing::warn!(
				"Not equal sizes for STORE method: compressed: {}, uncompressed: {}, entry: {}",
				entry.get_compressed_size(),
				entry.get_uncompressed_size(),
				entry.to_jstring()
			);
		}
	} else if compress_method != 8 {
		tracing::warn!("Unknown compress method: {} in entry: {}", compress_method, entry.to_jstring());
	}
}

impl JadxZipParser {
	/// Java `private void entryParseFailed(JadxZipEntry entry, Exception e)`.
	fn entry_parse_failed(&mut self, entry: &JadxZipEntry, e: JavaThrowable) {
		if self.is_encrypted(entry) {
			let mut sb = JStrBuilder::new();
			sb.append_str("Entry is encrypted, failed to decompress: ");
			sb.append(&entry.to_jstring());
			throw(JavaThrowable::new(&RUNTIME_EXCEPTION, sb.build()).with_cause(e));
		}
		if self.flags.contains(&ZipReaderFlags::DONT_USE_FALLBACK) {
			let mut sb = JStrBuilder::new();
			sb.append_str("Failed to decompress zip entry: ");
			sb.append(&entry.to_jstring());
			sb.append_str(", error: ");
			match e.get_message() {
				Some(m) => sb.append(m),
				None => sb.append_str("null"),
			};
			throw(JavaThrowable::new(&RUNTIME_EXCEPTION, sb.build()).with_cause(e));
		}
		tracing::warn!(error = %e, "Entry '{}' parse failed, switching to fallback parser", entry.to_jstring());
	}

	/// Java `private IZipEntry useFallbackParser(JadxZipEntry entry)`.
	fn use_fallback_parser(&mut self, entry: &JadxZipEntry) -> Shared<dyn IZipEntry> {
		tracing::debug!("useFallbackParser used for {}", entry.to_jstring());
		let zip_entry = self.init_fallback_parser().search_entry(&entry.get_name());
		match zip_entry {
			Some(z) => z,
			None => {
				let mut sb = JStrBuilder::new();
				sb.append_str("Fallback parser can't find entry: ");
				sb.append(&entry.to_jstring());
				throw(JavaThrowable::new(&RUNTIME_EXCEPTION, sb.build()))
			}
		}
	}

	/// Java `private synchronized ZipContent initFallbackParser()`: returns the object stored in
	/// `fallbackZipContent` (live reference).
	// JAVA: synchronized(this)
	fn init_fallback_parser(&mut self) -> &mut ZipContent {
		if self.fallback_zip_content.is_none() {
			let zip_file = self.zip_file.clone();
			let options = &self.options;
			let r = java_try(|| {
				let parser = FallbackZipParser::new(zip_file.clone(), options)?;
				let parser: Shared<dyn IZipParser> = Shared::new(parser).upcast(|a| a as _);
				let content = parser.get().open(parser.clone());
				content
			});
			match r {
				Ok(content) => self.fallback_zip_content = Some(content),
				// JAVA: catch (Exception e)
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					let mut sb = JStrBuilder::new();
					sb.append_str("Fallback parser failed to open file: ");
					sb.append(&self.zip_file.to_jstring());
					throw(JavaThrowable::new(&RUNTIME_EXCEPTION, sb.build()).with_cause(e));
				}
				Err(e) => throw(e),
			}
		}
		self.fallback_zip_content.as_mut().expect("NPE: fallbackZipContent")
	}

	/// Java `private boolean isEncrypted(JadxZipEntry entry)`.
	fn is_encrypted(&mut self, entry: &JadxZipEntry) -> bool {
		let flags = self.read_flags(entry);
		(flags & 1) != 0
	}

	/// Java `private int readFlags(JadxZipEntry entry)`.
	fn read_flags(&mut self, entry: &JadxZipEntry) -> i32 {
		let buf = self.get_buffer();
		buf.position_int(entry.get_entry_start().wrapping_add(6));
		read_u2(buf)
	}
}

/// Java `static byte[] bufferToBytes(ByteBuffer buf, int start, int size)` (package-private).
pub(crate) fn buffer_to_bytes(buf: &mut ByteBuffer, start: i32, size: i32) -> Box<[i8]> {
	// JAVA: new byte[size] (negative size -> NegativeArraySizeException; `as usize` panics on alloc)
	let mut data: Box<[i8]> = vec![0i8; size as usize].into_boxed_slice();
	buf.position_int(start);
	buf.get_byte_arr(&mut data);
	data
}

/// Java `static InputStream bufferToStream(ByteBuffer buf, int start, int size)` (package-private).
pub(crate) fn buffer_to_stream(buf: &mut ByteBuffer, start: i32, size: i32) -> Box<dyn InputStream> {
	buf.position_int(start);
	let mut stream_buf = buf.slice();
	stream_buf.limit_int(size);
	Box::new(ByteBufferBackedInputStream::new(stream_buf))
}

/// Java `private static int readU2(ByteBuffer buf)`.
fn read_u2(buf: &mut ByteBuffer) -> i32 {
	(buf.get_short() as i32) & 0xFFFF
}

/// Java `private static String readString(ByteBuffer buf, int fileNameLen)`.
fn read_string(buf: &mut ByteBuffer, file_name_len: i32) -> JStr {
	let mut bytes: Box<[i8]> = vec![0i8; file_name_len as usize].into_boxed_slice();
	buf.get_byte_arr(&mut bytes);
	// JAVA: new String(bytes, StandardCharsets.UTF_8) — malformed input becomes U+FFFD.
	// DIVERGENCE candidate: Rust's lossy decoder and the JDK decoder may differ in how many U+FFFD
	// they emit for some malformed sequences.
	let raw: Vec<u8> = bytes.iter().map(|b| *b as u8).collect();
	JStr::from(String::from_utf8_lossy(&raw).as_ref())
}

impl IZipParser for JadxZipParser {
	/// Java `@Override public ZipContent open() throws IOException`.
	fn open(&mut self, this: Shared<dyn IZipParser>) -> JResult<ZipContent> {
		self.load()?;
		// `new JadxZipEntry(this, ..)` needs the concrete `Shared<JadxZipParser>` of `this`;
		// `Shared::downcast` never borrows the object, so it is safe while the caller holds the
		// guard it used to reach `open`.
		let this_parser: Shared<JadxZipParser> = this
			.downcast::<JadxZipParser>(|_| unreachable!("Shared::downcast does not call as_any"))
			.expect("JadxZipParser.open: `this` is not this JadxZipParser");
		let r = java_try(|| {
			let mut max_entries_count = self.zip_security.get().get_max_entries_count();
			if max_entries_count == -1 {
				max_entries_count = i32::MAX;
			}
			let entries: Vec<Shared<dyn IZipEntry>>;
			if self.flags.contains(&ZipReaderFlags::IGNORE_CENTRAL_DIR_ENTRIES) {
				entries = self.search_local_file_headers(&this_parser, max_entries_count);
			} else {
				entries = self.load_from_central_dirs(&this_parser, max_entries_count)?;
			}
			// JAVA: new ZipContent(this, entries): the caller holds this parser's guard, so the
			// parser's `toString()` (duplicate-entry warning) is taken from `self`.
			let this_ref: &JadxZipParser = self;
			Ok(ZipContent::new_with_parser_text(this.clone(), entries, || JadxZipParser::to_jstring(this_ref)))
		});
		match r {
			Ok(v) => Ok(v),
			// JAVA: catch (Exception e)
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				if self.flags.contains(&ZipReaderFlags::DONT_USE_FALLBACK) {
					let mut sb = JStrBuilder::new();
					sb.append_str("Failed to open zip: ");
					sb.append(&self.zip_file.to_jstring());
					sb.append_str(", error: ");
					match e.get_message() {
						Some(m) => sb.append(m),
						None => sb.append_str("null"),
					};
					return Err(JavaThrowable::new(&IO_EXCEPTION, sb.build()).with_cause(e));
				}
				tracing::warn!(error = %e, "Zip open failed, switching to fallback parser, zip: {}", self.zip_file.to_jstring());
				// JAVA: return initFallbackParser(); — returns the same object kept in
				// `fallbackZipContent` (also closed by `close()`); OWNERSHIP.tsv holds it by value.
				let fallback: &mut ZipContent = self.init_fallback_parser();
				Ok(fallback.alias())
			}
			Err(e) => e.rethrow(),
		}
	}
}

impl Closeable for JadxZipParser {
	/// Java `@Override public void close() throws IOException`.
	fn close(&mut self) -> JResult<()> {
		// JAVA: try { .. } finally { reset fields }
		let r = java_try(|| {
			if let Some(fc) = self.file_channel.as_mut() {
				fc.close()?;
			}
			if let Some(f) = self.file.as_mut() {
				f.close()?;
			}
			if let Some(fzc) = self.fallback_zip_content.as_mut() {
				fzc.close()?;
			}
			Ok(())
		});
		self.file_channel = None;
		self.file = None;
		self.byte_buffer = None;
		self.released_size = None;
		self.end_of_cd_start = -2;
		self.fallback_zip_content = None;
		match r {
			Ok(()) => Ok(()),
			Err(e) => e.rethrow(),
		}
	}

	/// Java `toString()` override, reachable through `dyn IZipParser` / `Closeable`.
	fn to_jstring(&self) -> JStr {
		JadxZipParser::to_jstring(self)
	}
}

impl JadxZipParser {
	/// Java `public File getZipFile()`.
	pub fn get_zip_file(&self) -> File {
		self.zip_file.clone()
	}

	/// Java `public String toString()`: `"JadxZipParser{" + zipFile + '}'`.
	// Forwarded from `impl Closeable for JadxZipParser` so `dyn IZipParser` holders reach it.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("JadxZipParser{");
		sb.append(&self.zip_file.to_jstring());
		sb.append_char(b'}' as u16);
		sb.build()
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::zip::zip_reader::ZipReader;

	/// A zip with one stored entry `a.txt` = `hello`.
	fn stored_zip() -> Vec<u8> {
		let (name, data) = (b"a.txt", b"hello");
		let mut common: Vec<u8> = vec![20, 0, 0, 0, 0, 0, 0, 0, 0, 0];
		common.extend_from_slice(&0x3610_a686u32.to_le_bytes());
		common.extend_from_slice(&(data.len() as u32).to_le_bytes());
		common.extend_from_slice(&(data.len() as u32).to_le_bytes());
		common.extend_from_slice(&(name.len() as u16).to_le_bytes());
		common.extend_from_slice(&[0, 0]);
		let mut z: Vec<u8> = b"PK\x03\x04".to_vec();
		z.extend_from_slice(&common);
		z.extend_from_slice(name);
		z.extend_from_slice(data);
		let cd = z.len() as u32;
		z.extend_from_slice(b"PK\x01\x02\x14\x00");
		z.extend_from_slice(&common);
		z.extend_from_slice(&[0; 14]);
		z.extend_from_slice(name);
		let cd_len = z.len() as u32 - cd;
		z.extend_from_slice(b"PK\x05\x06\x00\x00\x00\x00\x01\x00\x01\x00");
		z.extend_from_slice(&cd_len.to_le_bytes());
		z.extend_from_slice(&cd.to_le_bytes());
		z.extend_from_slice(&[0, 0]);
		z
	}

	#[test]
	fn entries_stay_readable_after_release() {
		let path = std::env::temp_dir().join(format!("jadx-zip-release-{}.zip", std::process::id()));
		std::fs::write(&path, stored_zip()).unwrap();
		let content = ZipReader::new().open(&File::new(&JStr::from(path.to_str().unwrap()))).unwrap();
		let entry = content.get_entries()[0].clone();
		let read = || entry.get().get_bytes().iter().map(|&b| b as u8).collect::<Vec<u8>>();
		assert_eq!(read(), b"hello");
		for _ in 0..2 {
			entry.get().release_zip_memory();
			entry.get().release_zip_memory();
			assert_eq!(read(), b"hello");
		}
		// a file that changed in between is an error, not garbage
		entry.get().release_zip_memory();
		std::fs::write(&path, b"PK").unwrap();
		assert!(java_try(|| Ok(read())).is_err());
		let _ = std::fs::remove_file(&path);
	}
}
