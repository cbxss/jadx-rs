// Hand-written shared code for jadx-kotlin-metadata: protobuf wire-format reader (CodedInputStream subset)
//
// Behaves like the protobuf 2.6.1 lite runtime shaded into kotlin-metadata-jvm 2.3.10
// (`kotlin.metadata.internal.protobuf`): `CodedInputStream` over an `InputStream`, the generated
// lite parsers (unknown fields and wrong wire types skipped, unknown enum values dropped, packed and
// unpacked repeated scalars both accepted, repeated singular messages merged) and
// `GeneratedMessageLite.parseUnknownField` for registered extensions. Messages are kept as a generic
// list of `(field number, value)` entries; the schemas live in `proto.rs`.
//
// Not reproduced: lengths whose end position overflows `int` (Java wraps and then misbehaves; here
// the end is computed without overflow) and the 64 MiB size limit.

use jadx_java::java::exceptions::{JavaThrowable, ThrowableClass, IO_EXCEPTION, RUNTIME_EXCEPTION};
use jadx_java::java::JResult;

/// `kotlin.metadata.internal.protobuf.InvalidProtocolBufferException` (an `IOException`).
pub static INVALID_PROTOCOL_BUFFER_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "kotlin.metadata.internal.protobuf.InvalidProtocolBufferException", parent: Some(&IO_EXCEPTION) };

/// `kotlin.metadata.internal.protobuf.UninitializedMessageException`.
pub static UNINITIALIZED_MESSAGE_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "kotlin.metadata.internal.protobuf.UninitializedMessageException", parent: Some(&RUNTIME_EXCEPTION) };

fn invalid(msg: &str) -> JavaThrowable {
	JavaThrowable::new(&INVALID_PROTOCOL_BUFFER_EXCEPTION, msg)
}

pub fn truncated_message() -> JavaThrowable {
	invalid(
		"While parsing a protocol message, the input ended unexpectedly in the middle of a field.  \
		 This could mean either than the input has been truncated or that an embedded message misreported its own length.",
	)
}

pub fn negative_size() -> JavaThrowable {
	invalid("CodedInputStream encountered an embedded string or message which claimed to have negative size.")
}

pub fn malformed_varint() -> JavaThrowable {
	invalid("CodedInputStream encountered a malformed varint.")
}

pub fn invalid_tag() -> JavaThrowable {
	invalid("Protocol message contained an invalid tag (zero).")
}

pub fn invalid_end_tag() -> JavaThrowable {
	invalid("Protocol message end-group tag did not match expected tag.")
}

pub fn invalid_wire_type() -> JavaThrowable {
	invalid("Protocol message tag had invalid wire type.")
}

pub fn recursion_limit_exceeded() -> JavaThrowable {
	invalid(
		"Protocol message had too many levels of nesting.  May be malicious.  \
		 Use CodedInputStream.setRecursionLimit() to increase the depth limit.",
	)
}

const UNINITIALIZED_MESSAGE: &str =
	"Message was missing required fields.  (Lite runtime could not determine which fields were missing).";

/// `new UninitializedMessageException(message)` (thrown by `Builder.build()`).
pub fn uninitialized_message() -> JavaThrowable {
	JavaThrowable::new(&UNINITIALIZED_MESSAGE_EXCEPTION, UNINITIALIZED_MESSAGE)
}

/// `newUninitializedMessageException(message).asInvalidProtocolBufferException()` (thrown by
/// `Parser.parseFrom` / `parseDelimitedFrom`).
pub fn uninitialized_as_invalid() -> JavaThrowable {
	invalid(UNINITIALIZED_MESSAGE)
}

pub const WIRETYPE_VARINT: i32 = 0;
pub const WIRETYPE_FIXED64: i32 = 1;
pub const WIRETYPE_LENGTH_DELIMITED: i32 = 2;
pub const WIRETYPE_START_GROUP: i32 = 3;
pub const WIRETYPE_END_GROUP: i32 = 4;
pub const WIRETYPE_FIXED32: i32 = 5;

const DEFAULT_RECURSION_LIMIT: i32 = 64;

/// `WireFormat.getTagFieldNumber(tag)` (`tag >>> 3`).
pub fn tag_field_number(tag: i32) -> u32 {
	(tag as u32) >> 3
}

/// `WireFormat.getTagWireType(tag)`.
pub fn tag_wire_type(tag: i32) -> i32 {
	tag & 7
}

