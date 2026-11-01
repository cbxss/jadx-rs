// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/JavaClassData.java

use std::fmt;

use jadx_core::api::plugins::utils::utils::add_to_list_collection_t;
use jadx_input_api::api::plugins::input::data::access_flags;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::i_class_data::IClassData;
use jadx_input_api::api::plugins::input::data::i_field_data::IFieldData;
use jadx_input_api::api::plugins::input::data::i_method_data::IMethodData;
use jadx_input_api::api::plugins::input::data::i_seq_consumer::ISeqConsumer;
use jadx_java::java::{JList, JStr};
use jadx_java::shared::{AttrRef, Shared, WeakShared};

use crate::plugins::input::java::data::attributes::attributes_reader::AttributesReader;
use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::java_attr_storage::JavaAttrStorage;
use crate::plugins::input::java::data::attributes::java_attr_type::{self, JavaAttrType};
use crate::plugins::input::java::data::attributes::types::java_annotations_attr::JavaAnnotationsAttr;
use crate::plugins::input::java::data::class_offsets::ClassOffsets;
use crate::plugins::input::java::data::const_pool_reader::ConstPoolReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_field_data::JavaFieldData;
use crate::plugins::input::java::data::java_method_data::JavaMethodData;
use crate::plugins::input::java::data::java_method_ref::JavaMethodRef;
use crate::plugins::input::java::java_class_reader::JavaClassReader;
use crate::plugins::input::java::utils::disasm_utils;

/// Java `public class JavaClassData implements IClassData`.
///
/// TYPES.tsv: scope `value`, equality `identity`. Fields per OWNERSHIP.tsv (`clsReader`,
/// `data`, `offsets`, `constPoolReader`, `attributesReader`), with these adjustments:
/// - `this_ref` (`// JAVA: this`): Java hands `this` to `new ConstPoolReader(..)` in the
///   constructor, to every `new JavaMethodData(this, ..)` (which passes it on to the
///   `JavaCodeReader`s it creates) and returns it from `copy()`. So the object is built with
///   `Shared::new_cyclic` (PORTING.md resolved question 13a/b) and `new` returns the handle.
/// - `offsets`: Java shares the one `ClassOffsets` object with `ConstPoolReader` (same reference),
///   so it is a `Shared<ClassOffsets>` handle; `getOffsets()` returns a clone of it (13g).
/// - `data`: a `DataReader` value is already a handle (`alias()` = Java reference copy, see
///   `DataReader`), so the shared position moves for every alias, as in Java.
/// - `attributesReader`: the ported `AttributesReader` does not store its back-references
///   (`clsData`, `constPool`); each load method takes `cls_data`, so this class passes `self`.
pub struct JavaClassData {
	// JAVA: this
	this_ref: WeakShared<JavaClassData>,
	cls_reader: JavaClassReader,
	data: DataReader,
	offsets: Shared<ClassOffsets>,
	const_pool_reader: ConstPoolReader,
	attributes_reader: AttributesReader,
}

impl JavaClassData {
	/// Java `public JavaClassData(JavaClassReader clsReader)`.
	///
	/// Returns the shared handle (Java `this` escapes from the constructor into
	/// `ConstPoolReader`; resolved question 13b).
	pub fn new(cls_reader: JavaClassReader) -> Shared<JavaClassData> {
		Shared::new_cyclic(|this: &WeakShared<JavaClassData>| {
			// JAVA: `new DataReader(clsReader.getData())`: Java shares the (never written) array.
			let mut data = DataReader::new_byte_arr(cls_reader.get_data());
			let offsets = Shared::new(ClassOffsets::new(&mut data));
			// JAVA: `new ConstPoolReader(clsReader, this, this.data.copy(), this.offsets)`: `this`
			// is stored as a back-reference (`WeakShared`, never upgraded inside the constructor).
			let const_pool_reader =
				ConstPoolReader::new(cls_reader.clone(), this.clone(), data.copy(), offsets.clone());
			// JAVA: `new AttributesReader(this, this.constPoolReader)`: both are back-references
			// the ported `AttributesReader` takes per call instead of storing.
			let attributes_reader = AttributesReader::new();
			JavaClassData {
				this_ref: this.clone(),
				cls_reader,
				data,
				offsets,
				const_pool_reader,
				attributes_reader,
			}
		})
	}

