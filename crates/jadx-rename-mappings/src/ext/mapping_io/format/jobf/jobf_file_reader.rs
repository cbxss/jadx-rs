// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/jobf/JobfFileReader.java
//! `public class JobfFileReader` (private constructor) → free functions. Reads JOBF
//! (`p` / `c` / `f` / `m` lines, columns separated by `' '`, indentation `'\t'`, source and
//! destination separated by a `=` column, i.e. `" = "`).
//! Overloads named by OwnershipGen's rule: `read(Reader, MappingVisitor)` →
//! `read_reader_mapping_visitor`, `read(Reader, String, String, MappingVisitor)` →
//! `read_reader_string_string_mapping_visitor`; the private `ColumnFileReader` overload →
//! `read_column_file_reader_string_string_mapping_visitor`.
//!
//! No sources jar is available; control flow, exception texts and visit order were rebuilt from
//! `javap -c -p` of the 0.8.0 jar and checked with a recording visitor run on the real library
//! (see `testdata/jobf_file_reader`). Format details reproduced from the bytecode:
//! - `c <src> = <dst>`: `src` has `.` replaced by `/`; `dst` is a simple name, prefixed with the
//!   package of `src` (`src.substring(0, src.lastIndexOf('/') + 1)`). The separator and `dst` are
//!   only read when `visitClass` returned true.
//! - `f <cls>.<name>:<desc> = <dst>` / `m <cls>.<name><desc> = <dst>`: split at the last `.`
//!   and then at the last `:` (fields, colon dropped) or `(` (methods, paren kept). Validity
//!   checks run before the separator is read. The split does not guard against the second index
//!   being before the first, so e.g. `m a.b.c(La.b;)V` throws `StringIndexOutOfBoundsException`
//!   from `substring` after the class was visited (JDK 25 message reproduced locally).
//! - `p` lines (packages) and any other tag are skipped.
//!
//! The `assert markIdx == 1` after `reader.reset()` is a Java `assert` (disabled at runtime).

use jadx_java::java::exceptions::{
	throw, JavaThrowable, ILLEGAL_STATE_EXCEPTION, IO_EXCEPTION, STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION,
};
use jadx_java::java::io::BufferedReader;
use jadx_java::java::{JResult, JStr};

use crate::ext::mapping_io::format::column_file_reader::ColumnFileReader;
use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_util::{NS_SOURCE_FALLBACK, NS_TARGET_FALLBACK};
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::tree::memory_mapping_tree::MemoryMappingTree;

const TAB: u16 = b'\t' as u16;
const SPACE: u16 = b' ' as u16;
const DOT: u16 = b'.' as u16;
const SLASH: u16 = b'/' as u16;
const COLON: u16 = b':' as u16;
const LPAREN: u16 = b'(' as u16;

fn io_exception(msg: impl Into<JStr>) -> JavaThrowable {
	JavaThrowable::new(&IO_EXCEPTION, msg)
}

/// `String.substring(begin, end)` with the JDK 25 exception text
/// (`Range [begin, end) out of bounds for length len`).
fn substring(s: &JStr, begin: i32, end: i32) -> JStr {
	let len = s.len_utf16() as i32;
	if begin < 0 || begin > end || end > len {
		throw(JavaThrowable::new(
			&STRING_INDEX_OUT_OF_BOUNDS_EXCEPTION,
			format!("Range [{}, {}) out of bounds for length {}", begin, end, len),
		));
	}
	JStr::from_utf16(&s.as_utf16()[begin as usize..end as usize])
}

/// `String.replace('.', '/')`.
fn dots_to_slashes(s: &JStr) -> JStr {
	let v: Vec<u16> = s.as_utf16().iter().map(|&c| if c == DOT { SLASH } else { c }).collect();
	JStr::from_utf16(&v)
}

/// `public static void read(Reader reader, MappingVisitor visitor) throws IOException`
pub fn read_reader_mapping_visitor(reader: &mut BufferedReader<'_>, visitor: &mut dyn MappingVisitor) -> JResult<()> {
	read_reader_string_string_mapping_visitor(reader, &NS_SOURCE_FALLBACK, &NS_TARGET_FALLBACK, visitor)
}

/// `public static void read(Reader reader, String sourceNs, String targetNs, MappingVisitor
/// visitor) throws IOException`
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

