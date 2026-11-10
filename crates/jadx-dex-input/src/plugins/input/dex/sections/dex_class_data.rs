// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/DexClassData.java

//! `public class DexClassData implements IClassData`.
//!
//! `LOG` (`LoggerFactory.getLogger(DexClassData.class)`) is declared but never used in Java;
//! logging maps to `tracing` (PORTING.md), so no static is needed.

use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::attributes::types::source_file_attr::SourceFileAttr;
use jadx_input_api::api::plugins::input::data::i_class_data::IClassData;
use jadx_input_api::api::plugins::input::data::i_field_data::IFieldData;
use jadx_input_api::api::plugins::input::data::i_method_data::IMethodData;
use jadx_input_api::api::plugins::input::data::i_seq_consumer::ISeqConsumer;
use jadx_java::java::exceptions::NULL_POINTER_EXCEPTION;
use jadx_java::java::util::HashMap;
use jadx_java::java::{JList, JStr};
use jadx_java::jthrow;
use jadx_java::shared::{AttrRef, Shared};

use crate::plugins::input::dex::sections::annotations::annotations_parser::AnnotationsParser;
use crate::plugins::input::dex::sections::dex_annotations_convert;
use crate::plugins::input::dex::sections::dex_code_reader::DexCodeReader;
use crate::plugins::input::dex::sections::dex_field_data::DexFieldData;
use crate::plugins::input::dex::sections::dex_method_data::DexMethodData;
use crate::plugins::input::dex::sections::dex_method_ref::DexMethodRef;
use crate::plugins::input::dex::sections::section_reader::SectionReader;
use crate::plugins::input::dex::utils::smali_utils;

/// Java `public class DexClassData implements IClassData`.
///
/// Field types from OWNERSHIP.tsv (`in`: `SectionReader`, `annotationsParser`:
/// `AnnotationsParser`, `inputFileOffset`: `i32`), with two adjustments:
/// - `in` is `Shared<SectionReader>`: Java's caller `DexReader.visitClasses` keeps the same
///   `SectionReader` object and calls `in.shiftOffset(DexClassData.SIZE)` on it after every
///   `consumer.accept(classData)`, so this class observes the caller's mutations (PORTING.md:
///   caller-supplied object whose aliasing a caller relies on -> `Shared`). It also gives the
///   interior mutability the `&self` methods of `IClassData` need (every getter moves the
///   reader's position).
/// - `annotationsParser` is `Shared<AnnotationsParser>`: Java hands the same object to every
///   `DexFieldData` / `DexMethodData` it creates, and the `&self` methods mutate it (`setOffset`,
///   reads).
pub struct DexClassData {
	in_: Shared<SectionReader>,
	annotations_parser: Shared<AnnotationsParser>,
	input_file_offset: i32,
}

impl DexClassData {
	/// Java `public static final int SIZE = 8 * 4;`
	pub const SIZE: i32 = 8 * 4;

	/// Java `public DexClassData(SectionReader sectionReader, AnnotationsParser annotationsParser)`.
	pub fn new(section_reader: Shared<SectionReader>, annotations_parser: AnnotationsParser) -> DexClassData {
		let input_file_offset = section_reader.get().get_offset();
		DexClassData {
			in_: section_reader,
			annotations_parser: Shared::new(annotations_parser),
			input_file_offset,
		}
	}

	/// Java `@Nullable private String getSourceFile()`.
	fn get_source_file(&self) -> Option<JStr> {
		let mut r = self.in_.get();
		let str_idx = r.pos(4 * 4).read_int();
		r.get_string(str_idx)
	}

	/// Java `public int getAnnotationsOff()`.
	pub fn get_annotations_off(&self) -> i32 {
		self.in_.get().pos(5 * 4).read_int()
	}

	/// Java `public int getClassDataOff()`.
	pub fn get_class_data_off(&self) -> i32 {
		self.in_.get().pos(6 * 4).read_int()
	}