	/// Java `private void parseField(DataReader reader, JavaFieldData field)`.
	fn parse_field(&self, reader: &mut DataReader, field: &Shared<JavaFieldData>) {
		let access_flags = reader.read_u2();
		let name_idx = reader.read_u2();
		let type_idx = reader.read_u2();
		let attributes = self.attributes_reader.load_all(self, reader);

		let mut field = field.get();
		field.set_access_flags(access_flags);
		field.set_name(self.const_pool_reader.get_utf8(name_idx));
		field.set_type(self.const_pool_reader.get_utf8(type_idx));
		field.set_attributes(Some(attributes));
	}

	/// Java `private void parseMethod(DataReader reader, JavaMethodData method, int id)`.
	fn parse_method(&self, reader: &mut DataReader, method: &Shared<JavaMethodData>, id: i32) {
		let mut access_flags = reader.read_u2();
		let name_idx = reader.read_u2();
		let descriptor_idx = reader.read_u2();
		let attributes = self.attributes_reader.load_all(self, reader);

		// JAVA: `JavaMethodRef methodRef = method.getMethodRef();` (the same object every time).
		let is_init = {
			let method_data = method.get_ref();
			let mut method_ref = method_data.get_method_ref_mut();
			method_ref.reset();
			method_ref.init_uniq_id(&self.cls_reader, id, false);
			method_ref.set_name(self.const_pool_reader.get_utf8(name_idx));
			method_ref.set_descr(self.const_pool_reader.get_utf8(descriptor_idx));

			// JAVA: `methodRef.getName().equals("<init>")`: a null name is an NPE.
			method_ref
				.get_name()
				.expect("NPE: JavaClassData.java:134: methodRef.getName()")
				== "<init>"
		};
		if is_init {
			access_flags |= access_flags::CONSTRUCTOR; // java bytecode don't use that flag
		}

		method.get().set_data(access_flags, attributes);
	}

	/// Java `public DataReader getData()`: the shared reader (callers `alias()` the handle to keep it).
	pub fn get_data(&self) -> &DataReader {
		&self.data
	}

	/// Java `public <T extends IJavaAttribute> T loadClassAttribute(DataReader reader,
	/// JavaAttrType<T> type)`.
	///
	/// `Option`: returns `AttributesReader.loadOne`'s `@Nullable` result unchanged, and
	/// `ConstPoolReader.resolveMethodCallSite` null-checks it (resolved question 14).
	pub fn load_class_attribute<T: IJavaAttribute>(
		&self,
		reader: &mut DataReader,
		type_: &JavaAttrType<T>,
	) -> Option<Shared<T>> {
		reader.abs_pos(self.offsets.get_ref().get_attributes_offset());
		self.attributes_reader.load_one(self, reader, type_)
	}

	/// Java `public JavaClassReader getClsReader()`.
	pub fn get_cls_reader(&self) -> &JavaClassReader {
		&self.cls_reader
	}

	/// Java `public ClassOffsets getOffsets()`: a clone of the shared handle (13g).
	pub fn get_offsets(&self) -> Shared<ClassOffsets> {
		self.offsets.clone()
	}

	/// Java `public ConstPoolReader getConstPoolReader()`.
	pub fn get_const_pool_reader(&self) -> &ConstPoolReader {
		&self.const_pool_reader
	}

	/// Java `public AttributesReader getAttributesReader()`.
	pub fn get_attributes_reader(&self) -> &AttributesReader {
		&self.attributes_reader
	}

	/// Java `public String toString()`: `return getInputFileName();`.
	pub fn to_jstring(&self) -> JStr {
		self.get_input_file_name()
	}
}

impl IClassData for JavaClassData {
	/// Java `public IClassData copy()`: `return this;`.
	fn copy(&self) -> Shared<dyn IClassData> {
		self.this_ref.upgrade().upcast(|a| a as _)
	}

	/// Java `public String getInputFileName()`.
	fn get_input_file_name(&self) -> JStr {
		self.cls_reader.get_file_name().clone()
	}

	/// Java `public String getType()`.
	fn get_type(&self) -> JStr {
		let idx = self.data.abs_pos(self.offsets.get_ref().get_cls_type_offset()).read_u2();
		// JAVA: `constPoolReader.getClass(idx)` is `@Nullable` but a class entry always has a
		// name (resolved question 14a; same as `DataReader.readClassesList`).
		self.const_pool_reader
			.get_class(idx)
			.expect("NPE: JavaClassData.java:57: constPoolReader.getClass(idx)")
	}

	/// Java `public int getAccessFlags()`.
	fn get_access_flags(&self) -> i32 {
		self.data.abs_pos(self.offsets.get_ref().get_access_flags_offset()).read_u2()
	}

