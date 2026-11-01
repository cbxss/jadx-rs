// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/parser/ZipDeflate.java

// NOTE (guide gap): `jadx_java::java` has no `nio` (`java.nio.ByteBuffer`), no `io` (`InputStream`)
// and no `util::zip` (`java.util.zip.Inflater`, `InflaterInputStream`) modules yet. This file names
// them with the paths the other jadx-zip files assume (`jadx_java::java::nio::ByteBuffer`,
// `jadx_java::java::io::InputStream`). Every call into those types is a `todo!()` until the shims
// land; the surrounding Java control flow is kept as written.
// NOTE (guide gap): `java.util.zip.DataFormatException` (checked, extends `Exception`) is not in
// `jadx_java::java::exceptions`, so its `ThrowableClass` is defined here, like `FallbackException`.
// It should move to the shared core when `java.util.zip` lands.
// NOTE: `ZipDeflate` is a `final` utility class with only static members and no instances, so no
// struct is ported; its two static methods are free functions.
// NOTE (guide gap): `Inflater.setInput(ByteBuffer)` and `Inflater(boolean)` are JDK overloads that
// `OVERLOADS.tsv` does not list; they use the plain names `set_input` / `new`.
use jadx_java::java::exceptions::{JResult, JavaThrowable, ThrowableClass, EXCEPTION};
use jadx_java::java::io::InputStream;
use jadx_java::java::nio::ByteBuffer;
use jadx_java::java::util::zip::{Inflater, InflaterInputStream};
use jadx_java::java::JStrBuilder;

use crate::zip::i_zip_entry::IZipEntry;
use crate::zip::parser::jadx_zip_entry::JadxZipEntry;
use crate::zip::parser::jadx_zip_parser::buffer_to_stream;

/// `java.util.zip.DataFormatException extends Exception` (checked: returned as `Err(..)` from
/// methods declaring `throws DataFormatException`).
pub static DATA_FORMAT_EXCEPTION: ThrowableClass = ThrowableClass {
	name: "java.util.zip.DataFormatException",
	parent: Some(&EXCEPTION),
};

// JAVA: private static final int BUFFER_SIZE = 4096;
const BUFFER_SIZE: i32 = 4096;

/// Java `static byte[] decompressEntryToBytes(ByteBuffer buf, JadxZipEntry entry) throws DataFormatException`.
pub(crate) fn decompress_entry_to_bytes(
	buf: &mut ByteBuffer,
	entry: &JadxZipEntry,
) -> JResult<Box<[i8]>> {
	// JAVA: buf.position(entry.getDataStart());
	todo!("ZipDeflate.java:14: needs jadx_java::java::nio::ByteBuffer: position(int)");
	// JAVA: ByteBuffer entryBuf = buf.slice();
	// JAVA: entryBuf.limit((int) entry.getCompressedSize());
	#[allow(unreachable_code)]
	let entry_buf: ByteBuffer = todo!("ZipDeflate.java:16: needs jadx_java::java::nio::ByteBuffer: slice(), limit(int)");
	if entry.get_uncompressed_size() > i32::MAX as i64 {
		// JAVA: throw new DataFormatException("Entry too large: " + entry.getUncompressedSize());
		return Err(JavaThrowable::new(
			&DATA_FORMAT_EXCEPTION,
			format!("Entry too large: {}", entry.get_uncompressed_size()),
		));
	}
	// JAVA: byte[] out = new byte[(int) entry.getUncompressedSize()];
	// A negative length makes Java throw NegativeArraySizeException.
	let out_len: i32 = entry.get_uncompressed_size() as i32;
	let mut out: Vec<i8> =
		vec![0; usize::try_from(out_len).expect("NegativeArraySizeException")];
	// JAVA: Inflater inflater = new Inflater(true);
	let mut inflater: Inflater = todo!("ZipDeflate.java:26: needs jadx_java::java::util::zip::Inflater: new(boolean nowrap)");
	// JAVA: inflater.setInput(entryBuf);
	inflater.set_input(&entry_buf);
	// JAVA: int written = inflater.inflate(out);
	// inflate() declares DataFormatException, so it returns JResult<i32>.
	let written: i32 = inflater.inflate(&mut out)?;
	// JAVA: inflater.end();
	inflater.end();
	// JAVA: if (written != out.length) {
	if written != out.len() as i32 {
		// JAVA: throw new DataFormatException("Unexpected size of decompressed entry: " + entry
		//       + ", got: " + written + ", expected: " + out.length);
		let mut sb = JStrBuilder::new();
		sb.append_str("Unexpected size of decompressed entry: ");
		sb.append(&entry.to_jstring());
		sb.append_str(", got: ");
		sb.append_str(&written.to_string());
		sb.append_str(", expected: ");
		sb.append_str(&(out.len() as i32).to_string());
		return Err(JavaThrowable::new(&DATA_FORMAT_EXCEPTION, sb.build()));
	}
	// JAVA: return out;
	Ok(out.into_boxed_slice())
}

/// Java `static InputStream decompressEntryToStream(ByteBuffer buf, JadxZipEntry entry)`.
pub(crate) fn decompress_entry_to_stream(
	buf: &mut ByteBuffer,
	entry: &JadxZipEntry,
) -> Box<dyn InputStream> {
	// JAVA: InputStream stream = bufferToStream(buf, entry.getDataStart(), (int) entry.getCompressedSize());
	let stream: Box<dyn InputStream> = buffer_to_stream(
		buf,
		entry.get_data_start(),
		entry.get_compressed_size() as i32,
	);
	// JAVA: Inflater inflater = new Inflater(true);
	let inflater: Inflater = todo!("ZipDeflate.java:50: needs jadx_java::java::util::zip::Inflater: new(boolean nowrap)");
	// JAVA: return new InflaterInputStream(stream, inflater, BUFFER_SIZE);
	todo!("ZipDeflate.java:52: needs jadx_java::java::util::zip::InflaterInputStream: new(InputStream, Inflater, int)")
}
