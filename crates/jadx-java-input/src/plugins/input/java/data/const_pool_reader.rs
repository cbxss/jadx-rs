// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/ConstPoolReader.java

use std::sync::{Arc, Weak};

use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::i_call_site::ICallSite;
use jadx_input_api::api::plugins::input::data::i_field_ref::IFieldRef;
use jadx_input_api::api::plugins::input::data::i_method_handle::IMethodHandle;
use jadx_input_api::api::plugins::input::data::i_method_ref::IMethodRef;
use jadx_input_api::api::plugins::input::data::impl_::call_site::CallSite;
use jadx_input_api::api::plugins::input::data::impl_::field_ref_handle::FieldRefHandle;
use jadx_input_api::api::plugins::input::data::impl_::method_ref_handle::MethodRefHandle;
use jadx_input_api::api::plugins::input::data::method_handle_type::MethodHandleType;
use jadx_java::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::jthrow;
use jadx_java::shared::Shared;

use crate::plugins::input::java::data::attributes::i_java_attribute::IJavaAttribute;
use crate::plugins::input::java::data::attributes::java_attr_type::JavaAttrType;
use crate::plugins::input::java::data::class_offsets::ClassOffsets;
use crate::plugins::input::java::data::constant_type::ConstantType;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::{JavaClassData, JavaClassDataInner};
use crate::plugins::input::java::data::java_field_data::JavaFieldData;
use crate::plugins::input::java::data::java_method_ref::JavaMethodRef;
use crate::plugins::input::java::java_class_reader::JavaClassReader;
use crate::plugins::input::java::utils::descriptor_parser;
use crate::plugins::input::java::utils::java_class_parse_exception;
use crate::plugins::input::java::utils::modified_utf8_decoder;

/// Java `public class ConstPoolReader`.
///
/// `clsData` is the owning `JavaClassData` (passed as `this` from its constructor): a weak
/// back-reference (PORTING.md resolved question 13b). `data` is this reader's own `DataReader`
/// (`data.copy()` in Java), moved by every lookup through `&self`.
pub struct ConstPoolReader {
	cls_reader: Arc<JavaClassReader>,
	cls_data: Weak<JavaClassDataInner>,
	data: DataReader,
	offsets: Arc<ClassOffsets>,
}

impl ConstPoolReader {
	/// Java `public ConstPoolReader(JavaClassReader clsReader, JavaClassData javaClassData,
	/// DataReader data, ClassOffsets offsets)`.
	pub fn new(
		cls_reader: Arc<JavaClassReader>,
		java_class_data: Weak<JavaClassDataInner>,
		data: DataReader,
		offsets: Arc<ClassOffsets>,
	) -> ConstPoolReader {
		ConstPoolReader { cls_reader, cls_data: java_class_data, data, offsets }
	}

	/// Java `@Nullable public String getClass(int idx)`: never returns null (`fixType` dereferences
	/// the name), so the result is not `Option` (PORTING.md resolved question 14a).
	pub fn get_class(&self, idx: i32) -> JStr {
		self.jump_to_data(idx);
		let name_idx = self.data.read_u2();
		let name = self.get_utf8(name_idx).expect("NPE: ConstPoolReader.fixType(null)");
		self.fix_type(name)
	}

	/// Java `public IFieldRef getFieldRef(int idx)`.
	pub fn get_field_ref(&self, idx: i32) -> Shared<dyn IFieldRef> {
		self.jump_to_data(idx);
		let cls_idx = self.data.read_u2();
		let name_type_idx = self.data.read_u2();
		self.jump_to_data(name_type_idx);
		let name_idx = self.data.read_u2();
		let type_idx = self.data.read_u2();

		let mut field_data = JavaFieldData::new();
		field_data.set_parent_class_type(Some(self.get_class(cls_idx)));
		field_data.set_name(self.get_utf8(name_idx));
		field_data.set_type(self.get_utf8(type_idx));
		Shared::new(field_data).upcast(|a| a as _)
	}

	/// Java `public String getFieldType(int idx)`.
	pub fn get_field_type(&self, idx: i32) -> Option<JStr> {
		self.jump_to_data(idx);
		self.data.skip(2);
		let name_type_idx = self.data.read_u2();
		self.jump_to_data(name_type_idx);
		self.data.skip(2);
		let type_idx = self.data.read_u2();
		self.get_utf8(type_idx)
	}

	/// Java `public IMethodRef getMethodRef(int idx)`.
	pub fn get_method_ref(&self, idx: i32) -> Shared<JavaMethodRef> {
		self.jump_to_data(idx);
		let cls_idx = self.data.read_u2();
		let name_type_idx = self.data.read_u2();
		self.jump_to_data(name_type_idx);
		let name_idx = self.data.read_u2();
		let desc_idx = self.data.read_u2();

		let mut mth_ref = JavaMethodRef::new();
		mth_ref.init_uniq_id(&self.cls_reader, idx, true);
		mth_ref.set_parent_class_type(Some(self.get_class(cls_idx)));
		mth_ref.set_name(self.get_utf8(name_idx));
		mth_ref.set_descr(self.get_utf8(desc_idx));
		Shared::new(mth_ref)
	}

