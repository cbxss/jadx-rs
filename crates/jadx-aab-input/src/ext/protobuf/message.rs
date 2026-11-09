// Ported from protobuf-java 3.25.3 com/google/protobuf/GeneratedMessageV3.java + UnknownFieldSet.java + CodedOutputStream.java (size computation): schema-driven message parse / getters / getSerializedSize
//
// Schema-driven stand-in for the protoc-generated message classes of aapt2-proto 9.2.1 and
// bundletool 1.18.3 (PORTING.md resolved question 19n). The `.proto` files are transcribed by hand
// into static `MsgDef` / `FieldDef` / `EnumDef` tables (in `aapt2_proto/` and `bundletool/`); a
// parsed message is a `Msg`: one slot per schema field plus the oneof cases and the
// `UnknownFieldSet`.
//
// Parsing reproduces the generated `Builder.mergeFrom(CodedInputStream, ExtensionRegistryLite)` of
// protoc 3.25 (a `switch` on the full tag):
// - a known field number with an unexpected wire type falls to `default:` and goes to the unknown
//   fields (`GeneratedMessageV3.Builder.parseUnknownField` → `UnknownFieldSet.Builder.mergeFieldFrom`);
// - repeated packable fields accept both the packed and the unpacked tag;
// - proto3 `string` = `readStringRequireUtf8` ("Protocol message had invalid UTF-8."), proto2
//   `string` = `readBytes` (getter = `ByteString.toStringUtf8`, U+FFFD replacement);
// - open (proto3) enums keep every number; closed (proto2) enums send unknown numbers to
//   `mergeUnknownVarintField` (sign-extended varint) and leave the field unchanged;
// - a singular message read again merges into the same builder (`readMessage(getXFieldBuilder()
//   .getBuilder(), ..)`); this includes oneof message members: the member's `SingleFieldBuilderV3`
//   survives a switch to another member, so `a {x}`, `b {}`, `a {y}` gives `a {x y}` (verified
//   against 3.25.3 with `Library`: `maven_library {group_id}`, `unity_library {}`, `maven_library
//   {artifact_id}` → `maven_library {group_id artifact_id}`);
// - oneof: the case is the last member read.
// `Msg::get_serialized_size` is the generated `getSerializedSize()` (proto3 implicit-presence fields
// only when non-default, proto2 / message / oneof fields when present, proto3 repeated scalars
// packed) plus `UnknownFieldSet.getSerializedSize()`.
//
// Not modelled: proto2 `required` fields and explicit `[default = ..]` values, extensions, maps and
// groups as known fields (none occur in the transcribed files).

use std::collections::BTreeMap;
use std::fmt;

use jadx_java::java::exceptions::INDEX_OUT_OF_BOUNDS_EXCEPTION;
use jadx_java::java::io::InputStream;
use jadx_java::java::{JResult, JStr};
use jadx_java::jthrow;

use super::coded_input_stream::{invalid_wire_type, new_string_utf8, CodedInputStream};
// `WireFormat` helpers, re-exported for the message tables and TextFormat
pub use super::coded_input_stream::{
	get_tag_field_number, get_tag_wire_type, make_tag, WIRETYPE_END_GROUP, WIRETYPE_FIXED32, WIRETYPE_FIXED64,
	WIRETYPE_LENGTH_DELIMITED, WIRETYPE_START_GROUP, WIRETYPE_VARINT,
};

// ---------------------------------------------------------------------------------------------
// Schema tables

/// `syntax = "proto2"` / `"proto3"` of the `.proto` file declaring a message.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Syntax {
	Proto2,
	Proto3,
}

/// Field type (`Descriptors.FieldDescriptor.Type`).
#[derive(Clone, Copy)]
pub enum FieldType {
	Double,
	Float,
	Int64,
	UInt64,
	Int32,
	Fixed64,
	Fixed32,
	Bool,
	String,
	Bytes,
	UInt32,
	SFixed32,
	SFixed64,
	SInt32,
	SInt64,
	Enum(&'static EnumDef),
	Message(&'static MsgDef),
}

impl FieldType {
	/// `WireFormat.FieldType.getWireType()`.
	pub fn wire_type(self) -> i32 {
		match self {
			FieldType::Double | FieldType::Fixed64 | FieldType::SFixed64 => WIRETYPE_FIXED64,
			FieldType::Float | FieldType::Fixed32 | FieldType::SFixed32 => WIRETYPE_FIXED32,
			FieldType::String | FieldType::Bytes | FieldType::Message(_) => WIRETYPE_LENGTH_DELIMITED,
			_ => WIRETYPE_VARINT,
		}
	}

	/// `WireFormat.FieldType.isPackable()`.
	pub fn is_packable(self) -> bool {
		!matches!(self, FieldType::String | FieldType::Bytes | FieldType::Message(_))
	}

	/// `uint32` / `uint64` / `fixed32` / `fixed64`: TextFormat prints these unsigned.
	pub fn is_unsigned(self) -> bool {
		matches!(self, FieldType::UInt32 | FieldType::UInt64 | FieldType::Fixed32 | FieldType::Fixed64)
	}

	/// Default value of a singular field of this type (`getDefaultValue()`): zero / false / empty,
	/// the first declared value of an enum, the default instance of a message.
	pub fn default_value(self) -> Value {
		match self {
			FieldType::Double => Value::F64(0.0),
			FieldType::Float => Value::F32(0.0),
			FieldType::Int64 | FieldType::UInt64 | FieldType::Fixed64 | FieldType::SFixed64 | FieldType::SInt64 => {
				Value::I64(0)
			}
			FieldType::Int32 | FieldType::Fixed32 | FieldType::UInt32 | FieldType::SFixed32 | FieldType::SInt32 => {
				Value::I32(0)
			}
			FieldType::Bool => Value::Bool(false),
			FieldType::String | FieldType::Bytes => Value::Bytes(Vec::new()),
			FieldType::Enum(e) => Value::Enum(e.default_number()),
			FieldType::Message(m) => Value::Msg(Msg::default_instance(m)),
		}
	}
}

/// One field of a message (`FieldDescriptor`).
pub struct FieldDef {
	/// Field name as written in the `.proto` file (TextFormat prints it).
	pub name: &'static str,
	pub number: i32,
	pub ty: FieldType,
	pub repeated: bool,
	/// Index into `MsgDef::oneofs` of the containing oneof.
	pub oneof: Option<usize>,
}

impl FieldDef {
	/// `FieldDescriptor.isPacked()` (serialization): proto3 repeated scalars are packed by default;
	/// the transcribed files carry no `[packed = ..]` option.
	pub fn is_packed(&self, syntax: Syntax) -> bool {
		self.repeated && self.ty.is_packable() && syntax == Syntax::Proto3
	}
}

/// A message type (`Descriptor`). `fields` in declaration order.
pub struct MsgDef {
	/// Full name (`aapt.pb.Item`, `android.bundle.BundleConfig`).
	pub name: &'static str,
	pub syntax: Syntax,
	pub fields: &'static [FieldDef],
	/// Oneof names in declaration order.
	pub oneofs: &'static [&'static str],
}

impl MsgDef {
	/// Index of the field with `number` in `fields`.
	pub fn field_index(&self, number: i32) -> Option<usize> {
		self.fields.iter().position(|f| f.number == number)
	}

	/// `findFieldByNumber(number)`.
	pub fn find_field_by_number(&self, number: i32) -> Option<&FieldDef> {
		self.fields.iter().find(|f| f.number == number)
	}

	/// Field indices sorted by field number (TextFormat order).
	pub fn field_indices_by_number(&self) -> Vec<usize> {
		let mut v: Vec<usize> = (0..self.fields.len()).collect();
		v.sort_by_key(|&i| self.fields[i].number);
		v
	}

