//! `java.nio` emulation: `ByteBuffer` (heap and read-only mapped), `ByteOrder`, and
//! `java.nio.channels.FileChannel` (`size`, `map(READ_ONLY, ..)`, `close`).
//!
//! Only the reading side of `ByteBuffer` is emulated (the ports never `put`). The backing storage is
//! a shared `ByteStore` (a heap `Arc<[i8]>`, or a read-only file mapping for `FileChannel.map`,
//! PORTING.md §32 D2), so `slice()`, `duplicate()` and `Clone` share it while each buffer keeps its
//! own position / limit / mark, as in Java.
//!
//! Exceptions follow JDK 17: `BufferUnderflowException` (no message) for relative reads past the
//! limit, `IndexOutOfBoundsException` (no message) for absolute reads out of range,
//! `IllegalArgumentException` with the JDK message for bad `position` / `limit` / `allocate`
//! arguments. All of them are unchecked, so they unwind via `exceptions::throw`.
//!
//! Naming (OVERLOADS.tsv convention, as the ports use it): the no-arg overload keeps the plain name,
//! the others get the parameter suffix: `position()` / `position_int(i32)`, `limit()` /
//! `limit_int(i32)`, `get()` / `get_byte_arr(&mut [i8])` / `get_byte_arr_int_int(..)`,
//! `get_int()` / `get_int_int(index)`, same for short and long. `order(ByteOrder)` consumes and
//! returns the buffer (Java returns `this`), so `ByteBuffer::wrap(b).order(LITTLE_ENDIAN)` chains.

use std::sync::Arc;

use super::exceptions::{
	throw, ThrowableClass, ILLEGAL_ARGUMENT_EXCEPTION, INDEX_OUT_OF_BOUNDS_EXCEPTION, RUNTIME_EXCEPTION,
	UNSUPPORTED_OPERATION_EXCEPTION,
};
use super::{JStr, JavaThrowable};

/// `java.nio.BufferUnderflowException extends RuntimeException`.
pub static BUFFER_UNDERFLOW_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "java.nio.BufferUnderflowException", parent: Some(&RUNTIME_EXCEPTION) };

/// `java.nio.ByteOrder`. `toString()` is the constant name.
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ByteOrder {
	BIG_ENDIAN,
	LITTLE_ENDIAN,
}

impl ByteOrder {
	/// `ByteOrder.nativeOrder()`.
	pub fn native_order() -> ByteOrder {
		if cfg!(target_endian = "little") { ByteOrder::LITTLE_ENDIAN } else { ByteOrder::BIG_ENDIAN }
	}

	/// `ByteOrder.toString()`.
	pub fn to_jstring(&self) -> JStr {
		JStr::from(match self {
			ByteOrder::BIG_ENDIAN => "BIG_ENDIAN",
			ByteOrder::LITTLE_ENDIAN => "LITTLE_ENDIAN",
		})
	}
}

/// PORTING.md 31 a M3: a zero-filled `byte[len]` allocated once, directly as the shared backing
/// array of a `ByteBuffer` (no `Vec` first and no copy into the `Arc`). The caller fills it through
/// `Arc::get_mut` before sharing it.
pub fn new_zeroed_byte_array(len: usize) -> Arc<[i8]> {
	// SAFETY: all-zero bytes are a valid `i8`.
	unsafe { Arc::<[i8]>::new_zeroed_slice(len).assume_init() }
}

/// PORTING.md 31 a M3: `&mut [i8]` as bytes, for reading a file straight into a Java `byte[]`.
pub fn as_u8_mut(b: &mut [i8]) -> &mut [u8] {
	// SAFETY: `i8` and `u8` have the same size, alignment and validity (every bit pattern).
	unsafe { std::slice::from_raw_parts_mut(b.as_mut_ptr().cast::<u8>(), b.len()) }
}

/// Byte arrays accepted by `ByteBuffer::wrap`: the ports hold Java `byte[]` as `Vec<i8>`,
/// `Box<[i8]>` or (dex input) `Vec<u8>`.
pub trait IntoByteArray {
	fn into_byte_array(self) -> Arc<[i8]>;
}

impl IntoByteArray for Arc<[i8]> {
	fn into_byte_array(self) -> Arc<[i8]> {
		self
	}
}
impl IntoByteArray for Vec<i8> {
	fn into_byte_array(self) -> Arc<[i8]> {
		Arc::from(self)
	}
}
impl IntoByteArray for Box<[i8]> {
	fn into_byte_array(self) -> Arc<[i8]> {
		Arc::from(self)
	}
}
impl IntoByteArray for &[i8] {
	fn into_byte_array(self) -> Arc<[i8]> {
		Arc::from(self)
	}
}
impl IntoByteArray for Vec<u8> {
	fn into_byte_array(self) -> Arc<[i8]> {
		self.into_iter().map(|b| b as i8).collect()
	}
}
impl IntoByteArray for &[u8] {
	fn into_byte_array(self) -> Arc<[i8]> {
		self.iter().map(|b| *b as i8).collect()
	}
}

/// Backing store of a `ByteBuffer` (PORTING.md §32 D2): a Java `byte[]` (heap buffers), or the
/// pages of a read-only file mapping (`FileChannel.map`, Java's `MappedByteBuffer`). Cloning
/// shares the store.
#[derive(Clone)]
enum ByteStore {
	Heap(Arc<[i8]>),
	#[cfg(unix)]
	Mapped(Arc<mapping::MappedRegion>),
}

