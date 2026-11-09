// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/intellij/MigrationMapFileWriter.java
//! `public final class MigrationMapFileWriter implements MappingWriter`, checked against the 0.8.0
//! jar with `javap -c -p` and jshell on JDK 25
//! (`testdata/migration_map_file_writer/MigrationMapWriterDump.jsh` →
//! `testdata/migration_map_file_writer/expected.txt`).
//!
//! The Java `Writer` is the `Box<dyn OutputStream>` of `MappingWriter.create` in the port: every
//! `Writer.write(String[, int, int])` the JDK StAX writer issues is encoded as UTF-8
//! (`String.getBytes(UTF_8)`; a lone surrogate becomes `?`) and handed to the stream as one
//! `write_byte_arr` call. Same convention as `recaf_simple_file_writer.rs`.
//!
//! `XMLOutputFactory.newInstance().createXMLStreamWriter(writer)` (the JDK's
//! `com.sun.xml.internal.stream.writers.XMLStreamWriterImpl`, non-repairing, no encoder since the
//! writer is not an `OutputStreamWriter`) is reproduced by the private [`XmlStreamWriter`]: only
//! the calls this class makes, with the same `Writer.write` granularity (verified with a
//! recording `Writer`: the internal `XMLWriter` passes every piece straight through), lazily
//! closed start tags (`>` / `/>` written by the next call), attribute escaping
//! `& < > "` → `&amp; &lt; &gt; &quot;` (nothing else: `'`, control chars, U+2028 pass through),
//! no name validation, `close()` = flush without closing the `Writer`, and writes after
//! `close()` throwing the NPE of the nulled `fWriter` field.

use jadx_java::java::exceptions::{java_try, throw, ThrowableClass, EXCEPTION, IO_EXCEPTION, NULL_POINTER_EXCEPTION};
use jadx_java::java::io::{get_bytes, Charset, OutputStream};
use jadx_java::java::util::EnumSet;
use jadx_java::java::{JResult, JStr, JavaThrowable};

use crate::ext::mapping_io::format::intellij::migration_map_constants;
use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::mapping_writer::MappingWriter;

/// `javax.xml.stream.XMLStreamException extends Exception` (checked).
pub static XML_STREAM_EXCEPTION: ThrowableClass =
	ThrowableClass { name: "javax.xml.stream.XMLStreamException", parent: Some(&EXCEPTION) };

/// `new XMLStreamException(Throwable th)`: message = `th.toString()`, cause = `th`.
fn xml_stream_exception(cause: JavaThrowable) -> JavaThrowable {
	JavaThrowable::new(&XML_STREAM_EXCEPTION, cause.to_string()).with_cause(cause)
}

/// `new IOException(Throwable cause)`: message = `cause.toString()`, cause = `cause`.
fn io_exception(cause: JavaThrowable) -> JavaThrowable {
	JavaThrowable::new(&IO_EXCEPTION, cause.to_string()).with_cause(cause)
}

/// `catch (XMLStreamException e) { throw new IOException(e); }` (only that class is caught;
/// anything else propagates unchanged).
fn wrap_xse<T>(r: JResult<T>) -> JResult<T> {
	r.map_err(|e| if e.is_instance_of(&XML_STREAM_EXCEPTION) { io_exception(e) } else { e })
}

/// The `XMLStreamWriterImpl` element stack entry: local name + `isEmpty`.
struct ElementState {
	local_name: JStr,
	is_empty: bool,
}

/// The subset of the JDK `XMLStreamWriterImpl` this writer drives (see the module docs). The
/// `Writer` itself stays in [`MigrationMapFileWriter::writer`] and is passed to every call.
struct XmlStreamWriter {
	/// `fWriter == null` after `close()`.
	closed: bool,
	/// `fStartTagOpened`
	start_tag_opened: bool,
	/// `fElementStack`
	element_stack: Vec<ElementState>,
}

impl XmlStreamWriter {
	fn new() -> XmlStreamWriter {
		XmlStreamWriter { closed: false, start_tag_opened: false, element_stack: Vec::new() }
	}

	/// `fWriter.write(String[, int, int])`; an `IOException` becomes `new XMLStreamException(e)`.
	fn write_raw(&mut self, out: &mut dyn OutputStream, units: &[u16]) -> JResult<()> {
		if self.closed {
			throw(JavaThrowable::new(
				&NULL_POINTER_EXCEPTION,
				"Cannot invoke \"java.io.Writer.write(String, int, int)\" because \"this.fWriter\" is null",
			));
		}
		let bytes = get_bytes(&JStr::from_utf16(units), Charset::UTF_8);
		out.write_byte_arr(&bytes).map_err(xml_stream_exception)
	}

