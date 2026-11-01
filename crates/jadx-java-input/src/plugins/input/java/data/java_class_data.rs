// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/JavaClassData.java

use std::sync::{Arc, Weak};

use jadx_core::api::plugins::utils::utils;
use jadx_input_api::api::plugins::input::data::access_flags;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::i_class_data::IClassData;
use jadx_input_api::api::plugins::input::data::i_field_data::IFieldData;
use jadx_input_api::api::plugins::input::data::i_method_data::IMethodData;
use jadx_input_api::api::plugins::input::data::i_seq_consumer::ISeqConsumer;
use jadx_java::java::{JList, JStr};
use jadx_java::shared::{AttrRef, Shared};

use crate::plugins::input::java::data::attributes::attributes_reader::AttributesReader;
use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::java_attr_storage::JavaAttrStorage;
use crate::plugins::input::java::data::attributes::java_attr_type::JavaAttrType;
use crate::plugins::input::java::data::attributes::types::java_annotations_attr;
use crate::plugins::input::java::data::class_offsets::ClassOffsets;
use crate::plugins::input::java::data::const_pool_reader::ConstPoolReader;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_field_data::JavaFieldData;
use crate::plugins::input::java::data::java_method_data::JavaMethodData;
use crate::plugins::input::java::data::java_method_ref::JavaMethodRef;
use crate::plugins::input::java::java_class_reader::JavaClassReader;
use crate::plugins::input::java::utils::disasm_utils;

/// The fields of Java `JavaClassData`. Its constructor passes `this` to `ConstPoolReader` and
/// `AttributesReader` (both keep it), so the object lives in an `Arc` built with
/// `Arc::new_cyclic` and those parts hold a `Weak` back-reference (PORTING.md resolved
/// question 13b).
pub struct JavaClassDataInner {
	cls_reader: Arc<JavaClassReader>,
	data: DataReader,
	offsets: Arc<ClassOffsets>,
	const_pool_reader: ConstPoolReader,
	attributes_reader: AttributesReader,
}

/// Java `public class JavaClassData implements IClassData`.
///
/// A handle to one Java object: Rust `Clone` copies the Java reference (the method data, code
/// readers and decode state keep the class data they were created from).
#[derive(Clone)]
pub struct JavaClassData {
	inner: Arc<JavaClassDataInner>,
}

jadx_java::java_object!(JavaClassData, "jadx.plugins.input.java.data.JavaClassData");

impl JavaClassData {
	/// Java `public JavaClassData(JavaClassReader clsReader)`.
	pub fn new(cls_reader: Arc<JavaClassReader>) -> JavaClassData {
		let inner = Arc::new_cyclic(|this: &Weak<JavaClassDataInner>| {
			let data = DataReader::new(cls_reader.get_data().clone());
			let offsets = Arc::new(ClassOffsets::new(&data));
			let const_pool_reader = ConstPoolReader::new(cls_reader.clone(), this.clone(), data.copy(), offsets.clone());
			let attributes_reader = AttributesReader::new(this.clone());
			JavaClassDataInner { cls_reader, data, offsets, const_pool_reader, attributes_reader }
		});
		JavaClassData { inner }
	}

	/// Upgrade of a part's back-reference to its owner (never dangling: the owner outlives its parts).
	pub fn from_weak(this: &Weak<JavaClassDataInner>) -> JavaClassData {
		JavaClassData { inner: this.upgrade().expect("NPE: JavaClassData back-reference") }
	}

	/// Java `private void parseField(DataReader reader, JavaFieldData field)`.
	fn parse_field(&self, reader: &DataReader, field: &mut JavaFieldData) {
		let access_flags = reader.read_u2();
		let name_idx = reader.read_u2();
		let type_idx = reader.read_u2();
		let attributes = self.inner.attributes_reader.load_all(reader);

		let const_pool_reader = &self.inner.const_pool_reader;
		field.set_access_flags(access_flags);
		field.set_name(const_pool_reader.get_utf8(name_idx));
		field.set_type(const_pool_reader.get_utf8(type_idx));
		field.set_attributes(attributes);
	}

