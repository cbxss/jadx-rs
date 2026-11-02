// Ported from protobuf-java 3.25.3 com/google/protobuf/CodedInputStream.java + InvalidProtocolBufferException.java + Utf8.java (copy-adapted from jadx-kotlin-metadata ext/kotlin_metadata/protobuf.rs)
//
// Hand-written library subset (PORTING.md resolved question 19n): the wire reader of protobuf-java
// 3.25.3 as the generated full-runtime parsers of aapt2-proto / bundletool call it.
//
// - `CodedInputStream` keeps Java's two decoders: `ArrayDecoder` (`newInstance(byte[])`; the input
//   is limited to the array by an initial `pushLimit(len)`) and `StreamDecoder`
//   (`newInstance(InputStream)`; 4096-byte refill buffer, `currentLimit = Integer.MAX_VALUE` until
//   a limit is pushed). Both keep the 3.25.3 fast/slow paths, the `int` arithmetic (wrapping, as
//   Java's) and the exception each path throws (e.g. a negative string length read from a stream
//   ends in `IllegalStateException("refillBuffer() called when -1 bytes were already available in
//   buffer")`, as in 3.25.3). Recursion limit 100, size limit `Integer.MAX_VALUE`.
// - `readMessage(Parser|Builder, registry)` / `readGroup(fieldNumber, ..)` take the parse step as a
//   closure (the caller's `parsePartialFrom` / `mergeFrom`), with Java's recursion / limit /
//   end-tag bookkeeping around it.
// - `ByteString` / `byte[]` results are `Vec<u8>`; `String` results are `JStr` (`readString` =
//   `new String(bytes, UTF_8)` with U+FFFD replacement, `readStringRequireUtf8` = strict
//   `Utf8.decodeUtf8`, "Protocol message had invalid UTF-8.").
// - The `WireFormat` tag helpers and the `Utf8` validity check live here too (for `message.rs`).
//
// Not reproduced: `ByteBuffer` / `Iterable<ByteBuffer>` inputs, aliasing (results are always
// copies), `skipField(tag, CodedOutputStream)` (lite runtime only), `CodedInputStreamReader`, and
// `InvalidProtocolBufferException.setThrownFromInputStream` / `setUnfinishedMessage` (nothing
// observable). `refillCallback` is always null in 3.25.3 (`SkippedDataSink` is never installed).
//
// Verified against protobuf-java-3.25.3.jar: `testdata/Cis.java` runs every case of
// `testdata/coded_input_stream_cases.txt` on the four decoder setups the unit test uses.

use jadx_java::java::exceptions::{
	throw, JavaThrowable, ThrowableClass, ILLEGAL_ARGUMENT_EXCEPTION, ILLEGAL_STATE_EXCEPTION, IO_EXCEPTION,
};
use jadx_java::java::io::{new_string, Charset, InputStream};
use jadx_java::java::{JResult, JStr};

// ---------------------------------------------------------------------------------------------
// InvalidProtocolBufferException

/// `com.google.protobuf.InvalidProtocolBufferException` (an `IOException`).
pub static INVALID_PROTOCOL_BUFFER_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "com.google.protobuf.InvalidProtocolBufferException", parent: Some(&IO_EXCEPTION) };

/// `com.google.protobuf.InvalidProtocolBufferException.InvalidWireTypeException`.
pub static INVALID_WIRE_TYPE_EXCEPTION: ThrowableClass = ThrowableClass {
	name: "com.google.protobuf.InvalidProtocolBufferException$InvalidWireTypeException",
	parent: Some(&INVALID_PROTOCOL_BUFFER_EXCEPTION),
};

fn invalid(msg: &str) -> JavaThrowable {
	JavaThrowable::new(&INVALID_PROTOCOL_BUFFER_EXCEPTION, msg)
}

/// `new InvalidProtocolBufferException(String description)`.
pub fn new_invalid_protocol_buffer_exception(description: &JStr) -> JavaThrowable {
	JavaThrowable::new(&INVALID_PROTOCOL_BUFFER_EXCEPTION, description.clone())
}

/// `new InvalidProtocolBufferException(IOException e)` (also the `Exception` overload): message
/// `e.getMessage()` (null stays null), cause `e`.
pub fn new_invalid_protocol_buffer_exception_io_exception(e: JavaThrowable) -> JavaThrowable {
	JavaThrowable { class: &INVALID_PROTOCOL_BUFFER_EXCEPTION, message: e.message.clone(), cause: None }.with_cause(e)
}

/// `InvalidProtocolBufferException.unwrapIOException()`: the cause if it is an `IOException`,
/// else the exception itself.
pub fn unwrap_io_exception(e: JavaThrowable) -> JavaThrowable {
	match &e.cause {
		Some(c) if c.is_instance_of(&IO_EXCEPTION) => (**c).clone(),
		_ => e,
	}
}

