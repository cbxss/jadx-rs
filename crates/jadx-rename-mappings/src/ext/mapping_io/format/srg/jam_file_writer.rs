// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/srg/JamFileWriter.java
//! `public final class JamFileWriter implements MappingWriter` (JAM: `CL` / `FD` / `MD` / `MP`
//! lines), checked against the 0.8.0 jar with `javap -c -p` and jshell
//! (`testdata/jam_file_writer/JamWriterDump.jsh` → `testdata/jam_file_writer/expected.txt`).
//!
//! The writer needs two passes (`NEEDS_MULTIPLE_PASSES`): the first (`classOnlyPass`) writes
//! only `CL` lines, the second only member and arg lines; `visitEnd` toggles the pass and only
//! closes the writer after the second one. Arg lines reuse whatever `argSrcPosition` /
//! `argDstName` / member state is left over (never reset to `-1` after the constructor), exactly
//! like Java.
//!
//! The Java `Writer` is the `Box<dyn OutputStream>` of `MappingWriter.create` in the port: every
//! `write(String)` is encoded as UTF-8 (`String.getBytes(UTF_8)`; a lone surrogate becomes `?`).
//! A `null` string reaching `write` throws the NPE of `BufferedWriter.write(String)` (the writer
//! `Files.newBufferedWriter` returns), not `StringWriter`'s `"null"` text.

use jadx_java::java::exceptions::{throw, JavaThrowable, ILLEGAL_STATE_EXCEPTION, NULL_POINTER_EXCEPTION};
use jadx_java::java::io::{get_bytes, Charset, OutputStream};
use jadx_java::java::util::EnumSet;
use jadx_java::java::{JResult, JStr};

use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::mapping_writer::MappingWriter;

pub struct JamFileWriter {
	/// `private final Writer writer`
	writer: Box<dyn OutputStream>,
	/// `private boolean classOnlyPass = true`
	class_only_pass: bool,
	class_src_name: Option<JStr>,
	member_src_name: Option<JStr>,
	member_src_desc: Option<JStr>,
	/// `private int argSrcPosition = -1`
	arg_src_position: i32,
	class_dst_name: Option<JStr>,
	member_dst_name: Option<JStr>,
	arg_dst_name: Option<JStr>,
}

impl JamFileWriter {
	/// `public JamFileWriter(Writer writer)`
	pub fn new(writer: Box<dyn OutputStream>) -> JamFileWriter {
		JamFileWriter {
			writer,
			class_only_pass: true,
			class_src_name: None,
			member_src_name: None,
			member_src_desc: None,
			arg_src_position: -1,
			class_dst_name: None,
			member_dst_name: None,
			arg_dst_name: None,
		}
	}

	/// `private static final Set<MappingFlag> flags = EnumSet.of(NEEDS_SRC_FIELD_DESC,
	/// NEEDS_SRC_METHOD_DESC, NEEDS_MULTIPLE_PASSES)`
	fn flags() -> EnumSet<MappingFlag> {
		let mut flags = EnumSet::none_of();
		flags.add(MappingFlag::NeedsSrcFieldDesc);
		flags.add(MappingFlag::NeedsSrcMethodDesc);
		flags.add(MappingFlag::NeedsMultiplePasses);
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

	fn write_str(&mut self, str: &str) -> JResult<()> {
		self.write(Some(&JStr::from(str)))
	}

	/// `private void writeSpace()`: `writer.write(' ')`.
	fn write_space(&mut self) -> JResult<()> {
		self.writer.write(b' ' as i32)
	}

	/// `private void writeLn()`: `writer.write('\n')`.
	fn write_ln(&mut self) -> JResult<()> {
		self.writer.write(b'\n' as i32)
	}
}

impl MappingVisitor for JamFileWriter {
	fn get_flags(&self) -> EnumSet<MappingFlag> {
		JamFileWriter::flags()
	}

	fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
		Ok(())
	}

	fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
		self.class_src_name = Some(src_name.clone());
		self.class_dst_name = None;

