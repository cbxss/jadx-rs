// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/CodeAttr.java

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class CodeAttr implements IJavaAttribute`.
pub struct CodeAttr {
	offset: i32,
}

impl CodeAttr {
	/// Java `public CodeAttr(int offset)`.
	pub fn new(offset: i32) -> CodeAttr {
		CodeAttr { offset }
	}

	/// Java `public int getOffset()`.
	pub fn get_offset(&self) -> i32 {
		self.offset
	}
}

/// Java `public static IJavaAttributeReader reader()`.
pub fn reader() -> Box<dyn IJavaAttributeReader> {
	Box::new(|_cls_data: &JavaClassData, reader: &DataReader| {
		IJavaAttribute::CodeAttr(CodeAttr::new(reader.get_offset()))
	})
}