pub fn truncated_message() -> JavaThrowable {
	invalid(
		"While parsing a protocol message, the input ended unexpectedly in the middle of a field.  \
		 This could mean either that the input has been truncated or that an embedded message misreported its own length.",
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

/// `InvalidProtocolBufferException.invalidWireType()`: an `InvalidWireTypeException`.
pub fn invalid_wire_type() -> JavaThrowable {
	JavaThrowable::new(&INVALID_WIRE_TYPE_EXCEPTION, "Protocol message tag had invalid wire type.")
}

pub fn recursion_limit_exceeded() -> JavaThrowable {
	invalid(
		"Protocol message had too many levels of nesting.  May be malicious.  \
		 Use CodedInputStream.setRecursionLimit() to increase the depth limit.",
	)
}

pub fn size_limit_exceeded() -> JavaThrowable {
	invalid(
		"Protocol message was too large.  May be malicious.  \
		 Use CodedInputStream.setSizeLimit() to increase the size limit.",
	)
}

pub fn parse_failure() -> JavaThrowable {
	invalid("Failed to parse the message.")
}

pub fn invalid_utf8() -> JavaThrowable {
	invalid("Protocol message had invalid UTF-8.")
}

// ---------------------------------------------------------------------------------------------
// WireFormat

pub const WIRETYPE_VARINT: i32 = 0;
pub const WIRETYPE_FIXED64: i32 = 1;
pub const WIRETYPE_LENGTH_DELIMITED: i32 = 2;
pub const WIRETYPE_START_GROUP: i32 = 3;
pub const WIRETYPE_END_GROUP: i32 = 4;
pub const WIRETYPE_FIXED32: i32 = 5;

/// `WireFormat.getTagWireType(tag)`.
pub fn get_tag_wire_type(tag: i32) -> i32 {
	tag & 7
}

/// `WireFormat.getTagFieldNumber(tag)` (`tag >>> 3`).
pub fn get_tag_field_number(tag: i32) -> i32 {
	((tag as u32) >> 3) as i32
}

/// `WireFormat.makeTag(fieldNumber, wireType)`.
pub fn make_tag(field_number: i32, wire_type: i32) -> i32 {
	(field_number << 3) | wire_type
}

// ---------------------------------------------------------------------------------------------
// Utf8 / new String(byte[], UTF_8)

/// `Utf8.isValidUtf8(bytes)` (= `ByteString.isValidUtf8()`): well-formed UTF-8 without
/// surrogates, overlong forms or code points above U+10FFFF.
pub fn is_valid_utf8(bytes: &[u8]) -> bool {
	std::str::from_utf8(bytes).is_ok()
}

/// `Utf8.decodeUtf8(bytes, 0, bytes.length)`: strict; `invalidUtf8()` on malformed input.
pub fn decode_utf8(bytes: &[u8]) -> JResult<JStr> {
	match std::str::from_utf8(bytes) {
		Ok(s) => Ok(JStr::from_utf16(&s.encode_utf16().collect::<Vec<u16>>())),
		Err(_) => Err(invalid_utf8()),
	}
}

/// `new String(bytes, UTF_8)` (= `ByteString.toStringUtf8()`): malformed input replaced by U+FFFD
/// as the JDK decoder does.
pub fn new_string_utf8(bytes: &[u8]) -> JStr {
	let b: Vec<i8> = bytes.iter().map(|&x| x as i8).collect();
	new_string(&b, Charset::UTF_8)
}

fn decode_utf8_i8(bytes: &[i8]) -> JResult<JStr> {
	decode_utf8(&to_u8_vec(bytes))
}

fn to_u8_vec(bytes: &[i8]) -> Vec<u8> {
	bytes.iter().map(|&x| x as u8).collect()
}

// ---------------------------------------------------------------------------------------------
// CodedInputStream

const DEFAULT_BUFFER_SIZE: i32 = 4096;
const DEFAULT_SIZE_LIMIT: i32 = i32::MAX;
/// `defaultRecursionLimit` (never changed by jadx).
const DEFAULT_RECURSION_LIMIT: i32 = 100;

/// `com.google.protobuf.CodedInputStream`.
pub struct CodedInputStream<'a> {
	recursion_depth: i32,
	recursion_limit: i32,
	should_discard_unknown_fields: bool,
	decoder: Decoder<'a>,
}

enum Decoder<'a> {
	Array(ArrayDecoder<'a>),
	Stream(StreamDecoder<'a>),
}

macro_rules! dispatch {
	($self:ident, $d:ident => $e:expr) => {
		match &mut $self.decoder {
			Decoder::Array($d) => $e,
			Decoder::Stream($d) => $e,
		}
	};
}

macro_rules! dispatch_ref {
	($self:ident, $d:ident => $e:expr) => {
		match &$self.decoder {
			Decoder::Array($d) => $e,
			Decoder::Stream($d) => $e,
		}
	};
}

impl<'a> CodedInputStream<'a> {
	fn with_decoder(decoder: Decoder<'a>) -> CodedInputStream<'a> {
		CodedInputStream {
			recursion_depth: 0,
			recursion_limit: DEFAULT_RECURSION_LIMIT,
			should_discard_unknown_fields: false,
			decoder,
		}
	}

	/// `CodedInputStream.newInstance(InputStream)`.
	pub fn new_instance_input_stream(input: &'a mut dyn InputStream) -> CodedInputStream<'a> {
		Self::new_instance_input_stream_int(input, DEFAULT_BUFFER_SIZE)
	}

	/// `CodedInputStream.newInstance(InputStream, int bufferSize)`.
	pub fn new_instance_input_stream_int(input: &'a mut dyn InputStream, buffer_size: i32) -> CodedInputStream<'a> {
		if buffer_size <= 0 {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "bufferSize must be > 0"));
		}
		Self::with_decoder(Decoder::Stream(StreamDecoder::new(input, buffer_size)))
	}

	/// `CodedInputStream.newInstance(byte[])`.
	pub fn new_instance_byte_arr(buf: &'a [u8]) -> CodedInputStream<'a> {
		Self::new_instance_byte_arr_int_int(buf, 0, buf.len() as i32)
	}

	/// `CodedInputStream.newInstance(byte[], int off, int len)`: a failing initial `pushLimit(len)`
	/// is rethrown as `IllegalArgumentException(ex)`.
	pub fn new_instance_byte_arr_int_int(buf: &'a [u8], off: i32, len: i32) -> CodedInputStream<'a> {
		let mut result = Self::with_decoder(Decoder::Array(ArrayDecoder::new(buf, off, len)));
		if let Err(ex) = result.push_limit(len) {
			// The only reason pushLimit() might throw an exception here is if len is negative.
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, ex.to_string()).with_cause(ex));
		}
		result
	}

	/// `checkRecursionLimit()`.
	pub fn check_recursion_limit(&self) -> JResult<()> {
		if self.recursion_depth >= self.recursion_limit {
			return Err(recursion_limit_exceeded());
		}
		Ok(())
	}

	/// `setRecursionLimit(limit)`: returns the old limit.
	pub fn set_recursion_limit(&mut self, limit: i32) -> i32 {
		if limit < 0 {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, format!("Recursion limit cannot be negative: {}", limit)));
		}
		let old_limit = self.recursion_limit;
		self.recursion_limit = limit;
		old_limit
	}

	/// `setSizeLimit(limit)`: returns the old limit (only the stream decoder checks it).
	pub fn set_size_limit(&mut self, limit: i32) -> i32 {
		if limit < 0 {
			throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, format!("Size limit cannot be negative: {}", limit)));
		}
		dispatch!(self, d => {
			let old_limit = d.size_limit;
			d.size_limit = limit;
			old_limit
		})
	}

	/// `discardUnknownFields()`.
	pub fn discard_unknown_fields(&mut self) {
		self.should_discard_unknown_fields = true;
	}

	/// `unsetDiscardUnknownFields()`.
	pub fn unset_discard_unknown_fields(&mut self) {
		self.should_discard_unknown_fields = false;
	}

	/// `shouldDiscardUnknownFields()`.
	pub fn should_discard_unknown_fields(&self) -> bool {
		self.should_discard_unknown_fields
	}

	/// `decodeZigZag32(n)`.
	pub fn decode_zig_zag32(n: i32) -> i32 {
		(((n as u32) >> 1) as i32) ^ -(n & 1)
	}

	/// `decodeZigZag64(n)`.
	pub fn decode_zig_zag64(n: i64) -> i64 {
		(((n as u64) >> 1) as i64) ^ -(n & 1)
	}

	/// `CodedInputStream.readRawVarint32(int firstByte, InputStream input)` (`parseDelimitedFrom`).
	pub fn read_raw_varint32_int_input_stream(first_byte: i32, input: &mut dyn InputStream) -> JResult<i32> {
		if first_byte & 0x80 == 0 {
			return Ok(first_byte);
		}
		let mut result = first_byte & 0x7f;
		let mut offset = 7;
		while offset < 32 {
			let b = input.read()?;
			if b == -1 {
				return Err(truncated_message());
			}
			result |= (b & 0x7f) << offset;
			if b & 0x80 == 0 {
				return Ok(result);
			}
			offset += 7;
		}
		// Keep reading up to 64 bits.
		while offset < 64 {
			let b = input.read()?;
			if b == -1 {
				return Err(truncated_message());
			}
			if b & 0x80 == 0 {
				return Ok(result);
			}
			offset += 7;
		}
		Err(malformed_varint())
	}

	/// `CodedInputStream.readRawVarint32(InputStream input)` (package-private in Java).
	pub fn read_raw_varint32_input_stream(input: &mut dyn InputStream) -> JResult<i32> {
		let first_byte = input.read()?;
		if first_byte == -1 {
			return Err(truncated_message());
		}
		Self::read_raw_varint32_int_input_stream(first_byte, input)
	}

	// -- tags and skipping (the same code in both decoders) --

	/// `readTag()`: 0 at the end of the input (or of the current limit).
	pub fn read_tag(&mut self) -> JResult<i32> {
		if self.is_at_end()? {
			self.set_last_tag(0);
			return Ok(0);
		}
		let tag = self.read_raw_varint32()?;
		self.set_last_tag(tag);
		if get_tag_field_number(tag) == 0 {
			// If we actually read zero (or any tag number corresponding to field number zero),
			// that's not a valid tag.
			return Err(invalid_tag());
		}
		Ok(tag)
	}

	fn set_last_tag(&mut self, tag: i32) {
		dispatch!(self, d => d.last_tag = tag)
	}

	/// `checkLastTagWas(value)`.
	pub fn check_last_tag_was(&self, value: i32) -> JResult<()> {
		if self.get_last_tag() != value {
			return Err(invalid_end_tag());
		}
		Ok(())
	}

	/// `getLastTag()`.
	pub fn get_last_tag(&self) -> i32 {
		dispatch_ref!(self, d => d.last_tag)
	}

	/// `skipField(tag)`: `false` for an end-group tag.
	pub fn skip_field(&mut self, tag: i32) -> JResult<bool> {
		match get_tag_wire_type(tag) {
			WIRETYPE_VARINT => {
				self.skip_raw_varint()?;
				Ok(true)
			}
			WIRETYPE_FIXED64 => {
				self.skip_raw_bytes(8)?;
				Ok(true)
			}
			WIRETYPE_LENGTH_DELIMITED => {
				let size = self.read_raw_varint32()?;
				self.skip_raw_bytes(size)?;
				Ok(true)
			}
			WIRETYPE_START_GROUP => {
				self.skip_message()?;
				self.check_last_tag_was(make_tag(get_tag_field_number(tag), WIRETYPE_END_GROUP))?;
				Ok(true)
			}
			WIRETYPE_END_GROUP => Ok(false),
			WIRETYPE_FIXED32 => {
				self.skip_raw_bytes(4)?;
				Ok(true)
			}
			_ => Err(invalid_wire_type()),
		}
	}

	/// `skipMessage()`: skips fields until tag 0 or an end-group tag.
	pub fn skip_message(&mut self) -> JResult<()> {
		loop {
			let tag = self.read_tag()?;
			if tag == 0 || !self.skip_field(tag)? {
				return Ok(());
			}
		}
	}

	fn skip_raw_varint(&mut self) -> JResult<()> {
		dispatch!(self, d => d.skip_raw_varint())
	}

	// -- scalar readers --

	/// `readDouble()`.
	pub fn read_double(&mut self) -> JResult<f64> {
		Ok(f64::from_bits(self.read_raw_little_endian64()? as u64))
	}

	/// `readFloat()`.
	pub fn read_float(&mut self) -> JResult<f32> {
		Ok(f32::from_bits(self.read_raw_little_endian32()? as u32))
	}

	/// `readUInt64()`.
	pub fn read_uint64(&mut self) -> JResult<i64> {
		self.read_raw_varint64()
	}

	/// `readInt64()`.
	pub fn read_int64(&mut self) -> JResult<i64> {
		self.read_raw_varint64()
	}

	/// `readInt32()`.
	pub fn read_int32(&mut self) -> JResult<i32> {
		self.read_raw_varint32()
	}

	/// `readFixed64()`.
	pub fn read_fixed64(&mut self) -> JResult<i64> {
		self.read_raw_little_endian64()
	}

	/// `readFixed32()`.
	pub fn read_fixed32(&mut self) -> JResult<i32> {
		self.read_raw_little_endian32()
	}

	/// `readBool()`.
	pub fn read_bool(&mut self) -> JResult<bool> {
		Ok(self.read_raw_varint64()? != 0)
	}

	/// `readUInt32()`.
	pub fn read_uint32(&mut self) -> JResult<i32> {
		self.read_raw_varint32()
	}

	/// `readEnum()`.
	pub fn read_enum(&mut self) -> JResult<i32> {
		self.read_raw_varint32()
	}

	/// `readSFixed32()`.
	pub fn read_sfixed32(&mut self) -> JResult<i32> {
		self.read_raw_little_endian32()
	}

	/// `readSFixed64()`.
	pub fn read_sfixed64(&mut self) -> JResult<i64> {
		self.read_raw_little_endian64()
	}

	/// `readSInt32()`.
	pub fn read_sint32(&mut self) -> JResult<i32> {
		Ok(Self::decode_zig_zag32(self.read_raw_varint32()?))
	}

	/// `readSInt64()`.
	pub fn read_sint64(&mut self) -> JResult<i64> {
		Ok(Self::decode_zig_zag64(self.read_raw_varint64()?))
	}

	/// `readString()`: `new String(bytes, UTF_8)` (malformed input replaced).
	pub fn read_string(&mut self) -> JResult<JStr> {
		dispatch!(self, d => d.read_string())
	}

	/// `readStringRequireUtf8()`: "Protocol message had invalid UTF-8." on malformed input.
	pub fn read_string_require_utf8(&mut self) -> JResult<JStr> {
		dispatch!(self, d => d.read_string_require_utf8())
	}

	/// `readBytes()` (the `ByteString`'s bytes).
	pub fn read_bytes(&mut self) -> JResult<Vec<u8>> {
		dispatch!(self, d => d.read_bytes())
	}

	/// `readByteArray()`.
	pub fn read_byte_array(&mut self) -> JResult<Vec<u8>> {
		dispatch!(self, d => d.read_byte_array())
	}

	// -- embedded messages and groups --

	/// `readMessage(builder|parser, registry)`: length, `checkRecursionLimit()`, `pushLimit`,
	/// `parse` (the message's `mergeFrom` / `parsePartialFrom`), `checkLastTagWas(0)`, the whole
	/// length must have been consumed (else `truncatedMessage()`), `popLimit`.
	pub fn read_message_with<T>(&mut self, parse: impl FnOnce(&mut CodedInputStream<'a>) -> JResult<T>) -> JResult<T> {
		let length = self.read_raw_varint32()?;
		self.check_recursion_limit()?;
		let old_limit = self.push_limit(length)?;
		self.recursion_depth += 1;
		let result = parse(self)?;
		self.check_last_tag_was(0)?;
		self.recursion_depth -= 1;
		// Make sure that we parsed the entire message.
		if self.get_bytes_until_limit() != 0 {
			return Err(truncated_message());
		}
		self.pop_limit(old_limit);
		Ok(result)
	}

	/// `readGroup(fieldNumber, builder|parser, registry)` (and `readUnknownGroup`):
	/// `checkRecursionLimit()`, `parse`, `checkLastTagWas(makeTag(fieldNumber, END_GROUP))`.
	pub fn read_group_with<T>(
		&mut self,
		field_number: i32,
		parse: impl FnOnce(&mut CodedInputStream<'a>) -> JResult<T>,
	) -> JResult<T> {
		self.check_recursion_limit()?;
		self.recursion_depth += 1;
		let result = parse(self)?;
		self.check_last_tag_was(make_tag(field_number, WIRETYPE_END_GROUP))?;
		self.recursion_depth -= 1;
		Ok(result)
	}

	// -- raw readers and limits --

	/// `readRawVarint32()`: the low 32 bits of a varint of at most 10 bytes.
	pub fn read_raw_varint32(&mut self) -> JResult<i32> {
		dispatch!(self, d => d.read_raw_varint32())
	}

	/// `readRawVarint64()`.
	pub fn read_raw_varint64(&mut self) -> JResult<i64> {
		dispatch!(self, d => d.read_raw_varint64())
	}

	/// `readRawLittleEndian32()`.
	pub fn read_raw_little_endian32(&mut self) -> JResult<i32> {
		dispatch!(self, d => d.read_raw_little_endian32())
	}

	/// `readRawLittleEndian64()`.
	pub fn read_raw_little_endian64(&mut self) -> JResult<i64> {
		dispatch!(self, d => d.read_raw_little_endian64())
	}

	/// `enableAliasing(enabled)`: recorded by the array decoder; results are always copies here.
	pub fn enable_aliasing(&mut self, enabled: bool) {
		if let Decoder::Array(d) = &mut self.decoder {
			d.enable_aliasing = enabled;
		}
	}

	/// `resetSizeCounter()`.
	pub fn reset_size_counter(&mut self) {
		dispatch!(self, d => d.reset_size_counter())
	}

	/// `pushLimit(byteLimit)`: returns the old limit.
	pub fn push_limit(&mut self, byte_limit: i32) -> JResult<i32> {
		dispatch!(self, d => d.push_limit(byte_limit))
	}

	/// `popLimit(oldLimit)`.
	pub fn pop_limit(&mut self, old_limit: i32) {
		dispatch!(self, d => d.pop_limit(old_limit))
	}

	/// `getBytesUntilLimit()`: -1 when no limit is set.
	pub fn get_bytes_until_limit(&self) -> i32 {
		dispatch_ref!(self, d => d.get_bytes_until_limit())
	}

	/// `isAtEnd()`: the stream decoder may read from the stream.
	pub fn is_at_end(&mut self) -> JResult<bool> {
		dispatch!(self, d => d.is_at_end())
	}

	/// `getTotalBytesRead()`.
	pub fn get_total_bytes_read(&self) -> i32 {
		dispatch_ref!(self, d => d.get_total_bytes_read())
	}

	/// `readRawByte()`.
	pub fn read_raw_byte(&mut self) -> JResult<i8> {
		dispatch!(self, d => d.read_raw_byte())
	}

	/// `readRawBytes(size)`.
	pub fn read_raw_bytes(&mut self, size: i32) -> JResult<Vec<u8>> {
		dispatch!(self, d => d.read_raw_bytes(size))
	}

	/// `skipRawBytes(size)`.
	pub fn skip_raw_bytes(&mut self, size: i32) -> JResult<()> {
		dispatch!(self, d => d.skip_raw_bytes(size))
	}
}

// ---------------------------------------------------------------------------------------------
// Varint fast paths (the shape shared by ArrayDecoder / StreamDecoder `readRawVarint32/64`): `get`
// reads the buffer without checking `end` (as Java's array access does), `None` = take the slow
// path.

const M7: i32 = !0 << 7;
const M14: i32 = !0 << 14;
const M21: i32 = !0 << 21;
const M28: i32 = !0 << 28;

fn varint32_fast_path(get: impl Fn(i32) -> i8, pos: i32, end: i32) -> Option<(i32, i32)> {
	let mut p = pos;
	if end == p {
		return None;
	}
	let mut x = get(p) as i32;
	p += 1;
	if x >= 0 {
		return Some((x, p));
	} else if end.wrapping_sub(p) < 9 {
		return None;
	}
	x ^= (get(p) as i32) << 7;
	p += 1;
	if x < 0 {
		x ^= M7;
	} else {
		x ^= (get(p) as i32) << 14;
		p += 1;
		if x >= 0 {
			x ^= M7 ^ M14;
		} else {
			x ^= (get(p) as i32) << 21;
			p += 1;
			if x < 0 {
				x ^= M7 ^ M14 ^ M21;
			} else {
				let y = get(p) as i32;
				p += 1;
				x ^= y << 28;
				x ^= M7 ^ M14 ^ M21 ^ M28;
				if y < 0 {
					let mut malformed = true;
					for _ in 0..5 {
						let b = get(p);
						p += 1;
						if b >= 0 {
							malformed = false;
							break;
						}
					}
					if malformed {
						return None; // Will throw malformedVarint()
					}
				}
			}
		}
	}
	Some((x, p))
}

fn varint64_fast_path(get: impl Fn(i32) -> i8, pos: i32, end: i32) -> Option<(i64, i32)> {
	const L7: i64 = !0 << 7;
	const L14: i64 = !0 << 14;
	const L21: i64 = !0 << 21;
	const L28: i64 = !0 << 28;
	const L35: i64 = !0 << 35;
	const L42: i64 = !0 << 42;
	const L49: i64 = !0 << 49;
	const L56: i64 = !0 << 56;
	let mut p = pos;
	if end == p {
		return None;
	}
	let mut y = get(p) as i32;
	p += 1;
	if y >= 0 {
		return Some((y as i64, p));
	} else if end.wrapping_sub(p) < 9 {
		return None;
	}
	let x: i64;
	y ^= (get(p) as i32) << 7;
	p += 1;
	if y < 0 {
		x = (y ^ M7) as i64;
	} else {
		y ^= (get(p) as i32) << 14;
		p += 1;
		if y >= 0 {
			x = (y ^ (M7 ^ M14)) as i64;
		} else {
			y ^= (get(p) as i32) << 21;
			p += 1;
			if y < 0 {
				x = (y ^ (M7 ^ M14 ^ M21)) as i64;
			} else {
				let mut xx = (y as i64) ^ ((get(p) as i64) << 28);
				p += 1;
				if xx >= 0 {
					xx ^= L7 ^ L14 ^ L21 ^ L28;
				} else {
					xx ^= (get(p) as i64) << 35;
					p += 1;
					if xx < 0 {
						xx ^= L7 ^ L14 ^ L21 ^ L28 ^ L35;
					} else {
						xx ^= (get(p) as i64) << 42;
						p += 1;
						if xx >= 0 {
							xx ^= L7 ^ L14 ^ L21 ^ L28 ^ L35 ^ L42;
						} else {
							xx ^= (get(p) as i64) << 49;
							p += 1;
							if xx < 0 {
								xx ^= L7 ^ L14 ^ L21 ^ L28 ^ L35 ^ L42 ^ L49;
							} else {
								xx ^= (get(p) as i64) << 56;
								p += 1;
								xx ^= L7 ^ L14 ^ L21 ^ L28 ^ L35 ^ L42 ^ L49 ^ L56;
								if xx < 0 {
									let b = get(p);
									p += 1;
									if b < 0 {
										return None; // Will throw malformedVarint()
									}
								}
							}
						}
					}
				}
				x = xx;
			}
		}
	}
	Some((x, p))
}

// ---------------------------------------------------------------------------------------------
// ArrayDecoder

struct ArrayDecoder<'a> {
	buffer: &'a [u8],
	limit: i32,
	buffer_size_after_limit: i32,
	pos: i32,
	start_pos: i32,
	last_tag: i32,
	enable_aliasing: bool,
	current_limit: i32,
	/// `CodedInputStream.sizeLimit` (not checked by this decoder).
	size_limit: i32,
}

