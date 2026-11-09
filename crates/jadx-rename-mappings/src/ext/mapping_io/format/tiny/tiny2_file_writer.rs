// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/tiny/Tiny2FileWriter.java
//! `public final class Tiny2FileWriter implements MappingWriter` (PORTING.md resolved question
//! 19n). Reference: the 0.8.0 jar (`javap -c -p`, decompiled with the Java reference jadx);
//! output bytes and exception texts checked with jshell (`format/testdata/Tiny2FileWriterDump.jsh`).
//!
//! Java's `java.io.Writer` sink is a byte `OutputStream` here (see `mapping_writer.rs`): the
//! text is encoded as UTF-8 the way `Files.newBufferedWriter`'s `StreamEncoder` does it (a high
//! surrogate at the end of a write waits for the next one; an unpaired surrogate unwinds
//! `MalformedInputException("Input length = 1")` after the valid prefix was written). Divergence:
//! without the 8192-char `BufferedWriter` buffer the malformed error surfaces at the offending
//! write rather than at the next buffer flush / `close`.

use jadx_java::java::exceptions::{
	throw, JavaThrowable, ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION, MALFORMED_INPUT_EXCEPTION, NULL_POINTER_EXCEPTION,
};
use jadx_java::java::io::OutputStream;
use jadx_java::java::util::EnumSet;
use jadx_java::java::{JResult, JStr};

use crate::ext::mapping_io::format::tiny::tiny2_util::{self, EscapeSink, ESCAPED_NAMES_PROPERTY};
use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::mapping_writer::MappingWriter;

/// `private static final Set<MappingFlag> flags = EnumSet.of(NEEDS_HEADER_METADATA,
/// NEEDS_METADATA_UNIQUENESS, NEEDS_ELEMENT_UNIQUENESS, NEEDS_SRC_FIELD_DESC, NEEDS_SRC_METHOD_DESC)`.
fn flags() -> EnumSet<MappingFlag> {
	let mut s = EnumSet::none_of();
	s.add(MappingFlag::NeedsHeaderMetadata);
	s.add(MappingFlag::NeedsMetadataUniqueness);
	s.add(MappingFlag::NeedsElementUniqueness);
	s.add(MappingFlag::NeedsSrcFieldDesc);
	s.add(MappingFlag::NeedsSrcMethodDesc);
	s
}

/// The `java.io.Writer` field: strict UTF-8 over the byte stream.
struct Utf8Writer {
	out: Box<dyn OutputStream>,
	/// `StreamEncoder` leftover char: a high surrogate ending the previous write.
	pending_high: Option<u16>,
}

fn is_high(c: u16) -> bool {
	(0xD800..0xDC00).contains(&c)
}

fn is_low(c: u16) -> bool {
	(0xDC00..0xE000).contains(&c)
}

fn malformed() -> JavaThrowable {
	JavaThrowable::new(&MALFORMED_INPUT_EXCEPTION, "Input length = 1")
}

fn push_code_point(buf: &mut Vec<i8>, cp: u32) {
	if cp < 0x80 {
		buf.push(cp as u8 as i8);
	} else if cp < 0x800 {
		buf.push((0xC0 | (cp >> 6)) as u8 as i8);
		buf.push((0x80 | (cp & 0x3F)) as u8 as i8);
	} else if cp < 0x10000 {
		buf.push((0xE0 | (cp >> 12)) as u8 as i8);
		buf.push((0x80 | ((cp >> 6) & 0x3F)) as u8 as i8);
		buf.push((0x80 | (cp & 0x3F)) as u8 as i8);
	} else {
		buf.push((0xF0 | (cp >> 18)) as u8 as i8);
		buf.push((0x80 | ((cp >> 12) & 0x3F)) as u8 as i8);
		buf.push((0x80 | ((cp >> 6) & 0x3F)) as u8 as i8);
		buf.push((0x80 | (cp & 0x3F)) as u8 as i8);
	}
}

