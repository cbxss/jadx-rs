// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/enigma/EnigmaWriterBase.java
//! `abstract class EnigmaWriterBase implements MappingWriter` (PORTING.md resolved question 19n),
//! checked against the 0.8.0 jar (decompiled, `javap -c -p`) and jshell
//! (`testdata/enigma_writer_base/EnigmaWriterBaseDump.jsh` replays `ops.txt` against the real
//! `EnigmaFileWriter` → `expected.txt`).
//!
//! Subclass mechanics (PORTING.md resolved question 5): `EnigmaFileWriter` and `EnigmaDirWriter`
//! are an [`EnigmaWriterBase`] of the matching [`EnigmaWriterBaseKind`]; the base implements
//! `MappingVisitor` / `MappingWriter` once (the subclasses' compiler-generated bridge methods are
//! these impls) and matches on the kind for the overridden methods:
//! `visitClassContent()` (abstract; both kinds), `visitHeader()` and `close()` (`EnigmaDirWriter`,
//! whose `super.visitHeader()` is [`EnigmaWriterBase::visit_header_base`]). `visitEnd()` is the
//! `MappingWriter` default (`close(); return true`), dispatched through `close`.
//!
//! The Java `Writer` is the `Box<dyn OutputStream>` of `MappingWriter.create` (null in
//! `EnigmaDirWriter` until the first class file is opened, hence `Option`). Text is encoded as
//! UTF-8 per `write` call (`String.getBytes(UTF_8)`, a lone surrogate becomes `?`); every write
//! here splits strings only at ASCII positions, so this equals the JDK `StreamEncoder` output.
//! A null `writer` throws the helpful NPE of the `Writer` call at that site; a null string
//! reaching `write` throws the NPE of `Writer.write(String)` (the `BufferedWriter` that
//! `Files.newBufferedWriter` returns), not `StringWriter`'s `"null"` text.

use std::sync::LazyLock;

use jadx_java::java::exceptions::{throw, JavaThrowable, NULL_POINTER_EXCEPTION};
use jadx_java::java::io::{get_bytes, Charset, OutputStream};
use jadx_java::java::util::EnumSet;
use jadx_java::java::{JResult, JStr};

use crate::ext::mapping_io::format::enigma::enigma_dir_writer::EnigmaDirWriter;
use crate::ext::mapping_io::format::enigma::enigma_file_writer::EnigmaFileWriter;
use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::mapping_writer::MappingWriter;

/// `protected static final Set<MappingFlag> flags =
/// EnumSet.of(NEEDS_ELEMENT_UNIQUENESS, NEEDS_SRC_FIELD_DESC, NEEDS_SRC_METHOD_DESC)`
pub static FLAGS: LazyLock<EnumSet<MappingFlag>> = LazyLock::new(|| {
	let mut flags = EnumSet::none_of();
	flags.add(MappingFlag::NeedsElementUniqueness);
	flags.add(MappingFlag::NeedsSrcFieldDesc);
	flags.add(MappingFlag::NeedsSrcMethodDesc);
	flags
});
/// `protected static final String toEscape = "\\\n\r\0\t"`
pub static TO_ESCAPE: LazyLock<JStr> = LazyLock::new(|| JStr::from("\\\n\r\0\t"));
/// `protected static final String escaped = "\\nr0t"`
pub static ESCAPED: LazyLock<JStr> = LazyLock::new(|| JStr::from("\\nr0t"));

/// The concrete subclass of an [`EnigmaWriterBase`].
pub enum EnigmaWriterBaseKind {
	/// `EnigmaFileWriter` (no fields of its own).
	EnigmaFileWriter,
	/// `EnigmaDirWriter` (its `dir` / `deleteExistingFiles` fields).
	EnigmaDirWriter(EnigmaDirWriter),
}