		Ok(true)
	}

	fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		let Some(src_desc) = src_desc else {
			return Ok(false);
		};

		self.member_src_name = Some(src_name.clone());
		self.member_src_desc = Some(src_desc.clone());
		self.member_dst_name = None;

		Ok(true)
	}

	fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		self.member_src_name = Some(src_name.clone());
		self.member_src_desc = src_desc.cloned();
		self.member_dst_name = None;

		Ok(true)
	}

	fn visit_method_arg(&mut self, arg_position: i32, lv_index: i32, src_name: Option<&JStr>) -> JResult<bool> {
		self.arg_src_position = arg_position;
		self.arg_dst_name = None;

		Ok(true)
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

	fn visit_end(&mut self) -> JResult<bool> {
		if self.class_only_pass {
			self.class_only_pass = false;
			return Ok(false);
		}

		self.class_only_pass = true;
		// `MappingWriter.super.visitEnd()`: `close(); return true;`.
		self.close()?;
		Ok(true)
	}

	/// Declares no checked exception; the `IllegalStateException` unwinds.
	fn visit_dst_name(&mut self, target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()> {
		if namespace != 0 {
			return Ok(());
		}

		match target_kind {
			MappedElementKind::Class => self.class_dst_name = Some(name.clone()),
			MappedElementKind::Field | MappedElementKind::Method => self.member_dst_name = Some(name.clone()),
			MappedElementKind::MethodArg => self.arg_dst_name = Some(name.clone()),
			_ => throw(JavaThrowable::new(
				&ILLEGAL_STATE_EXCEPTION,
				format!("unexpected invocation for {}", target_kind.name()),
			)),
		}

		Ok(())
	}

	fn visit_element_content(&mut self, target_kind: MappedElementKind) -> JResult<bool> {
		let is_class = target_kind == MappedElementKind::Class;
		// Java assigns `isMethod` / `isArg` inside the short-circuiting condition; the kinds are
		// mutually exclusive, so evaluating both eagerly gives the same values.
		let is_method = target_kind == MappedElementKind::Method;
		let is_arg = target_kind == MappedElementKind::MethodArg;

		if is_class {
			if !self.class_only_pass || self.class_dst_name.is_none() {
				return Ok(true);
			}

			self.write_str("CL ")?;
		} else if target_kind == MappedElementKind::Field || is_method || is_arg {
			if self.class_only_pass || self.member_src_desc.is_none() {
				return Ok(false);
			}

			if !is_arg && self.member_dst_name.is_none() {
				return Ok(is_method);
			}

			if is_method {
				self.write_str("MD ")?;
			} else if !is_arg {
				self.write_str("FD ")?;
			} else {
				if self.arg_src_position == -1 || self.arg_dst_name.is_none() {
					return Ok(false);
				}

				self.write_str("MP ")?;
			}
		} else {
			throw(JavaThrowable::new(
				&ILLEGAL_STATE_EXCEPTION,
				format!("unexpected invocation for {}", target_kind.name()),
			))
		}

		let class_src_name = self.class_src_name.clone();
		self.write(class_src_name.as_ref())?;
		self.write_space()?;

		if is_class {
			let class_dst_name = self.class_dst_name.clone();
			self.write(class_dst_name.as_ref())?;
		} else {
			let member_src_name = self.member_src_name.clone();
			self.write(member_src_name.as_ref())?;
			self.write_space()?;
			let member_src_desc = self.member_src_desc.clone();
			self.write(member_src_desc.as_ref())?;
			self.write_space()?;

			if !is_arg {
				let member_dst_name = self.member_dst_name.clone();
				self.write(member_dst_name.as_ref())?;
			} else {
				// `Integer.toString(argSrcPosition)`
				let pos = JStr::from(self.arg_src_position.to_string());
				self.write(Some(&pos))?;
				self.write_space()?;
				let arg_dst_name = self.arg_dst_name.clone();
				self.write(arg_dst_name.as_ref())?;
			}
		}

		self.write_ln()?;

		Ok(is_class || is_method)
	}

	fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
		Ok(())
	}
}

