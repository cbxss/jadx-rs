// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/io/ByteBufferBackedInputStream.java

// NOTE (guide gap): `jadx_java::java` has no `java.nio` and no `java.io` support yet. This file
// follows the jadx-zip convention (same as limited_input_stream.rs): `InputStream` is
// `jadx_java::java::io::InputStream` and `JResult` is `jadx_java::java::exceptions::JResult`.
// `java.nio.ByteBuffer` is absent from the shared core and from TYPES.tsv, so
// `jadx_java::java::nio::ByteBuffer` is a path this port assumes. Every ByteBuffer call is todo!()
// until that type exists.
use jadx_java::java::exceptions::JResult;
use jadx_java::java::io::InputStream;
use jadx_java::java::nio::ByteBuffer;

pub struct ByteBufferBackedInputStream {
	// JAVA: private final ByteBuffer buf; — the only caller passes `buf.slice()`
	// (JadxZipParser.java:405), which is never used again by the parser, so owning it by value is
	// safe. The ByteBuffer type must model slice(): share backing storage with the parent buffer
	// while keeping an independent position and limit, not a copy.
	buf: ByteBuffer,
	// JAVA: private int markedPosition = 0;
	marked_position: i32,
}

impl ByteBufferBackedInputStream {
	pub fn new(buf: ByteBuffer) -> ByteBufferBackedInputStream {
		// JAVA: this.buf = buf;
		ByteBufferBackedInputStream { buf, marked_position: 0 }
	}

	pub fn read(&mut self) -> JResult<i32> {
		// JAVA: if (!buf.hasRemaining()) return -1; return buf.get() & 0xFF;
		todo!("ByteBufferBackedInputStream.java:17: needs jadx_java::java::nio::ByteBuffer: hasRemaining() / get()")
	}

	pub fn read_byte_arr_int_int(&mut self, bytes: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		// JAVA: if (!buf.hasRemaining()) return -1;
		//       int readLen = Math.min(len, buf.remaining()); buf.get(bytes, off, readLen); return readLen;
		todo!("ByteBufferBackedInputStream.java:25: needs jadx_java::java::nio::ByteBuffer: hasRemaining() / remaining() / get(byte[], int, int)")
	}

	pub fn mark_supported(&self) -> bool {
		true
	}

	// JAVA: public synchronized void mark(int unused)
	// JAVA: synchronized(this)
	pub fn mark(&mut self, unused: i32) {
		let _ = unused;
		todo!("ByteBufferBackedInputStream.java:41: needs jadx_java::java::nio::ByteBuffer: position()")
	}

	// JAVA: public synchronized void reset()
	// JAVA: synchronized(this)
	pub fn reset(&mut self) {
		todo!("ByteBufferBackedInputStream.java:46: needs jadx_java::java::nio::ByteBuffer: position(int)")
	}
}

/// `ByteBufferBackedInputStream extends InputStream`: the overridden members delegate to the
/// inherent methods. `reset()` has no `throws` in Java, so the inherent version returns `()`.
impl InputStream for ByteBufferBackedInputStream {
	fn read(&mut self) -> JResult<i32> {
		ByteBufferBackedInputStream::read(self)
	}

	fn read_byte_arr_int_int(&mut self, bytes: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		ByteBufferBackedInputStream::read_byte_arr_int_int(self, bytes, off, len)
	}

	fn mark_supported(&self) -> bool {
		ByteBufferBackedInputStream::mark_supported(self)
	}

	fn mark(&mut self, unused: i32) {
		ByteBufferBackedInputStream::mark(self, unused)
	}

	fn reset(&mut self) -> JResult<()> {
		ByteBufferBackedInputStream::reset(self);
		Ok(())
	}
}