	fn write_str(&mut self, out: &mut dyn OutputStream, s: &str) -> JResult<()> {
		let units: Vec<u16> = s.encode_utf16().collect();
		self.write_raw(out, &units)
	}

	/// `writeXMLContent(content, true, escapeDoubleQuotes)`: unescaped runs are written as ranges
	/// of `content`, each escape as its own write.
	fn write_xml_content(
		&mut self,
		out: &mut dyn OutputStream,
		content: &JStr,
		escape_double_quotes: bool,
	) -> JResult<()> {
		let units = &*content.as_utf16();
		let mut start_write_pos = 0usize;
		for (index, &ch) in units.iter().enumerate() {
			let escape = match ch {
				0x3C => "&lt;",
				0x26 => "&amp;",
				0x3E => "&gt;",
				0x22 if escape_double_quotes => "&quot;",
				_ => continue,
			};
			if index > start_write_pos {
				self.write_raw(out, &units[start_write_pos..index])?;
			}
			self.write_str(out, escape)?;
			start_write_pos = index + 1;
		}
		if units.len() > start_write_pos {
			self.write_raw(out, &units[start_write_pos..])?;
		}
		Ok(())
	}

	/// `closeStartTag()`: `/>` (and pop) for an empty element, else `>`.
	fn close_start_tag(&mut self, out: &mut dyn OutputStream) -> JResult<()> {
		let is_empty = self.element_stack.last().is_some_and(|e| e.is_empty);
		if is_empty {
			self.element_stack.pop();
			self.write_str(out, "/>")?;
		} else {
			self.write_str(out, ">")?;
		}
		self.start_tag_opened = false;
		Ok(())
	}

	/// `writeStartDocument(String encoding, String version)` with both non-empty (the writer is
	/// not an `OutputStreamWriter`, so the encoding is not verified).
	fn write_start_document(&mut self, out: &mut dyn OutputStream, encoding: &str, version: &str) -> JResult<()> {
		self.write_str(out, "<?xml version=\"")?;
		self.write_str(out, version)?;
		self.write_str(out, "\" encoding=\"")?;
		self.write_str(out, encoding)?;
		self.write_str(out, "\"?>")
	}

	/// `writeCharacters(String)` (escapes `& < >`).
	fn write_characters(&mut self, out: &mut dyn OutputStream, data: &str) -> JResult<()> {
		if self.start_tag_opened {
			self.close_start_tag(out)?;
		}
		self.write_xml_content(out, &JStr::from(data), false)
	}

	fn open_element(&mut self, out: &mut dyn OutputStream, local_name: &JStr, is_empty: bool) -> JResult<()> {
		if self.start_tag_opened {
			self.close_start_tag(out)?;
		}
		self.element_stack.push(ElementState { local_name: local_name.clone(), is_empty });
		self.start_tag_opened = true;
		self.write_str(out, "<")?;
		self.write_raw(out, &local_name.as_utf16())
	}

	/// `writeStartElement(String localName)`.
	fn write_start_element(&mut self, out: &mut dyn OutputStream, local_name: &JStr) -> JResult<()> {
		self.open_element(out, local_name, false)
	}

	/// `writeEmptyElement(String localName)`.
	fn write_empty_element(&mut self, out: &mut dyn OutputStream, local_name: &JStr) -> JResult<()> {
		self.open_element(out, local_name, true)
	}

	/// `writeAttribute(String localName, String value)`.
	fn write_attribute(&mut self, out: &mut dyn OutputStream, local_name: &str, value: &JStr) -> JResult<()> {
		if !self.start_tag_opened {
			return Err(JavaThrowable::new(&XML_STREAM_EXCEPTION, "Attribute not associated with any element"));
		}
		self.write_str(out, " ")?;
		self.write_str(out, local_name)?;
		self.write_str(out, "=\"")?;
		self.write_xml_content(out, value, true)?;
		self.write_str(out, "\"")
	}

	/// `writeEndDocument()`: closes a pending start tag, then every open non-empty element.
	fn write_end_document(&mut self, out: &mut dyn OutputStream) -> JResult<()> {
		if self.start_tag_opened {
			self.close_start_tag(out)?;
		}
		while let Some(elem) = self.element_stack.pop() {
			if !elem.is_empty {
				self.write_str(out, "</")?;
				self.write_raw(out, &elem.local_name.as_utf16())?;
				self.write_str(out, ">")?;
			}
		}
		Ok(())
	}

