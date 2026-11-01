// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaParamAnnsAttr.java

use jadx_input_api::api::plugins::input::data::annotations::annotation_visibility::AnnotationVisibility;
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::types::annotation_method_params_attr::{self, AnnotationMethodParamsAttr};
use jadx_java::shared::{AttrRef, Shared};

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::attributes::java_attr_storage::JavaAttrStorage;
use crate::plugins::input::java::data::attributes::java_attr_type;
use crate::plugins::input::java::data::attributes::types::java_annotations_attr::JavaAnnotationsAttr;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaParamAnnsAttr implements IJavaAttribute`.
///
/// TYPES.tsv: equality `identity`, ownership `value`; stored as `Shared<dyn IJavaAttribute>` in
/// `JavaAttrStorage` and read back with `JavaAttrStorage.get` (a downcast to this type).
pub struct JavaParamAnnsAttr {
	// OWNERSHIP.tsv: `private final List<List<IAnnotation>> list` -> `Vec<Vec<IAnnotation>>`, value.
	// JAVA: `IAnnotation` is an identity interface with open implementors, so each element is
	// `Shared<dyn IAnnotation>` (the element type `AnnotationMethodParamsAttr.pack` takes).
	list: Vec<Vec<Shared<dyn IAnnotation>>>,
}

impl JavaParamAnnsAttr {
	/// Java `public JavaParamAnnsAttr(List<List<IAnnotation>> list)`.
	pub fn new(list: Vec<Vec<Shared<dyn IAnnotation>>>) -> JavaParamAnnsAttr {
		JavaParamAnnsAttr { list }
	}

	/// Java `public List<List<IAnnotation>> getList()`: the internal list, read-only view.
	pub fn get_list(&self) -> &[Vec<Shared<dyn IAnnotation>>] {
		&self.list
	}

	/// Java `public static IJavaAttributeReader reader(AnnotationVisibility visibility)`.
	// JAVA: returns a lambda capturing `visibility`; here a `move` closure covered by the blanket
	// `IJavaAttributeReader` impl over `Fn` (as `LineNumberTableAttr::reader()`). The capture is a
	// `Copy` enum, so the closure is `Send + Sync + 'static` for the static `JavaAttrType` table.
	pub fn reader(visibility: AnnotationVisibility) -> impl IJavaAttributeReader + Send + Sync + 'static {
		move |cls_data: &JavaClassData, reader: &mut DataReader| -> Shared<dyn IJavaAttribute> {
			let len = reader.read_u1();
			// JAVA: `new ArrayList<>(len)`: `len` comes from readU1 (0..=0xFF), never negative.
			let mut list: Vec<Vec<Shared<dyn IAnnotation>>> = Vec::with_capacity(len as usize);
			for _i in 0..len {
				list.push(JavaAnnotationsAttr::read_annotations_list(visibility, cls_data, reader));
			}
			Shared::new(JavaParamAnnsAttr::new(list)).upcast(|a| a as _)
		}
	}

	/// Java `public static AnnotationMethodParamsAttr merge(JavaAttrStorage storage)`.
	// JAVA: returns null when neither attribute is present (and `pack` itself returns null for an
	// empty list), so the result is `Option`.
	pub fn merge(storage: &JavaAttrStorage) -> Option<AttrRef<AnnotationMethodParamsAttr>> {
		let runtime_ann_attr = storage.get(&java_attr_type::RUNTIME_PARAMETER_ANNOTATIONS);
		let build_ann_attr = storage.get(&java_attr_type::BUILD_PARAMETER_ANNOTATIONS);
		// JAVA: the if-chain on the two nullable locals becomes one match; same branch order/results.
		match (runtime_ann_attr, build_ann_attr) {
			(None, None) => None,
			(Some(runtime_ann_attr), None) => annotation_method_params_attr::pack(runtime_ann_attr.get().get_list()),
			(None, Some(build_ann_attr)) => annotation_method_params_attr::pack(build_ann_attr.get().get_list()),
			(Some(runtime_ann_attr), Some(build_ann_attr)) => annotation_method_params_attr::pack(&merge_param_lists(
				runtime_ann_attr.get().get_list(),
				build_ann_attr.get().get_list(),
			)),
		}
	}
}

impl IJavaAttribute for JavaParamAnnsAttr {}

/// Java `private static List<List<IAnnotation>> mergeParamLists(List<List<IAnnotation>> first, List<List<IAnnotation>> second)`.
fn merge_param_lists(
	first: &[Vec<Shared<dyn IAnnotation>>],
	second: &[Vec<Shared<dyn IAnnotation>>],
) -> Vec<Vec<Shared<dyn IAnnotation>>> {
	let first_size = first.len();
	let second_size = second.len();
	let size = first_size.max(second_size);
	let mut result: Vec<Vec<Shared<dyn IAnnotation>>> = Vec::with_capacity(size);
	for i in 0..size {
		// JAVA: `Collections.emptyList()` for a missing side -> empty slice.
		let first_list: &[Shared<dyn IAnnotation>] = if i < first_size { &first[i] } else { &[] };
		let second_list: &[Shared<dyn IAnnotation>] = if i < second_size { &second[i] } else { &[] };
		// JAVA: `Utils.concat(firstList, secondList)` returns `Collections.emptyList()`, one of the
		// inputs as-is, or a new ArrayList of both. The result is only read afterwards (by
		// `AnnotationsAttr.pack`), so a fresh owned `Vec` of `first ++ second` is observably the
		// same; `Utils.concat` works on `JList`, which would only add conversions here.
		let mut concat: Vec<Shared<dyn IAnnotation>> = Vec::with_capacity(first_list.len() + second_list.len());
		concat.extend(first_list.iter().cloned());
		concat.extend(second_list.iter().cloned());
		result.push(concat);
	}
	result
}
