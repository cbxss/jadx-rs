// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaAnnotationDefaultAttr.java

use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use jadx_input_api::api::plugins::input::data::attributes::types::annotation_default_attr::AnnotationDefaultAttr;
use jadx_java::shared::AttrRef;

use crate::plugins::input::java::data::attributes::encoded_value_reader;
use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::attributes::java_attr_storage::JavaAttrStorage;
use crate::plugins::input::java::data::attributes::java_attr_type::JavaAttrType;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaAnnotationDefaultAttr extends AnnotationDefaultAttr implements
/// IJavaAttribute`: adds nothing to the superclass, so the object is an `AnnotationDefaultAttr`
/// (`IJavaAttribute::JavaAnnotationDefaultAttr`).
pub struct JavaAnnotationDefaultAttr;

impl JavaAnnotationDefaultAttr {
	/// Java `public JavaAnnotationDefaultAttr(EncodedValue value)`.
	pub fn new(value: EncodedValue) -> AttrRef<AnnotationDefaultAttr> {
		AttrRef::new(AnnotationDefaultAttr::new(value))
	}
}

/// Java `public static IJavaAttributeReader reader()`.
pub fn reader() -> Box<dyn IJavaAttributeReader> {
	Box::new(|cls_data: &JavaClassData, reader: &DataReader| {
		IJavaAttribute::JavaAnnotationDefaultAttr(JavaAnnotationDefaultAttr::new(encoded_value_reader::read(cls_data, reader)))
	})
}

/// Java `public static AnnotationDefaultAttr convert(JavaAttrStorage attributes)`.
pub fn convert(attributes: &JavaAttrStorage) -> Option<AttrRef<AnnotationDefaultAttr>> {
	match attributes.get(JavaAttrType::ANNOTATION_DEFAULT) {
		None => None,
		Some(IJavaAttribute::JavaAnnotationDefaultAttr(a)) => Some(a.clone()),
		Some(_) => panic!("ClassCastException: ANNOTATION_DEFAULT is not JavaAnnotationDefaultAttr"),
	}
}
