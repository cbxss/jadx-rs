// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/enigma/EnigmaFileReader.java
//! `net.fabricmc.mappingio.format.enigma.EnigmaFileReader` (PORTING.md resolved question 19n):
//! reader for Enigma `.mapping` files (`CLASS`/`FIELD`/`METHOD`/`ARG`/`COMMENT` lines,
//! tab indentation, space-separated columns). Static utility class → free functions; overloads
//! named by OwnershipGen's rule (`read(Reader, MappingVisitor)` → `read_reader_mapping_visitor`,
//! `read(Reader, String, String, MappingVisitor)` → `read_reader_string_string_mapping_visitor`;
//! the private `ColumnFileReader` overload likewise).
//!
//! `visitor = new MemoryMappingTree()` (NEEDS_ELEMENT_UNIQUENESS) reassigns the visitor local;
//! here the visitation loop is a helper run against either the caller's visitor or the local
//! tree, and the tree is then accepted into the caller's visitor (`parentVisitor`), as Java does.
//!
//! The `assert markIdx == 1` after `reader.reset()` is not ported: Java assertions are disabled
//! by default (`$assertionsDisabled`), so it never fires in a normal JVM.

use jadx_java::java::exceptions::{throw, JavaThrowable, ILLEGAL_STATE_EXCEPTION, IO_EXCEPTION};
use jadx_java::java::io::BufferedReader;
use jadx_java::java::{JResult, JStr, JStrBuilder};

use crate::ext::mapping_io::format::column_file_reader::ColumnFileReader;
use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_util::{NS_SOURCE_FALLBACK, NS_TARGET_FALLBACK};
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::tree::memory_mapping_tree::MemoryMappingTree;

const TAB: u16 = b'\t' as u16;
const SPACE: u16 = b' ' as u16;

/// `new IOException("<msg> in line " + reader.getLineNumber())`.
fn io_exception_in_line(msg: &str, reader: &ColumnFileReader<'_, '_>) -> JavaThrowable {
	JavaThrowable::new(&IO_EXCEPTION, format!("{} in line {}", msg, reader.get_line_number()))
}

/// `String.format("%s$%s", outer, inner)`.
fn join_inner(outer: &JStr, inner: &JStr) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append(outer).append_char(b'$' as u16).append(inner);
	sb.build()
}

/// `public static void read(Reader reader, MappingVisitor visitor)`.
pub fn read_reader_mapping_visitor(reader: &mut BufferedReader<'_>, visitor: &mut dyn MappingVisitor) -> JResult<()> {
	read_reader_string_string_mapping_visitor(reader, &NS_SOURCE_FALLBACK, &NS_TARGET_FALLBACK, visitor)
}

/// `public static void read(Reader reader, String sourceNs, String targetNs, MappingVisitor visitor)`.
pub fn read_reader_string_string_mapping_visitor(
	reader: &mut BufferedReader<'_>,
	source_ns: &JStr,
	target_ns: &JStr,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	read_column_file_reader_string_string_mapping_visitor(
		&mut ColumnFileReader::new(reader, TAB, SPACE),
		source_ns,
		target_ns,
		visitor,
	)
}

/// `private static void read(ColumnFileReader reader, String sourceNs, String targetNs, MappingVisitor visitor)`.
fn read_column_file_reader_string_string_mapping_visitor(
	reader: &mut ColumnFileReader<'_, '_>,
	source_ns: &JStr,
	target_ns: &JStr,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	let flags = visitor.get_flags();

	if flags.contains(MappingFlag::NeedsElementUniqueness) {
		// parentVisitor = visitor; visitor = new MemoryMappingTree();
		let mut tree = MemoryMappingTree::new();
		read_passes(reader, source_ns, target_ns, &mut tree, false)?;
		// ((MappingTree) visitor).accept(parentVisitor);
		return tree.accept_mapping_visitor(visitor);
	}

	let mut reader_marked = false;
	if flags.contains(MappingFlag::NeedsMultiplePasses) {
		reader.mark();
		reader_marked = true;
	}

	read_passes(reader, source_ns, target_ns, visitor, reader_marked)
}

