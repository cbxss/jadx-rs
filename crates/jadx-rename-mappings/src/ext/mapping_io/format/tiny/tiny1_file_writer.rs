// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/tiny/Tiny1FileWriter.java
//! `public final class Tiny1FileWriter implements MappingWriter` (PORTING.md resolved question
//! 19n), checked against the 0.8.0 jar with `javap -c -p` and jshell
//! (`testdata/Tiny1WriterDump.jsh` → `testdata/tiny1_writer_dump.txt`).
//!
//! The Java `Writer` is the `Box<dyn OutputStream>` of `MappingWriter.create` in the port: every
//! `write(String)` is encoded as UTF-8 (`String.getBytes(UTF_8)`; a lone surrogate becomes `?`).
//! A `null` string reaching `write` throws the NPE of `BufferedWriter.write(String)` (the writer
//! `Files.newBufferedWriter` returns), not `StringWriter`'s `"null"` text.

use jadx_java::java::exceptions::{
	throw, JavaThrowable, ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION, ILLEGAL_STATE_EXCEPTION, NULL_POINTER_EXCEPTION,
};
use jadx_java::java::io::{get_bytes, Charset, OutputStream};
use jadx_java::java::util::EnumSet;
use jadx_java::java::{JResult, JStr};

use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::mapping_writer::MappingWriter;

pub struct Tiny1FileWriter {
	/// `private final Writer writer`
	writer: Box<dyn OutputStream>,
	class_src_name: Option<JStr>,
	member_src_name: Option<JStr>,
	member_src_desc: Option<JStr>,
	/// `private String[] dstNames` (null until `visitNamespaces`)
	dst_names: Option<Vec<Option<JStr>>>,
}

impl Tiny1FileWriter {
	/// `public Tiny1FileWriter(Writer writer)`
	pub fn new(writer: Box<dyn OutputStream>) -> Tiny1FileWriter {
		Tiny1FileWriter { writer, class_src_name: None, member_src_name: None, member_src_desc: None, dst_names: None }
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

	fn write_str(&mut self, str: &str) -> JResult<()> {
		self.write(Some(&JStr::from(str)))
	}

	/// `private void writeLn()`: `writer.write('\n')`.
	fn write_ln(&mut self) -> JResult<()> {
		self.writer.write(b'\n' as i32)
	}

	/// `private void writeTab()`: `writer.write('\t')`.
	fn write_tab(&mut self) -> JResult<()> {
		self.writer.write(b'\t' as i32)
	}
}

impl MappingVisitor for Tiny1FileWriter {
	fn get_flags(&self) -> EnumSet<MappingFlag> {
		Tiny1FileWriter::flags()
	}

	fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
		self.dst_names = Some(vec![None; dst_namespaces.len()]);

		self.write_str("v1\t")?;
		self.write(Some(src_namespace))?;

		for dst_namespace in dst_namespaces {
			self.write_tab()?;
			self.write(Some(dst_namespace))?;
		}

		self.write_ln()
	}

	fn visit_metadata(&mut self, key: &JStr, value: Option<&JStr>) -> JResult<()> {
		let kind = match key.to_string().as_str() {
			"next-intermediary-class" => "class",
			"next-intermediary-field" => "field",
			"next-intermediary-method" => "method",
			_ => return Ok(()),
		};
		self.write_str("# INTERMEDIARY-COUNTER ")?;
		self.write_str(kind)?;
		self.write_str(" ")?;
		self.write(value)?;
		self.write_ln()
	}

	fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
		self.class_src_name = Some(src_name.clone());