	/// `close()`: flushes (does not close) the `Writer`, then drops it and resets the state.
	fn close(&mut self, out: &mut dyn OutputStream) -> JResult<()> {
		if !self.closed {
			out.flush().map_err(xml_stream_exception)?;
		}
		self.closed = true;
		self.element_stack.clear();
		self.start_tag_opened = false;
		Ok(())
	}
}

pub struct MigrationMapFileWriter {
	/// `private final Writer writer`
	writer: Box<dyn OutputStream>,
	/// `private XMLStreamWriter xmlWriter`
	xml_writer: Option<XmlStreamWriter>,
	wrote_name: bool,
	wrote_order: bool,
	src_name: Option<JStr>,
	dst_name: Option<JStr>,
}

impl MigrationMapFileWriter {
	/// `public MigrationMapFileWriter(Writer writer)`
	pub fn new(writer: Box<dyn OutputStream>) -> MigrationMapFileWriter {
		MigrationMapFileWriter {
			writer,
			xml_writer: None,
			wrote_name: false,
			wrote_order: false,
			src_name: None,
			dst_name: None,
		}
	}

	/// `private static final Set<MappingFlag> flags = EnumSet.of(MappingFlag.NEEDS_ELEMENT_UNIQUENESS)`
	fn flags() -> EnumSet<MappingFlag> {
		let mut flags = EnumSet::none_of();
		flags.add(MappingFlag::NeedsElementUniqueness);
		flags
	}

	/// `xmlWriter` as receiver, with the helpful NPE of a null `xmlWriter` (the first call made on
	/// it in every method is `writeCharacters`, or `writeStartDocument` right after assigning it).
	fn xml(&mut self) -> (&mut XmlStreamWriter, &mut dyn OutputStream) {
		match self.xml_writer.as_mut() {
			Some(x) => (x, &mut *self.writer),
			None => throw(JavaThrowable::new(
				&NULL_POINTER_EXCEPTION,
				"Cannot invoke \"javax.xml.stream.XMLStreamWriter.writeCharacters(String)\" because \"this.xmlWriter\" is null",
			)),
		}
	}

	/// `xmlWriter.writeCharacters("\n\t"); xmlWriter.writeEmptyElement(name);
	/// if (value != null) xmlWriter.writeAttribute("value", value);`
	fn write_value_element(&mut self, name: &JStr, value: Option<&JStr>) -> JResult<()> {
		let (x, out) = self.xml();
		x.write_characters(out, "\n\t")?;
		x.write_empty_element(out, name)?;
		if let Some(value) = value {
			x.write_attribute(out, "value", value)?;
		}
		Ok(())
	}

	/// The body of `close()`'s `try` block.
	fn close_xml(&mut self) -> JResult<()> {
		if self.xml_writer.is_none() {
			return Ok(());
		}
		if !self.wrote_name {
			self.write_value_element(&JStr::from("name"), Some(&*migration_map_constants::MISSING_NAME))?;
		}
		if !self.wrote_order {
			self.write_value_element(&JStr::from("order"), Some(&*migration_map_constants::DEFAULT_ORDER))?;
		}
		let (x, out) = self.xml();
		x.write_characters(out, "\n")?;
		x.write_end_document(out)?;
		x.write_characters(out, "\n")?;
		x.close(out)
	}
}

/// `String.replace('/', '.')`.
fn slash_to_dot(s: &JStr) -> JStr {
	let units: Vec<u16> = s.as_utf16().iter().map(|&c| if c == b'/' as u16 { b'.' as u16 } else { c }).collect();
	JStr::from_utf16(&units)
}

impl MappingVisitor for MigrationMapFileWriter {
	fn get_flags(&self) -> EnumSet<MappingFlag> {
		MigrationMapFileWriter::flags()
	}

	fn visit_header(&mut self) -> JResult<bool> {
		// `assert xmlWriter == null;` (assertions are disabled at runtime: no effect)
		self.xml_writer = Some(XmlStreamWriter::new());
		let (x, out) = self.xml();
		let r = (|| {
			x.write_start_document(out, "UTF-8", "1.0")?;
			x.write_characters(out, "\n")?;
			x.write_start_element(out, &JStr::from("migrationMap"))
		})();
		wrap_xse(r)?;

		Ok(true)
	}

	fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
		Ok(())
	}

	fn visit_metadata(&mut self, key: &JStr, value: Option<&JStr>) -> JResult<()> {
		let mut key = key.clone();

		if key == JStr::from("name") {
			if value.is_none() {
				return Ok(());
			}
			self.wrote_name = true;
		} else if key == *migration_map_constants::ORDER_KEY {
			if value.is_none() {
				return Ok(());
			}
			self.wrote_order = true;
			key = JStr::from("order");
		}

		wrap_xse(self.write_value_element(&key, value))
	}

	fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
		self.src_name = Some(src_name.clone());
		self.dst_name = None;

		Ok(true)
	}

	fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		Ok(false)
	}

	fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		Ok(false)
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
		let Some(dst_name) = self.dst_name.clone() else {
			return Ok(false);
		};
		let src_name = self.src_name.clone();

		let (x, out) = self.xml();
		let r = (|| {
			x.write_characters(out, "\n\t")?;
			x.write_empty_element(out, &JStr::from("entry"))?;
			// `srcName` is set by every visitClass (which also resets dstName); unset only if
			// visitDstName came before any visitClass, where Java NPEs in `String.replace`.
			let Some(src_name) = src_name else {
				throw(JavaThrowable::new(
					&NULL_POINTER_EXCEPTION,
					"Cannot invoke \"String.replace(char, char)\" because \"this.srcName\" is null",
				))
			};
			x.write_attribute(out, "oldName", &slash_to_dot(&src_name))?;
			x.write_attribute(out, "newName", &slash_to_dot(&dst_name))?;
			x.write_attribute(out, "type", &JStr::from("class"))
		})();
		wrap_xse(r)?;

		Ok(false)
	}

	fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
		Ok(())
	}
}