fn make_tag(field_number: u32, wire_type: i32) -> i32 {
	((field_number << 3) as i32) | wire_type
}

/// `currentLimit` when no limit is pushed (`Integer.MAX_VALUE`).
const NO_LIMIT: i64 = i32::MAX as i64;

/// `CodedInputStream.newInstance(InputStream)` over the bytes the stream still holds. Positions
/// are absolute from the start of `buf` (`totalBytesRetired + bufferPos`).
pub struct CodedInput<'a> {
	buf: &'a [u8],
	pos: usize,
	current_limit: i64,
	last_tag: i32,
	recursion_depth: i32,
}

impl<'a> CodedInput<'a> {
	pub fn new(buf: &'a [u8]) -> CodedInput<'a> {
		CodedInput { buf, pos: 0, current_limit: NO_LIMIT, last_tag: 0, recursion_depth: 0 }
	}

	/// Bytes consumed so far.
	pub fn position(&self) -> usize {
		self.pos
	}

	/// The end of readable data: the current limit or the end of the stream.
	fn end(&self) -> usize {
		let lim = if self.current_limit < 0 { 0 } else { self.current_limit as usize };
		lim.min(self.buf.len())
	}

	/// `isAtEnd()`.
	pub fn is_at_end(&self) -> bool {
		self.pos >= self.end()
	}

	/// `readRawByte()`.
	pub fn read_raw_byte(&mut self) -> JResult<u8> {
		if self.is_at_end() {
			return Err(truncated_message());
		}
		let b = self.buf[self.pos];
		self.pos += 1;
		Ok(b)
	}

	/// `readRawVarint64()`: at most 10 bytes, extra high bits dropped.
	pub fn read_raw_varint64(&mut self) -> JResult<i64> {
		let mut result: i64 = 0;
		let mut shift = 0;
		while shift < 64 {
			let b = self.read_raw_byte()?;
			result |= ((b & 0x7f) as i64) << shift;
			if b & 0x80 == 0 {
				return Ok(result);
			}
			shift += 7;
		}
		Err(malformed_varint())
	}

	/// `readRawVarint32()`: the low 32 bits of a varint of at most 10 bytes.
	pub fn read_raw_varint32(&mut self) -> JResult<i32> {
		Ok(self.read_raw_varint64()? as i32)
	}

	pub fn read_raw_little_endian32(&mut self) -> JResult<i32> {
		let b = self.read_raw_bytes(4)?;
		Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
	}

	pub fn read_raw_little_endian64(&mut self) -> JResult<i64> {
		let b = self.read_raw_bytes(8)?;
		Ok(i64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
	}

	/// `readRawBytes(size)` / the bytes of `readBytes()` / `skipRawBytes(size)`.
	pub fn read_raw_bytes(&mut self, size: i32) -> JResult<&'a [u8]> {
		if size == 0 {
			return Ok(&[]);
		}
		if size < 0 {
			return Err(negative_size());
		}
		let size = size as usize;
		if self.end().saturating_sub(self.pos) < size {
			return Err(truncated_message());
		}
		let r = &self.buf[self.pos..self.pos + size];
		self.pos += size;
		Ok(r)
	}

	/// `readBytes()`.
	pub fn read_bytes(&mut self) -> JResult<&'a [u8]> {
		let size = self.read_raw_varint32()?;
		self.read_raw_bytes(size)
	}

	/// `readTag()`.
	pub fn read_tag(&mut self) -> JResult<i32> {
		if self.is_at_end() {
			self.last_tag = 0;
			return Ok(0);
		}
		self.last_tag = self.read_raw_varint32()?;
		if tag_field_number(self.last_tag) == 0 {
			return Err(invalid_tag());
		}
		Ok(self.last_tag)
	}

	/// `checkLastTagWas(value)`.
	pub fn check_last_tag_was(&self, value: i32) -> JResult<()> {
		if self.last_tag != value {
			return Err(invalid_end_tag());
		}
		Ok(())
	}

	/// `pushLimit(byteLimit)`; returns the old limit.
	pub fn push_limit(&mut self, byte_limit: i32) -> JResult<i64> {
		if byte_limit < 0 {
			return Err(negative_size());
		}
		let new_limit = byte_limit as i64 + self.pos as i64;
		let old_limit = self.current_limit;
		if new_limit > old_limit {
			return Err(truncated_message());
		}
		self.current_limit = new_limit;
		Ok(old_limit)
	}