	/// `hasPresence()` of a singular field: messages, oneof members and proto2 fields track
	/// presence; proto3 implicit fields are present iff non-default.
	fn has_explicit_presence(&self, fd: &FieldDef) -> bool {
		matches!(fd.ty, FieldType::Message(_)) || fd.oneof.is_some() || self.syntax == Syntax::Proto2
	}
}

/// An enum type (`EnumDescriptor`).
pub struct EnumDef {
	/// Simple name (TextFormat's `UNKNOWN_ENUM_VALUE_<name>_<n>`).
	pub name: &'static str,
	/// Closed enum (declared in a proto2 file): unknown numbers go to the unknown fields.
	pub closed: bool,
	/// `(name, number)` in declaration order.
	pub values: &'static [(&'static str, i32)],
}

impl EnumDef {
	/// `findValueByNumber(n)` (the first value with that number).
	pub fn find_value_by_number(&self, number: i32) -> Option<&'static str> {
		self.values.iter().find(|(_, n)| *n == number).map(|(name, _)| *name)
	}

	/// `forNumber(n) != null`.
	pub fn contains(&self, number: i32) -> bool {
		self.values.iter().any(|(_, n)| *n == number)
	}

	/// Number of the first declared value (the default of a singular field).
	pub fn default_number(&self) -> i32 {
		self.values.first().map(|(_, n)| *n).unwrap_or(0)
	}
}

// ---------------------------------------------------------------------------------------------
// Values

/// A field value. 32-bit integer types (`int32`, `uint32`, `sint32`, `fixed32`, `sfixed32`) are
/// `I32` (Java `int`), 64-bit ones `I64`; `string` and `bytes` are kept as the wire bytes (proto3
/// strings are valid UTF-8).
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
	I32(i32),
	I64(i64),
	Bool(bool),
	F32(f32),
	F64(f64),
	Bytes(Vec<u8>),
	Enum(i32),
	Msg(Msg),
}

impl Value {
	/// Proto3 implicit presence test: `x != 0`, `floatToRawIntBits(x) != 0`, `!isEmpty()`, …
	fn is_default_scalar(&self) -> bool {
		match self {
			Value::I32(v) | Value::Enum(v) => *v == 0,
			Value::I64(v) => *v == 0,
			Value::Bool(v) => !*v,
			Value::F32(v) => v.to_bits() == 0,
			Value::F64(v) => v.to_bits() == 0,
			Value::Bytes(v) => v.is_empty(),
			Value::Msg(_) => false,
		}
	}

	/// 32-bit integer or enum number.
	pub fn as_i32(&self) -> i32 {
		match self {
			Value::I32(v) | Value::Enum(v) => *v,
			_ => panic!("protobuf: not an int field: {:?}", self),
		}
	}

	pub fn as_i64(&self) -> i64 {
		match self {
			Value::I64(v) => *v,
			_ => panic!("protobuf: not a long field: {:?}", self),
		}
	}

	pub fn as_bool(&self) -> bool {
		match self {
			Value::Bool(v) => *v,
			_ => panic!("protobuf: not a bool field: {:?}", self),
		}
	}

	pub fn as_f32(&self) -> f32 {
		match self {
			Value::F32(v) => *v,
			_ => panic!("protobuf: not a float field: {:?}", self),
		}
	}

	pub fn as_f64(&self) -> f64 {
		match self {
			Value::F64(v) => *v,
			_ => panic!("protobuf: not a double field: {:?}", self),
		}
	}

	/// Wire bytes of a `string` / `bytes` value.
	pub fn as_bytes(&self) -> &[u8] {
		match self {
			Value::Bytes(v) => v,
			_ => panic!("protobuf: not a string/bytes field: {:?}", self),
		}
	}

	/// `ByteString.toStringUtf8()` (= `new String(bytes, UTF_8)`, U+FFFD for malformed input).
	pub fn as_jstr(&self) -> JStr {
		bytes_to_jstr(self.as_bytes())
	}

	pub fn as_msg(&self) -> &Msg {
		match self {
			Value::Msg(m) => m,
			_ => panic!("protobuf: not a message field: {:?}", self),
		}
	}
}

/// `ByteString.toStringUtf8()`.
pub fn bytes_to_jstr(bytes: &[u8]) -> JStr {
	new_string_utf8(bytes)
}

#[derive(Clone, Debug, PartialEq)]
enum Slot {
	Unset,
	Single(Value),
	Repeated(Vec<Value>),
}

// ---------------------------------------------------------------------------------------------
// Messages

/// A parsed message of type `def` (immutable after parsing, like the generated classes).
#[derive(Clone)]
pub struct Msg {
	def: &'static MsgDef,
	/// Parallel to `def.fields`. Oneof members keep their last value (messages: their builder)
	/// even when another member is the current case.
	slots: Vec<Slot>,
	/// Per oneof: the field number of the set member, `0` = `*_NOT_SET`.
	oneof_cases: Vec<i32>,
	unknown_fields: UnknownFieldSet,
}

impl fmt::Debug for Msg {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct(self.def.name)
			.field("slots", &self.slots)
			.field("oneof_cases", &self.oneof_cases)
			.field("unknown_fields", &self.unknown_fields)
			.finish()
	}
}

/// Structural equality of the parsed state (not `Message.equals`).
impl PartialEq for Msg {
	fn eq(&self, other: &Msg) -> bool {
		std::ptr::eq(self.def, other.def)
			&& self.slots == other.slots
			&& self.oneof_cases == other.oneof_cases
			&& self.unknown_fields == other.unknown_fields
	}
}

impl Msg {
	/// `M.getDefaultInstance()`.
	pub fn default_instance(def: &'static MsgDef) -> Msg {
		Msg {
			def,
			slots: def.fields.iter().map(|f| if f.repeated { Slot::Repeated(Vec::new()) } else { Slot::Unset }).collect(),
			oneof_cases: vec![0; def.oneofs.len()],
			unknown_fields: UnknownFieldSet::new(),
		}
	}

