// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaSourceFileAttr.java

use jadx_input_api::api::plugins::input::data::attributes::types::source_file_attr::SourceFileAttr;
use jadx_java::java::JStr;
use jadx_java::shared::AttrRef;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaSourceFileAttr extends SourceFileAttr implements IJavaAttribute`:
/// adds nothing to the superclass.
pub struct JavaSourceFileAttr;

impl JavaSourceFileAttr {
	/// Java `public JavaSourceFileAttr(String fileName)`.
	pub fn new(file_name: JStr) -> AttrRef<SourceFileAttr> {
		AttrRef::new(SourceFileAttr::new(file_name))
	}
}

/// Java `public static IJavaAttributeReader reader()`.
pub fn reader() -> Box<dyn IJavaAttributeReader> {
	Box::new(|cls_data: &JavaClassData, reader: &DataReader| {
		let file_name = cls_data.get_const_pool_reader().get_utf8(reader.read_u2()).expect("NPE: source file");
		IJavaAttribute::JavaSourceFileAttr(JavaSourceFileAttr::new(file_name))
	})
}
