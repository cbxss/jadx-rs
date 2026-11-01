// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaExceptionsAttr.java

use jadx_input_api::api::plugins::input::data::attributes::types::exceptions_attr::ExceptionsAttr;
use jadx_java::java::JStr;
use jadx_java::shared::AttrRef;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaExceptionsAttr extends ExceptionsAttr implements IJavaAttribute`:
/// adds nothing to the superclass (`IJavaAttribute::JavaExceptionsAttr` holds the object).
pub struct JavaExceptionsAttr;

impl JavaExceptionsAttr {
	/// Java `public JavaExceptionsAttr(List<String> list)`.
	pub fn new(list: Vec<JStr>) -> AttrRef<ExceptionsAttr> {
		AttrRef::new(ExceptionsAttr::new(list))
	}
}

/// Java `public static IJavaAttributeReader reader()`.
pub fn reader() -> Box<dyn IJavaAttributeReader> {
	Box::new(|cls_data: &JavaClassData, reader: &DataReader| {
		let list = reader.read_classes_list(cls_data.get_const_pool_reader());
		IJavaAttribute::JavaExceptionsAttr(JavaExceptionsAttr::new(list.into_items()))
	})
}
