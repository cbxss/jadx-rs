//! Stand-in for `org.jetbrains.kotlin:kotlin-metadata-jvm:2.3.10` (PORTING.md "External
//! libraries"), the library the jadx-kotlin-metadata plugin reads `kotlin.Metadata` with.
//!
//! Read side only, and only the part of the model the plugin looks at: `KotlinClassMetadata`
//! (`readLenient`), `KmClass` (flags, functions, properties, companion object), `KmFunction`
//! (name, value parameters, JVM signature), `KmProperty` (name, JVM field signature) and
//! `KmValueParameter` (name). The decoding follows the library classes it replaces:
//! `JvmReadUtils.readMetadataImpl` (version check, kind dispatch, exception wrapping),
//! `BitEncoding.decodeBytes` / `UtfEncodingKt.stringsToBytes` (d1 → bytes),
//! `JvmProtoBufUtil.readClassDataFrom` (delimited `StringTableTypes` + `ProtoBuf.Class`),
//! `JvmNameResolverBase.getString` (string table records), `JvmProtoBufUtil.getJvmMethodSignature`
//! / `getJvmFieldSignature` / `mapTypeDefault`, `ClassMapperLite.mapClass`,
//! `ProtoTypeTableUtilKt` (`returnType` / `receiverType` / `type` lookups through the type table)
//! and the protobuf-lite wire format (merge of repeated singular messages, packed and unpacked
//! repeated scalars, unknown fields skipped).
//!
//! Parts of the model the plugin never reads (type parameters, supertypes, constructors, type
//! aliases, annotations, contracts, version requirements, enum entries, ...) are skipped as
//! unknown fields instead of being decoded; the library would only differ by throwing on
//! malformed data inside them. Kinds other than `CLASS_KIND` are not decoded either (the plugin
//! only uses `KotlinClassMetadata.Class`).

use std::sync::LazyLock;

use crate::java::exceptions::{
	ThrowableClass, ILLEGAL_ARGUMENT_EXCEPTION, ILLEGAL_STATE_EXCEPTION, INDEX_OUT_OF_BOUNDS_EXCEPTION, IO_EXCEPTION,
};
use std::collections::HashMap;
use crate::java::{JResult, JStr, JStrBuilder, JavaThrowable};

/// `kotlin.metadata.InconsistentKotlinMetadataException extends IllegalArgumentException`.
pub static INCONSISTENT_KOTLIN_METADATA_EXCEPTION: ThrowableClass = ThrowableClass {
	name: "kotlin.metadata.InconsistentKotlinMetadataException",
	parent: Some(&ILLEGAL_ARGUMENT_EXCEPTION),
};

/// `kotlin.metadata.internal.protobuf.InvalidProtocolBufferException extends IOException`.
pub static INVALID_PROTOCOL_BUFFER_EXCEPTION: ThrowableClass = ThrowableClass {
	name: "kotlin.metadata.internal.protobuf.InvalidProtocolBufferException",
	parent: Some(&IO_EXCEPTION),
};

/// `KotlinClassMetadata.CLASS_KIND` .. `MULTI_FILE_CLASS_PART_KIND`.
pub const CLASS_KIND: i32 = 1;
pub const FILE_FACADE_KIND: i32 = 2;
pub const SYNTHETIC_CLASS_KIND: i32 = 3;
pub const MULTI_FILE_CLASS_FACADE_KIND: i32 = 4;
pub const MULTI_FILE_CLASS_PART_KIND: i32 = 5;

// ---------------------------------------------------------------------------------------------
// kotlin.Metadata
// ---------------------------------------------------------------------------------------------

/// The `kotlin.Metadata` annotation instance built by `JvmMetadataUtil.Metadata(...)`.
#[derive(Clone)]
pub struct Metadata {
	k: i32,
	mv: Vec<i32>,
	bv: Vec<i32>,
	d1: Vec<JStr>,
	d2: Vec<JStr>,
	xs: JStr,
	pn: JStr,
	xi: i32,
}

impl Metadata {
	/// `JvmMetadataUtil.Metadata(kind, metadataVersion, data1, data2, extraString, packageName,
	/// extraInt)`: null arguments take the annotation defaults.
	pub fn new(
		kind: Option<i32>,
		metadata_version: Option<Vec<i32>>,
		data1: Option<Vec<JStr>>,
		data2: Option<Vec<JStr>>,
		extra_string: Option<JStr>,
		package_name: Option<JStr>,
		extra_int: Option<i32>,
	) -> Metadata {
		Metadata {
			k: kind.unwrap_or(1),
			mv: metadata_version.unwrap_or_default(),
			bv: vec![1, 0, 3],
			d1: data1.unwrap_or_default(),
			d2: data2.unwrap_or_default(),
			xs: extra_string.unwrap_or_else(|| JStr::from("")),
			pn: package_name.unwrap_or_else(|| JStr::from("")),
			xi: extra_int.unwrap_or(0),
		}
	}

	pub fn k(&self) -> i32 {
		self.k
	}

	pub fn mv(&self) -> &[i32] {
		&self.mv
	}

	pub fn d1(&self) -> &[JStr] {
		&self.d1
	}

	pub fn d2(&self) -> &[JStr] {
		&self.d2
	}

	pub fn xs(&self) -> &JStr {
		&self.xs
	}

	pub fn pn(&self) -> &JStr {
		&self.pn
	}

	pub fn xi(&self) -> i32 {
		self.xi
	}
}

// ---------------------------------------------------------------------------------------------
// Km model (subset)
// ---------------------------------------------------------------------------------------------

/// `kotlin.metadata.jvm.JvmMethodSignature` (data class `(name, descriptor)`).
#[derive(Clone, PartialEq, Eq)]
pub struct JvmMethodSignature {
	pub name: JStr,
	pub descriptor: JStr,
}

