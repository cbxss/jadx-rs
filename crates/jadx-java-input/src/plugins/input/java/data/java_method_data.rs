// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/JavaMethodData.java

use std::fmt;

use jadx_core::api::plugins::utils::utils::add_to_list_collection_t;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::i_code_reader::ICodeReader;
use jadx_input_api::api::plugins::input::data::i_method_data::IMethodData;
use jadx_input_api::api::plugins::input::data::i_method_ref::IMethodRef;
use jadx_java::java::{JList, JStr};
use jadx_java::shared::{AttrRef, Shared, SharedMut};

use crate::plugins::input::java::data::attributes::java_attr_storage::JavaAttrStorage;
use crate::plugins::input::java::data::attributes::java_attr_type;
use crate::plugins::input::java::data::attributes::types::java_annotation_default_attr;
use crate::plugins::input::java::data::attributes::types::java_annotations_attr::JavaAnnotationsAttr;
use crate::plugins::input::java::data::attributes::types::java_param_anns_attr::JavaParamAnnsAttr;
use crate::plugins::input::java::data::code::java_code_reader::JavaCodeReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;
use crate::plugins::input::java::data::java_method_ref::JavaMethodRef;

/// Java `public class JavaMethodData implements IMethodData`.
///
/// TYPES.tsv: scope `value`, equality `identity` (no `equals`/`hashCode`), so no `PartialEq`.
///
/// Fields per OWNERSHIP.tsv:1533-1536:
/// - `clsData`: Java passes `this` from `JavaClassData.visitFieldsAndMethods`
///   (`new JavaMethodData(this, methodRef)`) and `getCodeReader()` hands it on to every new
///   `JavaCodeReader`, which outlives this call (`Shared<dyn ICodeReader>`). So the field holds a
///   `Shared<JavaClassData>` handle (PORTING.md resolved question 13a/b: holders of the owner hold
///   `Shared<Owner>`).
/// - `methodRef`: one `JavaMethodRef` reused (reset + refilled) for every method of the class and
///   returned by identity from `getMethodRef()` (identity interface `IMethodRef`), so `Shared`.
/// - `attributes`: `null` until `setData` -> `Option<JavaAttrStorage>`.
pub struct JavaMethodData {
	cls_data: Shared<JavaClassData>,
	method_ref: Shared<JavaMethodRef>,
	access_flags: i32,
	attributes: Option<JavaAttrStorage>,
}

impl JavaMethodData {
	/// Java `public JavaMethodData(JavaClassData clsData, JavaMethodRef methodRef)`.
	pub fn new(cls_data: Shared<JavaClassData>, method_ref: Shared<JavaMethodRef>) -> JavaMethodData {
		JavaMethodData {
			cls_data,
			method_ref,
			access_flags: 0,
			attributes: None,
		}
	}

	/// Java `public void setData(int accessFlags, JavaAttrStorage attributes)`.
	pub fn set_data(&mut self, access_flags: i32, attributes: JavaAttrStorage) {
		self.access_flags = access_flags;
		self.attributes = Some(attributes);
	}

	/// Java `public JavaMethodRef getMethodRef()` with the concrete return type: a clone of the
	/// shared handle, for callers that keep or compare it.
	pub fn get_java_method_ref(&self) -> Shared<JavaMethodRef> {
		self.method_ref.clone()
	}

	/// Java `public JavaMethodRef getMethodRef()` with the concrete return type, for callers that
	/// mutate the shared ref in place (`JavaClassData.parseMethod`: `reset()`, `initUniqId`,
	/// `setName`, `setDescr`). Same shape as `DexMethodData::get_method_ref_mut`.
	pub fn get_method_ref_mut(&self) -> SharedMut<'_, JavaMethodRef> {
		self.method_ref.get()
	}

	/// Java read of the `attributes` field: `null` before `setData` is Java's NPE at the dereference.
	fn attributes(&self) -> &JavaAttrStorage {
		self.attributes
			.as_ref()
			.expect("NullPointerException: JavaMethodData.attributes is null")
	}

	/// Java `public String toString()`: `return getMethodRef().toString();`.
	pub fn to_jstring(&self) -> JStr {
		self.method_ref.get_ref().to_jstring()
	}
}

impl IMethodData for JavaMethodData {
	/// Java `public JavaMethodRef getMethodRef()` (covariant return), upcast to the interface view.
	fn get_method_ref(&self) -> Shared<dyn IMethodRef> {
		self.method_ref.clone().upcast(|a| a as _)
	}

	/// Java `public int getAccessFlags()`.
	fn get_access_flags(&self) -> i32 {
		self.access_flags
	}

	/// Java `public @Nullable ICodeReader getCodeReader()`.
	fn get_code_reader(&self) -> Option<Shared<dyn ICodeReader>> {
		// JAVA: `attributes.get(JavaAttrType.CODE)`; `JavaAttrType.CODE` is a `LazyLock` static of
		// `java_attr_type`, dereferenced so `get`'s `A` is inferred as `CodeAttr`. A null result
		// returns null (`?`).
		let code_attr = self.attributes().get(&*java_attr_type::CODE)?;
		let offset = code_attr.get_ref().get_offset();
		// JAVA: `new JavaCodeReader(clsData, codeAttr.getOffset())`: the class data handle is
		// aliased, as in Java.
		let reader = JavaCodeReader::new(self.cls_data.clone(), offset);
		Some(Shared::new(reader).upcast(|a| a as _))
	}

	/// Java `public String disassembleMethod()`: `return "";`.
	fn disassemble_method(&self) -> JStr {
		JStr::from("")
	}

	/// Java `public List<IJadxAttribute> getAttributes()`.
	fn get_attributes(&self) -> JList<AttrRef<dyn IJadxAttribute>> {
		let attributes = self.attributes();
		let size = attributes.size();
		if size == 0 {
			// JAVA: `Collections.emptyList()` -> immutable empty list.
			return JList::empty_list();
		}
		let mut list: JList<AttrRef<dyn IJadxAttribute>> = JList::with_capacity(size as usize);
		add_to_list_collection_t(
			&mut list,
			JavaAnnotationsAttr::merge(attributes).map(|a| a.upcast(|a| a as _)),
		);
		add_to_list_collection_t(
			&mut list,
			JavaParamAnnsAttr::merge(attributes).map(|a| a.upcast(|a| a as _)),
		);
		// JAVA: `JavaAnnotationDefaultAttr.convert(attributes)` (static -> module free function);
		// returns the stored handle itself (identity kept).
		add_to_list_collection_t(
			&mut list,
			java_annotation_default_attr::convert(attributes).map(|a| a.upcast(|a| a as _)),
		);
		// JAVA: `JavaSignatureAttr` / `JavaExceptionsAttr` / `JavaMethodParametersAttr` are the
		// input-API attribute structs themselves (type aliases), so the stored handles are upcast
		// to the input-API attribute view directly.
		add_to_list_collection_t(
			&mut list,
			attributes.get(&*java_attr_type::SIGNATURE).map(|a| a.upcast(|a| a as _)),
		);
		add_to_list_collection_t(
			&mut list,
			attributes.get(&*java_attr_type::EXCEPTIONS).map(|a| a.upcast(|a| a as _)),
		);
		add_to_list_collection_t(
			&mut list,
			attributes.get(&*java_attr_type::METHOD_PARAMETERS).map(|a| a.upcast(|a| a as _)),
		);
		list
	}
}

impl fmt::Display for JavaMethodData {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		fmt::Display::fmt(&self.to_jstring(), f)
	}
}