/// The `for (;;)` visitation loop of the private `read` overload.
fn read_passes(
	reader: &mut ColumnFileReader<'_, '_>,
	source_ns: &JStr,
	target_ns: &JStr,
	visitor: &mut dyn MappingVisitor,
	reader_marked: bool,
) -> JResult<()> {
	loop {
		if visitor.visit_header()? {
			visitor.visit_namespaces(source_ns, std::slice::from_ref(target_ns))?;
		}

		if visitor.visit_content()? {
			let mut comment_sb = JStrBuilder::new();

			loop {
				if reader.next_col_string(&JStr::from("CLASS"))? {
					// class: CLASS <name-a> <name-b>
					read_class(reader, 0, None, None, &mut comment_sb, visitor)?;
				}
				if !reader.next_line(0)? {
					break;
				}
			}
		}

		if visitor.visit_end()? {
			break;
		}

		if !reader_marked {
			throw(JavaThrowable::new(
				&ILLEGAL_STATE_EXCEPTION,
				"repeated visitation requested without NEEDS_MULTIPLE_PASSES",
			));
		}

		let _mark_idx = reader.reset();
		// assert markIdx == 1; (assertions disabled, see module doc)
	}

	Ok(())
}

fn read_class(
	reader: &mut ColumnFileReader<'_, '_>,
	indent: i32,
	outer_src_class: Option<&JStr>,
	outer_dst_class: Option<&JStr>,
	comment_sb: &mut JStrBuilder,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	let src_inner_name = match reader.next_col()? {
		Some(n) if !n.is_empty() => n,
		_ => return Err(io_exception_in_line("missing class-name-a", reader)),
	};

	let mut src_name = src_inner_name.clone();

	if let Some(outer_src) = outer_src_class {
		if src_inner_name.index_of_char(b'$' as u16) < 0 {
			src_name = join_inner(outer_src, &src_inner_name);
		}
	}

	let mut dst_inner_name = reader.next_col()?;
	let mut dst_name = dst_inner_name.clone();

	// merge with outer name if available
	if outer_dst_class.is_some() || (dst_inner_name.is_some() && outer_src_class.is_some()) {
		if dst_inner_name.is_none() {
			dst_inner_name = Some(src_inner_name.clone()); // inherit original name
		}
		// outerDstClass == null → outerDstClass = outerSrcClass (non-null by the condition above)
		let outer_dst = outer_dst_class.or(outer_src_class).expect("outer class name");
		dst_name = Some(join_inner(outer_dst, dst_inner_name.as_ref().expect("dst inner name")));
	}

	read_class_body(reader, indent, &src_name, dst_name.as_ref(), comment_sb, visitor)
}

