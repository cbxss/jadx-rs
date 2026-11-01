// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/utils/DescriptorParser.java

use jadx_java::java::exceptions;
use jadx_java::java::{JStr, JStrBuilder};

use crate::plugins::input::java::data::java_method_proto::JavaMethodProto;
use crate::plugins::input::java::utils::java_class_parse_exception;

/// Java `public static void fillMethodProto(String mthDesc, JavaMethodProto mthProto)`.
// JAVA: the caller `JavaMethodRef` passes `this` (JavaMethodRef extends JavaMethodProto); the
// Rust `JavaMethodRef` passes its embedded `JavaMethodProto`.
pub fn fill_method_proto(mth_desc: &JStr, mth_proto: &mut JavaMethodProto) {
	DescriptorParser::new(mth_desc).parse_method_descriptor(mth_proto);
}

/// Java `public static JavaMethodProto parseToMethodProto(String mthDesc)`.
pub fn parse_to_method_proto(mth_desc: &JStr) -> JavaMethodProto {
	let mut mth_proto = JavaMethodProto::new();
	DescriptorParser::new(mth_desc).parse_method_descriptor(&mut mth_proto);
	mth_proto
}

/// Java `public class DescriptorParser` (TYPES.tsv scope `value`). Fields per OWNERSHIP.tsv:
/// `desc` is a final borrowed string, `pos` an `int`.
pub struct DescriptorParser<'a> {
	desc: &'a JStr,
	pos: i32,
}

impl<'a> DescriptorParser<'a> {
	/// Java `private DescriptorParser(String desc)`.
	fn new(desc: &'a JStr) -> Self {
		DescriptorParser { desc, pos: 0 }
	}

	/// Java `private void parseMethodDescriptor(JavaMethodProto mthProto)`.
	fn parse_method_descriptor(&mut self, mth_proto: &mut JavaMethodProto) {
		self.validate(b'(' as u16);
		if self.check(b')' as u16) {
			// JAVA: Collections.emptyList() (immutable; JavaMethodProto stores a Vec)
			mth_proto.set_arg_types(Some(Vec::new()));
		} else {
			mth_proto.set_arg_types(Some(self.read_args_list()));
		}
		self.validate(b')' as u16);
		mth_proto.set_return_type(self.read_type());
	}

	/// Java `private List<String> readArgsList()`.
	fn read_args_list(&mut self) -> Vec<JStr> {
		let mut list: Vec<JStr> = Vec::with_capacity(5);
		loop {
			match self.read_type() {
				Some(t) => list.push(t),
				// JAVA: list.add(null): readType returns null only when pos >= desc.length(), so
				// the following check(')') throws StringIndexOutOfBoundsException.
				None => {}
			}
			if self.check(b')' as u16) {
				break;
			}
		}
		list
	}

	/// Java `private String readType()`: null at end of descriptor.
	fn read_type(&mut self) -> Option<JStr> {
		let cur = self.pos;
		if cur >= self.desc.len_utf16() as i32 {
			return None;
		}
		let ch = self.desc.char_at(cur);
		match ch {
			c if c == b'L' as u16 => {
				// JAVA: desc.indexOf(';', cur)
				let end = self.desc.index_of_from(&JStr::from(";"), cur);
				if end == -1 {
					let mut sb = JStrBuilder::new();
					sb.append_str("Unexpected object type descriptor: ");
					sb.append(self.desc);
					exceptions::throw(java_class_parse_exception::new_string(sb.build()));
				}
				let last_char = end.wrapping_add(1);
				let type_ = self.desc.substring(cur, last_char);
				self.pos = last_char;
				Some(type_)
			}

			c if c == b'[' as u16 => {
				self.pos = self.pos.wrapping_add(1);
				// JAVA: "[" + readType() (string concatenation renders null as "null")
				let inner = self.read_type();
				let mut sb = JStrBuilder::new();
				sb.append_str("[");
				sb.append_nullable(inner.as_ref());
				Some(sb.build())
			}

			_ => {
				let primitive_type = self.parse_primitive_type(ch);
				self.pos = cur.wrapping_add(1);
				Some(primitive_type)
			}
		}
	}

	/// Java `public String parsePrimitiveType(char f)`.
	pub fn parse_primitive_type(&self, f: u16) -> JStr {
		let s = match u8::try_from(f) {
			Ok(b'Z') => "Z",
			Ok(b'B') => "B",
			Ok(b'C') => "C",
			Ok(b'S') => "S",
			Ok(b'I') => "I",
			Ok(b'J') => "J",
			Ok(b'F') => "F",
			Ok(b'D') => "D",
			Ok(b'V') => "V",

			_ => {
				let mut sb = JStrBuilder::new();
				sb.append_str("Unexpected char '");
				sb.append_char(f);
				sb.append_str("' in descriptor ");
				sb.append(self.desc);
				exceptions::throw(java_class_parse_exception::new_string(sb.build()));
			}
		};
		JStr::from(s)
	}

	/// Java `private boolean check(char exp)`: `desc.charAt(pos)` throws
	/// StringIndexOutOfBoundsException past the end, like Java.
	fn check(&self, exp: u16) -> bool {
		self.desc.char_at(self.pos) == exp
	}

	/// Java `private void validate(char exp)`.
	fn validate(&mut self, exp: u16) {
		if !self.check(exp) {
			let mut sb = JStrBuilder::new();
			sb.append_str("Unexpected char in descriptor: ");
			sb.append(self.desc);
			sb.append_str(" at pos ");
			sb.append_str(&self.pos.to_string());
			sb.append_str(", expected: ");
			sb.append_char(exp);
			exceptions::throw(java_class_parse_exception::new_string(sb.build()));
		}
		self.pos = self.pos.wrapping_add(1);
	}
}