/// `abstract class EnigmaWriterBase implements MappingWriter`.
pub struct EnigmaWriterBase {
	pub(crate) kind: EnigmaWriterBaseKind,
	/// `protected Writer writer`
	pub(crate) writer: Option<Box<dyn OutputStream>>,
	/// `protected int indent`
	pub(crate) indent: i32,
	/// `protected String srcClassName`
	pub(crate) src_class_name: Option<JStr>,
	/// `protected String currentClass` (used by `EnigmaDirWriter`)
	pub(crate) current_class: Option<JStr>,
	/// `protected String lastWrittenClass = ""`
	pub(crate) last_written_class: JStr,
	/// `protected String dstName`
	pub(crate) dst_name: Option<JStr>,
	/// `protected String[] dstNames` (declared, never used in 0.8.0)
	pub(crate) dst_names: Option<Vec<Option<JStr>>>,
	/// `protected String desc`
	pub(crate) desc: Option<JStr>,
}

/// `java.lang.String.indexOf(int ch, int fromIndex)` over UTF-16 units (BMP `ch`).
fn index_of_char_from(s: &[u16], ch: u16, from: i32) -> i32 {
	let from = from.max(0) as usize;
	if from >= s.len() {
		return -1;
	}
	s[from..].iter().position(|&c| c == ch).map_or(-1, |p| (from + p) as i32)
}

/// `java.lang.String.regionMatches(int toffset, String other, int ooffset, int len)`.
fn region_matches(this: &[u16], toffset: i32, other: &[u16], ooffset: i32, len: i32) -> bool {
	if ooffset < 0
		|| toffset < 0
		|| toffset as i64 > this.len() as i64 - len as i64
		|| ooffset as i64 > other.len() as i64 - len as i64
	{
		return false;
	}
	if len <= 0 {
		return true;
	}
	let (t, o, l) = (toffset as usize, ooffset as usize, len as usize);
	this[t..t + l] == other[o..o + l]
}

fn npe(message: &str) -> ! {
	throw(JavaThrowable::new(&NULL_POINTER_EXCEPTION, message))
}

/// `protected static int getNextOuterEnd(String name, int startPos)`: the index of the next `$`
/// after `startPos` that separates an outer class from an inner one (a `$` right after `/`, i.e.
/// starting a simple name, doesn't count), or -1.
pub fn get_next_outer_end(name: &JStr, mut start_pos: i32) -> i32 {
	let units = &*name.as_utf16();
	loop {
		let pos = index_of_char_from(units, b'$' as u16, start_pos + 1);

		if pos > 0 {
			// skip leading $ in a simple name ("pkg/$Proxy")
			if units[(pos - 1) as usize] != b'/' as u16 {
				return pos;
			}
			start_pos = pos + 1;
		} else {
			return -1;
		}
	}
}

impl EnigmaWriterBase {
	/// `EnigmaWriterBase(Writer writer)` (`super(writer)` of the subclass constructors).
	pub(crate) fn new_kind(
		kind: EnigmaWriterBaseKind,
		writer: Option<Box<dyn OutputStream>>,
	) -> JResult<EnigmaWriterBase> {
		Ok(EnigmaWriterBase {
			kind,
			writer,
			indent: 0,
			src_class_name: None,
			current_class: None,
			last_written_class: JStr::from(""),
			dst_name: None,
			dst_names: None,
			desc: None,
		})
	}

	fn writer_for(&mut self, call: &str) -> &mut Box<dyn OutputStream> {
		match self.writer.as_mut() {
			Some(w) => w,
			None => npe(&format!("Cannot invoke \"java.io.Writer.{call}\" because \"this.writer\" is null")),
		}
	}

	/// `writer.write(int c)` (only ASCII chars are written through it here).
	fn write_char(&mut self, c: u16) -> JResult<()> {
		let w = self.writer_for("write(int)");
		let mut buf = [0u8; 4];
		let s = char::from_u32(c as u32).map_or("?", |ch| ch.encode_utf8(&mut buf));
		for b in s.bytes() {
			w.write(b as i32)?;
		}
		Ok(())
	}

	/// `writer.write(String str)`
	fn write_jstr(&mut self, s: Option<&JStr>) -> JResult<()> {
		let w = self.writer_for("write(String)");
		let Some(s) = s else {
			npe("Cannot invoke \"String.length()\" because \"str\" is null");
		};
		w.write_byte_arr(&get_bytes(s, Charset::UTF_8))
	}

	fn write_str(&mut self, s: &str) -> JResult<()> {
		self.write_jstr(Some(&JStr::from(s)))
	}

