// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/fallback/FallbackZipEntry.java

// NOTE (guide gap): `java.util.zip.ZipEntry` has no Rust type yet: it is not in TYPES.tsv and
// `jadx_java::java` has no `util::zip` module. The field uses `jadx_java::java::util::zip::ZipEntry`
// as the shape; every member that reads a `ZipEntry` is a `todo!` below.
// NOTE (guide gap): `jadx_java::java` has no `io` module yet (`java.io.File`, `java.io.InputStream`);
// same shapes as `i_zip_entry.rs` (`File` as an owned value, `InputStream` as `Box<dyn InputStream>`).
// `FallbackZipParser` is ported in `fallback_zip_parser.rs` (not yet): this file calls
// `FallbackZipParser::get_bytes(&self, &FallbackZipEntry) -> Box<[i8]>`,
// `FallbackZipParser::get_input_stream(&self, &FallbackZipEntry) -> Box<dyn InputStream>` and
// `FallbackZipParser::get_zip_file(&self) -> File`.
use jadx_java::java::io::{File, InputStream};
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
}

impl FallbackZipEntry {
	/// Java `public FallbackZipEntry(FallbackZipParser parser, ZipEntry zipEntry)`.
	pub fn new(parser: Shared<FallbackZipParser>, zip_entry: ZipEntry) -> FallbackZipEntry {
		FallbackZipEntry { parser, zip_entry }
	}

	/// Java `public ZipEntry getZipEntry()`: returns the internal field.
	pub fn get_zip_entry(&self) -> &ZipEntry {
		&self.zip_entry
	}
}

impl IZipEntry for FallbackZipEntry {
	/// Java `public String getName()`: `zipEntry.getName()`.
	fn get_name(&self) -> JStr {
		todo!("FallbackZipEntry.java:24: needs java.util.zip.ZipEntry.getName (no Rust type for ZipEntry yet)")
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
		todo!("FallbackZipEntry.java:44: needs java.util.zip.ZipEntry.getCompressedSize (no Rust type for ZipEntry yet)")
	}

	/// Java `public long getUncompressedSize()`: `zipEntry.getSize()`.
	fn get_uncompressed_size(&self) -> i64 {
		todo!("FallbackZipEntry.java:49: needs java.util.zip.ZipEntry.getSize (no Rust type for ZipEntry yet)")
	}

	/// Java `public boolean isDirectory()`: `zipEntry.isDirectory()`.
	fn is_directory(&self) -> bool {
		todo!("FallbackZipEntry.java:54: needs java.util.zip.ZipEntry.isDirectory (no Rust type for ZipEntry yet)")
	}

	/// Java `public File getZipFile()`: `parser.getZipFile()`.
	fn get_zip_file(&self) -> File {
		self.parser.get().get_zip_file()
	}

	/// Java `toString()`: not overridden by `FallbackZipEntry`, so it is `Object.toString()`:
	/// `jadx.zip.fallback.FallbackZipEntry@<hex identity hash>`. The identity hash has no stand-in
	/// for this non-arena object yet (`hash::identity_hash_stand_in` needs an ordinal or index), so
	/// it is left unported. Reached by the `Failed to process zip entry` and invalid-entry warnings.
	fn to_jstring(&self) -> JStr {
		todo!("FallbackZipEntry.java:9: Object.toString() identity hash: no stand-in index for a non-arena object (DIVERGENCES.md identity hash)")
	}
}