const _: () = assert!(std::mem::size_of::<ByteStore>() == 16);

impl std::ops::Deref for ByteStore {
	type Target = [i8];
	#[inline]
	fn deref(&self) -> &[i8] {
		match self {
			ByteStore::Heap(a) => a,
			#[cfg(unix)]
			ByteStore::Mapped(m) => m.bytes(),
		}
	}
}

/// PORTING.md §32 D2: a read-only shared file mapping, as the JDK's `FileChannelImpl.map` makes
/// for `MapMode.READ_ONLY` (`mmap(PROT_READ, MAP_SHARED)` from the page-aligned position, the
/// buffer starting `position % pageSize` bytes in). Unmapped when the last buffer over it is
/// dropped (Java: when the buffer is collected). Divergence (DIVERGENCES.md "Mapped files"): a
/// file truncated while mapped, or an I/O error of the backing storage, raises SIGBUS on access,
/// where the JDK throws `InternalError`; a file rewritten in place while mapped changes the bytes
/// behind the `&[i8]` that `bytes()` returns (formally undefined behaviour in Rust; Java just
/// reads the new bytes). Accepted by the user's §32 ruling: the input must not change mid-run.
#[cfg(unix)]
mod mapping {
	use std::fs::File;
	use std::os::unix::io::AsRawFd;

	pub struct MappedRegion {
		addr: *mut libc::c_void,
		map_len: usize,
		data: *const i8,
		len: usize,
	}

	// SAFETY: the region is mapped read-only and never written through this handle; it is
	// unmapped only in `drop`, when no reference to it is left. Soundness of `bytes()` assumes
	// the file is not modified in place or truncated by another process while mapped (see the
	// module comment and DIVERGENCES.md "Mapped files").
	unsafe impl Send for MappedRegion {}
	unsafe impl Sync for MappedRegion {}

	impl MappedRegion {
		/// Maps `len` (> 0) bytes of `file` from `position`; the OS error on failure.
		pub fn map(file: &File, position: u64, len: usize) -> std::io::Result<MappedRegion> {
			// SAFETY: sysconf has no preconditions.
			let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as u64;
			let page_position = position % page;
			let map_position = position - page_position;
			let map_len = len + page_position as usize;
			// SAFETY: a fresh read-only mapping of an open file descriptor; the result is checked.
			let addr = unsafe {
				libc::mmap(
					std::ptr::null_mut(),
					map_len,
					libc::PROT_READ,
					libc::MAP_SHARED,
					file.as_raw_fd(),
					map_position as libc::off_t,
				)
			};
			if addr == libc::MAP_FAILED {
				return Err(std::io::Error::last_os_error());
			}
			// SAFETY: `page_position < map_len`, inside the mapping.
			let data = unsafe { (addr as *const i8).add(page_position as usize) };
			Ok(MappedRegion { addr, map_len, data, len })
		}

		#[inline]
		pub fn bytes(&self) -> &[i8] {
			// SAFETY: `data .. data + len` lies in the live read-only mapping.
			unsafe { std::slice::from_raw_parts(self.data, self.len) }
		}
	}

	impl Drop for MappedRegion {
		fn drop(&mut self) {
			// SAFETY: unmaps exactly the region mapped in `map`; no slice of it outlives `self`.
			unsafe {
				libc::munmap(self.addr, self.map_len);
			}
		}
	}
}

/// `java.nio.ByteBuffer` (read side). `Clone` copies the buffer object (shared storage, same
/// position / limit / mark / order); Java code that aliases one buffer object must share the Rust
/// value instead (e.g. through `&mut`).
#[derive(Clone)]
pub struct ByteBuffer {
	hb: ByteStore,
	/// `arrayOffset()`: index in `hb` of element 0 of this buffer.
	offset: i32,
	mark: i32,
	position: i32,
	limit: i32,
	capacity: i32,
	big_endian: bool,
	/// Mapped (direct, read-only) buffer: `array()` throws.
	mapped: bool,
}

impl std::fmt::Debug for ByteBuffer {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.write_str(&self.to_jstring().to_string_lossy())
	}
}

fn underflow() -> ! {
	throw(JavaThrowable::without_message(&BUFFER_UNDERFLOW_EXCEPTION))
}

fn ioobe() -> ! {
	throw(JavaThrowable::without_message(&INDEX_OUT_OF_BOUNDS_EXCEPTION))
}

impl ByteBuffer {
	fn new_raw(hb: ByteStore, offset: i32, mark: i32, pos: i32, lim: i32, cap: i32, mapped: bool) -> ByteBuffer {
		ByteBuffer { hb, offset, mark, position: pos, limit: lim, capacity: cap, big_endian: true, mapped }
	}

	/// `ByteBuffer.allocate(int)`: zero-filled, position 0, limit = capacity, BIG_ENDIAN.
	pub fn allocate(capacity: i32) -> ByteBuffer {
		if capacity < 0 {
			throw(JavaThrowable::new(
				&ILLEGAL_ARGUMENT_EXCEPTION,
				format!("capacity < 0: ({} < 0)", capacity),
			));
		}
		let hb: Arc<[i8]> = vec![0i8; capacity as usize].into();
		ByteBuffer::new_raw(ByteStore::Heap(hb), 0, -1, 0, capacity, capacity, false)
	}

