// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/JavaFieldData.java

use jadx_core::api::plugins::utils::utils;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::i_field_data::IFieldData;
use jadx_input_api::api::plugins::input::data::i_field_ref::IFieldRef;
use jadx_java::java::{JList, JStr, JStrBuilder};
use jadx_java::shared::AttrRef;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::java_attr_storage::JavaAttrStorage;
use crate::plugins::input::java::data::attributes::java_attr_type::JavaAttrType;
use crate::plugins::input::java::data::attributes::types::java_annotations_attr;

/// Java `public class JavaFieldData implements IFieldData`.
///
/// Every field is null until its setter runs (`Option`); `attributes` stays null for field refs
/// read from the constant pool (`ConstPoolReader.getFieldRef`).
pub struct JavaFieldData {
	name: Option<JStr>,
	parent_class_type: Option<JStr>,
	type_: Option<JStr>,
	access_flags: i32,
	attributes: Option<JavaAttrStorage>,
}

impl JavaFieldData {
	/// Java implicit `public JavaFieldData()`.
	pub fn new() -> JavaFieldData {
		JavaFieldData { name: None, parent_class_type: None, type_: None, access_flags: 0, attributes: None }
	}

	/// Java `public void setParentClassType(String parentClassType)`.
	pub fn set_parent_class_type(&mut self, parent_class_type: Option<JStr>) {
		self.parent_class_type = parent_class_type;
	}

	/// Java `public void setType(String type)`.
	pub fn set_type(&mut self, type_: Option<JStr>) {
		self.type_ = type_;
	}

	/// Java `public void setName(String name)`.
	pub fn set_name(&mut self, name: Option<JStr>) {
		self.name = name;
	}

	/// Java `public void setAccessFlags(int accessFlags)`.
	pub fn set_access_flags(&mut self, access_flags: i32) {
		self.access_flags = access_flags;
	}

	/// Java `public void setAttributes(JavaAttrStorage attributes)`.
	pub fn set_attributes(&mut self, attributes: JavaAttrStorage) {
		self.attributes = Some(attributes);
	}

	/// Java `public String toString()`: `parentClassType + "->" + name + ":" + type`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_nullable(self.parent_class_type.as_ref());
		sb.append_str("->");
		sb.append_nullable(self.name.as_ref());
		sb.append_str(":");
		sb.append_nullable(self.type_.as_ref());
		sb.build()
	}
}

jadx_java::java_object!(JavaFieldData, "jadx.plugins.input.java.data.JavaFieldData");

impl IFieldRef for JavaFieldData {
	fn get_parent_class_type(&self) -> JStr {
		self.parent_class_type.clone().expect("NPE: JavaFieldData.parentClassType")
	}

	fn get_name(&self) -> JStr {
		self.name.clone().expect("NPE: JavaFieldData.name")
	}

	fn get_type(&self) -> JStr {
		self.type_.clone().expect("NPE: JavaFieldData.type")
	}

	fn to_jstring(&self) -> JStr {
		JavaFieldData::to_jstring(self)
	}
}

impl IFieldData for JavaFieldData {
	fn get_access_flags(&self) -> i32 {
		self.access_flags
	}

	/// Java `public List<IJadxAttribute> getAttributes()`.
	fn get_attributes(&self) -> JList<AttrRef<dyn IJadxAttribute>> {
		let attributes = self.attributes.as_ref().expect("NPE: JavaFieldData.attributes");
		let size = attributes.size();
		if size == 0 {
			return JList::empty_list();
		}
		let mut list: JList<AttrRef<dyn IJadxAttribute>> = JList::with_capacity(size as usize);
		utils::add_to_list_collection_t(&mut list, java_annotations_attr::merge(attributes).map(|a| a.upcast(|a| a as _)));
		// JAVA: Utils.addToList(list, attributes.get(JavaAttrType.CONST_VALUE), ConstValueAttr::getValue)
		let const_value = match attributes.get(JavaAttrType::CONST_VALUE) {
			None => None,
			Some(IJavaAttribute::ConstValueAttr(a)) => Some(a),
			Some(_) => panic!("ClassCastException: CONST_VALUE is not ConstValueAttr"),
		};
		utils::add_to_list_collection_i_function(&mut list, const_value, |a| {
			Some(AttrRef::new(a.get_value().clone()).upcast(|a| a as _))
		});
		let signature = match attributes.get(JavaAttrType::SIGNATURE) {
			None => None,
			Some(IJavaAttribute::JavaSignatureAttr(a)) => Some(a.clone().upcast(|a| a as _)),
			Some(_) => panic!("ClassCastException: SIGNATURE is not JavaSignatureAttr"),
		};
		utils::add_to_list_collection_t(&mut list, signature);
		list
	}
}