	/// `getDescriptorForType()`.
	pub fn def(&self) -> &'static MsgDef {
		self.def
	}

	/// `M.parseFrom(byte[])`: `parsePartialFrom` over an array `CodedInputStream`, then
	/// `checkLastTagWas(0)`.
	pub fn parse_from_bytes(def: &'static MsgDef, data: &[u8]) -> JResult<Msg> {
		let mut input = CodedInputStream::new_instance_byte_arr(data);
		Msg::parse_from_coded_input_stream(def, &mut input)
	}

	/// `M.parseFrom(InputStream)`: `parsePartialFrom` over a stream `CodedInputStream`, then
	/// `checkLastTagWas(0)`.
	pub fn parse_from_input_stream(def: &'static MsgDef, input: &mut dyn InputStream) -> JResult<Msg> {
		let mut input = CodedInputStream::new_instance_input_stream(input);
		Msg::parse_from_coded_input_stream(def, &mut input)
	}

	/// `PARSER.parseFrom(CodedInputStream)` body: a fresh builder, `mergeFrom`, `checkLastTagWas(0)`.
	pub fn parse_from_coded_input_stream(def: &'static MsgDef, input: &mut CodedInputStream) -> JResult<Msg> {
		let mut msg = Msg::default_instance(def);
		msg.merge_from(input)?;
		input.check_last_tag_was(0)?;
		Ok(msg)
	}

	/// The generated `Builder.mergeFrom(CodedInputStream, ExtensionRegistryLite)`: reads tags until
	/// tag 0 or an end-group tag.
	pub fn merge_from(&mut self, input: &mut CodedInputStream) -> JResult<()> {
		let def = self.def;
		loop {
			let tag = input.read_tag()?;
			if tag == 0 {
				break;
			}
			let number = get_tag_field_number(tag);
			let wire_type = get_tag_wire_type(tag);
			if let Some(idx) = def.field_index(number) {
				let fd = &def.fields[idx];
				if wire_type == fd.ty.wire_type() {
					self.read_field(idx, input)?;
					continue;
				}
				if fd.repeated && fd.ty.is_packable() && wire_type == WIRETYPE_LENGTH_DELIMITED {
					// `int length = input.readRawVarint32(); int limit = input.pushLimit(length);
					//  while (input.getBytesUntilLimit() > 0) { .. } input.popLimit(limit);`
					let length = input.read_raw_varint32()?;
					let limit = input.push_limit(length)?;
					while input.get_bytes_until_limit() > 0 {
						self.read_field(idx, input)?;
					}
					input.pop_limit(limit);
					continue;
				}
			}
			// `default: if (!super.parseUnknownField(input, extensionRegistry, tag)) done = true;`
			if !self.unknown_fields.merge_field_from(tag, input)? {
				break;
			}
		}
		Ok(())
	}

	/// One value of field `idx` in its own wire type (a `case` of the generated switch).
	fn read_field(&mut self, idx: usize, input: &mut CodedInputStream) -> JResult<()> {
		let def = self.def;
		let fd = &def.fields[idx];
		let value = match fd.ty {
			FieldType::Double => Value::F64(input.read_double()?),
			FieldType::Float => Value::F32(input.read_float()?),
			FieldType::Int64 => Value::I64(input.read_int64()?),
			FieldType::UInt64 => Value::I64(input.read_uint64()?),
			FieldType::Int32 => Value::I32(input.read_int32()?),
			FieldType::Fixed64 => Value::I64(input.read_fixed64()?),
			FieldType::Fixed32 => Value::I32(input.read_fixed32()?),
			FieldType::Bool => Value::Bool(input.read_bool()?),
			FieldType::String => {
				if def.syntax == Syntax::Proto3 {
					// `readStringRequireUtf8()`; the (valid) string is kept as its UTF-8 bytes
					let s = input.read_string_require_utf8()?;
					Value::Bytes(String::from_utf16_lossy(&s.as_utf16()).into_bytes())
				} else {
					// `readBytes()` (stored as a `ByteString`)
					Value::Bytes(input.read_bytes()?)
				}
			}
			FieldType::Bytes => Value::Bytes(input.read_bytes()?),
			FieldType::UInt32 => Value::I32(input.read_uint32()?),
			FieldType::SFixed32 => Value::I32(input.read_sfixed32()?),
			FieldType::SFixed64 => Value::I64(input.read_sfixed64()?),
			FieldType::SInt32 => Value::I32(input.read_sint32()?),
			FieldType::SInt64 => Value::I64(input.read_sint64()?),
			FieldType::Enum(e) => {
				let raw = input.read_enum()?;
				if e.closed && !e.contains(raw) {
					// `mergeUnknownVarintField(N, tmpRaw)`; the field keeps its value.
					self.unknown_fields.merge_varint_field(fd.number, raw as i64);
					return Ok(());
				}
				Value::Enum(raw)
			}
			FieldType::Message(md) => {
				if fd.repeated {
					// `input.readMessage(X.parser(), extensionRegistry)`
					let mut m = Msg::default_instance(md);
					input.read_message_with(|i| m.merge_from(i))?;
					Value::Msg(m)
				} else {
					// `input.readMessage(getXFieldBuilder().getBuilder(), extensionRegistry)`:
					// merges into the existing builder (also a non-current oneof member's).
					let mut m = match std::mem::replace(&mut self.slots[idx], Slot::Unset) {
						Slot::Single(Value::Msg(m)) => m,
						_ => Msg::default_instance(md),
					};
					let r = input.read_message_with(|i| m.merge_from(i));
					self.slots[idx] = Slot::Single(Value::Msg(m));
					r?;
					if let Some(o) = fd.oneof {
						self.oneof_cases[o] = fd.number;
					}
					return Ok(());
				}
			}
		};
		match &mut self.slots[idx] {
			Slot::Repeated(list) => list.push(value),
			slot => *slot = Slot::Single(value),
		}
		if let Some(o) = fd.oneof {
			self.oneof_cases[o] = fd.number;
		}
		Ok(())
	}

	// -----------------------------------------------------------------------------------------
	// Reflection-style access (used by the typed wrappers and TextFormat)

	fn index(&self, number: i32) -> usize {
		self.def.field_index(number).unwrap_or_else(|| panic!("protobuf: {} has no field {}", self.def.name, number))
	}

	/// `getXCase().getNumber()` of oneof `oneof_index` (index into `def().oneofs`): the set
	/// member's field number, `0` when not set.
	pub fn get_oneof_case(&self, oneof_index: usize) -> i32 {
		self.oneof_cases[oneof_index]
	}

	/// `hasX()` / `hasField(fd)` of a singular field: oneof member iff its case is set, message /
	/// proto2 field iff set, proto3 implicit field iff non-default.
	pub fn has_field(&self, number: i32) -> bool {
		let idx = self.index(number);
		let fd = &self.def.fields[idx];
		assert!(!fd.repeated, "protobuf: hasField() of repeated field {}", fd.name);
		if let Some(o) = fd.oneof {
			return self.oneof_cases[o] == number;
		}
		match &self.slots[idx] {
			Slot::Single(v) => self.def.has_explicit_presence(fd) || !v.is_default_scalar(),
			_ => false,
		}
	}

	/// `getField(fd)` of a singular field: its value, or the type default when absent (a oneof
	/// member that is not the current case reads as the default).
	pub fn get_field(&self, number: i32) -> Value {
		let idx = self.index(number);
		let fd = &self.def.fields[idx];
		assert!(!fd.repeated, "protobuf: getField() of repeated field {}", fd.name);
		if let Some(o) = fd.oneof {
			if self.oneof_cases[o] != number {
				return fd.ty.default_value();
			}
		}
		match &self.slots[idx] {
			Slot::Single(v) => v.clone(),
			_ => fd.ty.default_value(),
		}
	}

	/// Elements of a repeated field (packed and unpacked occurrences in wire order).
	pub fn get_repeated(&self, number: i32) -> &[Value] {
		match &self.slots[self.index(number)] {
			Slot::Repeated(list) => list,
			_ => panic!("protobuf: field {} of {} is not repeated", number, self.def.name),
		}
	}

	/// `getXCount()`.
	pub fn get_repeated_count(&self, number: i32) -> i32 {
		self.get_repeated(number).len() as i32
	}

	/// `getX(index)` of a repeated field. Out of range throws `IndexOutOfBoundsException` with the
	/// text of the backing list (verified on 3.25.3): scalars (`IntArrayList` & co.)
	/// `Index:i, Size:n`; strings, messages and enums (generated enum getters go through a
	/// `List<Integer>`): empty → `Index: i` (`Collections.emptyList` /
	/// `LazyStringArrayList.EMPTY`), else `Index i out of bounds for length n` (`ArrayList`).
	pub fn get_repeated_at(&self, number: i32, index: i32) -> &Value {
		let idx = self.index(number);
		let list = self.get_repeated(number);
		if index < 0 || index as usize >= list.len() {
			let fd = &self.def.fields[idx];
			if fd.ty.is_packable() && !matches!(fd.ty, FieldType::Enum(_)) {
				jthrow!(INDEX_OUT_OF_BOUNDS_EXCEPTION, "Index:{}, Size:{}", index, list.len());
			}
			if list.is_empty() {
				jthrow!(INDEX_OUT_OF_BOUNDS_EXCEPTION, "Index: {}", index);
			}
			jthrow!(INDEX_OUT_OF_BOUNDS_EXCEPTION, "Index {} out of bounds for length {}", index, list.len());
		}
		&list[index as usize]
	}

	/// The fields `getAllFields()` / TextFormat show, in field-number order: repeated fields with at
	/// least one element (all elements), singular fields for which `has_field` holds (one value).
	pub fn present_fields(&self) -> Vec<(&'static FieldDef, Vec<&Value>)> {
		let def = self.def;
		let mut out = Vec::new();
		for idx in def.field_indices_by_number() {
			let fd = &def.fields[idx];
			match &self.slots[idx] {
				Slot::Repeated(list) => {
					if !list.is_empty() {
						out.push((fd, list.iter().collect()));
					}
				}
				Slot::Single(v) => {
					if self.has_field(fd.number) {
						out.push((fd, vec![v]));
					}
				}
				// a oneof member becomes the case only by being read, which fills its slot
				Slot::Unset => {}
			}
		}
		out
	}

	/// `getUnknownFields()`.
	pub fn get_unknown_fields(&self) -> &UnknownFieldSet {
		&self.unknown_fields
	}

	// typed getters --------------------------------------------------------------------------

	/// Singular `int32` / `uint32` / `sint32` / `fixed32` / `sfixed32`: `getX()`.
	pub fn get_int(&self, number: i32) -> i32 {
		self.get_field(number).as_i32()
	}

	/// Singular `int64` / `uint64` / `sint64` / `fixed64` / `sfixed64`: `getX()`.
	pub fn get_long(&self, number: i32) -> i64 {
		self.get_field(number).as_i64()
	}

	pub fn get_bool(&self, number: i32) -> bool {
		self.get_field(number).as_bool()
	}

	pub fn get_float(&self, number: i32) -> f32 {
		self.get_field(number).as_f32()
	}

	pub fn get_double(&self, number: i32) -> f64 {
		self.get_field(number).as_f64()
	}

	/// Singular enum: `getXValue()` (the raw number; open enums may hold unknown numbers, the typed
	/// `getX()` maps those to `UNRECOGNIZED`).
	pub fn get_enum_value(&self, number: i32) -> i32 {
		self.get_field(number).as_i32()
	}

	/// Singular `string`: `getX()` (`toStringUtf8`).
	pub fn get_string(&self, number: i32) -> JStr {
		self.get_field(number).as_jstr()
	}

	/// Singular `bytes` (or the raw UTF-8 of a `string`: `getXBytes()`).
	pub fn get_bytes(&self, number: i32) -> Vec<u8> {
		match self.get_field(number) {
			Value::Bytes(b) => b,
			v => panic!("protobuf: not a string/bytes field: {:?}", v),
		}
	}

	/// Singular message: `getX()` (the default instance when unset).
	pub fn get_message(&self, number: i32) -> Msg {
		match self.get_field(number) {
			Value::Msg(m) => m,
			v => panic!("protobuf: not a message field: {:?}", v),
		}
	}

	/// Repeated 32-bit integer / enum field: `getXList()` (enum: `getXValueList()`).
	pub fn get_int_list(&self, number: i32) -> Vec<i32> {
		self.get_repeated(number).iter().map(Value::as_i32).collect()
	}

	pub fn get_long_list(&self, number: i32) -> Vec<i64> {
		self.get_repeated(number).iter().map(Value::as_i64).collect()
	}

	pub fn get_bool_list(&self, number: i32) -> Vec<bool> {
		self.get_repeated(number).iter().map(Value::as_bool).collect()
	}

	pub fn get_float_list(&self, number: i32) -> Vec<f32> {
		self.get_repeated(number).iter().map(Value::as_f32).collect()
	}

	pub fn get_double_list(&self, number: i32) -> Vec<f64> {
		self.get_repeated(number).iter().map(Value::as_f64).collect()
	}

	pub fn get_string_list(&self, number: i32) -> Vec<JStr> {
		self.get_repeated(number).iter().map(Value::as_jstr).collect()
	}

	pub fn get_bytes_list(&self, number: i32) -> Vec<Vec<u8>> {
		self.get_repeated(number).iter().map(|v| v.as_bytes().to_vec()).collect()
	}

	pub fn get_message_list(&self, number: i32) -> Vec<Msg> {
		self.get_repeated(number).iter().map(|v| v.as_msg().clone()).collect()
	}

	/// Repeated 32-bit integer / enum `getX(index)` (enum: `getXValue(index)`).
	pub fn get_int_at(&self, number: i32, index: i32) -> i32 {
		self.get_repeated_at(number, index).as_i32()
	}

	/// Repeated 64-bit integer `getX(index)`.
	pub fn get_long_at(&self, number: i32, index: i32) -> i64 {
		self.get_repeated_at(number, index).as_i64()
	}

	/// Repeated `string` `getX(index)`.
	pub fn get_string_at(&self, number: i32, index: i32) -> JStr {
		self.get_repeated_at(number, index).as_jstr()
	}

	/// Repeated message `getX(index)`.
	pub fn get_message_at(&self, number: i32, index: i32) -> Msg {
		self.get_repeated_at(number, index).as_msg().clone()
	}

	// size -----------------------------------------------------------------------------------

	/// The generated `getSerializedSize()` + `getUnknownFields().getSerializedSize()`.
	pub fn get_serialized_size(&self) -> i32 {
		let def = self.def;
		let mut size = 0;
		for (idx, fd) in def.fields.iter().enumerate() {
			match &self.slots[idx] {
				Slot::Repeated(list) => {
					if list.is_empty() {
						continue;
					}
					let tag_size = compute_tag_size(fd.number);
					if fd.is_packed(def.syntax) {
						let data_size: i32 = list.iter().map(|v| compute_value_size_no_tag(fd.ty, v)).sum();
						size += tag_size + compute_uint32_size_no_tag(data_size) + data_size;
					} else {
						for v in list {
							size += tag_size + compute_value_size_no_tag(fd.ty, v);
						}
					}
				}
				Slot::Single(v) => {
					if self.has_field(fd.number) {
						size += compute_tag_size(fd.number) + compute_value_size_no_tag(fd.ty, v);
					}
				}
				Slot::Unset => {}
			}
		}
		size + self.unknown_fields.get_serialized_size()
	}
}

