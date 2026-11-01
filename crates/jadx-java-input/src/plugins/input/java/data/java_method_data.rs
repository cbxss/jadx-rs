// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/JavaMethodData.java

use jadx_core::api::plugins::utils::utils;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::i_code_reader::ICodeReader;
use jadx_input_api::api::plugins::input::data::i_method_data::IMethodData;
use jadx_input_api::api::plugins::input::data::i_method_ref::IMethodRef;
use jadx_java::java::{JList, JStr};
use jadx_java::shared::{AttrRef, Shared};

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::java_attr_storage::JavaAttrStorage;
use crate::plugins::input::java::data::attributes::java_attr_type::JavaAttrType;
use crate::plugins::input::java::data::attributes::types::java_annotation_default_attr;
use crate::plugins::input::java::data::attributes::types::java_annotations_attr;
use crate::plugins::input::java::data::attributes::types::java_param_anns_attr;
use crate::plugins::input::java::data::code::java_code_reader::JavaCodeReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;
use crate::plugins::input::java::data::java_method_ref::JavaMethodRef;

/// Java `public class JavaMethodData implements IMethodData`.
///
/// `methodRef` is handed out by `getMethodRef()` and mutated by the class data between
/// `accept` calls, so it is a `Shared` handle. `attributes` is null until `setData`.
pub struct JavaMethodData {
	cls_data: JavaClassData,
	method_ref: Shared<JavaMethodRef>,
	access_flags: i32,
	attributes: Option<JavaAttrStorage>,
}

impl JavaMethodData {
	/// Java `public JavaMethodData(JavaClassData clsData, JavaMethodRef methodRef)`.
	pub fn new(cls_data: JavaClassData, method_ref: Shared<JavaMethodRef>) -> JavaMethodData {
		JavaMethodData { cls_data, method_ref, access_flags: 0, attributes: None }
	}

	/// Java `public void setData(int accessFlags, JavaAttrStorage attributes)`.
	pub fn set_data(&mut self, access_flags: i32, attributes: JavaAttrStorage) {
		self.access_flags = access_flags;
		self.attributes = Some(attributes);
	}

	/// Java `public JavaMethodRef getMethodRef()` (covariant return).
	pub fn get_method_ref_handle(&self) -> Shared<JavaMethodRef> {
		self.method_ref.clone()
	}

	fn attributes(&self) -> &JavaAttrStorage {
		self.attributes.as_ref().expect("NPE: JavaMethodData.attributes")
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		self.method_ref.get_ref().to_jstring()
	}
}

impl IMethodData for JavaMethodData {
	fn get_method_ref(&self) -> Shared<dyn IMethodRef> {
		self.method_ref.clone().upcast(|a| a as _)
	}

	fn get_access_flags(&self) -> i32 {
		self.access_flags
	}

	/// Java `public @Nullable ICodeReader getCodeReader()`.
	fn get_code_reader(&self) -> Option<Shared<dyn ICodeReader>> {
		let code_attr = match self.attributes().get(JavaAttrType::CODE) {
			None => return None,
			Some(IJavaAttribute::CodeAttr(a)) => a,
			Some(_) => panic!("ClassCastException: CODE is not CodeAttr"),
		};
		Some(Shared::new(JavaCodeReader::new(self.cls_data.clone(), code_attr.get_offset())).upcast(|a| a as _))
	}

	/// Java `public String disassembleMethod()`.
	fn disassemble_method(&self) -> JStr {
		JStr::from("")
	}

	/// Java `public List<IJadxAttribute> getAttributes()`.
	fn get_attributes(&self) -> JList<AttrRef<dyn IJadxAttribute>> {
		let attributes = self.attributes();
		let size = attributes.size();
		if size == 0 {
			return JList::empty_list();
		}
		let mut list: JList<AttrRef<dyn IJadxAttribute>> = JList::with_capacity(size as usize);
		utils::add_to_list_collection_t(&mut list, java_annotations_attr::merge(attributes).map(|a| a.upcast(|a| a as _)));
		utils::add_to_list_collection_t(&mut list, java_param_anns_attr::merge(attributes).map(|a| a.upcast(|a| a as _)));
		utils::add_to_list_collection_t(
			&mut list,
			java_annotation_default_attr::convert(attributes).map(|a| a.upcast(|a| a as _)),
		);
		let signature = match attributes.get(JavaAttrType::SIGNATURE) {
			None => None,
			Some(IJavaAttribute::JavaSignatureAttr(a)) => Some(a.clone().upcast(|a| a as _)),
			Some(_) => panic!("ClassCastException: SIGNATURE is not JavaSignatureAttr"),
		};
		utils::add_to_list_collection_t(&mut list, signature);
		let exceptions = match attributes.get(JavaAttrType::EXCEPTIONS) {
			None => None,
			Some(IJavaAttribute::JavaExceptionsAttr(a)) => Some(a.clone().upcast(|a| a as _)),
			Some(_) => panic!("ClassCastException: EXCEPTIONS is not JavaExceptionsAttr"),
		};
		utils::add_to_list_collection_t(&mut list, exceptions);
		let method_parameters = match attributes.get(JavaAttrType::METHOD_PARAMETERS) {
			None => None,
			Some(IJavaAttribute::JavaMethodParametersAttr(a)) => Some(a.clone().upcast(|a| a as _)),
			Some(_) => panic!("ClassCastException: METHOD_PARAMETERS is not JavaMethodParametersAttr"),
		};
		utils::add_to_list_collection_t(&mut list, method_parameters);
		list
	}
}