	/// `ByteBuffer.wrap(byte[])`: position 0, limit = capacity = array length, BIG_ENDIAN.
	pub fn wrap(array: impl IntoByteArray) -> ByteBuffer {
		let hb = array.into_byte_array();
		let len = hb.len() as i32;
		ByteBuffer::new_raw(ByteStore::Heap(hb), 0, -1, 0, len, len, false)
	}

	/// `ByteBuffer.wrap(byte[], int offset, int length)`: capacity = array length, position =
	/// offset, limit = offset + length. IndexOutOfBoundsException (JDK 17 message) on a bad range.
	pub fn wrap_byte_arr_int_int(array: impl IntoByteArray, offset: i32, length: i32) -> ByteBuffer {
		let hb = array.into_byte_array();
		let len = hb.len() as i32;
		check_from_index_size(offset, length, len);
		ByteBuffer::new_raw(ByteStore::Heap(hb), 0, -1, offset, offset + length, len, false)
	}

	/// `order(ByteOrder)`: sets the order and returns the buffer (Java returns `this`).
	pub fn order(mut self, bo: ByteOrder) -> ByteBuffer {
		self.big_endian = bo == ByteOrder::BIG_ENDIAN;
		self
	}

	/// `order()` (no-arg getter). Named `get_order` because `order(ByteOrder)` keeps the plain name.
	pub fn get_order(&self) -> ByteOrder {
		if self.big_endian { ByteOrder::BIG_ENDIAN } else { ByteOrder::LITTLE_ENDIAN }
	}

	pub fn capacity(&self) -> i32 {
		self.capacity
	}

	pub fn position(&self) -> i32 {
		self.position
	}