impl<'a> ArrayDecoder<'a> {
	fn new(buffer: &'a [u8], offset: i32, len: i32) -> ArrayDecoder<'a> {
		ArrayDecoder {
			buffer,
			limit: offset.wrapping_add(len),
			buffer_size_after_limit: 0,
			pos: offset,
			start_pos: offset,
			last_tag: 0,
			enable_aliasing: false,
			current_limit: DEFAULT_SIZE_LIMIT,
			size_limit: DEFAULT_SIZE_LIMIT,
		}
	}

	fn get(&self, i: i32) -> i8 {
		self.buffer[i as usize] as i8
	}

	fn slice(&self, from: i32, size: i32) -> &'a [u8] {
		let buffer: &'a [u8] = self.buffer;
		&buffer[from as usize..(from + size) as usize]
	}

	fn read_string(&mut self) -> JResult<JStr> {
		let size = self.read_raw_varint32()?;
		if size > 0 && size <= self.limit - self.pos {
			// Fast path: We already have the bytes in a contiguous buffer, so just copy directly
			// from it.
			let result = new_string_utf8(self.slice(self.pos, size));
			self.pos += size;
			return Ok(result);
		}
		if size == 0 {
			return Ok(JStr::new());
		}
		if size < 0 {
			return Err(negative_size());
		}
		Err(truncated_message())
	}