impl JvmMethodSignature {
	/// `toString()`: `name + descriptor`.
	pub fn to_jstring(&self) -> JStr {
		self.name.concat(&self.descriptor)
	}
}

/// `kotlin.metadata.jvm.JvmFieldSignature` (data class `(name, descriptor)`).
#[derive(Clone, PartialEq, Eq)]
pub struct JvmFieldSignature {
	pub name: JStr,
	pub descriptor: JStr,
}

impl JvmFieldSignature {
	/// `toString()`: `name + ':' + descriptor`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&self.name);
		sb.append_char(':' as u16);
		sb.append(&self.descriptor);
		sb.build()
	}
}

/// `kotlin.metadata.KmValueParameter` (subset).
#[derive(Clone)]
pub struct KmValueParameter {
	pub name: JStr,
}

/// `kotlin.metadata.KmFunction` (subset) with its JVM extension `signature`.
#[derive(Clone)]
pub struct KmFunction {
	pub name: JStr,
	pub value_parameters: Vec<KmValueParameter>,
	/// `KmFunction.signature` (JVM extension).
	pub signature: Option<JvmMethodSignature>,
}

/// `kotlin.metadata.KmProperty` (subset) with its JVM extension `fieldSignature`.
#[derive(Clone)]
pub struct KmProperty {
	pub name: JStr,
	/// `KmProperty.fieldSignature` (JVM extension).
	pub field_signature: Option<JvmFieldSignature>,
}

/// `kotlin.metadata.KmClass` (subset).
#[derive(Clone)]
pub struct KmClass {
	pub flags: i32,
	pub functions: Vec<KmFunction>,
	pub properties: Vec<KmProperty>,
	pub companion_object: Option<JStr>,
}

/// `Flags.IS_DATA`: `booleanAfter(IS_INNER)`; HAS_ANNOTATIONS(1) + VISIBILITY(3) + MODALITY(2) +
/// CLASS_KIND(3) + IS_INNER(1) bits come before it.
const IS_DATA_BIT: i32 = 10;

impl KmClass {
	/// `KmClass.isData` (`Attributes.isData`).
	pub fn is_data(&self) -> bool {
		(self.flags >> IS_DATA_BIT) & 1 != 0
	}
}

/// `kotlin.metadata.jvm.KotlinClassMetadata` (sealed class).
pub enum KotlinClassMetadata {
	Class { km_class: KmClass },
	FileFacade,
	SyntheticClass,
	MultiFileClassFacade,
	MultiFileClassPart,
	Unknown,
}

/// `KotlinClassMetadata.readLenient(annotationData)` → `JvmReadUtils.readMetadataImpl(.., true)`.
/// Throws like the library: `IllegalArgumentException` for an unreadable version,
/// `InconsistentKotlinMetadataException` for malformed data.
pub fn read_lenient(annotation_data: &Metadata) -> KotlinClassMetadata {
	read_metadata_impl(annotation_data, true)
}

fn read_metadata_impl(annotation_data: &Metadata, lenient: bool) -> KotlinClassMetadata {
	check_metadata_version_for_read(annotation_data, lenient);
	let result: JResult<KotlinClassMetadata> = match annotation_data.k() {
		CLASS_KIND => read_km_class(annotation_data).map(|km_class| KotlinClassMetadata::Class { km_class }),
		// Not decoded: the plugin only reads `KotlinClassMetadata.Class` (module doc).
		FILE_FACADE_KIND => Ok(KotlinClassMetadata::FileFacade),
		SYNTHETIC_CLASS_KIND => Ok(KotlinClassMetadata::SyntheticClass),
		MULTI_FILE_CLASS_FACADE_KIND => Ok(KotlinClassMetadata::MultiFileClassFacade),
		MULTI_FILE_CLASS_PART_KIND => Ok(KotlinClassMetadata::MultiFileClassPart),
		_ => Ok(KotlinClassMetadata::Unknown),
	};
	match result {
		Ok(v) => v,
		Err(e) if e.is_instance_of(&ILLEGAL_ARGUMENT_EXCEPTION) => crate::java::exceptions::throw(e),
		Err(e) => crate::java::exceptions::throw(
			JavaThrowable::new(
				&INCONSISTENT_KOTLIN_METADATA_EXCEPTION,
				"Exception occurred when reading Kotlin metadata",
			)
			.with_cause(e),
		),
	}
}

/// `JvmReadUtils.checkMetadataVersionForRead` + `throwIfNotCompatible` (lenient: at least 1.1.0).
fn check_metadata_version_for_read(annotation_data: &Metadata, lenient: bool) {
	let mv = annotation_data.mv();
	if mv.is_empty() {
		crate::jthrow!(
			ILLEGAL_ARGUMENT_EXCEPTION,
			"Provided Metadata instance does not have metadataVersion in it and therefore is malformed and cannot be read."
		);
	}
	let major = mv.first().copied().unwrap_or(-1);
	let minor = mv.get(1).copied().unwrap_or(-1);
	let patch = mv.get(2).copied().unwrap_or(-1);
	// BinaryVersion.isAtLeast(1, 1, 0)
	let is_at_least_110 = if major > 1 {
		true
	} else if major < 1 {
		false
	} else if minor > 1 {
		true
	} else {
		minor >= 1 && patch >= 0
	};
	// JAVA: `lenient ? isAtLeast110 : isCompatibleWithCurrentCompilerVersion()`; jadx only reads
	// leniently (`readLenient`), the strict branch is not part of this stand-in.
	let is_compatible = if lenient { is_at_least_110 } else { unreachable!("KotlinClassMetadata.readStrict is not used by jadx") };
	if !is_compatible {
		let mut version = JStrBuilder::new();
		for (i, n) in mv.iter().enumerate() {
			if i > 0 {
				version.append_char('.' as u16);
			}
			version.append_str(&n.to_string());
		}
		crate::jthrow!(
			ILLEGAL_ARGUMENT_EXCEPTION,
			"Provided Metadata instance has version {}, while minimum supported version is 1.1.0 (Kotlin 1.0).",
			version.build()
		);
	}
}