	/// `writer.write(String str, int off, int len)`
	fn write_region(&mut self, s: &JStr, off: i32, len: i32) -> JResult<()> {
		let w = self.writer_for("write(String, int, int)");
		let part = s.substring(off, off + len);
		w.write_byte_arr(&get_bytes(&part, Charset::UTF_8))
	}

	/// `EnigmaWriterBase.close()` body: `writer.close()`.
	pub(crate) fn close_base(&mut self) -> JResult<()> {
		self.writer_for("close()").close()
	}

	/// `EnigmaWriterBase.visitHeader()` body (`super.visitHeader()` of `EnigmaDirWriter`).
	pub(crate) fn visit_header_base(&mut self) -> JResult<bool> {
		Ok(false)
	}

	/// `abstract void visitClassContent() throws IOException`
	pub(crate) fn visit_class_content(&mut self) -> JResult<()> {
		match self.kind {
			EnigmaWriterBaseKind::EnigmaFileWriter => EnigmaFileWriter::visit_class_content(self),
			EnigmaWriterBaseKind::EnigmaDirWriter(_) => EnigmaDirWriter::visit_class_content(self),
		}
	}

	/// `protected void writeMismatchedOrMissingClasses()`
	pub(crate) fn write_mismatched_or_missing_classes(&mut self) -> JResult<()> {
		self.indent = 0;
		let Some(src_class_name) = self.src_class_name.clone() else {
			// getNextOuterEnd(srcClassName, ..) → name.indexOf('$', ..)
			npe("Cannot invoke \"String.indexOf(int, int)\" because \"name\" is null");
		};
		let src_units = &*src_class_name.as_utf16();
		let mut src_start = 0;

		loop {
			let mut src_end = get_next_outer_end(&src_class_name, src_start);
			if src_end < 0 {
				src_end = src_units.len() as i32;
			}
			let src_len = src_end - src_start;
			let last = self.last_written_class.clone();
			let last = &*last.as_utf16();

			if !region_matches(last, src_start, src_units, src_start, src_len)
				|| ((src_end as usize) < last.len() && last[src_end as usize] != b'$' as u16)
			{
				// writes all potentially missing outer classes
				self.write_indent(0)?;
				self.write_str("CLASS ")?;
				self.write_region(&src_class_name, src_start, src_len)?;

				if let Some(dst_name) = self.dst_name.clone() {
					let dst_units = &*dst_name.as_utf16();
					let mut dst_start = 0;

					for _ in 0..self.indent {
						dst_start = get_next_outer_end(&dst_name, dst_start);
						if dst_start < 0 {
							break;
						}
						dst_start += 1;
					}

					if dst_start >= 0 {
						let mut dst_end = get_next_outer_end(&dst_name, dst_start);
						if dst_end < 0 {
							dst_end = dst_units.len() as i32;
						}
						let dst_len = dst_end - dst_start;

						if dst_len != src_len // src and dst name differ
							|| !region_matches(src_units, src_start, dst_units, dst_start, src_len)
							|| dst_end == dst_units.len() as i32
						// always write the innermost dst name
						{
							self.write_char(b' ' as u16)?;
							self.write_region(&dst_name, dst_start, dst_len)?;
						}
					}
				}

				self.write_char(b'\n' as u16)?;
			}

			self.indent += 1;
			src_start = src_end + 1;
			if src_start >= src_units.len() as i32 {
				break;
			}
		}

		self.last_written_class = src_class_name;
		self.dst_name = None;
		Ok(())
	}

	/// `protected void writeIndent(int extra)`
	pub(crate) fn write_indent(&mut self, extra: i32) -> JResult<()> {
		for _ in 0..self.indent + extra {
			self.write_char(b'\t' as u16)?;
		}
		Ok(())
	}
}

impl MappingVisitor for EnigmaWriterBase {
	/// `public Set<MappingFlag> getFlags()`
	fn get_flags(&self) -> EnumSet<MappingFlag> {
		*FLAGS
	}

	/// `public boolean visitHeader()`; overridden by `EnigmaDirWriter`.
	fn visit_header(&mut self) -> JResult<bool> {
		match self.kind {
			EnigmaWriterBaseKind::EnigmaFileWriter => self.visit_header_base(),
			EnigmaWriterBaseKind::EnigmaDirWriter(_) => EnigmaDirWriter::visit_header(self),
		}
	}