fn pair(high: u16, low: u16) -> u32 {
	0x10000 + (((high as u32) - 0xD800) << 10) + ((low as u32) - 0xDC00)
}

impl Utf8Writer {
	fn write_units_impl(&mut self, units: &[u16]) -> JResult<()> {
		let mut buf: Vec<i8> = Vec::with_capacity(units.len());
		let mut i = 0;
		let mut err = None;

		if let Some(high) = self.pending_high.take() {
			match units.first() {
				None => {
					self.pending_high = Some(high);
					return Ok(());
				}
				Some(&low) if is_low(low) => {
					push_code_point(&mut buf, pair(high, low));
					i = 1;
				}
				Some(_) => err = Some(malformed()),
			}
		}

		while err.is_none() && i < units.len() {
			let c = units[i];
			if is_high(c) {
				if i + 1 == units.len() {
					self.pending_high = Some(c);
					i += 1;
				} else if is_low(units[i + 1]) {
					push_code_point(&mut buf, pair(c, units[i + 1]));
					i += 2;
				} else {
					err = Some(malformed());
				}
			} else if is_low(c) {
				err = Some(malformed());
			} else {
				push_code_point(&mut buf, c as u32);
				i += 1;
			}
		}

		if !buf.is_empty() {
			self.out.write_byte_arr(&buf)?;
		}
		match err {
			Some(e) => Err(e),
			None => Ok(()),
		}
	}

	/// `Writer.write(String)`.
	fn write_str(&mut self, s: &JStr) -> JResult<()> {
		self.write_units_impl(&s.as_utf16())
	}

	/// `Writer.close()`: the encoder is flushed (a leftover high surrogate is malformed), then
	/// the stream is closed.
	fn close(&mut self) -> JResult<()> {
		if self.pending_high.take().is_some() {
			return Err(malformed());
		}
		self.out.close()
	}
}

impl EscapeSink for Utf8Writer {
	fn write_units(&mut self, units: &[u16]) -> JResult<()> {
		self.write_units_impl(units)
	}

	fn write_char(&mut self, c: u16) -> JResult<()> {
		self.write_units_impl(&[c])
	}
}

pub struct Tiny2FileWriter {
	writer: Utf8Writer,
	escape_names: bool,
	wrote_escaped_names_property: bool,
	dst_names: Option<Vec<Option<JStr>>>,
}

impl Tiny2FileWriter {
	/// `public Tiny2FileWriter(Writer writer, boolean escapeNames)`.
	pub fn new(writer: Box<dyn OutputStream>, escape_names: bool) -> Tiny2FileWriter {
		Tiny2FileWriter {
			writer: Utf8Writer { out: writer, pending_high: None },
			escape_names,
			wrote_escaped_names_property: false,
			dst_names: None,
		}
	}

	fn write(&mut self, str: &JStr) -> JResult<()> {
		self.writer.write_str(str)
	}

	fn write_s(&mut self, str: &str) -> JResult<()> {
		self.write(&JStr::from(str))
	}

	/// `write(int i)`: `write(Integer.toString(i))`.
	fn write_int(&mut self, i: i32) -> JResult<()> {
		self.write(&JStr::from(i.to_string()))
	}

	fn write_escaped(&mut self, str: &JStr) -> JResult<()> {
		tiny2_util::write_escaped(str, &mut self.writer)
	}

	fn write_name(&mut self, str: &JStr) -> JResult<()> {
		if self.escape_names {
			self.write_escaped(str)
		} else {
			self.write(str)
		}
	}

	fn write_ln(&mut self) -> JResult<()> {
		self.writer.write_char(b'\n' as u16)
	}

	fn write_tab(&mut self) -> JResult<()> {
		self.writer.write_char(b'\t' as u16)
	}

	fn write_tabs(&mut self, count: i32) -> JResult<()> {
		for _ in 0..count {
			self.writer.write_char(b'\t' as u16)?;
		}
		Ok(())
	}
}

