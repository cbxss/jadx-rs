// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/parser/JadxZipEntry.java

// NOTE (guide gap): `jadx_java::java` has no `io` module yet (`java.io.File`, `java.io.InputStream`);
// same shapes as `i_zip_entry.rs` (`File` as an owned value, `InputStream` as `Box<dyn InputStream>`).
// `File.getName()` is assumed as `File::get_name(&self) -> JStr`.
// `JadxZipParser` is ported in parallel in `jadx_zip_parser.rs`: this file calls
// `JadxZipParser::get_bytes(&mut self, &JadxZipEntry) -> Box<[i8]>`,
// `JadxZipParser::get_input_stream(&mut self, &JadxZipEntry) -> Box<dyn InputStream>` and
// `JadxZipParser::get_zip_file(&self) -> File`.
use jadx_java::java::io::{File, InputStream};
use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::zip::i_zip_entry::IZipEntry;
use crate::zip::parser::jadx_zip_parser::JadxZipParser;

/// Java `public final class JadxZipEntry implements IZipEntry`.
///
/// Value struct with identity equality (TYPES.tsv). Java's `new JadxZipEntry(this, ..)` in
/// `JadxZipParser` shares the parser object, so `parser` is a `Shared<JadxZipParser>` handle
/// (PORTING.md rule 9), like `FallbackZipEntry.parser`.
pub struct JadxZipEntry {
	parser: Shared<JadxZipParser>,
	file_name: JStr,
	compress_method: i32,
	entry_start: i32,
	data_start: i32,
	compressed_size: i64,
	uncompressed_size: i64,
}

impl JadxZipEntry {
	/// Java package-private constructor
	/// `JadxZipEntry(JadxZipParser parser, String fileName, int entryStart, int dataStart,
	/// int compressMethod, long compressedSize, long uncompressedSize)`.
	pub(crate) fn new(
		parser: Shared<JadxZipParser>,
		file_name: JStr,
		entry_start: i32,
		data_start: i32,
		compress_method: i32,
		compressed_size: i64,
		uncompressed_size: i64,
	) -> JadxZipEntry {
		JadxZipEntry {
			parser,
			file_name,
			entry_start,
			data_start,
			compress_method,
			compressed_size,
			uncompressed_size,
		}
	}

	/// Java `public boolean isSizesValid()`.
	pub fn is_sizes_valid(&self) -> bool {
		if self.compressed_size <= 0 {
			return false;
		}
		if self.uncompressed_size <= 0 {
			return false;
		}
		self.compressed_size <= self.uncompressed_size
	}

	/// Java `public int getEntryStart()`.
	pub fn get_entry_start(&self) -> i32 {
		self.entry_start
	}

	/// Java `public int getDataStart()`.
	pub fn get_data_start(&self) -> i32 {
		self.data_start
	}

	/// Java `public int getCompressMethod()`.
	pub fn get_compress_method(&self) -> i32 {
		self.compress_method
	}
}

impl IZipEntry for JadxZipEntry {
	/// Java `public String getName()`.
	fn get_name(&self) -> JStr {
		self.file_name.clone()
	}

	/// Java `public long getCompressedSize()`.
	fn get_compressed_size(&self) -> i64 {
		self.compressed_size
	}

	/// Java `public long getUncompressedSize()`.
	fn get_uncompressed_size(&self) -> i64 {
		self.uncompressed_size
	}

	/// Java `public boolean isDirectory()`: `fileName.endsWith("/")`.
	fn is_directory(&self) -> bool {
		self.file_name.ends_with(&JStr::from("/"))
	}

	/// Java `public boolean preferBytes()`: `true`.
	fn prefer_bytes(&self) -> bool {
		true
	}

	/// Not Java (PORTING.md §33 E1): see `JadxZipParser::get_stored_view`.
	fn get_stored_view(&self) -> Option<jadx_java::java::nio::ByteBuffer> {
		self.parser.get().get_stored_view(self)
	}

	fn get_first_bytes(&self, n: usize) -> Option<Vec<i8>> {
		self.parser.get().get_first_bytes(self, n)
	}

	fn release_zip_memory(&self) {
		self.parser.get().release_memory();
	}

	/// Java `public byte[] getBytes()`: `parser.getBytes(this)`.
	/// JAVA: `JadxZipParser.getBytes` is `synchronized` (the `Shared` guard plays that role here).
	fn get_bytes(&self) -> Box<[i8]> {
		self.parser.get().get_bytes(self)
	}

	/// Java `public InputStream getInputStream()`: `parser.getInputStream(this)`.
	/// JAVA: `JadxZipParser.getInputStream` is `synchronized`.
	fn get_input_stream(&self) -> Box<dyn InputStream> {
		self.parser.get().get_input_stream(self)
	}

	/// Java `public File getZipFile()`: `parser.getZipFile()`.
	fn get_zip_file(&self) -> File {
		self.parser.get().get_zip_file()
	}

	/// Java `public String toString()`: `parser.getZipFile().getName() + ':' + fileName`.
	fn to_jstring(&self) -> JStr {
		let zip_file = self.parser.get().get_zip_file();
		let mut sb = JStrBuilder::new();
		sb.append(&zip_file.get_name());
		sb.append_char(b':' as u16);
		sb.append(&self.file_name);
		sb.build()
	}
}