	/// `position(int)`: IllegalArgumentException if `new_position > limit` or `< 0`; drops a mark
	/// greater than the new position.
	pub fn position_int(&mut self, new_position: i32) -> &mut ByteBuffer {
		if new_position > self.limit || new_position < 0 {
			let msg = if new_position > self.limit {
				format!("newPosition > limit: ({} > {})", new_position, self.limit)
			} else {
				format!("newPosition < 0: ({} < 0)", new_position)
			};
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, msg));
		}
		if self.mark > new_position {
			self.mark = -1;
		}
		self.position = new_position;
		self
	}

	pub fn limit(&self) -> i32 {
		self.limit
	}

	/// `limit(int)`: IllegalArgumentException if `new_limit > capacity` or `< 0`; clamps the
	/// position and drops a mark beyond the new limit.
	pub fn limit_int(&mut self, new_limit: i32) -> &mut ByteBuffer {
		if new_limit > self.capacity || new_limit < 0 {
			let msg = if new_limit > self.capacity {
				format!("newLimit > capacity: ({} > {})", new_limit, self.capacity)
			} else {
				format!("newLimit < 0: ({} < 0)", new_limit)
			};
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, msg));
		}
		self.limit = new_limit;
		if self.position > new_limit {
			self.position = new_limit;
		}
		if self.mark > new_limit {
			self.mark = -1;
		}
		self
	}

	pub fn remaining(&self) -> i32 {
		let rem = self.limit - self.position;
		if rem > 0 { rem } else { 0 }
	}

	pub fn has_remaining(&self) -> bool {
		self.position < self.limit
	}

	/// Heap buffers here are never read-only; mapped (READ_ONLY) buffers are.
	pub fn is_read_only(&self) -> bool {
		self.mapped
	}

	pub fn is_direct(&self) -> bool {
		self.mapped
	}

	pub fn has_array(&self) -> bool {
		!self.mapped
	}

	/// `array()`: the whole backing array (not just this buffer's window; see `array_offset`).
	/// UnsupportedOperationException for a mapped buffer (JDK checks "no array" first).
	pub fn array(&self) -> &[i8] {
		if self.mapped {
			throw(JavaThrowable::without_message(&UNSUPPORTED_OPERATION_EXCEPTION));
		}
		&self.hb
	}

	/// `arrayOffset()`: UnsupportedOperationException for a mapped buffer.
	pub fn array_offset(&self) -> i32 {
		if self.mapped {
			throw(JavaThrowable::without_message(&UNSUPPORTED_OPERATION_EXCEPTION));
		}
		self.offset
	}

	/// Not Java (PORTING.md §33 E1): this buffer's elements `0 .. capacity` as a slice, for heap and
	/// mapped buffers alike. For a heap buffer from `wrap(byte[])` (offset 0, capacity = array
	/// length) this is exactly `array()`.
	pub fn window(&self) -> &[i8] {
		let start = self.offset as usize;
		&self.hb[start..start + self.capacity as usize]
	}

	/// `slice()`: shares storage; starts at this position, capacity = limit = remaining, position 0,
	/// no mark, BIG_ENDIAN (Java resets the order).
	pub fn slice(&self) -> ByteBuffer {
		let pos = self.position;
		let lim = self.limit;
		let rem = if pos <= lim { lim - pos } else { 0 };
		ByteBuffer::new_raw(self.hb.clone(), self.offset + pos, -1, 0, rem, rem, self.mapped)
	}

	/// `duplicate()`: shares storage; same position, limit, capacity and mark; BIG_ENDIAN.
	pub fn duplicate(&self) -> ByteBuffer {
		ByteBuffer::new_raw(
			self.hb.clone(),
			self.offset,
			self.mark,
			self.position,
			self.limit,
			self.capacity,
			self.mapped,
		)
	}

	fn next_get_index(&mut self, nb: i32) -> i32 {
		let p = self.position;
		if self.limit - p < nb {
			underflow();
		}
		self.position = p + nb;
		p
	}

	fn check_index(&self, i: i32, nb: i32) -> i32 {
		if i < 0 || nb > self.limit - i {
			ioobe();
		}
		i
	}

	fn read_n<const N: usize>(&self, i: i32) -> [u8; N] {
		let start = (self.offset + i) as usize;
		let mut out = [0u8; N];
		for (k, b) in out.iter_mut().enumerate() {
			*b = self.hb[start + k] as u8;
		}
		out
	}

	/// Relative `get()`: BufferUnderflowException at the limit.
	pub fn get(&mut self) -> i8 {
		let i = self.next_get_index(1);
		self.hb[(self.offset + i) as usize]
	}

	/// Relative bulk `get(byte[])`: BufferUnderflowException if `remaining() < dst.length` (nothing
	/// is transferred then).
	pub fn get_byte_arr(&mut self, dst: &mut [i8]) -> &mut ByteBuffer {
		let len = dst.len() as i32;
		self.get_byte_arr_int_int(dst, 0, len)
	}

	/// Relative bulk `get(byte[], int offset, int length)`: IndexOutOfBoundsException (JDK 17
	/// `Objects.checkFromIndexSize` message) for a bad range, then BufferUnderflowException if
	/// `length > remaining()`.
	pub fn get_byte_arr_int_int(&mut self, dst: &mut [i8], offset: i32, length: i32) -> &mut ByteBuffer {
		check_from_index_size(offset, length, dst.len() as i32);
		let pos = self.position;
		if length > self.limit - pos {
			underflow();
		}
		let src = (self.offset + pos) as usize;
		dst[offset as usize..(offset + length) as usize].copy_from_slice(&self.hb[src..src + length as usize]);
		self.position = pos + length;
		self
	}

	pub fn get_short(&mut self) -> i16 {
		let i = self.next_get_index(2);
		self.decode_short(i)
	}

	/// Absolute `getShort(int index)`: IndexOutOfBoundsException if `index < 0 || index > limit - 2`.
	pub fn get_short_int(&self, index: i32) -> i16 {
		let i = self.check_index(index, 2);
		self.decode_short(i)
	}

	pub fn get_int(&mut self) -> i32 {
		let i = self.next_get_index(4);
		self.decode_int(i)
	}

	/// Absolute `getInt(int index)`: IndexOutOfBoundsException if `index < 0 || index > limit - 4`.
	pub fn get_int_int(&self, index: i32) -> i32 {
		let i = self.check_index(index, 4);
		self.decode_int(i)
	}

	pub fn get_long(&mut self) -> i64 {
		let i = self.next_get_index(8);
		self.decode_long(i)
	}

	/// Absolute `getLong(int index)`: IndexOutOfBoundsException if `index < 0 || index > limit - 8`.
	pub fn get_long_int(&self, index: i32) -> i64 {
		let i = self.check_index(index, 8);
		self.decode_long(i)
	}

	fn decode_short(&self, i: i32) -> i16 {
		let b = self.read_n::<2>(i);
		if self.big_endian { i16::from_be_bytes(b) } else { i16::from_le_bytes(b) }
	}

	fn decode_int(&self, i: i32) -> i32 {
		let b = self.read_n::<4>(i);
		if self.big_endian { i32::from_be_bytes(b) } else { i32::from_le_bytes(b) }
	}

	fn decode_long(&self, i: i32) -> i64 {
		let b = self.read_n::<8>(i);
		if self.big_endian { i64::from_be_bytes(b) } else { i64::from_le_bytes(b) }
	}

	/// `Buffer.toString()`: `<class name>[pos=P lim=L cap=C]`, class `java.nio.HeapByteBuffer` or
	/// `java.nio.DirectByteBufferR` (read-only mapped buffer).
	pub fn to_jstring(&self) -> JStr {
		let cls = if self.mapped { "java.nio.DirectByteBufferR" } else { "java.nio.HeapByteBuffer" };
		JStr::from(format!("{}[pos={} lim={} cap={}]", cls, self.position, self.limit, self.capacity))
	}
}

/// JDK 17 `Objects.checkFromIndexSize(from, size, length)`.
fn check_from_index_size(from: i32, size: i32, length: i32) {
	if (length | from | size) < 0 || size > length - from {
		throw(JavaThrowable::new(
			&INDEX_OUT_OF_BOUNDS_EXCEPTION,
			format!("Range [{}, {} + {}) out of bounds for length {}", from, from, size, length),
		));
	}
}

/// `java.nio.channels`.
pub mod channels {
	use std::fs::File;
	#[cfg(not(unix))]
	use std::io::{Read, Seek, SeekFrom};
	use std::sync::Arc;

	#[cfg(unix)]
	use super::mapping;
	use super::{ByteBuffer, ByteStore};
	use crate::java::exceptions::{
		throw, JResult, ThrowableClass, ILLEGAL_ARGUMENT_EXCEPTION, ILLEGAL_STATE_EXCEPTION, IO_EXCEPTION,
	};
	use crate::java::JavaThrowable;