	/// Java `private void parseMethod(DataReader reader, JavaMethodData method, int id)`.
	fn parse_method(&self, reader: &DataReader, method: &mut JavaMethodData, id: i32) {
		let mut access_flags = reader.read_u2();
		let name_idx = reader.read_u2();
		let descriptor_idx = reader.read_u2();
		let attributes = self.inner.attributes_reader.load_all(reader);

		let const_pool_reader = &self.inner.const_pool_reader;
		let is_constructor;
		{
			let method_ref = method.get_method_ref_handle();
			let mut method_ref = method_ref.get();
			method_ref.reset();
			method_ref.init_uniq_id(&self.inner.cls_reader, id, false);
			method_ref.set_name(const_pool_reader.get_utf8(name_idx));
			method_ref.set_descr(const_pool_reader.get_utf8(descriptor_idx));
			// JAVA: methodRef.getName().equals("<init>")
			is_constructor = *method_ref.get_name().expect("NPE: JavaMethodRef.name") == JStr::from("<init>");
		}

		if is_constructor {
			access_flags |= access_flags::CONSTRUCTOR; // java bytecode don't use that flag
		}

		method.set_data(access_flags, attributes);
	}

	/// Java `public DataReader getData()`.
	pub fn get_data(&self) -> &DataReader {
		&self.inner.data
	}

	/// Java `public <T extends IJavaAttribute> T loadClassAttribute(DataReader reader, JavaAttrType<T> type)`.
	/// The typed cast is done by the caller.
	pub fn load_class_attribute(&self, reader: &DataReader, type_: JavaAttrType) -> Option<IJavaAttribute> {
		reader.abs_pos(self.inner.offsets.get_attributes_offset());
		self.inner.attributes_reader.load_one(reader, type_)
	}

	/// Java `public JavaClassReader getClsReader()`.
	pub fn get_cls_reader(&self) -> &Arc<JavaClassReader> {
		&self.inner.cls_reader
	}

	/// Java `public ClassOffsets getOffsets()`.
	pub fn get_offsets(&self) -> &ClassOffsets {
		&self.inner.offsets
	}

	/// Java `public ConstPoolReader getConstPoolReader()`.
	pub fn get_const_pool_reader(&self) -> &ConstPoolReader {
		&self.inner.const_pool_reader
	}

	/// Java `public AttributesReader getAttributesReader()`.
	pub fn get_attributes_reader(&self) -> &AttributesReader {
		&self.inner.attributes_reader
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_input_file_name()
	}
}

impl IClassData for JavaClassData {
	/// Java `public int getInputFileOffset()`.
	fn get_input_file_offset(&self) -> i32 {
		self.inner.offsets.get_access_flags_offset()
	}

	/// Java `public IClassData copy()`: `return this;` -- the new handle aliases the same object.
	fn copy(&self) -> Shared<dyn IClassData> {
		Shared::new(self.clone()).upcast(|a| a as _)
	}

	/// Java `public int getAccessFlags()`.
	fn get_access_flags(&self) -> i32 {
		self.inner.data.abs_pos(self.inner.offsets.get_access_flags_offset()).read_u2()
	}

	/// Java `public String getType()`.
	fn get_type(&self) -> JStr {
		let idx = self.inner.data.abs_pos(self.inner.offsets.get_cls_type_offset()).read_u2();
		self.inner.const_pool_reader.get_class(idx)
	}

	/// Java `@Nullable public String getSuperType()`.
	fn get_super_type(&self) -> Option<JStr> {
		let idx = self.inner.data.abs_pos(self.inner.offsets.get_super_type_offset()).read_u2();
		if idx == 0 {
			return None;
		}
		Some(self.inner.const_pool_reader.get_class(idx))
	}

	/// Java `public List<String> getInterfacesTypes()`.
	fn get_interfaces_types(&self) -> JList<JStr> {
		self.inner.data.abs_pos(self.inner.offsets.get_interfaces_offset());
		self.inner.data.read_classes_list(&self.inner.const_pool_reader)
	}

