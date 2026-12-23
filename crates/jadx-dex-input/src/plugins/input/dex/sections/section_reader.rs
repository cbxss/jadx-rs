// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/sections/SectionReader.java

//! `public class SectionReader` (TYPES.tsv scope `value`, equality `identity`).

use jadx_input_api::api::plugins::input::data::i_call_site::ICallSite;
use jadx_input_api::api::plugins::input::data::i_field_ref::IFieldRef;
use jadx_input_api::api::plugins::input::data::i_method_handle::IMethodHandle;
use jadx_input_api::api::plugins::input::data::i_method_ref::IMethodRef;
use jadx_input_api::api::plugins::input::data::impl_::call_site::CallSite;
use jadx_input_api::api::plugins::input::data::impl_::field_ref_handle::FieldRefHandle;
use jadx_input_api::api::plugins::input::data::impl_::method_ref_handle::MethodRefHandle;
use jadx_input_api::api::plugins::input::data::method_handle_type::MethodHandleType;
use jadx_java::java::exceptions::{ILLEGAL_ARGUMENT_EXCEPTION, NEGATIVE_ARRAY_SIZE_EXCEPTION};
use jadx_java::java::fmt::int_to_hex_string;
use jadx_java::java::nio::{ByteBuffer, ByteOrder};
use jadx_java::java::{JList, JStr, JStrBuilder};
use jadx_java::jthrow;
use jadx_java::shared::Shared;

use crate::plugins::input::dex::dex_reader::DexReader;
use crate::plugins::input::dex::sections::annotations::encoded_value_parser;
use crate::plugins::input::dex::sections::dex_consts::NO_INDEX;
use crate::plugins::input::dex::sections::dex_field_data::DexFieldData;
use crate::plugins::input::dex::sections::dex_header::DexHeader;
use crate::plugins::input::dex::sections::dex_method_proto::DexMethodProto;
use crate::plugins::input::dex::sections::dex_method_ref::DexMethodRef;
use crate::plugins::input::dex::utils::leb128;
use crate::plugins::input::dex::utils::m_utf8;

/// Fields per OWNERSHIP.tsv: `buf: ByteBuffer` (final), `dexReader: DexReader` (final, value),
/// `offset: int`.
///
/// `Clone`: used only for `methodRef.setSectionReader(this)` (see `init_method_ref`). The clone
/// shares the backing storage (`ByteBuffer: Clone` copies the buffer object, not the bytes).
///
/// `dex_reader` is a value per OWNERSHIP.tsv, so each `SectionReader` holds a copy of the
/// `DexReader` (all its fields are `final`; `buf` storage is shared). Java shares one object; a
/// `Shared<DexReader>` handle would need an `overrides.tsv` row (guide gap). The copy is a
/// pointer copy: `DexReader` keeps its final fields in one shared block (PORTING.md 25 L4).
#[derive(Clone)]
pub struct SectionReader {
	buf: ByteBuffer,
	dex_reader: DexReader,
	offset: i32,
}

const _: () = assert!(std::mem::size_of::<SectionReader>() <= 56);

impl SectionReader {
	/// Java `public SectionReader(DexReader dexReader, int off)`.
	/// Java passes the `DexReader` by reference; the field is a value (OWNERSHIP.tsv), so it is cloned.
	/// DexReader.java:22 (`new SectionReader(this, offset)` during construction) works because
	/// `DexReader.header` is `Option<DexHeader>` (`None` until assigned, resolved question 13c):
	/// the clone taken then has `header == None`, and `DexHeader`'s constructor only reads bytes.
	pub fn new_dex_reader_int(dex_reader: &DexReader, off: i32) -> SectionReader {
		let dex_reader = dex_reader.clone();
		let offset = off;
		let buf = duplicate(dex_reader.get_buf(), off);
		SectionReader { buf, dex_reader, offset }
	}

	/// Java `private SectionReader(SectionReader sectionReader, int off)`.
	fn new_section_reader_int(section_reader: &SectionReader, off: i32) -> SectionReader {
		SectionReader::new_dex_reader_int(&section_reader.dex_reader, off)
	}

	/// Java `public SectionReader copy()`.
	pub fn copy(&self) -> SectionReader {
		SectionReader::new_section_reader_int(self, self.offset)
	}