	/// `popLimit(oldLimit)`.
	pub fn pop_limit(&mut self, old_limit: i64) {
		self.current_limit = old_limit;
	}

	/// `getBytesUntilLimit()`.
	pub fn get_bytes_until_limit(&self) -> i64 {
		if self.current_limit == NO_LIMIT {
			return -1;
		}
		self.current_limit - self.pos as i64
	}

	/// `skipField(tag, unknownFieldsOutput)`: `false` for an end-group tag.
	pub fn skip_field(&mut self, tag: i32) -> JResult<bool> {
		match tag_wire_type(tag) {
			WIRETYPE_VARINT => {
				self.read_raw_varint64()?;
				Ok(true)
			}
			WIRETYPE_FIXED64 => {
				self.read_raw_little_endian64()?;
				Ok(true)
			}
			WIRETYPE_LENGTH_DELIMITED => {
				self.read_bytes()?;
				Ok(true)
			}
			WIRETYPE_START_GROUP => {
				self.skip_message()?;
				self.check_last_tag_was(make_tag(tag_field_number(tag), WIRETYPE_END_GROUP))?;
				Ok(true)
			}
			WIRETYPE_END_GROUP => Ok(false),
			WIRETYPE_FIXED32 => {
				self.read_raw_little_endian32()?;
				Ok(true)
			}
			_ => Err(invalid_wire_type()),
		}
	}

	/// `skipMessage(output)`.
	fn skip_message(&mut self) -> JResult<()> {
		loop {
			let tag = self.read_tag()?;
			if tag == 0 || !self.skip_field(tag)? {
				return Ok(());
			}
		}
	}

	/// `readMessage(parser, registry)`: length, recursion check, limit, parse, end-tag check.
	pub fn read_message(&mut self, def: &'static MsgDef) -> JResult<Msg> {
		let length = self.read_raw_varint32()?;
		if self.recursion_depth >= DEFAULT_RECURSION_LIMIT {
			return Err(recursion_limit_exceeded());
		}
		let old_limit = self.push_limit(length)?;
		self.recursion_depth += 1;
		let result = parse_partial(self, def)?;
		self.check_last_tag_was(0)?;
		self.recursion_depth -= 1;
		self.pop_limit(old_limit);
		Ok(result)
	}
}

/// `CodedInputStream.readRawVarint32(firstByte, input)` on the raw stream (`parseDelimitedFrom`):
/// the value and the number of bytes read.
pub fn read_raw_varint32_stream(buf: &[u8]) -> JResult<(i32, usize)> {
	let byte_at = |pos: usize| -> JResult<i32> { buf.get(pos).map(|b| *b as i32).ok_or_else(truncated_message) };
	let first = byte_at(0)?;
	if first & 0x80 == 0 {
		return Ok((first, 1));
	}
	let mut pos = 1;
	let mut result = first & 0x7f;
	let mut offset = 7;
	while offset < 32 {
		let b = byte_at(pos)?;
		pos += 1;
		result |= (b & 0x7f) << offset;
		if b & 0x80 == 0 {
			return Ok((result, pos));
		}
		offset += 7;
	}
	while offset < 64 {
		let b = byte_at(pos)?;
		pos += 1;
		if b & 0x80 == 0 {
			return Ok((result, pos));
		}
		offset += 7;
	}
	Err(malformed_varint())
}

// ---------------------------------------------------------------------------------------------
// Generic messages

/// Field type of a schema field (`proto.rs`).
#[derive(Clone, Copy)]
pub enum Kind {
	Int32,
	Int64,
	SInt64,
	Bool,
	Float,
	Double,
	/// Enum with values `0..=max` (unknown values are dropped by the lite parser).
	Enum(i32),
	Bytes,
	Message(&'static MsgDef),
}

impl Kind {
	fn wire_type(self) -> i32 {
		match self {
			Kind::Int32 | Kind::Int64 | Kind::SInt64 | Kind::Bool | Kind::Enum(_) => WIRETYPE_VARINT,
			Kind::Float => WIRETYPE_FIXED32,
			Kind::Double => WIRETYPE_FIXED64,
			Kind::Bytes | Kind::Message(_) => WIRETYPE_LENGTH_DELIMITED,
		}
	}

