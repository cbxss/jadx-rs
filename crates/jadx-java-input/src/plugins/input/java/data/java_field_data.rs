// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/JavaFieldData.java

use jadx_core::api::plugins::utils::utils::{add_to_list_collection_i_function, add_to_list_collection_t};
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::i_field_data::IFieldData;
use jadx_input_api::api::plugins::input::data::i_field_ref::IFieldRef;
use jadx_java::java::{JList, JStr, JStrBuilder};
use jadx_java::shared::AttrRef;

use crate::plugins::input::java::data::attributes::java_attr_storage::JavaAttrStorage;
use crate::plugins::input::java::data::attributes::java_attr_type;
use crate::plugins::input::java::data::attributes::types::java_annotations_attr::JavaAnnotationsAttr;

/// Java `public class JavaFieldData implements IFieldData`.
///
/// TYPES.tsv: scope `value`, equality `identity` (no `equals`/`hashCode`), so no `PartialEq`.
/// Fields per OWNERSHIP.tsv:1528-1532: every reference field is null until its setter runs
/// (`Option`); `attributes` stays null for field refs built from the constant pool.
pub struct JavaFieldData {
	name: Option<JStr>,
	parent_class_type: Option<JStr>,
	/// Java field `type`; `type` is a Rust keyword.
	type_: Option<JStr>,
	access_flags: i32,
	attributes: Option<JavaAttrStorage>,
}

impl JavaFieldData {
	/// Java implicit `public JavaFieldData()`: fields at their defaults (`null` / `0`).
	pub fn new() -> JavaFieldData {
		JavaFieldData {
			name: None,
			parent_class_type: None,
			type_: None,
			access_flags: 0,
			attributes: None,
		}
	}

	/// Java `public void setParentClassType(String parentClassType)`.
	pub fn set_parent_class_type(&mut self, parent_class_type: Option<JStr>) {
		self.parent_class_type = parent_class_type;
	}

	/// Java `public void setType(String type)`.
	pub fn set_type(&mut self, type_: Option<JStr>) {
		self.type_ = type_;
	}

	/// Java `public void setName(String name)`.
	pub fn set_name(&mut self, name: Option<JStr>) {
		self.name = name;
	}

	/// Java `public void setAccessFlags(int accessFlags)`.
	pub fn set_access_flags(&mut self, access_flags: i32) {
		self.access_flags = access_flags;
	}

	/// Java `public void setAttributes(JavaAttrStorage attributes)`.
	pub fn set_attributes(&mut self, attributes: Option<JavaAttrStorage>) {
		self.attributes = attributes;
	}
}

impl Default for JavaFieldData {
	fn default() -> Self {
		JavaFieldData::new()
	}
}

jadx_java::java_object!(JavaFieldData, "jadx.plugins.input.java.data.JavaFieldData");

impl IFieldRef for JavaFieldData {
	/// Java `public String getParentClassType()`. Panics where Java would return `null` (see the
	/// `IFieldRef` trait doc: callers always set it first).
	fn get_parent_class_type(&self) -> JStr {
		self.parent_class_type
			.clone()
			.expect("NullPointerException: JavaFieldData.parentClassType is null")
	}

	/// Java `public String getName()`.
	fn get_name(&self) -> JStr {
		self.name.clone().expect("NullPointerException: JavaFieldData.name is null")
	}

	/// Java `public String getType()`.
	fn get_type(&self) -> JStr {
		self.type_.clone().expect("NullPointerException: JavaFieldData.type is null")
	}

	/// Java `public String toString()`: `parentClassType + "->" + name + ":" + type`.
	// JAVA: string concatenation of the fields; a null field prints "null".
	fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_nullable(self.parent_class_type.as_ref());
		sb.append_str("->");
		sb.append_nullable(self.name.as_ref());
		sb.append_str(":");
		sb.append_nullable(self.type_.as_ref());
		sb.build()
	}
}

impl IFieldData for JavaFieldData {
	/// Java `public int getAccessFlags()`.
	fn get_access_flags(&self) -> i32 {
		self.access_flags
	}

	/// Java `public List<IJadxAttribute> getAttributes()`.
	fn get_attributes(&self) -> JList<AttrRef<dyn IJadxAttribute>> {
		// JAVA: `attributes.size()` on a null `attributes` throws NPE.
		let attributes = self
			.attributes
			.as_ref()
			.expect("NullPointerException: JavaFieldData.attributes is null");
		let size = attributes.size();
		if size == 0 {
			// JAVA: `Collections.emptyList()` -> immutable empty list (IFieldData trait doc).
			return JList::empty_list();
		}
		let mut list: JList<AttrRef<dyn IJadxAttribute>> = JList::with_capacity(size as usize);
		add_to_list_collection_t(
			&mut list,
			JavaAnnotationsAttr::merge(attributes).map(|a| a.upcast(|a| a as _)),
		);
		// JAVA: `Utils.addToList(list, attributes.get(JavaAttrType.CONST_VALUE), ConstValueAttr::getValue)`.
		// The `EncodedValue` is an immutable value (OWNERSHIP.tsv), wrapped in a fresh attribute
		// handle as `DexFieldData.getAttributes` does; `getValue` never returns null here.
		// `JavaAttrType.CONST_VALUE` is a `LazyLock` static of `java_attr_type`.
		add_to_list_collection_i_function(&mut list, attributes.get(&*java_attr_type::CONST_VALUE), |attr| {
			Some(AttrRef::new(attr.get().get_value().clone()).upcast(|a| a as _))
		});
		// JAVA: `JavaSignatureAttr` is `SignatureAttr` itself (java_signature_attr.rs), so the same
		// handle is upcast to the input-API attribute view.
		add_to_list_collection_t(
			&mut list,
			attributes.get(&*java_attr_type::SIGNATURE).map(|a| a.upcast(|a| a as _)),
		);
		list
	}
}
