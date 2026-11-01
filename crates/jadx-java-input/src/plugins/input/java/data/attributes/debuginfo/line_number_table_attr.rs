// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/debuginfo/LineNumberTableAttr.java

use jadx_java::java::util::HashMap;
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class LineNumberTableAttr implements IJavaAttribute`.
///
/// TYPES.tsv: scope `value`, equality `identity` (no `equals`/`hashCode` override, never compared).
/// Field per OWNERSHIP.tsv:1556: `lineMap` -> `java_util::HashMap<i32, i32>`, owned here (the only
/// constructor caller, `reader()`, builds a fresh map).
pub struct LineNumberTableAttr {
	line_map: HashMap<i32, i32>,
}

impl LineNumberTableAttr {
	/// Java `public LineNumberTableAttr(Map<Integer, Integer> sourceLineMap)`.
	pub fn new(source_line_map: HashMap<i32, i32>) -> LineNumberTableAttr {
		LineNumberTableAttr { line_map: source_line_map }
	}

	/// Java `public Map<Integer, Integer> getLineMap()`: returns the internal map (live view).
	pub fn get_line_map(&self) -> &HashMap<i32, i32> {
		&self.line_map
	}

	/// Java `public static IJavaAttributeReader reader()`.
	///
	/// JAVA: returns a lambda `(clsData, reader) -> { .. }`; here a closure implementing
	/// `IJavaAttributeReader` (functional interface -> blanket impl over `Fn`, as
	/// `IJavaInsnDecoder`). It captures nothing, so it is `Send + Sync + 'static` and can be bound
	/// into the static `JavaAttrType` table.
	pub fn reader() -> impl IJavaAttributeReader + Send + Sync + 'static {
		|_cls_data: &JavaClassData, reader: &mut DataReader| -> Shared<dyn IJavaAttribute> {
			let len = reader.read_u2();
			// JAVA: `new HashMap<>(len)`: `len` comes from readU2, so it is in 0..=0xFFFF and the
			// negative-capacity IllegalArgumentException cannot happen.
			let mut map: HashMap<i32, i32> = HashMap::with_capacity(len as usize);
			for _i in 0..len {
				let offset = reader.read_u2();
				let line = reader.read_u2();
				map.insert(offset, line);
			}
			Shared::new(LineNumberTableAttr::new(map)).upcast(|a| a as _)
		}
	}
}

impl IJavaAttribute for LineNumberTableAttr {}