// ---------------------------------------------------------------------------------------------
// UnknownFieldSet

/// `UnknownFieldSet.Field`: the values of one unknown field number, per wire type, in parse order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnknownField {
	varint: Vec<i64>,
	fixed32: Vec<i32>,
	fixed64: Vec<i64>,
	length_delimited: Vec<Vec<u8>>,
	group: Vec<UnknownFieldSet>,
}

impl UnknownField {
	pub fn get_varint_list(&self) -> &[i64] {
		&self.varint
	}

	pub fn get_fixed32_list(&self) -> &[i32] {
		&self.fixed32
	}

	pub fn get_fixed64_list(&self) -> &[i64] {
		&self.fixed64
	}

	pub fn get_length_delimited_list(&self) -> &[Vec<u8>] {
		&self.length_delimited
	}

	pub fn get_group_list(&self) -> &[UnknownFieldSet] {
		&self.group
	}

	/// `Field.getSerializedSize(fieldNumber)`.
	pub fn get_serialized_size(&self, field_number: i32) -> i32 {
		let tag = compute_tag_size(field_number);
		let mut result = 0;
		for &v in &self.varint {
			result += tag + compute_uint64_size_no_tag(v);
		}
		result += self.fixed32.len() as i32 * (tag + 4);
		result += self.fixed64.len() as i32 * (tag + 8);
		for v in &self.length_delimited {
			result += tag + compute_length_delimited_size_no_tag(v.len() as i32);
		}
		for g in &self.group {
			// `computeGroupSize`: start and end tag
			result += tag * 2 + g.get_serialized_size();
		}
		result
	}
}