	/// Java `public int getStaticValuesOff()`.
	pub fn get_static_values_off(&self) -> i32 {
		self.in_.get().pos(7 * 4).read_int()
	}

	/// Java `private void visitFields(Consumer<IFieldData> fieldConsumer, SectionReader data,
	/// int staticFieldsCount, int instanceFieldsCount)`.
	fn visit_fields(
		&self,
		field_consumer: &mut dyn ISeqConsumer<Shared<dyn IFieldData>>,
		data: &mut SectionReader,
		static_fields_count: i32,
		instance_fields_count: i32,
	) {
		let annotation_offset_map = self.annotations_parser.get().read_fields_annotation_offset_map();
		let field_data = Shared::new(DexFieldData::new(Some(self.annotations_parser.clone())));
		let cls_type = self.get_type();
		field_data.get().set_parent_class_type(Some(cls_type));
		self.read_fields(field_consumer, data, &field_data, static_fields_count, &annotation_offset_map, true);
		self.read_fields(field_consumer, data, &field_data, instance_fields_count, &annotation_offset_map, false);
	}

	/// Java `private void readFields(Consumer<IFieldData> fieldConsumer, SectionReader data,
	/// DexFieldData fieldData, int count, Map<Integer, Integer> annOffsetMap, boolean staticFields)`.
	///
	/// Java passes the same `fieldData` object to every `accept`, mutated between calls; here the
	/// same `Shared` handle is passed (upcast, identity kept).
	fn read_fields(
		&self,
		field_consumer: &mut dyn ISeqConsumer<Shared<dyn IFieldData>>,
		data: &mut SectionReader,
		field_data: &Shared<DexFieldData>,
		count: i32,
		ann_offset_map: &HashMap<i32, i32>,
		static_fields: bool,
	) {
		let const_values: Option<JList<EncodedValue>> =
			if static_fields { Some(self.get_static_field_init_values(data.copy())) } else { None };
		let mut field_id: i32 = 0;
		let mut i: i32 = 0;
		while i < count {
			field_id = field_id.wrapping_add(data.read_uleb128());
			let acc_flags = data.read_uleb128();
			{
				let mut fd = field_data.get();
				self.in_.get().fill_field_data(&mut fd, field_id);
				fd.set_access_flags(acc_flags);
				fd.set_annotations_offset(Self::get_offset_from_map(field_id, ann_offset_map));
				let const_value = if static_fields
					&& (i as usize) < const_values.as_ref().expect("NPE: constValues").len()
				{
					Some(const_values.as_ref().expect("NPE: constValues")[i as usize].clone())
				} else {
					None
				};
				fd.set_const_value(const_value);
			}
			field_consumer.accept(field_data.clone().upcast(|a| a as _));
			i += 1;
		}
	}

	/// Java `private void visitMethods(Consumer<IMethodData> mthConsumer, SectionReader data,
	/// int directMthCount, int virtualMthCount)`.
	fn visit_methods(
		&self,
		mth_consumer: &mut dyn ISeqConsumer<Shared<dyn IMethodData>>,
		data: &mut SectionReader,
		direct_mth_count: i32,
		virtual_mth_count: i32,
	) {
		// JAVA: `new DexMethodData(annotationsParser)` shares the parser object; the ported
		// `DexMethodData::new` takes an owned `Option<AnnotationsParser>`, so it gets a `copy()`
		// until it takes the shared handle like `DexFieldData::new`.
		// `new_shared` so the object knows its own handle (`disassembleMethod()` needs `this`).
		let method_data = DexMethodData::new_shared(Some(self.annotations_parser.get_ref().copy()));
		method_data.get().set_method_ref(DexMethodRef::new());
		let annotation_offset_map = self.annotations_parser.get().read_methods_annotation_offset_map();
		let params_ann_offset_map = self.annotations_parser.get().read_method_params_ann_ref_offset_map();

		self.read_methods(
			mth_consumer,
			data,
			&method_data,
			direct_mth_count,
			&annotation_offset_map,
			&params_ann_offset_map,
		);
		self.read_methods(
			mth_consumer,
			data,
			&method_data,
			virtual_mth_count,
			&annotation_offset_map,
			&params_ann_offset_map,
		);
	}