/// `JvmReadUtils.readKmClass(annotationData)`.
fn read_km_class(annotation_data: &Metadata) -> JResult<KmClass> {
	// JvmExceptionUtilsKt.requireNotEmpty
	if annotation_data.d1().is_empty() {
		return Err(JavaThrowable::new(
			&INCONSISTENT_KOTLIN_METADATA_EXCEPTION,
			"Metadata is missing: kotlin.Metadata.data1 must not be an empty array",
		));
	}
	let bytes = decode_bytes(annotation_data.d1());
	let (strings, proto) = read_class_data_from(&bytes, annotation_data.d2())?;
	to_km_class(&proto, &strings)
}

// ---------------------------------------------------------------------------------------------
// BitEncoding
// ---------------------------------------------------------------------------------------------

/// `BitEncoding.decodeBytes(String[] data)`.
fn decode_bytes(data: &[JStr]) -> Vec<u8> {
	let mut data: Vec<&[u16]> = data.iter().map(|s| s.as_utf16()).collect();
	if !data.is_empty() && !data[0].is_empty() {
		let possible_marker = data[0][0];
		if possible_marker == 0 {
			// UTF8_MODE_MARKER: UtfEncodingKt.stringsToBytes(dropMarker(data))
			data[0] = &data[0][1..];
			return data.iter().flat_map(|s| s.iter().map(|c| *c as u8)).collect();
		}
		if possible_marker == 0xFFFF {
			// _8TO7_MODE_MARKER
			data[0] = &data[0][1..];
		}
	}
	// combineStringArrayIntoBytes
	let mut bytes: Vec<u8> = data.iter().flat_map(|s| s.iter().map(|c| *c as u8)).collect();
	// addModuloByte(bytes, 0x7f)
	for b in bytes.iter_mut() {
		*b = (b.wrapping_add(0x7f)) & 0x7f;
	}
	decode_7to8(&bytes)
}

/// `BitEncoding.decode7to8(byte[] data)`.
fn decode_7to8(data: &[u8]) -> Vec<u8> {
	let result_length = 7 * data.len() / 8;
	let mut result = vec![0u8; result_length];
	let mut byte_index = 0usize;
	let mut bit = 0u32;
	for r in result.iter_mut() {
		let first_part = (data[byte_index] as u32) >> bit;
		byte_index += 1;
		let second_part = ((data[byte_index] as u32) & ((1u32 << (bit + 1)) - 1)) << (7 - bit);
		*r = (first_part + second_part) as u8;
		if bit == 6 {
			byte_index += 1;
			bit = 0;
		} else {
			bit += 1;
		}
	}
	result
}

// ---------------------------------------------------------------------------------------------
// protobuf-lite wire format
// ---------------------------------------------------------------------------------------------

fn invalid_pb(msg: &str) -> JavaThrowable {
	JavaThrowable::new(&INVALID_PROTOCOL_BUFFER_EXCEPTION, msg)
}

const TRUNCATED: &str = "While parsing a protocol message, the input ended unexpectedly in the middle of a field.  This could mean either than the input has been truncated or that an embedded message misreported its own length.";

struct CodedInput<'a> {
	buf: &'a [u8],
	pos: usize,
}

impl<'a> CodedInput<'a> {
	fn new(buf: &'a [u8]) -> CodedInput<'a> {
		CodedInput { buf, pos: 0 }
	}

	fn is_at_end(&self) -> bool {
		self.pos >= self.buf.len()
	}

	fn read_raw_byte(&mut self) -> JResult<u8> {
		match self.buf.get(self.pos) {
			Some(b) => {
				self.pos += 1;
				Ok(*b)
			}
			None => Err(invalid_pb(TRUNCATED)),
		}
	}

	fn read_raw_varint64(&mut self) -> JResult<u64> {
		let mut shift = 0u32;
		let mut result: u64 = 0;
		while shift < 64 {
			let b = self.read_raw_byte()?;
			result |= ((b & 0x7f) as u64) << shift;
			if b & 0x80 == 0 {
				return Ok(result);
			}
			shift += 7;
		}
		Err(invalid_pb("CodedInputStream encountered a malformed varint."))
	}

	/// `readInt32()` / `readEnum()`: a varint truncated to 32 bits.
	fn read_int32(&mut self) -> JResult<i32> {
		Ok(self.read_raw_varint64()? as i32)
	}

	/// `readTag()`: 0 at the end of the input.
	fn read_tag(&mut self) -> JResult<u32> {
		if self.is_at_end() {
			return Ok(0);
		}
		let tag = self.read_int32()? as u32;
		if tag >> 3 == 0 {
			return Err(invalid_pb("Protocol message contained an invalid tag (zero)."));
		}
		Ok(tag)
	}

	fn read_bytes(&mut self) -> JResult<&'a [u8]> {
		let size = self.read_int32()?;
		if size < 0 {
			return Err(invalid_pb(
				"CodedInputStream encountered an embedded string or message which claimed to have negative size.",
			));
		}
		let size = size as usize;
		if self.buf.len() - self.pos < size {
			return Err(invalid_pb(TRUNCATED));
		}
		let r = &self.buf[self.pos..self.pos + size];
		self.pos += size;
		Ok(r)
	}

	/// `skipField(tag)`: false for an end-group tag.
	fn skip_field(&mut self, tag: u32) -> JResult<bool> {
		match tag & 7 {
			0 => {
				self.read_raw_varint64()?;
				Ok(true)
			}
			1 => self.skip_raw(8).map(|_| true),
			2 => self.read_bytes().map(|_| true),
			3 => {
				// skipMessage() up to the matching end-group tag
				loop {
					let t = self.read_tag()?;
					if t == 0 || !self.skip_field(t)? {
						break;
					}
				}
				Ok(true)
			}
			4 => Ok(false),
			5 => self.skip_raw(4).map(|_| true),
			_ => Err(invalid_pb("Protocol message tag had invalid wire type.")),
		}
	}

