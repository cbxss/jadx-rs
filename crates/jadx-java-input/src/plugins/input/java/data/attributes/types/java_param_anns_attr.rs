// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaParamAnnsAttr.java

use jadx_input_api::api::plugins::input::data::annotations::annotation_visibility::AnnotationVisibility;
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::types::annotation_method_params_attr::{
	self, AnnotationMethodParamsAttr,
};
use jadx_java::shared::{AttrRef, Shared};

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::attributes::java_attr_storage::JavaAttrStorage;
use crate::plugins::input::java::data::attributes::java_attr_type::JavaAttrType;
use crate::plugins::input::java::data::attributes::types::java_annotations_attr;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaParamAnnsAttr implements IJavaAttribute`.
pub struct JavaParamAnnsAttr {
	list: Vec<Vec<Shared<dyn IAnnotation>>>,
}

impl JavaParamAnnsAttr {
	/// Java `public JavaParamAnnsAttr(List<List<IAnnotation>> list)`.
	pub fn new(list: Vec<Vec<Shared<dyn IAnnotation>>>) -> JavaParamAnnsAttr {
		JavaParamAnnsAttr { list }
	}

	/// Java `public List<List<IAnnotation>> getList()`.
	pub fn get_list(&self) -> &[Vec<Shared<dyn IAnnotation>>] {
		&self.list
	}
}

/// Java `public static IJavaAttributeReader reader(AnnotationVisibility visibility)`.
pub fn reader(visibility: AnnotationVisibility) -> Box<dyn IJavaAttributeReader> {
	Box::new(move |cls_data: &JavaClassData, reader: &DataReader| {
		let len = reader.read_u1();
		let mut list: Vec<Vec<Shared<dyn IAnnotation>>> = Vec::with_capacity(len as usize);
		for _ in 0..len {
			list.push(java_annotations_attr::read_annotations_list(visibility, cls_data, reader));
		}
		IJavaAttribute::JavaParamAnnsAttr(JavaParamAnnsAttr::new(list))
	})
}

fn get_param_anns(storage: &JavaAttrStorage, type_: JavaAttrType) -> Option<&JavaParamAnnsAttr> {
	match storage.get(type_) {
		None => None,
		Some(IJavaAttribute::JavaParamAnnsAttr(a)) => Some(a),
		Some(_) => panic!("ClassCastException: attribute is not JavaParamAnnsAttr"),
	}
}

/// Java `public static AnnotationMethodParamsAttr merge(JavaAttrStorage storage)`.
pub fn merge(storage: &JavaAttrStorage) -> Option<AttrRef<AnnotationMethodParamsAttr>> {
	let runtime_ann_attr = get_param_anns(storage, JavaAttrType::RUNTIME_PARAMETER_ANNOTATIONS);
	let build_ann_attr = get_param_anns(storage, JavaAttrType::BUILD_PARAMETER_ANNOTATIONS);
	match (runtime_ann_attr, build_ann_attr) {
		(None, None) => None,
		(Some(runtime_ann_attr), None) => annotation_method_params_attr::pack(runtime_ann_attr.get_list()),
		(None, Some(build_ann_attr)) => annotation_method_params_attr::pack(build_ann_attr.get_list()),
		(Some(runtime_ann_attr), Some(build_ann_attr)) => annotation_method_params_attr::pack(&merge_param_lists(
			runtime_ann_attr.get_list(),
			build_ann_attr.get_list(),
		)),
	}
}

/// Java `private static List<List<IAnnotation>> mergeParamLists(List<List<IAnnotation>> first,
/// List<List<IAnnotation>> second)`.
fn merge_param_lists(
	first: &[Vec<Shared<dyn IAnnotation>>],
	second: &[Vec<Shared<dyn IAnnotation>>],
) -> Vec<Vec<Shared<dyn IAnnotation>>> {
	let first_size = first.len();
	let second_size = second.len();
	let size = first_size.max(second_size);
	let mut result: Vec<Vec<Shared<dyn IAnnotation>>> = Vec::with_capacity(size);
	for i in 0..size {
		let first_list: &[Shared<dyn IAnnotation>] = if i < first_size { &first[i] } else { &[] };
		let second_list: &[Shared<dyn IAnnotation>] = if i < second_size { &second[i] } else { &[] };
		// JAVA: Utils.concat(firstList, secondList)
		let mut list: Vec<Shared<dyn IAnnotation>> = Vec::with_capacity(first_list.len() + second_list.len());
		list.extend(first_list.iter().cloned());
		list.extend(second_list.iter().cloned());
		result.push(list);
	}
	result
}
