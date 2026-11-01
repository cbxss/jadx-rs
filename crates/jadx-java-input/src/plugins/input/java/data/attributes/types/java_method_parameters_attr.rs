// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaMethodParametersAttr.java

use jadx_input_api::api::plugins::input::data::attributes::types::method_parameters_attr::{Info, MethodParametersAttr};
use jadx_java::shared::AttrRef;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaMethodParametersAttr extends MethodParametersAttr implements
/// IJavaAttribute`: adds nothing to the superclass.
pub struct JavaMethodParametersAttr;

impl JavaMethodParametersAttr {
	/// Java `public JavaMethodParametersAttr(List<Info> list)`.
	pub fn new(list: Vec<Info>) -> AttrRef<MethodParametersAttr> {
		AttrRef::new(MethodParametersAttr::new(list))
	}
}

/// Java `public static IJavaAttributeReader reader()`.
pub fn reader() -> Box<dyn IJavaAttributeReader> {
	Box::new(|cls_data: &JavaClassData, reader: &DataReader| {
		let const_pool = cls_data.get_const_pool_reader();
		let count = reader.read_u1();
		let mut params: Vec<Info> = Vec::with_capacity(count as usize);
		for _ in 0..count {
			let name = const_pool.get_utf8(reader.read_u2());
			let access_flags = reader.read_u2();
			params.push(Info::new(access_flags, name));
		}
		IJavaAttribute::JavaMethodParametersAttr(JavaMethodParametersAttr::new(params))
	})
}
