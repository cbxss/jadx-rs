// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/simple/RecafSimpleFileWriter.java
//! `public final class RecafSimpleFileWriter implements MappingWriter`, checked against the 0.8.0
//! jar with `javap -c -p` and jshell
//! (`testdata/recaf_simple_file_writer/RecafSimpleWriterDump.jsh` →
//! `testdata/recaf_simple_file_writer/expected.txt`).
//!
//! The Java `Writer` is the `Box<dyn OutputStream>` of `MappingWriter.create` in the port: every
//! `write(String)` is encoded as UTF-8 (`String.getBytes(UTF_8)`; a lone surrogate becomes `?`).
//! A `null` string reaching `write` throws the NPE of `BufferedWriter.write(String)` (the writer
//! `Files.newBufferedWriter` returns), not `StringWriter`'s `"null"` text. Same convention as
//! `csrg_file_writer.rs`.

use jadx_java::java::exceptions::{throw, JavaThrowable, ILLEGAL_ARGUMENT_EXCEPTION, NULL_POINTER_EXCEPTION};
use jadx_java::java::io::{get_bytes, Charset, OutputStream};
use jadx_java::java::util::EnumSet;
use jadx_java::java::{JResult, JStr};

use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::mapping_writer::MappingWriter;

pub struct RecafSimpleFileWriter {
	/// `private final Writer writer`
	writer: Box<dyn OutputStream>,
	class_src_name: Option<JStr>,
	member_src_name: Option<JStr>,
	member_src_desc: Option<JStr>,
	dst_name: Option<JStr>,
}

impl RecafSimpleFileWriter {
	/// `public RecafSimpleFileWriter(Writer writer)`
	pub fn new(writer: Box<dyn OutputStream>) -> RecafSimpleFileWriter {
		RecafSimpleFileWriter {
			writer,
			class_src_name: None,
			member_src_name: None,
			member_src_desc: None,
			dst_name: None,
		}
	}

	/// `private static final Set<MappingFlag> flags =
	/// EnumSet.of(MappingFlag.NEEDS_SRC_FIELD_DESC, MappingFlag.NEEDS_SRC_METHOD_DESC)`
	fn flags() -> EnumSet<MappingFlag> {
		let mut flags = EnumSet::none_of();
		flags.add(MappingFlag::NeedsSrcFieldDesc);
		flags.add(MappingFlag::NeedsSrcMethodDesc);
		flags
	}

	/// `private void write(String str)`: `writer.write(str)`.
	fn write(&mut self, str: Option<&JStr>) -> JResult<()> {
		let Some(str) = str else {
			throw(JavaThrowable::new(
				&NULL_POINTER_EXCEPTION,
				"Cannot invoke \"String.length()\" because \"str\" is null",
			))
		};
		let bytes = get_bytes(str, Charset::UTF_8);
		self.writer.write_byte_arr(&bytes)
	}

	/// `private void writeLn()`: `writer.write('\n')`.
	fn write_ln(&mut self) -> JResult<()> {
		self.writer.write(b'\n' as i32)
	}

	/// `private void writeSpace()`: `writer.write(' ')`.
	fn write_space(&mut self) -> JResult<()> {
		self.writer.write(b' ' as i32)
	}
}

impl MappingVisitor for RecafSimpleFileWriter {
	fn get_flags(&self) -> EnumSet<MappingFlag> {
		RecafSimpleFileWriter::flags()
	}

	fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
		Ok(())
	}

	fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
		self.class_src_name = Some(src_name.clone());

		Ok(true)
	}

	fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		self.member_src_name = Some(src_name.clone());
		self.member_src_desc = src_desc.cloned();

		Ok(true)
	}

	fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		let Some(src_desc) = src_desc else {
			return Ok(false);
		};

		self.member_src_name = Some(src_name.clone());
		self.member_src_desc = Some(src_desc.clone());

		Ok(true)
	}

	fn visit_method_arg(&mut self, arg_position: i32, lv_index: i32, src_name: Option<&JStr>) -> JResult<bool> {
		Ok(false)
	}

	fn visit_method_var(
		&mut self,
		lvt_row_index: i32,
		lv_index: i32,
		start_op_idx: i32,
		end_op_idx: i32,
		src_name: Option<&JStr>,
	) -> JResult<bool> {
		Ok(false)
	}

	/// `MappingWriter.visitEnd()` default: `close(); return true;`.
	fn visit_end(&mut self) -> JResult<bool> {
		self.close()?;
		Ok(true)
	}

	fn visit_dst_name(&mut self, target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()> {
		if namespace != 0 {
			return Ok(());
		}

		self.dst_name = Some(name.clone());
		Ok(())
	}

	fn visit_element_content(&mut self, target_kind: MappedElementKind) -> JResult<bool> {
		if self.dst_name.is_none() {
			return Ok(true);
		}

		let class_src_name = self.class_src_name.clone();
		self.write(class_src_name.as_ref())?;

		if target_kind != MappedElementKind::Class {
			let Some(member_src_name) = self.member_src_name.clone() else {
				throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, "member source name cannot be null!"))
			};

			self.writer.write(b'.' as i32)?;
			self.write(Some(&member_src_name))?;

			if let Some(member_src_desc) = self.member_src_desc.clone() {
				if target_kind == MappedElementKind::Field {
					self.write_space()?;
				}

				self.write(Some(&member_src_desc))?;
			}
		}

		self.write_space()?;
		let dst_name = self.dst_name.clone();
		self.write(dst_name.as_ref())?;
		self.write_ln()?;

		self.dst_name = None;
		Ok(target_kind == MappedElementKind::Class)
	}

	fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
		Ok(())
	}
}

