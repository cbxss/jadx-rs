// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaInnerClsAttr.java

use jadx_input_api::api::plugins::input::data::attributes::types::inner_classes_attr::InnerClassesAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::inner_cls_info::InnerClsInfo;
use jadx_java::java::util::HashMap;
use jadx_java::java::JStr;
use jadx_java::shared::AttrRef;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaInnerClsAttr extends InnerClassesAttr implements IJavaAttribute`:
/// adds nothing to the superclass (`IJavaAttribute::JavaInnerClsAttr` holds the object).
pub struct JavaInnerClsAttr;

impl JavaInnerClsAttr {
	/// Java `public JavaInnerClsAttr(Map<String, InnerClsInfo> map)`.
	pub fn new(map: HashMap<Option<JStr>, InnerClsInfo>) -> AttrRef<InnerClassesAttr> {
		AttrRef::new(InnerClassesAttr::new(map))
	}
}

/// Java `public static IJavaAttributeReader reader()`.
pub fn reader() -> Box<dyn IJavaAttributeReader> {
	Box::new(|cls_data: &JavaClassData, reader: &DataReader| {
		let len = reader.read_u2();
		let const_pool = cls_data.get_const_pool_reader();
		let mut cls_map: HashMap<Option<JStr>, InnerClsInfo> = HashMap::with_capacity(len as usize);
		for _ in 0..len {
			let inner_cls = const_pool.get_class(reader.read_u2());
			let outer_cls_idx = reader.read_u2();
			let outer_cls = if outer_cls_idx == 0 { None } else { Some(const_pool.get_class(outer_cls_idx)) };
			let name = const_pool.get_utf8(reader.read_u2());
			let acc_flags = reader.read_u2();
			cls_map.insert(
				Some(inner_cls.clone()),
				InnerClsInfo::new(Some(inner_cls), outer_cls, name, acc_flags),
			);
		}
		IJavaAttribute::JavaInnerClsAttr(JavaInnerClsAttr::new(cls_map))
	})
}