/// `UnknownFieldSet`: fields sorted by number (`TreeMap`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UnknownFieldSet {
	fields: BTreeMap<i32, UnknownField>,
}

impl UnknownFieldSet {
	pub fn new() -> UnknownFieldSet {
		UnknownFieldSet { fields: BTreeMap::new() }
	}

	pub fn is_empty(&self) -> bool {
		self.fields.is_empty()
	}

	/// `asMap()`: `(number, field)` in ascending number order.
	pub fn fields(&self) -> impl Iterator<Item = (i32, &UnknownField)> {
		self.fields.iter().map(|(n, f)| (*n, f))
	}

	pub fn has_field(&self, number: i32) -> bool {
		self.fields.contains_key(&number)
	}

	pub fn get_field(&self, number: i32) -> Option<&UnknownField> {
		self.fields.get(&number)
	}

	fn field_mut(&mut self, number: i32) -> &mut UnknownField {
		self.fields.entry(number).or_default()
	}

	/// `Builder.mergeVarintField(number, value)`.
	pub fn merge_varint_field(&mut self, number: i32, value: i64) {
		self.field_mut(number).varint.push(value);
	}

	/// `Builder.mergeFieldFrom(tag, input)`: `false` for an end-group tag.
	pub fn merge_field_from(&mut self, tag: i32, input: &mut CodedInputStream) -> JResult<bool> {
		let number = get_tag_field_number(tag);
		match get_tag_wire_type(tag) {
			WIRETYPE_VARINT => {
				let v = input.read_int64()?;
				self.field_mut(number).varint.push(v);
				Ok(true)
			}
			WIRETYPE_FIXED64 => {
				let v = input.read_fixed64()?;
				self.field_mut(number).fixed64.push(v);
				Ok(true)
			}
			WIRETYPE_LENGTH_DELIMITED => {
				let v = input.read_bytes()?;
				self.field_mut(number).length_delimited.push(v);
				Ok(true)
			}
			WIRETYPE_START_GROUP => {
				// `input.readGroup(number, subBuilder, ExtensionRegistry.getEmptyRegistry())`
				let mut sub = UnknownFieldSet::new();
				input.read_group_with(number, |i| sub.merge_from(i))?;
				self.field_mut(number).group.push(sub);
				Ok(true)
			}
			WIRETYPE_END_GROUP => Ok(false),
			WIRETYPE_FIXED32 => {
				let v = input.read_fixed32()?;
				self.field_mut(number).fixed32.push(v);
				Ok(true)
			}
			_ => Err(invalid_wire_type()),
		}
	}

	/// `Builder.mergeFrom(CodedInputStream)`.
	pub fn merge_from(&mut self, input: &mut CodedInputStream) -> JResult<()> {
		loop {
			let tag = input.read_tag()?;
			if tag == 0 || !self.merge_field_from(tag, input)? {
				return Ok(());
			}
		}
	}

	/// `UnknownFieldSet.parseFrom(ByteString)` (TextFormat's nested-message probe):
	/// `mergeFrom(data.newCodedInput())` then `checkLastTagWas(0)`.
	pub fn parse_from_bytes(data: &[u8]) -> JResult<UnknownFieldSet> {
		let mut input = CodedInputStream::new_instance_byte_arr(data);
		let mut set = UnknownFieldSet::new();
		set.merge_from(&mut input)?;
		input.check_last_tag_was(0)?;
		Ok(set)
	}

	/// `getSerializedSize()`.
	pub fn get_serialized_size(&self) -> i32 {
		self.fields.iter().map(|(n, f)| f.get_serialized_size(*n)).sum()
	}
}

// ---------------------------------------------------------------------------------------------
// Sizes (`CodedOutputStream.compute*`)

/// `computeUInt32SizeNoTag`.
pub fn compute_uint32_size_no_tag(value: i32) -> i32 {
	let v = value as u32;
	if v & (!0u32 << 7) == 0 {
		1
	} else if v & (!0u32 << 14) == 0 {
		2
	} else if v & (!0u32 << 21) == 0 {
		3
	} else if v & (!0u32 << 28) == 0 {
		4
	} else {
		5
	}
}

/// `computeUInt64SizeNoTag`.
pub fn compute_uint64_size_no_tag(value: i64) -> i32 {
	let v = value as u64;
	if v == 0 {
		return 1;
	}
	let bits = 64 - v.leading_zeros() as i32;
	(bits + 6) / 7
}

/// `computeInt32SizeNoTag` (= `computeEnumSizeNoTag`): negative values take 10 bytes.
pub fn compute_int32_size_no_tag(value: i32) -> i32 {
	if value >= 0 {
		compute_uint32_size_no_tag(value)
	} else {
		10
	}
}

/// `computeTagSize(fieldNumber)`.
pub fn compute_tag_size(field_number: i32) -> i32 {
	compute_uint32_size_no_tag(make_tag(field_number, 0))
}

/// `computeLengthDelimitedFieldSize(length)`.
fn compute_length_delimited_size_no_tag(length: i32) -> i32 {
	compute_uint32_size_no_tag(length) + length
}

/// `encodeZigZag32`.
fn encode_zig_zag32(n: i32) -> i32 {
	(n << 1) ^ (n >> 31)
}

/// `encodeZigZag64`.
fn encode_zig_zag64(n: i64) -> i64 {
	(n << 1) ^ (n >> 63)
}

/// Size of one value without its tag.
fn compute_value_size_no_tag(ty: FieldType, v: &Value) -> i32 {
	match ty {
		FieldType::Double | FieldType::Fixed64 | FieldType::SFixed64 => 8,
		FieldType::Float | FieldType::Fixed32 | FieldType::SFixed32 => 4,
		FieldType::Bool => 1,
		FieldType::Int64 | FieldType::UInt64 => compute_uint64_size_no_tag(v.as_i64()),
		FieldType::Int32 | FieldType::Enum(_) => compute_int32_size_no_tag(v.as_i32()),
		FieldType::UInt32 => compute_uint32_size_no_tag(v.as_i32()),
		FieldType::SInt32 => compute_uint32_size_no_tag(encode_zig_zag32(v.as_i32())),
		FieldType::SInt64 => compute_uint64_size_no_tag(encode_zig_zag64(v.as_i64())),
		FieldType::String | FieldType::Bytes => compute_length_delimited_size_no_tag(v.as_bytes().len() as i32),
		FieldType::Message(_) => compute_length_delimited_size_no_tag(v.as_msg().get_serialized_size()),
	}
}

#[cfg(test)]
mod tests {
	//! Fixtures: byte inputs parsed with the real aapt2-proto 9.2.1 / bundletool 1.18.3 classes on
	//! protobuf-java 3.25.3 (`M.parseFrom(byte[])`, then `getSerializedSize()` / getters /
	//! exception `toString()`); the expected values below are what that run printed. The schemas
	//! are transcriptions of the real messages (subsets of fields where noted).
	use super::*;
	use jadx_java::java::exceptions::java_try;