impl MappingWriter for RecafSimpleFileWriter {
	/// `writer.close()`
	fn close(&mut self) -> JResult<()> {
		self.writer.close()
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::util::JavaEnum;
	use std::cell::RefCell;
	use std::fmt::Write as _;
	use std::rc::Rc;

	/// Shared byte sink standing in for the jshell `BufferedWriter(StringWriter)`; records `close()`.
	#[derive(Clone, Default)]
	struct Sink {
		bytes: Rc<RefCell<Vec<u8>>>,
		closed: Rc<RefCell<bool>>,
	}

	impl OutputStream for Sink {
		fn write(&mut self, b: i32) -> JResult<()> {
			self.bytes.borrow_mut().push(b as u8);
			Ok(())
		}
		fn close(&mut self) -> JResult<()> {
			*self.closed.borrow_mut() = true;
			Ok(())
		}
	}

	impl Sink {
		fn text(&self) -> String {
			String::from_utf8(self.bytes.borrow().clone()).unwrap()
		}
	}

	fn s(v: &str) -> JStr {
		JStr::from(v)
	}

	/// Mirrors the jsh `step`: `label -> result` or `label !! <class>: <message>`.
	fn step<T: std::fmt::Display>(log: &mut String, label: &str, body: impl FnOnce() -> JResult<T>) {
		match java_try(body) {
			Ok(r) => writeln!(log, "{} -> {}", label, r).unwrap(),
			Err(e) => writeln!(
				log,
				"{} !! {}: {}",
				label,
				e.class.name,
				e.get_message().map(|m| m.to_string()).unwrap_or_else(|| "null".into())
			)
			.unwrap(),
		}
	}

	const NULL: &str = "null";

	fn flags_text(flags: EnumSet<MappingFlag>) -> String {
		let names: Vec<&str> =
			MappingFlag::VALUES.iter().filter(|f| flags.contains(**f)).map(|f| f.name()).collect();
		format!("[{}]", names.join(", "))
	}

	/// Replays `testdata/recaf_simple_file_writer/RecafSimpleWriterDump.jsh` and compares with the
	/// real mapping-io 0.8.0 output.
	#[test]
	fn matches_mapping_io_transcript() {
		use MappedElementKind::{Class as CLS, Field as FLD, Method as MTH, MethodArg as ARG, MethodVar as VAR};
		let mut log = String::new();
		let l = &mut log;

		l.push_str("=== main\n");
		let sink = Sink::default();
		let mut w = RecafSimpleFileWriter::new(Box::new(sink.clone()));
		let w = &mut w;
		step(l, "flags", || Ok(flags_text(w.get_flags())));
		step(l, "header", || w.visit_header());
		step(l, "namespaces", || w.visit_namespaces(&s("official"), &[s("named"), s("extra")]).map(|_| NULL));
		step(l, "meta", || w.visit_metadata(&s("k"), Some(&s("v"))).map(|_| NULL));
		step(l, "content", || w.visit_content());
		step(l, "class a", || w.visit_class(&s("a")));
		step(l, "dst cls 1", || w.visit_dst_name(CLS, 1, &s("ignored/A")).map(|_| NULL));
		step(l, "content cls nodst", || w.visit_element_content(CLS));
		step(l, "comment", || w.visit_comment(CLS, &s("doc")).map(|_| NULL));
		step(l, "dst cls 0", || w.visit_dst_name(CLS, 0, &s("com/example/A")).map(|_| NULL));
		step(l, "dstdesc cls 0", || w.visit_dst_desc(CLS, 0, &s("x")).map(|_| NULL));
		step(l, "content cls", || w.visit_element_content(CLS));
		step(l, "field b", || w.visit_field(&s("b"), Some(&s("I"))));
		step(l, "content fld nodst", || w.visit_element_content(FLD));
		step(l, "dst fld 0", || w.visit_dst_name(FLD, 0, &s("counter")).map(|_| NULL));
		step(l, "content fld", || w.visit_element_content(FLD));
		step(l, "field c nodesc", || w.visit_field(&s("c"), None));
		step(l, "dst fld c", || w.visit_dst_name(FLD, 0, &s("cc")).map(|_| NULL));
		step(l, "content fld c", || w.visit_element_content(FLD));
		step(l, "method d", || w.visit_method(&s("d"), Some(&s("(I)V"))));
		step(l, "dst mth 0", || w.visit_dst_name(MTH, 0, &s("run")).map(|_| NULL));
		step(l, "content mth", || w.visit_element_content(MTH));
		step(l, "arg", || w.visit_method_arg(0, 1, Some(&s("p"))));
		step(l, "var", || w.visit_method_var(0, 1, 2, 3, Some(&s("v"))));
		step(l, "dst arg 0", || w.visit_dst_name(ARG, 0, &s("z")).map(|_| NULL));
		step(l, "content arg", || w.visit_element_content(ARG));
		step(l, "dst var 0", || w.visit_dst_name(VAR, 0, &s("y")).map(|_| NULL));
		step(l, "content var", || w.visit_element_content(VAR));
		step(l, "method e nodesc", || w.visit_method(&s("e"), None));
		step(l, "dst mth e", || w.visit_dst_name(MTH, 0, &s("stale")).map(|_| NULL));
		step(l, "content mth e", || w.visit_element_content(MTH));
		step(l, "dst fld as mth", || w.visit_dst_name(FLD, 0, &s("fm")).map(|_| NULL));
		step(l, "content fld stale desc", || w.visit_element_content(FLD));
		step(l, "class b", || w.visit_class(&s("b")));
		step(l, "dst mth stale", || w.visit_dst_name(MTH, 0, &s("m2")).map(|_| NULL));
		step(l, "content mth stale", || w.visit_element_content(MTH));
		step(l, "class y", || w.visit_class(&s("y\u{e9}\u{1F600}")));
		step(l, "dst cls y", || w.visit_dst_name(CLS, 0, &s("\u{4e2d}/Y")).map(|_| NULL));
		step(l, "content cls y", || w.visit_element_content(CLS));
		step(l, "dst cls 2", || w.visit_dst_name(CLS, 2, &s("x")).map(|_| NULL));
		assert!(!*sink.closed.borrow());
		step(l, "end", || w.visit_end());
		assert!(*sink.closed.borrow());
		write!(l, "OUTPUT:\n{}END\n", sink.text()).unwrap();

		l.push_str("=== errors\n");
		let sink3 = Sink::default();
		let mut w3 = RecafSimpleFileWriter::new(Box::new(sink3.clone()));
		let w3 = &mut w3;
		step(l, "dst cls noclass", || w3.visit_dst_name(CLS, 0, &s("X")).map(|_| NULL));
		step(l, "content cls noclass", || w3.visit_element_content(CLS));
		step(l, "content cls after npe", || w3.visit_element_content(CLS));
		step(l, "class q", || w3.visit_class(&s("q")));
		step(l, "content fld nofield", || w3.visit_element_content(FLD));
		step(l, "content mth nomember", || w3.visit_element_content(MTH));
		step(l, "dst arg nomember", || w3.visit_dst_name(ARG, 0, &s("Q")).map(|_| NULL));
		step(l, "content arg nomember", || w3.visit_element_content(ARG));
		step(l, "field r", || w3.visit_field(&s("r"), None));
		step(l, "content fld r", || w3.visit_element_content(FLD));
		step(l, "close", || w3.close().map(|_| NULL));
		write!(l, "OUTPUT:\n{}END\n", sink3.text()).unwrap();

		assert_eq!(log, include_str!("testdata/recaf_simple_file_writer/expected.txt"));
	}

	#[test]
	fn lone_surrogate_encodes_as_question_mark() {
		let sink = Sink::default();
		let mut w = RecafSimpleFileWriter::new(Box::new(sink.clone()));
		w.visit_class(&JStr::from_utf16(&[0x61, 0xD800])).unwrap();
		w.visit_dst_name(MappedElementKind::Class, 0, &s("b")).unwrap();
		assert!(w.visit_element_content(MappedElementKind::Class).unwrap());
		assert_eq!(sink.text(), "a? b\n");
	}
}
