// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/io/ByteBufferBackedInputStream.java

// `InputStream` is `jadx_java::java::io::InputStream`, `JResult` is
// `jadx_java::java::exceptions::JResult`, `ByteBuffer` is `jadx_java::java::nio::ByteBuffer`.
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
		if !self.buf.has_remaining() {
			return Ok(-1);
		}
		Ok((self.buf.get() as i32) & 0xFF)
	}

	pub fn read_byte_arr_int_int(&mut self, bytes: &mut [i8], off: i32, len: i32) -> JResult<i32> {
		// JAVA: if (!buf.hasRemaining()) return -1;
		//       int readLen = Math.min(len, buf.remaining()); buf.get(bytes, off, readLen); return readLen;
		if !self.buf.has_remaining() {
			return Ok(-1);
		}
		let read_len = std::cmp::min(len, self.buf.remaining());
		self.buf.get_byte_arr_int_int(bytes, off, read_len);
		Ok(read_len)
	}

	pub fn mark_supported(&self) -> bool {
		true
	}

	// JAVA: public synchronized void mark(int unused)
	// JAVA: synchronized(this)
	pub fn mark(&mut self, unused: i32) {
		let _ = unused;
		self.marked_position = self.buf.position();
	}

	// JAVA: public synchronized void reset()
	// JAVA: synchronized(this)
	pub fn reset(&mut self) {
		self.buf.position_int(self.marked_position);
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