		Ok(true)
	}

	fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		let Some(src_desc) = src_desc else {
			return Ok(false);
		};

		self.member_src_name = Some(src_name.clone());
		self.member_src_desc = Some(src_desc.clone());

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

	/// `dstNames[namespace] = name;` (declares no checked exception).
	fn visit_dst_name(&mut self, target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()> {
		let Some(dst_names) = self.dst_names.as_mut() else {
			throw(JavaThrowable::new(
				&NULL_POINTER_EXCEPTION,
				"Cannot store to object array because \"this.dstNames\" is null",
			))
		};
		if namespace < 0 || namespace as usize >= dst_names.len() {
			throw(JavaThrowable::new(
				&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION,
				format!("Index {} out of bounds for length {}", namespace, dst_names.len()),
			));
		}
		dst_names[namespace as usize] = Some(name.clone());
		Ok(())
	}

	fn visit_element_content(&mut self, target_kind: MappedElementKind) -> JResult<bool> {
		let Some(dst_names) = self.dst_names.as_ref() else {
			throw(JavaThrowable::new(
				&NULL_POINTER_EXCEPTION,
				"Cannot read the array length because \"<local3>\" is null",
			))
		};
		let found = dst_names.iter().any(|name| name.is_some());

		if !found {
			return Ok(true);
		}

		match target_kind {
			MappedElementKind::Class => self.write_str("CLASS")?,
			MappedElementKind::Field => self.write_str("FIELD")?,
			MappedElementKind::Method => self.write_str("METHOD")?,
			_ => throw(JavaThrowable::new(
				&ILLEGAL_STATE_EXCEPTION,
				format!("unexpected invocation for {}", target_kind.name()),
			)),
		}

		self.write_tab()?;
		let class_src_name = self.class_src_name.clone();
		self.write(class_src_name.as_ref())?;

		if target_kind != MappedElementKind::Class {
			self.write_tab()?;
			let member_src_desc = self.member_src_desc.clone();
			self.write(member_src_desc.as_ref())?;
			self.write_tab()?;
			let member_src_name = self.member_src_name.clone();
			self.write(member_src_name.as_ref())?;
		}

		let dst_names = self.dst_names.clone().unwrap_or_default();
		for name in &dst_names {
			self.write_tab()?;
			if let Some(name) = name {
				self.write(Some(name))?;
			}
		}

		self.write_ln()?;

		if let Some(dst_names) = self.dst_names.as_mut() {
			dst_names.fill(None);
		}

		Ok(target_kind == MappedElementKind::Class)
	}

	fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
		// not supported, skip
		Ok(())
	}
}

impl MappingWriter for Tiny1FileWriter {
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

	/// Replays `testdata/Tiny1WriterDump.jsh` and compares with the real mapping-io 0.8.0 output.
	#[test]
	fn matches_mapping_io_transcript() {
		use MappedElementKind::{Class as CLS, Field as FLD, Method as MTH};
		let mut log = String::new();
		let l = &mut log;

		// --- scenario 1: full visit pass
		let sink = Sink::default();
		let mut w = Tiny1FileWriter::new(Box::new(sink.clone()));
		let w = &mut w;
		step(l, "flags", || Ok(flags_text(w.get_flags())));
		step(l, "header", || w.visit_header());
		step(l, "namespaces", || w.visit_namespaces(&s("official"), &[s("intermediary"), s("named")]).map(|_| NULL));
		step(l, "meta class", || w.visit_metadata(&s("next-intermediary-class"), Some(&s("123"))).map(|_| NULL));
		step(l, "meta foo", || w.visit_metadata(&s("foo"), Some(&s("bar"))).map(|_| NULL));
		step(l, "meta field", || w.visit_metadata(&s("next-intermediary-field"), Some(&s("45"))).map(|_| NULL));
		step(l, "meta method", || w.visit_metadata(&s("next-intermediary-method"), Some(&s("6"))).map(|_| NULL));
		step(l, "content", || w.visit_content());
		step(l, "class a", || w.visit_class(&s("a")));
		step(l, "dst cls 0", || w.visit_dst_name(CLS, 0, &s("net/Foo")).map(|_| NULL));
		step(l, "dst cls 1", || w.visit_dst_name(CLS, 1, &s("pkg/Foo")).map(|_| NULL));
		step(l, "dstdesc", || w.visit_dst_desc(CLS, 0, &s("Lx;")).map(|_| NULL));
		step(l, "content cls", || w.visit_element_content(CLS));
		step(l, "comment", || w.visit_comment(CLS, &s("doc")).map(|_| NULL));
		step(l, "field b", || w.visit_field(&s("b"), Some(&s("I"))));
		step(l, "dst fld 1", || w.visit_dst_name(FLD, 1, &s("named")).map(|_| NULL));
		step(l, "content fld", || w.visit_element_content(FLD));
		step(l, "field c nodesc", || w.visit_field(&s("c"), None));
		step(l, "method d", || w.visit_method(&s("d"), Some(&s("()V"))));
		step(l, "dst mth 0", || w.visit_dst_name(MTH, 0, &s("m0")).map(|_| NULL));
		step(l, "content mth", || w.visit_element_content(MTH));
		step(l, "arg", || w.visit_method_arg(0, 1, Some(&s("p"))));
		step(l, "var", || w.visit_method_var(0, 1, 2, 3, Some(&s("v"))));
		step(l, "method e nodst", || w.visit_method(&s("e"), Some(&s("(I)V"))));
		step(l, "content mth nodst", || w.visit_element_content(MTH));
		step(l, "method f nodesc", || w.visit_method(&s("f"), None));
		step(l, "class x", || w.visit_class(&s("x")));
		step(l, "content cls nodst", || w.visit_element_content(CLS));
		step(l, "class y", || w.visit_class(&s("y\u{e9}\u{1F600}")));
		step(l, "dst cls 1 y", || w.visit_dst_name(CLS, 1, &s("\u{4e2d}/Y")).map(|_| NULL));
		step(l, "content cls y", || w.visit_element_content(CLS));
		assert!(!*sink.closed.borrow());
		step(l, "end", || w.visit_end());
		assert!(*sink.closed.borrow());
		write!(l, "OUTPUT:\n{}END\n", sink.text()).unwrap();

		// --- scenario 2: error paths
		let sink2 = Sink::default();
		let mut w2 = Tiny1FileWriter::new(Box::new(sink2.clone()));
		let w2 = &mut w2;
		step(l, "dst before namespaces", || w2.visit_dst_name(CLS, 0, &s("x")).map(|_| NULL));
		step(l, "namespaces 2", || w2.visit_namespaces(&s("src"), &[s("dst")]).map(|_| NULL));
		step(l, "dst oob", || w2.visit_dst_name(CLS, 1, &s("x")).map(|_| NULL));
		step(l, "dst neg", || w2.visit_dst_name(CLS, -1, &s("x")).map(|_| NULL));
		step(l, "meta empty value", || w2.visit_metadata(&s("next-intermediary-class"), Some(&s(""))).map(|_| NULL));
		step(l, "class q", || w2.visit_class(&s("q")));
		step(l, "dst arg", || w2.visit_dst_name(MappedElementKind::MethodArg, 0, &s("z")).map(|_| NULL));
		step(l, "content arg", || w2.visit_element_content(MappedElementKind::MethodArg));
		step(l, "content arg again", || w2.visit_element_content(MappedElementKind::MethodArg));
		step(l, "dst var", || w2.visit_dst_name(MappedElementKind::MethodVar, 0, &s("z")).map(|_| NULL));
		step(l, "content var", || w2.visit_element_content(MappedElementKind::MethodVar));
		step(l, "dst cls after error", || w2.visit_dst_name(CLS, 0, &s("Q")).map(|_| NULL));
		step(l, "content cls after error", || w2.visit_element_content(CLS));
		step(l, "namespaces empty", || w2.visit_namespaces(&s("only"), &[]).map(|_| NULL));
		step(l, "content cls empty ns", || w2.visit_element_content(CLS));
		step(l, "close", || w2.close().map(|_| NULL));
		write!(l, "OUTPUT:\n{}END\n", sink2.text()).unwrap();

		assert_eq!(log, include_str!("testdata/tiny1_writer_dump.txt"));
	}