	/// `java.nio.channels.ClosedChannelException extends IOException` (checked).
	pub static CLOSED_CHANNEL_EXCEPTION: ThrowableClass =
		ThrowableClass { name: "java.nio.channels.ClosedChannelException", parent: Some(&IO_EXCEPTION) };
	/// `java.nio.channels.NonReadableChannelException extends IllegalStateException`.
	pub static NON_READABLE_CHANNEL_EXCEPTION: ThrowableClass = ThrowableClass {
		name: "java.nio.channels.NonReadableChannelException",
		parent: Some(&ILLEGAL_STATE_EXCEPTION),
	};
	/// `java.nio.channels.NonWritableChannelException extends IllegalStateException`.
	pub static NON_WRITABLE_CHANNEL_EXCEPTION: ThrowableClass = ThrowableClass {
		name: "java.nio.channels.NonWritableChannelException",
		parent: Some(&ILLEGAL_STATE_EXCEPTION),
	};

	/// `FileChannel.MapMode`. Only `READ_ONLY` is emulated (the backing storage is immutable).
	#[allow(non_camel_case_types)]
	#[derive(Debug, Clone, Copy, PartialEq, Eq)]
	pub enum MapMode {
		READ_ONLY,
		READ_WRITE,
		PRIVATE,
	}

	fn io_err(e: std::io::Error) -> JavaThrowable {
		JavaThrowable::new(&IO_EXCEPTION, e.to_string())
	}

	/// `java.nio.channels.FileChannel` over a `std::fs::File`.
	#[derive(Debug)]
	pub struct FileChannel {
		file: Option<File>,
		readable: bool,
		writable: bool,
	}

	impl FileChannel {
		/// Builds the channel for an open file (`RandomAccessFile.getChannel()`,
		/// `FileInputStream.getChannel()`): `readable` / `writable` per the open mode.
		pub fn from_std_file(file: File, readable: bool, writable: bool) -> FileChannel {
			FileChannel { file: Some(file), readable, writable }
		}

		fn ensure_open(&self) -> JResult<&File> {
			match self.file.as_ref() {
				Some(f) => Ok(f),
				None => Err(JavaThrowable::without_message(&CLOSED_CHANNEL_EXCEPTION)),
			}
		}

		pub fn is_open(&self) -> bool {
			self.file.is_some()
		}

		/// `size()`: ClosedChannelException once closed.
		pub fn size(&self) -> JResult<i64> {
			let f = self.ensure_open()?;
			Ok(f.metadata().map_err(io_err)?.len() as i64)
		}

		/// `map(mode, position, size)`: reads the region into a read-only, direct-like `ByteBuffer`
		/// (position 0, limit = capacity = size, BIG_ENDIAN). Checks in JDK 17 order:
		/// ClosedChannelException; IllegalArgumentException for negative position / size, overflow,
		/// or size > Integer.MAX_VALUE; NonWritableChannelException / NonReadableChannelException;
		/// IOException when a non-writable channel's file is shorter than `position + size`.
		pub fn map(&self, mode: MapMode, position: i64, size: i64) -> JResult<ByteBuffer> {
			let f = self.ensure_open()?;
			if position < 0 {
				throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "Negative position"));
			}
			if size < 0 {
				throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "Negative size"));
			}
			if position.wrapping_add(size) < 0 {
				throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "Position + size overflow"));
			}
			if size > i32::MAX as i64 {
				throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "Size exceeds Integer.MAX_VALUE"));
			}
			if mode != MapMode::READ_ONLY && !self.writable {
				throw(JavaThrowable::without_message(&NON_WRITABLE_CHANNEL_EXCEPTION));
			}
			if !self.readable {
				throw(JavaThrowable::without_message(&NON_READABLE_CHANNEL_EXCEPTION));
			}
			if mode != MapMode::READ_ONLY {
				crate::jthrow!(
					crate::java::exceptions::UNSUPPORTED_OPERATION_EXCEPTION,
					"FileChannel.map({:?}) is not emulated (read-only storage)",
					mode
				);
			}
			let filesize = f.metadata().map_err(io_err)?.len() as i64;
			if filesize < position + size {
				if !self.writable {
					return Err(JavaThrowable::new(
						&IO_EXCEPTION,
						"Channel not open for writing - cannot extend file to required size",
					));
				}
				f.set_len((position + size) as u64).map_err(io_err)?;
			}
			let cap = size as i32;
			// PORTING.md §32 D2: a real read-only mapping, as the JDK (`FileChannelImpl.map`): an
			// empty region is not mapped (an empty buffer, as the JDK's), the rest is `mmap`ed.
			#[cfg(unix)]
			let hb: ByteStore = if size == 0 {
				ByteStore::Heap(super::new_zeroed_byte_array(0))
			} else {
				let region = mapping::MappedRegion::map(f, position as u64, size as usize).map_err(io_err)?;
				ByteStore::Mapped(Arc::new(region))
			};
			// Other targets: the region is read once into the buffer's array (PORTING.md 31 a M3).
			#[cfg(not(unix))]
			let hb: ByteStore = {
				let mut hb: Arc<[i8]> = super::new_zeroed_byte_array(size as usize);
				if size > 0 {
					let mut r: &File = f;
					r.seek(SeekFrom::Start(position as u64)).map_err(io_err)?;
					let data: &mut [i8] = Arc::get_mut(&mut hb).expect("new array is unshared");
					r.read_exact(super::as_u8_mut(data)).map_err(io_err)?;
				}
				ByteStore::Heap(hb)
			};
			Ok(ByteBuffer::new_raw(hb, 0, -1, 0, cap, cap, true))
		}

		/// `close()`: idempotent. Buffers already mapped stay valid, as in Java.
		pub fn close(&mut self) -> JResult<()> {
			self.file = None;
			Ok(())
		}
	}
}

