// Hand-written shared code for jadx-kotlin-metadata: JvmNameResolver: StringTableTypes + d2 strings -> names/qualified names
//
// `JvmNameResolver` / `JvmNameResolverBase` (Kotlin v2.3.10). `Record.string` is decoded like
// `ByteString.toStringUtf8()` (`new String(bytes, UTF_8)`, malformed input replaced). Records are
// kept with their `range` instead of being expanded one per index (`toExpandedRecordsList`); the
// lookup is the same.

use std::collections::HashSet;

use jadx_java::java::exceptions::{JavaThrowable, ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION, INDEX_OUT_OF_BOUNDS_EXCEPTION};
use jadx_java::java::{JResult, JStr};

use super::proto::string_table_types::{self as stt, record};
use super::protobuf::Msg;

/// `JvmNameResolverBase.PREDEFINED_STRINGS`.
pub const PREDEFINED_STRINGS: [&str; 44] = [
	"kotlin/Any",
	"kotlin/Nothing",
	"kotlin/Unit",
	"kotlin/Throwable",
	"kotlin/Number",
	"kotlin/Byte",
	"kotlin/Double",
	"kotlin/Float",
	"kotlin/Int",
	"kotlin/Long",
	"kotlin/Short",
	"kotlin/Boolean",
	"kotlin/Char",
	"kotlin/CharSequence",
	"kotlin/String",
	"kotlin/Comparable",
	"kotlin/Enum",
	"kotlin/Array",
	"kotlin/ByteArray",
	"kotlin/DoubleArray",
	"kotlin/FloatArray",
	"kotlin/IntArray",
	"kotlin/LongArray",
	"kotlin/ShortArray",
	"kotlin/BooleanArray",
	"kotlin/CharArray",
	"kotlin/Cloneable",
	"kotlin/Annotation",
	"kotlin/collections/Iterable",
	"kotlin/collections/MutableIterable",
	"kotlin/collections/Collection",
	"kotlin/collections/MutableCollection",
	"kotlin/collections/List",
	"kotlin/collections/MutableList",
	"kotlin/collections/Set",
	"kotlin/collections/MutableSet",
	"kotlin/collections/Map",
	"kotlin/collections/MutableMap",
	"kotlin/collections/Map.Entry",
	"kotlin/collections/MutableMap.MutableEntry",
	"kotlin/collections/Iterator",
	"kotlin/collections/MutableIterator",
	"kotlin/collections/ListIterator",
	"kotlin/collections/MutableListIterator",
];

/// One `StringTableTypes.Record` with the fields `getString` reads.
struct Record {
	range: i64,
	string: Option<JStr>,
	predefined_index: Option<i32>,
	substring_index: Vec<i32>,
	replace_char: Vec<i32>,
	operation: i32,
}

/// `JvmNameResolver(types, strings)`.
pub struct JvmNameResolver {
	strings: Vec<JStr>,
	local_name_indices: HashSet<i32>,
	records: Vec<Record>,
	/// Size of the expanded record list.
	records_size: i64,
}

/// `ByteString.toStringUtf8()`.
pub fn utf8_to_jstr(bytes: &[u8]) -> JStr {
	JStr::from(String::from_utf8_lossy(bytes).into_owned())
}

/// `String.replace(char oldChar, char newChar)`.
fn replace_char(s: &JStr, from: u16, to: u16) -> JStr {
	if from == to || !s.as_utf16().contains(&from) {
		return s.clone();
	}
	let units: Vec<u16> = s.as_utf16().iter().map(|c| if *c == from { to } else { *c }).collect();
	JStr::from_utf16(&units)
}

impl JvmNameResolver {
	pub fn new(types: &Msg, strings: Vec<JStr>) -> JvmNameResolver {
		let local_name_indices: HashSet<i32> = types.int32_list(stt::LOCAL_NAME).into_iter().collect();
		let mut records = Vec::new();
		let mut records_size = 0i64;
		for r in types.msg_list(stt::RECORD) {
			// `repeat(record.range)`: a non-positive range adds nothing
			let range = r.int32_or(record::RANGE, record::RANGE_DEFAULT).max(0) as i64;
			records_size += range;
			records.push(Record {
				range,
				string: r.bytes(record::STRING).map(utf8_to_jstr),
				predefined_index: r.int32(record::PREDEFINED_INDEX),
				substring_index: r.int32_list(record::SUBSTRING_INDEX),
				replace_char: r.int32_list(record::REPLACE_CHAR),
				operation: r.int32_or(record::OPERATION, record::OPERATION_NONE),
			});
		}
		JvmNameResolver { strings, local_name_indices, records, records_size }
	}

	/// `records[index]` of the expanded list (`ArrayList.get`).
	fn record(&self, index: i32) -> JResult<&Record> {
		if index >= 0 && (index as i64) < self.records_size {
			let mut rest = index as i64;
			for r in &self.records {
				if rest < r.range {
					return Ok(r);
				}
				rest -= r.range;
			}
		}
		Err(JavaThrowable::new(
			&INDEX_OUT_OF_BOUNDS_EXCEPTION,
			format!("Index {} out of bounds for length {}", index, self.records_size),
		))
	}

	/// `getString(index)`.
	pub fn get_string(&self, index: i32) -> JResult<JStr> {
		let record = self.record(index)?;

		let mut string = if let Some(s) = &record.string {
			s.clone()
		} else if let Some(p) = record.predefined_index.filter(|p| *p >= 0 && (*p as usize) < PREDEFINED_STRINGS.len()) {
			JStr::from(PREDEFINED_STRINGS[p as usize])
		} else {
			match usize::try_from(index).ok().and_then(|i| self.strings.get(i)) {
				Some(s) => s.clone(),
				None => {
					return Err(JavaThrowable::new(
						&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION,
						format!("Index {} out of bounds for length {}", index, self.strings.len()),
					));
				}
			}
		};

		if record.substring_index.len() >= 2 {
			let (begin, end) = (record.substring_index[0], record.substring_index[1]);
			if 0 <= begin && begin <= end && (end as i64) <= string.len_utf16() as i64 {
				string = string.substring(begin, end);
			}
		}

		if record.replace_char.len() >= 2 {
			let (from, to) = (record.replace_char[0], record.replace_char[1]);
			string = replace_char(&string, from as u16, to as u16);
		}

		match record.operation {
			record::OPERATION_INTERNAL_TO_CLASS_ID => {
				string = replace_char(&string, b'$' as u16, b'.' as u16);
			}
			record::OPERATION_DESC_TO_CLASS_ID => {
				if string.len_utf16() >= 2 {
					string = string.substring(1, string.len_utf16() as i32 - 1);
				}
				string = replace_char(&string, b'$' as u16, b'.' as u16);
			}
			_ => {}
		}

		Ok(string)
	}

	/// `getQualifiedClassName(index)`.
	pub fn get_qualified_class_name(&self, index: i32) -> JResult<JStr> {
		self.get_string(index)
	}

	/// `isLocalClassName(index)`.
	pub fn is_local_class_name(&self, index: i32) -> bool {
		self.local_name_indices.contains(&index)
	}

	/// kotlin.metadata.internal `NameResolver.getClassName(index)`: local classes get a `.` prefix.
	pub fn get_class_name(&self, index: i32) -> JResult<JStr> {
		let name = self.get_qualified_class_name(index)?;
		Ok(if self.is_local_class_name(index) { JStr::from(".").concat(&name) } else { name })
	}
}