	/// Java `private void readMethods(Consumer<IMethodData> mthConsumer, SectionReader data,
	/// DexMethodData methodData, int count, Map<Integer, Integer> annotationOffsetMap,
	/// Map<Integer, Integer> paramsAnnOffsetMap)`.
	fn read_methods(
		&self,
		mth_consumer: &mut dyn ISeqConsumer<Shared<dyn IMethodData>>,
		data: &mut SectionReader,
		method_data: &Shared<DexMethodData>,
		count: i32,
		annotation_offset_map: &HashMap<i32, i32>,
		params_ann_offset_map: &HashMap<i32, i32>,
	) {
		let mut dex_code_reader = DexCodeReader::new(self.in_.get().copy());
		let mut mth_idx: i32 = 0;
		let mut i: i32 = 0;
		while i < count {
			mth_idx = mth_idx.wrapping_add(data.read_uleb128());
			let acc_flags = data.read_uleb128();
			let code_off = data.read_uleb128();
			{
				let mut md = method_data.get();
				{
					let mut method_ref = md.get_method_ref_mut().expect("NPE: methodRef");
					method_ref.reset();
					self.in_.get().init_method_ref(mth_idx, &mut *method_ref);
				}
				md.set_access_flags(acc_flags);
				if code_off == 0 {
					md.set_code_reader(None);
				} else {
					dex_code_reader.set_mth_id(mth_idx);
					dex_code_reader.set_offset(code_off);
					// JAVA: `methodData.setCodeReader(dexCodeReader)` stores the one reused
					// reader; the ported `DexMethodData::set_code_reader` takes an owned
					// `Option<DexCodeReader>`, so it gets a `copy()` until it takes a handle.
					md.set_code_reader(Some(dex_code_reader.copy()));
				}
				md.set_annotations_offset(Self::get_offset_from_map(mth_idx, annotation_offset_map));
				md.set_param_annotations_offset(Self::get_offset_from_map(mth_idx, params_ann_offset_map));
			}
			mth_consumer.accept(method_data.clone().upcast(|a| a as _));
			i += 1;
		}
	}

	/// Java `private static int getOffsetFromMap(int idx, Map<Integer, Integer> annOffsetMap)`.
	fn get_offset_from_map(idx: i32, ann_offset_map: &HashMap<i32, i32>) -> i32 {
		let offset = ann_offset_map.get(&idx);
		match offset {
			Some(offset) => *offset,
			None => 0,
		}
	}

	/// Java `private List<EncodedValue> getStaticFieldInitValues(SectionReader reader)`.
	fn get_static_field_init_values(&self, mut reader: SectionReader) -> JList<EncodedValue> {
		let static_values_off = self.get_static_values_off();
		if static_values_off == 0 {
			return JList::empty_list();
		}
		reader.abs_pos(static_values_off);
		self.annotations_parser.get().parse_encoded_array(&mut reader)
	}

	/// Java `private List<IAnnotation> getAnnotations()`.
	fn get_annotations(&self) -> JList<Shared<dyn IAnnotation>> {
		let annotations_off = self.get_annotations_off();
		let mut parser = self.annotations_parser.get();
		parser.set_offset(annotations_off);
		parser.read_class_annotations()
	}

	/// Java `public int getClassDefOffset()`.
	pub fn get_class_def_offset(&self) -> i32 {
		self.in_.get().pos(0).get_abs_pos()
	}

	/// Java `public String toString()`: `getType()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_type()
	}
}

impl IClassData for DexClassData {
	/// Java `public int getInputFileOffset()`.
	fn get_input_file_offset(&self) -> i32 {
		self.input_file_offset
	}

	/// Java `public IClassData copy()`.
	fn copy(&self) -> Shared<dyn IClassData> {
		let in_copy = self.in_.get().copy();
		let parser_copy = self.annotations_parser.get_ref().copy();
		Shared::new(DexClassData::new(Shared::new(in_copy), parser_copy)).upcast(|a| a as _)
	}