	/// Java `public String getInputFileName()`.
	fn get_input_file_name(&self) -> JStr {
		self.inner.cls_reader.get_file_name().clone()
	}

	/// Java `public void visitFieldsAndMethods(ISeqConsumer<IFieldData> fieldsConsumer,
	/// ISeqConsumer<IMethodData> mthConsumer)`.
	///
	/// Java passes one reused `JavaFieldData` / `JavaMethodData` object to every `accept`,
	/// mutated between calls; here the same `Shared` handle is passed (identity kept).
	fn visit_fields_and_methods(
		&self,
		fields_consumer: &mut dyn ISeqConsumer<Shared<dyn IFieldData>>,
		mth_consumer: &mut dyn ISeqConsumer<Shared<dyn IMethodData>>,
	) {
		let cls_idx = self.inner.data.abs_pos(self.inner.offsets.get_cls_type_offset()).read_u2();
		let class_type = self.inner.const_pool_reader.get_class(cls_idx);
		let reader = self.inner.data.abs_pos(self.inner.offsets.get_fields_offset()).copy();
		let fields_count = reader.read_u2();
		fields_consumer.init(fields_count);
		if fields_count != 0 {
			let field = Shared::new(JavaFieldData::new());
			field.get().set_parent_class_type(Some(class_type.clone()));
			for _ in 0..fields_count {
				self.parse_field(&reader, &mut field.get());
				fields_consumer.accept(field.clone().upcast(|a| a as _));
			}
		}

		let methods_count = reader.read_u2();
		mth_consumer.init(methods_count);
		if methods_count != 0 {
			let mut method_ref = JavaMethodRef::new();
			method_ref.set_parent_class_type(Some(class_type));
			let method = Shared::new(JavaMethodData::new(self.clone(), Shared::new(method_ref)));
			for i in 0..methods_count {
				self.parse_method(&reader, &mut method.get(), i);
				mth_consumer.accept(method.clone().upcast(|a| a as _));
			}
		}
	}

	/// Java `public List<IJadxAttribute> getAttributes()`.
	fn get_attributes(&self) -> JList<AttrRef<dyn IJadxAttribute>> {
		self.inner.data.abs_pos(self.inner.offsets.get_attributes_offset());
		let attributes = self.inner.attributes_reader.load_all(&self.inner.data);
		let size = attributes.size();
		if size == 0 {
			return JList::empty_list();
		}
		let mut list: JList<AttrRef<dyn IJadxAttribute>> = JList::with_capacity(size as usize);
		utils::add_to_list_collection_t(&mut list, java_annotations_attr::merge(&attributes).map(|a| a.upcast(|a| a as _)));
		let inner_classes = match attributes.get(JavaAttrType::INNER_CLASSES) {
			None => None,
			Some(IJavaAttribute::JavaInnerClsAttr(a)) => Some(a.clone().upcast(|a| a as _)),
			Some(_) => panic!("ClassCastException: INNER_CLASSES is not JavaInnerClsAttr"),
		};
		utils::add_to_list_collection_t(&mut list, inner_classes);
		let source_file = match attributes.get(JavaAttrType::SOURCE_FILE) {
			None => None,
			Some(IJavaAttribute::JavaSourceFileAttr(a)) => Some(a.clone().upcast(|a| a as _)),
			Some(_) => panic!("ClassCastException: SOURCE_FILE is not JavaSourceFileAttr"),
		};
		utils::add_to_list_collection_t(&mut list, source_file);
		let signature = match attributes.get(JavaAttrType::SIGNATURE) {
			None => None,
			Some(IJavaAttribute::JavaSignatureAttr(a)) => Some(a.clone().upcast(|a| a as _)),
			Some(_) => panic!("ClassCastException: SIGNATURE is not JavaSignatureAttr"),
		};
		utils::add_to_list_collection_t(&mut list, signature);
		list
	}

	/// Java `public String getDisassembledCode()`.
	fn get_disassembled_code(&self) -> JStr {
		disasm_utils::get(self.inner.data.get_bytes())
	}
}
