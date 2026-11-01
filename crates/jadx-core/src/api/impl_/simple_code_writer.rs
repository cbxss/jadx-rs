// Ported from jadx-core/src/main/java/jadx/api/impl/SimpleCodeWriter.java

//! Java `public class SimpleCodeWriter implements ICodeWriter`.
//!
//! PORTING.md resolved question 5 (subclass mechanics): `SimpleCodeWriter` is one value struct
//! with `kind: SimpleCodeWriterKind`; `AnnotatedCodeWriter` (its only subclass) is the
//! `SimpleCodeWriterKind::AnnotatedCodeWriter(..)` variant. Every method `AnnotatedCodeWriter`
//! overrides matches on the kind here and delegates to the associated function in
//! `annotated_code_writer.rs`; the override bodies exist only there.

use crate::api::i_code_info::ICodeInfo;
use crate::api::i_code_writer::ICodeWriter;
use crate::api::impl_::annotated_code_writer::AnnotatedCodeWriter;
use crate::api::impl_::simple_code_info::SimpleCodeInfo;
use crate::api::jadx_args::{self, JadxArgs};
use crate::api::metadata::i_code_annotation::ICodeAnnotation;
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::utils::utils;
use crate::ir::Shared;
use crate::java::util::HashMap;
use crate::java::{JStr, JStrBuilder};

/// Subclass kinds of `SimpleCodeWriter` (PORTING.md resolved question 2/5).
pub enum SimpleCodeWriterKind {
	/// Plain `SimpleCodeWriter` (the base class is instantiable).
	SimpleCodeWriter,
	/// `AnnotatedCodeWriter extends SimpleCodeWriter`: the subclass's own fields.
	AnnotatedCodeWriter(AnnotatedCodeWriter),
}

/// CodeWriter implementation without meta information support
pub struct SimpleCodeWriter {
	pub(crate) kind: SimpleCodeWriterKind,
	/// Java `protected StringBuilder buf = new StringBuilder()`; OWNERSHIP.tsv: assigned null in
	/// `finish()`.
	pub(crate) buf: Option<JStrBuilder>,
	/// Java `protected String indentStr = ""`.
	pub(crate) indent_str: JStr,
	/// Java `protected int indent = 0`.
	pub(crate) indent: i32,

	/// Java `protected final boolean insertLineNumbers`.
	pub(crate) insert_line_numbers: bool,
	/// Java `protected final String singleIndentStr`.
	pub(crate) single_indent_str: JStr,
	/// Java `protected final String newLineStr`.
	pub(crate) new_line_str: JStr,
	/// Not a Java field: the empty map `getRawAnnotations()` returns for the plain kind
	/// (Java `Collections.emptyMap()`). Only ever exposed through `&`, so it stays empty.
	pub(crate) empty_annotations: HashMap<i32, Shared<dyn ICodeAnnotation>>,
}

/// Java `buf` field read: `buf` is only null after `finish()`; using it then is Java's NPE.
fn buf_mut(this: &mut SimpleCodeWriter) -> &mut JStrBuilder {
	this.buf.as_mut().expect("NPE: SimpleCodeWriter.buf is null (writer already finished)")
}

fn buf_ref(this: &SimpleCodeWriter) -> &JStrBuilder {
	this.buf.as_ref().expect("NPE: SimpleCodeWriter.buf is null (writer already finished)")
}

impl SimpleCodeWriter {
	/// Java `public SimpleCodeWriter(JadxArgs args)`.
	pub fn new_jadx_args(args: &JadxArgs) -> SimpleCodeWriter {
		SimpleCodeWriter::new_kind(SimpleCodeWriterKind::SimpleCodeWriter, args)
	}

