// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/srg/TsrgFileWriter.java
//! `public final class TsrgFileWriter implements MappingWriter` (TSRG and, with `tsrg2`, TSRG v2;
//! PORTING.md resolved question 19n), checked against the 0.8.0 jar with `javap -c -p` and
//! jshell (`testdata/TsrgWriterDump.jsh` → `testdata/tsrg_writer_dump.txt`).
//!
//! The Java `Writer` is the `Box<dyn OutputStream>` of `MappingWriter.create` in the port: every
//! `write(String)` is encoded as UTF-8 (`String.getBytes(UTF_8)`; a lone surrogate becomes `?`).
//! A `null` string reaching `write` throws the NPE of `BufferedWriter.write(String)` (the writer
//! `Files.newBufferedWriter` returns), not `StringWriter`'s `"null"` text.
//!
//! The jar keeps `assert tsrg2;` in the `METHOD_ARG` / `METHOD_VAR` branches of
//! `visitElementContent`; assertions are disabled at runtime (no `-ea`), so they have no effect.

use jadx_java::java::exceptions::{throw, JavaThrowable, ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION, NULL_POINTER_EXCEPTION};
use jadx_java::java::io::{get_bytes, Charset, OutputStream};
use jadx_java::java::util::EnumSet;
use jadx_java::java::{JResult, JStr};

use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::mapping_writer::MappingWriter;

pub struct TsrgFileWriter {
	/// `private final Writer writer`
	writer: Box<dyn OutputStream>,
	/// `private final boolean tsrg2`
	tsrg2: bool,
	cls_src_name: Option<JStr>,
	member_src_name: Option<JStr>,
	member_src_desc: Option<JStr>,
	arg_src_name: Option<JStr>,
	/// `private String[] dstNames` (null until `visitNamespaces`)
	dst_names: Option<Vec<Option<JStr>>>,
	has_any_dst_names: bool,
	/// `private int lvIndex = -1`
	lv_index: i32,
	class_content_visit_pending: bool,
	method_content_visit_pending: bool,
}

impl TsrgFileWriter {
	/// `public TsrgFileWriter(Writer writer, boolean tsrg2)`
	pub fn new(writer: Box<dyn OutputStream>, tsrg2: bool) -> TsrgFileWriter {
		TsrgFileWriter {
			writer,
			tsrg2,
			cls_src_name: None,
			member_src_name: None,
			member_src_desc: None,
			arg_src_name: None,
			dst_names: None,
			has_any_dst_names: false,
			lv_index: -1,
			class_content_visit_pending: false,
			method_content_visit_pending: false,
		}
	}

	/// `private static final Set<MappingFlag> tsrgFlags = EnumSet.of(NEEDS_ELEMENT_UNIQUENESS, NEEDS_SRC_METHOD_DESC)`
	fn tsrg_flags() -> EnumSet<MappingFlag> {
		let mut flags = EnumSet::none_of();
		flags.add(MappingFlag::NeedsElementUniqueness);
		flags.add(MappingFlag::NeedsSrcMethodDesc);
		flags
	}

	/// `tsrg2Flags = EnumSet.copyOf(tsrgFlags)` + `NEEDS_SRC_FIELD_DESC`
	fn tsrg2_flags() -> EnumSet<MappingFlag> {
		let mut flags = TsrgFileWriter::tsrg_flags();
		flags.add(MappingFlag::NeedsSrcFieldDesc);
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

	/// `private void writeTab()`: `writer.write('\t')`.
	fn write_tab(&mut self) -> JResult<()> {
		self.writer.write(b'\t' as i32)
	}

	/// `private void writeSpace()`: `writer.write(' ')`.
	fn write_space(&mut self) -> JResult<()> {
		self.writer.write(b' ' as i32)
	}

	/// `private void writeLn()`: `writer.write('\n')`.
	fn write_ln(&mut self) -> JResult<()> {
		self.writer.write(b'\n' as i32)
	}

	/// `this.dstNames` dereferenced by an array operation `op`. A null array is unreachable in
	/// `visitElementContent` (every use follows `hasAnyDstNames`, which only a successful
	/// `visitDstName` sets, or a `write(null)` that throws first); the NPE keeps the JDK's
	/// helpful-message shape.
	fn dst_names_ref(&self, op: &str) -> &Vec<Option<JStr>> {
		match self.dst_names.as_ref() {
			Some(dst_names) => dst_names,
			None => throw(JavaThrowable::new(
				&NULL_POINTER_EXCEPTION,
				format!("Cannot {} because \"this.dstNames\" is null", op),
			)),
		}
	}

	/// `Arrays.fill(this.dstNames, value)`
	fn fill_dst_names(&mut self, value: Option<JStr>) {
		self.dst_names_ref("read the array length");
		if let Some(dst_names) = self.dst_names.as_mut() {
			dst_names.fill(value);
		}
	}
}

impl MappingVisitor for TsrgFileWriter {
	fn get_flags(&self) -> EnumSet<MappingFlag> {
		if self.tsrg2 {
			TsrgFileWriter::tsrg2_flags()
		} else {
			TsrgFileWriter::tsrg_flags()
		}
	}

	fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
		self.dst_names = Some(vec![None; dst_namespaces.len()]);

		if self.tsrg2 {
			self.write_str("tsrg2 ")?;
			self.write(Some(src_namespace))?;

			for dst_namespace in dst_namespaces {
				self.write_space()?;
				self.write(Some(dst_namespace))?;
			}

			self.write_ln()?;
		}

		Ok(())
	}

	fn visit_metadata(&mut self, key: &JStr, value: Option<&JStr>) -> JResult<()> {
		Ok(())
	}

	fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
		self.cls_src_name = Some(src_name.clone());
		self.has_any_dst_names = false;

		Ok(true)
	}

	fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		self.member_src_name = Some(src_name.clone());
		self.member_src_desc = src_desc.cloned();
		self.has_any_dst_names = false;

		Ok(true)
	}

	fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		let Some(src_desc) = src_desc else {
			return Ok(false);
		};

		self.member_src_name = Some(src_name.clone());
		self.member_src_desc = Some(src_desc.clone());
		self.has_any_dst_names = false;

		Ok(true)
	}

	fn visit_method_arg(&mut self, arg_position: i32, lv_index: i32, src_name: Option<&JStr>) -> JResult<bool> {
		if !self.tsrg2 {
			return Ok(false);
		}

		self.lv_index = lv_index;
		self.arg_src_name = src_name.cloned();
		self.has_any_dst_names = false;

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

	/// `MappingWriter.visitEnd()` default: `close(); return true;`.
	fn visit_end(&mut self) -> JResult<bool> {
		self.close()?;
		Ok(true)
	}

	/// Declares no checked exception; the array NPE / AIOOBE unwind.
	fn visit_dst_name(&mut self, target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()> {
		if !self.tsrg2 && namespace != 0 {
			return Ok(());
		}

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
		self.has_any_dst_names = true; // `hasAnyDstNames |= name != null`

		Ok(())
	}

	fn visit_element_content(&mut self, target_kind: MappedElementKind) -> JResult<bool> {
		if self.class_content_visit_pending && target_kind != MappedElementKind::Class && self.has_any_dst_names {
			let member_or_arg_dst_names = self.dst_names_ref("invoke \"Object.clone()\"").clone();
			let cls_src_name = self.cls_src_name.clone();
			self.fill_dst_names(cls_src_name);
			self.visit_element_content(MappedElementKind::Class)?;
			self.class_content_visit_pending = false;
			self.dst_names = Some(member_or_arg_dst_names);
		}

		if self.method_content_visit_pending && target_kind == MappedElementKind::MethodArg && self.has_any_dst_names {
			let arg_dst_names = self.dst_names_ref("invoke \"Object.clone()\"").clone();
			let member_src_name = self.member_src_name.clone();
			self.fill_dst_names(member_src_name);
			self.visit_element_content(MappedElementKind::Method)?;
			self.method_content_visit_pending = false;
			self.dst_names = Some(arg_dst_names);
		}

		let mut src_name: Option<JStr> = None;

		match target_kind {
			MappedElementKind::Class => {
				if !self.has_any_dst_names {
					self.class_content_visit_pending = true;
					return Ok(true);
				}

				src_name = self.cls_src_name.clone();
			}
			MappedElementKind::Field | MappedElementKind::Method => {
				if !self.has_any_dst_names {
					if target_kind == MappedElementKind::Method {
						self.method_content_visit_pending = true;
						return Ok(self.tsrg2);
					}

					return Ok(false);
				}

				src_name = self.member_src_name.clone();
				self.write_tab()?;
			}
			MappedElementKind::MethodArg => {
				// assert tsrg2;
				if !self.has_any_dst_names {
					return Ok(false);
				}

				src_name = self.arg_src_name.clone();
				self.write_tab()?;
				self.write_tab()?;
				let lv_index = JStr::from(self.lv_index.to_string().as_str());
				self.write(Some(&lv_index))?;
				self.write_space()?;
				// fall through to METHOD_VAR: assert tsrg2;
			}
			MappedElementKind::MethodVar => {
				// assert tsrg2;
			}
		}

		self.write(src_name.as_ref())?;

		if target_kind == MappedElementKind::Method
			|| (target_kind == MappedElementKind::Field && self.tsrg2 && self.member_src_desc.is_some())
		{
			self.write_space()?;
			let member_src_desc = self.member_src_desc.clone();
			self.write(member_src_desc.as_ref())?;
		}

		let dst_ns_count = if self.tsrg2 {
			self.dst_names_ref("read the array length").len()
		} else {
			1
		};

		for i in 0..dst_ns_count {
			let dst_names = self.dst_names_ref("load from object array");
			if i >= dst_names.len() {
				throw(JavaThrowable::new(
					&ARRAY_INDEX_OUT_OF_BOUNDS_EXCEPTION,
					format!("Index {} out of bounds for length {}", i, dst_names.len()),
				));
			}
			let dst_name = dst_names[i].clone();
			self.write_space()?;
			let name = if dst_name.is_some() { dst_name } else { src_name.clone() };
			self.write(name.as_ref())?;
		}

		self.write_ln()?;

		self.fill_dst_names(None);

		Ok(target_kind == MappedElementKind::Class || (self.tsrg2 && target_kind == MappedElementKind::Method))
	}

	fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
		Ok(())
	}
}