/// `private static void read(ColumnFileReader reader, String sourceNs, String targetNs,
/// MappingVisitor visitor) throws IOException`
fn read_column_file_reader_string_string_mapping_visitor(
	reader: &mut ColumnFileReader,
	source_ns: &JStr,
	target_ns: &JStr,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	let flags = visitor.get_flags();
	// `parentVisitor = visitor; visitor = new MemoryMappingTree();`: the tree stands in for
	// `visitor` during the passes and is replayed to the original (parent) visitor at the end.
	let mut tree: Option<MemoryMappingTree> = None;
	let mut reader_marked = false;

	if flags.contains(MappingFlag::NeedsElementUniqueness) {
		tree = Some(MemoryMappingTree::new());
	} else if flags.contains(MappingFlag::NeedsMultiplePasses) {
		reader.mark();
		reader_marked = true;
	}

	{
		let visitor: &mut dyn MappingVisitor = match tree.as_mut() {
			Some(t) => t,
			None => &mut *visitor,
		};
		let target_namespaces = [target_ns.clone()]; // `Collections.singletonList(targetNs)`
		let c = JStr::from("c");
		let f = JStr::from("f");
		let m = JStr::from("m");
		let p = JStr::from("p");

		loop {
			if visitor.visit_header()? {
				visitor.visit_namespaces(source_ns, &target_namespaces)?;
			}

			if visitor.visit_content()? {
				let mut last_class: Option<JStr> = None;
				let mut visit_last_class = false;

				loop {
					if reader.next_col_string(&c)? {
						// class: c <pkg>.<cls-name-a> = <cls-name-b>
						let src_name = match reader.next_col()? {
							Some(n) if !n.is_empty() => n,
							_ => {
								return Err(io_exception(format!(
									"missing class-name-a in line {}",
									reader.get_line_number()
								)))
							}
						};
						let src_name = dots_to_slashes(&src_name);

						last_class = Some(src_name.clone());
						visit_last_class = visitor.visit_class(&src_name)?;

						if visit_last_class {
							read_separator(reader)?;

							let dst_name = match reader.next_col()? {
								Some(n) if !n.is_empty() => n,
								_ => {
									return Err(io_exception(format!(
										"missing class-name-b in line {}",
										reader.get_line_number()
									)))
								}
							};

							let pkg = substring(&src_name, 0, src_name.last_index_of_char(SLASH) + 1);
							let dst_name = pkg.concat(&dst_name);

							visitor.visit_dst_name(MappedElementKind::Class, 0, &dst_name)?;
							visit_last_class = visitor.visit_element_content(MappedElementKind::Class)?;
						}
					} else {
						let is_field = reader.next_col_string(&f)?;

						if is_field || reader.next_col_string(&m)? {
							// field: f <pkg>.<cls-name-a>.<field-name-a>:<field-desc-a> = <field-name-b>
							// method: m <pkg>.<cls-name-a>.<method-name-a><method-desc-a> = <method-name-b>
							let src_sel = match reader.next_col()? {
								Some(s) if !s.is_empty() => s,
								_ => {
									return Err(io_exception(format!(
										"missing class-/name-/desc-a in line {}",
										reader.get_line_number()
									)))
								}
							};

							let src_sep_pos = src_sel.last_index_of_char(DOT);

							if src_sep_pos <= 0 || src_sep_pos == src_sel.len_utf16() as i32 - 1 {
								return Err(io_exception(format!(
									"invalid class-/name-/desc-a in line {}",
									reader.get_line_number()
								)));
							}

							let desc_sep_pos = src_sel.last_index_of_char(if is_field { COLON } else { LPAREN });

							if desc_sep_pos <= 0 || desc_sep_pos == src_sel.len_utf16() as i32 - 1 {
								return Err(io_exception(format!(
									"invalid name-/desc-a in line {}",
									reader.get_line_number()
								)));
							}

							read_separator(reader)?;

							let dst_name = match reader.next_col()? {
								Some(n) if !n.is_empty() => n,
								_ => {
									return Err(io_exception(format!(
										"missing name-b in line {}",
										reader.get_line_number()
									)))
								}
							};

							let src_owner = dots_to_slashes(&substring(&src_sel, 0, src_sep_pos));

							if last_class.as_ref() != Some(&src_owner) {
								last_class = Some(src_owner.clone());
								visit_last_class = visitor.visit_class(&src_owner)?
									&& visitor.visit_element_content(MappedElementKind::Class)?;
							}

							if visit_last_class {
								let src_name = substring(&src_sel, src_sep_pos + 1, desc_sep_pos);
								let src_desc_begin = desc_sep_pos + if is_field { 1 } else { 0 };
								let src_desc = substring(&src_sel, src_desc_begin, src_sel.len_utf16() as i32);

								let visited = if is_field {
									visitor.visit_field(&src_name, Some(&src_desc))?
								} else {
									visitor.visit_method(&src_name, Some(&src_desc))?
								};

								if visited {
									let kind = if is_field { MappedElementKind::Field } else { MappedElementKind::Method };
									visitor.visit_dst_name(kind, 0, &dst_name)?;
									visitor.visit_element_content(kind)?;
								}
							}
						} else if reader.next_col_string(&p)? {
							// package: p <name-a> = <name-b> (skipped)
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
			// `assert markIdx == 1;` (Java assertions disabled)
		}
	}

	if let Some(tree) = &tree {
		// `((MappingTree) visitor).accept(parentVisitor)`
		tree.accept_mapping_visitor(visitor)?;
	}

	Ok(())
}

/// `private static void readSeparator(ColumnFileReader reader) throws IOException`
fn read_separator(reader: &mut ColumnFileReader) -> JResult<()> {
	if !reader.next_col_string(&JStr::from("="))? {
		return Err(io_exception(format!(
			"missing separator in line {} (expected \" = \")",
			reader.get_line_number()
		)));
	}

	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;
	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::util::EnumSet;

	/// Recording visitor, a line-for-line copy of `Rec` in
	/// `testdata/jobf_file_reader/JobfDump.java` (javac'd against mapping-io-0.8.0.jar;
	/// `expected.txt` = `java JobfDump < cases.txt`, OpenJDK 25).
	struct Rec {
		sb: String,
		flags: EnumSet<MappingFlag>,
		passes: i32,
		header_ret: bool,
		content_ret: bool,
		class_ret: bool,
		elem_ret: bool,
		member_ret: bool,
	}

	impl Rec {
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
			Ok(self.member_ret)
		}

		fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
			self.l(format!("method {} {}", src_name, opt(src_desc)));
			Ok(self.member_ret)
		}

		fn visit_method_arg(&mut self, a: i32, b: i32, n: Option<&JStr>) -> JResult<bool> {
			self.l(format!("arg {} {} {}", a, b, opt(n)));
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

	/// `JobfDump.run(mode, in)`.
	fn run(mode: &str, input: &str) -> String {
		let mut flags = EnumSet::none_of();
		let mut passes = 1;
		match mode {
			"multi" => {
				flags.add(MappingFlag::NeedsMultiplePasses);
				passes = 2;
			}
			"nomark" => passes = 2,
			"uniq" => {
				flags.add(MappingFlag::NeedsElementUniqueness);
			}
			_ => {}
		}
		let mut r = Rec {
			sb: String::new(),
			flags,
			passes,
			header_ret: mode != "noheader",
			content_ret: mode != "nocontent",
			class_ret: mode != "noclass",
			elem_ret: mode != "noelem",
			member_ret: mode != "nomember",
		};
		let text = JStr::from(input);
		let res = java_try(|| {
			let mut reader = BufferedReader::from_jstr(&text);
			if mode == "ns" {
				read_reader_string_string_mapping_visitor(&mut reader, &JStr::from("obf"), &JStr::from("named"), &mut r)
			} else {
				read_reader_mapping_visitor(&mut reader, &mut r)
			}
		});
		if let Err(t) = res {
			r.l(format!("! {}", t));
		}
		r.sb
	}

	/// `JobfDump.main` over `cases.txt`.
	fn dump(cases: &str) -> String {
		let mut out = String::new();
		for line in cases.lines() {
			let (mode, raw) = line.split_once('\t').unwrap();
			let input = raw.replace("\\n", "\n").replace("\\r", "\r").replace("\\t", "\t");
			out.push_str(&format!("=== {} {}\n", mode, raw));
			out.push_str(&run(mode, &input));
		}
		out
	}

	/// All cases against the real library's output, line for line.
	#[test]
	fn matches_real_library() {
		let cases = include_str!("testdata/jobf_file_reader/cases.txt");
		let expected = include_str!("testdata/jobf_file_reader/expected.txt");
		let actual = dump(cases);
		let (mut a, mut e) = (actual.lines(), expected.lines());
		let mut n = 0;
		loop {
			n += 1;
			match (a.next(), e.next()) {
				(None, None) => break,
				(x, y) => assert_eq!(x, y, "line {} differs", n),
			}
		}
	}

	#[test]
	fn class_dst_gets_src_package() {
		assert_eq!(
			run("plain", "c com.a.A = B\n"),
			"header\nns source [target]\ncontent\nclass com/a/A\ndst CLASS 0 com/a/B\nelem CLASS\nend\n"
		);
	}

	#[test]
	fn separator_error_text() {
		assert_eq!(
			run("plain", "f a.b:I x\n"),
			"header\nns source [target]\ncontent\n! java.io.IOException: missing separator in line 1 (expected \" = \")\n"
		);
	}
}