	/// `public void visitNamespaces(String srcNamespace, List<String> dstNamespaces)`: no-op.
	fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
		Ok(())
	}

	/// `public boolean visitClass(String srcName)`
	fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
		self.src_class_name = Some(src_name.clone());

		Ok(true)
	}

	/// `public boolean visitField(String srcName, @Nullable String srcDesc)`
	fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		let Some(src_desc) = src_desc else {
			return Ok(false);
		};

		self.write_indent(0)?;
		self.write_str("FIELD ")?;
		self.write_jstr(Some(src_name))?;

		self.desc = Some(src_desc.clone());

		Ok(true)
	}

	/// `public boolean visitMethod(String srcName, @Nullable String srcDesc)`
	fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		let Some(src_desc) = src_desc else {
			return Ok(false);
		};

		self.write_indent(0)?;
		self.write_str("METHOD ")?;
		self.write_jstr(Some(src_name))?;

		self.desc = Some(src_desc.clone());

		Ok(true)
	}

	/// `public boolean visitMethodArg(int argPosition, int lvIndex, @Nullable String srcName)`
	fn visit_method_arg(&mut self, arg_position: i32, lv_index: i32, src_name: Option<&JStr>) -> JResult<bool> {
		self.write_indent(1)?;
		self.write_str("ARG ")?;
		self.write_str(&lv_index.to_string())?;

		Ok(true)
	}

	/// `public boolean visitMethodVar(...)`: not supported, skip.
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
		MappingWriter::close(self)?;

		Ok(true)
	}

	/// `public void visitDstName(MappedElementKind targetKind, int namespace, String name)`
	fn visit_dst_name(&mut self, target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()> {
		if namespace != 0 {
			return Ok(());
		}

		if target_kind == MappedElementKind::Class {
			self.dst_name = Some(name.clone());
		} else {
			self.write_char(b' ' as u16)?;
			self.write_jstr(Some(name))?;
		}
		Ok(())
	}

	/// `public final boolean visitElementContent(MappedElementKind targetKind)`
	fn visit_element_content(&mut self, target_kind: MappedElementKind) -> JResult<bool> {
		if target_kind == MappedElementKind::Class {
			self.visit_class_content()?;
		} else if target_kind == MappedElementKind::Field || target_kind == MappedElementKind::Method {
			self.write_char(b' ' as u16)?;
			let desc = self.desc.clone();
			self.write_jstr(desc.as_ref())?;
			self.write_char(b'\n' as u16)?;
		} else {
			self.write_char(b'\n' as u16)?;
		}

		Ok(true)
	}

	/// `public void visitComment(MappedElementKind targetKind, String comment)`
	fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
		let units = &*comment.as_utf16();
		let len = units.len() as i32;
		let to_escape = &*TO_ESCAPE.as_utf16();
		let escaped = &*ESCAPED.as_utf16();
		let mut start = 0;

		while start < len {
			let pos = index_of_char_from(units, b'\n' as u16, start);
			let end = if pos >= 0 { pos } else { len };

			self.write_indent(target_kind.level())?;
			self.write_str("COMMENT")?;

			if end > start {
				self.write_char(b' ' as u16)?;

				for i in start..end {
					let c = units[i as usize];

					if let Some(idx) = to_escape.iter().position(|&e| e == c) {
						if i > start {
							self.write_region(comment, start, i - start)?;
						}
						self.write_char(b'\\' as u16)?;
						self.write_char(escaped[idx])?;
						start = i + 1;
					}
				}

				if start < end {
					self.write_region(comment, start, end - start)?;
				}
			}

			self.write_char(b'\n' as u16)?;

			start = end + 1;
			if pos < 0 {
				break;
			}
		}
		Ok(())
	}
}

impl MappingWriter for EnigmaWriterBase {
	/// `public void close()`; overridden by `EnigmaDirWriter`.
	fn close(&mut self) -> JResult<()> {
		match self.kind {
			EnigmaWriterBaseKind::EnigmaFileWriter => self.close_base(),
			EnigmaWriterBaseKind::EnigmaDirWriter(_) => EnigmaDirWriter::close(self),
		}
	}
}

