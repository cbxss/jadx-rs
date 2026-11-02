// Ported from protobuf-java 3.25.3 google/protobuf/wrappers.proto (com/google/protobuf/Int32Value.java)
//
// Only `Int32Value` is needed: bundletool's `targeting.proto` (`Int32Value min`, `repeated
// Int32Value value / alternatives`) and `app_dependencies.proto` (`optional Int32Value repo_index`)
// import `google/protobuf/wrappers.proto` for it. The other wrapper messages of the file are not
// referenced by any transcribed `.proto` (PORTING.md resolved question 19n).
//
// ```proto
// syntax = "proto3";
// package google.protobuf;
// message Int32Value {
//   // The int32 value.
//   int32 value = 1;
// }
// ```

use jadx_java::java::io::InputStream;
use jadx_java::java::{JResult, JStr};

use super::message::{FieldDef, FieldType, Msg, MsgDef, Syntax};
use super::text_format;

/// Descriptor of `google.protobuf.Int32Value` (`Int32Value.getDescriptor()`), referenced by the
/// bundletool tables as `FieldType::Message(&INT32_VALUE)`.
pub static INT32_VALUE: MsgDef = MsgDef {
	name: "google.protobuf.Int32Value",
	syntax: Syntax::Proto3,
	fields: &[FieldDef { name: "value", number: 1, ty: FieldType::Int32, repeated: false, oneof: None }],
	oneofs: &[],
};

/// `com.google.protobuf.Int32Value`: wrapper message for `int32`.
#[derive(Clone, Debug, PartialEq)]
pub struct Int32Value {
	msg: Msg,
}

impl Int32Value {
	/// `Int32Value.VALUE_FIELD_NUMBER`.
	pub const VALUE_FIELD_NUMBER: i32 = 1;

	/// Wraps a parsed message of type `INT32_VALUE` (a `getX()` of a containing message).
	pub fn from_msg(msg: Msg) -> Int32Value {
		assert!(
			std::ptr::eq(msg.def(), &INT32_VALUE),
			"protobuf: {} is not google.protobuf.Int32Value",
			msg.def().name
		);
		Int32Value { msg }
	}

	/// The underlying schema-driven message.
	pub fn msg(&self) -> &Msg {
		&self.msg
	}

	/// `Int32Value.getDefaultInstance()`.
	pub fn get_default_instance() -> Int32Value {
		Int32Value { msg: Msg::default_instance(&INT32_VALUE) }
	}

	/// `Int32Value.parseFrom(byte[])`.
	pub fn parse_from_bytes(data: &[u8]) -> JResult<Int32Value> {
		Ok(Int32Value { msg: Msg::parse_from_bytes(&INT32_VALUE, data)? })
	}

	/// `Int32Value.parseFrom(InputStream)`.
	pub fn parse_from_input_stream(input: &mut dyn InputStream) -> JResult<Int32Value> {
		Ok(Int32Value { msg: Msg::parse_from_input_stream(&INT32_VALUE, input)? })
	}

	/// `toString()` = `TextFormat.printer().printToString(this)`.
	pub fn to_jstring(&self) -> JStr {
		text_format::print_to_string(&self.msg)
	}

	/// `getSerializedSize()`.
	pub fn get_serialized_size(&self) -> i32 {
		self.msg.get_serialized_size()
	}

	/// `getValue()`: the int32 value (`0` when absent).
	pub fn get_value(&self) -> i32 {
		self.msg.get_int(Self::VALUE_FIELD_NUMBER)
	}
}

