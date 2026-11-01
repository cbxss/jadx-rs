// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/stack/TypeInfoReader.java

use super::stack_value_type::StackValueType;
use crate::plugins::input::java::data::data_reader::DataReader;

/// Java `public class TypeInfoReader` (static helpers only, no instance state).
pub struct TypeInfoReader;

#[allow(dead_code)]
const ITEM_TOP: i32 = 0;
#[allow(dead_code)]
const ITEM_INT: i32 = 1;
#[allow(dead_code)]
const ITEM_FLOAT: i32 = 2;

const ITEM_DOUBLE: i32 = 3;
const ITEM_LONG: i32 = 4;

#[allow(dead_code)]
const ITEM_NULL: i32 = 5;
#[allow(dead_code)]
const ITEM_UNINITIALIZED_THIS: i32 = 6;

const ITEM_OBJECT: i32 = 7;
const ITEM_UNINITIALIZED: i32 = 8;

impl TypeInfoReader {
	/// Java `static StackValueType[] readTypeInfoList(DataReader reader, int count)` (package-private).
	// JAVA: `new StackValueType[count]` with a negative count throws NegativeArraySizeException;
	// `count` comes from `readU2()` (always >= 0), so the `usize` conversion cannot go negative.
	pub(crate) fn read_type_info_list(reader: &mut DataReader, count: i32) -> Box<[StackValueType]> {
		let mut types: Vec<StackValueType> = Vec::with_capacity(count.max(0) as usize);
		for _ in 0..count {
			let tag = reader.read_u1();
			let r#type = match tag {
				ITEM_DOUBLE | ITEM_LONG => StackValueType::WIDE,

				ITEM_OBJECT | ITEM_UNINITIALIZED => {
					reader.read_u2(); // ignore
					StackValueType::NARROW
				}

				_ => StackValueType::NARROW,
			};
			types.push(r#type);
		}
		types.into_boxed_slice()
	}

	/// Java `static void skipTypeInfoList(DataReader reader, int count)` (package-private).
	pub(crate) fn skip_type_info_list(reader: &mut DataReader, count: i32) {
		for _ in 0..count {
			let tag = reader.read_u1();
			if tag == ITEM_OBJECT || tag == ITEM_UNINITIALIZED {
				reader.read_u2();
			}
		}
	}
}
