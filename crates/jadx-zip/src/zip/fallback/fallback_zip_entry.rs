// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/fallback/FallbackZipEntry.java

// `java.util.zip.ZipEntry` is the `jadx_java::java::util::zip::ZipEntry` shim; `File` and
// `InputStream` have the same shapes as in `i_zip_entry.rs` (`File` as an owned value,
// `InputStream` as `Box<dyn InputStream>`).
// `FallbackZipParser` is ported in `fallback_zip_parser.rs`: this file calls
// `FallbackZipParser::get_bytes(&self, &FallbackZipEntry) -> Box<[i8]>`,
// `FallbackZipParser::get_input_stream(&self, &FallbackZipEntry) -> Box<dyn InputStream>` and
// `FallbackZipParser::get_zip_file(&self) -> File`.
use jadx_java::java::io::{File, InputStream};
use jadx_java::java::object::{object_to_string, ObjectIdentity};
use jadx_java::java::util::zip::ZipEntry;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::zip::fallback::fallback_zip_parser::FallbackZipParser;
use crate::zip::i_zip_entry::IZipEntry;

/// Java `public class FallbackZipEntry implements IZipEntry`.
///
/// Value struct with identity equality (TYPES.tsv, empty Rust column). Java's `new
/// FallbackZipEntry(this, ..)` in `FallbackZipParser.open()` shares the parser object, so `parser`
/// is a `Shared<FallbackZipParser>` handle (PORTING.md rule 9). It is the concrete class and not
/// `Shared<dyn IZipParser>`, because `getBytes` / `getInputStream` / `getZipFile` are not members
/// of `IZipParser`.
///
/// Entries are held by `ZipContent` as `Shared<dyn IZipEntry>`; the parser wraps the value returned
/// by `new` before it is stored.
pub struct FallbackZipEntry {
	parser: Shared<FallbackZipParser>,
	zip_entry: ZipEntry,
	/// Not a Java field: stand-in for the JVM identity hash read by the un-overridden
	/// `Object.toString()` (PORTING.md "Identity hash and class names").
	java_identity: ObjectIdentity,
}

jadx_java::java_object!(FallbackZipEntry, "jadx.zip.fallback.FallbackZipEntry", identity = java_identity);

impl FallbackZipEntry {
	/// Java `public FallbackZipEntry(FallbackZipParser parser, ZipEntry zipEntry)`.
	pub fn new(parser: Shared<FallbackZipParser>, zip_entry: ZipEntry) -> FallbackZipEntry {
		FallbackZipEntry { parser, zip_entry, java_identity: ObjectIdentity::new() }
	}

	/// Java `public ZipEntry getZipEntry()`: returns the internal field.
	pub fn get_zip_entry(&self) -> &ZipEntry {
		&self.zip_entry
	}
}

impl IZipEntry for FallbackZipEntry {
	/// Java `public String getName()`: `zipEntry.getName()`.
	fn get_name(&self) -> JStr {
		self.zip_entry.get_name()
	}

	/// Java `public boolean preferBytes()`: `false`.
	fn prefer_bytes(&self) -> bool {
		false
	}

	/// Java `public byte[] getBytes()`: `parser.getBytes(this)`.
	fn get_bytes(&self) -> Box<[i8]> {
		self.parser.get().get_bytes(self)
	}

	/// Java `public InputStream getInputStream()`: `parser.getInputStream(this)`.
	fn get_input_stream(&self) -> Box<dyn InputStream> {
		self.parser.get().get_input_stream(self)
	}

	/// Java `public long getCompressedSize()`: `zipEntry.getCompressedSize()`.
	fn get_compressed_size(&self) -> i64 {
		self.zip_entry.get_compressed_size()
	}

	/// Java `public long getUncompressedSize()`: `zipEntry.getSize()`.
	fn get_uncompressed_size(&self) -> i64 {
		self.zip_entry.get_size()
	}

	/// Java `public boolean isDirectory()`: `zipEntry.isDirectory()`.
	fn is_directory(&self) -> bool {
		self.zip_entry.is_directory()
	}

	/// Java `public File getZipFile()`: `parser.getZipFile()`.
	fn get_zip_file(&self) -> File {
		self.parser.get().get_zip_file()
	}

	/// Java `toString()`: not overridden by `FallbackZipEntry`, so it is `Object.toString()`:
	/// `jadx.zip.fallback.FallbackZipEntry@<hex identity hash>`. Reached by the `Failed to process
	/// zip entry` and invalid-entry warnings.
	fn to_jstring(&self) -> JStr {
		object_to_string(self)
	}
}