impl MappingWriter for JamFileWriter {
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

	/// Shared byte sink standing in for the jshell `StringWriter`; records `close()`.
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

	/// The jsh `pass(w, n)`.
	fn pass(l: &mut String, w: &mut JamFileWriter, n: i32) {
		use MappedElementKind::{Class as CLS, Field as FLD, Method as MTH, MethodArg as ARG, MethodVar as VAR};
		writeln!(l, "--- pass {}", n).unwrap();
		step(l, "header", || w.visit_header());
		step(l, "namespaces", || w.visit_namespaces(&s("official"), &[s("named"), s("extra")]).map(|_| NULL));
		step(l, "meta", || w.visit_metadata(&s("k"), Some(&s("v"))).map(|_| NULL));
		step(l, "content", || w.visit_content());
		step(l, "class a", || w.visit_class(&s("a")));
		step(l, "dst cls 1", || w.visit_dst_name(CLS, 1, &s("ignored/A")).map(|_| NULL));
		step(l, "content cls nodst", || w.visit_element_content(CLS));
		step(l, "comment", || w.visit_comment(CLS, &s("doc")).map(|_| NULL));
		step(l, "field b", || w.visit_field(&s("b"), Some(&s("I"))));
		step(l, "content fld nodst", || w.visit_element_content(FLD));
		step(l, "dst fld 0", || w.visit_dst_name(FLD, 0, &s("counter")).map(|_| NULL));
		step(l, "dstdesc fld 0", || w.visit_dst_desc(FLD, 0, &s("J")).map(|_| NULL));
		step(l, "content fld", || w.visit_element_content(FLD));
		step(l, "field c nodesc", || w.visit_field(&s("c"), None));
		step(l, "method d", || w.visit_method(&s("d"), Some(&s("(I)V"))));
		step(l, "content mth nodst", || w.visit_element_content(MTH));
		step(l, "arg nodst", || w.visit_method_arg(0, 1, Some(&s("p"))));
		step(l, "content arg nodst", || w.visit_element_content(ARG));
		step(l, "dst arg 1", || w.visit_dst_name(ARG, 1, &s("q")).map(|_| NULL));
		step(l, "dst arg 0", || w.visit_dst_name(ARG, 0, &s("q")).map(|_| NULL));
		step(l, "content arg", || w.visit_element_content(ARG));
		step(l, "arg -1", || w.visit_method_arg(-1, 1, Some(&s("p"))));
		step(l, "dst arg -1", || w.visit_dst_name(ARG, 0, &s("r")).map(|_| NULL));
		step(l, "content arg -1", || w.visit_element_content(ARG));
		step(l, "dst mth 0", || w.visit_dst_name(MTH, 0, &s("run")).map(|_| NULL));
		step(l, "content mth", || w.visit_element_content(MTH));
		step(l, "arg 3", || w.visit_method_arg(3, 4, None));
		step(l, "dst arg 3", || w.visit_dst_name(ARG, 0, &s("x")).map(|_| NULL));
		step(l, "content arg 3", || w.visit_element_content(ARG));
		step(l, "var", || w.visit_method_var(0, 1, 2, 3, Some(&s("v"))));
		step(l, "dst var 0", || w.visit_dst_name(VAR, 0, &s("z")).map(|_| NULL));
		step(l, "dst var 1", || w.visit_dst_name(VAR, 1, &s("z")).map(|_| NULL));
		step(l, "content var", || w.visit_element_content(VAR));
		step(l, "method e nodesc", || w.visit_method(&s("e"), None));
		step(l, "dst mth e", || w.visit_dst_name(MTH, 0, &s("ee")).map(|_| NULL));
		step(l, "content mth e", || w.visit_element_content(MTH));
		step(l, "arg e", || w.visit_method_arg(0, 0, Some(&s("p"))));
		step(l, "dst arg e", || w.visit_dst_name(ARG, 0, &s("pp")).map(|_| NULL));
		step(l, "content arg e", || w.visit_element_content(ARG));
		step(l, "class b", || w.visit_class(&s("b")));
		step(l, "dst cls 0", || w.visit_dst_name(CLS, 0, &s("pkg/B")).map(|_| NULL));
		step(l, "content cls", || w.visit_element_content(CLS));
		step(l, "method f", || w.visit_method(&s("f"), Some(&s("()Lb;"))));
		step(l, "dst mth f", || w.visit_dst_name(MTH, 0, &s("get")).map(|_| NULL));
		step(l, "content mth f", || w.visit_element_content(MTH));
		step(l, "arg f stale", || w.visit_element_content(ARG));
		step(l, "class y", || w.visit_class(&s("y\u{e9}\u{1F600}")));
		step(l, "dst cls y", || w.visit_dst_name(CLS, 0, &s("\u{4e2d}/Y")).map(|_| NULL));
		step(l, "content cls y", || w.visit_element_content(CLS));
		step(l, "field y", || w.visit_field(&s("\u{fc}"), Some(&s("Ly\u{e9}\u{1F600};"))));
		step(l, "dst fld y", || w.visit_dst_name(FLD, 0, &s("\u{f6}")).map(|_| NULL));
		step(l, "content fld y", || w.visit_element_content(FLD));
		step(l, "end", || w.visit_end());
	}

