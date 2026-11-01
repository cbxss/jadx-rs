// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/data/ConstPoolReader.java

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
use jadx_java::java::exceptions::{self, ILLEGAL_ARGUMENT_EXCEPTION};
use jadx_java::java::{JStr, JStrBuilder};
use jadx_java::jthrow;
use jadx_java::shared::{Shared, WeakShared};

use crate::plugins::input::java::data::attributes::java_attr_type;
use crate::plugins::input::java::data::class_offsets::ClassOffsets;
use crate::plugins::input::java::data::constant_type::ConstantType;
use crate::plugins::input::java::data::data_reader::DataReader;
use crate::plugins::input::java::data::java_class_data::JavaClassData;
use crate::plugins::input::java::data::java_field_data::JavaFieldData;
use crate::plugins::input::java::data::java_method_ref::JavaMethodRef;
use crate::plugins::input::java::java_class_reader::JavaClassReader;
use crate::plugins::input::java::utils::descriptor_parser;
use crate::plugins::input::java::utils::java_class_parse_exception;
use crate::plugins::input::java::utils::modified_utf8_decoder;

/// Java `public class ConstPoolReader` (TYPES.tsv scope `value`, equality `identity`).
///
/// Fields per OWNERSHIP.tsv:1515-1518, all `final`:
/// - `clsReader: JavaClassReader` (value; `JavaClassReader: Clone`, its fields are never written).
/// - `clsData`: the `JavaClassData` that owns this reader (`this` passed from its constructor) →
///   back-reference `WeakShared<JavaClassData>` (PORTING.md resolved question 13); the owner is
///   built with `Shared::new_cyclic`.
/// - `data: DataReader` (value; `DataReader` is a handle, Java passes `data.copy()` so this reader
///   has its own position).
/// - `offsets: Shared<ClassOffsets>`: the handle shared with the owning `JavaClassData` (13g).
pub struct ConstPoolReader {
	cls_reader: JavaClassReader,
	cls_data: WeakShared<JavaClassData>,
	data: DataReader,
	offsets: Shared<ClassOffsets>,
}

impl ConstPoolReader {
	/// Java `public ConstPoolReader(JavaClassReader clsReader, JavaClassData javaClassData,
	/// DataReader data, ClassOffsets offsets)`.
	pub fn new(
		cls_reader: JavaClassReader,
		java_class_data: WeakShared<JavaClassData>,
		data: DataReader,
		offsets: Shared<ClassOffsets>,
	) -> ConstPoolReader {
		ConstPoolReader { cls_reader, cls_data: java_class_data, data, offsets }
	}

	/// Java `@Nullable public String getClass(int idx)`.
	// JAVA: `@Nullable` (so `Option`, resolved question 14) but never returns null: `fixType`
	// dereferences the name, so a null utf8 throws NPE there (14a).
	pub fn get_class(&self, idx: i32) -> Option<JStr> {
		self.jump_to_data(idx);
		let name_idx = self.data.read_u2();
		let name = self.get_utf8(name_idx).expect("NPE: ConstPoolReader.java:44: fixType(getUtf8(nameIdx))");
		Some(self.fix_type(&name))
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
		field_data.set_parent_class_type(self.get_class(cls_idx));
		field_data.set_name(self.get_utf8(name_idx));
		field_data.set_type(self.get_utf8(type_idx));
		Shared::new(field_data).upcast(|a| a as _)
	}

	/// Java `public String getFieldType(int idx)`: returns `getUtf8` unchanged (nullable).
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
	pub fn get_method_ref(&self, idx: i32) -> Shared<dyn IMethodRef> {
		self.jump_to_data(idx);
		let cls_idx = self.data.read_u2();
		let name_type_idx = self.data.read_u2();
		self.jump_to_data(name_type_idx);
		let name_idx = self.data.read_u2();
		let desc_idx = self.data.read_u2();

		let mut mth_ref = JavaMethodRef::new();
		mth_ref.init_uniq_id(&self.cls_reader, idx, true);
		mth_ref.set_parent_class_type(self.get_class(cls_idx));
		mth_ref.set_name(self.get_utf8(name_idx));
		mth_ref.set_descr(self.get_utf8(desc_idx));
		Shared::new(mth_ref).upcast(|a| a as _)
	}