	// aapt.pb.Reference (Resources.proto, proto3)
	static REFERENCE_TYPE: EnumDef =
		EnumDef { name: "Type", closed: false, values: &[("REFERENCE", 0), ("ATTRIBUTE", 1)] };
	static BOOLEAN: MsgDef = MsgDef {
		name: "aapt.pb.Boolean",
		syntax: Syntax::Proto3,
		fields: &[FieldDef { name: "value", number: 1, ty: FieldType::Bool, repeated: false, oneof: None }],
		oneofs: &[],
	};
	static REFERENCE: MsgDef = MsgDef {
		name: "aapt.pb.Reference",
		syntax: Syntax::Proto3,
		fields: &[
			FieldDef { name: "type", number: 1, ty: FieldType::Enum(&REFERENCE_TYPE), repeated: false, oneof: None },
			FieldDef { name: "id", number: 2, ty: FieldType::UInt32, repeated: false, oneof: None },
			FieldDef { name: "name", number: 3, ty: FieldType::String, repeated: false, oneof: None },
			FieldDef { name: "private", number: 4, ty: FieldType::Bool, repeated: false, oneof: None },
			FieldDef { name: "is_dynamic", number: 5, ty: FieldType::Message(&BOOLEAN), repeated: false, oneof: None },
			FieldDef { name: "type_flags", number: 6, ty: FieldType::UInt32, repeated: false, oneof: None },
			FieldDef { name: "allow_raw", number: 7, ty: FieldType::Bool, repeated: false, oneof: None },
		],
		oneofs: &[],
	};
	static EMPTY_MSG: MsgDef = MsgDef { name: "aapt.pb.String", syntax: Syntax::Proto3, fields: &[], oneofs: &[] };
	static PRIMITIVE: MsgDef = MsgDef {
		name: "aapt.pb.Primitive",
		syntax: Syntax::Proto3,
		fields: &[
			FieldDef { name: "null_value", number: 1, ty: FieldType::Message(&EMPTY_MSG), repeated: false, oneof: Some(0) },
			FieldDef { name: "empty_value", number: 2, ty: FieldType::Message(&EMPTY_MSG), repeated: false, oneof: Some(0) },
			FieldDef { name: "float_value", number: 3, ty: FieldType::Float, repeated: false, oneof: Some(0) },
			FieldDef { name: "dimension_value", number: 13, ty: FieldType::UInt32, repeated: false, oneof: Some(0) },
			FieldDef { name: "fraction_value", number: 14, ty: FieldType::UInt32, repeated: false, oneof: Some(0) },
			FieldDef { name: "int_decimal_value", number: 6, ty: FieldType::Int32, repeated: false, oneof: Some(0) },
			FieldDef { name: "int_hexadecimal_value", number: 7, ty: FieldType::UInt32, repeated: false, oneof: Some(0) },
			FieldDef { name: "boolean_value", number: 8, ty: FieldType::Bool, repeated: false, oneof: Some(0) },
			FieldDef { name: "color_argb8_value", number: 9, ty: FieldType::UInt32, repeated: false, oneof: Some(0) },
			FieldDef { name: "color_rgb8_value", number: 10, ty: FieldType::UInt32, repeated: false, oneof: Some(0) },
			FieldDef { name: "color_argb4_value", number: 11, ty: FieldType::UInt32, repeated: false, oneof: Some(0) },
			FieldDef { name: "color_rgb4_value", number: 12, ty: FieldType::UInt32, repeated: false, oneof: Some(0) },
			FieldDef { name: "dimension_value_deprecated", number: 4, ty: FieldType::Float, repeated: false, oneof: Some(0) },
			FieldDef { name: "fraction_value_deprecated", number: 5, ty: FieldType::Float, repeated: false, oneof: Some(0) },
		],
		oneofs: &["oneof_value"],
	};
	// aapt.pb.Item: oneof members 3..6 omitted (String / RawString / … are irrelevant here)
	static ITEM: MsgDef = MsgDef {
		name: "aapt.pb.Item",
		syntax: Syntax::Proto3,
		fields: &[
			FieldDef { name: "ref", number: 1, ty: FieldType::Message(&REFERENCE), repeated: false, oneof: Some(0) },
			FieldDef { name: "str", number: 2, ty: FieldType::Message(&EMPTY_MSG), repeated: false, oneof: Some(0) },
			FieldDef { name: "prim", number: 7, ty: FieldType::Message(&PRIMITIVE), repeated: false, oneof: Some(0) },
			FieldDef { name: "flag_status", number: 8, ty: FieldType::UInt32, repeated: false, oneof: None },
			FieldDef { name: "flag_negated", number: 9, ty: FieldType::Bool, repeated: false, oneof: None },
			FieldDef { name: "flag_name", number: 10, ty: FieldType::String, repeated: false, oneof: None },
		],
		oneofs: &["value"],
	};
	// android.bundle.MasterResources / AssetModulesConfig (config.proto, proto3)
	static MASTER_RESOURCES: MsgDef = MsgDef {
		name: "android.bundle.MasterResources",
		syntax: Syntax::Proto3,
		fields: &[
			FieldDef { name: "resource_ids", number: 1, ty: FieldType::Int32, repeated: true, oneof: None },
			FieldDef { name: "resource_names", number: 2, ty: FieldType::String, repeated: true, oneof: None },
		],
		oneofs: &[],
	};
	static ASSET_MODULES_CONFIG: MsgDef = MsgDef {
		name: "android.bundle.AssetModulesConfig",
		syntax: Syntax::Proto3,
		fields: &[
			FieldDef { name: "app_version", number: 1, ty: FieldType::Int64, repeated: true, oneof: None },
			FieldDef { name: "asset_version_tag", number: 2, ty: FieldType::String, repeated: false, oneof: None },
		],
		oneofs: &[],
	};
	// app_dependencies.proto (proto2)
	static LIBRARY_DEPENDENCIES: MsgDef = MsgDef {
		name: "android.bundle.LibraryDependencies",
		syntax: Syntax::Proto2,
		fields: &[
			FieldDef { name: "library_index", number: 1, ty: FieldType::Int32, repeated: false, oneof: None },
			FieldDef { name: "library_dep_index", number: 2, ty: FieldType::Int32, repeated: true, oneof: None },
		],
		oneofs: &[],
	};
	static MODULE_DEPENDENCIES: MsgDef = MsgDef {
		name: "android.bundle.ModuleDependencies",
		syntax: Syntax::Proto2,
		fields: &[
			FieldDef { name: "module_name", number: 1, ty: FieldType::String, repeated: false, oneof: None },
			FieldDef { name: "dependency_index", number: 2, ty: FieldType::Int32, repeated: true, oneof: None },
		],
		oneofs: &[],
	};
	static MAVEN_LIBRARY: MsgDef = MsgDef {
		name: "android.bundle.MavenLibrary",
		syntax: Syntax::Proto2,
		fields: &[
			FieldDef { name: "group_id", number: 1, ty: FieldType::String, repeated: false, oneof: None },
			FieldDef { name: "artifact_id", number: 2, ty: FieldType::String, repeated: false, oneof: None },
			FieldDef { name: "packaging", number: 3, ty: FieldType::String, repeated: false, oneof: None },
			FieldDef { name: "classifier", number: 4, ty: FieldType::String, repeated: false, oneof: None },
			FieldDef { name: "version", number: 5, ty: FieldType::String, repeated: false, oneof: None },
		],
		oneofs: &[],
	};
	static UNITY_LIBRARY: MsgDef = MsgDef {
		name: "android.bundle.UnityLibrary",
		syntax: Syntax::Proto2,
		fields: &[
			FieldDef { name: "package_name", number: 1, ty: FieldType::String, repeated: false, oneof: None },
			FieldDef { name: "version", number: 2, ty: FieldType::String, repeated: false, oneof: None },
		],
		oneofs: &[],
	};
	static DIGESTS: MsgDef = MsgDef {
		name: "android.bundle.Library.Digests",
		syntax: Syntax::Proto2,
		fields: &[FieldDef { name: "sha256", number: 1, ty: FieldType::Bytes, repeated: false, oneof: None }],
		oneofs: &[],
	};
	static INT32_VALUE: MsgDef = MsgDef {
		name: "google.protobuf.Int32Value",
		syntax: Syntax::Proto3,
		fields: &[FieldDef { name: "value", number: 1, ty: FieldType::Int32, repeated: false, oneof: None }],
		oneofs: &[],
	};
	static LIBRARY: MsgDef = MsgDef {
		name: "android.bundle.Library",
		syntax: Syntax::Proto2,
		fields: &[
			FieldDef { name: "maven_library", number: 1, ty: FieldType::Message(&MAVEN_LIBRARY), repeated: false, oneof: Some(0) },
			FieldDef { name: "unity_library", number: 4, ty: FieldType::Message(&UNITY_LIBRARY), repeated: false, oneof: Some(0) },
			FieldDef { name: "digests", number: 2, ty: FieldType::Message(&DIGESTS), repeated: false, oneof: None },
			FieldDef { name: "repo_index", number: 3, ty: FieldType::Message(&INT32_VALUE), repeated: false, oneof: None },
		],
		oneofs: &["library_oneof"],
	};
	static APP_DEPENDENCIES: MsgDef = MsgDef {
		name: "android.bundle.AppDependencies",
		syntax: Syntax::Proto2,
		fields: &[FieldDef { name: "library", number: 1, ty: FieldType::Message(&LIBRARY), repeated: true, oneof: None }],
		oneofs: &[],
	};
	// synthetic: closed enum (no proto2 enum is reachable in the transcribed files)
	static CLOSED_ENUM: EnumDef = EnumDef { name: "Kind", closed: true, values: &[("FIRST", 3), ("SECOND", 5)] };
	static CLOSED: MsgDef = MsgDef {
		name: "test.Closed",
		syntax: Syntax::Proto2,
		fields: &[
			FieldDef { name: "kind", number: 1, ty: FieldType::Enum(&CLOSED_ENUM), repeated: false, oneof: None },
			FieldDef { name: "kinds", number: 2, ty: FieldType::Enum(&CLOSED_ENUM), repeated: true, oneof: None },
			FieldDef { name: "s", number: 3, ty: FieldType::SInt64, repeated: false, oneof: None },
			FieldDef { name: "f", number: 4, ty: FieldType::Fixed64, repeated: false, oneof: None },
		],
		oneofs: &[],
	};