	/// Java `public SectionReader copy(int off)`.
	pub fn copy_int(&self, off: i32) -> SectionReader {
		SectionReader::new_section_reader_int(self, off)
	}

	/// Java `public byte[] getByteCode(int start, int len)`.
	pub fn get_byte_code(&mut self, start: i32, len: i32) -> Vec<i8> {
		let pos = self.buf.position();
		self.buf.position_int(start);
		let bytes = self.read_byte_array(len);
		self.buf.position_int(pos);
		bytes
	}

	/// Java `public void setOffset(int offset)`.
	pub fn set_offset(&mut self, offset: i32) {
		self.offset = offset;
	}

	/// Java `public int getOffset()`.
	pub fn get_offset(&self) -> i32 {
		self.offset
	}

	/// Java `public void shiftOffset(int shift)`.
	pub fn shift_offset(&mut self, shift: i32) {
		self.offset = self.offset.wrapping_add(shift);
	}

	/// Java `public SectionReader pos(int pos)`: returns `this` for chaining.
	pub fn pos(&mut self, pos: i32) -> &mut SectionReader {
		self.buf.position_int(self.offset.wrapping_add(pos));
		self
	}

	/// Java `public SectionReader absPos(int pos)`: returns `this` for chaining.
	pub fn abs_pos(&mut self, pos: i32) -> &mut SectionReader {
		self.buf.position_int(pos);
		self
	}

	/// Java `public int getAbsPos()`.
	pub fn get_abs_pos(&self) -> i32 {
		self.buf.position()
	}

	/// Java `public void skip(int skip)`.
	pub fn skip(&mut self, skip: i32) {
		let pos = self.buf.position();
		self.buf.position_int(pos.wrapping_add(skip));
	}

	/// Java `public int readInt()`.
	pub fn read_int(&mut self) -> i32 {
		self.buf.get_int()
	}

	/// Java `public long readLong()`.
	pub fn read_long(&mut self) -> i64 {
		self.buf.get_long()
	}

	/// Java `public byte readByte()`.
	pub fn read_byte(&mut self) -> i8 {
		self.buf.get()
	}

	/// Java `public int readUByte()`.
	pub fn read_u_byte(&mut self) -> i32 {
		(self.buf.get() as i32) & 0xFF
	}

	/// Java `public int readUShort()`.
	pub fn read_u_short(&mut self) -> i32 {
		(self.buf.get_short() as i32) & 0xFFFF
	}

	/// Java `public int readShort()`.
	pub fn read_short(&mut self) -> i32 {
		self.buf.get_short() as i32
	}

	/// How many of `count` (not negative) elements of at least `elem_size` bytes the rest of the
	/// buffer can hold. A count from a damaged file can ask for gigabytes; reading its elements
	/// fails at the end of the buffer, so no more than this is ever stored.
	pub(crate) fn capacity_for(&self, count: i32, elem_size: i32) -> usize {
		count.min(self.buf.remaining() / elem_size) as usize
	}

	/// Java `public byte[] readByteArray(int len)`.
	pub fn read_byte_array(&mut self, len: i32) -> Vec<i8> {
		// Java `new byte[len]`: a negative length throws NegativeArraySizeException (message = len).
		if len < 0 {
			jthrow!(NEGATIVE_ARRAY_SIZE_EXCEPTION, "{}", len);
		}
		// One byte past the end is enough for `get` to throw BufferUnderflowException.
		let mut arr: Vec<i8> = vec![0; len.min(self.buf.remaining().saturating_add(1)) as usize];
		self.buf.get_byte_arr(&mut arr);
		arr
	}

	/// Java `public int[] readUShortArray(int size)`.
	pub fn read_u_short_array(&mut self, size: i32) -> Vec<i32> {
		// Java `new int[size]`: a negative length throws NegativeArraySizeException (message = size).
		if size < 0 {
			jthrow!(NEGATIVE_ARRAY_SIZE_EXCEPTION, "{}", size);
		}
		let mut arr: Vec<i32> = Vec::with_capacity(self.capacity_for(size, 2));
		let mut i: i32 = 0;
		while i < size {
			arr.push(self.read_u_short());
			i += 1;
		}
		arr
	}