	fn read_string_require_utf8(&mut self) -> JResult<JStr> {
		let size = self.read_raw_varint32()?;
		if size > 0 && size <= self.limit - self.pos {
			let result = decode_utf8(self.slice(self.pos, size))?;
			self.pos += size;
			return Ok(result);
		}
		if size == 0 {
			return Ok(JStr::new());
		}
		if size <= 0 {
			return Err(negative_size());
		}
		Err(truncated_message())
	}

	fn read_bytes(&mut self) -> JResult<Vec<u8>> {
		let size = self.read_raw_varint32()?;
		if size > 0 && size <= self.limit - self.pos {
			let result = self.slice(self.pos, size).to_vec();
			self.pos += size;
			return Ok(result);
		}
		if size == 0 {
			return Ok(Vec::new());
		}
		// Slow path: Build a byte array first then copy it.
		self.read_raw_bytes(size)
	}

	fn read_byte_array(&mut self) -> JResult<Vec<u8>> {
		let size = self.read_raw_varint32()?;
		self.read_raw_bytes(size)
	}

	fn read_raw_varint32(&mut self) -> JResult<i32> {
		let buffer = self.buffer;
		if let Some((x, p)) = varint32_fast_path(|i| buffer[i as usize] as i8, self.pos, self.limit) {
			self.pos = p;
			return Ok(x);
		}
		Ok(self.read_raw_varint64_slow_path()? as i32)
	}

	fn skip_raw_varint(&mut self) -> JResult<()> {
		if self.limit - self.pos >= 10 {
			// skipRawVarintFastPath
			for _ in 0..10 {
				let b = self.get(self.pos);
				self.pos += 1;
				if b >= 0 {
					return Ok(());
				}
			}
			return Err(malformed_varint());
		}
		// skipRawVarintSlowPath
		for _ in 0..10 {
			if self.read_raw_byte()? >= 0 {
				return Ok(());
			}
		}
		Err(malformed_varint())
	}

	fn read_raw_varint64(&mut self) -> JResult<i64> {
		let buffer = self.buffer;
		if let Some((x, p)) = varint64_fast_path(|i| buffer[i as usize] as i8, self.pos, self.limit) {
			self.pos = p;
			return Ok(x);
		}
		self.read_raw_varint64_slow_path()
	}

	fn read_raw_varint64_slow_path(&mut self) -> JResult<i64> {
		let mut result: i64 = 0;
		let mut shift = 0;
		while shift < 64 {
			let b = self.read_raw_byte()?;
			result |= ((b & 0x7f) as i64) << shift;
			if (b as i32 & 0x80) == 0 {
				return Ok(result);
			}
			shift += 7;
		}
		Err(malformed_varint())
	}

	fn read_raw_little_endian32(&mut self) -> JResult<i32> {
		let temp_pos = self.pos;
		if self.limit - temp_pos < 4 {
			return Err(truncated_message());
		}
		self.pos = temp_pos + 4;
		let b = self.slice(temp_pos, 4);
		Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
	}

	fn read_raw_little_endian64(&mut self) -> JResult<i64> {
		let temp_pos = self.pos;
		if self.limit - temp_pos < 8 {
			return Err(truncated_message());
		}
		self.pos = temp_pos + 8;
		let b = self.slice(temp_pos, 8);
		Ok(i64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]))
	}

	fn reset_size_counter(&mut self) {
		self.start_pos = self.pos;
	}

	fn push_limit(&mut self, byte_limit: i32) -> JResult<i32> {
		if byte_limit < 0 {
			return Err(negative_size());
		}
		let byte_limit = byte_limit.wrapping_add(self.get_total_bytes_read());
		if byte_limit < 0 {
			return Err(parse_failure());
		}
		let old_limit = self.current_limit;
		if byte_limit > old_limit {
			return Err(truncated_message());
		}
		self.current_limit = byte_limit;
		self.recompute_buffer_size_after_limit();
		Ok(old_limit)
	}

	fn recompute_buffer_size_after_limit(&mut self) {
		self.limit = self.limit.wrapping_add(self.buffer_size_after_limit);
		let buffer_end = self.limit.wrapping_sub(self.start_pos);
		if buffer_end > self.current_limit {
			// Limit is in current buffer.
			self.buffer_size_after_limit = buffer_end.wrapping_sub(self.current_limit);
			self.limit = self.limit.wrapping_sub(self.buffer_size_after_limit);
		} else {
			self.buffer_size_after_limit = 0;
		}
	}

	fn pop_limit(&mut self, old_limit: i32) {
		self.current_limit = old_limit;
		self.recompute_buffer_size_after_limit();
	}

	fn get_bytes_until_limit(&self) -> i32 {
		if self.current_limit == DEFAULT_SIZE_LIMIT {
			return -1;
		}
		self.current_limit.wrapping_sub(self.get_total_bytes_read())
	}

	fn is_at_end(&mut self) -> JResult<bool> {
		Ok(self.pos == self.limit)
	}

	fn get_total_bytes_read(&self) -> i32 {
		self.pos.wrapping_sub(self.start_pos)
	}

	fn read_raw_byte(&mut self) -> JResult<i8> {
		if self.pos == self.limit {
			return Err(truncated_message());
		}
		let b = self.get(self.pos);
		self.pos += 1;
		Ok(b)
	}

	fn read_raw_bytes(&mut self, length: i32) -> JResult<Vec<u8>> {
		if length > 0 && length <= self.limit - self.pos {
			let temp_pos = self.pos;
			self.pos += length;
			return Ok(self.slice(temp_pos, length).to_vec());
		}
		if length <= 0 {
			if length == 0 {
				return Ok(Vec::new());
			}
			return Err(negative_size());
		}
		Err(truncated_message())
	}

	fn skip_raw_bytes(&mut self, length: i32) -> JResult<()> {
		if length >= 0 && length <= self.limit - self.pos {
			// We have all the bytes we need already.
			self.pos += length;
			return Ok(());
		}
		if length < 0 {
			return Err(negative_size());
		}
		Err(truncated_message())
	}
}