	fn skip_raw(&mut self, n: usize) -> JResult<()> {
		if self.buf.len() - self.pos < n {
			return Err(invalid_pb(TRUNCATED));
		}
		self.pos += n;
		Ok(())
	}

	/// A repeated `int32` element: unpacked (wire type 0) or packed (wire type 2).
	fn read_repeated_int32(&mut self, tag: u32, out: &mut Vec<i32>) -> JResult<()> {
		if tag & 7 == 2 {
			let bytes = self.read_bytes()?;
			let mut sub = CodedInput::new(bytes);
			while !sub.is_at_end() {
				out.push(sub.read_int32()?);
			}
		} else {
			out.push(self.read_int32()?);
		}
		Ok(())
	}
}

/// Field number + wire type of a tag.
const fn tag(field: u32, wire_type: u32) -> u32 {
	(field << 3) | wire_type
}

const VARINT: u32 = 0;
const LEN: u32 = 2;

/// `JvmProtoBuf.StringTableTypes.Record`.
#[derive(Clone)]
struct Record {
	range: i32,
	predefined_index: Option<i32>,
	string: Option<JStr>,
	/// `Operation` number (`NONE` = 0, `INTERNAL_TO_CLASS_ID` = 1, `DESC_TO_CLASS_ID` = 2).
	operation: i32,
	substring_index: Vec<i32>,
	replace_char: Vec<i32>,
}

fn parse_record(data: &[u8]) -> JResult<Record> {
	let mut r = Record {
		range: 1,
		predefined_index: None,
		string: None,
		operation: 0,
		substring_index: Vec::new(),
		replace_char: Vec::new(),
	};
	let mut input = CodedInput::new(data);
	loop {
		let t = input.read_tag()?;
		match t {
			0 => break,
			t if t == tag(1, VARINT) => r.range = input.read_int32()?,
			t if t == tag(2, VARINT) => r.predefined_index = Some(input.read_int32()?),
			t if t == tag(3, VARINT) => {
				let raw = input.read_int32()?;
				// Operation.valueOf(raw) == null → kept as an unknown field, operation unchanged.
				if (0..=2).contains(&raw) {
					r.operation = raw;
				}
			}
			t if t >> 3 == 4 && (t & 7 == VARINT || t & 7 == LEN) => input.read_repeated_int32(t, &mut r.substring_index)?,
			t if t >> 3 == 5 && (t & 7 == VARINT || t & 7 == LEN) => input.read_repeated_int32(t, &mut r.replace_char)?,
			t if t == tag(6, LEN) => {
				// ByteString.toStringUtf8()
				let bytes = input.read_bytes()?;
				r.string = Some(JStr::from(String::from_utf8_lossy(bytes).as_ref()));
			}
			t => {
				if !input.skip_field(t)? {
					break;
				}
			}
		}
	}
	Ok(r)
}

/// `JvmProtoBuf.StringTableTypes`.
struct StringTableTypes {
	record: Vec<Record>,
	local_name: Vec<i32>,
}

fn parse_string_table_types(data: &[u8]) -> JResult<StringTableTypes> {
	let mut s = StringTableTypes { record: Vec::new(), local_name: Vec::new() };
	let mut input = CodedInput::new(data);
	loop {
		let t = input.read_tag()?;
		match t {
			0 => break,
			t if t == tag(1, LEN) => s.record.push(parse_record(input.read_bytes()?)?),
			t if t >> 3 == 5 && (t & 7 == VARINT || t & 7 == LEN) => input.read_repeated_int32(t, &mut s.local_name)?,
			t => {
				if !input.skip_field(t)? {
					break;
				}
			}
		}
	}
	Ok(s)
}

/// `ProtoBuf.Type` (only `class_name` is read).
#[derive(Clone, Default)]
struct Type {
	class_name: Option<i32>,
}

impl Type {
	/// Builder `mergeFrom(other)`: set fields of `other` overwrite.
	fn merge(&mut self, other: Type) {
		if other.class_name.is_some() {
			self.class_name = other.class_name;
		}
	}
}

fn parse_type(data: &[u8]) -> JResult<Type> {
	let mut ty = Type::default();
	let mut input = CodedInput::new(data);
	loop {
		let t = input.read_tag()?;
		match t {
			0 => break,
			t if t == tag(6, VARINT) => ty.class_name = Some(input.read_int32()?),
			t => {
				if !input.skip_field(t)? {
					break;
				}
			}
		}
	}
	Ok(ty)
}

fn merge_type(slot: &mut Option<Type>, data: &[u8]) -> JResult<()> {
	let ty = parse_type(data)?;
	match slot {
		Some(existing) => existing.merge(ty),
		None => *slot = Some(ty),
	}
	Ok(())
}

/// `ProtoBuf.TypeTable`.
#[derive(Default)]
struct TypeTable {
	types: Vec<Type>,
}

fn merge_type_table(table: &mut TypeTable, data: &[u8]) -> JResult<()> {
	let mut input = CodedInput::new(data);
	loop {
		let t = input.read_tag()?;
		match t {
			0 => break,
			t if t == tag(1, LEN) => table.types.push(parse_type(input.read_bytes()?)?),
			t => {
				if !input.skip_field(t)? {
					break;
				}
			}
		}
	}
	Ok(())
}

impl TypeTable {
	/// `TypeTable.get(index)`: `types.get(index)`.
	fn get(&self, index: i32) -> JResult<&Type> {
		if index < 0 || index as usize >= self.types.len() {
			return Err(index_out_of_bounds(index, self.types.len()));
		}
		Ok(&self.types[index as usize])
	}
}

fn index_out_of_bounds(index: i32, len: usize) -> JavaThrowable {
	JavaThrowable::new(&INDEX_OUT_OF_BOUNDS_EXCEPTION, format!("Index {} out of bounds for length {}", index, len))
}

