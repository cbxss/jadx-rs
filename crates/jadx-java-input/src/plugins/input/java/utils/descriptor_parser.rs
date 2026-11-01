// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/utils/DescriptorParser.java

use jadx_java::java::{JStr, JStrBuilder};

use crate::plugins::input::java::data::java_method_proto::JavaMethodProto;
use crate::plugins::input::java::utils::java_class_parse_exception;

/// Java `public static void fillMethodProto(String mthDesc, JavaMethodProto mthProto)`.
pub fn fill_method_proto(mth_desc: &JStr, mth_proto: &mut JavaMethodProto) {
	DescriptorParser::new(mth_desc.clone()).parse_method_descriptor(mth_proto);
}

/// Java `public static JavaMethodProto parseToMethodProto(String mthDesc)`.
pub fn parse_to_method_proto(mth_desc: &JStr) -> JavaMethodProto {
	let mut mth_proto = JavaMethodProto::new();
	DescriptorParser::new(mth_desc.clone()).parse_method_descriptor(&mut mth_proto);
	mth_proto
}

/// Java `public class DescriptorParser`.
pub struct DescriptorParser {
	desc: JStr,
	pos: i32,
}

impl DescriptorParser {
	/// Java `private DescriptorParser(String desc)`.
	fn new(desc: JStr) -> DescriptorParser {
		DescriptorParser { desc, pos: 0 }
	}

	/// Java `private void parseMethodDescriptor(JavaMethodProto mthProto)`.
	fn parse_method_descriptor(&mut self, mth_proto: &mut JavaMethodProto) {
		self.validate('(' as u16);
		if self.check(')' as u16) {
			mth_proto.set_arg_types(Some(Vec::new()));
		} else {
			let args = self.read_args_list();
			mth_proto.set_arg_types(Some(args));
		}
		self.validate(')' as u16);
		let ret = self.read_type();
		mth_proto.set_return_type(ret);
	}

	/// Java `private List<String> readArgsList()`.
	fn read_args_list(&mut self) -> Vec<JStr> {
		let mut list: Vec<JStr> = Vec::with_capacity(5);
		loop {
			// JAVA: list.add(readType()) -- a null element (descriptor ended) is kept in Java and
			// fails at the next `check`; here the NPE is raised at the add.
			let t = self.read_type().expect("NPE: DescriptorParser.readType() returned null");
			list.push(t);
			if self.check(')' as u16) {
				break;
			}
		}
		list
	}

	/// Java `private String readType()`.
	fn read_type(&mut self) -> Option<JStr> {
		let cur = self.pos;
		if cur >= self.desc.len_utf16() as i32 {
			return None;
		}
		let ch = self.desc.char_at(cur);
		match ch {
			c if c == 'L' as u16 => {
				let end = self.desc.index_of_from(&JStr::from(";"), cur);
				if end == -1 {
					let mut msg = JStrBuilder::new();
					msg.append_str("Unexpected object type descriptor: ").append(&self.desc);
					java_class_parse_exception::throw_new(msg.build());
				}
				let last_char = end + 1;
				let type_ = self.desc.substring(cur, last_char);
				self.pos = last_char;
				Some(type_)
			}
			c if c == '[' as u16 => {
				self.pos += 1;
				// JAVA: "[" + readType() -- string concatenation renders null as "null"
				let inner = self.read_type();
				let mut sb = JStrBuilder::new();
				sb.append_str("[").append_nullable(inner.as_ref());
				Some(sb.build())
			}
			_ => {
				let primitive_type = self.parse_primitive_type(ch);
				self.pos = cur + 1;
				Some(primitive_type)
			}
		}
	}

	/// Java `public String parsePrimitiveType(char f)`.
	pub fn parse_primitive_type(&self, f: u16) -> JStr {
		let s = match char::from_u32(f as u32).unwrap_or('\u{0}') {
			'Z' => "Z",
			'B' => "B",
			'C' => "C",
			'S' => "S",
			'I' => "I",
			'J' => "J",
			'F' => "F",
			'D' => "D",
			'V' => "V",
			_ => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Unexpected char '")
					.append_char(f)
					.append_str("' in descriptor ")
					.append(&self.desc);
				java_class_parse_exception::throw_new(msg.build());
			}
		};
		JStr::from(s)
	}

	/// Java `private boolean check(char exp)`.
	fn check(&self, exp: u16) -> bool {
		self.desc.char_at(self.pos) == exp
	}

	/// Java `private void validate(char exp)`.
	fn validate(&mut self, exp: u16) {
		if !self.check(exp) {
			let mut msg = JStrBuilder::new();
			msg.append_str("Unexpected char in descriptor: ")
				.append(&self.desc)
				.append_str(" at pos ")
				.append_str(&self.pos.to_string())
				.append_str(", expected: ")
				.append_char(exp);
			java_class_parse_exception::throw_new(msg.build());
		}
		self.pos += 1;
	}
}
