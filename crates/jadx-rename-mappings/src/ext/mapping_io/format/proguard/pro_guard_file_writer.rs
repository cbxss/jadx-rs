// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/proguard/ProGuardFileWriter.java
//! `public final class ProGuardFileWriter implements MappingWriter` (PORTING.md resolved question
//! 19n), checked against the 0.8.0 jar with `javap -c -p` and jshell
//! (`testdata/ProGuardWriterDump.jsh` → `testdata/pro_guard_writer_dump.txt`, JDK 25).
//!
//! The Java `Writer` is the `Box<dyn OutputStream>` of `MappingWriter.create` in the port: every
//! `write(String)` is encoded as UTF-8 (`String.getBytes(UTF_8)`; a lone surrogate becomes `?`).
//! No `null` string can reach `write` here (every written value is null-checked or dereferenced
//! first), so `StringWriter` and `BufferedWriter` behave alike.
//!
//! Faithfully kept quirk: `classContentVisitPending` is never cleared by `visitClass`, so a class
//! without a destination name and without mapped members leaves it set, and the first mapped
//! member of a later class re-emits that later class's header as `src -> src:`.
//!
//! Null arguments Java checks (`Objects.requireNonNull(writer / namespace)`) can't occur: the
//! parameters are non-optional.

use jadx_java::java::exceptions::{
	throw, JavaThrowable, ILLEGAL_ARGUMENT_EXCEPTION, ILLEGAL_STATE_EXCEPTION, INDEX_OUT_OF_BOUNDS_EXCEPTION,
	NULL_POINTER_EXCEPTION, RUNTIME_EXCEPTION, STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION,
};
use jadx_java::java::io::{get_bytes, Charset, OutputStream};
use jadx_java::java::jstr::JStrBuilder;
use jadx_java::java::{JResult, JStr};

use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::mapping_writer::MappingWriter;

pub struct ProGuardFileWriter {
	/// `private final Writer writer`
	writer: Box<dyn OutputStream>,
	/// `private final String dstNamespaceString` (null for the `int` constructors)
	dst_namespace_string: Option<JStr>,
	/// `private int dstNamespace` (initialized to -1)
	dst_namespace: i32,
	cls_src_name: Option<JStr>,
	member_src_name: Option<JStr>,
	member_src_desc: Option<JStr>,
	dst_name: Option<JStr>,
	class_content_visit_pending: bool,
}

impl ProGuardFileWriter {
	/// `public ProGuardFileWriter(Writer writer)`: `this(writer, 0)`.
	pub fn new_writer(writer: Box<dyn OutputStream>) -> ProGuardFileWriter {
		ProGuardFileWriter::new_writer_int(writer, 0)
	}

	/// `public ProGuardFileWriter(Writer writer, int dstNamespace)`.
	///
	/// A negative namespace unwinds `IllegalArgumentException("Namespace must be non-negative,
	/// found " + dstNamespace)`.
	pub fn new_writer_int(writer: Box<dyn OutputStream>, dst_namespace: i32) -> ProGuardFileWriter {
		let w = ProGuardFileWriter {
			writer,
			dst_namespace_string: None,
			dst_namespace,
			cls_src_name: None,
			member_src_name: None,
			member_src_desc: None,
			dst_name: None,
			class_content_visit_pending: false,
		};

		if dst_namespace < 0 {
			throw(JavaThrowable::new(
				&ILLEGAL_ARGUMENT_EXCEPTION,
				format!("Namespace must be non-negative, found {}", dst_namespace),
			));
		}

		w
	}

	/// `public ProGuardFileWriter(Writer writer, String dstNamespace)`: the index is resolved in
	/// `visitNamespaces`.
	pub fn new_writer_string(writer: Box<dyn OutputStream>, dst_namespace: &JStr) -> ProGuardFileWriter {
		ProGuardFileWriter {
			writer,
			dst_namespace_string: Some(dst_namespace.clone()),
			dst_namespace: -1,
			cls_src_name: None,
			member_src_name: None,
			member_src_desc: None,
			dst_name: None,
			class_content_visit_pending: false,
		}
	}

