// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/ConstValueAttr.java

use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedValue;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class ConstValueAttr implements IJavaAttribute`.
pub struct ConstValueAttr {
	value: EncodedValue,
}

impl ConstValueAttr {
	/// Java `public ConstValueAttr(EncodedValue value)`.
	pub fn new(value: EncodedValue) -> ConstValueAttr {
		ConstValueAttr { value }
	}

	/// Java `public EncodedValue getValue()`.
	pub fn get_value(&self) -> &EncodedValue {
		&self.value
	}
}

/// Java `public static IJavaAttributeReader reader()`.
pub fn reader() -> Box<dyn IJavaAttributeReader> {
	Box::new(|cls_data: &JavaClassData, reader: &DataReader| {
		IJavaAttribute::ConstValueAttr(ConstValueAttr::new(
			cls_data.get_const_pool_reader().read_as_encoded_value(reader.read_u2()),
		))
	})
}
