// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/DataReader.java

use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;

use jadx_java::java::lang::aget;
use jadx_java::java::{Arrays, JList, JStr};

use crate::plugins::input::java::data::const_pool_reader::ConstPoolReader;

/// Java `public class DataReader`.
///
/// A handle: holders share one Java reader and its position. `alias()` = Java reference copy (same
/// offset cell), `copy()` = Java `copy()` (new offset). No `Clone`, so the two cannot be confused.
/// Divergence from OWNERSHIP.tsv (`Box<[i8]>` / `i32`), to be recorded in DIVERGENCES.md.
#[derive(Debug)]
pub struct DataReader {
	data: Arc<[i8]>,
	offset: Arc<AtomicI32>,
}

impl DataReader {
	/// Java `public DataReader(byte[] data)`.
	pub fn new_byte_arr(data: impl Into<Arc<[i8]>>) -> DataReader {
		DataReader::new_byte_arr_int(data, 0)
	}

	/// Java `public DataReader(byte[] data, int offset)`.
	pub fn new_byte_arr_int(data: impl Into<Arc<[i8]>>, offset: i32) -> DataReader {
		DataReader { data: data.into(), offset: Arc::new(AtomicI32::new(offset)) }
	}

	/// Java reference copy (`DataReader r = this;`): same data, same position cell.
	pub fn alias(&self) -> DataReader {
		DataReader { data: Arc::clone(&self.data), offset: Arc::clone(&self.offset) }
	}

	/// Java `==` on readers.
	pub fn ptr_eq(&self, other: &DataReader) -> bool {
		Arc::ptr_eq(&self.offset, &other.offset)
	}

	/// Java `System.identityHashCode`-style identity of the reader object.
	pub fn identity(&self) -> usize {
		Arc::as_ptr(&self.offset) as usize
	}

	/// Java `public DataReader copy()`.
	pub fn copy(&self) -> DataReader {
		DataReader::new_byte_arr_int(Arc::clone(&self.data), self.get_offset())
	}

	/// Java `public DataReader absPos(int offset)`: returns `this` (the same handle).
	pub fn abs_pos(&self, offset: i32) -> &DataReader {
		self.set_offset(offset);
		self
	}

	/// Java `public int getOffset()`.
	pub fn get_offset(&self) -> i32 {
		self.offset.load(Ordering::Relaxed)
	}

	// JAVA: `this.offset = v` (field write)
	fn set_offset(&self, offset: i32) {
		self.offset.store(offset, Ordering::Relaxed);
	}

	/// Java `public void skip(int size)`.
	pub fn skip(&self, size: i32) {
		self.set_offset(self.get_offset().wrapping_add(size));
	}

	// JAVA: `data[pos]` / `d[pos++]` (DataReader.java:40, 47, 54-55, 63-64, 72-75, 83-86): a Java
	// `byte[]` index, so out of range (either direction) throws ArrayIndexOutOfBoundsException.
	fn byte_at(&self, pos: i32) -> i8 {
		*aget(&self.data[..], pos)
	}

	/// Java `public int readS1()`.
	pub fn read_s1(&self) -> i32 {
		let pos = self.get_offset();
		let b1 = self.byte_at(pos);
		self.set_offset(pos.wrapping_add(1));
		b1 as i32
	}

	/// Java `public int readU1()`.
	pub fn read_u1(&self) -> i32 {
		let pos = self.get_offset();
		let b1 = self.byte_at(pos);
		self.set_offset(pos.wrapping_add(1));
		(b1 as i32) & 0xFF
	}

	/// Java `public int readS2()`.
	pub fn read_s2(&self) -> i32 {
		let mut pos = self.get_offset();
		let b1 = self.byte_at(pos) as i32;
		pos = pos.wrapping_add(1);
		let b2 = self.byte_at(pos) as i32;
		pos = pos.wrapping_add(1);
		self.set_offset(pos);
		b1.wrapping_shl(8) | (b2 & 0xFF)
	}