#[cfg(test)]
mod tests {
	use super::channels::{FileChannel, MapMode, CLOSED_CHANNEL_EXCEPTION, NON_READABLE_CHANNEL_EXCEPTION};
	use super::*;
	use crate::java::exceptions::{install_panic_hook, java_try, IO_EXCEPTION};

	fn err<T>(f: impl FnOnce() -> T) -> JavaThrowable {
		install_panic_hook();
		java_try(|| {
			f();
			Ok(())
		})
		.unwrap_err()
	}

	#[test]
	fn wrap_and_order() {
		let b = ByteBuffer::wrap(vec![1i8, 0, 0, 0, 2, 0]);
		assert_eq!(b.get_order(), ByteOrder::BIG_ENDIAN);
		assert_eq!(b.get_int_int(0), 0x0100_0000);
		let mut b = b.order(ByteOrder::LITTLE_ENDIAN);
		assert_eq!(b.get_int(), 1);
		assert_eq!(b.position(), 4);
		assert_eq!(b.remaining(), 2);
		assert_eq!(b.get_short(), 2);
		assert!(!b.has_remaining());
		let e = err(|| b.get());
		assert!(std::ptr::eq(e.class, &BUFFER_UNDERFLOW_EXCEPTION));
		assert!(e.get_message().is_none());
		assert_eq!(ByteBuffer::wrap(vec![0xFFu8, 0x7F]).get_short_int(0), -129);
	}

	#[test]
	fn underflow_does_not_move_position() {
		let mut b = ByteBuffer::wrap(vec![1i8, 2, 3]);
		let e = err(|| b.get_int());
		assert!(e.is_instance_of(&BUFFER_UNDERFLOW_EXCEPTION));
		assert_eq!(b.position(), 0);
		let mut arr = [0i8; 4];
		let e = err(|| b.get_byte_arr(&mut arr));
		assert!(e.is_instance_of(&BUFFER_UNDERFLOW_EXCEPTION));
		assert_eq!(b.position(), 0);
		let mut arr = [0i8; 5];
		b.get_byte_arr_int_int(&mut arr, 1, 3);
		assert_eq!(arr, [0, 1, 2, 3, 0]);
		assert_eq!(b.position(), 3);
	}

	#[test]
	fn bulk_get_range_check_before_underflow() {
		let mut b = ByteBuffer::allocate(0);
		let mut arr = [0i8; 4];
		let e = err(|| b.get_byte_arr_int_int(&mut arr, 2, 5));
		assert!(std::ptr::eq(e.class, &INDEX_OUT_OF_BOUNDS_EXCEPTION));
		assert_eq!(e.get_message().unwrap(), "Range [2, 2 + 5) out of bounds for length 4");
		// zero-length read at the limit is fine
		b.get_byte_arr_int_int(&mut arr, 4, 0);
	}

	#[test]
	fn absolute_get_bounds() {
		let b = ByteBuffer::wrap(vec![0i8; 8]).order(ByteOrder::LITTLE_ENDIAN);
		assert_eq!(b.get_int_int(4), 0);
		assert_eq!(b.get_long_int(0), 0);
		let e = err(|| b.get_int_int(5));
		assert!(std::ptr::eq(e.class, &INDEX_OUT_OF_BOUNDS_EXCEPTION));
		let e = err(|| b.get_int_int(-4));
		assert!(e.is_instance_of(&INDEX_OUT_OF_BOUNDS_EXCEPTION));
		let e = err(|| b.get_int_int(i32::MIN));
		assert!(e.is_instance_of(&INDEX_OUT_OF_BOUNDS_EXCEPTION));
	}

	#[test]
	fn position_and_limit_checks() {
		let mut b = ByteBuffer::allocate(10);
		let e = err(|| {
			b.clone().position_int(11);
		});
		assert_eq!(e.to_string(), "java.lang.IllegalArgumentException: newPosition > limit: (11 > 10)");
		let e = err(|| {
			b.clone().position_int(-1);
		});
		assert_eq!(e.get_message().unwrap(), "newPosition < 0: (-1 < 0)");
		let e = err(|| {
			b.clone().limit_int(11);
		});
		assert_eq!(e.get_message().unwrap(), "newLimit > capacity: (11 > 10)");
		b.position_int(8);
		b.limit_int(5);
		assert_eq!(b.position(), 5);
		assert_eq!(b.remaining(), 0);
		let e = err(|| ByteBuffer::allocate(-1));
		assert_eq!(e.get_message().unwrap(), "capacity < 0: (-1 < 0)");
	}

	#[test]
	fn slice_and_duplicate_share_storage() {
		let mut b = ByteBuffer::wrap(vec![0i8, 1, 2, 3, 4, 5]).order(ByteOrder::LITTLE_ENDIAN);
		b.position_int(2);
		let mut s = b.slice();
		assert_eq!(s.get_order(), ByteOrder::BIG_ENDIAN);
		assert_eq!((s.position(), s.limit(), s.capacity()), (0, 4, 4));
		assert_eq!(s.array_offset(), 2);
		assert_eq!(s.array().len(), 6);
		s.limit_int(2);
		assert_eq!(s.get(), 2);
		assert_eq!(s.get(), 3);
		assert!(err(|| s.get()).is_instance_of(&BUFFER_UNDERFLOW_EXCEPTION));
		let e = err(|| {
			s.position_int(3);
		});
		assert!(e.is_instance_of(&ILLEGAL_ARGUMENT_EXCEPTION));
		let mut d = b.duplicate();
		assert_eq!(d.get_order(), ByteOrder::BIG_ENDIAN);
		assert_eq!(d.position(), 2);
		d.position_int(0);
		assert_eq!(b.position(), 2);
		assert_eq!(d.get(), 0);
		assert_eq!(b.to_jstring(), "java.nio.HeapByteBuffer[pos=2 lim=6 cap=6]");
	}

