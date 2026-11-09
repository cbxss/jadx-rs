// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/proguard/ProGuardFileReader.java
//! `public final class ProGuardFileReader` (private constructor) → free functions. Overloads named
//! by OwnershipGen's rule: `read(Reader, MappingVisitor)` → `read_reader_mapping_visitor`,
//! `read(Reader, String, String, MappingVisitor)` → `read_reader_string_string_mapping_visitor`;
//! the private `ColumnFileReader` overload → `read_column_file_reader_string_string_mapping_visitor`.
//!
//! Control flow, exception texts and visit order checked against the 0.8.0 jar (decompiled and
//! run through `testdata/ProGuardFileReaderDump.jsh`; see the tests). The Java `assert`s
//! (second `':'` / `')'` found, `markIdx == 1`, non-empty type, array suffix shape) are disabled
//! at runtime (`$assertionsDisabled`), so they are not checked: the code continues exactly as
//! the JVM does without `-ea`.

use jadx_java::java::exceptions::{throw, JavaThrowable, ILLEGAL_STATE_EXCEPTION, IO_EXCEPTION};
use jadx_java::java::io::BufferedReader;
use jadx_java::java::{JResult, JStr, JStrBuilder};

use crate::ext::mapping_io::format::column_file_reader::ColumnFileReader;
use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_util::{NS_SOURCE_FALLBACK, NS_TARGET_FALLBACK};
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;

const SEMICOLON: u16 = b';' as u16;
const SPACE: u16 = b' ' as u16;
const COLON: u16 = b':' as u16;
const OPEN_PAREN: u16 = b'(' as u16;
const CLOSE_PAREN: u16 = b')' as u16;
const DOT: u16 = b'.' as u16;
const COMMA: u16 = b',' as u16;
const OPEN_BRACKET: u16 = b'[' as u16;

fn io_exception(msg: String) -> JavaThrowable {
	JavaThrowable::new(&IO_EXCEPTION, msg)
}

/// `String.indexOf(int ch, int fromIndex)` for a BMP char.
fn index_of_char_from(s: &JStr, c: u16, from: i32) -> i32 {
	let u = &*s.as_utf16();
	let start = from.max(0) as usize;
	if start >= u.len() {
		return -1;
	}
	u[start..].iter().position(|&x| x == c).map_or(-1, |i| (start + i) as i32)
}

/// `String.lastIndexOf(int ch, int fromIndex)` for a BMP char (negative `fromIndex` → -1).
fn last_index_of_char_from(s: &JStr, c: u16, from: i32) -> i32 {
	let u = &*s.as_utf16();
	if from < 0 || u.is_empty() {
		return -1;
	}
	let end = (from as usize).min(u.len() - 1);
	u[..=end].iter().rposition(|&x| x == c).map_or(-1, |i| i as i32)
}

/// `str.replace('.', '/')`
fn dots_to_slashes(s: &JStr) -> JStr {
	s.replace(&JStr::from("."), &JStr::from("/"))
}

/// `public static void read(Reader reader, MappingVisitor visitor) throws IOException`
pub fn read_reader_mapping_visitor(reader: &mut BufferedReader<'_>, visitor: &mut dyn MappingVisitor) -> JResult<()> {
	read_reader_string_string_mapping_visitor(reader, &NS_SOURCE_FALLBACK, &NS_TARGET_FALLBACK, visitor)
}

/// `public static void read(Reader reader, String sourceNs, String targetNs, MappingVisitor visitor)
/// throws IOException`
pub fn read_reader_string_string_mapping_visitor(
	reader: &mut BufferedReader<'_>,
	source_ns: &JStr,
	target_ns: &JStr,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	read_column_file_reader_string_string_mapping_visitor(
		&mut ColumnFileReader::new(reader, SEMICOLON, SPACE),
		source_ns,
		target_ns,
		visitor,
	)
}

