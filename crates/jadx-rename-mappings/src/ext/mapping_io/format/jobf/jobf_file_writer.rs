// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/jobf/JobfFileWriter.java
//! `public final class JobfFileWriter implements MappingWriter`, checked against the 0.8.0 jar
//! with `javap -c -p` and jshell (`testdata/jobf_file_writer/JobfWriterDump.jsh` →
//! `testdata/jobf_file_writer/expected.txt`).
//!
//! The Java `Writer` is the `Box<dyn OutputStream>` of `MappingWriter.create` in the port: every
//! `write(String)` is encoded as UTF-8 (`String.getBytes(UTF_8)`; a lone surrogate becomes `?`).
//! A `null` string reaching `write` throws the NPE of `BufferedWriter.write(String)` (the writer
//! `Files.newBufferedWriter` returns). Same convention as `srg/csrg_file_writer.rs`.
//!
//! Quirks kept from 0.8.0: `classSrcName` is rewritten in place to the dotted form only when a
//! class line is reached (members of a class without a destination name keep `/`), a class whose
//! package changes writes nothing, `dstName` is only cleared by `visitClass` / `visitField` /
//! `visitMethod` (so it leaks into later `visitElementContent` calls), and a leaked `dstName` on a
//! `METHOD_ARG` / `METHOD_VAR` throws `IllegalStateException("unexpected invocation for <kind>")`.

use jadx_java::java::exceptions::{throw, JavaThrowable, ILLEGAL_STATE_EXCEPTION, NULL_POINTER_EXCEPTION};
use jadx_java::java::io::{get_bytes, Charset, OutputStream};
use jadx_java::java::util::EnumSet;
use jadx_java::java::{JResult, JStr};

use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::mapping_writer::MappingWriter;

pub struct JobfFileWriter {
	/// `private final Writer writer`
	writer: Box<dyn OutputStream>,
	class_src_name: Option<JStr>,
	member_src_name: Option<JStr>,
	member_src_desc: Option<JStr>,
	dst_name: Option<JStr>,
}

impl JobfFileWriter {
	/// `public JobfFileWriter(Writer writer)`
	pub fn new(writer: Box<dyn OutputStream>) -> JobfFileWriter {
		JobfFileWriter { writer, class_src_name: None, member_src_name: None, member_src_desc: None, dst_name: None }
	}

	/// `private static final Set<MappingFlag> flags = EnumSet.of(NEEDS_SRC_FIELD_DESC, NEEDS_SRC_METHOD_DESC)`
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

	/// `write(String)` of a non-null literal.
	fn write_str(&mut self, str: &str) -> JResult<()> {
		self.write(Some(&JStr::from(str)))
	}

	/// `private void writeLn()`: `writer.write('\n')`.
	fn write_ln(&mut self) -> JResult<()> {
		self.writer.write(b'\n' as i32)
	}
}

impl MappingVisitor for JobfFileWriter {
	fn get_flags(&self) -> EnumSet<MappingFlag> {
		JobfFileWriter::flags()
	}

	fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
		Ok(())
	}

	fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
		self.class_src_name = Some(src_name.clone());
		self.dst_name = None;
		Ok(true)
	}

	fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		let Some(src_desc) = src_desc else {
			return Ok(false);
		};

		self.member_src_name = Some(src_name.clone());
		self.member_src_desc = Some(src_desc.clone());
		self.dst_name = None;
		Ok(true)
	}

	fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		let Some(src_desc) = src_desc else {
			return Ok(false);
		};

		self.member_src_name = Some(src_name.clone());
		self.member_src_desc = Some(src_desc.clone());
		self.dst_name = None;
		Ok(true)
	}

	fn visit_method_arg(&mut self, arg_position: i32, lv_index: i32, src_name: Option<&JStr>) -> JResult<bool> {
		Ok(false) // not supported, skip
	}

	fn visit_method_var(
		&mut self,
		lvt_row_index: i32,
		lv_index: i32,
		start_op_idx: i32,
		end_op_idx: i32,
		src_name: Option<&JStr>,
	) -> JResult<bool> {
		Ok(false) // not supported, skip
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
		let is_class = target_kind == MappedElementKind::Class;
		let mut is_field = false;

		let Some(dst_name) = self.dst_name.clone() else {
			return Ok(is_class);
		};

		if is_class {
			let Some(class_src_name) = self.class_src_name.clone() else {
				throw(JavaThrowable::new(
					&NULL_POINTER_EXCEPTION,
					"Cannot invoke \"String.lastIndexOf(int)\" because \"this.classSrcName\" is null",
				))
			};
			let src_pkg_end = class_src_name.last_index_of_char(b'/' as u16);
			let dst_pkg_end = dst_name.last_index_of_char(b'/' as u16);
			let src_pkg = class_src_name.substring(0, src_pkg_end + 1);
			let dst_pkg = dst_name.substring(0, dst_pkg_end + 1);
			self.class_src_name = Some(class_src_name.replace(&JStr::from("/"), &JStr::from(".")));

			if src_pkg != dst_pkg {
				return Ok(true); // package changes aren't supported
			}

			self.dst_name = Some(dst_name.substring_from(dst_pkg_end + 1));
			self.write_str("c ")?;
		} else {
			is_field = target_kind == MappedElementKind::Field;
			if is_field || target_kind == MappedElementKind::Method {
				self.write_str(if is_field { "f " } else { "m " })?;
			} else {
				throw(JavaThrowable::new(
					&ILLEGAL_STATE_EXCEPTION,
					format!("unexpected invocation for {}", target_kind.name()),
				));
			}
		}

		let class_src_name = self.class_src_name.clone();
		self.write(class_src_name.as_ref())?;

		if !is_class {
			self.write_str(".")?;
			let member_src_name = self.member_src_name.clone();
			self.write(member_src_name.as_ref())?;

			if is_field {
				self.write_str(":")?;
			}

			let member_src_desc = self.member_src_desc.clone();
			self.write(member_src_desc.as_ref())?;
		}

		self.write_str(" = ")?;
		let dst_name = self.dst_name.clone();
		self.write(dst_name.as_ref())?;
		self.write_ln()?;

		Ok(is_class)
	}

	fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
		// not supported, skip
		Ok(())
	}
}