	#[test]
	fn wrap_range() {
		let b = ByteBuffer::wrap_byte_arr_int_int(vec![1i8, 2, 3, 4], 1, 2);
		assert_eq!((b.position(), b.limit(), b.capacity()), (1, 3, 4));
		let e = err(|| ByteBuffer::wrap_byte_arr_int_int(vec![1i8], 1, 1));
		assert!(e.is_instance_of(&INDEX_OUT_OF_BOUNDS_EXCEPTION));
	}

	#[test]
	fn file_channel_map() {
		let dir = std::env::temp_dir().join(format!("jadx-java-nio-test-{}", std::process::id()));
		std::fs::create_dir_all(&dir).unwrap();
		let path = dir.join("data.bin");
		std::fs::write(&path, [1u8, 0, 0, 0, 9]).unwrap();

		let mut fc = FileChannel::from_std_file(std::fs::File::open(&path).unwrap(), true, false);
		assert_eq!(fc.size().unwrap(), 5);
		let size = fc.size().unwrap();
		let mut buf = fc.map(MapMode::READ_ONLY, 0, size).unwrap().order(ByteOrder::LITTLE_ENDIAN);
		assert_eq!(buf.get_int(), 1);
		assert_eq!(buf.get(), 9);
		assert!(buf.is_read_only());
		assert!(err(|| buf.array()).is_instance_of(&UNSUPPORTED_OPERATION_EXCEPTION));
		assert_eq!(buf.to_jstring(), "java.nio.DirectByteBufferR[pos=5 lim=5 cap=5]");

		let e = fc.map(MapMode::READ_ONLY, 2, 10).unwrap_err();
		assert!(std::ptr::eq(e.class, &IO_EXCEPTION));
		assert!(err(|| fc.map(MapMode::READ_ONLY, -1, 1)).is_instance_of(&ILLEGAL_ARGUMENT_EXCEPTION));
		assert!(err(|| fc.map(MapMode::READ_ONLY, 0, i32::MAX as i64 + 1))
			.is_instance_of(&ILLEGAL_ARGUMENT_EXCEPTION));
		assert_eq!(fc.map(MapMode::READ_ONLY, 5, 0).unwrap().capacity(), 0);

		fc.close().unwrap();
		fc.close().unwrap();
		assert!(fc.size().unwrap_err().is_instance_of(&CLOSED_CHANNEL_EXCEPTION));
		assert!(fc.map(MapMode::READ_ONLY, 0, 1).unwrap_err().is_instance_of(&IO_EXCEPTION));
		// mapped data survives close
		assert_eq!(buf.get_int_int(0), 1);

		let wo = FileChannel::from_std_file(std::fs::OpenOptions::new().write(true).open(&path).unwrap(), false, true);
		assert!(err(|| wo.map(MapMode::READ_ONLY, 0, 1)).is_instance_of(&NON_READABLE_CHANNEL_EXCEPTION));
		std::fs::remove_dir_all(&dir).unwrap();
	}
}

// java.nio.file / java.nio.file.Files live in file.rs.
pub use super::file::files;
pub use super::file::path as file;

#[cfg(test)]
mod m3_tests {
	//! PORTING.md 31 a M3: reading straight into the shared backing array gives the same bytes as
	//! the old read-into-a-`Vec`-then-copy path, for `FileChannel.map` (at an offset, high bytes
	//! included) and `RandomAccessFile.readFully` at an offset.
	use super::channels::{FileChannel, MapMode};
	use super::*;
	use crate::java::io::RandomAccessFile;

	#[test]
	fn m3_single_read_same_bytes() {
		let dir = std::env::temp_dir().join(format!("jadx-java-nio-m3-{}", std::process::id()));
		std::fs::create_dir_all(&dir).unwrap();
		let path = dir.join("data.bin");
		let data: Vec<u8> = (0..1000u32).map(|i| (i * 7 + 3) as u8).collect();
		std::fs::write(&path, &data).unwrap();

		let z = new_zeroed_byte_array(5);
		assert_eq!(&*z, &[0i8; 5]);

		let fc = FileChannel::from_std_file(std::fs::File::open(&path).unwrap(), true, false);
		let mut buf = fc.map(MapMode::READ_ONLY, 10, 990).unwrap();
		let mut got = vec![0i8; 990];
		buf.get_byte_arr(&mut got);
		let old: Vec<i8> = data[10..].iter().map(|&b| b as i8).collect();
		assert_eq!(got, old);

		let mut raf = RandomAccessFile::new(&path, "r").unwrap();
		let mut arr = vec![0x55i8; 1004];
		raf.read_fully_byte_arr_int_int(&mut arr, 2, 1000).unwrap();
		assert_eq!(&arr[..2], &[0x55, 0x55]);
		assert_eq!(&arr[1002..], &[0x55, 0x55]);
		let all: Vec<i8> = data.iter().map(|&b| b as i8).collect();
		assert_eq!(&arr[2..1002], &all[..]);
		// At the end of the file: -1, nothing written.
		assert_eq!(raf.read_byte_arr_int_int(&mut arr, 0, 4).unwrap(), -1);
		assert_eq!(arr[0], 0x55);
		// PORTING.md 31 c: `read(b, off, len)` reads straight into `b[off..off+len]`; the bytes
		// around the window are untouched, the count is returned.
		raf.seek(995).unwrap();
		let mut w = vec![0x55i8; 12];
		assert_eq!(raf.read_byte_arr_int_int(&mut w, 3, 8).unwrap(), 5);
		assert_eq!(&w[..3], &[0x55; 3]);
		assert_eq!(&w[3..8], &all[995..1000]);
		assert_eq!(&w[8..], &[0x55; 4]);
		std::fs::remove_dir_all(&dir).ok();
	}
}