fn read_class_body(
	reader: &mut ColumnFileReader<'_, '_>,
	indent: i32,
	src_class: &JStr,
	dst_class: Option<&JStr>,
	comment_sb: &mut JStrBuilder,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	let mut visited = false;
	let mut state = 0; // 0=invalid 1=visit -1=skip

	while reader.next_line(indent + 1)? {
		if reader.next_col_string(&JStr::from("CLASS"))? {
			// nested class
			if !visited || comment_sb.len_utf16() > 0 {
				visit_class(src_class, dst_class, state, comment_sb, visitor)?;
				visited = true;
			}

			read_class(reader, indent + 1, Some(src_class), dst_class, comment_sb, visitor)?;
			state = 0;
			continue;
		}

		if reader.next_col_string(&JStr::from("COMMENT"))? {
			read_comment(reader, comment_sb)?;
			continue;
		}

		let is_method = reader.next_col_string(&JStr::from("METHOD"))?;
		if !(is_method || reader.next_col_string(&JStr::from("FIELD"))?) {
			continue;
		}

		// method: METHOD <name-a> [<name-b>] <desc-a>
		// field: FIELD <name-a> [<name-b>] <desc-a>
		state = visit_class(src_class, dst_class, state, comment_sb, visitor)?;
		visited = true;
		if state < 0 {
			continue;
		}

		let src_name = match reader.next_col()? {
			Some(n) if !n.is_empty() => n,
			_ => return Err(io_exception_in_line("missing member-name-a", reader)),
		};

		let dst_name_or_src_desc = match reader.next_col()? {
			Some(n) if !n.is_empty() => n,
			_ => return Err(io_exception_in_line("missing member-name-b/member-desc-a", reader)),
		};

		let (dst_name, src_desc) = match reader.next_col()? {
			None => (None, dst_name_or_src_desc),
			Some(d) => (Some(dst_name_or_src_desc), d),
		};

		if is_method && visitor.visit_method(&src_name, Some(&src_desc))? {
			if let Some(dst_name) = dst_name.as_ref().filter(|n| !n.is_empty()) {
				visitor.visit_dst_name(MappedElementKind::Method, 0, dst_name)?;
			}
			read_method(reader, indent, comment_sb, visitor)?;
		} else if !is_method && visitor.visit_field(&src_name, Some(&src_desc))? {
			if let Some(dst_name) = dst_name.as_ref().filter(|n| !n.is_empty()) {
				visitor.visit_dst_name(MappedElementKind::Field, 0, dst_name)?;
			}
			read_element(reader, MappedElementKind::Field, indent, comment_sb, visitor)?;
		}
	}

	if !visited || comment_sb.len_utf16() > 0 {
		visit_class(src_class, dst_class, state, comment_sb, visitor)?;
	}

	Ok(())
}

/// Visits the class if it hasn't been visited yet (`state == 0`); returns the new state.
fn visit_class(
	src_class: &JStr,
	dst_class: Option<&JStr>,
	mut state: i32,
	comment_sb: &mut JStrBuilder,
	visitor: &mut dyn MappingVisitor,
) -> JResult<i32> {
	if state == 0 {
		let mut visit_content = visitor.visit_class(src_class)?;

		if visit_content {
			if let Some(dst_class) = dst_class.filter(|n| !n.is_empty()) {
				visitor.visit_dst_name(MappedElementKind::Class, 0, dst_class)?;
			}
			visit_content = visitor.visit_element_content(MappedElementKind::Class)?;
		}

		state = if visit_content { 1 } else { -1 };

		if comment_sb.len_utf16() > 0 {
			if state > 0 {
				visitor.visit_comment(MappedElementKind::Class, &comment_sb.build())?;
			}
			comment_sb.set_length(0);
		}
	}

	Ok(state)
}

fn read_method(
	reader: &mut ColumnFileReader<'_, '_>,
	indent: i32,
	comment_sb: &mut JStrBuilder,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	if !visitor.visit_element_content(MappedElementKind::Method)? {
		return Ok(());
	}

	while reader.next_line(indent + 2)? {
		if reader.next_col_string(&JStr::from("COMMENT"))? {
			read_comment(reader, comment_sb)?;
		} else {
			submit_comment(MappedElementKind::Method, comment_sb, visitor)?;

			if reader.next_col_string(&JStr::from("ARG"))? {
				// method parameter: ARG <lv-index> <name-b>
				let lv_index = reader.next_int_col()?;
				if lv_index < 0 {
					return Err(io_exception_in_line("missing/invalid parameter-lv-index", reader));
				}

				if visitor.visit_method_arg(-1, lv_index, None)? {
					let dst_name = reader.next_col()?;
					if let Some(dst_name) = dst_name.as_ref().filter(|n| !n.is_empty()) {
						visitor.visit_dst_name(MappedElementKind::MethodArg, 0, dst_name)?;
					}

					read_element(reader, MappedElementKind::MethodArg, indent, comment_sb, visitor)?;
				}
			}
		}
	}

	submit_comment(MappedElementKind::Method, comment_sb, visitor)
}