#[cfg(test)]
mod tests {
	//! `ops.txt` is replayed against `EnigmaFileWriter` (whose `visitClassContent()` is just
	//! `writeMismatchedOrMissingClasses()`, so it exercises the whole base); `expected.txt` is
	//! what the real 0.8.0 `EnigmaFileWriter` wrote for the same calls
	//! (`EnigmaWriterBaseDump.jsh`).

	use std::cell::RefCell;
	use std::rc::Rc;

	use jadx_java::java::exceptions::java_try;

	use super::*;

	const OPS: &str = include_str!("testdata/enigma_writer_base/ops.txt");
	const EXPECTED: &[u8] = include_bytes!("testdata/enigma_writer_base/expected.txt");

	#[derive(Clone, Default)]
	struct Sink(Rc<RefCell<Vec<u8>>>);

	impl OutputStream for Sink {
		fn write(&mut self, b: i32) -> JResult<()> {
			self.0.borrow_mut().push(b as u8);
			Ok(())
		}
	}

	/// Decodes the fixture escapes (`\n \t \r \0 \\ \uXXXX`; `-` = null).
	fn unesc(s: &str) -> Option<JStr> {
		if s == "-" {
			return None;
		}
		let chars: Vec<char> = s.chars().collect();
		let mut out: Vec<u16> = Vec::new();
		let mut i = 0;
		while i < chars.len() {
			let c = chars[i];
			if c != '\\' {
				let mut buf = [0u16; 2];
				out.extend_from_slice(c.encode_utf16(&mut buf));
				i += 1;
				continue;
			}
			i += 1;
			match chars[i] {
				'n' => out.push(b'\n' as u16),
				't' => out.push(b'\t' as u16),
				'r' => out.push(b'\r' as u16),
				'0' => out.push(0),
				'\\' => out.push(b'\\' as u16),
				'u' => {
					let hex: String = chars[i + 1..i + 5].iter().collect();
					out.push(u16::from_str_radix(&hex, 16).unwrap());
					i += 4;
				}
				n => panic!("bad escape {n}"),
			}
			i += 1;
		}
		Some(JStr::from_utf16(&out))
	}

	fn kind(s: &str) -> MappedElementKind {
		match s {
			"CLASS" => MappedElementKind::Class,
			"FIELD" => MappedElementKind::Field,
			"METHOD" => MappedElementKind::Method,
			"METHOD_ARG" => MappedElementKind::MethodArg,
			"METHOD_VAR" => MappedElementKind::MethodVar,
			_ => panic!("bad kind {s}"),
		}
	}

	fn new_writer() -> (EnigmaWriterBase, Sink) {
		let sink = Sink::default();
		let w = EnigmaWriterBase::new_kind(EnigmaWriterBaseKind::EnigmaFileWriter, Some(Box::new(sink.clone()))).unwrap();
		(w, sink)
	}

	type Scenario = (EnigmaWriterBase, Sink, Vec<String>);

	fn finish(out: &mut Vec<u8>, cur: &mut Option<Scenario>) {
		if let Some((_, sink, rets)) = cur.take() {
			out.extend_from_slice(format!("returns: {}\n", rets.join(",")).as_bytes());
			out.extend_from_slice(&sink.0.borrow());
			out.extend_from_slice(b"--- end\n");
		}
	}