	/// Java `public String readString(int len)`: `new String(bytes, StandardCharsets.US_ASCII)`.
	/// US-ASCII decoding maps every byte outside 0..0x7F to U+FFFD.
	pub fn read_string(&mut self, len: i32) -> JStr {
		let bytes = self.read_byte_array(len);
		let units: Vec<u16> = bytes.iter().map(|&b| if b >= 0 { b as u16 } else { 0xFFFD }).collect();
		JStr::from_utf16(&units)
	}

	/// Java `private List<String> readTypeListAt(int paramsOff)`.
	fn read_type_list_at(&mut self, params_off: i32) -> JList<JStr> {
		if params_off == 0 {
			return JList::empty_list();
		}
		self.abs_pos(params_off).read_type_list()
	}

	/// Java `public List<String> readTypeList()`.
	pub fn read_type_list(&mut self) -> JList<JStr> {
		let size = self.read_int();
		if size == 0 {
			return JList::empty_list();
		}
		let type_ids = self.read_u_short_array(size);
		let mut types: Vec<JStr> = Vec::with_capacity(size as usize);
		for type_id in type_ids {
			// JAVA: getType(typeId) is null only for NO_INDEX (-1); a ushort id is never -1.
			types.push(self.get_type(type_id).expect("NPE: getType(ushort) is never null"));
		}
		JList::from(types)
	}

	/// Java `@Nullable public String getType(int idx)`.
	pub fn get_type(&mut self, idx: i32) -> Option<JStr> {
		if idx == NO_INDEX {
			return None;
		}
		let type_ids_off = self.dex_reader.get_header().get_type_ids_off();
		self.abs_pos(type_ids_off.wrapping_add(idx.wrapping_mul(4)));
		let str_idx = self.read_int();
		self.get_string(str_idx)
	}

	/// Java `@Nullable public String getString(int idx)`.
	pub fn get_string(&mut self, idx: i32) -> Option<JStr> {
		if idx == NO_INDEX {
			return None;
		}
		// TODO: make string pool cache?
		let string_ids_off = self.dex_reader.get_header().get_string_ids_off();
		self.abs_pos(string_ids_off.wrapping_add(idx.wrapping_mul(4)));
		let str_off = self.read_int();
		self.abs_pos(str_off);
		Some(m_utf8::decode(self))
	}

	/// Java `public IFieldRef getFieldRef(int idx)`.
	pub fn get_field_ref(&mut self, idx: i32) -> Shared<dyn IFieldRef> {
		let mut field_data = DexFieldData::new(None);
		let cls_type_idx = self.fill_field_data(&mut field_data, idx);
		let parent_class_type = self.get_type(cls_type_idx);
		field_data.set_parent_class_type(parent_class_type);
		Shared::new(field_data).upcast(|a| a as _)
	}

	/// Java `public int fillFieldData(DexFieldData fieldData, int idx)`.
	pub fn fill_field_data(&mut self, field_data: &mut DexFieldData, idx: i32) -> i32 {
		let field_ids_off = self.dex_reader.get_header().get_field_ids_off();
		self.abs_pos(field_ids_off.wrapping_add(idx.wrapping_mul(8)));
		let class_type_idx = self.read_u_short();
		let type_idx = self.read_u_short();
		let name_idx = self.read_int();
		let type_ = self.get_type(type_idx);
		field_data.set_type(type_);
		let name = self.get_string(name_idx);
		field_data.set_name(name);
		class_type_idx
	}

	/// Java `public DexMethodRef getMethodRef(int idx)`.
	pub fn get_method_ref(&mut self, idx: i32) -> DexMethodRef {
		let mut method_ref = DexMethodRef::new();
		self.init_method_ref(idx, &mut method_ref);
		method_ref
	}

	/// Java `public ICallSite getCallSite(int idx, SectionReader ext)`.
	pub fn get_call_site(&mut self, idx: i32, ext: &mut SectionReader) -> Shared<dyn ICallSite> {
		let call_site_off = self.dex_reader.get_header().get_call_site_off();
		self.abs_pos(call_site_off.wrapping_add(idx.wrapping_mul(4)));
		let off = self.read_int();
		self.abs_pos(off);
		let values = encoded_value_parser::parse_encoded_array(self, ext);
		Shared::new(CallSite::new(values.into_items())).upcast(|a| a as _)
	}