	/// Java `public int readU2()`.
	pub fn read_u2(&self) -> i32 {
		let mut pos = self.get_offset();
		let b1 = self.byte_at(pos) as i32;
		pos = pos.wrapping_add(1);
		let b2 = self.byte_at(pos) as i32;
		pos = pos.wrapping_add(1);
		self.set_offset(pos);
		(b1 & 0xFF).wrapping_shl(8) | (b2 & 0xFF)
	}

	/// Java `public int readS4()`.
	pub fn read_s4(&self) -> i32 {
		let mut pos = self.get_offset();
		let b1 = self.byte_at(pos) as i32;
		pos = pos.wrapping_add(1);
		let b2 = self.byte_at(pos) as i32;
		pos = pos.wrapping_add(1);
		let b3 = self.byte_at(pos) as i32;
		pos = pos.wrapping_add(1);
		let b4 = self.byte_at(pos) as i32;
		pos = pos.wrapping_add(1);
		self.set_offset(pos);
		b1.wrapping_shl(24) | (b2 & 0xFF).wrapping_shl(16) | (b3 & 0xFF).wrapping_shl(8) | (b4 & 0xFF)
	}

	/// Java `public int readU4()`.
	pub fn read_u4(&self) -> i32 {
		let mut pos = self.get_offset();
		let b1 = self.byte_at(pos) as i32;
		pos = pos.wrapping_add(1);
		let b2 = self.byte_at(pos) as i32;
		pos = pos.wrapping_add(1);
		let b3 = self.byte_at(pos) as i32;
		pos = pos.wrapping_add(1);
		let b4 = self.byte_at(pos) as i32;
		pos = pos.wrapping_add(1);
		self.set_offset(pos);
		(b1 & 0xFF).wrapping_shl(24)
			| (b2 & 0xFF).wrapping_shl(16)
			| (b3 & 0xFF).wrapping_shl(8)
			| (b4 & 0xFF)
	}

	/// Java `public long readS8()`.
	pub fn read_s8(&self) -> i64 {
		let high = self.read_s4() as i64;
		let low = (self.read_u4() as i64) & 0xFFFF_FFFF;
		high.wrapping_shl(32) | low
	}

	/// Java `public long readU8()`.
	pub fn read_u8(&self) -> i64 {
		let high = (self.read_u4() as i64) & 0xFFFF_FFFF;
		let low = (self.read_u4() as i64) & 0xFFFF_FFFF;
		high.wrapping_shl(32) | low
	}

	/// How many of `count` (not negative) elements of `elem_size` bytes the rest of the data can
	/// hold: the most that can be read before the end, whatever count a damaged file has.
	pub(crate) fn capacity_for(&self, count: i32, elem_size: i32) -> usize {
		let remaining = (self.get_bytes().len() as i32).saturating_sub(self.get_offset()).max(0);
		count.min(remaining / elem_size) as usize
	}

	/// Java `public byte[] readBytes(int len)`.
	pub fn read_bytes(&self, len: i32) -> Box<[i8]> {
		let pos = self.get_offset();
		self.set_offset(pos.wrapping_add(len));
		// JAVA: Arrays.copyOfRange(data, pos, pos + len) — zero-pads past the end like the JDK
		Arrays::copy_of_range(&self.data, pos, pos.wrapping_add(len)).into_boxed_slice()
	}

	/// Java `public List<String> readClassesList(ConstPoolReader constPool)`.
	pub fn read_classes_list(&self, const_pool: &ConstPoolReader) -> JList<JStr> {
		let len = self.read_u2();
		if len == 0 {
			return JList::empty_list();
		}
		let mut list: JList<JStr> = JList::with_capacity(len as usize);
		for _i in 0..len {
			// JAVA: constPool.getClass(idx) is @Nullable (so `Option`, resolved question 14) but
			// never returns null: fixType dereferences the name (14a)
			let cls = const_pool.get_class(self.read_u2());
			list.add(cls.expect("NPE: DataReader.java:117: constPool.getClass(readU2())"));
		}
		list
	}

	/// Java `public byte[] getBytes()`: the shared backing array.
	pub fn get_bytes(&self) -> &Arc<[i8]> {
		&self.data
	}
}