	/// `writer.write(String)`.
	fn write(&mut self, str: &JStr) -> JResult<()> {
		let bytes = get_bytes(str, Charset::UTF_8);
		self.writer.write_byte_arr(&bytes)
	}

	fn write_str(&mut self, str: &str) -> JResult<()> {
		self.write(&JStr::from(str))
	}

	/// `writer.write(int c)` for an ASCII char.
	fn write_char(&mut self, c: u8) -> JResult<()> {
		self.writer.write(c as i32)
	}

	/// `private void writeArrow()`
	fn write_arrow(&mut self) -> JResult<()> {
		self.write_str(" -> ")
	}

	/// `private void writeIndent()`
	fn write_indent(&mut self) -> JResult<()> {
		// This has to be exactly 4 spaces.
		self.write_str("    ")
	}

	/// `private static String toJavaClassName(String name)`: `name.replace('/', '.')`.
	fn to_java_class_name(name: Option<&JStr>) -> JStr {
		let Some(name) = name else {
			throw(JavaThrowable::new(
				&NULL_POINTER_EXCEPTION,
				"Cannot invoke \"String.replace(char, char)\" because \"name\" is null",
			))
		};
		name.replace(&JStr::from("/"), &JStr::from("."))
	}

	/// `private static String toJavaType(String descriptor)`.
	fn to_java_type(descriptor: Option<&JStr>) -> JStr {
		let Some(descriptor) = descriptor else {
			throw(JavaThrowable::new(
				&NULL_POINTER_EXCEPTION,
				"Cannot invoke \"String.length()\" because \"descriptor\" is null",
			))
		};
		let mut result = JStrBuilder::new();
		let mut array_level = 0;
		let len = descriptor.len_utf16() as i32;
		let mut i = 0;

		while i < len {
			match descriptor.char_at(i) {
				0x5B /* '[' */ => array_level += 1,
				0x42 /* 'B' */ => {
					result.append_str("byte");
				}
				0x53 /* 'S' */ => {
					result.append_str("short");
				}
				0x49 /* 'I' */ => {
					result.append_str("int");
				}
				0x4A /* 'J' */ => {
					result.append_str("long");
				}
				0x46 /* 'F' */ => {
					result.append_str("float");
				}
				0x44 /* 'D' */ => {
					result.append_str("double");
				}
				0x43 /* 'C' */ => {
					result.append_str("char");
				}
				0x5A /* 'Z' */ => {
					result.append_str("boolean");
				}
				0x56 /* 'V' */ => {
					result.append_str("void");
				}
				0x4C /* 'L' */ => {
					while i + 1 < len {
						i += 1;
						let c = descriptor.char_at(i);

						if c == b'/' as u16 {
							result.append_char(b'.' as u16);
						} else if c == b';' as u16 {
							break;
						} else {
							result.append_char(c);
						}
					}
				}
				c => {
					let mut msg = JStrBuilder::new();
					msg.append_str("Unknown character in descriptor: ");
					msg.append_char(c);
					throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, msg.build()));
				}
			}
			i += 1;
		}

		while array_level > 0 {
			result.append_str("[]");
			array_level -= 1;
		}

		result.build()
	}

	/// `private List<String> extractArgumentTypes(String desc)`.
	fn extract_argument_types(desc: &JStr) -> Vec<JStr> {
		let mut argument_types = Vec::new();
		let mut i = 1;

		while desc.char_at(i) != b')' as u16 {
			let start = i;

			while desc.char_at(i) == b'[' as u16 {
				i += 1;
			}

			if desc.char_at(i) == b'L' as u16 {
				i = desc.index_of_from(&JStr::from(";"), i) + 1;
			} else {
				i += 1;
			}

			// `String.substring(int, int)`; JDK 25's text for an inverted range (an unterminated
			// `L` makes `i` 0) is "Range [b, e) out of bounds for length n".
			let len = desc.len_utf16() as i32;
			if start > i || i > len {
				throw(JavaThrowable::new(
					&STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION,
					format!("Range [{}, {}) out of bounds for length {}", start, i, len),
				));
			}
			argument_types.push(ProGuardFileWriter::to_java_type(Some(&desc.substring(start, i))));
		}

		argument_types
	}
}

