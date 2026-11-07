// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/attributes/types/JavaAnnotationsAttr.java

use jadx_input_api::api::plugins::input::data::annotations::annotation_visibility::AnnotationVisibility;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::annotations::jadx_annotation::JadxAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::types::annotations_attr::AnnotationsAttr;
use jadx_java::java::util::LinkedHashMap;
use jadx_java::java::JStr;
use jadx_java::shared::{AttrRef, Shared};

use crate::plugins::input::java::data::attributes::encoded_value_reader::EncodedValueReader;
use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::i_java_attribute_reader::IJavaAttributeReader;
use crate::plugins::input::java::data::attributes::java_attr_storage::JavaAttrStorage;
use crate::plugins::input::java::data::attributes::java_attr_type;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;

/// Java `public class JavaAnnotationsAttr implements IJavaAttribute`.
///
/// TYPES.tsv: equality `identity`, ownership `value`; stored as `Shared<dyn IJavaAttribute>` in
/// `JavaAttrStorage` and read back with `JavaAttrStorage.get` (a downcast to this type).
pub struct JavaAnnotationsAttr {
	// JAVA: `private final List<IAnnotation> list`; `IAnnotation` is an identity interface with
	// open implementors -> `Shared<dyn IAnnotation>` elements (the type `AnnotationsAttr.pack` takes).
	list: Vec<Shared<dyn IAnnotation>>,
}

impl JavaAnnotationsAttr {
	/// Java `public JavaAnnotationsAttr(List<IAnnotation> list)`.
	pub fn new(list: Vec<Shared<dyn IAnnotation>>) -> JavaAnnotationsAttr {
		JavaAnnotationsAttr { list }
	}

	/// Java `public List<IAnnotation> getList()`: the internal list, read-only view.
	pub fn get_list(&self) -> &[Shared<dyn IAnnotation>] {
		&self.list
	}

	/// Java `public static IJavaAttributeReader reader(AnnotationVisibility visibility)`.
	// JAVA: returns a lambda capturing `visibility`; here a `move` closure covered by the blanket
	// `IJavaAttributeReader` impl over `Fn` (as `JavaParamAnnsAttr::reader`). The capture is a
	// `Copy` enum, so the closure is `Send + Sync + 'static` for the static `JavaAttrType` table.
	pub fn reader(visibility: AnnotationVisibility) -> impl IJavaAttributeReader + Send + Sync + 'static {
		move |cls_data: &JavaClassData, reader: &mut DataReader| -> Shared<dyn IJavaAttribute> {
			let list = JavaAnnotationsAttr::read_annotations_list(visibility, cls_data, reader);
			Shared::new(JavaAnnotationsAttr::new(list)).upcast(|a| a as _)
		}
	}

	/// Java `public static List<IAnnotation> readAnnotationsList(AnnotationVisibility, JavaClassData, DataReader)`.
	pub fn read_annotations_list(
		visibility: AnnotationVisibility,
		cls_data: &JavaClassData,
		reader: &mut DataReader,
	) -> Vec<Shared<dyn IAnnotation>> {
		let len = reader.read_u2();
		// JAVA: `new ArrayList<>(len)`: `len` comes from readU2 (0..=0xFFFF), never negative.
		let mut list: Vec<Shared<dyn IAnnotation>> = Vec::with_capacity(len as usize);
		for _i in 0..len {
			// JAVA: `list.add(readAnnotation(..))`: the `JadxAnnotation` is widened to `IAnnotation`.
			let annotation = JavaAnnotationsAttr::read_annotation(visibility, cls_data, reader);
			list.push(Shared::new(annotation).upcast(|a| a as _));
		}
		list
	}

	/// Java `public static JadxAnnotation readAnnotation(AnnotationVisibility, JavaClassData, DataReader)`.
	// JAVA: returns the concrete `JadxAnnotation` by value; callers wrap it in `Shared` and upcast
	// to `dyn IAnnotation` (EncodedValueReader for nested `@` values, `read_annotations_list`).
	pub fn read_annotation(
		visibility: AnnotationVisibility,
		cls_data: &JavaClassData,
		reader: &mut DataReader,
	) -> JadxAnnotation {
		let const_pool = cls_data.get_const_pool_reader();
		// JAVA: `getUtf8(0)` returns null; `JadxAnnotation.type` (and the map keys) are non-null
		// `JStr` here (as in the dex input's AnnotationsParser), and a valid class file never uses
		// index 0 for them. Java does not throw here: DIVERGENCES.md row (PORTING.md 28 h).
		let type_: JStr = const_pool.get_utf8(reader.read_u2()).expect("NPE: annotation type is null");
		let pairs_count = reader.read_u2();
		// JAVA: `new LinkedHashMap<>(pairsCount)` (insertion order = class-file order; a repeated
		// key keeps its first position and takes the last value, as `IndexMap::insert` does).
		let mut pairs: LinkedHashMap<JStr, EncodedValue> = LinkedHashMap::with_capacity_and_hasher(pairs_count as usize, Default::default());
		for _j in 0..pairs_count {
			let name: JStr = const_pool.get_utf8(reader.read_u2()).expect("NPE: annotation element name is null");
			let value = EncodedValueReader::read(cls_data, reader);
			pairs.insert(name, value);
		}
		// JAVA: `JadxAnnotation.visibility` is nullable (the dex input may pass null); always set here.
		JadxAnnotation::new(Some(visibility), type_, pairs)
	}

	/// Java `public static AnnotationsAttr merge(JavaAttrStorage storage)`.
	// JAVA: returns null when neither attribute is present (and `pack` itself returns null for an
	// empty list), so the result is `Option`.
	pub fn merge(storage: &JavaAttrStorage) -> Option<AttrRef<AnnotationsAttr>> {
		let runtime_ann_attr = storage.get(&java_attr_type::RUNTIME_ANNOTATIONS);
		let build_ann_attr = storage.get(&java_attr_type::BUILD_ANNOTATIONS);
		// JAVA: the if-chain on the two nullable locals becomes one match; same branch order/results.
		match (runtime_ann_attr, build_ann_attr) {
			(None, None) => None,
			(Some(runtime_ann_attr), None) => AnnotationsAttr::pack(runtime_ann_attr.get().get_list()),
			(None, Some(build_ann_attr)) => AnnotationsAttr::pack(build_ann_attr.get().get_list()),
			(Some(runtime_ann_attr), Some(build_ann_attr)) => AnnotationsAttr::pack(&concat(
				runtime_ann_attr.get().get_list(),
				build_ann_attr.get().get_list(),
			)),
		}
	}
}

impl IJavaAttribute for JavaAnnotationsAttr {}

/// Java `Utils.concat(a, b)` (jadx.api.plugins.utils.Utils) specialized to the annotation lists.
// JAVA: `Utils.concat` returns `Collections.emptyList()`, one of the inputs as-is, or a new
// ArrayList of both. The result is only read by `AnnotationsAttr.pack`, so a fresh owned `Vec` of
// `a ++ b` is observably the same (as in `JavaParamAnnsAttr::merge_param_lists`).
fn concat(a: &[Shared<dyn IAnnotation>], b: &[Shared<dyn IAnnotation>]) -> Vec<Shared<dyn IAnnotation>> {
	let mut list: Vec<Shared<dyn IAnnotation>> = Vec::with_capacity(a.len() + b.len());
	list.extend(a.iter().cloned());
	list.extend(b.iter().cloned());
	list
}
