// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/srg/JamFileReader.java
//! `public final class JamFileReader` (private constructor) → free functions. Reads JAM
//! (`CL` / `FD` / `MD` / `MP` lines, columns separated by `' '`, indentation `'\t'`).
//! Overloads named by OwnershipGen's rule: `read(Reader, MappingVisitor)` →
//! `read_reader_mapping_visitor`, `read(Reader, String, String, MappingVisitor)` →
//! `read_reader_string_string_mapping_visitor`; the private `ColumnFileReader` overload →
//! `read_column_file_reader_string_string_mapping_visitor`.
//!
//! No sources jar is available; control flow, exception texts and visit order were rebuilt from
//! `javap -c -p` of the 0.8.0 jar and checked with a recording visitor run on the real library
//! (see `testdata/jam_file_reader`). Lines with any other tag are skipped. `MP` lines take an
//! optional parameter descriptor (`MP <cls> <mth> <mth-desc> <pos> [<arg-desc>] <name-b>`), which
//! is validated but not passed on. `Integer.parseInt` on the parameter position throws
//! `NumberFormatException` (unchecked), including `parseInt(null)` ("Cannot parse null string",
//! JDK 25 text) when the column is missing.
//! The `assert markIdx == 1` after `reader.reset()` is a Java `assert` (disabled at runtime).

use jadx_java::java::exceptions::{throw, JavaThrowable, ILLEGAL_STATE_EXCEPTION, IO_EXCEPTION, NUMBER_FORMAT_EXCEPTION};
use jadx_java::java::io::BufferedReader;
use jadx_java::java::lang::Integer;
use jadx_java::java::{JResult, JStr};

use crate::ext::mapping_io::format::column_file_reader::ColumnFileReader;
use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_util::{NS_SOURCE_FALLBACK, NS_TARGET_FALLBACK};
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::tree::memory_mapping_tree::MemoryMappingTree;

const TAB: u16 = b'\t' as u16;
const SPACE: u16 = b' ' as u16;

fn io_exception(msg: impl Into<JStr>) -> JavaThrowable {
	JavaThrowable::new(&IO_EXCEPTION, msg)
}