/// `JvmProtoBuf.JvmMethodSignature` / `JvmFieldSignature` (`name` = 1, `desc` = 2).
#[derive(Clone, Default)]
struct JvmMemberSignatureProto {
	name: Option<i32>,
	desc: Option<i32>,
}

fn merge_member_signature(slot: &mut Option<JvmMemberSignatureProto>, data: &[u8]) -> JResult<()> {
	let sig = slot.get_or_insert_with(JvmMemberSignatureProto::default);
	let mut input = CodedInput::new(data);
	loop {
		let t = input.read_tag()?;
		match t {
			0 => break,
			t if t == tag(1, VARINT) => sig.name = Some(input.read_int32()?),
			t if t == tag(2, VARINT) => sig.desc = Some(input.read_int32()?),
			t => {
				if !input.skip_field(t)? {
					break;
				}
			}
		}
	}
	Ok(())
}

/// `JvmProtoBuf.JvmPropertySignature` (only `field` = 1 is read).
#[derive(Clone, Default)]
struct JvmPropertySignatureProto {
	field: Option<JvmMemberSignatureProto>,
}

fn merge_property_signature(slot: &mut Option<JvmPropertySignatureProto>, data: &[u8]) -> JResult<()> {
	let sig = slot.get_or_insert_with(JvmPropertySignatureProto::default);
	let mut input = CodedInput::new(data);
	loop {
		let t = input.read_tag()?;
		match t {
			0 => break,
			t if t == tag(1, LEN) => merge_member_signature(&mut sig.field, input.read_bytes()?)?,
			t => {
				if !input.skip_field(t)? {
					break;
				}
			}
		}
	}
	Ok(())
}

/// `ProtoBuf.ValueParameter`.
#[derive(Default)]
struct ValueParameterProto {
	name: i32,
	type_: Option<Type>,
	type_id: Option<i32>,
}

fn parse_value_parameter(data: &[u8]) -> JResult<ValueParameterProto> {
	let mut p = ValueParameterProto::default();
	let mut input = CodedInput::new(data);
	loop {
		let t = input.read_tag()?;
		match t {
			0 => break,
			t if t == tag(2, VARINT) => p.name = input.read_int32()?,
			t if t == tag(3, LEN) => merge_type(&mut p.type_, input.read_bytes()?)?,
			t if t == tag(5, VARINT) => p.type_id = Some(input.read_int32()?),
			t => {
				if !input.skip_field(t)? {
					break;
				}
			}
		}
	}
	Ok(p)
}

/// `ProtoBuf.Function` (+ JVM extension `method_signature` = 100).
struct FunctionProto {
	name: i32,
	return_type: Option<Type>,
	return_type_id: Option<i32>,
	receiver_type: Option<Type>,
	receiver_type_id: Option<i32>,
	value_parameter: Vec<ValueParameterProto>,
	method_signature: Option<JvmMemberSignatureProto>,
}

fn parse_function(data: &[u8]) -> JResult<FunctionProto> {
	let mut f = FunctionProto {
		name: 0,
		return_type: None,
		return_type_id: None,
		receiver_type: None,
		receiver_type_id: None,
		value_parameter: Vec::new(),
		method_signature: None,
	};
	let mut input = CodedInput::new(data);
	loop {
		let t = input.read_tag()?;
		match t {
			0 => break,
			t if t == tag(2, VARINT) => f.name = input.read_int32()?,
			t if t == tag(3, LEN) => merge_type(&mut f.return_type, input.read_bytes()?)?,
			t if t == tag(5, LEN) => merge_type(&mut f.receiver_type, input.read_bytes()?)?,
			t if t == tag(6, LEN) => f.value_parameter.push(parse_value_parameter(input.read_bytes()?)?),
			t if t == tag(7, VARINT) => f.return_type_id = Some(input.read_int32()?),
			t if t == tag(8, VARINT) => f.receiver_type_id = Some(input.read_int32()?),
			t if t == tag(100, LEN) => merge_member_signature(&mut f.method_signature, input.read_bytes()?)?,
			t => {
				if !input.skip_field(t)? {
					break;
				}
			}
		}
	}
	Ok(f)
}

/// `ProtoBuf.Property` (+ JVM extension `property_signature` = 100).
struct PropertyProto {
	name: i32,
	return_type: Option<Type>,
	return_type_id: Option<i32>,
	property_signature: Option<JvmPropertySignatureProto>,
}

fn parse_property(data: &[u8]) -> JResult<PropertyProto> {
	let mut p = PropertyProto {
		name: 0,
		return_type: None,
		return_type_id: None,
		property_signature: None,
	};
	let mut input = CodedInput::new(data);
	loop {
		let t = input.read_tag()?;
		match t {
			0 => break,
			t if t == tag(2, VARINT) => p.name = input.read_int32()?,
			t if t == tag(3, LEN) => merge_type(&mut p.return_type, input.read_bytes()?)?,
			t if t == tag(9, VARINT) => p.return_type_id = Some(input.read_int32()?),
			t if t == tag(100, LEN) => merge_property_signature(&mut p.property_signature, input.read_bytes()?)?,
			t => {
				if !input.skip_field(t)? {
					break;
				}
			}
		}
	}
	Ok(p)
}

/// `ProtoBuf.Class`.
struct ClassProto {
	flags: i32,
	companion_object_name: Option<i32>,
	function: Vec<FunctionProto>,
	property: Vec<PropertyProto>,
	type_table: TypeTable,
}

