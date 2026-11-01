// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/smali/SmaliCodeWriter.java

//! `public class SmaliCodeWriter`: accumulates smali text with indentation. Every mutator returns
//! `this` in Java, so they return `&mut Self` here for the same chaining.

use jadx_java::java::{JStr, JStrBuilder, JavaBoxed};

/// `System.getProperty("line.separator")`. The port targets Linux, where it is `"\n"`.
pub const NL: &str = "\n";
pub const INDENT_STR: &str = "    ";

pub struct SmaliCodeWriter {
	code: JStrBuilder,
	indent: i32,
	indent_str: JStr,
}

impl SmaliCodeWriter {
	/// Implicit default constructor: `private final StringBuilder code = new StringBuilder()`,
	/// `indent` = 0, `indentStr` = "".
	pub fn new() -> Self {
		SmaliCodeWriter { code: JStrBuilder::new(), indent: 0, indent_str: JStr::new() }
	}

	/// `public SmaliCodeWriter startLine(String line)`.
	pub fn start_line_string(&mut self, line: &JStr) -> &mut Self {
		self.start_line();
		self.code.append(line);
		self
	}

	/// `public SmaliCodeWriter startLine()`.
	pub fn start_line(&mut self) -> &mut Self {
		if self.code.len_utf16() != 0 {
			self.code.append_str(NL);
			self.code.append(&self.indent_str);
		}
		self
	}

	/// `public SmaliCodeWriter add(Object obj)`: `code.append(obj)` is `String.valueOf(obj)`.
	pub fn add_object(&mut self, obj: &JavaBoxed) -> &mut Self {
		self.code.append(&obj.to_jstring());
		self
	}

	/// `public SmaliCodeWriter add(int i)`.
	pub fn add_int(&mut self, i: i32) -> &mut Self {
		self.code.append_str(&i.to_string());
		self
	}

	/// `public SmaliCodeWriter add(char c)`: Java `char` is a UTF-16 code unit.
	pub fn add_char(&mut self, c: u16) -> &mut Self {
		self.code.append_char(c);
		self
	}

	/// `public SmaliCodeWriter add(String str)`.
	pub fn add_string(&mut self, str: &JStr) -> &mut Self {
		self.code.append(str);
		self
	}

	/// `public SmaliCodeWriter addArgs(List<String> argTypes)`.
	pub fn add_args(&mut self, arg_types: &[JStr]) -> &mut Self {
		for ty in arg_types {
			self.code.append(ty);
		}
		self
	}

	/// `public void incIndent()`.
	pub fn inc_indent(&mut self) {
		self.indent = self.indent.wrapping_add(1);
		self.build_indent();
	}

	/// `public void decIndent()`.
	pub fn dec_indent(&mut self) {
		self.indent = self.indent.wrapping_sub(1);
		self.build_indent();
	}

	/// `private void buildIndent()`.
	fn build_indent(&mut self) {
		// JAVA: new StringBuilder(indent * INDENT_STR.length()) throws NegativeArraySizeException
		// for a negative capacity (a decIndent below zero). No such exception class exists in
		// crate::java::exceptions yet.
		let indent_str_len = JStr::from(INDENT_STR).len_utf16() as i32;
		if self.indent.wrapping_mul(indent_str_len) < 0 {
			todo!(
				"SmaliCodeWriter.java:66: needs crate::java::exceptions NEGATIVE_ARRAY_SIZE_EXCEPTION (java.lang.NegativeArraySizeException)"
			);
		}
		let mut s = JStrBuilder::new();
		for _ in 0..self.indent {
			s.append_str(INDENT_STR);
		}
		self.indent_str = s.build();
	}

	/// `public String getCode()`.
	pub fn get_code(&self) -> JStr {
		self.code.build()
	}
}