	/// `BufferedWriter` (from `Files.newBufferedWriter`) NPEs, checked with jshell:
	/// `visitElementContent` before `visitNamespaces`, a null metadata value, a member line
	/// without `visitClass` (partial line written before the NPE).
	#[test]
	fn null_paths_match_buffered_writer() {
		let sink = Sink::default();
		let mut w = Tiny1FileWriter::new(Box::new(sink.clone()));
		let msg = |e: JavaThrowable| {
			assert!(e.is_instance_of(&NULL_POINTER_EXCEPTION));
			e.get_message().unwrap().to_string()
		};
		let e = java_try(|| w.visit_element_content(MappedElementKind::Class)).unwrap_err();
		assert_eq!(msg(e), "Cannot read the array length because \"<local3>\" is null");
		w.visit_namespaces(&s("a"), &[s("b")]).unwrap();
		let e = java_try(|| w.visit_metadata(&s("next-intermediary-class"), None)).unwrap_err();
		assert_eq!(msg(e), "Cannot invoke \"String.length()\" because \"str\" is null");
		w.visit_dst_name(MappedElementKind::Field, 0, &s("x")).unwrap();
		let e = java_try(|| w.visit_element_content(MappedElementKind::Field)).unwrap_err();
		assert_eq!(msg(e), "Cannot invoke \"String.length()\" because \"str\" is null");
		assert_eq!(sink.text(), "v1\ta\tb\n# INTERMEDIARY-COUNTER class FIELD\t");
	}

	#[test]
	fn lone_surrogate_encodes_as_question_mark() {
		let sink = Sink::default();
		let mut w = Tiny1FileWriter::new(Box::new(sink.clone()));
		w.visit_namespaces(&JStr::from_utf16(&[0x61, 0xD800]), &[]).unwrap();
		assert_eq!(sink.text(), "v1\ta?\n");
	}
}