fn parse_class(data: &[u8]) -> JResult<ClassProto> {
	let mut c = ClassProto {
		flags: 6,
		companion_object_name: None,
		function: Vec::new(),
		property: Vec::new(),
		type_table: TypeTable::default(),
	};
	let mut input = CodedInput::new(data);
	loop {
		let t = input.read_tag()?;
		match t {
			0 => break,
			t if t == tag(1, VARINT) => c.flags = input.read_int32()?,
			t if t == tag(4, VARINT) => c.companion_object_name = Some(input.read_int32()?),
			t if t == tag(9, LEN) => c.function.push(parse_function(input.read_bytes()?)?),
			t if t == tag(10, LEN) => c.property.push(parse_property(input.read_bytes()?)?),
			t if t == tag(30, LEN) => merge_type_table(&mut c.type_table, input.read_bytes()?)?,
			t => {
				if !input.skip_field(t)? {
					break;
				}
			}
		}
	}
	Ok(c)
}

/// `JvmProtoBufUtil.readClassDataFrom(byte[] bytes, String[] strings)`.
fn read_class_data_from(bytes: &[u8], strings: &[JStr]) -> JResult<(JvmNameResolver, ClassProto)> {
	let mut input = CodedInput::new(bytes);
	// StringTableTypes.parseDelimitedFrom(input): a varint size, then the message.
	if input.is_at_end() {
		// JAVA: parseDelimitedFrom returns null at EOF; `new JvmNameResolver(null, ..)` then NPEs.
		return Err(JavaThrowable::without_message(&crate::java::exceptions::NULL_POINTER_EXCEPTION));
	}
	let table_bytes = input.read_bytes()?;
	let types = parse_string_table_types(table_bytes)?;
	let name_resolver = JvmNameResolver::new(types, strings.to_vec());
	let proto = parse_class(&bytes[input.pos..])?;
	Ok((name_resolver, proto))
}

// ---------------------------------------------------------------------------------------------
// JvmNameResolver
// ---------------------------------------------------------------------------------------------

/// `JvmNameResolverBase.PREDEFINED_STRINGS`.
const PREDEFINED_STRINGS: &[&str] = &[
	"kotlin/Any",
	"kotlin/Nothing",
	"kotlin/Unit",
	"kotlin/Throwable",
	"kotlin/Number",
	"kotlin/Byte",
	"kotlin/Double",
	"kotlin/Float",
	"kotlin/Int",
	"kotlin/Long",
	"kotlin/Short",
	"kotlin/Boolean",
	"kotlin/Char",
	"kotlin/CharSequence",
	"kotlin/String",
	"kotlin/Comparable",
	"kotlin/Enum",
	"kotlin/Array",
	"kotlin/ByteArray",
	"kotlin/DoubleArray",
	"kotlin/FloatArray",
	"kotlin/IntArray",
	"kotlin/LongArray",
	"kotlin/ShortArray",
	"kotlin/BooleanArray",
	"kotlin/CharArray",
	"kotlin/Cloneable",
	"kotlin/Annotation",
	"kotlin/collections/Iterable",
	"kotlin/collections/MutableIterable",
	"kotlin/collections/Collection",
	"kotlin/collections/MutableCollection",
	"kotlin/collections/List",
	"kotlin/collections/MutableList",
	"kotlin/collections/Set",
	"kotlin/collections/MutableSet",
	"kotlin/collections/Map",
	"kotlin/collections/MutableMap",
	"kotlin/collections/Map.Entry",
	"kotlin/collections/MutableMap.MutableEntry",
	"kotlin/collections/Iterator",
	"kotlin/collections/MutableIterator",
	"kotlin/collections/ListIterator",
	"kotlin/collections/MutableListIterator",
];

/// `JvmNameResolver` (+ `JvmNameResolverBase`).
struct JvmNameResolver {
	strings: Vec<JStr>,
	/// `JvmNameResolverKt.toExpandedRecordsList(types.recordList)`: every record repeated `range`
	/// times; indices into `record_list`.
	records: Vec<usize>,
	record_list: Vec<Record>,
}

impl JvmNameResolver {
	fn new(types: StringTableTypes, strings: Vec<JStr>) -> JvmNameResolver {
		let mut records: Vec<usize> = Vec::new();
		for (i, record) in types.record.iter().enumerate() {
			// repeat(record.range) { add(record) }
			for _ in 0..record.range.max(0) {
				records.push(i);
			}
		}
		JvmNameResolver { strings, records, record_list: types.record }
	}

	/// `JvmNameResolverBase.getString(int index)`.
	fn get_string(&self, index: i32) -> JResult<JStr> {
		if index < 0 || index as usize >= self.records.len() {
			return Err(index_out_of_bounds(index, self.records.len()));
		}
		let record = &self.record_list[self.records[index as usize]];
		let mut string: JStr = if let Some(s) = &record.string {
			s.clone()
		} else if let Some(predefined_index) = record.predefined_index {
			if 0 <= predefined_index && (predefined_index as usize) < PREDEFINED_STRINGS.len() {
				JStr::from(PREDEFINED_STRINGS[predefined_index as usize])
			} else {
				self.strings_at(index)?
			}
		} else {
			self.strings_at(index)?
		};
		if record.substring_index.len() >= 2 {
			let begin = record.substring_index[0];
			let end = record.substring_index[1];
			if 0 <= begin && begin <= end && end as usize <= string.len_utf16() {
				string = string.substring(begin, end);
			}
		}
		if record.replace_char.len() >= 2 {
			let from = record.replace_char[0] as u16;
			let to = record.replace_char[1] as u16;
			string = replace_char(&string, from, to);
		}
		match record.operation {
			1 => {
				// INTERNAL_TO_CLASS_ID
				string = replace_char(&string, '$' as u16, '.' as u16);
			}
			2 => {
				// DESC_TO_CLASS_ID
				if string.len_utf16() >= 2 {
					string = string.substring(1, string.len_utf16() as i32 - 1);
				}
				string = replace_char(&string, '$' as u16, '.' as u16);
			}
			_ => {}
		}
		Ok(string)
	}

	fn strings_at(&self, index: i32) -> JResult<JStr> {
		match self.strings.get(index as usize) {
			Some(s) => Ok(s.clone()),
			None => Err(index_out_of_bounds(index, self.strings.len())),
		}
	}