	/// Java `public ICallSite getCallSite(int idx)`.
	pub fn get_call_site(&self, idx: i32) -> Shared<CallSite> {
		let const_type = self.jump_to_const(idx);
		match const_type {
			ConstantType::INVOKE_DYNAMIC => {
				let bootstrap_mth_idx = self.data.read_u2();
				let name_and_type_idx = self.data.read_u2();
				self.jump_to_data(name_and_type_idx);
				let name_idx = self.data.read_u2();
				let desc_idx = self.data.read_u2();
				Shared::new(self.resolve_method_call_site(bootstrap_mth_idx, name_idx, desc_idx))
			}
			ConstantType::DYNAMIC => java_class_parse_exception::throw_new("Field call site not yet implemented"),
			_ => java_class_parse_exception::throw_new(format!(
				"Unexpected tag type for call site: {}",
				const_type.name()
			)),
		}
	}

	/// Java `private CallSite resolveMethodCallSite(int bootstrapMthIdx, int nameIdx, int descIdx)`.
	fn resolve_method_call_site(&self, bootstrap_mth_idx: i32, name_idx: i32, desc_idx: i32) -> CallSite {
		let cls_data = JavaClassData::from_weak(&self.cls_data);
		let bootstrap_methods_attr = cls_data.load_class_attribute(&self.data, JavaAttrType::BOOTSTRAP_METHODS);
		let bootstrap_methods_attr = match bootstrap_methods_attr {
			None => java_class_parse_exception::throw_new("Unexpected missing BootstrapMethods attribute"),
			Some(IJavaAttribute::JavaBootstrapMethodsAttr(a)) => a,
			Some(_) => panic!("ClassCastException: BOOTSTRAP_METHODS is not JavaBootstrapMethodsAttr"),
		};
		let raw_bootstrap_method = &bootstrap_methods_attr.get_list()[bootstrap_mth_idx as usize];

		let mut values: Vec<EncodedValue> = Vec::with_capacity(6);
		values.push(EncodedValue::new(
			EncodedType::ENCODED_METHOD_HANDLE,
			EncodedVal::MethodHandle(self.get_method_handle(raw_bootstrap_method.get_method_handle_idx())),
		));
		values.push(EncodedValue::new(EncodedType::ENCODED_STRING, string_val(self.get_utf8(name_idx))));
		let desc = self.get_utf8(desc_idx).expect("NPE: method type descriptor");
		values.push(EncodedValue::new(
			EncodedType::ENCODED_METHOD_TYPE,
			EncodedVal::MethodType(Box::new(descriptor_parser::parse_to_method_proto(&desc))),
		));
		for &arg_const_idx in raw_bootstrap_method.get_args() {
			values.push(self.read_as_encoded_value(arg_const_idx));
		}
		CallSite::new(values)
	}

	/// Java `private IMethodHandle getMethodHandle(int idx)`.
	fn get_method_handle(&self, idx: i32) -> Shared<dyn IMethodHandle> {
		self.jump_to_data(idx);
		let kind = self.data.read_u1();
		let ref_idx = self.data.read_u2();
		let handle_type = self.convert_method_handle_kind(kind);
		if handle_type.is_field() {
			return Shared::new(FieldRefHandle::new(handle_type, self.get_field_ref(ref_idx))).upcast(|a| a as _);
		}
		let mth_ref: Shared<dyn IMethodRef> = self.get_method_ref(ref_idx).upcast(|a| a as _);
		Shared::new(MethodRefHandle::new(handle_type, Some(mth_ref))).upcast(|a| a as _)
	}

	/// Java `private MethodHandleType convertMethodHandleKind(int kind)`.
	fn convert_method_handle_kind(&self, kind: i32) -> MethodHandleType {
		match kind {
			1 => MethodHandleType::STATIC_PUT,
			2 => MethodHandleType::STATIC_GET,
			3 => MethodHandleType::INSTANCE_PUT,
			4 => MethodHandleType::INSTANCE_GET,
			5 => MethodHandleType::INVOKE_INSTANCE,
			6 => MethodHandleType::INVOKE_STATIC,
			7 => MethodHandleType::INVOKE_DIRECT,
			8 => MethodHandleType::INVOKE_CONSTRUCTOR,
			9 => MethodHandleType::INVOKE_INTERFACE,
			_ => jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Unknown method handle type: {}", kind),
		}
	}

	/// Java `public String getUtf8(int idx)` (null for index 0).
	pub fn get_utf8(&self, idx: i32) -> Option<JStr> {
		if idx == 0 {
			return None;
		}
		self.jump_to_data(idx);
		Some(self.read_string())
	}

	/// Java `public ConstantType jumpToConst(int idx)`.
	pub fn jump_to_const(&self, idx: i32) -> ConstantType {
		self.jump_to_tag(idx);
		ConstantType::get_type_by_tag(self.data.read_u1())
	}