impl MappingWriter for JobfFileWriter {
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

	/// Replays `testdata/jobf_file_writer/JobfWriterDump.jsh` and compares with the real
	/// mapping-io 0.8.0 output.
	#[test]
	fn matches_mapping_io_transcript() {
		use MappedElementKind::{Class as CLS, Field as FLD, Method as MTH, MethodArg as ARG, MethodVar as VAR};
		let mut log = String::new();
		let l = &mut log;

		l.push_str("=== main\n");
		let sink = Sink::default();
		let mut w = JobfFileWriter::new(Box::new(sink.clone()));
		let w = &mut w;
		step(l, "flags", || Ok(flags_text(w.get_flags())));
		step(l, "header", || w.visit_header());
		step(l, "namespaces", || w.visit_namespaces(&s("official"), &[s("named"), s("extra")]).map(|_| NULL));
		step(l, "meta", || w.visit_metadata(&s("k"), Some(&s("v"))).map(|_| NULL));
		step(l, "content", || w.visit_content());
		step(l, "class a/b/C", || w.visit_class(&s("a/b/C")));
		step(l, "content cls nodst", || w.visit_element_content(CLS));
		step(l, "dst cls 1", || w.visit_dst_name(CLS, 1, &s("x/y/Z")).map(|_| NULL));
		step(l, "content cls ns1", || w.visit_element_content(CLS));
		step(l, "dst cls 0", || w.visit_dst_name(CLS, 0, &s("a/b/D")).map(|_| NULL));
		step(l, "content cls", || w.visit_element_content(CLS));
		step(l, "content cls again", || w.visit_element_content(CLS));
		step(l, "comment", || w.visit_comment(CLS, &s("doc")).map(|_| NULL));
		step(l, "field f", || w.visit_field(&s("f"), Some(&s("I"))));
		step(l, "content fld nodst", || w.visit_element_content(FLD));
		step(l, "dst fld 0", || w.visit_dst_name(FLD, 0, &s("count")).map(|_| NULL));
		step(l, "dstdesc fld 0", || w.visit_dst_desc(FLD, 0, &s("J")).map(|_| NULL));
		step(l, "content fld", || w.visit_element_content(FLD));
		step(l, "content fld again", || w.visit_element_content(FLD));
		step(l, "field nodesc", || w.visit_field(&s("g"), None));
		step(l, "content fld leak", || w.visit_element_content(FLD));
		step(l, "method m", || w.visit_method(&s("m"), Some(&s("(ILjava/lang/String;)V"))));
		step(l, "dst mth 0", || w.visit_dst_name(MTH, 0, &s("run")).map(|_| NULL));
		step(l, "content mth", || w.visit_element_content(MTH));
		step(l, "arg", || w.visit_method_arg(0, 1, Some(&s("p"))));
		step(l, "var", || w.visit_method_var(0, 1, 2, 3, Some(&s("v"))));
		step(l, "dst arg leak", || w.visit_dst_name(ARG, 0, &s("z")).map(|_| NULL));
		step(l, "content arg", || w.visit_element_content(ARG));
		step(l, "content var", || w.visit_element_content(VAR));
		step(l, "method nodesc", || w.visit_method(&s("n"), None));
		step(l, "content mth leak", || w.visit_element_content(MTH));
		step(l, "content cls after member", || w.visit_element_content(CLS));
		step(l, "class pkg move", || w.visit_class(&s("a/b/E")));
		step(l, "dst cls move", || w.visit_dst_name(CLS, 0, &s("q/E2")).map(|_| NULL));
		step(l, "content cls move", || w.visit_element_content(CLS));
		step(l, "field after move", || w.visit_field(&s("h"), Some(&s("Lq/E2;"))));
		step(l, "dst fld after move", || w.visit_dst_name(FLD, 0, &s("hh")).map(|_| NULL));
		step(l, "content fld after move", || w.visit_element_content(FLD));
		step(l, "class unmapped", || w.visit_class(&s("u/v/W")));
		step(l, "content cls unmapped", || w.visit_element_content(CLS));
		step(l, "method unmapped cls", || w.visit_method(&s("k"), Some(&s("()V"))));
		step(l, "dst mth unmapped cls", || w.visit_dst_name(MTH, 0, &s("kk")).map(|_| NULL));
		step(l, "content mth unmapped cls", || w.visit_element_content(MTH));
		step(l, "dst fld as mth", || w.visit_dst_name(FLD, 0, &s("asfld")).map(|_| NULL));
		step(l, "content fld as mth", || w.visit_element_content(FLD));
		step(l, "class default pkg", || w.visit_class(&s("A")));
		step(l, "dst cls default", || w.visit_dst_name(CLS, 0, &s("B")).map(|_| NULL));
		step(l, "content cls default", || w.visit_element_content(CLS));
		step(l, "class default to pkg", || w.visit_class(&s("A2")));
		step(l, "dst cls default to pkg", || w.visit_dst_name(CLS, 0, &s("p/B2")).map(|_| NULL));
		step(l, "content cls default to pkg", || w.visit_element_content(CLS));
		step(l, "class pkg to default", || w.visit_class(&s("p/A3")));
		step(l, "dst cls pkg to default", || w.visit_dst_name(CLS, 0, &s("B3")).map(|_| NULL));
		step(l, "content cls pkg to default", || w.visit_element_content(CLS));
		step(l, "class trailing slash", || w.visit_class(&s("p/q/")));
		step(l, "dst cls trailing slash", || w.visit_dst_name(CLS, 0, &s("p/q/")).map(|_| NULL));
		step(l, "content cls trailing slash", || w.visit_element_content(CLS));
		step(l, "class unicode", || w.visit_class(&s("\u{e9}/y\u{1F600}")));
		step(l, "dst cls unicode", || w.visit_dst_name(CLS, 0, &s("\u{e9}/\u{4e2d}")).map(|_| NULL));
		step(l, "content cls unicode", || w.visit_element_content(CLS));
		step(l, "dst cls 2", || w.visit_dst_name(CLS, 2, &s("x")).map(|_| NULL));
		assert!(!*sink.closed.borrow());
		step(l, "end", || w.visit_end());
		assert!(*sink.closed.borrow());
		write!(l, "OUTPUT:\n{}END\n", sink.text()).unwrap();

		l.push_str("=== npe\n");
		let sink3 = Sink::default();
		let mut w3 = JobfFileWriter::new(Box::new(sink3.clone()));
		let w3 = &mut w3;
		step(l, "dst cls noclass", || w3.visit_dst_name(CLS, 0, &s("X")).map(|_| NULL));
		step(l, "content cls noclass", || w3.visit_element_content(CLS));
		step(l, "content fld noclass", || w3.visit_element_content(FLD));
		step(l, "content mth noclass", || w3.visit_element_content(MTH));
		step(l, "field nofield", || w3.visit_field(&s("r"), Some(&s("I"))));
		step(l, "dst fld", || w3.visit_dst_name(FLD, 0, &s("Y")).map(|_| NULL));
		step(l, "content fld noclass2", || w3.visit_element_content(FLD));
		step(l, "class q", || w3.visit_class(&s("q")));
		step(l, "dst mth nomember", || w3.visit_dst_name(MTH, 0, &s("Z")).map(|_| NULL));
		step(l, "content mth", || w3.visit_element_content(MTH));
		step(l, "close", || w3.close().map(|_| NULL));
		write!(l, "OUTPUT:\n{}END\n", sink3.text()).unwrap();

		l.push_str("=== npe member\n");
		let sink4 = Sink::default();
		let mut w4 = JobfFileWriter::new(Box::new(sink4.clone()));
		let w4 = &mut w4;
		step(l, "class s", || w4.visit_class(&s("s")));
		step(l, "dst cls nonmember", || w4.visit_dst_name(FLD, 0, &s("T")).map(|_| NULL));
		step(l, "content fld nomember", || w4.visit_element_content(FLD));
		step(l, "content mth nomember", || w4.visit_element_content(MTH));
		step(l, "close", || w4.close().map(|_| NULL));
		write!(l, "OUTPUT:\n{}END\n", sink4.text()).unwrap();

		assert_eq!(log, include_str!("testdata/jobf_file_writer/expected.txt"));
	}

	#[test]
	fn lone_surrogate_encodes_as_question_mark() {
		let sink = Sink::default();
		let mut w = JobfFileWriter::new(Box::new(sink.clone()));
		w.visit_class(&JStr::from_utf16(&[0x61, 0xD800])).unwrap();
		w.visit_dst_name(MappedElementKind::Class, 0, &s("b")).unwrap();
		assert!(w.visit_element_content(MappedElementKind::Class).unwrap());
		assert_eq!(sink.text(), "c a? = b\n");
	}
}