	/// `JvmNameResolverBase.getQualifiedClassName(int index)`: `getString(index)`.
	fn get_qualified_class_name(&self, index: i32) -> JResult<JStr> {
		self.get_string(index)
	}
}

/// Kotlin `String.replace(oldChar, newChar)`.
fn replace_char(s: &JStr, from: u16, to: u16) -> JStr {
	let units: Vec<u16> = s.as_utf16().iter().map(|c| if *c == from { to } else { *c }).collect();
	JStr::from_utf16(&units)
}

// ---------------------------------------------------------------------------------------------
// ClassMapperLite / JvmProtoBufUtil
// ---------------------------------------------------------------------------------------------

/// `ClassMapperLite.map`.
static CLASS_MAPPER_LITE_MAP: LazyLock<HashMap<JStr, JStr>> = LazyLock::new(|| {
	let mut map: HashMap<JStr, JStr> = HashMap::new();
	let mut put = |k: String, v: String| {
		map.insert(JStr::from(k.as_str()), JStr::from(v.as_str()));
	};
	let primitives = ["Boolean", "Z", "Char", "C", "Byte", "B", "Short", "S", "Int", "I", "Float", "F", "Long", "J", "Double", "D"];
	let mut i = 0;
	while i < primitives.len() {
		put(format!("kotlin/{}", primitives[i]), primitives[i + 1].to_string());
		put(format!("kotlin/{}Array", primitives[i]), format!("[{}", primitives[i + 1]));
		i += 2;
	}
	put("kotlin/Unit".to_string(), "V".to_string());
	let mut add = |kotlin_simple_name: String, java_internal_name: String| {
		put(format!("kotlin/{}", kotlin_simple_name), format!("L{};", java_internal_name));
	};
	add("Any".into(), "java/lang/Object".into());
	add("Nothing".into(), "java/lang/Void".into());
	add("Annotation".into(), "java/lang/annotation/Annotation".into());
	for klass in ["String", "CharSequence", "Throwable", "Cloneable", "Number", "Comparable", "Enum"] {
		add(klass.into(), format!("java/lang/{}", klass));
	}
	for klass in ["Iterator", "Collection", "List", "Set", "Map", "ListIterator"] {
		add(format!("collections/{}", klass), format!("java/util/{}", klass));
		add(format!("collections/Mutable{}", klass), format!("java/util/{}", klass));
	}
	add("collections/Iterable".into(), "java/lang/Iterable".into());
	add("collections/MutableIterable".into(), "java/lang/Iterable".into());
	add("collections/Map.Entry".into(), "java/util/Map$Entry".into());
	add("collections/MutableMap.MutableEntry".into(), "java/util/Map$Entry".into());
	for i in 0..23 {
		add(format!("Function{}", i), format!("kotlin/jvm/functions/Function{}", i));
		add(format!("reflect/KFunction{}", i), "kotlin/reflect/KFunction".to_string());
	}
	for klass in ["Char", "Byte", "Short", "Int", "Float", "Long", "Double", "String", "Enum"] {
		add(format!("{}.Companion", klass), format!("kotlin/jvm/internal/{}CompanionObject", klass));
	}
	drop(add);
	drop(put);
	map
});

/// `ClassMapperLite.mapClass(String classId)`.
fn map_class(class_id: &JStr) -> JStr {
	if let Some(s) = CLASS_MAPPER_LITE_MAP.get(class_id) {
		return s.clone();
	}
	let mut sb = JStrBuilder::new();
	sb.append_char('L' as u16);
	sb.append(&replace_char(class_id, '.' as u16, '$' as u16));
	sb.append_char(';' as u16);
	sb.build()
}

/// `JvmProtoBufUtil.mapTypeDefault(type, nameResolver)`.
fn map_type_default(ty: &Type, name_resolver: &JvmNameResolver) -> JResult<Option<JStr>> {
	match ty.class_name {
		Some(class_name) => Ok(Some(map_class(&name_resolver.get_qualified_class_name(class_name)?))),
		None => Ok(None),
	}
}

/// `ProtoTypeTableUtilKt.returnType(Function, typeTable)`.
fn function_return_type<'a>(proto: &'a FunctionProto, type_table: &'a TypeTable) -> JResult<&'a Type> {
	if let Some(t) = &proto.return_type {
		return Ok(t);
	}
	if let Some(id) = proto.return_type_id {
		return type_table.get(id);
	}
	Err(JavaThrowable::new(&ILLEGAL_STATE_EXCEPTION, "No returnType in ProtoBuf.Function"))
}

/// `ProtoTypeTableUtilKt.receiverType(Function, typeTable)`.
fn function_receiver_type<'a>(proto: &'a FunctionProto, type_table: &'a TypeTable) -> JResult<Option<&'a Type>> {
	if let Some(t) = &proto.receiver_type {
		return Ok(Some(t));
	}
	if let Some(id) = proto.receiver_type_id {
		return type_table.get(id).map(Some);
	}
	Ok(None)
}

/// `ProtoTypeTableUtilKt.type(ValueParameter, typeTable)`.
fn value_parameter_type<'a>(proto: &'a ValueParameterProto, type_table: &'a TypeTable) -> JResult<&'a Type> {
	if let Some(t) = &proto.type_ {
		return Ok(t);
	}
	if let Some(id) = proto.type_id {
		return type_table.get(id);
	}
	Err(JavaThrowable::new(&ILLEGAL_STATE_EXCEPTION, "No type in ProtoBuf.ValueParameter"))
}

/// `ProtoTypeTableUtilKt.returnType(Property, typeTable)`.
fn property_return_type<'a>(proto: &'a PropertyProto, type_table: &'a TypeTable) -> JResult<&'a Type> {
	if let Some(t) = &proto.return_type {
		return Ok(t);
	}
	if let Some(id) = proto.return_type_id {
		return type_table.get(id);
	}
	Err(JavaThrowable::new(&ILLEGAL_STATE_EXCEPTION, "No returnType in ProtoBuf.Property"))
}