	fn replay() -> JResult<Vec<u8>> {
		let mut out: Vec<u8> = Vec::new();
		let mut cur: Option<Scenario> = None;

		for line in OPS.lines() {
			if line.starts_with('#') || line.is_empty() {
				continue;
			}
			if line.starts_with("=== ") {
				finish(&mut out, &mut cur);
				out.extend_from_slice(line.as_bytes());
				out.push(b'\n');
				let (w, sink) = new_writer();
				cur = Some((w, sink, Vec::new()));
				continue;
			}
			let p: Vec<&str> = line.split('\t').collect();
			let (w, _, rets) = cur.as_mut().unwrap();
			let num = |i: usize| p[i].parse::<i32>().unwrap();
			match p[0] {
				"H" => {
					rets.push(format!("H{}", w.visit_header()?));
					w.visit_namespaces(&JStr::from("src"), &[JStr::from("dst")])?;
				}
				"C" => rets.push(format!("C{}", w.visit_class(&unesc(p[1]).unwrap())?)),
				"F" => rets.push(format!("F{}", w.visit_field(&unesc(p[1]).unwrap(), unesc(p[2]).as_ref())?)),
				"M" => rets.push(format!("M{}", w.visit_method(&unesc(p[1]).unwrap(), unesc(p[2]).as_ref())?)),
				"A" => rets.push(format!("A{}", w.visit_method_arg(num(1), num(2), unesc(p[3]).as_ref())?)),
				"V" => rets.push(format!("V{}", w.visit_method_var(num(1), num(2), num(3), num(4), unesc(p[5]).as_ref())?)),
				"D" => w.visit_dst_name(kind(p[1]), num(2), &unesc(p[3]).unwrap())?,
				"E" => rets.push(format!("E{}", w.visit_element_content(kind(p[1]))?)),
				"K" => w.visit_comment(kind(p[1]), &unesc(p[2]).unwrap())?,
				"X" => rets.push(format!("X{}", w.visit_end()?)),
				op => panic!("bad op {op}"),
			}
		}
		finish(&mut out, &mut cur);
		let flags: Vec<&str> = FLAGS.iter().map(|f| f.name()).collect();
		out.extend_from_slice(format!("flags: [{}]\n", flags.join(", ")).as_bytes());
		Ok(out)
	}

	#[test]
	fn replay_matches_real_library() {
		let out = replay().unwrap();
		assert_eq!(String::from_utf8_lossy(&out), String::from_utf8_lossy(EXPECTED));
		assert_eq!(out, EXPECTED);
	}

	#[test]
	fn get_next_outer_end_cases() {
		let g = |s: &str, p: i32| get_next_outer_end(&JStr::from(s), p);
		assert_eq!(g("a$b$c", 0), 1);
		assert_eq!(g("a$b$c", 1), 3);
		assert_eq!(g("a$b$c", 3), -1);
		assert_eq!(g("$a", 0), -1);
		assert_eq!(g("pkg/$P$I", 0), 6);
		assert_eq!(g("abc", 0), -1);
		assert_eq!(g("ab", 5), -1);
	}

	fn thrown<R>(f: impl FnOnce() -> JResult<R>) -> String {
		match java_try(f) {
			Err(t) => format!("{t}"),
			Ok(_) => panic!("expected an exception"),
		}
	}

	/// Messages printed by jshell (`-XX:+ShowCodeDetailsInExceptionMessages`) for an
	/// `EnigmaDirWriter` before its first class file (writer null) and a `BufferedWriter` sink.
	#[test]
	fn null_writer_and_null_string_npes() {
		let f = JStr::from("f");
		let i = JStr::from("I");
		let null_writer = |call: &str| {
			format!("java.lang.NullPointerException: Cannot invoke \"java.io.Writer.{call}\" because \"this.writer\" is null")
		};
		let unopened = || EnigmaWriterBase::new_kind(EnigmaWriterBaseKind::EnigmaFileWriter, None).unwrap();

		let mut w = unopened();
		assert_eq!(thrown(|| w.visit_field(&f, Some(&i))), null_writer("write(String)"));
		let mut w = unopened();
		assert_eq!(thrown(|| w.visit_method_arg(0, 1, None)), null_writer("write(int)"));
		let mut w = unopened();
		assert_eq!(thrown(|| w.visit_dst_name(MappedElementKind::Field, 0, &f)), null_writer("write(int)"));
		let mut w = unopened();
		assert_eq!(thrown(|| w.visit_comment(MappedElementKind::Class, &f)), null_writer("write(String)"));
		let mut w = unopened();
		assert_eq!(thrown(|| w.visit_element_content(MappedElementKind::MethodArg)), null_writer("write(int)"));
		let mut w = unopened();
		assert_eq!(thrown(|| w.close_base()), null_writer("close()"));

		let (mut w, _) = new_writer();
		assert_eq!(
			thrown(|| w.visit_element_content(MappedElementKind::Field)),
			"java.lang.NullPointerException: Cannot invoke \"String.length()\" because \"str\" is null"
		);
		let (mut w, _) = new_writer();
		assert_eq!(
			thrown(|| w.visit_element_content(MappedElementKind::Class)),
			"java.lang.NullPointerException: Cannot invoke \"String.indexOf(int, int)\" because \"name\" is null"
		);
	}
}