	/// Java `public IMethodHandle getMethodHandle(int idx)`.
	pub fn get_method_handle(&mut self, idx: i32) -> Shared<dyn IMethodHandle> {
		let method_handle_off = self.dex_reader.get_header().get_method_handle_off();
		self.abs_pos(method_handle_off.wrapping_add(idx.wrapping_mul(8)));
		let type_ = self.read_u_short();
		let handle_type = self.get_method_handle_type(type_);
		self.skip(2);
		let ref_id = self.read_u_short();
		if handle_type.is_field() {
			let field_ref = self.get_field_ref(ref_id);
			return Shared::new(FieldRefHandle::new(handle_type, field_ref)).upcast(|a| a as _);
		}
		let method_ref: Shared<dyn IMethodRef> = Shared::new(self.get_method_ref(ref_id)).upcast(|a| a as _);
		Shared::new(MethodRefHandle::new(handle_type, Some(method_ref))).upcast(|a| a as _)
	}

	/// Java `private MethodHandleType getMethodHandleType(int type)`.
	fn get_method_handle_type(&self, type_: i32) -> MethodHandleType {
		match type_ {
			0x00 => MethodHandleType::STATIC_PUT,
			0x01 => MethodHandleType::STATIC_GET,
			0x02 => MethodHandleType::INSTANCE_PUT,
			0x03 => MethodHandleType::INSTANCE_GET,
			0x04 => MethodHandleType::INVOKE_STATIC,
			0x05 => MethodHandleType::INVOKE_INSTANCE,
			0x06 => MethodHandleType::INVOKE_CONSTRUCTOR,
			0x07 => MethodHandleType::INVOKE_DIRECT,
			0x08 => MethodHandleType::INVOKE_INTERFACE,
			_ => jthrow!(
				ILLEGAL_ARGUMENT_EXCEPTION,
				"Unknown method handle type: 0x{}",
				int_to_hex_string(type_)
			),
		}
	}

	/// Java `public void initMethodRef(int idx, DexMethodRef methodRef)`.
	pub fn init_method_ref(&mut self, idx: i32, method_ref: &mut DexMethodRef) {
		method_ref.init_uniq_id(&self.dex_reader, idx);
		method_ref.set_dex_idx(idx);
		// JAVA: methodRef.setSectionReader(this) stores an alias; this stores a clone (own position
		// and offset). Invariant: DexMethodRef.load only calls loadMethodRef, which starts with
		// absPos and never reads `offset`; callers re-seek (absPos/pos) after a lazy load. If phase
		// 4 finds a reader of the shared position, switch to Shared<SectionReader>.
		method_ref.set_section_reader(Some(self.clone()));
	}

	/// Java `public void loadMethodRef(DexMethodRef methodRef, int idx)`.
	pub fn load_method_ref(&mut self, method_ref: &mut DexMethodRef, idx: i32) {
		let header: &DexHeader = self.dex_reader.get_header();
		let method_ids_off = header.get_method_ids_off();
		let proto_ids_off = header.get_proto_ids_off();
		self.abs_pos(method_ids_off.wrapping_add(idx.wrapping_mul(8)));
		let class_type_idx = self.read_u_short();
		let proto_idx = self.read_u_short();
		let name_idx = self.read_int();

		// JAVA: int protoIdsOff = header.getProtoIdsOff(); (read above: header is final, the
		// value cannot change, and holding `header` across the reads would borrow `self`)
		self.abs_pos(proto_ids_off.wrapping_add(proto_idx.wrapping_mul(12)));
		self.skip(4); // shortyIdx
		let return_type_idx = self.read_int();
		let params_off = self.read_int();

		let arg_types = self.read_type_list_at(params_off);
		let parent_class_type = self.get_type(class_type_idx);
		method_ref.set_parent_class_type(parent_class_type);
		let name = self.get_string(name_idx);
		method_ref.set_name(name);
		let return_type = self.get_type(return_type_idx);
		method_ref.set_return_type(return_type);
		method_ref.set_arg_types(Some(arg_types.into_items()));
	}

	/// Java `public DexMethodProto getMethodProto(int idx)`.
	pub fn get_method_proto(&mut self, idx: i32) -> DexMethodProto {
		let proto_ids_off = self.dex_reader.get_header().get_proto_ids_off();
		self.abs_pos(proto_ids_off.wrapping_add(idx.wrapping_mul(12)));
		self.skip(4); // shortyIdx
		let return_type_idx = self.read_int();
		let params_off = self.read_int();
		// Java evaluates the constructor arguments left to right: type list first, then return type.
		let arg_types = self.read_type_list_at(params_off);
		let return_type = self.get_type(return_type_idx);
		// JAVA: getType(NO_INDEX) is null; the proto keeps it, consumers throw when they use it
		DexMethodProto::new(arg_types.into_items(), return_type)
	}

