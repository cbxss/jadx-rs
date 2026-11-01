// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/DataReader.java

use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;

use jadx_java::java::{JList, JStr};

use crate::plugins::input::java::data::const_pool_reader::ConstPoolReader;

/// Java `public class DataReader`.
///
/// Java shares one `DataReader` object between holders (`JavaClassData.data` is also
/// `JavaCodeReader.reader` and `CodeDecodeState.reader`), and every holder moves its position.
/// So a Rust `DataReader` value is a handle: Rust `Clone` = copying the Java reference (same
/// offset cell), while Java `copy()` creates a new reader with its own offset. The offset lives in
/// an atomic cell so readers work through `&self` (re-entrant reads through aliases, like Java).
#[derive(Clone, Debug)]
pub struct DataReader {
	data: Arc<[i8]>,
	offset: Arc<AtomicI32>,
}

impl DataReader {
	/// Java `public DataReader(byte[] data)`.
	pub fn new(data: Arc<[i8]>) -> DataReader {
		DataReader::new_byte_arr_int(data, 0)
	}

	/// Java `public DataReader(byte[] data, int offset)`.
	pub fn new_byte_arr_int(data: Arc<[i8]>, offset: i32) -> DataReader {
		DataReader { data, offset: Arc::new(AtomicI32::new(offset)) }
	}

	/// Java `public DataReader copy()`.
	pub fn copy(&self) -> DataReader {
		DataReader::new_byte_arr_int(self.data.clone(), self.get_offset())
	}

	/// Java `public DataReader absPos(int offset)`: returns `this`.
	pub fn abs_pos(&self, offset: i32) -> &DataReader {
		self.set_offset(offset);
		self
	}

	fn set_offset(&self, offset: i32) {
		self.offset.store(offset, Ordering::Relaxed);
	}

	/// Java `public int getOffset()`.
	pub fn get_offset(&self) -> i32 {
		self.offset.load(Ordering::Relaxed)
	}

	/// Java `public void skip(int size)`.
	pub fn skip(&self, size: i32) {
		self.set_offset(self.get_offset().wrapping_add(size));
	}

	fn byte_at(&self, pos: i32) -> i8 {
		self.data[pos as usize]
	}

	/// Java `public int readS1()`.
	pub fn read_s1(&self) -> i32 {
		let pos = self.get_offset();
		let b1 = self.byte_at(pos);
		self.set_offset(pos + 1);
		b1 as i32
	}

	/// Java `public int readU1()`.
	pub fn read_u1(&self) -> i32 {
		let pos = self.get_offset();
		let b1 = self.byte_at(pos);
		self.set_offset(pos + 1);
		b1 as i32 & 0xFF
	}

	/// Java `public int readS2()`.
	pub fn read_s2(&self) -> i32 {
		let pos = self.get_offset();
		let b1 = self.byte_at(pos) as i32;
		let b2 = self.byte_at(pos + 1) as i32;
		self.set_offset(pos + 2);
		b1 << 8 | (b2 & 0xFF)
	}

	/// Java `public int readU2()`.
	pub fn read_u2(&self) -> i32 {
		let pos = self.get_offset();
		let b1 = self.byte_at(pos) as i32;
		let b2 = self.byte_at(pos + 1) as i32;
		self.set_offset(pos + 2);
		(b1 & 0xFF) << 8 | (b2 & 0xFF)
	}

	/// Java `public int readS4()`.
	pub fn read_s4(&self) -> i32 {
		let pos = self.get_offset();
		let b1 = self.byte_at(pos) as i32;
		let b2 = self.byte_at(pos + 1) as i32;
		let b3 = self.byte_at(pos + 2) as i32;
		let b4 = self.byte_at(pos + 3) as i32;
		self.set_offset(pos + 4);
		b1 << 24 | (b2 & 0xFF) << 16 | (b3 & 0xFF) << 8 | (b4 & 0xFF)
	}

	/// Java `public int readU4()`.
	pub fn read_u4(&self) -> i32 {
		let pos = self.get_offset();
		let b1 = self.byte_at(pos) as i32;
		let b2 = self.byte_at(pos + 1) as i32;
		let b3 = self.byte_at(pos + 2) as i32;
		let b4 = self.byte_at(pos + 3) as i32;
		self.set_offset(pos + 4);
		(b1 & 0xFF) << 24 | (b2 & 0xFF) << 16 | (b3 & 0xFF) << 8 | (b4 & 0xFF)
	}

	/// Java `public long readS8()`.
	pub fn read_s8(&self) -> i64 {
		let high = self.read_s4() as i64;
		let low = self.read_u4() as i64 & 0xFFFF_FFFF;
		high << 32 | low
	}

	/// Java `public long readU8()`.
	pub fn read_u8(&self) -> i64 {
		let high = self.read_u4() as i64 & 0xFFFF_FFFF;
		let low = self.read_u4() as i64 & 0xFFFF_FFFF;
		high << 32 | low
	}

	/// Java `public byte[] readBytes(int len)`.
	pub fn read_bytes(&self, len: i32) -> Vec<i8> {
		let pos = self.get_offset();
		self.set_offset(pos + len);
		// JAVA: Arrays.copyOfRange(data, pos, pos + len)
		self.data[pos as usize..(pos + len) as usize].to_vec()
	}

	/// Java `public List<String> readClassesList(ConstPoolReader constPool)`.
	pub fn read_classes_list(&self, const_pool: &ConstPoolReader) -> JList<JStr> {
		let len = self.read_u2();
		if len == 0 {
			return JList::empty_list();
		}
		let mut list: JList<JStr> = JList::with_capacity(len as usize);
		for _ in 0..len {
			list.add(const_pool.get_class(self.read_u2()));
		}
		list
	}

	/// Java `public byte[] getBytes()`.
	pub fn get_bytes(&self) -> &Arc<[i8]> {
		&self.data
	}
}
