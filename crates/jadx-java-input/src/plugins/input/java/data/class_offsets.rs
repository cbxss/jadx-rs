// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/ClassOffsets.java

use jadx_java::java::lang::aget;

use crate::plugins::input::java::data::constant_type::ConstantType;
use crate::plugins::input::java::data::data_reader::DataReader;

/// Java `public class ClassOffsets`.
///
/// TYPES.tsv: scope `value`, equality `identity` (no `equals`/`hashCode` override).
/// Fields per OWNERSHIP.tsv:1511-1514.
pub struct ClassOffsets {
	const_pool_offsets: Box<[i32]>,
	const_pool_end: i32,
	interfaces_end: i32,
	attributes_offset: i32,
}

impl ClassOffsets {
	/// Java `public ClassOffsets(DataReader data)`.
	pub fn new(data: &DataReader) -> ClassOffsets {
		let const_pool_offsets = Self::read_const_pool(data);
		let const_pool_end = data.get_offset();
		// JAVA: `data.absPos(constPoolEnd + 6).readU2()` (absPos returns `this` for chaining).
		let interfaces_count = data.abs_pos(const_pool_end.wrapping_add(6)).read_u2();
		data.skip(interfaces_count.wrapping_mul(2));
		let interfaces_end = data.get_offset();
		// JAVA: skipFields/skipMethods are instance methods that touch no fields; they are called
		// from the constructor before `this` is fully built, so they are associated fns here.
		Self::skip_fields(data);
		Self::skip_methods(data);
		let attributes_offset = data.get_offset();
		ClassOffsets {
			const_pool_offsets,
			const_pool_end,
			interfaces_end,
			attributes_offset,
		}
	}

	/// Java `private static int[] readConstPool(DataReader data)`.
	fn read_const_pool(data: &DataReader) -> Box<[i32]> {
		let cp_size = data.abs_pos(8).read_u2();
		// JAVA: `new int[cpSize + 1]`; cpSize comes from readU2 (0..=0xFFFF), so it is non-negative.
		let mut cp_offsets: Box<[i32]> = vec![0i32; (cp_size + 1) as usize].into_boxed_slice();
		// JAVA: `for (int i = 1; i < cpSize; i++)` with an extra `i++` in the body -> while loop.
		let mut i: i32 = 1;
		while i < cp_size {
			let tag = data.read_u1();
			cp_offsets[i as usize] = data.get_offset();
			let const_type = ConstantType::get_type_by_tag(tag);
			match const_type {
				ConstantType::UTF8 => {
					let len = data.read_u2();
					data.skip(len);
				}
				ConstantType::LONG | ConstantType::DOUBLE => {
					data.skip(8);
					// JAVA: long/double take two constant pool slots.
					i += 1;
				}
				_ => {
					data.skip(const_type.get_data_size());
				}
			}
			i += 1;
		}
		cp_offsets
	}

	/// Java `private void skipFields(DataReader data)`.
	fn skip_fields(data: &DataReader) {
		let fields_count = data.read_u2();
		for _ in 0..fields_count {
			data.skip(6);
			Self::skip_attributes(data);
		}
	}

	/// Java `private void skipMethods(DataReader data)`.
	fn skip_methods(data: &DataReader) {
		let methods_count = data.read_u2();
		for _ in 0..methods_count {
			data.skip(6);
			Self::skip_attributes(data);
		}
	}

	/// Java `private void skipAttributes(DataReader data)`.
	fn skip_attributes(data: &DataReader) {
		let attr_count = data.read_u2();
		for _ in 0..attr_count {
			data.skip(2);
			let len = data.read_u4();
			data.skip(len);
		}
	}

	/// Java `public int getOffsetOfConstEntry(int num)`.
	pub fn get_offset_of_const_entry(&self, num: i32) -> i32 {
		// JAVA: `constPoolOffsets[num]` (ClassOffsets.java:73), an `int[]`: out of range (either
		// direction) throws ArrayIndexOutOfBoundsException.
		*aget(&self.const_pool_offsets[..], num)
	}

	/// Java `public int getAccessFlagsOffset()`.
	pub fn get_access_flags_offset(&self) -> i32 {
		self.const_pool_end
	}

	/// Java `public int getClsTypeOffset()`.
	pub fn get_cls_type_offset(&self) -> i32 {
		self.const_pool_end.wrapping_add(2)
	}

	/// Java `public int getSuperTypeOffset()`.
	pub fn get_super_type_offset(&self) -> i32 {
		self.const_pool_end.wrapping_add(4)
	}

	/// Java `public int getInterfacesOffset()`.
	pub fn get_interfaces_offset(&self) -> i32 {
		self.const_pool_end.wrapping_add(6)
	}

	/// Java `public int getFieldsOffset()`.
	pub fn get_fields_offset(&self) -> i32 {
		self.interfaces_end
	}

	/// Java `public int getAttributesOffset()`.
	pub fn get_attributes_offset(&self) -> i32 {
		self.attributes_offset
	}
}
