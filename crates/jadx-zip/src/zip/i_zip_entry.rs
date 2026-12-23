// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/IZipEntry.java

// NOTE (guide gap): `jadx_java::java` has no `io` module yet (`java.io.File`, `java.io.InputStream`).
// This file uses `jadx_java::java::io::{File, InputStream}` with the shapes the rest of the port
// already assumes: `File` as an owned value (JadxArgs.outDir), `InputStream` as `Box<dyn InputStream>`
// (ParserStream.input). See report.
use jadx_java::java::io::{File, InputStream};
use jadx_java::java::JStr;

/// Java `public interface IZipEntry`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity`; implementors `FallbackZipEntry`
/// (`jadx.zip.fallback.FallbackZipEntry`) and `JadxZipEntry` (`jadx.zip.parser.JadxZipEntry`).
/// Holders: TYPES.tsv gives an empty Rust column and `identity` equality, so per PORTING.md
/// (rule 9) an `IZipEntry` holder is `Shared<dyn IZipEntry>`. NOTE (table conflict, coordinator):
/// OWNERSHIP.tsv currently lists `ResourceFile.zipEntry` as `Option<IZipEntry>` and
/// `ZipContent.entries` / `entriesMap` as `Vec<IZipEntry>` / `HashMap<JStr, IZipEntry>` by value,
/// which cannot hold an unsized `dyn` value. Not hand-edited here.
///
/// No fields and no constants. Every member is a getter; none of them throws a checked exception.
/// None of the members is overloaded in OVERLOADS.tsv, so each keeps its plain snake_case name.
/// No `cx`/`root` is needed: zip entries are not arena nodes.
pub trait IZipEntry {
	/// Java `String getName()`: zip entry name.
	fn get_name(&self) -> JStr;

	/// Java `byte[] getBytes()`: uncompressed bytes. Implementors read the data on each call
	/// (`parser.getBytes(this)`), so this is an owned array, not a live view.
	fn get_bytes(&self) -> Box<[i8]>;

	/// Java `InputStream getInputStream()`: stream of uncompressed bytes.
	fn get_input_stream(&self) -> Box<dyn InputStream>;

	/// Java `long getCompressedSize()`.
	fn get_compressed_size(&self) -> i64;

	/// Java `long getUncompressedSize()`.
	fn get_uncompressed_size(&self) -> i64;

	/// Java `boolean isDirectory()`.
	fn is_directory(&self) -> bool;

	/// Java `File getZipFile()`: the zip file this entry belongs to.
	fn get_zip_file(&self) -> File;

	/// Java `boolean preferBytes()`: true if `get_bytes` is more optimal to use than
	/// `get_input_stream`.
	fn prefer_bytes(&self) -> bool;

	/// Java `toString()` of the dynamic implementor (not declared on the interface; dispatched
	/// on the concrete class). Reaches output via `ZipReader.readEntries`:
	/// `"Failed to process zip entry: " + entry`. `JadxZipEntry`:
	/// `parser.getZipFile().getName() + ':' + fileName`. `FallbackZipEntry` does not override
	/// it: `Object.toString()` (`jadx.zip.fallback.FallbackZipEntry@<identity hash hex>`).
	fn to_jstring(&self) -> JStr;

	/// Not Java (PORTING.md §33 E1): a zero-copy read-only view of this entry's bytes when the
	/// implementor can give one (an uncompressed entry of a memory-mapped zip); otherwise `None`
	/// and the caller uses `get_bytes`. Same bytes as `get_bytes`.
	fn get_stored_view(&self) -> Option<jadx_java::java::nio::ByteBuffer> {
		None
	}

	/// Not Java: the first `n` bytes of `get_bytes` (all of them if the entry is shorter) without
	/// unpacking the rest, or `None` if the implementor can't give them (the caller uses
	/// `get_bytes`). Lets a loader check an entry's magic number cheaply. An error in the
	/// compressed data after these bytes is not found.
	fn get_first_bytes(&self, _n: usize) -> Option<Vec<i8>> {
		None
	}

	/// Not Java: lets the implementor drop the zip file's bytes it keeps in memory. Entries stay
	/// readable; the next read loads the file again.
	fn release_zip_memory(&self) {}
}
