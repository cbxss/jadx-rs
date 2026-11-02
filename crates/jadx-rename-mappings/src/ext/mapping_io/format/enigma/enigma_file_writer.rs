// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/enigma/EnigmaFileWriter.java
//! `public final class EnigmaFileWriter extends EnigmaWriterBase` (PORTING.md resolved question
//! 19n): the single-file Enigma writer.
//!
//! Subclass mechanics (PORTING.md resolved question 5): the writer is an [`EnigmaWriterBase`]
//! of kind [`EnigmaWriterBaseKind::EnigmaFileWriter`]. This file holds the constructor and the
//! body of the one real override, `visitClassContent()`; the base's `visit_element_content`
//! dispatches to [`EnigmaFileWriter::visit_class_content`] for this kind. Every other public
//! method in the class file (`close`, `getFlags`, `visitHeader`, `visitNamespaces`, `visitClass`,
//! `visitField`, `visitMethod`, `visitMethodArg`, `visitMethodVar`, `visitDstName`,
//! `visitComment`) is a compiler-generated bridge to the package-private base's implementation,
//! so it lives only in the base file.

use jadx_java::java::io::OutputStream;
use jadx_java::java::JResult;

use crate::ext::mapping_io::format::enigma::enigma_writer_base::{EnigmaWriterBase, EnigmaWriterBaseKind};

/// Java `EnigmaFileWriter`: no fields of its own (the kind variant carries no data).
pub struct EnigmaFileWriter;

impl EnigmaFileWriter {
	/// Java `public EnigmaFileWriter(Writer writer) throws IOException { super(writer); }`.
	pub fn new(writer: Box<dyn OutputStream>) -> JResult<EnigmaWriterBase> {
		EnigmaWriterBase::new_kind(EnigmaWriterBaseKind::EnigmaFileWriter, Some(writer))
	}

	/// Java `@Override void visitClassContent() throws IOException {
	/// writeMismatchedOrMissingClasses(); }`.
	pub(crate) fn visit_class_content(this: &mut EnigmaWriterBase) -> JResult<()> {
		this.write_mismatched_or_missing_classes()
	}
}

#[cfg(test)]
mod tests {
	//! `testdata/enigma_file_writer/EnigmaFileWriterDump.jsh` drives the real mapping-io 0.8.0
	//! `new EnigmaFileWriter(new StringWriter())` (wrapped to record `close()`) with the same visit
	//! calls as [`transcript`] and writes the return values and text to
	//! `testdata/enigma_file_writer/expected.txt`.

	use std::cell::RefCell;
	use std::fmt::Write as _;
	use std::rc::Rc;

	use jadx_java::java::io::OutputStream;
	use jadx_java::java::{JResult, JStr};

	use super::*;
	use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
	use crate::ext::mapping_io::mapping_flag::MappingFlag;
	use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
	use crate::ext::mapping_io::mapping_writer::MappingWriter;

	const EXPECTED: &str = include_str!("testdata/enigma_file_writer/expected.txt");

	/// `StringWriter` stand-in that also records `close()`.
	#[derive(Clone, Default)]
	struct SharedSink {
		buf: Rc<RefCell<Vec<u8>>>,
		closed: Rc<RefCell<bool>>,
	}

	impl OutputStream for SharedSink {
		fn write(&mut self, b: i32) -> JResult<()> {
			self.buf.borrow_mut().push(b as u8);
			Ok(())
		}

		fn close(&mut self) -> JResult<()> {
			*self.closed.borrow_mut() = true;
			Ok(())
		}
	}

	impl SharedSink {
		fn text(&self) -> String {
			String::from_utf8(self.buf.borrow().clone()).unwrap()
		}
	}

	fn s(v: &str) -> JStr {
		JStr::from(v)
	}

	/// `Set.toString()` of `getFlags()` (enum constant names, declaration order).
	fn flags_string(w: &EnigmaWriterBase) -> String {
		let names: Vec<&str> = w
			.get_flags()
			.iter()
			.map(|f| match f {
				MappingFlag::NeedsElementUniqueness => "NEEDS_ELEMENT_UNIQUENESS",
				MappingFlag::NeedsSrcFieldDesc => "NEEDS_SRC_FIELD_DESC",
				MappingFlag::NeedsSrcMethodDesc => "NEEDS_SRC_METHOD_DESC",
				other => panic!("unexpected flag {:?}", other),
			})
			.collect();
		format!("[{}]", names.join(", "))
	}

	fn cls(w: &mut EnigmaWriterBase, o: &mut String, src: &str, dst: Option<&str>) {
		writeln!(o, "class {}", w.visit_class(&s(src)).unwrap()).unwrap();
		if let Some(dst) = dst {
			w.visit_dst_name(MappedElementKind::Class, 0, &s(dst)).unwrap();
		}
		writeln!(o, "content {}", w.visit_element_content(MappedElementKind::Class).unwrap()).unwrap();
	}