// ---------------------------------------------------------------------------------------------
// StreamDecoder

struct StreamDecoder<'a> {
	input: &'a mut dyn InputStream,
	buffer: Vec<i8>,
	/// bytes of valid data in `buffer`
	buffer_size: i32,
	buffer_size_after_limit: i32,
	pos: i32,
	last_tag: i32,
	/// bytes read before the start of `buffer`
	total_bytes_retired: i32,
	/// absolute position of the end of the current message
	current_limit: i32,
	/// `CodedInputStream.sizeLimit`
	size_limit: i32,
}

/// `StreamDecoder.read(InputStream, byte[], int, int)` (its `setThrownFromInputStream` marking is
/// not observable).
fn stream_read(input: &mut dyn InputStream, data: &mut [i8], offset: i32, length: i32) -> JResult<i32> {
	input.read_byte_arr_int_int(data, offset, length)
}

impl<'a> StreamDecoder<'a> {
	fn new(input: &'a mut dyn InputStream, buffer_size: i32) -> StreamDecoder<'a> {
		StreamDecoder {
			input,
			buffer: vec![0i8; buffer_size as usize],
			buffer_size: 0,
			buffer_size_after_limit: 0,
			pos: 0,
			last_tag: 0,
			total_bytes_retired: 0,
			current_limit: DEFAULT_SIZE_LIMIT,
			size_limit: DEFAULT_SIZE_LIMIT,
		}
	}

	fn buffer_len(&self) -> i32 {
		self.buffer.len() as i32
	}

	fn slice(&self, from: i32, size: i32) -> &[i8] {
		&self.buffer[from as usize..(from + size) as usize]
	}

	fn read_string(&mut self) -> JResult<JStr> {
		let size = self.read_raw_varint32()?;
		if size > 0 && size <= self.buffer_size - self.pos {
			// Fast path: We already have the bytes in a contiguous buffer, so just copy directly
			// from it.
			let result = new_string(self.slice(self.pos, size), Charset::UTF_8);
			self.pos += size;
			return Ok(result);
		}
		if size == 0 {
			return Ok(JStr::new());
		}
		if size <= self.buffer_size {
			self.refill_buffer(size)?;
			let result = new_string(self.slice(self.pos, size), Charset::UTF_8);
			self.pos += size;
			return Ok(result);
		}
		// Slow path: Build a byte array first then copy it.
		Ok(new_string(&self.read_raw_bytes_slow_path(size)?, Charset::UTF_8))
	}

	fn read_string_require_utf8(&mut self) -> JResult<JStr> {
		let size = self.read_raw_varint32()?;
		let old_pos = self.pos;
		if size <= self.buffer_size - old_pos && size > 0 {
			// Fast path: We already have the bytes in a contiguous buffer
			self.pos = old_pos + size;
			return decode_utf8_i8(self.slice(old_pos, size));
		}
		if size == 0 {
			return Ok(JStr::new());
		}
		if size <= self.buffer_size {
			self.refill_buffer(size)?;
			self.pos = size;
			return decode_utf8_i8(self.slice(0, size));
		}
		// Slow path: Build a byte array first then copy it.
		let bytes = self.read_raw_bytes_slow_path(size)?;
		decode_utf8_i8(&bytes)
	}

	fn read_bytes(&mut self) -> JResult<Vec<u8>> {
		let size = self.read_raw_varint32()?;
		if size <= self.buffer_size - self.pos && size > 0 {
			// Fast path: We already have the bytes in a contiguous buffer, so just copy directly
			// from it.
			let result = to_u8_vec(self.slice(self.pos, size));
			self.pos += size;
			return Ok(result);
		}
		if size == 0 {
			return Ok(Vec::new());
		}
		// `readBytesSlowPath(size)`: the same bytes as `readRawBytesSlowPath`.
		Ok(to_u8_vec(&self.read_raw_bytes_slow_path(size)?))
	}

	fn read_byte_array(&mut self) -> JResult<Vec<u8>> {
		let size = self.read_raw_varint32()?;
		if size <= self.buffer_size - self.pos && size > 0 {
			let result = to_u8_vec(self.slice(self.pos, size));
			self.pos += size;
			return Ok(result);
		}
		// Slow path: Build a byte array first then copy it.
		Ok(to_u8_vec(&self.read_raw_bytes_slow_path(size)?))
	}

	fn read_raw_varint32(&mut self) -> JResult<i32> {
		let buffer = &self.buffer;
		if let Some((x, p)) = varint32_fast_path(|i| buffer[i as usize], self.pos, self.buffer_size) {
			self.pos = p;
			return Ok(x);
		}
		Ok(self.read_raw_varint64_slow_path()? as i32)
	}

	fn skip_raw_varint(&mut self) -> JResult<()> {
		if self.buffer_size - self.pos >= 10 {
			// skipRawVarintFastPath
			for _ in 0..10 {
				let b = self.buffer[self.pos as usize];
				self.pos += 1;
				if b >= 0 {
					return Ok(());
				}
			}
			return Err(malformed_varint());
		}
		// skipRawVarintSlowPath
		for _ in 0..10 {
			if self.read_raw_byte()? >= 0 {
				return Ok(());
			}
		}
		Err(malformed_varint())
	}

	fn read_raw_varint64(&mut self) -> JResult<i64> {
		let buffer = &self.buffer;
		if let Some((x, p)) = varint64_fast_path(|i| buffer[i as usize], self.pos, self.buffer_size) {
			self.pos = p;
			return Ok(x);
		}
		self.read_raw_varint64_slow_path()
	}

	fn read_raw_varint64_slow_path(&mut self) -> JResult<i64> {
		let mut result: i64 = 0;
		let mut shift = 0;
		while shift < 64 {
			let b = self.read_raw_byte()?;
			result |= ((b & 0x7f) as i64) << shift;
			if (b as i32 & 0x80) == 0 {
				return Ok(result);
			}
			shift += 7;
		}
		Err(malformed_varint())
	}

	fn read_raw_little_endian32(&mut self) -> JResult<i32> {
		let mut temp_pos = self.pos;
		if self.buffer_size - temp_pos < 4 {
			self.refill_buffer(4)?;
			temp_pos = self.pos;
		}
		self.pos = temp_pos + 4;
		let b = self.slice(temp_pos, 4);
		Ok(i32::from_le_bytes([b[0] as u8, b[1] as u8, b[2] as u8, b[3] as u8]))
	}

	fn read_raw_little_endian64(&mut self) -> JResult<i64> {
		let mut temp_pos = self.pos;
		if self.buffer_size - temp_pos < 8 {
			self.refill_buffer(8)?;
			temp_pos = self.pos;
		}
		self.pos = temp_pos + 8;
		let b = self.slice(temp_pos, 8);
		Ok(i64::from_le_bytes([
			b[0] as u8, b[1] as u8, b[2] as u8, b[3] as u8, b[4] as u8, b[5] as u8, b[6] as u8, b[7] as u8,
		]))
	}

	fn reset_size_counter(&mut self) {
		self.total_bytes_retired = self.pos.wrapping_neg();
	}

	fn push_limit(&mut self, byte_limit: i32) -> JResult<i32> {
		if byte_limit < 0 {
			return Err(negative_size());
		}
		let byte_limit = byte_limit.wrapping_add(self.total_bytes_retired).wrapping_add(self.pos);
		let old_limit = self.current_limit;
		if byte_limit > old_limit {
			return Err(truncated_message());
		}
		self.current_limit = byte_limit;
		self.recompute_buffer_size_after_limit();
		Ok(old_limit)
	}

	fn recompute_buffer_size_after_limit(&mut self) {
		self.buffer_size = self.buffer_size.wrapping_add(self.buffer_size_after_limit);
		let buffer_end = self.total_bytes_retired.wrapping_add(self.buffer_size);
		if buffer_end > self.current_limit {
			// Limit is in current buffer.
			self.buffer_size_after_limit = buffer_end.wrapping_sub(self.current_limit);
			self.buffer_size = self.buffer_size.wrapping_sub(self.buffer_size_after_limit);
		} else {
			self.buffer_size_after_limit = 0;
		}
	}

	fn pop_limit(&mut self, old_limit: i32) {
		self.current_limit = old_limit;
		self.recompute_buffer_size_after_limit();
	}

	fn get_bytes_until_limit(&self) -> i32 {
		if self.current_limit == DEFAULT_SIZE_LIMIT {
			return -1;
		}
		let current_absolute_position = self.total_bytes_retired.wrapping_add(self.pos);
		self.current_limit.wrapping_sub(current_absolute_position)
	}

	fn is_at_end(&mut self) -> JResult<bool> {
		Ok(self.pos == self.buffer_size && !self.try_refill_buffer(1)?)
	}

	fn get_total_bytes_read(&self) -> i32 {
		self.total_bytes_retired.wrapping_add(self.pos)
	}

	/// `refillBuffer(n)`: at least `n` bytes in the buffer, else size-limit / truncated error.
	fn refill_buffer(&mut self, n: i32) -> JResult<()> {
		if !self.try_refill_buffer(n)? {
			// We have to distinguish the exception between sizeLimitExceeded and truncatedMessage.
			if n > self.size_limit.wrapping_sub(self.total_bytes_retired).wrapping_sub(self.pos) {
				return Err(size_limit_exceeded());
			}
			return Err(truncated_message());
		}
		Ok(())
	}

	/// `tryRefillBuffer(n)` (its tail recursion is a loop here).
	fn try_refill_buffer(&mut self, n: i32) -> JResult<bool> {
		loop {
			if self.pos.wrapping_add(n) <= self.buffer_size {
				throw(JavaThrowable::new(
					&ILLEGAL_STATE_EXCEPTION,
					format!("refillBuffer() called when {} bytes were already available in buffer", n),
				));
			}
			// Check whether the size of total message needs to read is bigger than the size limit.
			// We shouldn't throw an exception here as isAtEnd() function needs to get this
			// function's return as the result.
			if n > self.size_limit.wrapping_sub(self.total_bytes_retired).wrapping_sub(self.pos)
				|| self.total_bytes_retired.wrapping_add(self.pos).wrapping_add(n) > self.current_limit
			{
				// Oops, we hit a limit.
				return Ok(false);
			}
			let temp_pos = self.pos;
			if temp_pos > 0 {
				if self.buffer_size > temp_pos {
					self.buffer.copy_within(temp_pos as usize..self.buffer_size as usize, 0);
				}
				self.total_bytes_retired = self.total_bytes_retired.wrapping_add(temp_pos);
				self.buffer_size -= temp_pos;
				self.pos = 0;
			}
			// Here we should refill the buffer as many bytes as possible.
			let len = (self.buffer_len() - self.buffer_size)
				.min(self.size_limit.wrapping_sub(self.total_bytes_retired).wrapping_sub(self.buffer_size));
			let off = self.buffer_size;
			let bytes_read = stream_read(&mut *self.input, &mut self.buffer, off, len)?;
			if bytes_read == 0 || bytes_read < -1 || bytes_read > self.buffer_len() {
				throw(JavaThrowable::new(
					&ILLEGAL_STATE_EXCEPTION,
					format!(
						"class {}#read(byte[]) returned invalid result: {}\nThe InputStream implementation is buggy.",
						self.input.class_name(),
						bytes_read
					),
				));
			}
			if bytes_read > 0 {
				self.buffer_size += bytes_read;
				self.recompute_buffer_size_after_limit();
				if self.buffer_size >= n {
					return Ok(true);
				}
				continue;
			}
			return Ok(false);
		}
	}

	fn read_raw_byte(&mut self) -> JResult<i8> {
		if self.pos == self.buffer_size {
			self.refill_buffer(1)?;
		}
		let b = self.buffer[self.pos as usize];
		self.pos += 1;
		Ok(b)
	}

	fn read_raw_bytes(&mut self, size: i32) -> JResult<Vec<u8>> {
		let temp_pos = self.pos;
		if size <= self.buffer_size - temp_pos && size > 0 {
			self.pos = temp_pos + size;
			return Ok(to_u8_vec(self.slice(temp_pos, size)));
		}
		// Slow path: Build a byte array first then copy it.
		Ok(to_u8_vec(&self.read_raw_bytes_slow_path(size)?))
	}

	/// `readRawBytesSlowPath(size, ensureNoLeakedReferences)`.
	fn read_raw_bytes_slow_path(&mut self, size: i32) -> JResult<Vec<i8>> {
		// Attempt to read the data in one byte array when it's safe to do.
		if let Some(result) = self.read_raw_bytes_slow_path_one_chunk(size)? {
			return Ok(result);
		}
		let original_buffer_pos = self.pos;
		let buffered_bytes = self.buffer_size - self.pos;
		// Mark the current buffer consumed.
		self.total_bytes_retired = self.total_bytes_retired.wrapping_add(self.buffer_size);
		self.pos = 0;
		self.buffer_size = 0;
		// Determine the number of bytes we need to read from the input stream.
		let size_left = size - buffered_bytes;
		// The size is very large. For security reasons we read them in small chunks.
		let chunks = self.read_raw_bytes_slow_path_remaining_chunks(size_left)?;
		// OK, got everything. Now concatenate it all into one buffer.
		let mut bytes = Vec::with_capacity(size as usize);
		bytes.extend_from_slice(
			&self.buffer[original_buffer_pos as usize..(original_buffer_pos + buffered_bytes) as usize],
		);
		for chunk in chunks {
			bytes.extend_from_slice(&chunk);
		}
		Ok(bytes)
	}

	/// `readRawBytesSlowPathOneChunk(size)`: `None` when the bytes must be read in chunks.
	fn read_raw_bytes_slow_path_one_chunk(&mut self, size: i32) -> JResult<Option<Vec<i8>>> {
		if size == 0 {
			return Ok(Some(Vec::new()));
		}
		if size < 0 {
			return Err(negative_size());
		}
		// Integer-overflow-conscious check that the message size so far has not exceeded sizeLimit.
		let current_message_size = self.total_bytes_retired.wrapping_add(self.pos).wrapping_add(size);
		if current_message_size.wrapping_sub(self.size_limit) > 0 {
			return Err(size_limit_exceeded());
		}
		// Verify that the message size so far has not exceeded currentLimit.
		if current_message_size > self.current_limit {
			// Read to the end of the stream anyway.
			let skip = self.current_limit.wrapping_sub(self.total_bytes_retired).wrapping_sub(self.pos);
			self.skip_raw_bytes(skip)?;
			return Err(truncated_message());
		}
		let buffered_bytes = self.buffer_size - self.pos;
		// Determine the number of bytes we need to read from the input stream.
		let size_left = size - buffered_bytes;
		if size_left < DEFAULT_BUFFER_SIZE || size_left <= self.input.available()? {
			// Either the bytes we need are known to be available, or the required buffer is
			// within an allowed threshold - go ahead and allocate the buffer now.
			let mut bytes = vec![0i8; size as usize];
			bytes[..buffered_bytes as usize]
				.copy_from_slice(&self.buffer[self.pos as usize..(self.pos + buffered_bytes) as usize]);
			self.total_bytes_retired = self.total_bytes_retired.wrapping_add(self.buffer_size);
			self.pos = 0;
			self.buffer_size = 0;
			// Fill the remaining bytes from the input stream.
			let mut temp_pos = buffered_bytes;
			while temp_pos < size {
				let n = stream_read(&mut *self.input, &mut bytes, temp_pos, size - temp_pos)?;
				if n == -1 {
					return Err(truncated_message());
				}
				self.total_bytes_retired = self.total_bytes_retired.wrapping_add(n);
				temp_pos += n;
			}
			return Ok(Some(bytes));
		}
		Ok(None)
	}

	/// `readRawBytesSlowPathRemainingChunks(sizeLeft)`.
	fn read_raw_bytes_slow_path_remaining_chunks(&mut self, mut size_left: i32) -> JResult<Vec<Vec<i8>>> {
		// The size is very large. For security reasons, we can't allocate the entire byte array
		// yet. The size comes directly from the input, so a maliciously-crafted message could
		// provide a bogus very large size in order to trick the app into allocating a lot of
		// memory. We avoid this by allocating and reading only a small chunk at a time, so that
		// the malicious message must actually *be* extremely large to cause problems. Meanwhile,
		// we limit the allowed size of a message elsewhere.
		let mut chunks = Vec::new();
		while size_left > 0 {
			let mut chunk = vec![0i8; size_left.min(DEFAULT_BUFFER_SIZE) as usize];
			let chunk_len = chunk.len() as i32;
			let mut temp_pos = 0;
			while temp_pos < chunk_len {
				let n = self.input.read_byte_arr_int_int(&mut chunk, temp_pos, chunk_len - temp_pos)?;
				if n == -1 {
					return Err(truncated_message());
				}
				self.total_bytes_retired = self.total_bytes_retired.wrapping_add(n);
				temp_pos += n;
			}
			size_left -= chunk_len;
			chunks.push(chunk);
		}
		Ok(chunks)
	}

	fn skip_raw_bytes(&mut self, size: i32) -> JResult<()> {
		if size <= self.buffer_size - self.pos && size >= 0 {
			// We have all the bytes we need already.
			self.pos += size;
			return Ok(());
		}
		self.skip_raw_bytes_slow_path(size)
	}

	fn skip_raw_bytes_slow_path(&mut self, size: i32) -> JResult<()> {
		if size < 0 {
			return Err(negative_size());
		}
		if self.total_bytes_retired.wrapping_add(self.pos).wrapping_add(size) > self.current_limit {
			// Read to the end of the stream anyway.
			let skip = self.current_limit.wrapping_sub(self.total_bytes_retired).wrapping_sub(self.pos);
			self.skip_raw_bytes(skip)?;
			// Then fail.
			return Err(truncated_message());
		}
		// `refillCallback == null` (always): skipping the bytes is safe.
		self.total_bytes_retired = self.total_bytes_retired.wrapping_add(self.pos);
		let mut total_skipped = self.buffer_size - self.pos;
		self.buffer_size = 0;
		self.pos = 0;
		while total_skipped < size {
			let to_skip = size - total_skipped;
			let skipped = match self.input.skip(to_skip as i64) {
				Ok(s) => s,
				Err(e) => {
					// `finally` of Java's try block.
					self.total_bytes_retired = self.total_bytes_retired.wrapping_add(total_skipped);
					self.recompute_buffer_size_after_limit();
					return Err(e);
				}
			};
			if skipped < 0 || skipped > to_skip as i64 {
				throw(JavaThrowable::new(
					&ILLEGAL_STATE_EXCEPTION,
					format!(
						"class {}#skip returned invalid result: {}\nThe InputStream implementation is buggy.",
						self.input.class_name(),
						skipped
					),
				));
			} else if skipped == 0 {
				// The API contract of skip() permits an inputstream to skip zero bytes for any
				// reason it wants. In particular, ByteArrayInputStream will just return zero over
				// and over when it's at the end of its input. In order to actually confirm that
				// we've hit the end of input, we need to issue a read call via the other path.
				break;
			}
			total_skipped += skipped as i32;
		}
		self.total_bytes_retired = self.total_bytes_retired.wrapping_add(total_skipped);
		self.recompute_buffer_size_after_limit();
		if total_skipped < size {
			// Skipping the rest of the bytes through refills.
			let mut temp_pos = self.buffer_size - self.pos;
			self.pos = self.buffer_size;
			// Keep refilling the buffer until we get to the point we wanted to skip to. This has
			// the side effect of ensuring the limits are updated correctly.
			self.refill_buffer(1)?;
			while size - temp_pos > self.buffer_size {
				temp_pos += self.buffer_size;
				self.pos = self.buffer_size;
				self.refill_buffer(1)?;
			}
			self.pos = size - temp_pos;
		}
		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use jadx_java::java::exceptions::{java_try, RUNTIME_EXCEPTION};
	use jadx_java::java::io::ByteArrayInputStream;
	use std::collections::BTreeSet;

	/// Cases (`<bytes>|<ops>`, `XX*N` = byte repeated N times) and the output of `testdata/Cis.java`
	/// run on protobuf-java-3.25.3.jar: four lines per case, from `newInstance(byte[])`,
	/// `newInstance(ByteArrayInputStream)`, `newInstance(ByteArrayInputStream, 4)` and
	/// `newInstance(Trickle)`.
	const CASES: &str = include_str!("testdata/coded_input_stream_cases.txt");
	const EXPECTED: &str = include_str!("testdata/coded_input_stream_expected.txt");

	/// `Cis.Trickle`: at most 3 bytes per `read(byte[], int, int)`, `available()` 0, at most 2 bytes
	/// per `skip`.
	struct Trickle(ByteArrayInputStream);

	impl InputStream for Trickle {
		fn read(&mut self) -> JResult<i32> {
			self.0.read()
		}
		fn read_byte_arr_int_int(&mut self, b: &mut [i8], off: i32, len: i32) -> JResult<i32> {
			self.0.read_byte_arr_int_int(b, off, len.min(3))
		}
		fn available(&mut self) -> JResult<i32> {
			Ok(0)
		}
		fn skip(&mut self, n: i64) -> JResult<i64> {
			self.0.skip(n.min(2))
		}
		fn class_name(&self) -> &'static str {
			"Cis$Trickle"
		}
	}

	fn hex(h: &str) -> Vec<u8> {
		let mut out = Vec::new();
		for t in h.split_whitespace() {
			let (b, n) = match t.split_once('*') {
				Some((b, n)) => (b, n.parse::<usize>().unwrap()),
				None => (t, 1),
			};
			let b = u8::from_str_radix(b, 16).unwrap();
			out.extend(std::iter::repeat_n(b, n));
		}
		out
	}

	fn hex_of(b: &[u8]) -> String {
		b.iter().map(|x| format!("{:02x}", x)).collect()
	}

	fn esc(s: &JStr) -> String {
		s.as_utf16()
			.iter()
			.map(|&c| if !(0x20..=0x7e).contains(&c) { format!("\\u{:04x}", c) } else { (c as u8 as char).to_string() })
			.collect()
	}

	fn java_hash(b: &[u8]) -> i32 {
		b.iter().fold(0i32, |h, &x| h.wrapping_mul(31).wrapping_add(x as i8 as i32))
	}

	/// `UnknownFieldSet.Builder.mergeFrom(CodedInputStream)`, collecting the field numbers.
	fn merge_unknown(input: &mut CodedInputStream<'_>, keys: &mut BTreeSet<i32>) -> JResult<()> {
		loop {
			let tag = input.read_tag()?;
			if tag == 0 {
				return Ok(());
			}
			let number = get_tag_field_number(tag);
			match get_tag_wire_type(tag) {
				WIRETYPE_VARINT => {
					input.read_int64()?;
				}
				WIRETYPE_FIXED64 => {
					input.read_fixed64()?;
				}
				WIRETYPE_LENGTH_DELIMITED => {
					input.read_bytes()?;
				}
				WIRETYPE_START_GROUP => {
					let mut sub = BTreeSet::new();
					input.read_group_with(number, |i| merge_unknown(i, &mut sub))?;
				}
				WIRETYPE_END_GROUP => return Ok(()),
				WIRETYPE_FIXED32 => {
					input.read_fixed32()?;
				}
				_ => return Err(invalid_wire_type()),
			}
			keys.insert(number);
		}
	}

	fn keys_str(keys: &BTreeSet<i32>) -> String {
		format!("[{}]", keys.iter().map(|k| k.to_string()).collect::<Vec<_>>().join(", "))
	}

	/// `Cis.unk`.
	fn unk(input: &mut CodedInputStream<'_>) -> JResult<String> {
		let mut sb = String::from("{");
		loop {
			let tag = input.read_tag()?;
			if tag == 0 {
				break;
			}
			let num = get_tag_field_number(tag);
			match tag & 7 {
				0 => sb += &format!("{}v{},", num, input.read_int64()?),
				1 => sb += &format!("{}x{},", num, input.read_fixed64()?),
				2 => sb += &format!("{}b{},", num, hex_of(&input.read_bytes()?)),
				3 => {
					let mut sub = BTreeSet::new();
					input.read_group_with(num, |i| merge_unknown(i, &mut sub))?;
					sb += &format!("{}g{},", num, keys_str(&sub));
				}
				4 => {
					sb += "END}";
					return Ok(sb);
				}
				5 => sb += &format!("{}f{},", num, input.read_fixed32()?),
				_ => throw(JavaThrowable::new(&RUNTIME_EXCEPTION, "wt")),
			}
		}
		sb += "}";
		Ok(sb)
	}

	fn op(input: &mut CodedInputStream<'_>, op: &str) -> JResult<String> {
		Ok(match op {
			"tag" => input.read_tag()?.to_string(),
			"i32" => input.read_int32()?.to_string(),
			"i64" => input.read_int64()?.to_string(),
			"u64" => input.read_uint64()?.to_string(),
			"s32" => input.read_sint32()?.to_string(),
			"s64" => input.read_sint64()?.to_string(),
			"f32" => input.read_fixed32()?.to_string(),
			"f64" => input.read_fixed64()?.to_string(),
			"flt" => (input.read_float()?.to_bits() as i32).to_string(),
			"dbl" => (input.read_double()?.to_bits() as i64).to_string(),
			"bool" => input.read_bool()?.to_string(),
			"str" => esc(&input.read_string()?),
			"stru" => esc(&input.read_string_require_utf8()?),
			"bytes" => hex_of(&input.read_bytes()?),
			"barr" => hex_of(&input.read_byte_array()?),
			"skip" => {
				let tag = input.get_last_tag();
				input.skip_field(tag)?.to_string()
			}
			"skipmsg" => {
				input.skip_message()?;
				"ok".into()
			}
			"end0" => {
				input.check_last_tag_was(0)?;
				"ok".into()
			}
			"unk" => unk(input)?,
			"msg" => {
				// `readMessage(UnknownFieldSet parser, registry)`
				let keys = input.read_message_with(|i| {
					let mut keys = BTreeSet::new();
					merge_unknown(i, &mut keys)?;
					Ok(keys)
				})?;
				keys_str(&keys)
			}
			"slen" | "sulen" => {
				let s = if op == "slen" { input.read_string()? } else { input.read_string_require_utf8()? };
				format!("{}:{}", s.len_utf16(), s.java_hash())
			}
			"blen" | "bslen" => {
				let b = if op == "blen" { input.read_byte_array()? } else { input.read_bytes()? };
				format!("{}:{}", b.len(), java_hash(&b))
			}
			"atend" => input.is_at_end()?.to_string(),
			"raw3" => hex_of(&input.read_raw_bytes(3)?),
			"skip3" => {
				input.skip_raw_bytes(3)?;
				"ok".into()
			}
			"push2" => input.push_limit(2)?.to_string(),
			"lim" => format!("{}/{}", input.get_total_bytes_read(), input.get_bytes_until_limit()),
			"rec2" => {
				input.set_recursion_limit(2);
				"ok".into()
			}
			_ => panic!("unknown op {op}"),
		})
	}

	fn run(input: &mut CodedInputStream<'_>, ops: &str) -> String {
		let mut out = String::new();
		for o in ops.split(' ') {
			match java_try(|| op(input, o)) {
				Ok(r) => {
					out += &r;
					out += ";";
				}
				Err(e) => {
					let msg = e.message.as_ref().map(|m| m.to_string_lossy()).unwrap_or_else(|| "null".into());
					out += &format!("!{}: {}", e.class.name, msg.replace('\n', "\\n"));
					break;
				}
			}
		}
		out
	}

	fn stream_of(data: &[u8]) -> ByteArrayInputStream {
		ByteArrayInputStream::new(data.iter().map(|&b| b as i8).collect())
	}

	#[test]
	fn matches_protobuf_java_3_25_3() {
		let cases: Vec<&str> = CASES.lines().filter(|l| !l.is_empty()).collect();
		let expected: Vec<&str> = EXPECTED.lines().collect();
		assert_eq!(expected.len(), cases.len() * 4);
		let mut failures = Vec::new();
		for (i, case) in cases.iter().enumerate() {
			let (data, ops) = case.split_once('|').unwrap();
			let data = hex(data);
			let ops = ops.trim();
			let ra = run(&mut CodedInputStream::new_instance_byte_arr(&data), ops);
			let mut s1 = stream_of(&data);
			let rs = run(&mut CodedInputStream::new_instance_input_stream(&mut s1), ops);
			let mut s2 = stream_of(&data);
			let rs4 = run(&mut CodedInputStream::new_instance_input_stream_int(&mut s2, 4), ops);
			let mut s3 = Trickle(stream_of(&data));
			let rt = run(&mut CodedInputStream::new_instance_input_stream(&mut s3), ops);
			let got = [format!("A {ra}"), format!("S {rs}"), format!("4 {rs4}"), format!("T {rt}")];
			for (j, got) in got.iter().enumerate() {
				let want = expected[i * 4 + j];
				if got != want {
					let case_short: String = case.chars().take(120).collect();
					failures.push(format!("case {i} `{case_short}`\n  want {want}\n  got  {got}"));
				}
			}
		}
		assert!(failures.is_empty(), "{} mismatches:\n{}", failures.len(), failures.join("\n"));
	}

	#[test]
	fn exception_classes() {
		assert_eq!(invalid_wire_type().class.simple_name(), "InvalidWireTypeException");
		assert!(invalid_wire_type().is_instance_of(&INVALID_PROTOCOL_BUFFER_EXCEPTION));
		assert!(INVALID_PROTOCOL_BUFFER_EXCEPTION.is_checked());
		assert!(truncated_message().is_instance_of(&IO_EXCEPTION));
		let io = JavaThrowable::new(&IO_EXCEPTION, "boom");
		let wrapped = new_invalid_protocol_buffer_exception_io_exception(io);
		assert_eq!(wrapped.to_string(), "com.google.protobuf.InvalidProtocolBufferException: boom");
		assert_eq!(unwrap_io_exception(wrapped).to_string(), "java.io.IOException: boom");
		assert_eq!(
			unwrap_io_exception(truncated_message()).class.name,
			"com.google.protobuf.InvalidProtocolBufferException"
		);
	}

	#[test]
	fn construction_errors() {
		let e = java_try(|| {
			CodedInputStream::new_instance_byte_arr_int_int(&[1, 2], 0, -1);
			Ok(())
		})
		.unwrap_err();
		assert_eq!(
			e.to_string(),
			"java.lang.IllegalArgumentException: com.google.protobuf.InvalidProtocolBufferException: \
			 CodedInputStream encountered an embedded string or message which claimed to have negative size."
		);
		let e = java_try(|| {
			CodedInputStream::new_instance_byte_arr(&[]).set_recursion_limit(-1);
			Ok(())
		})
		.unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IllegalArgumentException: Recursion limit cannot be negative: -1");
		let e = java_try(|| {
			let mut s = stream_of(&[]);
			CodedInputStream::new_instance_input_stream_int(&mut s, 0);
			Ok(())
		})
		.unwrap_err();
		assert_eq!(e.to_string(), "java.lang.IllegalArgumentException: bufferSize must be > 0");
		// newInstance(byte[], off, len) reads only the window
		let data = [0xff, 0x08, 0x05, 0x10];
		let mut cis = CodedInputStream::new_instance_byte_arr_int_int(&data, 1, 2);
		assert_eq!(cis.read_tag().unwrap(), 8);
		assert_eq!(cis.read_int32().unwrap(), 5);
		assert_eq!(cis.read_tag().unwrap(), 0);
		assert_eq!(cis.get_total_bytes_read(), 2);
	}

	#[test]
	fn size_limit() {
		// StreamDecoder checks the size limit, ArrayDecoder does not.
		let data = [0x0a, 0x03, 0x61, 0x62, 0x63];
		let mut s = stream_of(&data);
		let mut cis = CodedInputStream::new_instance_input_stream(&mut s);
		assert_eq!(cis.set_size_limit(4), i32::MAX);
		assert_eq!(cis.read_tag().unwrap(), 10);
		let e = cis.read_string().unwrap_err();
		assert_eq!(
			e.message.unwrap().to_string_lossy(),
			"Protocol message was too large.  May be malicious.  Use CodedInputStream.setSizeLimit() to increase the size limit."
		);
		let mut cis = CodedInputStream::new_instance_byte_arr(&data);
		cis.set_size_limit(4);
		cis.read_tag().unwrap();
		assert_eq!(cis.read_string().unwrap().to_string_lossy(), "abc");
	}

	#[test]
	fn delimited_varint() {
		let mut s = ByteArrayInputStream::new(vec![0x96u8 as i8, 0x01, 0x7f]);
		assert_eq!(CodedInputStream::read_raw_varint32_input_stream(&mut s).unwrap(), 150);
		assert_eq!(CodedInputStream::read_raw_varint32_input_stream(&mut s).unwrap(), 127);
		let e = CodedInputStream::read_raw_varint32_input_stream(&mut s).unwrap_err();
		assert!(e.to_string().contains("input ended unexpectedly"));
		let mut s = ByteArrayInputStream::new(vec![-1i8; 10]);
		let e = CodedInputStream::read_raw_varint32_input_stream(&mut s).unwrap_err();
		assert_eq!(e.message.unwrap().to_string_lossy(), "CodedInputStream encountered a malformed varint.");
	}

	#[test]
	fn utf8_helpers() {
		assert!(is_valid_utf8("é😀".as_bytes()));
		assert!(!is_valid_utf8(&[0xed, 0xa0, 0x80]));
		assert!(!is_valid_utf8(&[0xc0, 0x80]));
		assert_eq!(new_string_utf8(&[0x61, 0xff, 0x62]).to_string_lossy(), "a\u{fffd}b");
		assert_eq!(
			decode_utf8(&[0xf4, 0x90, 0x80, 0x80]).unwrap_err().message.unwrap().to_string_lossy(),
			"Protocol message had invalid UTF-8."
		);
	}
}