	fn h(s: &str) -> Vec<u8> {
		let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
		(0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
	}

	fn parse(def: &'static MsgDef, hex: &str) -> Msg {
		Msg::parse_from_bytes(def, &h(hex)).unwrap()
	}

	fn err(def: &'static MsgDef, hex: &str) -> String {
		Msg::parse_from_bytes(def, &h(hex)).unwrap_err().to_string()
	}

	const TRUNCATED: &str = "com.google.protobuf.InvalidProtocolBufferException: While parsing a protocol message, \
		the input ended unexpectedly in the middle of a field.  This could mean either that the input has been \
		truncated or that an embedded message misreported its own length.";

	#[test]
	fn oneof_message_member_keeps_its_builder() {
		// A: ref {name: "a"}, str {}, ref {id: 5} → `ref { id: 5 name: "a" }`, size 7
		let m = parse(&ITEM, "0a03 1a0161 1200 0a02 1005");
		assert_eq!(m.get_oneof_case(0), 1);
		assert!(m.has_field(1) && !m.has_field(2));
		let r = m.get_message(1);
		assert_eq!((r.get_int(2), r.get_string(3).to_string()), (5, "a".to_string()));
		assert_eq!(m.get_serialized_size(), 7);
		// A2: ref {name: "a"}, str {} → `str {}`, size 2
		let m = parse(&ITEM, "0a03 1a0161 1200");
		assert_eq!(m.get_oneof_case(0), 2);
		assert_eq!(m.get_message(1), Msg::default_instance(&REFERENCE));
		assert_eq!(m.get_serialized_size(), 2);
		// M (proto2): maven {group_id ""}, unity {package_name ""}, maven {artifact_id ""} →
		// `maven_library { group_id: "" artifact_id: "" }`, size 6
		let m = parse(&LIBRARY, "0a020a00 22020a00 0a021200");
		assert_eq!(m.get_oneof_case(0), 1);
		let mvn = m.get_message(1);
		assert!(mvn.has_field(1) && mvn.has_field(2) && !mvn.has_field(3));
		assert_eq!(m.get_serialized_size(), 6);
		// M2: `unity_library { package_name: "" }`, size 4
		let m = parse(&LIBRARY, "0a020a00 22020a00");
		assert_eq!((m.get_oneof_case(0), m.get_serialized_size()), (4, 4));
	}

	#[test]
	fn oneof_scalars() {
		// D: float 1.0 then int_decimal -1 → `int_decimal_value: -1`, size 11
		let m = parse(&PRIMITIVE, "1d0000803f 30ffffffffffffffffff01");
		assert_eq!((m.get_oneof_case(0), m.get_int(6), m.get_serialized_size()), (6, -1, 11));
		assert_eq!(m.get_float(3), 0.0);
		// D2: float 0.0 is present as the case → `float_value: 0.0`, size 5
		let m = parse(&PRIMITIVE, "1d00000000");
		assert_eq!((m.get_oneof_case(0), m.get_serialized_size()), (3, 5));
		assert_eq!(m.present_fields().len(), 1);
		// D3: null_value {} then float 1.0 → `float_value: 1.0`, size 5
		let m = parse(&PRIMITIVE, "0a00 1d0000803f");
		assert_eq!((m.get_oneof_case(0), m.get_float(3), m.get_serialized_size()), (3, 1.0, 5));
		assert!(!m.has_field(1));
	}

	#[test]
	fn open_enum_and_wrong_wire_type() {
		// B: `type: UNKNOWN_ENUM_VALUE_Type_7`, size 2
		let m = parse(&REFERENCE, "0807");
		assert_eq!((m.get_enum_value(1), m.get_serialized_size()), (7, 2));
		// B2: field 1 as fixed32 → unknown `1: 0x00000001`; then type 2. size 7
		let m = parse(&REFERENCE, "0d01000000 0802");
		assert_eq!(m.get_enum_value(1), 2);
		assert_eq!(m.get_unknown_fields().get_field(1).unwrap().get_fixed32_list(), &[1]);
		assert_eq!(m.get_serialized_size(), 7);
	}

	#[test]
	fn proto3_implicit_presence() {
		// E: every field explicitly zero → nothing present, size 0
		let m = parse(&REFERENCE, "0800 1000 1a00 2000");
		assert_eq!(m.get_serialized_size(), 0);
		assert!(m.present_fields().is_empty());
		assert!(!m.has_field(1) && !m.has_field(3));
		// O: uint32 0x80000000 → `flag_status: 2147483648`, size 6
		let m = parse(&ITEM, "4080808080 08");
		assert_eq!((m.get_int(8), m.get_serialized_size()), (i32::MIN, 6));
	}

	#[test]
	fn proto2_presence_packed_and_strings() {
		// F: `library_index: 0`, size 2
		let m = parse(&LIBRARY_DEPENDENCIES, "0800");
		assert!(m.has_field(1));
		assert_eq!(m.get_serialized_size(), 2);
		// F2: unpacked 1 + packed [2, 3] → three elements, serialized unpacked: size 6
		let m = parse(&LIBRARY_DEPENDENCIES, "1001 12020203");
		assert_eq!(m.get_int_list(2), vec![1, 2, 3]);
		assert!(!m.has_field(1));
		assert_eq!(m.get_serialized_size(), 6);
		// F3: proto2 string with invalid UTF-8 parses; getter = U+FFFD + '(' ; size 4
		let m = parse(&MODULE_DEPENDENCIES, "0a02c328");
		assert_eq!(&*m.get_string(1).as_utf16(), &[0xFFFD, '(' as u16]);
		assert_eq!(m.get_bytes(1), vec![0xc3, 0x28]);
		assert_eq!(m.get_serialized_size(), 4);
		// N: repo_index {value: 5} + unknown 2: 1 inside → size 6
		let m = parse(&LIBRARY, "1a020805 1a021001");
		let ri = m.get_message(3);
		assert_eq!(ri.get_int(1), 5);
		assert_eq!(ri.get_unknown_fields().get_field(2).unwrap().get_varint_list(), &[1]);
		assert_eq!(m.get_serialized_size(), 6);
	}

	#[test]
	fn proto3_repeated_packed() {
		// G: ids 1, 2, -1 unpacked + one empty name → size 16
		let m = parse(&MASTER_RESOURCES, "0801 0802 08ffffffffffffffffff01 1200");
		assert_eq!(m.get_int_list(1), vec![1, 2, -1]);
		assert_eq!(m.get_string_list(2).len(), 1);
		assert_eq!(m.get_serialized_size(), 16);
		// G2: packed int64 [1, 2, 3] → size 5
		let m = parse(&ASSET_MODULES_CONFIG, "0a03 01 02 03");
		assert_eq!((m.get_long_list(1), m.get_serialized_size()), (vec![1, 2, 3], 5));
	}

	#[test]
	fn unknown_fields() {
		// H: varint 127:1, 247:127, fixed32 248, fixed64 249, two length-delimited 250, group 251,
		// then type -1 (10-byte varint) → size 48
		let m = parse(
			&REFERENCE,
			"f80701 b80f7f c50f01020304 c90f0102030405060708 d20f020801 d20f01ff db0f0801dc0f 08ffffffffffffffffff01",
		);
		assert_eq!(m.get_enum_value(1), -1);
		let u = m.get_unknown_fields();
		assert_eq!(u.fields().map(|(n, _)| n).collect::<Vec<_>>(), vec![127, 247, 248, 249, 250, 251]);
		assert_eq!(u.get_field(248).unwrap().get_fixed32_list(), &[0x04030201]);
		assert_eq!(u.get_field(249).unwrap().get_fixed64_list(), &[0x0807060504030201]);
		assert_eq!(u.get_field(250).unwrap().get_length_delimited_list(), &[vec![0x08, 0x01], vec![0xff]]);
		let g = &u.get_field(251).unwrap().get_group_list()[0];
		assert_eq!(g.get_field(1).unwrap().get_varint_list(), &[1]);
		assert_eq!(m.get_serialized_size(), 48);
		assert!(UnknownFieldSet::parse_from_bytes(&[0x08, 0x01]).is_ok());
		assert!(UnknownFieldSet::parse_from_bytes(&[0xff]).is_err());
	}

	#[test]
	fn errors() {
		// C: proto3 string with invalid UTF-8
		assert_eq!(err(&ITEM, "5201ff"), "com.google.protobuf.InvalidProtocolBufferException: Protocol message had invalid UTF-8.");
		// I / I2: nested message longer than the input
		assert_eq!(err(&ITEM, "0a051001"), TRUNCATED);
		assert_eq!(err(&ITEM, "0a01"), TRUNCATED);
		// J: end-group tag at top level
		assert_eq!(
			err(&ITEM, "0c"),
			"com.google.protobuf.InvalidProtocolBufferException: Protocol message end-group tag did not match expected tag."
		);
		// K: wire type 7
		assert_eq!(
			err(&ITEM, "0f"),
			"com.google.protobuf.InvalidProtocolBufferException$InvalidWireTypeException: Protocol message tag had invalid wire type."
		);
		// L: tag zero
		assert_eq!(err(&ITEM, "00"), "com.google.protobuf.InvalidProtocolBufferException: Protocol message contained an invalid tag (zero).");
	}

	#[test]
	fn closed_enum() {
		// unknown numbers go to the unknown varints (sign-extended), known ones stay
		let m = parse(&CLOSED, "0803 0807 08ffffffffffffffffff01 1003 1004 12020305");
		assert_eq!(m.get_enum_value(1), 3);
		assert_eq!(m.get_int_list(2), vec![3, 3, 5]);
		assert_eq!(m.get_unknown_fields().get_field(1).unwrap().get_varint_list(), &[7, -1]);
		assert_eq!(m.get_unknown_fields().get_field(2).unwrap().get_varint_list(), &[4]);
		// unset closed enum reads as its first value
		assert_eq!(Msg::default_instance(&CLOSED).get_enum_value(1), 3);
		// sint64 / fixed64 sizes: field 1 (2) + 1 (2) + 1 (11) + unpacked 2 (2+2+2) + unknown 2 (2)
		assert_eq!(m.get_serialized_size(), 2 + 2 + 11 + 6 + 2);
		let m = parse(&CLOSED, "1803 21 0100000000000000");
		assert_eq!((m.get_long(3), m.get_long(4)), (-2, 1));
		assert_eq!(m.get_serialized_size(), 2 + 9);
	}

	#[test]
	fn index_out_of_bounds_texts() {
		let text = |f: Box<dyn FnOnce()>| -> String {
			java_try(|| {
				f();
				Ok(())
			})
			.unwrap_err()
			.to_string()
		};
		let mr = parse(&MASTER_RESOURCES, "0801");
		let names = parse(&MASTER_RESOURCES, "12016112016a");
		let deps = parse(&APP_DEPENDENCIES, "0a00");
		let empty = Msg::default_instance(&APP_DEPENDENCIES);
		assert_eq!(text(Box::new(move || {
			mr.get_int_at(1, 3);
		})), "java.lang.IndexOutOfBoundsException: Index:3, Size:1");
		let mr = parse(&MASTER_RESOURCES, "0801");
		assert_eq!(text(Box::new(move || {
			mr.get_int_at(1, -1);
		})), "java.lang.IndexOutOfBoundsException: Index:-1, Size:1");
		let mr = parse(&MASTER_RESOURCES, "0801");
		assert_eq!(text(Box::new(move || {
			mr.get_string_at(2, 3);
		})), "java.lang.IndexOutOfBoundsException: Index: 3");
		assert_eq!(text(Box::new(move || {
			names.get_string_at(2, 5);
		})), "java.lang.IndexOutOfBoundsException: Index 5 out of bounds for length 2");
		assert_eq!(text(Box::new(move || {
			empty.get_message_at(1, 0);
		})), "java.lang.IndexOutOfBoundsException: Index: 0");
		assert_eq!(text(Box::new(move || {
			deps.get_message_at(1, 2);
		})), "java.lang.IndexOutOfBoundsException: Index 2 out of bounds for length 1");
	}

	#[test]
	fn parse_from_input_stream() {
		use jadx_java::java::io::ByteArrayInputStream;
		let bytes = h("0a03 1a0161 1200 0a02 1005");
		let mut is = ByteArrayInputStream::new(bytes.iter().map(|&b| b as i8).collect());
		let m = Msg::parse_from_input_stream(&ITEM, &mut is).unwrap();
		assert_eq!(m, parse(&ITEM, "0a03 1a0161 1200 0a02 1005"));
		let mut is = ByteArrayInputStream::new(vec![0x0a, 0x05, 0x10, 0x01]);
		assert_eq!(Msg::parse_from_input_stream(&ITEM, &mut is).unwrap_err().to_string(), TRUNCATED);
	}

	#[test]
	fn sizes() {
		assert_eq!(compute_uint32_size_no_tag(127), 1);
		assert_eq!(compute_uint32_size_no_tag(128), 2);
		assert_eq!(compute_uint32_size_no_tag(-1), 5);
		assert_eq!(compute_uint64_size_no_tag(-1), 10);
		assert_eq!(compute_uint64_size_no_tag(1 << 35), 6);
		assert_eq!(compute_int32_size_no_tag(-1), 10);
		assert_eq!(compute_tag_size(15), 1);
		assert_eq!(compute_tag_size(16), 2);
		assert_eq!(compute_tag_size(536870911), 5);
	}
}