	/// Java's `super(args)` for subclasses: the `SimpleCodeWriter(JadxArgs)` constructor body run
	/// on a writer of the given kind. The `add(indentStr)` call dispatches through the kind, as
	/// Java's virtual call from the constructor does.
	pub(crate) fn new_kind(kind: SimpleCodeWriterKind, args: &JadxArgs) -> SimpleCodeWriter {
		let mut w = SimpleCodeWriter {
			kind,
			buf: Some(JStrBuilder::new()),
			indent_str: JStr::from(""),
			indent: 0,
			insert_line_numbers: args.is_insert_debug_lines(),
			single_indent_str: args.get_code_indent_str().clone(),
			new_line_str: args.get_code_new_line_str().clone(),
			empty_annotations: HashMap::new(),
		};
		if w.insert_line_numbers {
			w.inc_indent_int(3);
			let indent_str = w.indent_str.clone();
			w.add_string(&indent_str);
		}
		w
	}

	/// Constructor with JadxArgs should be used.
	/// Java `@Deprecated public SimpleCodeWriter()`.
	#[deprecated]
	pub fn new() -> SimpleCodeWriter {
		SimpleCodeWriter {
			kind: SimpleCodeWriterKind::SimpleCodeWriter,
			buf: Some(JStrBuilder::new()),
			indent_str: JStr::from(""),
			indent: 0,
			insert_line_numbers: false,
			single_indent_str: jadx_args::DEFAULT_INDENT_STR.clone(),
			new_line_str: jadx_args::DEFAULT_NEW_LINE_STR.clone(),
			empty_annotations: HashMap::new(),
		}
	}

	/// Java `protected void addLine()`.
	pub(crate) fn add_line(&mut self) {
		if let SimpleCodeWriterKind::AnnotatedCodeWriter(_) = self.kind {
			AnnotatedCodeWriter::add_line(self);
			return;
		}
		let nl = self.new_line_str.clone();
		buf_mut(self).append(&nl);
	}

	/// Java `protected SimpleCodeWriter addLineIndent()`.
	pub(crate) fn add_line_indent(&mut self) -> &mut SimpleCodeWriter {
		if let SimpleCodeWriterKind::AnnotatedCodeWriter(_) = self.kind {
			return AnnotatedCodeWriter::add_line_indent(self);
		}
		let indent = self.indent_str.clone();
		buf_mut(self).append(&indent);
		self
	}

	/// Java `private void updateIndent()`.
	fn update_indent(&mut self) {
		self.indent_str = utils::str_repeat(&self.single_indent_str, self.indent);
	}

	/// Java `private void incIndent(int c)`.
	fn inc_indent_int(&mut self, c: i32) {
		self.indent = self.indent.wrapping_add(c);
		self.update_indent();
	}

	/// Java `private void decIndent(int c)`.
	fn dec_indent_int(&mut self, c: i32) {
		self.indent = self.indent.wrapping_sub(c);
		if self.indent < 0 {
			tracing::warn!("Indent < 0");
			self.indent = 0;
		}
		self.update_indent();
	}

	/// Java `private String getStringWithoutFirstEmptyLine()`.
	fn get_string_without_first_empty_line(&self) -> JStr {
		let len = self.new_line_str.len_utf16() as i32;
		let buf = buf_ref(self);
		let s = buf.build();
		if (buf.len_utf16() as i32) > len && s.substring(0, len) == self.new_line_str {
			return s.substring_from(len);
		}
		s
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_code_str()
	}
}

crate::java_to_string_no_cx!(SimpleCodeWriter);

impl ICodeWriter for SimpleCodeWriter {
	/// Java `public boolean isMetadataSupported()`.
	fn is_metadata_supported(&self) -> bool {
		if let SimpleCodeWriterKind::AnnotatedCodeWriter(_) = self.kind {
			return AnnotatedCodeWriter::is_metadata_supported(self);
		}
		false
	}

	/// Java `public SimpleCodeWriter startLine()`.
	fn start_line(&mut self) -> &mut dyn ICodeWriter {
		self.add_line();
		self.add_line_indent();
		self
	}

	/// Java `public SimpleCodeWriter startLine(char c)`.
	fn start_line_char(&mut self, c: u16) -> &mut dyn ICodeWriter {
		self.start_line();
		self.add_char(c);
		self
	}