	fn is_packable(self) -> bool {
		!matches!(self, Kind::Bytes | Kind::Message(_))
	}
}

/// One field (or registered extension) of a message schema.
pub struct FieldDef {
	pub number: u32,
	pub kind: Kind,
	pub repeated: bool,
	pub required: bool,
}

/// A message schema: its fields and the extensions registered in
/// `JvmProtoBufUtil.EXTENSION_REGISTRY` for it.
pub struct MsgDef {
	pub name: &'static str,
	pub fields: &'static [FieldDef],
	pub extensions: &'static [FieldDef],
}

impl MsgDef {
	fn field(&'static self, number: u32) -> Option<&'static FieldDef> {
		self.fields.iter().find(|f| f.number == number)
	}

	fn extension(&'static self, number: u32) -> Option<&'static FieldDef> {
		self.extensions.iter().find(|f| f.number == number)
	}
}

/// A parsed field value.
#[derive(Clone, Debug)]
pub enum Val {
	I32(i32),
	I64(i64),
	Bool(bool),
	F32(u32),
	F64(u64),
	Bytes(Vec<u8>),
	Msg(Msg),
}

/// A parsed message: entries in wire order. Scalars: last occurrence wins; singular messages: all
/// occurrences merged (`mergeFrom`); repeated: all occurrences in order.
#[derive(Clone)]
pub struct Msg {
	pub def: &'static MsgDef,
	entries: Vec<(u32, Val)>,
}

impl std::fmt::Debug for Msg {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct(self.def.name).field("entries", &self.entries).finish()
	}
}

impl Msg {
	/// The default instance.
	pub fn empty(def: &'static MsgDef) -> Msg {
		Msg { def, entries: Vec::new() }
	}

	/// `hasX()` / `getXCount() > 0`.
	pub fn has(&self, number: u32) -> bool {
		self.entries.iter().any(|(n, _)| *n == number)
	}

	fn last(&self, number: u32) -> Option<&Val> {
		self.entries.iter().rev().find(|(n, _)| *n == number).map(|(_, v)| v)
	}

	/// Singular `int32` / enum field.
	pub fn int32(&self, number: u32) -> Option<i32> {
		match self.last(number) {
			Some(Val::I32(v)) => Some(*v),
			_ => None,
		}
	}

	/// Singular `int32` / enum field with its proto default.
	pub fn int32_or(&self, number: u32, default: i32) -> i32 {
		self.int32(number).unwrap_or(default)
	}

	pub fn int64(&self, number: u32) -> Option<i64> {
		match self.last(number) {
			Some(Val::I64(v)) => Some(*v),
			_ => None,
		}
	}

	pub fn bool_or(&self, number: u32, default: bool) -> bool {
		match self.last(number) {
			Some(Val::Bool(v)) => *v,
			_ => default,
		}
	}

	pub fn bytes(&self, number: u32) -> Option<&[u8]> {
		match self.last(number) {
			Some(Val::Bytes(v)) => Some(v),
			_ => None,
		}
	}

	/// Repeated `int32` field (packed and unpacked occurrences in order).
	pub fn int32_list(&self, number: u32) -> Vec<i32> {
		self.entries
			.iter()
			.filter_map(|(n, v)| match v {
				Val::I32(x) if *n == number => Some(*x),
				_ => None,
			})
			.collect()
	}

	/// Repeated message field.
	pub fn msg_list(&self, number: u32) -> Vec<&Msg> {
		self.entries
			.iter()
			.filter_map(|(n, v)| match v {
				Val::Msg(m) if *n == number => Some(m),
				_ => None,
			})
			.collect()
	}

	/// Singular message field: `None` when absent (`hasX()` false), else every occurrence merged.
	pub fn msg(&self, number: u32) -> Option<Msg> {
		let mut merged: Option<Msg> = None;
		for (n, v) in &self.entries {
			if *n != number {
				continue;
			}
			if let Val::Msg(m) = v {
				match &mut merged {
					None => merged = Some(m.clone()),
					Some(acc) => acc.entries.extend(m.entries.iter().cloned()),
				}
			}
		}
		merged
	}

	/// Singular message field, or the default instance of `def` when absent (`getX()`).
	pub fn msg_or_default(&self, number: u32, def: &'static MsgDef) -> Msg {
		self.msg(number).unwrap_or_else(|| Msg::empty(def))
	}