/// `JvmProtoBufUtil.getJvmMethodSignature(proto, nameResolver, typeTable)`.
fn get_jvm_method_signature(
	proto: &FunctionProto,
	name_resolver: &JvmNameResolver,
	type_table: &TypeTable,
) -> JResult<Option<JvmMethodSignature>> {
	let signature = proto.method_signature.as_ref();
	let name = match signature.and_then(|s| s.name) {
		Some(n) => n,
		None => proto.name,
	};
	let desc: JStr = match signature.and_then(|s| s.desc) {
		Some(d) => name_resolver.get_string(d)?,
		None => {
			let mut parameter_types: Vec<&Type> = Vec::new();
			if let Some(receiver) = function_receiver_type(proto, type_table)? {
				parameter_types.push(receiver);
			}
			for p in &proto.value_parameter {
				parameter_types.push(value_parameter_type(p, type_table)?);
			}
			let mut parameters_desc: Vec<JStr> = Vec::new();
			for t in parameter_types {
				match map_type_default(t, name_resolver)? {
					Some(d) => parameters_desc.push(d),
					None => return Ok(None),
				}
			}
			let return_type_desc = match map_type_default(function_return_type(proto, type_table)?, name_resolver)? {
				Some(d) => d,
				None => return Ok(None),
			};
			let mut sb = JStrBuilder::new();
			sb.append_char('(' as u16);
			for d in &parameters_desc {
				sb.append(d);
			}
			sb.append_char(')' as u16);
			sb.append(&return_type_desc);
			sb.build()
		}
	};
	Ok(Some(JvmMethodSignature { name: name_resolver.get_string(name)?, descriptor: desc }))
}

/// `JvmProtoBufUtil.getJvmFieldSignature(proto, nameResolver, typeTable, requireHasFieldFlag)`.
fn get_jvm_field_signature(
	proto: &PropertyProto,
	name_resolver: &JvmNameResolver,
	type_table: &TypeTable,
	require_has_field_flag: bool,
) -> JResult<Option<JvmFieldSignature>> {
	let Some(signature) = proto.property_signature.as_ref() else {
		return Ok(None);
	};
	let field = signature.field.as_ref();
	if field.is_none() && require_has_field_flag {
		return Ok(None);
	}
	let name = match field.and_then(|f| f.name) {
		Some(n) => n,
		None => proto.name,
	};
	let desc = match field.and_then(|f| f.desc) {
		Some(d) => name_resolver.get_string(d)?,
		None => match map_type_default(property_return_type(proto, type_table)?, name_resolver)? {
			Some(d) => d,
			None => return Ok(None),
		},
	};
	Ok(Some(JvmFieldSignature { name: name_resolver.get_string(name)?, descriptor: desc }))
}

// ---------------------------------------------------------------------------------------------
// ReadersKt.toKmClass (subset)
// ---------------------------------------------------------------------------------------------

fn to_km_class(proto: &ClassProto, strings: &JvmNameResolver) -> JResult<KmClass> {
	let types = &proto.type_table;
	let mut functions: Vec<KmFunction> = Vec::new();
	for f in &proto.function {
		functions.push(to_km_function(f, strings, types)?);
	}
	let mut properties: Vec<KmProperty> = Vec::new();
	for p in &proto.property {
		properties.push(to_km_property(p, strings, types)?);
	}
	let companion_object = match proto.companion_object_name {
		Some(n) => Some(strings.get_string(n)?),
		None => None,
	};
	Ok(KmClass { flags: proto.flags, functions, properties, companion_object })
}

/// `ReadersKt.toKmFunction` + `JvmMetadataExtensions.readFunctionExtensions` (subset).
fn to_km_function(proto: &FunctionProto, strings: &JvmNameResolver, types: &TypeTable) -> JResult<KmFunction> {
	let name = strings.get_string(proto.name)?;
	let mut value_parameters: Vec<KmValueParameter> = Vec::new();
	for p in &proto.value_parameter {
		// toKmValueParameter: `type(c.types)` is required
		value_parameter_type(p, types)?;
		value_parameters.push(KmValueParameter { name: strings.get_string(p.name)? });
	}
	// v.setReturnType(toKmType(returnType(c.types), c)): required
	function_return_type(proto, types)?;
	let signature = get_jvm_method_signature(proto, strings, types)?;
	Ok(KmFunction { name, value_parameters, signature })
}

/// `ReadersKt.toKmProperty` + `JvmMetadataExtensions.readPropertyExtensions` (subset).
fn to_km_property(proto: &PropertyProto, strings: &JvmNameResolver, types: &TypeTable) -> JResult<KmProperty> {
	let name = strings.get_string(proto.name)?;
	// v.setReturnType(toKmType(returnType(c.types), c)): required
	property_return_type(proto, types)?;
	// readPropertyExtensions calls getJvmFieldSignature$default with mask 8 -> requireHasFieldFlag = true
	let field_signature = get_jvm_field_signature(proto, strings, types, true)?;
	Ok(KmProperty { name, field_signature })
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn decode_utf8_mode() {
		// "\u0000" marker then raw bytes 0x0a, 0x02
		let d1 = vec![JStr::from_utf16(&[0, 0x0a, 0x02])];
		assert_eq!(decode_bytes(&d1), vec![0x0a, 0x02]);
	}

	#[test]
	fn map_class_defaults() {
		assert_eq!(map_class(&JStr::from("kotlin/Int")).to_string_lossy(), "I");
		assert_eq!(map_class(&JStr::from("kotlin/collections/Map.Entry")).to_string_lossy(), "Ljava/util/Map$Entry;");
		assert_eq!(map_class(&JStr::from("a/b/C.D")).to_string_lossy(), "La/b/C$D;");
	}
}