	/// Java `public SimpleCodeWriter startLine(String str)`.
	fn start_line_string(&mut self, str: &JStr) -> &mut dyn ICodeWriter {
		self.start_line();
		self.add_string(str);
		self
	}

	/// Java `public SimpleCodeWriter startLineWithNum(int sourceLine)`.
	fn start_line_with_num(&mut self, source_line: i32) -> &mut dyn ICodeWriter {
		if source_line == 0 {
			self.start_line();
			return self;
		}
		if self.insert_line_numbers {
			self.new_line();
			self.attach_source_line_int(source_line);
			let start = self.get_length();
			self.add_string(&JStr::from("/* "))
				.add_string(&JStr::from(source_line.to_string()))
				.add_string(&JStr::from(" */ "));
			let len = self.get_length().wrapping_sub(start);
			if (self.indent_str.len_utf16() as i32) > len {
				let rest = self.indent_str.substring_from(len);
				self.add_string(&rest);
			}
		} else {
			self.start_line();
			self.attach_source_line_int(source_line);
		}
		self
	}

	/// Java `public SimpleCodeWriter addMultiLine(String str)`.
	fn add_multi_line(&mut self, str: &JStr) -> &mut dyn ICodeWriter {
		if let SimpleCodeWriterKind::AnnotatedCodeWriter(_) = self.kind {
			return AnnotatedCodeWriter::add_multi_line(self, str);
		}
		if str.contains(&self.new_line_str) {
			let repl = self.new_line_str.concat(&self.indent_str);
			let replaced = str.replace(&self.new_line_str, &repl);
			buf_mut(self).append(&replaced);
		} else {
			buf_mut(self).append(str);
		}
		self
	}

	/// Java `public SimpleCodeWriter add(String str)`.
	fn add_string(&mut self, str: &JStr) -> &mut dyn ICodeWriter {
		if let SimpleCodeWriterKind::AnnotatedCodeWriter(_) = self.kind {
			return AnnotatedCodeWriter::add_string(self, str);
		}
		buf_mut(self).append(str);
		self
	}

	/// Java `public SimpleCodeWriter add(char c)`.
	fn add_char(&mut self, c: u16) -> &mut dyn ICodeWriter {
		if let SimpleCodeWriterKind::AnnotatedCodeWriter(_) = self.kind {
			return AnnotatedCodeWriter::add_char(self, c);
		}
		buf_mut(self).append_char(c);
		self
	}

	/// Java `public ICodeWriter add(ICodeWriter cw)`.
	fn add_i_code_writer(&mut self, cw: &Shared<dyn ICodeWriter>) -> &mut dyn ICodeWriter {
		if let SimpleCodeWriterKind::AnnotatedCodeWriter(_) = self.kind {
			return AnnotatedCodeWriter::add_i_code_writer(self, cw);
		}
		let code_str = cw.get().get_code_str();
		buf_mut(self).append(&code_str);
		self
	}

	/// Java `public SimpleCodeWriter newLine()`.
	fn new_line(&mut self) -> &mut dyn ICodeWriter {
		self.add_line();
		self
	}

	/// Java `public SimpleCodeWriter addIndent()`.
	fn add_indent(&mut self) -> &mut dyn ICodeWriter {
		let single = self.single_indent_str.clone();
		self.add_string(&single);
		self
	}

	/// Java `public void incIndent()`.
	fn inc_indent(&mut self) {
		self.inc_indent_int(1);
	}

	/// Java `public void decIndent()`.
	fn dec_indent(&mut self) {
		self.dec_indent_int(1);
	}

	/// Java `public int getIndent()`.
	fn get_indent(&self) -> i32 {
		self.indent
	}

	/// Java `public void setIndent(int indent)`.
	fn set_indent(&mut self, indent: i32) {
		self.indent = indent;
		self.update_indent();
	}

	/// Java `public int getLine()`.
	fn get_line(&self) -> i32 {
		if let SimpleCodeWriterKind::AnnotatedCodeWriter(_) = self.kind {
			return AnnotatedCodeWriter::get_line(self);
		}
		0
	}