impl MappingWriter for TsrgFileWriter {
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

	/// The jsh `scenario(tsrg2)`.
	fn scenario(l: &mut String, tsrg2: bool) {
		use MappedElementKind::{Class as CLS, Field as FLD, Method as MTH, MethodArg as ARG};
		writeln!(l, "=== tsrg2={}", tsrg2).unwrap();
		let sink = Sink::default();
		let mut w = TsrgFileWriter::new(Box::new(sink.clone()), tsrg2);
		let w = &mut w;
		step(l, "flags", || Ok(flags_text(w.get_flags())));
		step(l, "header", || w.visit_header());
		step(l, "namespaces", || w.visit_namespaces(&s("obf"), &[s("srg"), s("mcp")]).map(|_| NULL));
		step(l, "meta", || w.visit_metadata(&s("k"), Some(&s("v"))).map(|_| NULL));
		step(l, "content", || w.visit_content());
		// class with dst names in both namespaces
		step(l, "class a", || w.visit_class(&s("a")));
		step(l, "dst cls 0", || w.visit_dst_name(CLS, 0, &s("net/A")).map(|_| NULL));
		step(l, "dst cls 1", || w.visit_dst_name(CLS, 1, &s("pkg/A")).map(|_| NULL));
		step(l, "content cls a", || w.visit_element_content(CLS));
		step(l, "comment", || w.visit_comment(CLS, &s("doc")).map(|_| NULL));
		step(l, "field b", || w.visit_field(&s("b"), Some(&s("I"))));
		step(l, "content fld nodst", || w.visit_element_content(FLD));
		step(l, "field b2", || w.visit_field(&s("b"), Some(&s("I"))));
		step(l, "dst fld 1", || w.visit_dst_name(FLD, 1, &s("count")).map(|_| NULL));
		step(l, "dstdesc fld 0", || w.visit_dst_desc(FLD, 0, &s("J")).map(|_| NULL));
		step(l, "content fld b", || w.visit_element_content(FLD));
		step(l, "field c nodesc", || w.visit_field(&s("c"), None));
		step(l, "dst fld c 0", || w.visit_dst_name(FLD, 0, &s("field_c")).map(|_| NULL));
		step(l, "content fld c", || w.visit_element_content(FLD));
		step(l, "method d nodesc", || w.visit_method(&s("d"), None));
		step(l, "method d", || w.visit_method(&s("d"), Some(&s("(I)V"))));
		step(l, "dst mth 0", || w.visit_dst_name(MTH, 0, &s("func_d")).map(|_| NULL));
		step(l, "dst mth 1", || w.visit_dst_name(MTH, 1, &s("run")).map(|_| NULL));
		step(l, "content mth d", || w.visit_element_content(MTH));
		if tsrg2 {
			step(l, "arg 0", || w.visit_method_arg(0, 1, Some(&s("p"))));
			step(l, "dst arg 1", || w.visit_dst_name(ARG, 1, &s("value")).map(|_| NULL));
			step(l, "content arg", || w.visit_element_content(ARG));
			step(l, "arg nodst", || w.visit_method_arg(1, 2, Some(&s("q"))));
			step(l, "content arg nodst", || w.visit_element_content(ARG));
		}
		step(l, "var", || w.visit_method_var(0, 1, 2, 3, Some(&s("v"))));
		// method without own dst names, args with dst names -> pending method
		step(l, "method e", || w.visit_method(&s("e"), Some(&s("(JLa;)La;"))));
		step(l, "content mth e nodst", || w.visit_element_content(MTH));
		if tsrg2 {
			step(l, "arg e", || w.visit_method_arg(0, 1, Some(&s("x"))));
			step(l, "dst arg e 0", || w.visit_dst_name(ARG, 0, &s("p_1")).map(|_| NULL));
			step(l, "content arg e", || w.visit_element_content(ARG));
			step(l, "arg e2", || w.visit_method_arg(1, 3, Some(&s("y"))));
			step(l, "dst arg e2 1", || w.visit_dst_name(ARG, 1, &s("other")).map(|_| NULL));
			step(l, "content arg e2", || w.visit_element_content(ARG));
		}
		// class without dst names -> pending class, emitted by a member
		step(l, "class f", || w.visit_class(&s("f")));
		step(l, "content cls f nodst", || w.visit_element_content(CLS));
		step(l, "method g", || w.visit_method(&s("g"), Some(&s("()V"))));
		step(l, "content mth g nodst", || w.visit_element_content(MTH));
		if tsrg2 {
			step(l, "arg g", || w.visit_method_arg(0, 0, Some(&s("z"))));
			step(l, "dst arg g 1", || w.visit_dst_name(ARG, 1, &s("self")).map(|_| NULL));
			step(l, "content arg g", || w.visit_element_content(ARG));
		}
		step(l, "field h", || w.visit_field(&s("h"), Some(&s("Lf;"))));
		step(l, "dst fld h 1", || w.visit_dst_name(FLD, 1, &s("inst")).map(|_| NULL));
		step(l, "content fld h", || w.visit_element_content(FLD));
		// pending class flushed by a field
		step(l, "class i", || w.visit_class(&s("i")));
		step(l, "content cls i nodst", || w.visit_element_content(CLS));
		step(l, "field j", || w.visit_field(&s("j"), Some(&s("Z"))));
		step(l, "dst fld j 0", || w.visit_dst_name(FLD, 0, &s("flag")).map(|_| NULL));
		step(l, "content fld j", || w.visit_element_content(FLD));
		// pending class, member without names -> nothing written
		step(l, "class k", || w.visit_class(&s("k")));
		step(l, "content cls k nodst", || w.visit_element_content(CLS));
		step(l, "field l", || w.visit_field(&s("l"), Some(&s("I"))));
		step(l, "content fld l", || w.visit_element_content(FLD));
		step(l, "class m", || w.visit_class(&s("m\u{e9}\u{1F600}")));
		step(l, "dst cls m 1", || w.visit_dst_name(CLS, 1, &s("\u{4e2d}/M")).map(|_| NULL));
		step(l, "content cls m", || w.visit_element_content(CLS));
		step(l, "dst oob", || w.visit_dst_name(CLS, 2, &s("x")).map(|_| NULL));
		step(l, "dst neg", || w.visit_dst_name(CLS, -1, &s("x")).map(|_| NULL));
		assert!(!*sink.closed.borrow());
		step(l, "end", || w.visit_end());
		assert!(*sink.closed.borrow());
		write!(l, "OUTPUT:\n{}END\n", sink.text()).unwrap();
	}

