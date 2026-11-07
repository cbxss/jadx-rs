// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/DexFieldData.java

use jadx_java::java::exceptions::NULL_POINTER_EXCEPTION;
use jadx_java::java::{JList, JStr, JStrBuilder};
use jadx_java::jthrow;
use jadx_java::shared::{AttrRef, Shared};

use jadx_core::api::plugins::utils::utils::add_to_list_collection_t;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;
use jadx_input_api::api::plugins::input::data::i_field_data::IFieldData;
use jadx_input_api::api::plugins::input::data::i_field_ref::IFieldRef;

use crate::plugins::input::dex::sections::annotations::annotations_parser::AnnotationsParser;
use crate::plugins::input::dex::sections::dex_annotations_convert;

/// Java `public class DexFieldData implements IFieldData` (TYPES.tsv: value scope, identity
/// equality; no `equals`/`hashCode`).
///
/// `annotationsParser`: OWNERSHIP.tsv says `Option<AnnotationsParser>`, but Java aliases it:
/// `DexClassData` passes its own parser here (`DexClassData.java:124`) and keeps using it
/// afterwards, and `getAttributes()` (a `&self` trait method) reads through it with a
/// state-mutating `readAnnotationList`. So it is held as `Option<Shared<AnnotationsParser>>`.
pub struct DexFieldData {
	annotations_parser: Option<Shared<AnnotationsParser>>,

	parent_class_type: Option<JStr>,
	/// Java field `type`; `type` is a Rust keyword.
	type_: Option<JStr>,
	name: Option<JStr>,
	access_flags: i32,
	annotations_offset: i32,
	const_value: Option<EncodedValue>,
}

impl DexFieldData {
	/// Java `public DexFieldData(@Nullable AnnotationsParser parser)`.
	pub fn new(parser: Option<Shared<AnnotationsParser>>) -> DexFieldData {
		DexFieldData {
			annotations_parser: parser,
			parent_class_type: None,
			type_: None,
			name: None,
			access_flags: 0,
			annotations_offset: 0,
			const_value: None,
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

	/// Java `public void setAnnotationsOffset(int annotationsOffset)`.
	pub fn set_annotations_offset(&mut self, annotations_offset: i32) {
		self.annotations_offset = annotations_offset;
	}

	/// Java `public void setConstValue(EncodedValue constValue)`.
	/// `Option`: `DexClassData.readFields` passes `null` when there is no static value.
	pub fn set_const_value(&mut self, const_value: Option<EncodedValue>) {
		self.const_value = const_value;
	}

	/// Java `private List<IAnnotation> getAnnotations()`.
	fn get_annotations(&self) -> JList<Shared<dyn IAnnotation>> {
		match &self.annotations_parser {
			None => jthrow!(NULL_POINTER_EXCEPTION, "Annotation parser not initialized"),
			Some(parser) => parser.get().read_annotation_list(self.annotations_offset),
		}
	}
}

jadx_java::java_object!(DexFieldData, "jadx.plugins.input.dex.sections.DexFieldData");

// Java getters (getParentClassType, getType, getName) and toString.
impl IFieldRef for DexFieldData {
	/// Java `public String getParentClassType()`. Panics where Java would return `null`
	/// (never in real code: callers set it first), as in `JadxFieldRef`.
	fn get_parent_class_type(&self) -> JStr {
		self.parent_class_type
			.clone()
			.expect("NullPointerException: DexFieldData.parentClassType is null")
	}

	/// Java `public String getName()`.
	fn get_name(&self) -> JStr {
		self.name.clone().expect("NullPointerException: DexFieldData.name is null")
	}

	/// Java `public String getType()`.
	fn get_type(&self) -> JStr {
		self.type_.clone().expect("NullPointerException: DexFieldData.type is null")
	}

	/// Java `return getParentClassType() + "->" + getName() + ":" + getType();`.
	/// The Java getters return the field as-is, so a `null` prints `"null"`: read the fields.
	fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		append_nullable(&mut sb, &self.parent_class_type);
		sb.append_str("->");
		append_nullable(&mut sb, &self.name);
		sb.append_str(":");
		append_nullable(&mut sb, &self.type_);
		sb.build()
	}
}

/// String concatenation of a possibly-null `String` (prints `"null"`).
fn append_nullable(sb: &mut JStrBuilder, s: &Option<JStr>) {
	match s {
		Some(s) => {
			sb.append(s);
		}
		None => {
			sb.append_str("null");
		}
	}
}

impl IFieldData for DexFieldData {
	/// Java `public int getAccessFlags()`.
	fn get_access_flags(&self) -> i32 {
		self.access_flags
	}

	/// Java `public List<IJadxAttribute> getAttributes()`.
	///
	/// `EncodedValue` is an immutable value type (OWNERSHIP.tsv `pinned-attr`, plain value), so it
	/// is wrapped in a fresh attribute handle when added.
	fn get_attributes(&self) -> JList<AttrRef<dyn IJadxAttribute>> {
		let mut list: JList<AttrRef<dyn IJadxAttribute>> = JList::with_capacity(2);
		add_to_list_collection_t(
			&mut list,
			self.const_value
				.clone()
				.map(|v| AttrRef::new(v).upcast(|a| a as _)),
		);
		dex_annotations_convert::for_field(&mut list, &self.get_annotations());
		list
	}
}
