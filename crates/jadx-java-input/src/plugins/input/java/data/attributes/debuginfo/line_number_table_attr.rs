// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/debuginfo/LineNumberTableAttr.java

use jadx_java::java::util::HashMap;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class LineNumberTableAttr implements IJavaAttribute`.
pub struct LineNumberTableAttr {
	line_map: HashMap<i32, i32>,
}

impl LineNumberTableAttr {
	/// Java `public LineNumberTableAttr(Map<Integer, Integer> sourceLineMap)`.
	pub fn new(source_line_map: HashMap<i32, i32>) -> LineNumberTableAttr {
		LineNumberTableAttr { line_map: source_line_map }
	}

	/// Java `public Map<Integer, Integer> getLineMap()`.
	pub fn get_line_map(&self) -> &HashMap<i32, i32> {
		&self.line_map
	}
}

/// Java `public static IJavaAttributeReader reader()`.
pub fn reader() -> Box<dyn IJavaAttributeReader> {
	Box::new(|_cls_data: &JavaClassData, reader: &DataReader| {
		let len = reader.read_u2();
		let mut map: HashMap<i32, i32> = HashMap::with_capacity(len as usize);
		for _ in 0..len {
			let offset = reader.read_u2();
			let line = reader.read_u2();
			map.insert(offset, line);
		}
		IJavaAttribute::LineNumberTableAttr(LineNumberTableAttr::new(map))
	})
}