	/// Replays `testdata/TsrgWriterDump.jsh` and compares with the real mapping-io 0.8.0 output.
	#[test]
	fn matches_mapping_io_transcript() {
		use MappedElementKind::{Class as CLS, Method as MTH, MethodArg as ARG, MethodVar as VAR};
		let mut log = String::new();
		let l = &mut log;
		scenario(l, false);
		scenario(l, true);

		// --- tsrg2 header with no dst namespaces
		l.push_str("=== nodst\n");
		let sink2 = Sink::default();
		let mut w2 = TsrgFileWriter::new(Box::new(sink2.clone()), true);
		let w2 = &mut w2;
		step(l, "namespaces", || w2.visit_namespaces(&s("src"), &[]).map(|_| NULL));
		step(l, "class a", || w2.visit_class(&s("a")));
		step(l, "dst cls 0", || w2.visit_dst_name(CLS, 0, &s("b")).map(|_| NULL));
		step(l, "content cls", || w2.visit_element_content(CLS));
		step(l, "close", || w2.close().map(|_| NULL));
		write!(l, "OUTPUT:\n{}END\n", sink2.text()).unwrap();

		// --- null paths through a BufferedWriter (Files.newBufferedWriter)
		l.push_str("=== npe\n");
		let sink3 = Sink::default();
		let mut w3 = TsrgFileWriter::new(Box::new(sink3.clone()), true);
		let w3 = &mut w3;
		step(l, "dst nons", || w3.visit_dst_name(CLS, 0, &s("X")).map(|_| NULL));
		step(l, "namespaces", || w3.visit_namespaces(&s("src"), &[s("dst")]).map(|_| NULL));
		step(l, "dst cls noclass", || w3.visit_dst_name(CLS, 0, &s("X")).map(|_| NULL));
		step(l, "content cls noclass", || w3.visit_element_content(CLS));
		step(l, "class a", || w3.visit_class(&s("a")));
		step(l, "dst cls a", || w3.visit_dst_name(CLS, 0, &s("A")).map(|_| NULL));
		step(l, "content cls a", || w3.visit_element_content(CLS));
		step(l, "method b", || w3.visit_method(&s("b"), Some(&s("()V"))));
		step(l, "dst mth b", || w3.visit_dst_name(MTH, 0, &s("B")).map(|_| NULL));
		step(l, "content mth b", || w3.visit_element_content(MTH));
		step(l, "arg nullname", || w3.visit_method_arg(0, 1, None));
		step(l, "dst arg", || w3.visit_dst_name(ARG, 0, &s("p")).map(|_| NULL));
		step(l, "content arg", || w3.visit_element_content(ARG));
		step(l, "content var", || w3.visit_element_content(VAR));
		step(l, "close", || w3.close().map(|_| NULL));
		write!(l, "OUTPUT:\n{}END\n", sink3.text()).unwrap();

		// --- tsrg1: METHOD_ARG content without tsrg2 (assertions disabled), null arg name
		l.push_str("=== tsrg1 arg\n");
		let sink4 = Sink::default();
		let mut w4 = TsrgFileWriter::new(Box::new(sink4.clone()), false);
		let w4 = &mut w4;
		step(l, "namespaces", || w4.visit_namespaces(&s("src"), &[s("dst")]).map(|_| NULL));
		step(l, "class a", || w4.visit_class(&s("a")));
		step(l, "content cls nodst", || w4.visit_element_content(CLS));
		step(l, "method b", || w4.visit_method(&s("b"), Some(&s("()V"))));
		step(l, "content mth nodst", || w4.visit_element_content(MTH));
		step(l, "dst arg 0", || w4.visit_dst_name(ARG, 0, &s("p")).map(|_| NULL));
		step(l, "content arg", || w4.visit_element_content(ARG));
		step(l, "close", || w4.close().map(|_| NULL));
		write!(l, "OUTPUT:\n{}END\n", sink4.text()).unwrap();

		assert_eq!(log, include_str!("testdata/tsrg_writer_dump.txt"));
	}

	#[test]
	fn lone_surrogate_encodes_as_question_mark() {
		let sink = Sink::default();
		let mut w = TsrgFileWriter::new(Box::new(sink.clone()), false);
		w.visit_namespaces(&s("src"), &[s("dst")]).unwrap();
		w.visit_class(&JStr::from_utf16(&[0x61, 0xD800])).unwrap();
		w.visit_dst_name(MappedElementKind::Class, 0, &s("b")).unwrap();
		w.visit_element_content(MappedElementKind::Class).unwrap();
		assert_eq!(sink.text(), "a? b\n");
	}
}