	/// `isInitialized()`: required fields present, recursively through message fields and
	/// registered message extensions.
	pub fn is_initialized(&self) -> bool {
		for f in self.def.fields.iter().chain(self.def.extensions.iter()) {
			if f.required && !self.has(f.number) {
				return false;
			}
			if let Kind::Message(_) = f.kind {
				if f.repeated {
					if !self.msg_list(f.number).iter().all(|m| m.is_initialized()) {
						return false;
					}
				} else if let Some(m) = self.msg(f.number) {
					if !m.is_initialized() {
						return false;
					}
				}
			}
		}
		true
	}
}

fn read_value(input: &mut CodedInput<'_>, kind: Kind) -> JResult<Option<Val>> {
	Ok(Some(match kind {
		Kind::Int32 => Val::I32(input.read_raw_varint32()?),
		Kind::Int64 => Val::I64(input.read_raw_varint64()?),
		Kind::SInt64 => {
			// `decodeZigZag64`
			let n = input.read_raw_varint64()?;
			Val::I64((((n as u64) >> 1) as i64) ^ -(n & 1))
		}
		Kind::Bool => Val::Bool(input.read_raw_varint64()? != 0),
		Kind::Float => Val::F32(input.read_raw_little_endian32()? as u32),
		Kind::Double => Val::F64(input.read_raw_little_endian64()? as u64),
		Kind::Enum(max) => {
			let raw = input.read_raw_varint32()?;
			if raw < 0 || raw > max {
				// `valueOf(raw) == null`: kept in unknown fields, the field stays as it was.
				return Ok(None);
			}
			Val::I32(raw)
		}
		Kind::Bytes => Val::Bytes(input.read_bytes()?.to_vec()),
		Kind::Message(def) => Val::Msg(input.read_message(def)?),
	}))
}

/// The generated parsing constructor (`parsePartialFrom(CodedInputStream, registry)`): reads tags
/// until tag 0 or an end-group tag.
pub fn parse_partial(input: &mut CodedInput<'_>, def: &'static MsgDef) -> JResult<Msg> {
	let mut msg = Msg::empty(def);
	loop {
		let tag = input.read_tag()?;
		if tag == 0 {
			break;
		}
		let number = tag_field_number(tag);
		let wire_type = tag_wire_type(tag);
		let (fd, is_ext) = match def.field(number) {
			Some(fd) => (Some(fd), false),
			None => (def.extension(number), true),
		};
		let Some(fd) = fd else {
			if !input.skip_field(tag)? {
				break;
			}
			continue;
		};
		if wire_type == fd.kind.wire_type() {
			if let Some(v) = read_value(input, fd.kind)? {
				msg.entries.push((number, v));
			}
			if is_ext {
				// `subBuilder.build()` of a message extension checks the (merged) value.
				if let Kind::Message(_) = fd.kind {
					let ok = if fd.repeated {
						msg.msg_list(number).last().is_none_or(|m| m.is_initialized())
					} else {
						msg.msg(number).is_none_or(|m| m.is_initialized())
					};
					if !ok {
						return Err(uninitialized_message());
					}
				}
			}
		} else if fd.repeated && fd.kind.is_packable() && wire_type == WIRETYPE_LENGTH_DELIMITED {
			let length = input.read_raw_varint32()?;
			let limit = input.push_limit(length)?;
			while input.get_bytes_until_limit() > 0 {
				if let Some(v) = read_value(input, fd.kind)? {
					msg.entries.push((number, v));
				}
			}
			input.pop_limit(limit);
		} else if !input.skip_field(tag)? {
			break;
		}
	}
	Ok(msg)
}

/// `Parser.parseFrom(InputStream, registry)` over `buf`: parse, `checkLastTagWas(0)`, then
/// `checkMessageInitialized`.
pub fn parse_from(buf: &[u8], def: &'static MsgDef) -> JResult<Msg> {
	let mut input = CodedInput::new(buf);
	let msg = parse_partial(&mut input, def)?;
	input.check_last_tag_was(0)?;
	if !msg.is_initialized() {
		return Err(uninitialized_as_invalid());
	}
	Ok(msg)
}

/// `Parser.parseDelimitedFrom(InputStream, registry)` over `buf`: `None` at end of stream, else the
/// message and the bytes consumed from the stream (size varint + limited body; on success the
/// parser reads its limited stream to the end).
pub fn parse_delimited_from(buf: &[u8], def: &'static MsgDef) -> JResult<Option<(Msg, usize)>> {
	if buf.is_empty() {
		return Ok(None);
	}
	let (size, header) = read_raw_varint32_stream(buf)?;
	let rest = &buf[header..];
	// `LimitedInputStream(input, size)`: a non-positive size reads nothing.
	let body = if size <= 0 { &rest[..0] } else { &rest[..rest.len().min(size as usize)] };
	let msg = parse_from(body, def)?;
	Ok(Some((msg, header + body.len())))
}

#[cfg(test)]
mod tests {
	use super::*;

