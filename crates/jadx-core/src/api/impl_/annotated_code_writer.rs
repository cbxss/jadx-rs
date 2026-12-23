// Ported from jadx-core/src/main/java/jadx/api/impl/AnnotatedCodeWriter.java

//! Java `public class AnnotatedCodeWriter extends SimpleCodeWriter implements ICodeWriter`.
//!
//! PORTING.md resolved question 5 (subclass mechanics): `SimpleCodeWriter` is one value struct
//! whose `kind: SimpleCodeWriterKind` names the subclass; `SimpleCodeWriterKind::AnnotatedCodeWriter(
//! AnnotatedCodeWriter)` carries this file's fields. The constructor `AnnotatedCodeWriter::new(..)`
//! returns the `SimpleCodeWriter` base (Java's `super(args)` is `SimpleCodeWriter::new_kind`). The
//! bodies of the overrides live here as associated functions taking the base
//! (`this: &mut SimpleCodeWriter`); `simple_code_writer.rs` matches on the kind (in its
//! `impl ICodeWriter for SimpleCodeWriter` and in its protected `add_line` / `add_line_indent`)
//! and delegates here.
//!
//! Inherited protected fields (`buf`, `indentStr`, `newLineStr`) are read on the base:
//! `this.buf` (`Option<ChunkedBuilder>`, OWNERSHIP.tsv: assigned null in `finish`), `this.indent_str`,
//! `this.new_line_str`.
//!
//! Construction order: Java's `super(args)` may call the overridden `add(String)` (when
//! `insertLineNumbers`), which bumps `offset` before this class's field initializers run.
//! `offset` has no initializer, so the bump survives; `line = 1` and the empty maps are assigned
//! afterwards but `add` never touches them. Building the payload with `offset: 0, line: 1` first
//! and letting `new_kind` dispatch `add` through the kind gives the same final state.

use std::any::Any;
use std::collections::BTreeMap;

use crate::api::i_code_info::ICodeInfo;
use crate::api::i_code_writer::ICodeWriter;
use crate::api::impl_::annotated_code_info::AnnotatedCodeInfo;
use crate::api::impl_::simple_code_writer::{SimpleCodeWriter, SimpleCodeWriterKind};
use crate::api::jadx_args::JadxArgs;
use crate::api::metadata::annotations::node_declare_ref::NodeDeclareRef;
use crate::api::metadata::i_code_annotation::ICodeAnnotation;
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::utils::string_utils;
use crate::ir::Shared;
use crate::java::util::HashMap;
use crate::java::JStr;

/// Java `AnnotatedCodeWriter` payload: the subclass's own fields. Inherited `SimpleCodeWriter`
/// state lives in the base struct.
pub struct AnnotatedCodeWriter {
	/// Java `private int line = 1`.
	line: i32,
	/// Java `private int offset`.
	offset: i32,
	/// Java `private Map<Integer, ICodeAnnotation> annotations = Collections.emptyMap()`.
	/// OWNERSHIP.tsv: `(empty)|HashMap`. The empty immutable map is never mutated (it is replaced
	/// before the first `put`), so an empty `HashMap` stands in for `Collections.emptyMap()`.
	annotations: HashMap<i32, Shared<dyn ICodeAnnotation>>,
	/// Java `private Map<Integer, Integer> lineMap = Collections.emptyMap()`.
	/// OWNERSHIP.tsv: `(empty)|TreeMap`; `Integer` natural order equals `i32` order, so the plain
	/// `BTreeMap<i32, i32>` order is Java's comparator.
	line_map: BTreeMap<i32, i32>,
}

/// Java's implicit cast of `this` to the subclass: the base must hold the
/// `AnnotatedCodeWriter` kind when an override body is entered.
fn data(this: &SimpleCodeWriter) -> &AnnotatedCodeWriter {
	match &this.kind {
		SimpleCodeWriterKind::AnnotatedCodeWriter(d) => d,
		_ => panic!("ClassCastException: SimpleCodeWriter cannot be cast to AnnotatedCodeWriter"),
	}
}

fn data_mut(this: &mut SimpleCodeWriter) -> &mut AnnotatedCodeWriter {
	match &mut this.kind {
		SimpleCodeWriterKind::AnnotatedCodeWriter(d) => d,
		_ => panic!("ClassCastException: SimpleCodeWriter cannot be cast to AnnotatedCodeWriter"),
	}
}

/// Java `buf` field read: `buf` is only null after `finish()`; using it then is Java's NPE.
fn buf_mut(this: &mut SimpleCodeWriter) -> &mut crate::java::ChunkedBuilder {
	this.buf.as_mut().expect("NPE: SimpleCodeWriter.buf is null (writer already finished)")
}

/// `buf.append(src.buf)`; `take`: moves `src.buf`.
fn append_buf(this: &mut SimpleCodeWriter, src: &mut dyn ICodeWriter, take: bool) {
	if take {
		buf_mut(this).append_owned(src.take_raw_buf());
	} else {
		buf_mut(this).append_builder(src.get_raw_buf());
	}
}

