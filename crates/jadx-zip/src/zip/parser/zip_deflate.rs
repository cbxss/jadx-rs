// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/parser/ZipDeflate.java

// NOTE: `ZipDeflate` is a `final` utility class with only static members and no instances, so no
// struct is ported; its two static methods are free functions.
// NOTE (shim gap): the `Inflater` shim has no `setInput(ByteBuffer)` overload; it is expressed as
// copying the buffer's remaining bytes (`get(byte[])`, which advances the position as Java's
// overload does once consumed) into `setInput(byte[])`. `entryBuf` is a local slice, so the
// position side effect is not observable.
use jadx_java::java::exceptions::{JResult, JavaThrowable};
use jadx_java::java::io::InputStream;
use jadx_java::java::nio::ByteBuffer;
use jadx_java::java::util::zip::{Inflater, InflaterInputStream};
use jadx_java::java::JStrBuilder;

use crate::zip::i_zip_entry::IZipEntry;
use crate::zip::parser::jadx_zip_entry::JadxZipEntry;
use crate::zip::parser::jadx_zip_parser::buffer_to_stream;

/// `java.util.zip.DataFormatException` (re-exported from the shared shim so catch sites match).
pub use jadx_java::java::util::zip::DATA_FORMAT_EXCEPTION;

// JAVA: private static final int BUFFER_SIZE = 4096;
const BUFFER_SIZE: i32 = 4096;

/// Java `static byte[] decompressEntryToBytes(ByteBuffer buf, JadxZipEntry entry) throws DataFormatException`.
pub(crate) fn decompress_entry_to_bytes(
	buf: &mut ByteBuffer,
	entry: &JadxZipEntry,
) -> JResult<Box<[i8]>> {
	// JAVA: buf.position(entry.getDataStart());
	buf.position_int(entry.get_data_start());
	// JAVA: ByteBuffer entryBuf = buf.slice();
	let mut entry_buf: ByteBuffer = buf.slice();
	// JAVA: entryBuf.limit((int) entry.getCompressedSize());
	entry_buf.limit_int(entry.get_compressed_size() as i32);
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
	let mut inflater: Inflater = Inflater::new(true);
	// JAVA: inflater.setInput(entryBuf);
	let mut entry_bytes: Vec<i8> = vec![0; entry_buf.remaining() as usize];
	entry_buf.get_byte_arr(&mut entry_bytes);
	inflater.set_input(&entry_bytes);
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

/// Not Java: the first `n` bytes of the entry, or `None` if they can't be read (then
/// `decompress_entry_to_bytes` reports the error).
pub(crate) fn decompress_entry_start(buf: &ByteBuffer, entry: &JadxZipEntry, n: usize) -> Option<Vec<i8>> {
	/// Compressed bytes to read: the header of a block with its code tables is smaller.
	const MAX_INPUT: i64 = 4096;
	let size = entry.get_uncompressed_size();
	let start = entry.get_data_start();
	let packed_size = entry.get_compressed_size();
	if start < 0 || size < 0 || packed_size < 0 || start as i64 + packed_size > buf.limit() as i64 {
		return None;
	}
	let mut input: Vec<i8> = vec![0; packed_size.min(MAX_INPUT) as usize];
	let mut entry_buf: ByteBuffer = buf.duplicate();
	entry_buf.position_int(start);
	entry_buf.get_byte_arr(&mut input);
	let mut out: Vec<i8> = vec![0; n.min(size as usize)];
	let mut inflater: Inflater = Inflater::new(true);
	inflater.set_input(&input);
	let written: i32 = inflater.inflate(&mut out).ok()?;
	(written as usize == out.len()).then_some(out)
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
	let inflater: Inflater = Inflater::new(true);
	// JAVA: return new InflaterInputStream(stream, inflater, BUFFER_SIZE);
	Box::new(InflaterInputStream::new(stream, inflater, BUFFER_SIZE))
}