	/// Mirrors `EnigmaFileWriterDump.jsh` call for call.
	fn transcript() -> String {
		use MappedElementKind::*;
		let mut o = String::new();
		let sink = SharedSink::default();
		let mut w = EnigmaFileWriter::new(Box::new(sink.clone())).unwrap();

		writeln!(o, "flags {}", flags_string(&w)).unwrap();
		writeln!(o, "header {}", w.visit_header().unwrap()).unwrap();
		w.visit_namespaces(&s("a"), &[s("b"), s("c")]).unwrap();
		writeln!(o, "content {}", w.visit_content().unwrap()).unwrap();

		// class with a dst name; namespace 1 is ignored; comment with escapes and blank lines
		writeln!(o, "class {}", w.visit_class(&s("a/B")).unwrap()).unwrap();
		w.visit_dst_name(Class, 0, &s("x/Foo")).unwrap();
		w.visit_dst_name(Class, 1, &s("ignored")).unwrap();
		writeln!(o, "content {}", w.visit_element_content(Class).unwrap()).unwrap();
		w.visit_comment(Class, &s("line1\nli\\ne2\ttab\r\0end\n\nlast")).unwrap();

		writeln!(o, "field {}", w.visit_field(&s("f"), Some(&s("I"))).unwrap()).unwrap();
		w.visit_dst_name(Field, 0, &s("count")).unwrap();
		writeln!(o, "content {}", w.visit_element_content(Field).unwrap()).unwrap();
		// empty comment writes nothing
		w.visit_comment(Field, &s("")).unwrap();
		// missing descriptors skip the member
		writeln!(o, "field {}", w.visit_field(&s("g"), None).unwrap()).unwrap();
		writeln!(o, "method {}", w.visit_method(&s("m"), None).unwrap()).unwrap();

		writeln!(o, "method {}", w.visit_method(&s("m"), Some(&s("()V"))).unwrap()).unwrap();
		writeln!(o, "content {}", w.visit_element_content(Method).unwrap()).unwrap();
		writeln!(o, "arg {}", w.visit_method_arg(0, 1, None).unwrap()).unwrap();
		w.visit_dst_name(MethodArg, 0, &s("p")).unwrap();
		writeln!(o, "content {}", w.visit_element_content(MethodArg).unwrap()).unwrap();
		w.visit_comment(MethodArg, &s("arg c")).unwrap();
		writeln!(o, "arg {}", w.visit_method_arg(1, 2, Some(&s("q"))).unwrap()).unwrap();
		writeln!(o, "content {}", w.visit_element_content(MethodArg).unwrap()).unwrap();
		// locals are not supported
		writeln!(o, "var {}", w.visit_method_var(0, 3, 0, 5, Some(&s("v"))).unwrap()).unwrap();

		// inner class whose outer classes were never visited
		cls(&mut w, &mut o, "c/D$E$F", Some("y/Outer$Mid$Leaf"));
		// sibling inner class, dst name with different nesting
		cls(&mut w, &mut o, "c/D$E$G", Some("zz/Other"));
		// dst equal to src
		cls(&mut w, &mut o, "c/D$H", Some("c/D$H"));
		// no dst name
		cls(&mut w, &mut o, "c/D$I", None);
		// dst with shallower nesting
		cls(&mut w, &mut o, "p/Q$R$S", Some("p/Q$T"));
		w.visit_comment(Class, &s("trailing\n")).unwrap();
		// '$' edge cases (leading/trailing '$', '$' before '/')
		cls(&mut w, &mut o, "$Lead$", Some("A$B$"));
		cls(&mut w, &mut o, "a/b$/c$d", Some("n/m$o"));

		writeln!(o, "closedBeforeEnd {}", *sink.closed.borrow()).unwrap();
		writeln!(o, "end {}", w.visit_end().unwrap()).unwrap();
		writeln!(o, "closedAfterEnd {}", *sink.closed.borrow()).unwrap();
		write!(o, "--- text\n{}<EOF>\n", sink.text()).unwrap();

		// close() without any visits
		let sink2 = SharedSink::default();
		let mut w2 = EnigmaFileWriter::new(Box::new(sink2.clone())).unwrap();
		MappingWriter::close(&mut w2).unwrap();
		write!(o, "--- close\nclosed {}\ntext [{}]\n", *sink2.closed.borrow(), sink2.text()).unwrap();

		o
	}

	#[test]
	fn matches_real_library() {
		assert_eq!(transcript(), EXPECTED);
	}
}