/// `String.join(", ", list)`.
fn join(list: &[JStr]) -> String {
	list.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(", ")
}

impl MappingVisitor for ProGuardFileWriter {
	fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
		if let Some(dst_namespace_string) = self.dst_namespace_string.clone() {
			self.dst_namespace =
				dst_namespaces.iter().position(|ns| *ns == dst_namespace_string).map_or(-1, |i| i as i32);

			if self.dst_namespace == -1 {
				throw(JavaThrowable::new(
					&RUNTIME_EXCEPTION,
					format!("Invalid destination namespace '{}' not in [{}]", dst_namespace_string, join(dst_namespaces)),
				));
			}
		}

		if self.dst_namespace >= dst_namespaces.len() as i32 {
			throw(JavaThrowable::new(
				&INDEX_OUT_OF_BOUNDS_EXCEPTION,
				format!("Namespace {} doesn't exist in [{}]", self.dst_namespace, join(dst_namespaces)),
			));
		}

		Ok(())
	}

	fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
		self.cls_src_name = Some(src_name.clone());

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

	fn visit_dst_name(&mut self, target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()> {
		if self.dst_namespace != namespace {
			return Ok(());
		}

		self.dst_name = Some(name.clone());
		Ok(())
	}

	fn visit_element_content(&mut self, target_kind: MappedElementKind) -> JResult<bool> {
		if target_kind == MappedElementKind::Class {
			if self.dst_name.is_none() {
				self.class_content_visit_pending = true;
				return Ok(true);
			}
		} else if self.dst_name.is_none() {
			return Ok(false);
		} else if self.class_content_visit_pending {
			let member_dst_name = self.dst_name.take();
			self.dst_name = self.cls_src_name.clone();
			self.visit_element_content(MappedElementKind::Class)?;
			self.class_content_visit_pending = false;
			self.dst_name = member_dst_name;
		}

		match target_kind {
			MappedElementKind::Class => {
				let cls_src_name = self.cls_src_name.clone();
				self.write(&ProGuardFileWriter::to_java_class_name(cls_src_name.as_ref()))?;
				let mut dst = JStrBuilder::new();
				dst.append(&ProGuardFileWriter::to_java_class_name(self.dst_name.as_ref()));
				dst.append_str(":");
				self.dst_name = Some(dst.build());
			}
			MappedElementKind::Field => {
				self.write_indent()?;
				let member_src_desc = self.member_src_desc.clone();
				self.write(&ProGuardFileWriter::to_java_type(member_src_desc.as_ref()))?;
				self.write_char(b' ')?;
				// set together with memberSrcDesc, so never null here
				let member_src_name = self.member_src_name.clone().unwrap_or_default();
				self.write(&member_src_name)?;
			}
			MappedElementKind::Method => {
				self.write_indent()?;
				let Some(member_src_desc) = self.member_src_desc.clone() else {
					throw(JavaThrowable::new(
						&NULL_POINTER_EXCEPTION,
						"Cannot invoke \"String.indexOf(int, int)\" because \"this.memberSrcDesc\" is null",
					))
				};
				let ret = member_src_desc.substring_from(member_src_desc.index_of_from(&JStr::from(")"), 1) + 1);
				self.write(&ProGuardFileWriter::to_java_type(Some(&ret)))?;
				self.write_char(b' ')?;
				let member_src_name = self.member_src_name.clone().unwrap_or_default();
				self.write(&member_src_name)?;
				self.write_char(b'(')?;
				let argument_types = ProGuardFileWriter::extract_argument_types(&member_src_desc);

				for (i, arg) in argument_types.iter().enumerate() {
					if i > 0 {
						self.write_char(b',')?;
					}

					self.write(arg)?;
				}

				self.write_char(b')')?;
			}
			_ => throw(JavaThrowable::new(
				&ILLEGAL_STATE_EXCEPTION,
				format!("unexpected invocation for {}", target_kind.name()),
			)),
		}

		self.write_arrow()?;
		// non-null on every path reaching here
		let dst_name = self.dst_name.clone().unwrap_or_default();
		self.write(&dst_name)?;
		self.write_char(b'\n')?;
		self.dst_name = None;
		Ok(target_kind == MappedElementKind::Class)
	}

	fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
		// ignored
		Ok(())
	}
}