	/// Replays `testdata/jam_file_writer/JamWriterDump.jsh` and compares with the real
	/// mapping-io 0.8.0 output.
	#[test]
	fn matches_mapping_io_transcript() {
		use MappedElementKind::{Class as CLS, Method as MTH};
		let mut log = String::new();
		let l = &mut log;

		l.push_str("=== passes\n");
		let sink = Sink::default();
		let mut w = JamFileWriter::new(Box::new(sink.clone()));
		step(l, "flags", || Ok(flags_text(w.get_flags())));
		pass(l, &mut w, 1);
		assert!(!*sink.closed.borrow());
		pass(l, &mut w, 2);
		assert!(*sink.closed.borrow());
		pass(l, &mut w, 3);
		write!(l, "OUTPUT:\n{}END\n", sink.text()).unwrap();

		// --- null paths through a BufferedWriter (Files.newBufferedWriter)
		l.push_str("=== npe\n");
		let sink3 = Sink::default();
		let mut w3 = JamFileWriter::new(Box::new(sink3.clone()));
		let w3 = &mut w3;
		step(l, "dst cls noclass", || w3.visit_dst_name(CLS, 0, &s("X")).map(|_| NULL));
		step(l, "content cls noclass", || w3.visit_element_content(CLS));
		step(l, "end 1", || w3.visit_end());
		step(l, "content cls pass2", || w3.visit_element_content(CLS));
		step(l, "method nocls", || w3.visit_method(&s("m"), Some(&s("()V"))));
		step(l, "dst mth", || w3.visit_dst_name(MTH, 0, &s("n")).map(|_| NULL));
		step(l, "content mth nocls", || w3.visit_element_content(MTH));
		step(l, "class k", || w3.visit_class(&s("k")));
		step(l, "close", || w3.close().map(|_| NULL));
		write!(l, "OUTPUT:\n{}END\n", sink3.text()).unwrap();

		assert_eq!(log, include_str!("testdata/jam_file_writer/expected.txt"));
	}

	#[test]
	fn lone_surrogate_encodes_as_question_mark() {
		let sink = Sink::default();
		let mut w = JamFileWriter::new(Box::new(sink.clone()));
		w.visit_class(&JStr::from_utf16(&[0x61, 0xD800])).unwrap();
		w.visit_dst_name(MappedElementKind::Class, 0, &s("b")).unwrap();
		w.visit_element_content(MappedElementKind::Class).unwrap();
		assert_eq!(sink.text(), "CL a? b\n");
	}
}