impl AnnotatedCodeWriter {
	/// Java `public AnnotatedCodeWriter(JadxArgs args)`: `super(args)`.
	pub fn new(args: &JadxArgs) -> SimpleCodeWriter {
		SimpleCodeWriter::new_kind(
			SimpleCodeWriterKind::AnnotatedCodeWriter(AnnotatedCodeWriter {
				line: 1,
				offset: 0,
				annotations: HashMap::new(),
				line_map: BTreeMap::new(),
			}),
			args,
		)
	}

	/// Java `@Override public boolean isMetadataSupported()`.
	pub fn is_metadata_supported(_this: &SimpleCodeWriter) -> bool {
		true
	}

	/// Java `@Override public AnnotatedCodeWriter addMultiLine(String str)`.
	pub fn add_multi_line<'a>(this: &'a mut SimpleCodeWriter, str: &JStr) -> &'a mut SimpleCodeWriter {
		if str.contains(&this.new_line_str) {
			let repl = this.new_line_str.concat(&this.indent_str);
			let replaced = str.replace(&this.new_line_str, &repl);
			buf_mut(this).append(&replaced);
			let count = string_utils::count_matches(str, &this.new_line_str);
			let d = data_mut(this);
			d.line = d.line.wrapping_add(count);
			d.offset = 0;
		} else {
			buf_mut(this).append(str);
		}
		this
	}

	/// Java `@Override public AnnotatedCodeWriter add(String str)`.
	pub fn add_string<'a>(this: &'a mut SimpleCodeWriter, str: &JStr) -> &'a mut SimpleCodeWriter {
		buf_mut(this).append(str);
		let d = data_mut(this);
		d.offset = d.offset.wrapping_add(str.len_utf16() as i32);
		this
	}

	/// Java `@Override public AnnotatedCodeWriter add(char c)`.
	pub fn add_char(this: &mut SimpleCodeWriter, c: u16) -> &mut SimpleCodeWriter {
		buf_mut(this).append_char(c);
		let d = data_mut(this);
		d.offset = d.offset.wrapping_add(1);
		this
	}

	/// Java `@Override public ICodeWriter add(ICodeWriter cw)`.
	///
	/// `cw` is a different writer object (Java never appends a writer to itself); its state is
	/// read under its lock and snapshotted before `this` is mutated. `take`: move its buffer
	/// (`ICodeWriter::add_i_code_writer_owned`).
	pub fn add_i_code_writer<'a>(
		this: &'a mut SimpleCodeWriter,
		cw: &Shared<dyn ICodeWriter>,
		take: bool,
	) -> &'a mut SimpleCodeWriter {
		if !cw.get().is_metadata_supported() {
			// JAVA: buf.append(cw.getCodeStr()); PORTING.md 31 a M2: the builder is appended
			// directly (see `SimpleCodeWriter::add_i_code_writer`).
			append_buf(this, &mut *cw.get(), take);
			return this;
		}
		// JAVA: AnnotatedCodeWriter code = (AnnotatedCodeWriter) cw;
		let code_handle: Shared<SimpleCodeWriter> = cw
			.downcast::<SimpleCodeWriter>(|w| w as &dyn Any)
			.expect("ClassCastException: ICodeWriter cannot be cast to AnnotatedCodeWriter");
		// PORTING.md 31 a M2: `code.buf` is no longer copied into a temporary string here; it is
		// appended from the builder at the end (`buf.append(code.buf)`). The null check stays up
		// front, before `this` is touched, as before.
		let (code_annotations, code_line_map, code_line, code_offset) = {
			let code = code_handle.get();
			let code_data = data(&code);
			let anns: Vec<(i32, Shared<dyn ICodeAnnotation>)> =
				code_data.annotations.iter().map(|(k, v)| (*k, v.clone())).collect();
			let lines: Vec<(i32, i32)> = code_data.line_map.iter().map(|(k, v)| (*k, *v)).collect();
			code.buf.as_ref().expect("NPE: SimpleCodeWriter.buf is null (writer already finished)");
			(anns, lines, code_data.line, code_data.offset)
		};
		{
			let d = data_mut(this);
			d.line = d.line.wrapping_sub(1);
		}
		let start_pos = this.get_length();
		for (pos, ann) in code_annotations {
			let new_pos = start_pos.wrapping_add(pos);
			AnnotatedCodeWriter::attach_annotation_i_code_annotation_int(this, ann, new_pos);
		}
		for (key, value) in code_line_map {
			let line = data(this).line;
			AnnotatedCodeWriter::attach_source_line_int_int(this, line.wrapping_add(key), value);
		}
		{
			let d = data_mut(this);
			d.line = d.line.wrapping_add(code_line);
			d.offset = code_offset;
		}
		append_buf(this, &mut *code_handle.get(), take);
		this
	}

	/// Java `@Override protected void addLine()`.
	pub(crate) fn add_line(this: &mut SimpleCodeWriter) {
		let nl = this.new_line_str.clone();
		buf_mut(this).append(&nl);
		let d = data_mut(this);
		d.line = d.line.wrapping_add(1);
		d.offset = 0;
	}

	/// Java `@Override protected AnnotatedCodeWriter addLineIndent()`.
	pub(crate) fn add_line_indent(this: &mut SimpleCodeWriter) -> &mut SimpleCodeWriter {
		let indent = this.indent_str.clone();
		buf_mut(this).append(&indent);
		let d = data_mut(this);
		d.offset = d.offset.wrapping_add(indent.len_utf16() as i32);
		this
	}

	/// Java `@Override public int getLine()`.
	pub fn get_line(this: &SimpleCodeWriter) -> i32 {
		data(this).line
	}

	/// Java `@Override public int getLineStartPos()`.
	pub fn get_line_start_pos(this: &SimpleCodeWriter) -> i32 {
		this.get_length().wrapping_sub(data(this).offset)
	}

	/// Java `@Override public void attachDefinition(ICodeNodeRef obj)`.
	/// JAVA: `if (obj == null) return;` unreachable — the `ICodeWriter.attach_definition` trait
	/// signature takes a non-null `CodeNodeRef` (PORTING.md rule 3).
	pub fn attach_definition(this: &mut SimpleCodeWriter, obj: CodeNodeRef) {
		let ann: Shared<dyn ICodeAnnotation> = Shared::new(NodeDeclareRef::new(obj)).upcast(|a| a as _);
		AnnotatedCodeWriter::attach_annotation_i_code_annotation(this, ann);
	}

	/// Java `@Override public void attachAnnotation(ICodeAnnotation obj)`.
	/// JAVA: `if (obj == null) return;` unreachable — the trait signature takes a non-null handle.
	pub fn attach_annotation_i_code_annotation(this: &mut SimpleCodeWriter, obj: Shared<dyn ICodeAnnotation>) {
		let pos = this.get_length();
		AnnotatedCodeWriter::attach_annotation_i_code_annotation_int(this, obj, pos);
	}

	/// Java `@Override public void attachLineAnnotation(ICodeAnnotation obj)`.
	/// JAVA: `if (obj == null) return;` unreachable — the trait signature takes a non-null handle.
	pub fn attach_line_annotation(this: &mut SimpleCodeWriter, obj: Shared<dyn ICodeAnnotation>) {
		let pos = AnnotatedCodeWriter::get_line_start_pos(this);
		AnnotatedCodeWriter::attach_annotation_i_code_annotation_int(this, obj, pos);
	}

	/// Java `private void attachAnnotation(ICodeAnnotation obj, int pos)`.
	fn attach_annotation_i_code_annotation_int(
		this: &mut SimpleCodeWriter,
		obj: Shared<dyn ICodeAnnotation>,
		pos: i32,
	) {
		let d = data_mut(this);
		if d.annotations.is_empty() {
			d.annotations = HashMap::new();
		}
		d.annotations.insert(pos, obj);
	}

	/// Java `@Override public void attachSourceLine(int sourceLine)`.
	pub fn attach_source_line_int(this: &mut SimpleCodeWriter, source_line: i32) {
		if source_line == 0 {
			return;
		}
		let line = data(this).line;
		AnnotatedCodeWriter::attach_source_line_int_int(this, line, source_line);
	}

	/// Java `private void attachSourceLine(int decompiledLine, int sourceLine)`.
	fn attach_source_line_int_int(this: &mut SimpleCodeWriter, decompiled_line: i32, source_line: i32) {
		let d = data_mut(this);
		if d.line_map.is_empty() {
			d.line_map = BTreeMap::new();
		}
		d.line_map.insert(decompiled_line, source_line);
	}

	/// Java `@Override public ICodeInfo finish()`.
	///
	/// Java hands its maps to `AnnotatedCodeInfo` by reference and nulls `buf`; the writer is
	/// unusable afterwards (any further use NPEs on `buf`), so the maps are moved out.
	pub fn finish(this: &mut SimpleCodeWriter) -> Shared<dyn ICodeInfo> {
		let code = this.take_raw_buf().finish(0);
		let d = data_mut(this);
		// Java passes its `TreeMap` lineMap by reference (sorted `getLineMapping()` order).
		let line_map = std::mem::take(&mut d.line_map);
		let annotations = std::mem::take(&mut d.annotations);
		Shared::new(AnnotatedCodeInfo::new(code, line_map, annotations)).upcast(|a| a as _)
	}

	/// Java `@Override public Map<Integer, ICodeAnnotation> getRawAnnotations()`: live view.
	pub fn get_raw_annotations(this: &SimpleCodeWriter) -> &HashMap<i32, Shared<dyn ICodeAnnotation>> {
		&data(this).annotations
	}
}