impl MappingWriter for MigrationMapFileWriter {
	/// `try { if (xmlWriter != null) { … } } catch (XMLStreamException e) { throw new IOException(e); }
	/// finally { writer.close(); }` — an exception thrown by the `finally` replaces the pending one.
	fn close(&mut self) -> JResult<()> {
		let r = java_try(|| wrap_xse(self.close_xml()));
		self.writer.close()?;
		match r {
			Ok(()) => Ok(()),
			Err(e) => e.rethrow(),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use jadx_java::java::util::JavaEnum;
	use std::cell::RefCell;
	use std::fmt::Write as _;
	use std::rc::Rc;

	/// Shared byte sink standing in for the jsh `LogWriter`: records `close()`, optionally fails a
	/// write that would grow the output past `fail_after` bytes (`IOException("disk full")`),
	/// optionally separates the write pieces with `|`.
	#[derive(Clone, Default)]
	struct Sink {
		bytes: Rc<RefCell<Vec<u8>>>,
		closed: Rc<RefCell<bool>>,
		fail_after: Option<usize>,
		pieces: bool,
	}

	impl OutputStream for Sink {
		fn write(&mut self, b: i32) -> JResult<()> {
			self.write_byte_arr(&[b as i8])
		}
		fn write_byte_arr(&mut self, b: &[i8]) -> JResult<()> {
			let mut bytes = self.bytes.borrow_mut();
			if let Some(limit) = self.fail_after {
				if bytes.len() + b.len() > limit {
					return Err(JavaThrowable::new(&IO_EXCEPTION, "disk full"));
				}
			}
			if self.pieces && !bytes.is_empty() {
				bytes.push(b'|');
			}
			bytes.extend(b.iter().map(|&x| x as u8));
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
		/// `StringBuilder.length()` of the jsh `LogWriter` (UTF-16 units).
		fn len(&self) -> usize {
			self.text().encode_utf16().count()
		}
		fn is_closed(&self) -> bool {
			*self.closed.borrow()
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

	fn new_writer(sink: &Sink) -> MigrationMapFileWriter {
		MigrationMapFileWriter::new(Box::new(sink.clone()))
	}

	/// Replays `testdata/migration_map_file_writer/MigrationMapWriterDump.jsh` and compares with
	/// the real mapping-io 0.8.0 + JDK 25 StAX output.
	#[test]
	fn matches_mapping_io_transcript() {
		use MappedElementKind::{Class as CLS, Field as FLD};
		let mut log = String::new();
		let l = &mut log;

		l.push_str("=== main\n");
		let lw = Sink::default();
		let mut w = new_writer(&lw);
		let w = &mut w;
		step(l, "flags", || Ok(flags_text(w.get_flags())));
		step(l, "header", || w.visit_header());
		step(l, "reached", || Ok(lw.len()));
		step(l, "namespaces", || w.visit_namespaces(&s("official"), &[s("named"), s("extra")]).map(|_| NULL));
		step(l, "meta k", || {
			w.visit_metadata(&s("k"), Some(&s("v&<>\"'\t\n\r\u{1}\u{2028}\u{e9}\u{1F600}]]>x"))).map(|_| NULL)
		});
		step(l, "meta nullval", || w.visit_metadata(&s("other"), None).map(|_| NULL));
		step(l, "meta name null", || w.visit_metadata(&s("name"), None).map(|_| NULL));
		step(l, "meta order null", || w.visit_metadata(&s("migrationmap:order"), None).map(|_| NULL));
		step(l, "meta order", || w.visit_metadata(&s("migrationmap:order"), Some(&s("5"))).map(|_| NULL));
		step(l, "meta weird key", || w.visit_metadata(&s("a b<&"), Some(&s("x"))).map(|_| NULL));
		step(l, "content", || w.visit_content());
		step(l, "class a", || w.visit_class(&s("a/b$C")));
		step(l, "dst cls 1", || w.visit_dst_name(CLS, 1, &s("ignored/A")).map(|_| NULL));
		step(l, "content cls nodst", || w.visit_element_content(CLS));
		step(l, "dst cls 0", || w.visit_dst_name(CLS, 0, &s("com/example/A&\"<>")).map(|_| NULL));
		step(l, "dstdesc cls 0", || w.visit_dst_desc(CLS, 0, &s("x")).map(|_| NULL));
		step(l, "comment", || w.visit_comment(CLS, &s("doc")).map(|_| NULL));
		step(l, "content cls", || w.visit_element_content(CLS));
		step(l, "field", || w.visit_field(&s("b"), Some(&s("I"))));
		step(l, "method", || w.visit_method(&s("b"), Some(&s("()V"))));
		step(l, "arg", || w.visit_method_arg(0, 1, Some(&s("p"))));
		step(l, "var", || w.visit_method_var(0, 1, 2, 3, Some(&s("v"))));
		step(l, "dst fld 0", || w.visit_dst_name(FLD, 0, &s("counter")).map(|_| NULL));
		step(l, "content fld", || w.visit_element_content(FLD));
		step(l, "content cls again", || w.visit_element_content(CLS));
		step(l, "class y", || w.visit_class(&s("y\u{e9}\u{1F600}")));
		step(l, "content cls stale", || w.visit_element_content(CLS));
		step(l, "class z", || w.visit_class(&s("z")));
		step(l, "dst cls z", || w.visit_dst_name(CLS, 0, &s("\u{4e2d}/Y")).map(|_| NULL));
		step(l, "content cls z", || w.visit_element_content(CLS));
		step(l, "meta name late", || w.visit_metadata(&s("name"), Some(&s("My map"))).map(|_| NULL));
		step(l, "reached", || Ok(lw.len()));
		step(l, "closed before end", || Ok(lw.is_closed()));
		step(l, "end", || w.visit_end());
		step(l, "closed", || Ok(lw.is_closed()));
		write!(l, "OUTPUT:\n{}END\n", lw.text()).unwrap();

		l.push_str("=== empty\n");
		let lw2 = Sink::default();
		let mut w2 = new_writer(&lw2);
		let w2 = &mut w2;
		step(l, "header", || w2.visit_header());
		step(l, "end", || w2.visit_end());
		step(l, "meta after close", || w2.visit_metadata(&s("k"), Some(&s("v"))).map(|_| NULL));
		step(l, "class after close", || w2.visit_class(&s("a")));
		step(l, "dst after close", || w2.visit_dst_name(CLS, 0, &s("b")).map(|_| NULL));
		step(l, "content after close", || w2.visit_element_content(CLS));
		step(l, "end again", || w2.visit_end());
		write!(l, "OUTPUT:\n{}END\n", lw2.text()).unwrap();

		l.push_str("=== close without header\n");
		let lw3 = Sink::default();
		let mut w3 = new_writer(&lw3);
		let w3 = &mut w3;
		step(l, "class", || w3.visit_class(&s("a")));
		step(l, "dst", || w3.visit_dst_name(CLS, 0, &s("b")).map(|_| NULL));
		step(l, "content cls noheader", || w3.visit_element_content(CLS));
		step(l, "meta noheader", || w3.visit_metadata(&s("k"), Some(&s("v"))).map(|_| NULL));
		step(l, "meta name null noheader", || w3.visit_metadata(&s("name"), None).map(|_| NULL));
		step(l, "close", || w3.close().map(|_| NULL));
		step(l, "closed", || Ok(lw3.is_closed()));
		write!(l, "OUTPUT:\n{}END\n", lw3.text()).unwrap();

		l.push_str("=== header twice\n");
		let lw4 = Sink::default();
		let mut w4 = new_writer(&lw4);
		let w4 = &mut w4;
		step(l, "header", || w4.visit_header());
		step(l, "meta name", || w4.visit_metadata(&s("name"), Some(&s("N"))).map(|_| NULL));
		step(l, "header2", || w4.visit_header());
		step(l, "end", || w4.visit_end());
		write!(l, "OUTPUT:\n{}END\n", lw4.text()).unwrap();

		l.push_str("=== io error\n");
		let lw5 = Sink { fail_after: Some(10), ..Sink::default() };
		let mut w5 = new_writer(&lw5);
		let w5 = &mut w5;
		step(l, "header", || w5.visit_header());
		step(l, "class", || w5.visit_class(&s("a")));
		step(l, "dst", || w5.visit_dst_name(CLS, 0, &s("b")).map(|_| NULL));
		step(l, "content", || w5.visit_element_content(CLS));
		step(l, "end", || w5.visit_end());
		step(l, "closed", || Ok(lw5.is_closed()));
		write!(l, "OUTPUT:\n{}END\n", lw5.text()).unwrap();

		l.push_str("=== pieces\n");
		let lw7 = Sink { pieces: true, ..Sink::default() };
		let mut w7 = new_writer(&lw7);
		let w7 = &mut w7;
		step(l, "header", || w7.visit_header());
		step(l, "meta", || w7.visit_metadata(&s("k"), Some(&s("a&b<c>d\"e"))).map(|_| NULL));
		step(l, "meta nullval", || w7.visit_metadata(&s("n"), None).map(|_| NULL));
		step(l, "class", || w7.visit_class(&s("p/A")));
		step(l, "dst", || w7.visit_dst_name(CLS, 0, &s("q/&B")).map(|_| NULL));
		step(l, "content", || w7.visit_element_content(CLS));
		step(l, "end", || w7.visit_end());
		write!(l, "OUTPUT:\n{}\nEND\n", lw7.text()).unwrap();

		l.push_str("=== big\n");
		let lw6 = Sink::default();
		let mut w6 = new_writer(&lw6);
		let w6 = &mut w6;
		step(l, "header", || w6.visit_header());
		for j in 0..200 {
			w6.visit_class(&s(&format!("pkg/Cls{}", j))).unwrap();
			w6.visit_dst_name(CLS, 0, &s(&format!("named/Cls{}", j))).unwrap();
			step(l, &format!("content {} reached", j), || {
				w6.visit_element_content(CLS)?;
				Ok(lw6.len())
			});
		}
		step(l, "end", || w6.visit_end());
		step(l, "len", || Ok(lw6.len()));

		assert_eq!(log, include_str!("testdata/migration_map_file_writer/expected.txt"));
	}

	#[test]
	fn lone_surrogate_encodes_as_question_mark() {
		let sink = Sink::default();
		let mut w = new_writer(&sink);
		w.visit_header().unwrap();
		w.visit_class(&JStr::from_utf16(&[0x61, 0xD800, 0x2F, 0x62])).unwrap();
		w.visit_dst_name(MappedElementKind::Class, 0, &s("c")).unwrap();
		assert!(!w.visit_element_content(MappedElementKind::Class).unwrap());
		assert!(sink.text().ends_with("\n\t<entry oldName=\"a?.b\" newName=\"c\" type=\"class\""));
	}

	#[test]
	fn io_error_chain_keeps_causes() {
		let sink = Sink { fail_after: Some(0), ..Sink::default() };
		let mut w = new_writer(&sink);
		let e = w.visit_header().unwrap_err();
		assert!(e.is_instance_of(&IO_EXCEPTION));
		let xse = e.cause.as_deref().unwrap();
		assert!(std::ptr::eq(xse.class, &XML_STREAM_EXCEPTION));
		assert_eq!(xse.cause.as_deref().unwrap().to_string(), "java.io.IOException: disk full");
	}
}