fn read_element(
	reader: &mut ColumnFileReader<'_, '_>,
	kind: MappedElementKind,
	indent: i32,
	comment_sb: &mut JStrBuilder,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	if !visitor.visit_element_content(kind)? {
		return Ok(());
	}

	while reader.next_line(indent + kind.level() + 1)? {
		if reader.next_col_string(&JStr::from("COMMENT"))? {
			read_comment(reader, comment_sb)?;
		}
	}

	submit_comment(kind, comment_sb, visitor)
}

fn read_comment(reader: &mut ColumnFileReader<'_, '_>, comment_sb: &mut JStrBuilder) -> JResult<()> {
	if comment_sb.len_utf16() > 0 {
		comment_sb.append_char(b'\n' as u16);
	}

	if let Some(comment) = reader.next_cols(true)? {
		comment_sb.append(&comment);
	}

	Ok(())
}

fn submit_comment(
	kind: MappedElementKind,
	comment_sb: &mut JStrBuilder,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	if comment_sb.len_utf16() == 0 {
		return Ok(());
	}

	visitor.visit_comment(kind, &comment_sb.build())?;
	comment_sb.set_length(0);
	Ok(())
}

#[cfg(test)]
mod tests {
	//! `testdata/enigma_file_reader/expected.txt` is the output of
	//! `testdata/enigma_file_reader/EnigmaReaderTest.java` run against mapping-io-0.8.0.jar: a
	//! recording visitor logs every `MappingVisitor` call `EnigmaFileReader.read` makes for the
	//! `.mapping` fixtures next to it, then `EXC <class>: <message>` if the read threw.

	use super::*;
	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::util::EnumSet;

	struct Rec {
		flags: EnumSet<MappingFlag>,
		end_false: i32,
		skip: bool,
		log: Vec<String>,
	}

	fn opt(s: Option<&JStr>) -> String {
		s.map_or_else(|| "null".to_string(), |s| s.to_string())
	}