	/// Java `public int getLineStartPos()`.
	fn get_line_start_pos(&self) -> i32 {
		if let SimpleCodeWriterKind::AnnotatedCodeWriter(_) = self.kind {
			return AnnotatedCodeWriter::get_line_start_pos(self);
		}
		0
	}

	/// Java `public void attachDefinition(ICodeNodeRef obj)`.
	fn attach_definition(&mut self, obj: CodeNodeRef) {
		if let SimpleCodeWriterKind::AnnotatedCodeWriter(_) = self.kind {
			AnnotatedCodeWriter::attach_definition(self, obj);
			return;
		}
		// no op
		let _ = obj;
	}

	/// Java `public void attachAnnotation(ICodeAnnotation obj)`.
	fn attach_annotation_i_code_annotation(&mut self, obj: Shared<dyn ICodeAnnotation>) {
		if let SimpleCodeWriterKind::AnnotatedCodeWriter(_) = self.kind {
			AnnotatedCodeWriter::attach_annotation_i_code_annotation(self, obj);
			return;
		}
		// no op
		let _ = obj;
	}

	/// Java `public void attachLineAnnotation(ICodeAnnotation obj)`.
	fn attach_line_annotation(&mut self, obj: Shared<dyn ICodeAnnotation>) {
		if let SimpleCodeWriterKind::AnnotatedCodeWriter(_) = self.kind {
			AnnotatedCodeWriter::attach_line_annotation(self, obj);
			return;
		}
		// no op
		let _ = obj;
	}

	/// Java `public void attachSourceLine(int sourceLine)`.
	fn attach_source_line_int(&mut self, source_line: i32) {
		if let SimpleCodeWriterKind::AnnotatedCodeWriter(_) = self.kind {
			AnnotatedCodeWriter::attach_source_line_int(self, source_line);
			return;
		}
		// no op
		let _ = source_line;
	}

	/// Java `public ICodeInfo finish()`.
	fn finish(&mut self) -> Shared<dyn ICodeInfo> {
		if let SimpleCodeWriterKind::AnnotatedCodeWriter(_) = self.kind {
			return AnnotatedCodeWriter::finish(self);
		}
		let code = self.get_string_without_first_empty_line();
		self.buf = None;
		Shared::new(SimpleCodeInfo::new(code)).upcast(|a| a as _)
	}

	/// Java `public int getLength()`.
	fn get_length(&self) -> i32 {
		buf_ref(self).len_utf16() as i32
	}

	/// Java `public StringBuilder getRawBuf()`.
	/// JAVA: returns null after `finish()`; the trait returns a non-null reference, so that state
	/// panics here (Java's caller would NPE on use).
	fn get_raw_buf(&self) -> &JStrBuilder {
		buf_ref(self)
	}

	/// Java `public Map<Integer, ICodeAnnotation> getRawAnnotations()`:
	/// `Collections.emptyMap()` -> the writer's own always-empty `empty_annotations` map
	/// (returned by `&`, so no caller can mutate it).
	fn get_raw_annotations(&self) -> &HashMap<i32, Shared<dyn ICodeAnnotation>> {
		if let SimpleCodeWriterKind::AnnotatedCodeWriter(_) = self.kind {
			return AnnotatedCodeWriter::get_raw_annotations(self);
		}
		&self.empty_annotations
	}

	/// Java `public String getCodeStr()`.
	fn get_code_str(&self) -> JStr {
		buf_ref(self).build()
	}
}

/// Java `getClass()` for a `SimpleCodeWriter` value: one arm per closed subclass kind
/// (PORTING.md resolved question 5).
impl crate::java::object::JavaObject for SimpleCodeWriter {
	fn java_class_name(&self) -> &'static str {
		match self.kind {
			SimpleCodeWriterKind::SimpleCodeWriter => "jadx.api.impl.SimpleCodeWriter",
			SimpleCodeWriterKind::AnnotatedCodeWriter(_) => "jadx.api.impl.AnnotatedCodeWriter",
		}
	}
}