	/// Java `public String getType()`.
	fn get_type(&self) -> JStr {
		let mut r = self.in_.get();
		let type_idx = r.pos(0).read_int();
		let cls_type = r.get_type(type_idx);
		drop(r);
		match cls_type {
			None => jthrow!(NULL_POINTER_EXCEPTION, "Unknown class type"),
			Some(cls_type) => cls_type,
		}
	}

	/// Java `public int getAccessFlags()`.
	fn get_access_flags(&self) -> i32 {
		self.in_.get().pos(4).read_int()
	}

	/// Java `@Nullable public String getSuperType()`.
	fn get_super_type(&self) -> Option<JStr> {
		let mut r = self.in_.get();
		let type_idx = r.pos(2 * 4).read_int();
		r.get_type(type_idx)
	}

	/// Java `public List<String> getInterfacesTypes()`.
	fn get_interfaces_types(&self) -> JList<JStr> {
		let mut r = self.in_.get();
		let offset = r.pos(3 * 4).read_int();
		if offset == 0 {
			return JList::empty_list();
		}
		r.abs_pos(offset).read_type_list()
	}

	/// Java `public String getInputFileName()`.
	fn get_input_file_name(&self) -> JStr {
		self.in_.get().get_dex_reader().get_input_file_name().clone()
	}

	/// Java `public void visitFieldsAndMethods(ISeqConsumer<IFieldData> fieldConsumer,
	/// ISeqConsumer<IMethodData> mthConsumer)`.
	fn visit_fields_and_methods(
		&self,
		field_consumer: &mut dyn ISeqConsumer<Shared<dyn IFieldData>>,
		mth_consumer: &mut dyn ISeqConsumer<Shared<dyn IMethodData>>,
	) {
		let class_data_off = self.get_class_data_off();
		if class_data_off == 0 {
			return;
		}
		let mut data = self.in_.get().copy_int(class_data_off);
		let static_fields_count = data.read_uleb128();
		let instance_fields_count = data.read_uleb128();
		let direct_mth_count = data.read_uleb128();
		let virtual_mth_count = data.read_uleb128();

		field_consumer.init(static_fields_count.wrapping_add(instance_fields_count));
		mth_consumer.init(direct_mth_count.wrapping_add(virtual_mth_count));

		let annotations_off = self.get_annotations_off();
		self.annotations_parser.get().set_offset(annotations_off);
		self.visit_fields(field_consumer, &mut data, static_fields_count, instance_fields_count);
		self.visit_methods(mth_consumer, &mut data, direct_mth_count, virtual_mth_count);
	}

	/// Java `public List<IJadxAttribute> getAttributes()`.
	fn get_attributes(&self) -> JList<AttrRef<dyn IJadxAttribute>> {
		let mut list: JList<AttrRef<dyn IJadxAttribute>> = JList::new();
		let source_file = self.get_source_file();
		if let Some(source_file) = source_file {
			if !source_file.is_empty() {
				list.add(AttrRef::new(SourceFileAttr::new(Some(source_file))).upcast(|a| a as _));
			}
		}
		let cls_type = self.get_type();
		let annotations = self.get_annotations();
		dex_annotations_convert::for_class(cls_type, &mut list, &annotations);
		list
	}

	/// Java `public String getDisassembledCode()`.
	fn get_disassembled_code(&self) -> JStr {
		// PORTING.md §33 E1: `window()` equals `array()` for a wrapped `byte[]` and also serves a
		// mapped dex view.
		// JAVA: `getBuf().array()` is evaluated before `getClassDefOffset()`; it does not read the
		// reader position, so the offset is computed first to avoid a second guard on `in`.
		let cls_def_offset = self.get_class_def_offset();
		let r = self.in_.get_ref();
		smali_utils::get_smali_code(r.get_dex_reader().get_buf().window(), cls_def_offset)
	}
}
