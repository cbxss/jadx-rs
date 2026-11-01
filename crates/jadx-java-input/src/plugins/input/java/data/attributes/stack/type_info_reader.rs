// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/stack/TypeInfoReader.java

use crate::plugins::input::java::data::attributes::stack::stack_value_type::StackValueType;
use crate::plugins::input::java::data::data_reader::DataReader;

const ITEM_TOP: i32 = 0;
const ITEM_INT: i32 = 1;
const ITEM_FLOAT: i32 = 2;

const ITEM_DOUBLE: i32 = 3;
const ITEM_LONG: i32 = 4;

const ITEM_NULL: i32 = 5;
const ITEM_UNINITIALIZED_THIS: i32 = 6;

const ITEM_OBJECT: i32 = 7;
const ITEM_UNINITIALIZED: i32 = 8;

/// Java `static StackValueType[] readTypeInfoList(DataReader reader, int count)`.
pub fn read_type_info_list(reader: &DataReader, count: i32) -> Vec<StackValueType> {
	let mut types: Vec<StackValueType> = Vec::with_capacity(count.max(0) as usize);
	for _ in 0..count {
		let tag = reader.read_u1();
		let type_ = match tag {
			ITEM_DOUBLE | ITEM_LONG => StackValueType::WIDE,
			ITEM_OBJECT | ITEM_UNINITIALIZED => {
				reader.read_u2(); // ignore
				StackValueType::NARROW
			}
			_ => StackValueType::NARROW,
		};
		types.push(type_);
	}
	types
}

/// Java `static void skipTypeInfoList(DataReader reader, int count)`.
pub fn skip_type_info_list(reader: &DataReader, count: i32) {
	for _ in 0..count {
		let tag = reader.read_u1();
		if tag == ITEM_OBJECT || tag == ITEM_UNINITIALIZED {
			reader.read_u2();
		}
	}
}