	impl MappingVisitor for Rec {
		fn get_flags(&self) -> EnumSet<MappingFlag> {
			self.flags
		}
		fn visit_header(&mut self) -> JResult<bool> {
			self.log.push("visitHeader".into());
			Ok(true)
		}
		fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
			let d: Vec<String> = dst_namespaces.iter().map(|s| s.to_string()).collect();
			self.log.push(format!("visitNamespaces {} [{}]", src_namespace, d.join(", ")));
			Ok(())
		}
		fn visit_metadata(&mut self, key: &JStr, value: Option<&JStr>) -> JResult<()> {
			self.log.push(format!("visitMetadata {} {}", key, opt(value)));
			Ok(())
		}
		fn visit_content(&mut self) -> JResult<bool> {
			self.log.push("visitContent".into());
			Ok(true)
		}
		fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
			self.log.push(format!("visitClass {}", src_name));
			Ok(!(self.skip && src_name.to_string().starts_with("Skip")))
		}
		fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
			self.log.push(format!("visitField {} {}", src_name, opt(src_desc)));
			Ok(!(self.skip && *src_name == "c"))
		}
		fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
			self.log.push(format!("visitMethod {} {}", src_name, opt(src_desc)));
			Ok(!(self.skip && *src_name == "e"))
		}
		fn visit_method_arg(&mut self, arg_position: i32, lv_index: i32, src_name: Option<&JStr>) -> JResult<bool> {
			self.log.push(format!("visitMethodArg {} {} {}", arg_position, lv_index, opt(src_name)));
			Ok(!(self.skip && lv_index == 2))
		}
		fn visit_method_var(
			&mut self,
			lvt_row_index: i32,
			lv_index: i32,
			start_op_idx: i32,
			end_op_idx: i32,
			src_name: Option<&JStr>,
		) -> JResult<bool> {
			self.log.push(format!(
				"visitMethodVar {} {} {} {} {}",
				lvt_row_index,
				lv_index,
				start_op_idx,
				end_op_idx,
				opt(src_name)
			));
			Ok(true)
		}
		fn visit_end(&mut self) -> JResult<bool> {
			self.log.push("visitEnd".into());
			let r = self.end_false <= 0;
			self.end_false -= 1;
			Ok(r)
		}
		fn visit_dst_name(&mut self, target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()> {
			self.log.push(format!("visitDstName {} {} {}", target_kind.name(), namespace, name));
			Ok(())
		}
		fn visit_dst_desc(&mut self, target_kind: MappedElementKind, namespace: i32, desc: &JStr) -> JResult<()> {
			self.log.push(format!("visitDstDesc {} {} {}", target_kind.name(), namespace, desc));
			Ok(())
		}
		fn visit_element_content(&mut self, target_kind: MappedElementKind) -> JResult<bool> {
			self.log.push(format!("visitElementContent {}", target_kind.name()));
			Ok(!(self.skip && target_kind == MappedElementKind::Method))
		}
		fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
			self.log.push(format!(
				"visitComment {} {}",
				target_kind.name(),
				comment.to_string().replace('\n', "\\n")
			));
			Ok(())
		}
	}

	fn fixture(file: &str) -> &'static [u8] {
		match file {
			"input.mapping" => include_bytes!("testdata/enigma_file_reader/input.mapping"),
			"repeat.mapping" => include_bytes!("testdata/enigma_file_reader/repeat.mapping"),
			"err_member_name.mapping" => include_bytes!("testdata/enigma_file_reader/err_member_name.mapping"),
			"err_member_desc.mapping" => include_bytes!("testdata/enigma_file_reader/err_member_desc.mapping"),
			"err_class_name.mapping" => include_bytes!("testdata/enigma_file_reader/err_class_name.mapping"),
			"err_arg_index.mapping" => include_bytes!("testdata/enigma_file_reader/err_arg_index.mapping"),
			"err_arg_index2.mapping" => include_bytes!("testdata/enigma_file_reader/err_arg_index2.mapping"),
			_ => panic!("unknown fixture {file}"),
		}
	}

	fn run(
		out: &mut Vec<String>,
		name: &str,
		file: &str,
		flags: EnumSet<MappingFlag>,
		end_false: i32,
		skip: bool,
		custom: bool,
	) {
		out.push(format!("== {name}"));
		let text = JStr::from(std::str::from_utf8(fixture(file)).expect("utf-8 fixture"));
		let mut reader = BufferedReader::from_jstr(&text);
		let mut rec = Rec { flags, end_false, skip, log: Vec::new() };
		let res = java_try(|| {
			if custom {
				read_reader_string_string_mapping_visitor(
					&mut reader,
					&JStr::from("official"),
					&JStr::from("named"),
					&mut rec,
				)
			} else {
				read_reader_mapping_visitor(&mut reader, &mut rec)
			}
		});
		out.append(&mut rec.log);
		if let Err(e) = res {
			out.push(format!("EXC {}: {}", e.class.name, opt(e.get_message())));
		}
	}

	#[test]
	fn matches_mapping_io_0_8_0() {
		let none = EnumSet::<MappingFlag>::none_of;
		let mut out = Vec::new();
		run(&mut out, "plain", "input.mapping", none(), 0, false, false);
		run(&mut out, "custom-ns skip", "input.mapping", none(), 0, true, true);
		let mut multi = none();
		multi.add(MappingFlag::NeedsMultiplePasses);
		run(&mut out, "multiple-passes", "input.mapping", multi, 1, false, false);
		run(&mut out, "repeat-unmarked", "repeat.mapping", none(), 1, false, false);
		let mut uniq = none();
		uniq.add(MappingFlag::NeedsElementUniqueness);
		run(&mut out, "uniqueness", "input.mapping", uniq, 0, false, false);
		for e in ["err_member_name", "err_member_desc", "err_class_name", "err_arg_index", "err_arg_index2"] {
			run(&mut out, e, &format!("{e}.mapping"), none(), 0, false, false);
		}

		let expected: Vec<&str> = include_str!("testdata/enigma_file_reader/expected.txt").lines().collect();
		let actual: Vec<&str> = out.iter().map(String::as_str).collect();
		assert_eq!(actual, expected);
	}
}
