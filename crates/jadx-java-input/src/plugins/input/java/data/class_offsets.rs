// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/ClassOffsets.java

use crate::plugins::input::java::data::constant_type::ConstantType;
use crate::plugins::input::java::data::data_reader::DataReader;

/// Java `public class ClassOffsets`.
#[derive(Debug)]
pub struct ClassOffsets {
	const_pool_offsets: Vec<i32>,
	const_pool_end: i32,
	interfaces_end: i32,
	attributes_offset: i32,
}

impl ClassOffsets {
	/// Java `public ClassOffsets(DataReader data)`.
	pub fn new(data: &DataReader) -> ClassOffsets {
		let const_pool_offsets = read_const_pool(data);
		let const_pool_end = data.get_offset();
		let interfaces_count = data.abs_pos(const_pool_end + 6).read_u2();
		data.skip(interfaces_count * 2);
		let interfaces_end = data.get_offset();
		skip_fields(data);
		skip_methods(data);
		let attributes_offset = data.get_offset();
		ClassOffsets { const_pool_offsets, const_pool_end, interfaces_end, attributes_offset }
	}

	/// Java `public int getOffsetOfConstEntry(int num)`.
	pub fn get_offset_of_const_entry(&self, num: i32) -> i32 {
		self.const_pool_offsets[num as usize]
	}

	/// Java `public int getAccessFlagsOffset()`.
	pub fn get_access_flags_offset(&self) -> i32 {
		self.const_pool_end
	}

	/// Java `public int getClsTypeOffset()`.
	pub fn get_cls_type_offset(&self) -> i32 {
		self.const_pool_end + 2
	}

	/// Java `public int getSuperTypeOffset()`.
	pub fn get_super_type_offset(&self) -> i32 {
		self.const_pool_end + 4
	}

	/// Java `public int getInterfacesOffset()`.
	pub fn get_interfaces_offset(&self) -> i32 {
		self.const_pool_end + 6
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

/// Java `private static int[] readConstPool(DataReader data)`.
fn read_const_pool(data: &DataReader) -> Vec<i32> {
	let cp_size = data.abs_pos(8).read_u2();
	let mut cp_offsets: Vec<i32> = vec![0; (cp_size + 1) as usize];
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
		skip_attributes(data);
	}
}

/// Java `private void skipMethods(DataReader data)`.
fn skip_methods(data: &DataReader) {
	let methods_count = data.read_u2();
	for _ in 0..methods_count {
		data.skip(6);
		skip_attributes(data);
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