	static INNER: MsgDef = MsgDef {
		name: "Inner",
		fields: &[FieldDef { number: 1, kind: Kind::Int32, repeated: false, required: true }],
		extensions: &[],
	};
	static OUTER: MsgDef = MsgDef {
		name: "Outer",
		fields: &[
			FieldDef { number: 1, kind: Kind::Int32, repeated: false, required: false },
			FieldDef { number: 2, kind: Kind::Int32, repeated: true, required: false },
			FieldDef { number: 3, kind: Kind::Message(&INNER), repeated: false, required: false },
			FieldDef { number: 4, kind: Kind::Enum(2), repeated: false, required: false },
		],
		extensions: &[],
	};

	fn msg_of(e: JavaThrowable) -> String {
		e.message.map(|m| m.to_string()).unwrap_or_default()
	}

	#[test]
	fn scalars_packed_and_merge() {
		// f1=5, f1=7 (last wins), f2 unpacked 1, f2 packed [2,3], f3 {} then f3 {f1=9},
		// f4=5 (unknown enum value), f4=1
		let bytes = [0x08, 5, 0x08, 7, 0x10, 1, 0x12, 2, 2, 3, 0x1a, 0, 0x1a, 2, 0x08, 9, 0x20, 5, 0x20, 1];
		let m = parse_from(&bytes, &OUTER).unwrap();
		assert_eq!(m.int32(1), Some(7));
		assert_eq!(m.int32_list(2), vec![1, 2, 3]);
		assert_eq!(m.msg(3).unwrap().int32(1), Some(9));
		assert_eq!(m.int32(4), Some(1));
		let m = parse_from(&[0x20, 1, 0x20, 5], &OUTER).unwrap();
		assert_eq!(m.int32(4), Some(1));
	}

	#[test]
	fn wire_errors() {
		assert!(msg_of(parse_from(&[0x08], &OUTER).unwrap_err()).starts_with("While parsing"));
		assert!(msg_of(parse_from(&[0x00], &OUTER).unwrap_err()).contains("invalid tag (zero)"));
		assert!(msg_of(parse_from(&[0x0c], &OUTER).unwrap_err()).contains("end-group tag"));
		assert!(msg_of(parse_from(&[0x0f], &OUTER).unwrap_err()).contains("invalid wire type"));
		// wrong wire type for a known field: skipped as unknown
		let m = parse_from(&[0x0d, 1, 2, 3, 4], &OUTER).unwrap();
		assert_eq!(m.int32(1), None);
		// missing required field in a nested message
		assert!(msg_of(parse_from(&[0x1a, 0], &OUTER).unwrap_err()).starts_with("Message was missing required fields."));
		// merged occurrences satisfy the required field
		assert!(parse_from(&[0x1a, 0, 0x1a, 2, 0x08, 1], &OUTER).is_ok());
		// malformed varint
		let bytes = [0x08, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01];
		assert!(msg_of(parse_from(&bytes, &OUTER).unwrap_err()).contains("malformed varint"));
		// nested message longer than the stream: read to the end of the stream (InputStream input)
		let m = parse_from(&[0x1a, 10, 0x08, 1], &OUTER).unwrap();
		assert_eq!(m.msg(3).unwrap().int32(1), Some(1));
		// packed field longer than the stream: truncated
		assert!(msg_of(parse_from(&[0x12, 5, 1], &OUTER).unwrap_err()).starts_with("While parsing"));
		// groups of unknown fields are skipped
		assert!(parse_from(&[0x2b, 0x08, 1, 0x2c], &OUTER).is_ok());
		assert!(msg_of(parse_from(&[0x2b, 0x08, 1, 0x34], &OUTER).unwrap_err()).contains("end-group tag"));
	}

	#[test]
	fn delimited() {
		assert!(parse_delimited_from(&[], &OUTER).unwrap().is_none());
		let (m, used) = parse_delimited_from(&[2, 0x08, 3, 0x99], &OUTER).unwrap().unwrap();
		assert_eq!((m.int32(1), used), (Some(3), 3));
		let (m, used) = parse_delimited_from(&[9, 0x08, 3], &OUTER).unwrap().unwrap();
		assert_eq!((m.int32(1), used), (Some(3), 3));
	}
}