impl From<Msg> for Int32Value {
	fn from(msg: Msg) -> Int32Value {
		Int32Value::from_msg(msg)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	use jadx_java::java::io::ByteArrayInputStream;

	fn h(s: &str) -> Vec<u8> {
		let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
		(0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
	}

	const TRUNCATED: &str = "com.google.protobuf.InvalidProtocolBufferException: While parsing a protocol message, \
		the input ended unexpectedly in the middle of a field.  This could mean either that the input has been \
		truncated or that an embedded message misreported its own length.";

	type Expected = Result<(i32, i32, &'static str), &'static str>;

	/// (hex input, expected `getValue()` / `getSerializedSize()` / `toString()`, or the exception
	/// text) as printed by protobuf-java 3.25.3 for `Int32Value.parseFrom(byte[])`;
	/// `parseFrom(InputStream)` printed the same for every case.
	const CASES: &[(&str, Expected)] = &[
		("", Ok((0, 0, ""))),
		("0805", Ok((5, 2, "value: 5\n"))),
		("0800", Ok((0, 0, ""))),
		("08ffffffffffffffffff01", Ok((-1, 11, "value: -1\n"))),
		("0805 0807", Ok((7, 2, "value: 7\n"))),
		("0d01000000", Ok((0, 5, "1: 0x00000001\n"))),
		("0d01000000 0803", Ok((3, 7, "value: 3\n1: 0x00000001\n"))),
		("1005", Ok((0, 2, "2: 5\n"))),
		("1a03616263", Ok((0, 5, "3: \"abc\"\n"))),
		("0880808080 10", Ok((0, 0, ""))),
		("0b0c", Ok((0, 2, "1 {\n}\n"))),
		("2205 0801 0a0101", Ok((0, 7, "4: {\n  1: 1\n  1: \"\\001\"\n}\n"))),
		("08ffffffff0f", Ok((-1, 11, "value: -1\n"))),
		("0880808080f8ffffffff01", Ok((i32::MIN, 11, "value: -2147483648\n"))),
		("08", Err(TRUNCATED)),
		("0a", Err(TRUNCATED)),
		(
			"08ffffffffffffffffffff01",
			Err("com.google.protobuf.InvalidProtocolBufferException: CodedInputStream encountered a malformed varint."),
		),
		("00", Err("com.google.protobuf.InvalidProtocolBufferException: Protocol message contained an invalid tag (zero).")),
		(
			"0c",
			Err("com.google.protobuf.InvalidProtocolBufferException: Protocol message end-group tag did not match expected tag."),
		),
	];

	fn check(case: &str, got: JResult<Int32Value>, expected: &Expected, text: bool) {
		match (got, expected) {
			(Ok(v), Ok((value, size, s))) => {
				assert_eq!(v.get_value(), *value, "[{}] value", case);
				assert_eq!(v.get_serialized_size(), *size, "[{}] size", case);
				if text {
					assert_eq!(v.to_jstring().to_string(), *s, "[{}] toString", case);
				}
			}
			(Err(e), Err(msg)) => assert_eq!(e.to_string(), *msg, "[{}] error", case),
			(Ok(v), Err(msg)) => panic!("[{}] expected error {}, got {:?}", case, msg, v),
			(Err(e), Ok(_)) => panic!("[{}] unexpected error {}", case, e),
		}
	}

	#[test]
	fn parse_from_bytes_matches_protobuf_java() {
		for (case, expected) in CASES {
			check(case, Int32Value::parse_from_bytes(&h(case)), expected, false);
		}
	}

	#[test]
	fn parse_from_input_stream_matches_protobuf_java() {
		for (case, expected) in CASES {
			let mut input = ByteArrayInputStream::new(h(case).into_iter().map(|b| b as i8).collect());
			check(case, Int32Value::parse_from_input_stream(&mut input), expected, false);
		}
	}

	#[test]
	fn to_string_matches_protobuf_java() {
		for (case, expected) in CASES {
			check(case, Int32Value::parse_from_bytes(&h(case)), expected, true);
		}
	}

	#[test]
	fn default_instance() {
		let d = Int32Value::get_default_instance();
		assert_eq!((d.get_value(), d.get_serialized_size()), (0, 0));
		assert_eq!(d, Int32Value::parse_from_bytes(&[]).unwrap());
		assert_eq!(d.to_jstring().to_string(), "");
		assert_eq!(Int32Value::VALUE_FIELD_NUMBER, 1);
	}

	#[test]
	fn from_msg_wraps_parsed_message() {
		let m = Msg::parse_from_bytes(&INT32_VALUE, &h("082a")).unwrap();
		let v = Int32Value::from(m.clone());
		assert_eq!(v.get_value(), 42);
		assert_eq!(v.msg(), &m);
	}
}