	/// Java `public ICallSite getCallSite(int idx)`.
	pub fn get_call_site(&self, idx: i32) -> Shared<dyn ICallSite> {
		let const_type = self.jump_to_const(idx);
		match const_type {
			ConstantType::INVOKE_DYNAMIC => {
				let bootstrap_mth_idx = self.data.read_u2();
				let name_and_type_idx = self.data.read_u2();
				self.jump_to_data(name_and_type_idx);
				let name_idx = self.data.read_u2();
				let desc_idx = self.data.read_u2();
				Shared::new(self.resolve_method_call_site(bootstrap_mth_idx, name_idx, desc_idx)).upcast(|a| a as _)
			}
			ConstantType::DYNAMIC => exceptions::throw(java_class_parse_exception::new_string(JStr::from(
				"Field call site not yet implemented",
			))),
			_ => {
				let mut sb = JStrBuilder::new();
				sb.append_str("Unexpected tag type for call site: ");
				sb.append(&const_type.to_jstring());
				exceptions::throw(java_class_parse_exception::new_string(sb.build()))
			}
		}
	}

	/// Java `private CallSite resolveMethodCallSite(int bootstrapMthIdx, int nameIdx, int descIdx)`.
	fn resolve_method_call_site(&self, bootstrap_mth_idx: i32, name_idx: i32, desc_idx: i32) -> CallSite {
		// JAVA: `clsData.loadClassAttribute(data, JavaAttrType.BOOTSTRAP_METHODS)`: `data` is passed
		// by reference, so an alias of the handle is passed (same position cell, see
		// DataReader::alias). The owner's shared guard is released before reading on.
		let bootstrap_methods_attr = {
			let cls_data = self.cls_data.upgrade();
			let attr = cls_data
				.get_ref()
				.load_class_attribute(&mut self.data.alias(), &*java_attr_type::BOOTSTRAP_METHODS);
			attr
		};
		let Some(bootstrap_methods_attr) = bootstrap_methods_attr else {
			exceptions::throw(java_class_parse_exception::new_string(JStr::from(
				"Unexpected missing BootstrapMethods attribute",
			)))
		};
		// JAVA: `getList().get(bootstrapMthIdx)`: out of range throws IndexOutOfBoundsException ->
		// indexing panic. The entry's data is read out so no guard is held across the calls below
		// (the attribute is never written).
		let (method_handle_idx, args): (i32, Box<[i32]>) = {
			let attr = bootstrap_methods_attr.get_ref();
			let raw_bootstrap_method = &attr.get_list()[bootstrap_mth_idx as usize];
			(raw_bootstrap_method.get_method_handle_idx(), raw_bootstrap_method.get_args().into())
		};

		let mut values: Vec<EncodedValue> = Vec::with_capacity(6);
		values.push(EncodedValue::new(
			EncodedType::ENCODED_METHOD_HANDLE,
			EncodedVal::MethodHandle(self.get_method_handle(method_handle_idx)),
		));
		values.push(EncodedValue::new(EncodedType::ENCODED_STRING, utf8_val(self.get_utf8(name_idx), EncodedVal::String)));
		let desc = self.get_utf8(desc_idx).expect("NPE: ConstPoolReader.java:116: parseToMethodProto(getUtf8(descIdx))");
		values.push(EncodedValue::new(
			EncodedType::ENCODED_METHOD_TYPE,
			EncodedVal::MethodType(Box::new(descriptor_parser::parse_to_method_proto(&desc))),
		));
		for &arg_const_idx in args.iter() {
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
		Shared::new(MethodRefHandle::new(handle_type, Some(self.get_method_ref(ref_idx)))).upcast(|a| a as _)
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

	/// Java `public String getUtf8(int idx)`: `null` for index 0.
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
		// JAVA: Double.longBitsToDouble(data.readU8())
		f64::from_bits(self.data.read_u8() as u64)
	}

	/// Java `public float getFloat(int idx)`.
	pub fn get_float(&self, idx: i32) -> f32 {
		self.jump_to_data(idx);
		// JAVA: Float.intBitsToFloat(data.readU4())
		f32::from_bits(self.data.read_u4() as u32)
	}

	/// Java `public EncodedValue readAsEncodedValue(int idx)`.
	pub fn read_as_encoded_value(&self, idx: i32) -> EncodedValue {
		let constant_type = self.jump_to_const(idx);
		match constant_type {
			ConstantType::UTF8 => EncodedValue::new(EncodedType::ENCODED_STRING, EncodedVal::String(self.read_string())),
			ConstantType::STRING => {
				let utf8_idx = self.read_u2();
				EncodedValue::new(EncodedType::ENCODED_STRING, utf8_val(self.get_utf8(utf8_idx), EncodedVal::String))
			}
			ConstantType::INTEGER => EncodedValue::new(EncodedType::ENCODED_INT, EncodedVal::Int(self.data.read_s4())),
			ConstantType::FLOAT => EncodedValue::new(
				EncodedType::ENCODED_FLOAT,
				// JAVA: Float.intBitsToFloat(data.readU4())
				EncodedVal::Float(f32::from_bits(self.data.read_u4() as u32)),
			),
			ConstantType::LONG => EncodedValue::new(EncodedType::ENCODED_LONG, EncodedVal::Long(self.data.read_s8())),
			ConstantType::DOUBLE => EncodedValue::new(
				EncodedType::ENCODED_DOUBLE,
				// JAVA: Double.longBitsToDouble(data.readU8())
				EncodedVal::Double(f64::from_bits(self.data.read_u8() as u64)),
			),
			ConstantType::CLASS => {
				// JAVA: getClass never returns null (see get_class)
				let cls = self.get_class(idx).expect("NPE: ConstPoolReader.java:232: getClass(idx)");
				EncodedValue::new(EncodedType::ENCODED_TYPE, EncodedVal::Type(cls))
			}
			ConstantType::METHOD_TYPE => {
				let utf8_idx = self.read_u2();
				let desc = self
					.get_utf8(utf8_idx)
					.expect("NPE: ConstPoolReader.java:234: parseToMethodProto(getUtf8(readU2()))");
				EncodedValue::new(
					EncodedType::ENCODED_METHOD_TYPE,
					EncodedVal::MethodType(Box::new(descriptor_parser::parse_to_method_proto(&desc))),
				)
			}
			ConstantType::METHOD_HANDLE => EncodedValue::new(
				EncodedType::ENCODED_METHOD_HANDLE,
				EncodedVal::MethodHandle(self.get_method_handle(idx)),
			),

			_ => {
				let mut sb = JStrBuilder::new();
				sb.append_str("Can't encode constant ");
				sb.append(&constant_type.to_jstring());
				sb.append_str(" as encoded value");
				exceptions::throw(java_class_parse_exception::new_string(sb.build()))
			}
		}
	}

	/// Java `@NotNull private String parseString(byte[] bytes)`.
	fn parse_string(&self, bytes: &[i8]) -> JStr {
		modified_utf8_decoder::decode_string(bytes)
	}

	/// Java `private String fixType(String clsName)`.
	fn fix_type(&self, cls_name: &JStr) -> JStr {
		// JAVA: `switch (clsName.charAt(0))`: an empty name throws StringIndexOutOfBoundsException
		// (char_at panics the same way).
		let c = cls_name.char_at(0);
		if c == b'[' as u16 {
			return cls_name.clone();
		} else if c == b'L' as u16 || c == b'T' as u16 {
			if cls_name.ends_with(&JStr::from(";")) {
				return cls_name.clone();
			}
			// JAVA: `break;` leaves the switch
		}
		// JAVA: 'L' + clsName + ';' (char + String concatenation)
		let mut sb = JStrBuilder::new();
		sb.append_char(b'L' as u16);
		sb.append(cls_name);
		sb.append_char(b';' as u16);
		sb.build()
	}

	/// Java `private void jumpToData(int idx)`.
	fn jump_to_data(&self, idx: i32) {
		self.data.abs_pos(self.offsets.get_ref().get_offset_of_const_entry(idx));
	}

	/// Java `private void jumpToTag(int idx)`.
	fn jump_to_tag(&self, idx: i32) {
		self.data.abs_pos(self.offsets.get_ref().get_offset_of_const_entry(idx).wrapping_sub(1));
	}
}

/// Wraps a nullable `getUtf8` result as an `EncodedVal` payload.
// JAVA: `new EncodedValue(type, null)` keeps a null value with the given type; the null payload is
// `EncodedVal::Null` (same convention as `EncodedValueReader`).
fn utf8_val(value: Option<JStr>, wrap: fn(JStr) -> EncodedVal) -> EncodedVal {
	match value {
		Some(s) => wrap(s),
		None => EncodedVal::Null,
	}
}