	/// Java `public int getInputFileOffset()`.
	fn get_input_file_offset(&self) -> i32 {
		self.offsets.get_ref().get_access_flags_offset()
	}

	/// Java `@Nullable public String getSuperType()`.
	fn get_super_type(&self) -> Option<JStr> {
		let idx = self.data.abs_pos(self.offsets.get_ref().get_super_type_offset()).read_u2();
		if idx == 0 {
			return None;
		}
		self.const_pool_reader.get_class(idx)
	}

	/// Java `public List<String> getInterfacesTypes()`.
	fn get_interfaces_types(&self) -> JList<JStr> {
		self.data.abs_pos(self.offsets.get_ref().get_interfaces_offset());
		self.data.read_classes_list(&self.const_pool_reader)
	}

	/// Java `public void visitFieldsAndMethods(ISeqConsumer<IFieldData> fieldsConsumer,
	/// ISeqConsumer<IMethodData> mthConsumer)`.
	///
	/// Java passes the same `field` / `method` object to every `accept`, mutated between calls;
	/// here the same `Shared` handle is passed (upcast, identity kept), with no guard held.
	fn visit_fields_and_methods(
		&self,
		fields_consumer: &mut dyn ISeqConsumer<Shared<dyn IFieldData>>,
		mth_consumer: &mut dyn ISeqConsumer<Shared<dyn IMethodData>>,
	) {
		let cls_idx = self.data.abs_pos(self.offsets.get_ref().get_cls_type_offset()).read_u2();
		let class_type: Option<JStr> = self.const_pool_reader.get_class(cls_idx);
		let mut reader = self.data.abs_pos(self.offsets.get_ref().get_fields_offset()).copy();
		let fields_count = reader.read_u2();
		fields_consumer.init(fields_count);
		if fields_count != 0 {
			let field = Shared::new(JavaFieldData::new());
			field.get().set_parent_class_type(class_type.clone());
			for _i in 0..fields_count {
				self.parse_field(&mut reader, &field);
				fields_consumer.accept(field.clone().upcast(|a| a as _));
			}
		}

		let methods_count = reader.read_u2();
		mth_consumer.init(methods_count);
		if methods_count != 0 {
			let mut method_ref = JavaMethodRef::new();
			method_ref.set_parent_class_type(class_type);
			// JAVA: `new JavaMethodData(this, methodRef)`.
			let method = Shared::new(JavaMethodData::new(self.this_ref.upgrade(), Shared::new(method_ref)));
			for i in 0..methods_count {
				self.parse_method(&mut reader, &method, i);
				mth_consumer.accept(method.clone().upcast(|a| a as _));
			}
		}
	}

	/// Java `public List<IJadxAttribute> getAttributes()`.
	fn get_attributes(&self) -> JList<AttrRef<dyn IJadxAttribute>> {
		// JAVA: `data.absPos(..)` then `attributesReader.loadAll(data)` on the shared reader: the
		// alias is the same handle (same position cell).
		let mut data = self.data.alias();
		data.abs_pos(self.offsets.get_ref().get_attributes_offset());
		let attributes: JavaAttrStorage = self.attributes_reader.load_all(self, &mut data);
		let size = attributes.size();
		if size == 0 {
			// JAVA: `Collections.emptyList()`.
			return JList::empty_list();
		}
		let mut list: JList<AttrRef<dyn IJadxAttribute>> = JList::with_capacity(size as usize);
		add_to_list_collection_t(&mut list, JavaAnnotationsAttr::merge(&attributes).map(|a| a.upcast(|a| a as _)));
		// JAVA: `JavaInnerClsAttr` / `JavaSignatureAttr` are the input-API attribute structs
		// themselves (type aliases), so the stored handles are upcast directly.
		add_to_list_collection_t(
			&mut list,
			attributes.get(&*java_attr_type::INNER_CLASSES).map(|a| a.upcast(|a| a as _)),
		);
		add_to_list_collection_t(
			&mut list,
			attributes.get(&*java_attr_type::SOURCE_FILE).map(|a| a.upcast(|a| a as _)),
		);
		add_to_list_collection_t(
			&mut list,
			attributes.get(&*java_attr_type::SIGNATURE).map(|a| a.upcast(|a| a as _)),
		);
		list
	}

	/// Java `public String getDisassembledCode()`.
	fn get_disassembled_code(&self) -> JStr {
		disasm_utils::get(&self.data.get_bytes()[..])
	}
}

jadx_core::java_to_string_no_cx!(JavaClassData);

impl fmt::Display for JavaClassData {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		fmt::Display::fmt(&self.to_jstring(), f)
	}
}