#[cfg(all(test, unix))]
mod d2_tests {
	//! PORTING.md §32 D2: `FileChannel.map` is a real mapping with the same bytes and buffer state
	//! as the read it replaces, at page-aligned and unaligned positions, across page boundaries,
	//! and for an empty region; slices and duplicates share it, and it outlives the channel.
	use super::channels::{FileChannel, MapMode};
	use super::*;

	#[test]
	/// PORTING.md §33 E1: `window()` of a heap buffer is `array()`; of a sub-range view of a
	/// mapping (duplicate, limit, position, slice, as `get_stored_view` builds it) it is exactly
	/// that range, and the view reads like `ByteBuffer.wrap` of a copy of the range.
	fn e1_window_matches_array_and_copy() {
		let data: Vec<u8> = (0..20_000u32).map(|i| (i.wrapping_mul(2654435761) >> 11) as u8).collect();
		let heap = ByteBuffer::wrap(data.clone());
		assert_eq!(heap.window(), heap.array());
		let dir = std::env::temp_dir().join(format!("jadx-java-nio-e1-{}", std::process::id()));
		std::fs::create_dir_all(&dir).unwrap();
		let path = dir.join("data.bin");
		std::fs::write(&path, &data).unwrap();
		let fc = FileChannel::from_std_file(std::fs::File::open(&path).unwrap(), true, false);
		let whole = fc.map(MapMode::READ_ONLY, 0, data.len() as i64).unwrap().order(ByteOrder::LITTLE_ENDIAN);
		for (start, size) in [(0i32, 20_000i32), (30, 4000), (4096, 0), (19_990, 10)] {
			let mut d = whole.duplicate();
			d.limit_int(start + size);
			d.position_int(start);
			let view = d.slice();
			let copy = ByteBuffer::wrap(data[start as usize..(start + size) as usize].to_vec());
			assert_eq!(view.window(), copy.array());
			assert_eq!((view.position(), view.limit(), view.capacity(), view.get_order()), (0, size, size, ByteOrder::BIG_ENDIAN));
			if size >= 8 {
				let (v, c) = (view.duplicate().order(ByteOrder::LITTLE_ENDIAN), copy.duplicate().order(ByteOrder::LITTLE_ENDIAN));
				assert_eq!(v.get_int_int(size - 4), c.get_int_int(size - 4));
			}
		}
		std::fs::remove_dir_all(&dir).ok();
	}

	#[test]
	fn d2_map_same_bytes_as_read() {
		let dir = std::env::temp_dir().join(format!("jadx-java-nio-d2-{}", std::process::id()));
		std::fs::create_dir_all(&dir).unwrap();
		let path = dir.join("data.bin");
		let data: Vec<u8> = (0..20_000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
		std::fs::write(&path, &data).unwrap();
		let fc = FileChannel::from_std_file(std::fs::File::open(&path).unwrap(), true, false);
		for (pos, size) in [(0usize, 20_000usize), (1, 19_999), (4095, 2), (4096, 8000), (12_345, 7_655), (500, 0), (20_000, 0)] {
			let mut buf = fc.map(MapMode::READ_ONLY, pos as i64, size as i64).unwrap();
			assert!(matches!(buf.hb, ByteStore::Mapped(_)) == (size > 0));
			assert_eq!((buf.position(), buf.limit(), buf.capacity()), (0, size as i32, size as i32));
			assert!(buf.is_read_only() && buf.is_direct());
			let mut got = vec![0i8; size];
			buf.get_byte_arr(&mut got);
			let want: Vec<i8> = data[pos..pos + size].iter().map(|&b| b as i8).collect();
			assert_eq!(got, want, "{pos} {size}");
			if size >= 8 {
				let le = buf.duplicate().order(ByteOrder::LITTLE_ENDIAN);
				assert_eq!(le.get_int_int(4), i32::from_le_bytes(data[pos + 4..pos + 8].try_into().unwrap()));
				let mut b2 = buf.duplicate();
				b2.position_int(3);
				let s = b2.slice();
				assert_eq!(s.duplicate().get(), data[pos + 3] as i8);
			}
		}
		// the mapping outlives the channel (Java: buffers stay valid after close)
		let mut fc2 = FileChannel::from_std_file(std::fs::File::open(&path).unwrap(), true, false);
		let buf = fc2.map(MapMode::READ_ONLY, 100, 50).unwrap();
		fc2.close().unwrap();
		let mut b = buf.duplicate();
		b.position_int(7);
		assert_eq!(b.get(), data[107] as i8);
		drop(buf);
		std::fs::remove_dir_all(&dir).unwrap();
	}
}
