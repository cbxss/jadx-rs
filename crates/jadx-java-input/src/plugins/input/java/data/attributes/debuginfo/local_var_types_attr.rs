// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/debuginfo/LocalVarTypesAttr.java

use crate::plugins::input::java::data::attributes::debuginfo::java_local_var::JavaLocalVar;
use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class LocalVarTypesAttr implements IJavaAttribute`.
pub struct LocalVarTypesAttr {
	vars: Vec<JavaLocalVar>,
}

impl LocalVarTypesAttr {
	/// Java `public LocalVarTypesAttr(List<JavaLocalVar> vars)`.
	pub fn new(vars: Vec<JavaLocalVar>) -> LocalVarTypesAttr {
		LocalVarTypesAttr { vars }
	}

	/// Java `public List<JavaLocalVar> getVars()`.
	pub fn get_vars(&self) -> &[JavaLocalVar] {
		&self.vars
	}
}

/// Java `public static IJavaAttributeReader reader()`.
pub fn reader() -> Box<dyn IJavaAttributeReader> {
	Box::new(|cls_data: &JavaClassData, reader: &DataReader| {
		let const_pool = cls_data.get_const_pool_reader();
		let len = reader.read_u2();
		let mut vars_list: Vec<JavaLocalVar> = Vec::with_capacity(len as usize);
		for _ in 0..len {
			let start_offset = reader.read_u2();
			let end_offset = start_offset + reader.read_u2() - 1;
			let name_idx = reader.read_u2();
			let type_idx = reader.read_u2();
			let var_num = reader.read_u2();
			vars_list.push(JavaLocalVar::new(
				var_num,
				const_pool.get_utf8(name_idx),
				None,
				const_pool.get_utf8(type_idx),
				start_offset,
				end_offset,
			));
		}
		IJavaAttribute::LocalVarTypesAttr(LocalVarTypesAttr::new(vars_list))
	})
}
