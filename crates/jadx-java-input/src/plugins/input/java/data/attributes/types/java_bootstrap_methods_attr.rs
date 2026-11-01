// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaBootstrapMethodsAttr.java

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::attributes::types::data::raw_bootstrap_method::RawBootstrapMethod;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaBootstrapMethodsAttr implements IJavaAttribute`.
pub struct JavaBootstrapMethodsAttr {
	list: Vec<RawBootstrapMethod>,
}

impl JavaBootstrapMethodsAttr {
	/// Java `public JavaBootstrapMethodsAttr(List<RawBootstrapMethod> list)`.
	pub fn new(list: Vec<RawBootstrapMethod>) -> JavaBootstrapMethodsAttr {
		JavaBootstrapMethodsAttr { list }
	}

	/// Java `public List<RawBootstrapMethod> getList()`.
	pub fn get_list(&self) -> &[RawBootstrapMethod] {
		&self.list
	}
}

/// Java `public static IJavaAttributeReader reader()`.
pub fn reader() -> Box<dyn IJavaAttributeReader> {
	Box::new(|_cls_data: &JavaClassData, reader: &DataReader| {
		let len = reader.read_u2();
		let mut list: Vec<RawBootstrapMethod> = Vec::with_capacity(len as usize);
		for _ in 0..len {
			let method_handle_idx = reader.read_u2();
			let args_count = reader.read_u2();
			let mut args: Vec<i32> = vec![0; args_count as usize];
			for j in 0..args_count {
				args[j as usize] = reader.read_u2();
			}
			list.push(RawBootstrapMethod::new(method_handle_idx, args));
		}
		IJavaAttribute::JavaBootstrapMethodsAttr(JavaBootstrapMethodsAttr::new(list))
	})
}