impl MappingWriter for ProGuardFileWriter {
	/// `writer.close()`
	fn close(&mut self) -> JResult<()> {
		self.writer.close()
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::util::{EnumSet, JavaEnum};
	use std::cell::RefCell;
	use std::fmt::Write as _;
	use std::rc::Rc;

	use crate::ext::mapping_io::mapping_flag::MappingFlag;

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

	/// jsh: `{ w.visitDstName(kind, 0, "X"); return w.visitElementContent(kind); }`
	fn dst_content(l: &mut String, label: &str, w: &mut ProGuardFileWriter, kind: MappedElementKind) {
		step(l, label, || {
			w.visit_dst_name(kind, 0, &s("X"))?;
			w.visit_element_content(kind)
		})
	}

	const NULL: &str = "null";

	fn flags_text(flags: EnumSet<MappingFlag>) -> String {
		let names: Vec<&str> =
			MappingFlag::VALUES.iter().filter(|f| flags.contains(**f)).map(|f| f.name()).collect();
		format!("[{}]", names.join(", "))
	}

	/// Replays `testdata/ProGuardWriterDump.jsh` and compares with the real mapping-io 0.8.0
	/// output. Null-argument constructor steps (`ctor null writer`, `ctor null writer ns`,
	/// `ctor null ns`) can't be expressed and are copied from the transcript.
	#[test]
	fn matches_mapping_io_transcript() {
		use MappedElementKind::{Class as CLS, Field as FLD, Method as MTH, MethodArg as ARG, MethodVar as VAR};
		let mut log = String::new();
		let l = &mut log;

		// --- scenario 1: full visit pass, default namespace 0
		let sink = Sink::default();
		let mut w = ProGuardFileWriter::new_writer(Box::new(sink.clone()));
		let w = &mut w;
		step(l, "flags", || Ok(flags_text(w.get_flags())));
		step(l, "header", || w.visit_header());
		step(l, "namespaces", || w.visit_namespaces(&s("official"), &[s("named"), s("other")]).map(|_| NULL));
		step(l, "meta", || w.visit_metadata(&s("k"), Some(&s("v"))).map(|_| NULL));
		step(l, "content", || w.visit_content());
		step(l, "class a", || w.visit_class(&s("a")));
		step(l, "dst cls 1", || w.visit_dst_name(CLS, 1, &s("ignored/Other")).map(|_| NULL));
		step(l, "dst cls 0", || w.visit_dst_name(CLS, 0, &s("net/example/Foo")).map(|_| NULL));
		step(l, "dstdesc", || w.visit_dst_desc(CLS, 0, &s("Lx;")).map(|_| NULL));
		step(l, "content cls", || w.visit_element_content(CLS));
		step(l, "comment", || w.visit_comment(CLS, &s("doc")).map(|_| NULL));
		step(l, "field b", || w.visit_field(&s("b"), Some(&s("[[Ljava/lang/String;"))));
		step(l, "dst fld 0", || w.visit_dst_name(FLD, 0, &s("names")).map(|_| NULL));
		step(l, "content fld", || w.visit_element_content(FLD));
		step(l, "field c nodesc", || w.visit_field(&s("c"), None));
		step(l, "field d nodst", || w.visit_field(&s("d"), Some(&s("J"))));
		step(l, "content fld nodst", || w.visit_element_content(FLD));
		step(l, "method e", || w.visit_method(&s("e"), Some(&s("(BSIJFDCZ[I[[La/b;Lx;)[J"))));
		step(l, "dst mth 0", || w.visit_dst_name(MTH, 0, &s("doIt")).map(|_| NULL));
		step(l, "content mth", || w.visit_element_content(MTH));
		step(l, "arg", || w.visit_method_arg(0, 1, Some(&s("p"))));
		step(l, "var", || w.visit_method_var(0, 1, 2, 3, Some(&s("v"))));
		step(l, "method f", || w.visit_method(&s("<init>"), Some(&s("()V"))));
		step(l, "dst mth f", || w.visit_dst_name(MTH, 0, &s("<init>")).map(|_| NULL));
		step(l, "content mth f", || w.visit_element_content(MTH));
		step(l, "method g nodesc", || w.visit_method(&s("g"), None));
		step(l, "class x nodst", || w.visit_class(&s("x/Y$Z")));
		step(l, "content cls nodst", || w.visit_element_content(CLS));
		step(l, "field h", || w.visit_field(&s("h"), Some(&s("Z"))));
		step(l, "dst fld h", || w.visit_dst_name(FLD, 0, &s("flag")).map(|_| NULL));
		step(l, "content fld h", || w.visit_element_content(FLD));
		step(l, "method i", || w.visit_method(&s("i"), Some(&s("(Ljava/util/List;)V"))));
		step(l, "dst mth i", || w.visit_dst_name(MTH, 0, &s("run")).map(|_| NULL));
		step(l, "content mth i", || w.visit_element_content(MTH));
		step(l, "class q nodst", || w.visit_class(&s("q")));
		step(l, "content cls q", || w.visit_element_content(CLS));
		step(l, "field r nodst", || w.visit_field(&s("r"), Some(&s("I"))));
		step(l, "content fld r", || w.visit_element_content(FLD));
		step(l, "class s", || w.visit_class(&s("s")));
		step(l, "dst cls s", || w.visit_dst_name(CLS, 0, &s("pkg/S")).map(|_| NULL));
		step(l, "content cls s", || w.visit_element_content(CLS));
		step(l, "field t", || w.visit_field(&s("t"), Some(&s("C"))));
		step(l, "dst fld t", || w.visit_dst_name(FLD, 0, &s("ch")).map(|_| NULL));
		step(l, "content fld t", || w.visit_element_content(FLD));
		step(l, "class u", || w.visit_class(&s("y\u{e9}\u{1F600}")));
		step(l, "dst cls u", || w.visit_dst_name(CLS, 0, &s("\u{4e2d}/Y")).map(|_| NULL));
		step(l, "content cls u", || w.visit_element_content(CLS));
		assert!(!*sink.closed.borrow());
		step(l, "end", || w.visit_end());
		assert!(*sink.closed.borrow());
		write!(l, "OUTPUT:\n{}END\n", sink.text()).unwrap();

		// --- scenario 2: constructors and namespaces
		step(l, "ctor neg", || {
			ProGuardFileWriter::new_writer_int(Box::new(Sink::default()), -1);
			Ok(NULL)
		});
		l.push_str("ctor null writer !! java.lang.NullPointerException: writer cannot be null\n");
		l.push_str("ctor null writer ns !! java.lang.NullPointerException: writer cannot be null\n");
		l.push_str("ctor null ns !! java.lang.NullPointerException: namespace cannot be null\n");
		let sink3 = Sink::default();
		let mut w3 = ProGuardFileWriter::new_writer_string(Box::new(sink3.clone()), &s("b"));
		let w3 = &mut w3;
		step(l, "ns string missing", || w3.visit_namespaces(&s("src"), &[s("a"), s("c")]).map(|_| NULL));
		step(l, "ns string found", || w3.visit_namespaces(&s("src"), &[s("a"), s("b")]).map(|_| NULL));
		step(l, "class m", || w3.visit_class(&s("m")));
		step(l, "dst m 0", || w3.visit_dst_name(CLS, 0, &s("A")).map(|_| NULL));
		step(l, "dst m 1", || w3.visit_dst_name(CLS, 1, &s("B")).map(|_| NULL));
		step(l, "content m", || w3.visit_element_content(CLS));
		step(l, "close", || w3.close().map(|_| NULL));
		write!(l, "OUTPUT:\n{}END\n", sink3.text()).unwrap();
		let mut w4 = ProGuardFileWriter::new_writer_int(Box::new(Sink::default()), 2);
		let w4 = &mut w4;
		step(l, "ns int oob", || w4.visit_namespaces(&s("src"), &[s("a"), s("b")]).map(|_| NULL));
		step(l, "ns int ok", || w4.visit_namespaces(&s("src"), &[s("a"), s("b"), s("c")]).map(|_| NULL));
		step(l, "ns int empty", || {
			ProGuardFileWriter::new_writer(Box::new(Sink::default())).visit_namespaces(&s("src"), &[]).map(|_| NULL)
		});
		step(l, "ns string empty", || {
			ProGuardFileWriter::new_writer_string(Box::new(Sink::default()), &s("x"))
				.visit_namespaces(&s("src"), &[])
				.map(|_| NULL)
		});

		// --- scenario 3: error paths
		let sink2 = Sink::default();
		let mut w2 = ProGuardFileWriter::new_writer(Box::new(sink2.clone()));
		let w2 = &mut w2;
		dst_content(l, "cls before class", w2, CLS);
		dst_content(l, "fld before field", w2, FLD);
		dst_content(l, "mth before method", w2, MTH);
		step(l, "class k", || w2.visit_class(&s("k")));
		for (label, desc) in [
			("fld bad char", "Q"),
			("fld empty desc", ""),
			("fld unterminated", "La/b"),
			("fld L only", "L"),
			("fld trailing", "IJ"),
		] {
			w2.visit_field(&s("f"), Some(&s(desc))).unwrap();
			dst_content(l, label, w2, FLD);
		}
		for (label, desc) in [
			("mth no paren", "V"),
			("mth no close", "(I"),
			("mth empty", ""),
			("mth unterminated arg", "(La/b)V"),
			("mth bad arg", "(Q)V"),
			("mth bad ret", "()Q"),
			("mth arr no elem", "([)V"),
			("mth paren in ret", "(I)(V"),
		] {
			w2.visit_method(&s("m"), Some(&s(desc))).unwrap();
			dst_content(l, label, w2, MTH);
		}
		step(l, "arg nodst", || w2.visit_element_content(ARG));
		step(l, "arg dst", || {
			w2.visit_dst_name(ARG, 0, &s("z"))?;
			w2.visit_element_content(ARG)
		});
		step(l, "var after arg", || w2.visit_element_content(VAR));
		step(l, "cls after error", || w2.visit_element_content(CLS));
		step(l, "class n", || w2.visit_class(&s("n")));
		step(l, "content n pending", || w2.visit_element_content(CLS));
		step(l, "arg dst pending", || {
			w2.visit_dst_name(ARG, 0, &s("z"))?;
			w2.visit_element_content(ARG)
		});
		step(l, "end2", || w2.visit_end());
		write!(l, "OUTPUT:\n{}END\n", sink2.text()).unwrap();

		// --- scenario 4: null class name in pending replay
		let sink5 = Sink::default();
		let mut w5 = ProGuardFileWriter::new_writer(Box::new(sink5.clone()));
		let w5 = &mut w5;
		step(l, "cls nodst noclass", || w5.visit_element_content(CLS));
		step(l, "fld replay null cls", || {
			w5.visit_field(&s("f"), Some(&s("I")))?;
			w5.visit_dst_name(FLD, 0, &s("X"))?;
			w5.visit_element_content(FLD)
		});
		write!(l, "OUTPUT:\n{}END\n", sink5.text()).unwrap();

		assert_eq!(log, include_str!("testdata/pro_guard_writer_dump.txt"));
	}

	#[test]
	fn lone_surrogate_encodes_as_question_mark() {
		let sink = Sink::default();
		let mut w = ProGuardFileWriter::new_writer(Box::new(sink.clone()));
		w.visit_class(&JStr::from_utf16(&[0x61, 0xD800])).unwrap();
		w.visit_dst_name(MappedElementKind::Class, 0, &s("b")).unwrap();
		w.visit_element_content(MappedElementKind::Class).unwrap();
		assert_eq!(sink.text(), "a? -> b:\n");
	}
}
