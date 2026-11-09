// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/srg/TsrgFileReader.java
//! `public final class TsrgFileReader` (private constructor) → free functions. Reads CSRG, TSRG
//! and TSRG v2 (columns separated by `' '`, indentation `'\t'`). Overloads named by
//! OwnershipGen's rule: `getNamespaces(Reader)` → `get_namespaces_reader`, `read(Reader,
//! MappingVisitor)` → `read_reader_mapping_visitor`, `read(Reader, String, String,
//! MappingVisitor)` → `read_reader_string_string_mapping_visitor`; the private `ColumnFileReader`
//! overloads → `get_namespaces_column_file_reader` /
//! `read_column_file_reader_string_string_mapping_visitor`.
//!
//! Control flow, exception texts and visit order checked against the 0.8.0 jar (`javap -c -p`
//! and a recording visitor run on the real library; see `testdata/tsrg_file_reader`).
//! A file starting with the `tsrg2` column is TSRG v2 (namespaces from the header line);
//! otherwise every line with at least 4 space-split parts whose fourth part doesn't start with
//! `#` is a CSRG line (and the format stays CSRG for the rest of the file, though shorter lines
//! are still read as TSRG class lines). The CSRG `line.split("((?<= )|(?= ))")` is
//! `split_keep_spaces` (the shared `JStr::split` takes literals only).
//! The `assert markIdx == 1` after `reader.reset()` is a Java `assert` (disabled at runtime).

use jadx_java::java::exceptions::{
	throw, JavaThrowable, ILLEGAL_ARGUMENT_EXCEPTION, ILLEGAL_STATE_EXCEPTION, IO_EXCEPTION, NULL_POINTER_EXCEPTION,
};
use jadx_java::java::io::BufferedReader;
use jadx_java::java::list::JList;
use jadx_java::java::{JResult, JStr};

use crate::ext::mapping_io::format::column_file_reader::ColumnFileReader;
use crate::ext::mapping_io::format::mapping_format::MappingFormat;
use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_util::{NS_SOURCE_FALLBACK, NS_TARGET_FALLBACK};
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;

const TAB: u16 = b'\t' as u16;
const SPACE: u16 = b' ' as u16;

fn io_exception(msg: impl Into<JStr>) -> JavaThrowable {
	JavaThrowable::new(&IO_EXCEPTION, msg)
}

/// `public static List<String> getNamespaces(Reader reader) throws IOException`
pub fn get_namespaces_reader(reader: &mut BufferedReader<'_>) -> JResult<JList<JStr>> {
	get_namespaces_column_file_reader(&mut ColumnFileReader::new(reader, TAB, SPACE))
}