	/// Java `public List<String> getMethodParamTypes(int idx)`.
	pub fn get_method_param_types(&mut self, idx: i32) -> JList<JStr> {
		let header: &DexHeader = self.dex_reader.get_header();
		let method_ids_off = header.get_method_ids_off();
		let proto_ids_off = header.get_proto_ids_off();
		self.abs_pos(method_ids_off.wrapping_add(idx.wrapping_mul(8)).wrapping_add(2));
		let proto_idx = self.read_u_short();

		// JAVA: int protoIdsOff = header.getProtoIdsOff(); (read above, see load_method_ref)
		self.abs_pos(proto_ids_off.wrapping_add(proto_idx.wrapping_mul(12)).wrapping_add(8));
		let params_off = self.read_int();

		if params_off == 0 {
			return JList::empty_list();
		}
		self.abs_pos(params_off).read_type_list()
	}

	/// Java `public DexReader getDexReader()`.
	pub fn get_dex_reader(&self) -> &DexReader {
		&self.dex_reader
	}

	/// Java `public int readUleb128()`.
	pub fn read_uleb128(&mut self) -> i32 {
		leb128::read_unsigned_leb128(self)
	}

	/// Java `public int readUleb128p1()`.
	pub fn read_uleb128p1(&mut self) -> i32 {
		leb128::read_unsigned_leb128(self).wrapping_sub(1)
	}

	/// Java `public int readSleb128()`.
	pub fn read_sleb128(&mut self) -> i32 {
		leb128::read_signed_leb128(self)
	}

	/// Java `public int size()`.
	pub fn size(&self) -> i32 {
		self.buf.capacity()
	}

	/// Java `String toString()`: `"SectionReader{buf=" + buf + ", offset=" + offset + '}'`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("SectionReader{buf=");
		sb.append(&self.buf.to_jstring());
		sb.append_str(", offset=");
		sb.append_str(&self.offset.to_string());
		sb.append_char('}' as u16);
		sb.build()
	}
}

/// Java `private static ByteBuffer duplicate(ByteBuffer baseBuffer, int off)`.
fn duplicate(base_buffer: &ByteBuffer, off: i32) -> ByteBuffer {
	let mut dup_buf = base_buffer.duplicate().order(ByteOrder::LITTLE_ENDIAN);
	dup_buf.position_int(off);
	dup_buf
}

#[cfg(test)]
mod tests {
	use super::*;
	use jadx_java::java::exceptions::java_try;

	/// Sizes from a damaged file: every read fails at the end of the data, without first reserving
	/// memory for the whole array.
	#[test]
	fn huge_sizes_fail_at_end_of_data() {
		let mut bytes = vec![0u8; 0x70];
		bytes[..8].copy_from_slice(b"dex\n035\0");
		bytes[0x28..0x2C].copy_from_slice(&0x12345678i32.to_le_bytes());
		bytes[0x34..0x38].copy_from_slice(&0x78i32.to_le_bytes());
		bytes.extend_from_slice(&i32::MAX.to_le_bytes()); // type list size
		bytes.extend_from_slice(&[0; 8]);
		let dex = DexReader::new(0, JStr::from("t.dex"), bytes, 0);
		let mut reader = SectionReader::new_dex_reader_int(&dex, 0);

		assert_eq!(reader.abs_pos(0x70).capacity_for(i32::MAX, 2), 6);
		assert_eq!(reader.capacity_for(3, 2), 3);
		let reads: [fn(&mut SectionReader); 3] = [
			|r| drop(r.read_type_list()),
			|r| drop(r.read_u_short_array(i32::MAX)),
			|r| drop(r.read_byte_array(i32::MAX)),
		];
		for read in reads {
			reader.abs_pos(0x70);
			let e = java_try(|| {
				read(&mut reader);
				Ok(())
			})
			.unwrap_err();
			assert_eq!(e.class.name, "java.nio.BufferUnderflowException");
		}
		assert_eq!(reader.abs_pos(0x74).read_byte_array(8).len(), 8);
	}
}