	/// Java `public String readString()`.
	pub fn read_string(&self) -> JStr {
		let len = self.data.read_u2();
		let bytes = self.data.read_bytes(len);
		self.parse_string(&bytes)
	}

	/// Java `public int readU2()`.
	pub fn read_u2(&self) -> i32 {
		self.data.read_u2()
	}

	/// Java `public int readU4()`.
	pub fn read_u4(&self) -> i32 {
		self.data.read_u4()
	}

	/// Java `public long readU8()`.
	pub fn read_u8(&self) -> i64 {
		self.data.read_u8()
	}

	/// Java `public int getInt(int idx)`.
	pub fn get_int(&self, idx: i32) -> i32 {
		self.jump_to_data(idx);
		self.data.read_s4()
	}

	/// Java `public long getLong(int idx)`.
	pub fn get_long(&self, idx: i32) -> i64 {
		self.jump_to_data(idx);
		self.data.read_s8()
	}

	/// Java `public double getDouble(int idx)`.
	pub fn get_double(&self, idx: i32) -> f64 {
		self.jump_to_data(idx);
		f64::from_bits(self.data.read_u8() as u64)
	}

	/// Java `public float getFloat(int idx)`.
	pub fn get_float(&self, idx: i32) -> f32 {
		self.jump_to_data(idx);
		f32::from_bits(self.data.read_u4() as u32)
	}

	/// Java `public EncodedValue readAsEncodedValue(int idx)`.
	pub fn read_as_encoded_value(&self, idx: i32) -> EncodedValue {
		let constant_type = self.jump_to_const(idx);
		match constant_type {
			ConstantType::UTF8 => EncodedValue::new(EncodedType::ENCODED_STRING, EncodedVal::String(self.read_string())),
			ConstantType::STRING => {
				let str_idx = self.read_u2();
				EncodedValue::new(EncodedType::ENCODED_STRING, string_val(self.get_utf8(str_idx)))
			}
			ConstantType::INTEGER => EncodedValue::new(EncodedType::ENCODED_INT, EncodedVal::Int(self.data.read_s4())),
			ConstantType::FLOAT => EncodedValue::new(
				EncodedType::ENCODED_FLOAT,
				EncodedVal::Float(f32::from_bits(self.data.read_u4() as u32)),
			),
			ConstantType::LONG => EncodedValue::new(EncodedType::ENCODED_LONG, EncodedVal::Long(self.data.read_s8())),
			ConstantType::DOUBLE => EncodedValue::new(
				EncodedType::ENCODED_DOUBLE,
				EncodedVal::Double(f64::from_bits(self.data.read_u8() as u64)),
			),
			ConstantType::CLASS => EncodedValue::new(EncodedType::ENCODED_TYPE, EncodedVal::Type(self.get_class(idx))),
			ConstantType::METHOD_TYPE => {
				let desc_idx = self.read_u2();
				let desc = self.get_utf8(desc_idx).expect("NPE: method type descriptor");
				EncodedValue::new(
					EncodedType::ENCODED_METHOD_TYPE,
					EncodedVal::MethodType(Box::new(descriptor_parser::parse_to_method_proto(&desc))),
				)
			}
			ConstantType::METHOD_HANDLE => EncodedValue::new(
				EncodedType::ENCODED_METHOD_HANDLE,
				EncodedVal::MethodHandle(self.get_method_handle(idx)),
			),

			_ => java_class_parse_exception::throw_new(format!(
				"Can't encode constant {} as encoded value",
				constant_type.name()
			)),
		}
	}

	/// Java `@NotNull private String parseString(byte[] bytes)`.
	fn parse_string(&self, bytes: &[i8]) -> JStr {
		modified_utf8_decoder::decode_string(bytes)
	}

	/// Java `private String fixType(String clsName)`.
	fn fix_type(&self, cls_name: JStr) -> JStr {
		let c = cls_name.char_at(0);
		if c == '[' as u16 {
			return cls_name;
		}
		if c == 'L' as u16 || c == 'T' as u16 {
			if cls_name.ends_with(&JStr::from(";")) {
				return cls_name;
			}
		}
		let mut sb = JStrBuilder::new();
		sb.append_char('L' as u16).append(&cls_name).append_char(';' as u16);
		sb.build()
	}

	/// Java `private void jumpToData(int idx)`.
	fn jump_to_data(&self, idx: i32) {
		self.data.abs_pos(self.offsets.get_offset_of_const_entry(idx));
	}

	/// Java `private void jumpToTag(int idx)`.
	fn jump_to_tag(&self, idx: i32) {
		self.data.abs_pos(self.offsets.get_offset_of_const_entry(idx) - 1);
	}
}

/// A Java `String` stored as an `EncodedValue` value (`null` -> `EncodedVal::Null`).
fn string_val(s: Option<JStr>) -> EncodedVal {
	match s {
		Some(s) => EncodedVal::String(s),
		None => EncodedVal::Null,
	}
}