/// `private static void read(ColumnFileReader reader, String sourceNs, String targetNs,
/// MappingVisitor visitor) throws IOException`
fn read_column_file_reader_string_string_mapping_visitor(
	reader: &mut ColumnFileReader,
	source_ns: &JStr,
	target_ns: &JStr,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	let mut reader_marked = false;

	if visitor.get_flags().contains(MappingFlag::NeedsMultiplePasses) {
		reader.mark();
		reader_marked = true;
	}

	let arrow = JStr::from(" -> ");
	let arrow_col = JStr::from("->");
	let colon = JStr::from(":");
	let hash = JStr::from("#");
	let space = JStr::from(" ");
	let mut desc_sb: Option<JStrBuilder> = None;

	loop {
		if visitor.visit_header()? {
			// `Collections.singletonList(targetNs)`
			visitor.visit_namespaces(source_ns, std::slice::from_ref(target_ns))?;
		}

		if visitor.visit_content()? {
			let desc_sb = desc_sb.get_or_insert_with(JStrBuilder::new);
			let mut visit_class = false;

			loop {
				if let Some(line) = reader.next_cols(false)? {
					let line = line.trim();

					if !line.is_empty() && !line.starts_with(&hash) {
						if line.ends_with(&colon) {
							// class: <deobf> -> <obf>:
							let pos = line.index_of(&arrow);

							if pos < 0 {
								return Err(io_exception(format!("invalid proguard line (invalid separator): {}", line)));
							}

							if pos == 0 {
								return Err(io_exception(format!("invalid proguard line (empty src class): {}", line)));
							}

							if pos + 4 + 1 >= line.len_utf16() as i32 {
								return Err(io_exception(format!("invalid proguard line (empty dst class): {}", line)));
							}

							let name = dots_to_slashes(&line.substring(0, pos));
							visit_class = visitor.visit_class(&name)?;

							if visit_class {
								let mapped_name = dots_to_slashes(&line.substring(pos + 4, line.len_utf16() as i32 - 1));
								visitor.visit_dst_name(MappedElementKind::Class, 0, &mapped_name)?;
								visit_class = visitor.visit_element_content(MappedElementKind::Class)?;
							}
						} else if visit_class {
							// field: <type> <deobf> -> <obf>
							// method: [<lineStart>:<lineEnd>:]<rtype> [<clazz>.]<deobf><arg-desc>[:<deobf-lineStart>[:<deobf-lineEnd>]] -> <obf>
							let parts = line.split(&space);

							if parts.len() != 4 {
								return Err(io_exception(format!("invalid proguard line (extra columns): {}", line)));
							}

							if parts[0].is_empty() {
								return Err(io_exception(format!("invalid proguard line (empty type): {}", line)));
							}

							if parts[1].is_empty() {
								return Err(io_exception(format!("invalid proguard line (empty src member): {}", line)));
							}

							if parts[2] != arrow_col {
								return Err(io_exception(format!("invalid proguard line (invalid separator): {}", line)));
							}

							if parts[3].is_empty() {
								return Err(io_exception(format!("invalid proguard line (empty dst member): {}", line)));
							}

							if parts[1].index_of_char(OPEN_PAREN) < 0 {
								// field: <type> <deobf> -> <obf>
								let name = &parts[1];
								let desc = pg_type_to_asm(&parts[0], desc_sb);

								if visitor.visit_field(name, Some(&desc))? {
									let mapped_name = &parts[3];
									visitor.visit_dst_name(MappedElementKind::Field, 0, mapped_name)?;
									visitor.visit_element_content(MappedElementKind::Field)?;
								}
							} else {
								// method: [<lineStart>:<lineEnd>:]<rtype> [<clazz>.]<deobf><arg-desc>[:<deobf-lineStart>[:<deobf-lineEnd>]] -> <obf>
								// lineStart, lineEnd, deobf-lineStart, deobf-lineEnd are numeric
								// clazz is present if inlined and different from the containing class
								let part0 = &parts[0];
								let mut pos = part0.index_of_char(COLON);

								let ret_type = if pos == -1 {
									// no obf line numbers
									part0.clone()
								} else {
									pos = index_of_char_from(part0, COLON, pos + 1);
									// `assert pos != -1;` (disabled)
									part0.substring_from(pos + 1)
								};

								let part1 = &parts[1];
								let pos = part1.index_of_char(OPEN_PAREN);
								let pos2 = index_of_char_from(part1, CLOSE_PAREN, pos + 1);
								// `assert pos2 != -1;` (disabled)

								// no inlined clazz, no deobf line numbers
								if last_index_of_char_from(part1, DOT, pos - 1) < 0 && part1.len_utf16() as i32 == pos2 + 1 {
									let name = part1.substring(0, pos);
									let arg_desc = part1.substring(pos, pos2 + 1);
									let desc = pg_desc_to_asm(&arg_desc, Some(&ret_type), desc_sb);

									if visitor.visit_method(&name, Some(&desc))? {
										let mapped_name = &parts[3];
										visitor.visit_dst_name(MappedElementKind::Method, 0, mapped_name)?;
										visitor.visit_element_content(MappedElementKind::Method)?;
									}
								}
							}
						}
					}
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
		// `assert markIdx == 1;` (disabled)
	}

	Ok(())
}

/// `private static String pgDescToAsm(String pgArgDesc, String pgRetType, StringBuilder tmp)`
fn pg_desc_to_asm(pg_arg_desc: &JStr, pg_ret_type: Option<&JStr>, tmp: &mut JStrBuilder) -> JStr {
	tmp.set_length(0);
	tmp.append_char(OPEN_PAREN);

	if pg_arg_desc.len_utf16() > 2 {
		// not just ()
		let mut start_pos = 1;
		let mut abort = false;

		loop {
			let mut end_pos = index_of_char_from(pg_arg_desc, COMMA, start_pos);

			if end_pos < 0 {
				end_pos = pg_arg_desc.len_utf16() as i32 - 1;
				abort = true;
			}

			append_pg_type_to_asm(&pg_arg_desc.substring(start_pos, end_pos), tmp);
			start_pos = end_pos + 1;

			if abort {
				break;
			}
		}
	}

	tmp.append_char(CLOSE_PAREN);

	if let Some(pg_ret_type) = pg_ret_type {
		append_pg_type_to_asm(pg_ret_type, tmp);
	}

	tmp.build()
}

/// `private static String pgTypeToAsm(String type, StringBuilder tmp)`
fn pg_type_to_asm(type_: &JStr, tmp: &mut JStrBuilder) -> JStr {
	tmp.set_length(0);
	append_pg_type_to_asm(type_, tmp);

	tmp.build()
}

/// `private static void appendPgTypeToAsm(String type, StringBuilder out)`
fn append_pg_type_to_asm(type_: &JStr, out: &mut JStrBuilder) {
	// `assert !type.isEmpty();` (disabled)
	let mut type_ = type_.clone();
	let array_start = type_.index_of_char(OPEN_BRACKET);

	if array_start != -1 {
		// `assert type.substring(arrayStart).matches("(\\[\\])+");` (disabled)
		let array_dimensions = (type_.len_utf16() as i32 - array_start) / 2; // 2 chars per "[]" pair

		for _ in 0..array_dimensions {
			out.append_char(OPEN_BRACKET);
		}

		type_ = type_.substring(0, array_start);
	}

	let primitive: Option<u8> = match type_.to_string().as_str() {
		"void" => Some(b'V'),
		"boolean" => Some(b'Z'),
		"char" => Some(b'C'),
		"byte" => Some(b'B'),
		"short" => Some(b'S'),
		"int" => Some(b'I'),
		"float" => Some(b'F'),
		"long" => Some(b'J'),
		"double" => Some(b'D'),
		_ => None,
	};

	match primitive {
		Some(c) => {
			out.append_char(c as u16);
		}
		None => {
			out.append_char(b'L' as u16);
			out.append(&dots_to_slashes(&type_));
			out.append_char(b';' as u16);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::util::EnumSet;

	/// Recording visitor, a line-for-line copy of the Java `Rec` in
	/// `testdata/ProGuardFileReaderDump.jsh` (exceptions printed as `"! " + t`).
	struct Rec {
		sb: String,
		flags: EnumSet<MappingFlag>,
		passes: i32,
		header_ret: bool,
		content_ret: bool,
		class_ret: bool,
		elem_ret: bool,
	}

	impl Rec {
		fn new(flags: EnumSet<MappingFlag>, passes: i32) -> Rec {
			Rec { sb: String::new(), flags, passes, header_ret: true, content_ret: true, class_ret: true, elem_ret: true }
		}

		fn l(&mut self, s: String) {
			self.sb.push_str(&s);
			self.sb.push('\n');
		}
	}

	fn opt(s: Option<&JStr>) -> String {
		s.map_or("null".to_string(), |v| v.to_string())
	}

	impl MappingVisitor for Rec {
		fn get_flags(&self) -> EnumSet<MappingFlag> {
			self.flags
		}

		fn visit_header(&mut self) -> JResult<bool> {
			self.l("header".into());
			Ok(self.header_ret)
		}

		fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
			let d: Vec<String> = dst_namespaces.iter().map(|s| s.to_string()).collect();
			self.l(format!("ns {} [{}]", src_namespace, d.join(", ")));
			Ok(())
		}

		fn visit_metadata(&mut self, key: &JStr, value: Option<&JStr>) -> JResult<()> {
			self.l(format!("meta {} {}", key, opt(value)));
			Ok(())
		}

		fn visit_content(&mut self) -> JResult<bool> {
			self.l("content".into());
			Ok(self.content_ret)
		}

		fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
			self.l(format!("class {}", src_name));
			Ok(self.class_ret)
		}

		fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
			self.l(format!("field {} {}", src_name, opt(src_desc)));
			Ok(true)
		}

		fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
			self.l(format!("method {} {}", src_name, opt(src_desc)));
			Ok(true)
		}

		fn visit_method_arg(&mut self, _: i32, _: i32, _: Option<&JStr>) -> JResult<bool> {
			self.l("arg".into());
			Ok(true)
		}

		fn visit_method_var(&mut self, _: i32, _: i32, _: i32, _: i32, _: Option<&JStr>) -> JResult<bool> {
			self.l("var".into());
			Ok(true)
		}

		fn visit_end(&mut self) -> JResult<bool> {
			self.l("end".into());
			self.passes -= 1;
			Ok(self.passes <= 0)
		}

		fn visit_dst_name(&mut self, target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()> {
			self.l(format!("dst {} {} {}", target_kind.name(), namespace, name));
			Ok(())
		}

		fn visit_dst_desc(&mut self, target_kind: MappedElementKind, namespace: i32, desc: &JStr) -> JResult<()> {
			self.l(format!("dstdesc {} {} {}", target_kind.name(), namespace, desc));
			Ok(())
		}

		fn visit_element_content(&mut self, target_kind: MappedElementKind) -> JResult<bool> {
			self.l(format!("elem {}", target_kind.name()));
			Ok(self.elem_ret)
		}

		fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
			self.l(format!("comment {} {}", target_kind.name(), comment));
			Ok(())
		}
	}

	/// `run(mode, in)` of the Java driver.
	fn run(mode: &str, input: &JStr) -> String {
		let mut flags = EnumSet::none_of();
		let mut passes = 1;
		if mode == "multi" {
			flags.add(MappingFlag::NeedsMultiplePasses);
			passes = 2;
		}
		if mode == "nomark" {
			passes = 2;
		}
		let mut r = Rec::new(flags, passes);
		match mode {
			"noclass" => r.class_ret = false,
			"noelem" => r.elem_ret = false,
			"nocontent" => r.content_ret = false,
			"noheader" => r.header_ret = false,
			_ => {}
		}
		let res = java_try(|| {
			let mut reader = BufferedReader::from_jstr(input);
			if mode == "ns" {
				read_reader_string_string_mapping_visitor(&mut reader, &JStr::from("official"), &JStr::from("named"), &mut r)
			} else {
				read_reader_mapping_visitor(&mut reader, &mut r)
			}
		});
		if let Err(t) = res {
			r.l(format!("! {}", t));
		}
		r.sb
	}

	const MODES: &[&str] = &["plain", "ns", "multi", "nomark", "noclass", "noelem", "nocontent", "noheader"];

	/// Every fixture in `testdata/pro_guard_file_reader/` (sorted by name) read in every mode;
	/// the whole dump must equal what the real mapping-io 0.8.0 printed
	/// (`testdata/pro_guard_file_reader_dump.txt`, produced by `ProGuardFileReaderDump.jsh`).
	#[test]
	fn fixtures_match_real_library() {
		let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ext/mapping_io/format/proguard/testdata");
		let dir = base.join("pro_guard_file_reader");
		let mut names: Vec<String> =
			std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
		names.sort();
		let mut out = String::new();
		for n in &names {
			let bytes = std::fs::read(dir.join(n)).unwrap();
			let content = JStr::from(String::from_utf8(bytes).unwrap().as_str());
			out.push_str(&format!("== {}\n", n));
			for m in MODES {
				out.push_str(&format!("-- {}\n", m));
				out.push_str(&run(m, &content));
			}
		}
		let expected = std::fs::read_to_string(base.join("pro_guard_file_reader_dump.txt")).unwrap();
		for (i, (o, e)) in out.lines().zip(expected.lines()).enumerate() {
			assert_eq!(o, e, "first difference at dump line {}", i + 1);
		}
		assert_eq!(out, expected);
	}

	#[test]
	fn type_conversion() {
		let mut sb = JStrBuilder::new();
		let cases: &[(&str, &str)] = &[
			("void", "V"),
			("boolean", "Z"),
			("char", "C"),
			("byte", "B"),
			("short", "S"),
			("int", "I"),
			("float", "F"),
			("long", "J"),
			("double", "D"),
			("java.lang.String", "Ljava/lang/String;"),
			("int[][]", "[[I"),
			("a.B$C[]", "[La/B$C;"),
			("int[", "I"),
			("", "L;"),
		];
		for (pg, asm) in cases {
			assert_eq!(pg_type_to_asm(&JStr::from(*pg), &mut sb).to_string(), *asm, "type {:?}", pg);
		}
		let desc = |a: &str, r: Option<&str>| {
			let mut sb = JStrBuilder::new();
			let r = r.map(JStr::from);
			pg_desc_to_asm(&JStr::from(a), r.as_ref(), &mut sb).to_string()
		};
		assert_eq!(desc("()", Some("void")), "()V");
		assert_eq!(desc("(int,java.lang.Object[])", Some("long")), "(I[Ljava/lang/Object;)J");
		assert_eq!(desc("(,)", None), "(L;L;)");
	}

	#[test]
	fn index_helpers_match_java() {
		let s = JStr::from("a.b(c)");
		assert_eq!(index_of_char_from(&s, CLOSE_PAREN, 4), 5);
		assert_eq!(index_of_char_from(&s, CLOSE_PAREN, 6), -1);
		assert_eq!(index_of_char_from(&s, DOT, -3), 1);
		assert_eq!(last_index_of_char_from(&s, DOT, 2), 1);
		assert_eq!(last_index_of_char_from(&s, DOT, 0), -1);
		assert_eq!(last_index_of_char_from(&s, DOT, -1), -1);
		assert_eq!(last_index_of_char_from(&s, DOT, 100), 1);
		assert_eq!(last_index_of_char_from(&JStr::new(), DOT, 0), -1);
	}
}