impl MappingWriter for Tiny2FileWriter {
	fn close(&mut self) -> JResult<()> {
		self.writer.close()
	}
}

impl MappingVisitor for Tiny2FileWriter {
	fn get_flags(&self) -> EnumSet<MappingFlag> {
		flags()
	}

	fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
		self.dst_names = Some(vec![None; dst_namespaces.len()]);

		self.write_s("tiny\t2\t0\t")?;
		self.write(src_namespace)?;

		for dst_namespace in dst_namespaces {
			self.write_tab()?;
			self.write(dst_namespace)?;
		}

		self.write_ln()
	}

	fn visit_metadata(&mut self, key: &JStr, value: Option<&JStr>) -> JResult<()> {
		if *key == *ESCAPED_NAMES_PROPERTY {
			self.escape_names = true;
			self.wrote_escaped_names_property = true;
		} else if *key == "migrationmap:order" {
			return Ok(());
		}

		self.write_tab()?;
		self.write(key)?;

		if let Some(value) = value {
			self.write_tab()?;
			self.write(value)?;
		}

		self.write_ln()
	}

	fn visit_content(&mut self) -> JResult<bool> {
		if self.escape_names && !self.wrote_escaped_names_property {
			self.write_s("\t")?;
			self.write(&ESCAPED_NAMES_PROPERTY)?;
			self.write_ln()?;
		}

		Ok(true)
	}

	fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
		self.write_s("c\t")?;
		self.write_name(src_name)?;

		Ok(true)
	}

	fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		let Some(src_desc) = src_desc else {
			return Ok(false);
		};

		self.write_s("\tf\t")?;
		self.write_name(src_desc)?;
		self.write_tab()?;
		self.write_name(src_name)?;

		Ok(true)
	}

	fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		let Some(src_desc) = src_desc else {
			return Ok(false);
		};

		self.write_s("\tm\t")?;
		self.write_name(src_desc)?;
		self.write_tab()?;
		self.write_name(src_name)?;

		Ok(true)
	}

	fn visit_method_arg(&mut self, _arg_position: i32, lv_index: i32, src_name: Option<&JStr>) -> JResult<bool> {
		self.write_s("\t\tp\t")?;
		self.write_int(lv_index)?;
		self.write_tab()?;
		if let Some(src_name) = src_name {
			self.write_name(src_name)?;
		}

		Ok(true)
	}

	fn visit_method_var(
		&mut self,
		lvt_row_index: i32,
		lv_index: i32,
		start_op_idx: i32,
		_end_op_idx: i32,
		src_name: Option<&JStr>,
	) -> JResult<bool> {
		self.write_s("\t\tv\t")?;
		self.write_int(lv_index)?;
		self.write_tab()?;
		self.write_int(start_op_idx)?;
		self.write_tab()?;
		self.write_int(lvt_row_index.max(-1))?;
		self.write_tab()?;
		if let Some(src_name) = src_name {
			self.write_name(src_name)?;
		}

		Ok(true)
	}

	/// `MappingWriter.visitEnd()` default: `close(); return true;`.
	fn visit_end(&mut self) -> JResult<bool> {
		MappingWriter::close(self)?;
		Ok(true)
	}

	fn visit_dst_name(&mut self, _target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()> {
		// `dstNames[namespace] = name;`
		let Some(dst_names) = self.dst_names.as_mut() else {
			throw(JavaThrowable::new(
				&NULL_POINTER_EXCEPTION,
				"Cannot store to object array because \"this.dstNames\" is null",
			));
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

	fn visit_element_content(&mut self, _target_kind: MappedElementKind) -> JResult<bool> {
		// `for (String dstName : dstNames)`: javac copies the array into a local first.
		let Some(dst_names) = self.dst_names.take() else {
			throw(JavaThrowable::new(
				&NULL_POINTER_EXCEPTION,
				"Cannot read the array length because \"<local2>\" is null",
			));
		};
		let mut result = Ok(());
		for dst_name in &dst_names {
			result = self.write_tab();
			if result.is_ok() {
				if let Some(dst_name) = dst_name {
					result = self.write_name(dst_name);
				}
			}
			if result.is_err() {
				break;
			}
		}
		self.dst_names = Some(dst_names);
		result?;
		self.write_ln()?;

		// `Arrays.fill(dstNames, null);`
		if let Some(dst_names) = self.dst_names.as_mut() {
			dst_names.iter_mut().for_each(|n| *n = None);
		}

		Ok(true)
	}

	fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
		self.write_tabs(target_kind.level())?;
		self.write_s("\tc\t")?;
		self.write_escaped(comment)?;
		self.write_ln()
	}
}

#[cfg(test)]
mod tests {
	//! Expected outputs were produced by the real mapping-io 0.8.0 jar:
	//! `format/testdata/Tiny2FileWriterDump.jsh` drives `MappingWriter.create(Path, TINY_2_FILE)`
	//! (= `new Tiny2FileWriter(Files.newBufferedWriter(path), false)`) with the visit sequence
	//! mirrored by [`drive`] and wrote `tiny2_file_writer_plain.tiny` /
	//! `tiny2_file_writer_escaped.tiny`. The exception texts were printed by jshell against
	//! the same jar.

	use std::cell::RefCell;
	use std::rc::Rc;

	use jadx_java::java::exceptions::{java_try, IO_EXCEPTION};

	use super::*;

	const EXPECTED_PLAIN: &[u8] = include_bytes!("../testdata/tiny2_file_writer_plain.tiny");
	const EXPECTED_ESCAPED: &[u8] = include_bytes!("../testdata/tiny2_file_writer_escaped.tiny");

	#[derive(Default)]
	struct Sink {
		bytes: Vec<u8>,
		closed: bool,
	}

	#[derive(Clone, Default)]
	struct SharedSink(Rc<RefCell<Sink>>);

	impl OutputStream for SharedSink {
		fn write(&mut self, b: i32) -> JResult<()> {
			self.0.borrow_mut().bytes.push(b as u8);
			Ok(())
		}

		fn close(&mut self) -> JResult<()> {
			self.0.borrow_mut().closed = true;
			Ok(())
		}
	}

	fn new_writer(escape_names: bool) -> (Tiny2FileWriter, SharedSink) {
		let sink = SharedSink::default();
		(Tiny2FileWriter::new(Box::new(sink.clone()), escape_names), sink)
	}

	fn s(v: &str) -> JStr {
		JStr::from(v)
	}

	fn u16s(v: &[u16]) -> JStr {
		JStr::from_utf16(v)
	}

	fn msg(e: &JavaThrowable) -> Option<String> {
		e.get_message().map(|m| m.to_string())
	}

	/// The visit sequence of `drive` in `Tiny2FileWriterDump.jsh`.
	fn drive(w: &mut dyn MappingVisitor, escaped_meta: bool) -> JResult<Vec<String>> {
		use MappedElementKind::*;
		let mut log = Vec::new();
		if w.visit_header()? {
			w.visit_namespaces(&s("official"), &[s("intermediary"), s("named")])?;
			w.visit_metadata(&s("migrationmap:order"), Some(&s("5")))?;
			if escaped_meta {
				w.visit_metadata(&s("escaped-names"), None)?;
			}
			w.visit_metadata(&s("some-key"), Some(&s("some\tvalue")))?;
			w.visit_metadata(&s("flag"), None)?;
		}
		if w.visit_content()? {
			if w.visit_class(&s("a"))? {
				w.visit_dst_name(Class, 0, &s("net/C_1"))?;
				let foo: Vec<u16> = "pkg/Foo\u{e9}\u{1F600}".encode_utf16().collect();
				w.visit_dst_name(Class, 1, &u16s(&foo))?;
				if w.visit_element_content(Class)? {
					w.visit_comment(Class, &s("line1\nline2\t\\x\r\0end"))?;
					if w.visit_field(&s("b"), Some(&s("I")))? {
						w.visit_dst_name(Field, 1, &s("count\tx"))?;
						if w.visit_element_content(Field)? {
							w.visit_comment(Field, &s("field comment"))?;
						}
					}
					log.push(format!("field no desc: {}", w.visit_field(&s("nodesc"), None)?));
					if w.visit_method(&s("c"), Some(&s("(ILjava/lang/String;)V")))? {
						w.visit_dst_name(Method, 0, &s("method_1"))?;
						w.visit_dst_name(Method, 1, &s("run"))?;
						if w.visit_element_content(Method)? {
							w.visit_comment(Method, &s("m"))?;
							if w.visit_method_arg(0, 1, Some(&s("x")))? {
								w.visit_dst_name(MethodArg, 1, &s("first"))?;
								if w.visit_element_content(MethodArg)? {
									w.visit_comment(MethodArg, &s("arg\\c"))?;
								}
							}
							if w.visit_method_arg(1, 2, None)? {
								w.visit_element_content(MethodArg)?;
							}
							if w.visit_method_var(-5, 3, 4, 10, None)? {
								w.visit_dst_name(MethodVar, 0, &s("v\n"))?;
								if w.visit_element_content(MethodVar)? {
									w.visit_comment(MethodVar, &s("var"))?;
								}
							}
							if w.visit_method_var(7, 4, 0, -1, Some(&s("local")))? {
								w.visit_element_content(MethodVar)?;
							}
						}
					}
					log.push(format!("method no desc: {}", w.visit_method(&s("nodesc"), None)?));
				}
			}
			if w.visit_class(&s("b\\c"))? {
				w.visit_element_content(Class)?;
			}
		}
		log.push(format!("end: {}", w.visit_end()?));
		Ok(log)
	}

	const EXPECTED_LOG: [&str; 3] = ["field no desc: false", "method no desc: false", "end: true"];

	#[test]
	fn plain_output_matches_real_library() {
		let (mut w, sink) = new_writer(false);
		let log = drive(&mut w, false).unwrap();
		assert_eq!(log, EXPECTED_LOG);
		let sink = sink.0.borrow();
		assert!(sink.closed);
		assert_eq!(String::from_utf8_lossy(&sink.bytes), String::from_utf8_lossy(EXPECTED_PLAIN));
		assert_eq!(sink.bytes, EXPECTED_PLAIN);
	}

	#[test]
	fn escaped_names_metadata_output_matches_real_library() {
		let (mut w, sink) = new_writer(false);
		let log = drive(&mut w, true).unwrap();
		assert_eq!(log, EXPECTED_LOG);
		let sink = sink.0.borrow();
		assert!(sink.closed);
		assert_eq!(String::from_utf8_lossy(&sink.bytes), String::from_utf8_lossy(EXPECTED_ESCAPED));
		assert_eq!(sink.bytes, EXPECTED_ESCAPED);
	}

	/// `new Tiny2FileWriter(w, true)` without the metadata entry: `visitContent` writes the
	/// `escaped-names` property itself.
	#[test]
	fn escape_names_constructor_writes_property_in_visit_content() {
		let (mut w, sink) = new_writer(true);
		w.visit_namespaces(&s("a"), &[s("b")]).unwrap();
		w.visit_metadata(&s("k"), Some(&s("v"))).unwrap();
		assert!(w.visit_content().unwrap());
		assert!(w.visit_class(&s("x\ty")).unwrap());
		w.visit_dst_name(MappedElementKind::Class, 0, &s("z\\")).unwrap();
		assert!(w.visit_element_content(MappedElementKind::Class).unwrap());
		assert!(w.visit_end().unwrap());
		assert_eq!(
			String::from_utf8(sink.0.borrow().bytes.clone()).unwrap(),
			"tiny\t2\t0\ta\tb\n\tk\tv\n\tescaped-names\nc\tx\\ty\tz\\\\\n"
		);
	}

	/// jshell: `[NEEDS_HEADER_METADATA, NEEDS_METADATA_UNIQUENESS, NEEDS_ELEMENT_UNIQUENESS,
	/// NEEDS_SRC_FIELD_DESC, NEEDS_SRC_METHOD_DESC]`.
	#[test]
	fn flags_match_real_library() {
		let (w, _) = new_writer(false);
		let names: Vec<_> = w.get_flags().iter().map(MappingFlag::name).collect();
		assert_eq!(
			names,
			[
				"NEEDS_HEADER_METADATA",
				"NEEDS_METADATA_UNIQUENESS",
				"NEEDS_ELEMENT_UNIQUENESS",
				"NEEDS_SRC_FIELD_DESC",
				"NEEDS_SRC_METHOD_DESC"
			]
		);
	}

	/// jshell against the 0.8.0 jar:
	/// `java.lang.NullPointerException: Cannot read the array length because "<local2>" is null`
	/// `java.lang.NullPointerException: Cannot store to object array because "this.dstNames" is null`
	/// `java.lang.ArrayIndexOutOfBoundsException: Index 1 out of bounds for length 1`
	/// `java.lang.ArrayIndexOutOfBoundsException: Index -1 out of bounds for length 1`
	#[test]
	fn runtime_exceptions_match_real_library() {
		let (mut w, _) = new_writer(false);
		let e = java_try(|| w.visit_element_content(MappedElementKind::Class)).unwrap_err();
		assert!(e.is_instance_of(&NULL_POINTER_EXCEPTION));
		assert_eq!(msg(&e).as_deref(), Some("Cannot read the array length because \"<local2>\" is null"));
		let e = java_try(|| w.visit_dst_name(MappedElementKind::Class, 0, &s("x"))).unwrap_err();
		assert!(e.is_instance_of(&NULL_POINTER_EXCEPTION));
		assert_eq!(msg(&e).as_deref(), Some("Cannot store to object array because \"this.dstNames\" is null"));
		w.visit_namespaces(&s("a"), &[s("b")]).unwrap();
		for (ns, text) in [(1, "Index 1 out of bounds for length 1"), (-1, "Index -1 out of bounds for length 1")] {
			let e = java_try(|| w.visit_dst_name(MappedElementKind::Class, ns, &s("x"))).unwrap_err();
			assert!(e.is_instance_of(&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION));
			assert_eq!(msg(&e).as_deref(), Some(text));
		}
	}

	/// jshell: `visitNamespaces("a\uD800", List.of("b"))` through `Files.newBufferedWriter` leaves
	/// `tiny\t2\t0\ta` in the file and reports `java.nio.charset.MalformedInputException:
	/// Input length = 1` (at `close` there, at the write here: see the module docs).
	#[test]
	fn lone_surrogate_is_malformed_input() {
		let (mut w, sink) = new_writer(false);
		let e = w.visit_namespaces(&u16s(&[b'a' as u16, 0xD800]), &[s("b")]).unwrap_err();
		assert!(e.is_instance_of(&MALFORMED_INPUT_EXCEPTION) && e.is_instance_of(&IO_EXCEPTION));
		assert_eq!(msg(&e).as_deref(), Some("Input length = 1"));
		assert_eq!(sink.0.borrow().bytes, b"tiny\t2\t0\ta");

		// a lone high surrogate as the very last char: reported by close
		let (mut w, _) = new_writer(false);
		w.visit_namespaces(&s("a"), &[]).unwrap();
		w.visit_class(&u16s(&[0xD83D])).unwrap();
		let e = w.visit_end().unwrap_err();
		assert!(e.is_instance_of(&MALFORMED_INPUT_EXCEPTION));

		// a pair split across two writes is encoded as one code point (StreamEncoder leftover)
		let (mut w, sink) = new_writer(false);
		w.writer.write_units(&[0xD83D]).unwrap();
		w.writer.write_units(&[0xDE00]).unwrap();
		assert_eq!(sink.0.borrow().bytes, "\u{1F600}".as_bytes());
	}
}