/// `private static List<String> getNamespaces(ColumnFileReader reader) throws IOException`
fn get_namespaces_column_file_reader(reader: &mut ColumnFileReader) -> JResult<JList<JStr>> {
	if reader.next_col_string(&JStr::from("tsrg2"))? {
		// tsrg2 magic
		let mut ret: JList<JStr> = JList::new();

		while let Some(ns) = reader.next_col()? {
			ret.add(ns);
		}

		Ok(ret)
	} else {
		// assume tsrg1: `Arrays.asList(NS_SOURCE_FALLBACK, NS_TARGET_FALLBACK)`
		Ok(JList::from(vec![NS_SOURCE_FALLBACK.clone(), NS_TARGET_FALLBACK.clone()]))
	}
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

/// `line.split("((?<= )|(?= ))")`: split on spaces, keeping each space as its own part. A
/// zero-width match at index 0 yields no leading empty part, trailing empty parts are dropped,
/// and a line without a match (no space, incl. `""`) yields `[line]`.
fn split_keep_spaces(line: &JStr) -> Vec<JStr> {
	let u = &*line.as_utf16();

	if u.is_empty() {
		return vec![line.clone()];
	}

	let mut ret = Vec::new();
	let mut start = 0usize;

	for (i, &c) in u.iter().enumerate() {
		if c == SPACE {
			if start < i {
				ret.push(JStr::from_utf16(&u[start..i]));
			}

			ret.push(JStr::from_utf16(&u[i..i + 1]));
			start = i + 1;
		}
	}

	if start < u.len() {
		ret.push(JStr::from_utf16(&u[start..]));
	}

	ret
}

/// `private static void read(ColumnFileReader reader, String sourceNs, String targetNs,
/// MappingVisitor visitor) throws IOException`
fn read_column_file_reader_string_string_mapping_visitor(
	reader: &mut ColumnFileReader,
	source_ns: &JStr,
	target_ns: &JStr,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	let mut format = if reader.next_col_string(&JStr::from("tsrg2"))? {
		MappingFormat::Tsrg2File
	} else {
		MappingFormat::TsrgFile
	};
	let src_namespace: JStr;
	let dst_namespaces: JList<JStr>;
	let mut reader_marked = false;

	if format == MappingFormat::Tsrg2File {
		src_namespace = match reader.next_col()? {
			Some(ns) if !ns.is_empty() => ns,
			_ => return Err(io_exception("no source namespace in TSRG v2 header")),
		};

		let mut namespaces: JList<JStr> = JList::new();

		while !reader.is_at_eol() {
			let dst_namespace = match reader.next_col()? {
				Some(ns) if !ns.is_empty() => ns,
				_ => return Err(io_exception("empty destination namespace in TSRG v2 header")),
			};

			namespaces.add(dst_namespace);
		}

		dst_namespaces = namespaces;
		reader.next_line(0)?;
	} else {
		if source_ns.is_empty() {
			throw(JavaThrowable::new(
				&ILLEGAL_ARGUMENT_EXCEPTION,
				"provided source namespace must not be null or empty",
			));
		}

		src_namespace = source_ns.clone();

		if target_ns.is_empty() {
			throw(JavaThrowable::new(
				&ILLEGAL_ARGUMENT_EXCEPTION,
				"provided target namespace must not be null or empty",
			));
		}

		dst_namespaces = JList::singleton_list(target_ns.clone());
	}

	if visitor.get_flags().contains(MappingFlag::NeedsMultiplePasses) {
		reader.mark();
		reader_marked = true;
	}

	let dst_ns_count = dst_namespaces.len() as i32;
	let mut name_tmp: Option<Vec<JStr>> = if dst_namespaces.len() > 1 {
		Some(Vec::with_capacity(dst_namespaces.len() - 1))
	} else {
		None
	};
	let hash = JStr::from("#");
	let slash = JStr::from("/");

	loop {
		if visitor.visit_header()? {
			visitor.visit_namespaces(&src_namespace, &dst_namespaces)?;
		}

		if visitor.visit_content()? {
			let mut last_class: Option<JStr> = None;
			let mut visit_last_class = false;

			loop {
				// `continue` in the Java do-while body = `break 'line` (falls to `nextLine`)
				'line: {
					if reader.has_extra_indents()? {
						break 'line;
					}

					reader.mark();
					let line = reader.next_cols(false)?;

					if line.as_ref().is_none_or(|l| l.is_empty()) && reader.is_at_eof() {
						reader.discard_mark();
						break 'line;
					}

					reader.reset();
					reader.discard_mark();
					// `line.split(..)` on a null line throws NullPointerException
					let line = match line {
						Some(l) => l,
						None => throw(JavaThrowable::without_message(&NULL_POINTER_EXCEPTION)),
					};
					let parts = split_keep_spaces(&line);

					if format != MappingFormat::Tsrg2File && parts.len() >= 4 && !parts[3].starts_with(&hash) {
						// CSRG
						format = MappingFormat::CsrgFile;
						let class_name = &parts[0];

						if class_name.is_empty() {
							return Err(io_exception(format!(
								"missing class-name-a in line {}",
								reader.get_line_number()
							)));
						}

						if last_class.as_ref() != Some(class_name) {
							last_class = Some(class_name.clone());
							visit_last_class = visitor.visit_class(class_name)?
								&& visitor.visit_element_content(MappedElementKind::Class)?;
						}

						if !visit_last_class {
							break 'line;
						}

						if parts.len() >= 6 && !parts[5].starts_with(&hash) {
							// method
							let dst_name = if parts.len() == 6 { None } else { Some(&parts[6]) };
							let dst_name = match dst_name {
								Some(n) if !n.is_empty() && !n.starts_with(&hash) => n,
								_ => {
									return Err(io_exception(format!(
										"missing method-name-b in line {}",
										reader.get_line_number()
									)))
								}
							};

							if visitor.visit_method(&parts[2], Some(&parts[4]))? {
								visitor.visit_dst_name(MappedElementKind::Method, 0, dst_name)?;
								visitor.visit_element_content(MappedElementKind::Method)?;
							}
						} else if parts.len() >= 4 {
							// field
							let dst_name = if parts.len() == 4 { None } else { Some(&parts[4]) };
							let dst_name = match dst_name {
								Some(n) if !n.is_empty() && !n.starts_with(&hash) => n,
								_ => {
									return Err(io_exception(format!(
										"missing field-name-b in line {}",
										reader.get_line_number()
									)))
								}
							};

							if visitor.visit_field(&parts[2], None)? {
								visitor.visit_dst_name(MappedElementKind::Field, 0, dst_name)?;
								visitor.visit_element_content(MappedElementKind::Field)?;
							}
						} else {
							throw(JavaThrowable::new(
								&ILLEGAL_STATE_EXCEPTION,
								format!("invalid CSRG line: {}", line),
							));
						}
					} else {
						// TSRG, TSRG2
						let class_name = match reader.next_col()? {
							Some(n) => n,
							None => break 'line,
						};

						if class_name.ends_with(&slash) {
							// package mapping, not supported
							break 'line;
						}

						if class_name.is_empty() {
							return Err(io_exception(format!(
								"missing class-name-a in line {}",
								reader.get_line_number()
							)));
						}

						last_class = Some(class_name.clone());
						visit_last_class = visitor.visit_class(&class_name)?;

						if visit_last_class {
							visit_last_class = read_class(
								reader,
								format == MappingFormat::Tsrg2File,
								dst_ns_count,
								name_tmp.as_mut(),
								visitor,
							)?;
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
		// `assert markIdx == 1;` (Java assertions disabled)
	}

	Ok(())
}

/// `private static boolean readClass(ColumnFileReader reader, boolean isTsrg2, int dstNsCount,
/// List<String> nameTmp, MappingVisitor visitor) throws IOException`
fn read_class(
	reader: &mut ColumnFileReader,
	is_tsrg2: bool,
	dst_ns_count: i32,
	mut name_tmp: Option<&mut Vec<JStr>>,
	visitor: &mut dyn MappingVisitor,
) -> JResult<bool> {
	read_dst_names(reader, MappedElementKind::Class, 0, dst_ns_count, visitor)?;

	if !visitor.visit_element_content(MappedElementKind::Class)? {
		return Ok(false);
	}

	let paren = JStr::from("(");

	while reader.next_line(1)? {
		if reader.has_extra_indents()? {
			continue;
		}

		let src_name = match reader.next_col()? {
			Some(n) if !n.is_empty() => n,
			_ => {
				return Err(io_exception(format!(
					"missing member-name-a in line {}",
					reader.get_line_number()
				)))
			}
		};

		let arg = match reader.next_col()? {
			Some(a) => a,
			None => {
				return Err(io_exception(format!(
					"missing member-desc-a/member-name-b in line {}",
					reader.get_line_number()
				)))
			}
		};

		if arg.starts_with(&paren) {
			// method: <nameA> <descA> <names>...
			if visitor.visit_method(&src_name, Some(&arg))? {
				read_method(reader, dst_ns_count, visitor)?;
			}
		} else if !is_tsrg2 {
			// tsrg1 field, never has a desc: <nameA> <names>...
			if visitor.visit_field(&src_name, None)? {
				if arg.is_empty() {
					return Err(io_exception(format!(
						"missing field-name-b in line {}",
						reader.get_line_number()
					)));
				}

				visitor.visit_dst_name(MappedElementKind::Field, 0, &arg)?;
				read_element(reader, MappedElementKind::Field, 1, dst_ns_count, visitor)?;
			}
		} else {
			// tsrg2 field, may have desc: <nameA> <descA> <names>... or <nameA> <names>...
			for _ in 0..dst_ns_count - 1 {
				let name = match reader.next_col()? {
					Some(n) => n,
					None => {
						return Err(io_exception(format!(
							"missing name columns in line {}",
							reader.get_line_number()
						)))
					}
				};

				if name.is_empty() {
					return Err(io_exception(format!(
						"missing field-name-b in line {}",
						reader.get_line_number()
					)));
				}

				// `nameTmp.add(name)`: nameTmp is non-null whenever this loop runs (dstNsCount > 1)
				name_tmp.as_mut().expect("NullPointerException").push(name);
			}

			let last_name = reader.next_col()?;
			let dst_ns_offset: i32;
			let desc: Option<&JStr>;

			if last_name.is_none() {
				// no desc, arg was the first dst name
				dst_ns_offset = 1;
				desc = None;
			} else {
				dst_ns_offset = 0;

				if arg.is_empty() {
					return Err(io_exception(format!(
						"empty field-desc-a in line {}",
						reader.get_line_number()
					)));
				}

				desc = Some(&arg);
			}

			if visitor.visit_field(&src_name, desc)? {
				if last_name.is_none() && !arg.is_empty() {
					visitor.visit_dst_name(MappedElementKind::Field, 0, &arg)?;
				}

				for i in 0..dst_ns_count - 1 {
					let name = name_tmp.as_ref().expect("NullPointerException")[i as usize].clone();

					if !name.is_empty() {
						visitor.visit_dst_name(MappedElementKind::Field, i + dst_ns_offset, &name)?;
					}
				}

				if let Some(last_name) = last_name.as_ref().filter(|n| !n.is_empty()) {
					visitor.visit_dst_name(MappedElementKind::Field, dst_ns_count - 1, last_name)?;
				}

				visitor.visit_element_content(MappedElementKind::Field)?;
			}

			if let Some(name_tmp) = name_tmp.as_mut() {
				name_tmp.clear();
			}
		}
	}

	Ok(true)
}

/// `private static void readMethod(ColumnFileReader reader, int dstNsCount, MappingVisitor
/// visitor) throws IOException`
fn read_method(reader: &mut ColumnFileReader, dst_ns_count: i32, visitor: &mut dyn MappingVisitor) -> JResult<()> {
	read_dst_names(reader, MappedElementKind::Method, 0, dst_ns_count, visitor)?;

	if !visitor.visit_element_content(MappedElementKind::Method)? {
		return Ok(());
	}

	let static_ = JStr::from("static");

	while reader.next_line(2)? {
		if reader.has_extra_indents()? {
			continue;
		}

		if reader.next_col_string(&static_)? {
			// method is static
			continue;
		}

		let lv_index = reader.next_int_col()?;

		if lv_index < 0 {
			return Err(io_exception(format!(
				"missing/invalid parameter-lv-index in line {}",
				reader.get_line_number()
			)));
		}

		let src_name = match reader.next_col()? {
			Some(n) => n,
			None => {
				return Err(io_exception(format!(
					"missing parameter-name-a column in line {}",
					reader.get_line_number()
				)))
			}
		};
		let src_name = if src_name.is_empty() { None } else { Some(src_name) };

		if visitor.visit_method_arg(-1, lv_index, src_name.as_ref())? {
			read_element(reader, MappedElementKind::MethodArg, 0, dst_ns_count, visitor)?;
		}
	}

	Ok(())
}

/// `private static void readElement(ColumnFileReader reader, MappedElementKind kind, int
/// dstNsOffset, int dstNsCount, MappingVisitor visitor) throws IOException`
fn read_element(
	reader: &mut ColumnFileReader,
	kind: MappedElementKind,
	dst_ns_offset: i32,
	dst_ns_count: i32,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	read_dst_names(reader, kind, dst_ns_offset, dst_ns_count, visitor)?;
	visitor.visit_element_content(kind)?;
	Ok(())
}

/// `private static void readDstNames(ColumnFileReader reader, MappedElementKind subjectKind, int
/// dstNsOffset, int dstNsCount, MappingVisitor visitor) throws IOException`
fn read_dst_names(
	reader: &mut ColumnFileReader,
	subject_kind: MappedElementKind,
	dst_ns_offset: i32,
	dst_ns_count: i32,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	for dst_ns in dst_ns_offset..dst_ns_count {
		let name = match reader.next_col()? {
			Some(n) => n,
			None => {
				return Err(io_exception(format!(
					"missing name columns in line {}",
					reader.get_line_number()
				)))
			}
		};

		if name.is_empty() {
			return Err(io_exception(format!(
				"missing destination name in line {}",
				reader.get_line_number()
			)));
		}

		visitor.visit_dst_name(subject_kind, dst_ns, &name)?;
	}

	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;
	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::util::EnumSet;

	/// Recording visitor, a line-for-line copy of `Rec` in `testdata/tsrg_file_reader/TsrgDump.java`
	/// (javac'd against mapping-io-0.8.0.jar; `expected.txt` = `java TsrgDump < cases.txt`).
	struct Rec {
		sb: String,
		flags: EnumSet<MappingFlag>,
		passes: i32,
		header_ret: bool,
		content_ret: bool,
		class_ret: bool,
		elem_ret: bool,
		member_ret: bool,
		arg_ret: bool,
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

	fn list(l: &[JStr]) -> String {
		let d: Vec<String> = l.iter().map(|s| s.to_string()).collect();
		format!("[{}]", d.join(", "))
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
			self.l(format!("ns {} {}", src_namespace, list(dst_namespaces)));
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

		fn visit_method_arg(&mut self, arg_position: i32, lv_index: i32, src_name: Option<&JStr>) -> JResult<bool> {
			self.l(format!("arg {} {} {}", arg_position, lv_index, opt(src_name)));
			Ok(self.arg_ret)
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

	/// `TsrgDump.run(mode, in)`.
	fn run(mode: &str, input: &str) -> String {
		let mut flags = EnumSet::none_of();
		let mut passes = 1;
		match mode {
			"multi" => {
				flags.add(MappingFlag::NeedsMultiplePasses);
				passes = 2;
			}
			"nomark" => passes = 2,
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
			arg_ret: mode != "noarg",
		};
		let text = JStr::from(input);
		let res = java_try(|| {
			let mut reader = BufferedReader::from_jstr(&text);
			match mode {
				"getns" => {
					let ns = get_namespaces_reader(&mut reader)?;
					r.l(format!("getns {}", list(&ns)));
					Ok(())
				}
				"ns" => {
					read_reader_string_string_mapping_visitor(&mut reader, &JStr::from("obf"), &JStr::from("srg"), &mut r)
				}
				"nssrcempty" => {
					read_reader_string_string_mapping_visitor(&mut reader, &JStr::from(""), &JStr::from("srg"), &mut r)
				}
				"nsdstempty" => {
					read_reader_string_string_mapping_visitor(&mut reader, &JStr::from("obf"), &JStr::from(""), &mut r)
				}
				_ => read_reader_mapping_visitor(&mut reader, &mut r),
			}
		});
		if let Err(t) = res {
			r.l(format!("! {}", t));
		}
		r.sb
	}

	/// `TsrgDump.main` over `cases.txt`.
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

	/// All cases (CSRG, TSRG, TSRG v2, error paths, visitor return values, multiple passes,
	/// `getNamespaces`) against the real library's output.
	#[test]
	fn matches_real_library() {
		let cases = include_str!("testdata/tsrg_file_reader/cases.txt");
		let expected = include_str!("testdata/tsrg_file_reader/expected.txt");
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
	fn split_keep_spaces_matches_java_regex_split() {
		let s = |x: &str| -> Vec<String> { split_keep_spaces(&JStr::from(x)).iter().map(|p| p.to_string()).collect() };
		assert_eq!(s(""), [""]);
		assert_eq!(s("abc"), ["abc"]);
		assert_eq!(s("a b"), ["a", " ", "b"]);
		assert_eq!(s(" a"), [" ", "a"]);
		assert_eq!(s("a "), ["a", " "]);
		assert_eq!(s("a  b"), ["a", " ", " ", "b"]);
		assert_eq!(s("  "), [" ", " "]);
	}
}