/// `Integer.parseInt(String)` with Java's null handling (JDK 25 message).
fn parse_int_nullable(s: Option<&JStr>) -> i32 {
	match s {
		Some(s) => Integer::parse_int(s),
		None => throw(JavaThrowable::new(&NUMBER_FORMAT_EXCEPTION, "Cannot parse null string")),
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
		let cl = JStr::from("CL");
		let md = JStr::from("MD");
		let fd = JStr::from("FD");
		let mp = JStr::from("MP");

		loop {
			if visitor.visit_header()? {
				visitor.visit_namespaces(source_ns, &target_namespaces)?;
			}

			if visitor.visit_content()? {
				let mut last_class: Option<JStr> = None;
				let mut visit_last_class = false;
				let mut last_method: Option<JStr> = None;
				let mut last_method_desc: Option<JStr> = None;
				let mut visit_last_member = false;
				let mut visit_last_method_content = false;

				loop {
					// `continue` in the Java do-while body = `break 'line` (falls to `nextLine`)
					'line: {
						let mut is_arg = false;

						if reader.next_col_string(&cl)? {
							// class: CL <src> <dst>
							let src_name = match reader.next_col()? {
								Some(n) if !n.is_empty() => n,
								_ => {
									return Err(io_exception(format!(
										"missing class-name-a in line {}",
										reader.get_line_number()
									)))
								}
							};

							last_class = Some(src_name.clone());
							visit_last_class = visitor.visit_class(&src_name)?;

							if visit_last_class {
								let dst_name = match reader.next_col()? {
									Some(n) if !n.is_empty() => n,
									_ => {
										return Err(io_exception(format!(
											"missing class-name-b in line {}",
											reader.get_line_number()
										)))
									}
								};

								visitor.visit_dst_name(MappedElementKind::Class, 0, &dst_name)?;
								visit_last_class = visitor.visit_element_content(MappedElementKind::Class)?;
							}
						} else {
							let is_method = reader.next_col_string(&md)?;

							if !(is_method || reader.next_col_string(&fd)? || {
								is_arg = reader.next_col_string(&mp)?;
								is_arg
							}) {
								break 'line;
							}

							// method: MD <cls-a> <name-a> <desc-a> <name-b>
							// field: FD <cls-a> <name-a> <desc-a> <name-b>
							// parameter: MP <cls-a> <mth-name-a> <mth-desc-a> <pos> [<arg-desc-a>] <name-b>
							let cls_src_name = match reader.next_col()? {
								Some(n) => n,
								None => {
									return Err(io_exception(format!(
										"missing class-name-a in line {}",
										reader.get_line_number()
									)))
								}
							};

							let member_src_name = match reader.next_col()? {
								Some(n) if !n.is_empty() => n,
								_ => {
									return Err(io_exception(format!(
										"missing member-name-a in line {}",
										reader.get_line_number()
									)))
								}
							};

							let member_src_desc = match reader.next_col()? {
								Some(d) if !d.is_empty() => d,
								_ => {
									return Err(io_exception(format!(
										"missing member-desc-a in line {}",
										reader.get_line_number()
									)))
								}
							};

							let col5 = reader.next_col()?;
							let col6 = reader.next_col()?;
							let col7 = reader.next_col()?;
							let mut arg_src_pos = -1;
							let dst_name: Option<JStr>;

							if !is_arg {
								dst_name = col5;
							} else {
								arg_src_pos = parse_int_nullable(col5.as_ref());

								if col7.as_ref().is_none_or(|c| c.is_empty()) {
									dst_name = col6;
								} else {
									// argSrcDesc: validated, otherwise unused
									if col6.as_ref().is_none_or(|c| c.is_empty()) {
										return Err(io_exception(format!(
											"missing parameter-desc-a in line {}",
											reader.get_line_number()
										)));
									}

									dst_name = col7;
								}
							}

							let dst_name = match dst_name {
								Some(n) if !n.is_empty() => n,
								_ => {
									return Err(io_exception(format!(
										"missing name-b in line {}",
										reader.get_line_number()
									)))
								}
							};

							if last_class.as_ref() != Some(&cls_src_name) {
								last_class = Some(cls_src_name.clone());
								last_method = None;
								last_method_desc = None;
								visit_last_class = visitor.visit_class(&cls_src_name)?
									&& visitor.visit_element_content(MappedElementKind::Class)?;
							}

							if !visit_last_class {
								break 'line;
							}

							let mut is_new_method = false;
							let is_field = !is_method && !is_arg;

							if is_field {
								visit_last_member = visitor.visit_field(&member_src_name, Some(&member_src_desc))?;
							} else if !is_arg || {
								is_new_method = last_method.as_ref() != Some(&member_src_name)
									|| last_method_desc.as_ref() != Some(&member_src_desc);
								is_new_method
							} {
								last_method = Some(member_src_name.clone());
								last_method_desc = Some(member_src_desc.clone());
								visit_last_member = visitor.visit_method(&member_src_name, Some(&member_src_desc))?;
								visit_last_method_content = false;
							}

							if !visit_last_member {
								break 'line;
							}

							if is_field {
								visitor.visit_dst_name(MappedElementKind::Field, 0, &dst_name)?;
								visitor.visit_element_content(MappedElementKind::Field)?;
							} else {
								if is_method {
									visitor.visit_dst_name(MappedElementKind::Method, 0, &dst_name)?;
								}

								if is_method || is_new_method {
									visit_last_method_content = visitor.visit_element_content(MappedElementKind::Method)?;
								}

								if is_arg
									&& visit_last_method_content
									&& visitor.visit_method_arg(arg_src_pos, -1, None)?
								{
									visitor.visit_dst_name(MappedElementKind::MethodArg, 0, &dst_name)?;
									visitor.visit_element_content(MappedElementKind::MethodArg)?;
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
			// `assert markIdx == 1;` (Java assertions disabled)
		}
	}

	if let Some(tree) = &tree {
		// `((MappingTree) visitor).accept(parentVisitor)`
		tree.accept_mapping_visitor(visitor)?;
	}

	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;
	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::util::EnumSet;

	/// Recording visitor, a line-for-line copy of `Rec` in `testdata/jam_file_reader/JamDump.java`
	/// (javac'd against mapping-io-0.8.0.jar; `expected.txt` = `java JamDump < cases.txt`).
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

	/// `JamDump.run(mode, in)`.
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
				read_reader_string_string_mapping_visitor(&mut reader, &JStr::from("obf"), &JStr::from("srg"), &mut r)
			} else {
				read_reader_mapping_visitor(&mut reader, &mut r)
			}
		});
		if let Err(t) = res {
			r.l(format!("! {}", t));
		}
		r.sb
	}

	/// `JamDump.main` over `cases.txt`.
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
		let cases = include_str!("testdata/jam_file_reader/cases.txt");
		let expected = include_str!("testdata/jam_file_reader/expected.txt");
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
	fn mp_with_arg_desc() {
		assert_eq!(
			run("plain", "MP a b (I)V 0 I p\n"),
			"header\nns source [target]\ncontent\nclass a\nelem CLASS\nmethod b (I)V\nelem METHOD\narg 0 -1 null\ndst METHOD_ARG 0 p\nelem METHOD_ARG\nend\n"
		);
	}
}
