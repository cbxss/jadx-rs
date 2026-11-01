// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaAnnotationsAttr.java

use jadx_input_api::api::plugins::input::data::annotations::annotation_visibility::AnnotationVisibility;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::annotations::jadx_annotation::JadxAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::types::annotations_attr::AnnotationsAttr;
use jadx_java::java::util::LinkedHashMap;
use jadx_java::shared::{AttrRef, Shared};

use crate::plugins::input::java::data::attributes::encoded_value_reader;
use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::attributes::java_attr_storage::JavaAttrStorage;
use crate::plugins::input::java::data::attributes::java_attr_type::JavaAttrType;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaAnnotationsAttr implements IJavaAttribute`.
pub struct JavaAnnotationsAttr {
	list: Vec<Shared<dyn IAnnotation>>,
}

impl JavaAnnotationsAttr {
	/// Java `public JavaAnnotationsAttr(List<IAnnotation> list)`.
	pub fn new(list: Vec<Shared<dyn IAnnotation>>) -> JavaAnnotationsAttr {
		JavaAnnotationsAttr { list }
	}

	/// Java `public List<IAnnotation> getList()`.
	pub fn get_list(&self) -> &[Shared<dyn IAnnotation>] {
		&self.list
	}
}

/// Java `public static IJavaAttributeReader reader(AnnotationVisibility visibility)`.
pub fn reader(visibility: AnnotationVisibility) -> Box<dyn IJavaAttributeReader> {
	Box::new(move |cls_data: &JavaClassData, reader: &DataReader| {
		IJavaAttribute::JavaAnnotationsAttr(JavaAnnotationsAttr::new(read_annotations_list(visibility, cls_data, reader)))
	})
}

/// Java `public static List<IAnnotation> readAnnotationsList(AnnotationVisibility visibility,
/// JavaClassData clsData, DataReader reader)`.
pub fn read_annotations_list(
	visibility: AnnotationVisibility,
	cls_data: &JavaClassData,
	reader: &DataReader,
) -> Vec<Shared<dyn IAnnotation>> {
	let len = reader.read_u2();
	let mut list: Vec<Shared<dyn IAnnotation>> = Vec::with_capacity(len as usize);
	for _ in 0..len {
		list.push(Shared::new(read_annotation(visibility, cls_data, reader)).upcast(|a| a as _));
	}
	list
}

/// Java `public static JadxAnnotation readAnnotation(AnnotationVisibility visibility,
/// JavaClassData clsData, DataReader reader)`.
pub fn read_annotation(visibility: AnnotationVisibility, cls_data: &JavaClassData, reader: &DataReader) -> JadxAnnotation {
	let const_pool = cls_data.get_const_pool_reader();
	let type_ = const_pool.get_utf8(reader.read_u2()).expect("NPE: annotation type");
	let pairs_count = reader.read_u2();
	let mut pairs: LinkedHashMap<jadx_java::java::JStr, EncodedValue> = LinkedHashMap::new();
	for _ in 0..pairs_count {
		let name = const_pool.get_utf8(reader.read_u2()).expect("NPE: annotation element name");
		let value = encoded_value_reader::read(cls_data, reader);
		pairs.insert(name, value);
	}
	JadxAnnotation::new(Some(visibility), type_, pairs)
}

fn get_annotations(storage: &JavaAttrStorage, type_: JavaAttrType) -> Option<&JavaAnnotationsAttr> {
	match storage.get(type_) {
		None => None,
		Some(IJavaAttribute::JavaAnnotationsAttr(a)) => Some(a),
		Some(_) => panic!("ClassCastException: attribute is not JavaAnnotationsAttr"),
	}
}

/// Java `public static AnnotationsAttr merge(JavaAttrStorage storage)`.
pub fn merge(storage: &JavaAttrStorage) -> Option<AttrRef<AnnotationsAttr>> {
	let runtime_ann_attr = get_annotations(storage, JavaAttrType::RUNTIME_ANNOTATIONS);
	let build_ann_attr = get_annotations(storage, JavaAttrType::BUILD_ANNOTATIONS);
	match (runtime_ann_attr, build_ann_attr) {
		(None, None) => None,
		(Some(runtime_ann_attr), None) => AnnotationsAttr::pack(runtime_ann_attr.get_list()),
		(None, Some(build_ann_attr)) => AnnotationsAttr::pack(build_ann_attr.get_list()),
		(Some(runtime_ann_attr), Some(build_ann_attr)) => {
			// JAVA: Utils.concat(runtimeAnnAttr.getList(), buildAnnAttr.getList())
			let mut list: Vec<Shared<dyn IAnnotation>> = Vec::new();
			list.extend(runtime_ann_attr.get_list().iter().cloned());
			list.extend(build_ann_attr.get_list().iter().cloned());
			AnnotationsAttr::pack(&list)
		}
	}
}
