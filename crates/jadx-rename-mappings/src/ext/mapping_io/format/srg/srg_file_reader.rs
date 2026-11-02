// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/srg/SrgFileReader.java
//! `public final class SrgFileReader` (private constructor) → free functions. Reads SRG and XSRG
//! (`PK:` / `CL:` / `FD:` / `MD:` lines, columns separated by `' '`, indentation `'\t'`).
//! Overloads named by OwnershipGen's rule: `read(Reader, MappingVisitor)` →
//! `read_reader_mapping_visitor`, `read(Reader, String, String, MappingVisitor)` →
//! `read_reader_string_string_mapping_visitor`; the private `ColumnFileReader` overload →
//! `read_column_file_reader_string_string_mapping_visitor`.
//!
//! Control flow, exception texts and visit order checked against the 0.8.0 jar (`javap -c -p`
//! and a recording visitor run on the real library; see `testdata/srg_file_reader`). `PK:` and
//! any other unknown line are skipped. Once an `FD:` line with 4 columns is seen, the format is
//! XSRG for the rest of the file (every later `FD:` line needs descriptors).
//!
//! Divergence (API): for SRG fields Java calls `visitDstDesc(kind, 0, null)`; the Rust
//! `MappingVisitor::visit_dst_desc` takes a non-null `&JStr`, so the call is skipped when the
//! descriptor is null. Every 0.8.0 `visitDstDesc` implementation reachable from jadx
//! (`MemoryMappingTree`: interface default no-op; `MappingSourceNsSwitch`: stores into a slot that
//! is null already) treats the null call as a no-op.
//! The `assert markIdx == 1` after `reader.reset()` is a Java `assert` (disabled at runtime).

use jadx_java::java::exceptions::{throw, JavaThrowable, ILLEGAL_STATE_EXCEPTION, IO_EXCEPTION};
use jadx_java::java::io::BufferedReader;
use jadx_java::java::{JResult, JStr};

use crate::ext::mapping_io::format::column_file_reader::ColumnFileReader;
use crate::ext::mapping_io::format::mapping_format::MappingFormat;
use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_util::{NS_SOURCE_FALLBACK, NS_TARGET_FALLBACK};
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::tree::memory_mapping_tree::MemoryMappingTree;

const TAB: u16 = b'\t' as u16;
const SPACE: u16 = b' ' as u16;
const SLASH: u16 = b'/' as u16;

fn io_exception(msg: impl Into<JStr>) -> JavaThrowable {
	JavaThrowable::new(&IO_EXCEPTION, msg)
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
	let mut format = MappingFormat::SrgFile;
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
		let cl = JStr::from("CL:");
		let md = JStr::from("MD:");
		let fd = JStr::from("FD:");

		loop {
			if visitor.visit_header()? {
				visitor.visit_namespaces(source_ns, &target_namespaces)?;
			}

			if visitor.visit_content()? {
				let mut last_class_src_name: Option<JStr> = None;
				let mut last_class_dst_name: Option<JStr> = None;
				let mut class_content_visit_pending = false;

				loop {
					// `continue` in the Java do-while body = `break 'line` (falls to `nextLine`)
					'line: {
						if reader.next_col_string(&cl)? {
							// class: CL: <src> <dst>
							let src_name = match reader.next_col()? {
								Some(n) if !n.is_empty() => n,
								_ => {
									return Err(io_exception(format!(
										"missing class-name-a in line {}",
										reader.get_line_number()
									)))
								}
							};

							if class_content_visit_pending {
								visitor.visit_element_content(MappedElementKind::Class)?;
								class_content_visit_pending = false;
							}

							last_class_src_name = Some(src_name.clone());

							if visitor.visit_class(&src_name)? {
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
								last_class_dst_name = Some(dst_name);
								class_content_visit_pending = true;
							}
						} else {
							let is_method = reader.next_col_string(&md)?;

							if !(is_method || reader.next_col_string(&fd)?) {
								break 'line;
							}

							// method: MD: <cls-a>/<name-a> <desc-a> <cls-b>/<name-b> <desc-b>
							// field: FD: <cls-a>/<name-a> <cls-b>/<name-b>
							//   or (XSRG) FD: <cls-a>/<name-a> <desc-a> <cls-b>/<name-b> <desc-b>
							let src = match reader.next_col()? {
								Some(s) => s,
								None => {
									return Err(io_exception(format!(
										"missing class-/name-a in line {}",
										reader.get_line_number()
									)))
								}
							};

							let src_sep_pos = src.last_index_of_char(SLASH);

							if src_sep_pos <= 0 || src_sep_pos == src.len_utf16() as i32 - 1 {
								return Err(io_exception(format!(
									"invalid class-/name-a in line {}",
									reader.get_line_number()
								)));
							}

							let mut cols: [Option<JStr>; 3] = [None, None, None];

							for col in cols.iter_mut() {
								*col = reader.next_col()?;
							}

							if !is_method && cols[1].is_some() && cols[2].is_some() {
								format = MappingFormat::XsrgFile;
							}

							let [col0, col1, col2] = cols;
							let src_desc: Option<JStr>;
							let dst_name: Option<JStr>;
							let dst_desc: Option<JStr>;

							if is_method || format == MappingFormat::XsrgFile {
								src_desc = match col0 {
									Some(d) if !d.is_empty() => Some(d),
									_ => {
										return Err(io_exception(format!(
											"missing desc-a in line {}",
											reader.get_line_number()
										)))
									}
								};
								dst_name = col1;
								dst_desc = match col2 {
									Some(d) if !d.is_empty() => Some(d),
									_ => {
										return Err(io_exception(format!(
											"missing desc-b in line {}",
											reader.get_line_number()
										)))
									}
								};
							} else {
								src_desc = None;
								dst_name = col0;
								dst_desc = None;
							}

							let dst_name = match dst_name {
								Some(n) => n,
								None => {
									return Err(io_exception(format!(
										"missing class-/name-b in line {}",
										reader.get_line_number()
									)))
								}
							};

							let dst_sep_pos = dst_name.last_index_of_char(SLASH);

							if dst_sep_pos <= 0 || dst_sep_pos == dst_name.len_utf16() as i32 - 1 {
								return Err(io_exception(format!(
									"invalid class-/name-b in line {}",
									reader.get_line_number()
								)));
							}

							let src_owner = src.substring(0, src_sep_pos);
							let dst_owner = dst_name.substring(0, dst_sep_pos);
							let class_visit_required = last_class_src_name.as_ref() != Some(&src_owner)
								|| last_class_dst_name.as_ref() != Some(&dst_owner);

							if class_visit_required {
								if class_content_visit_pending {
									visitor.visit_element_content(MappedElementKind::Class)?;
									class_content_visit_pending = false;
								}

								if !visitor.visit_class(&src_owner)? {
									last_class_src_name = Some(src_owner);
									break 'line;
								}

								class_content_visit_pending = true;
							}

							last_class_src_name = Some(src_owner);

							if class_visit_required {
								visitor.visit_dst_name(MappedElementKind::Class, 0, &dst_owner)?;
								last_class_dst_name = Some(dst_owner);
							}

							if class_content_visit_pending {
								class_content_visit_pending = false;

								if !visitor.visit_element_content(MappedElementKind::Class)? {
									break 'line;
								}
							}

							let src_name = src.substring_from(src_sep_pos + 1);

							if (is_method && visitor.visit_method(&src_name, src_desc.as_ref())?)
								|| (!is_method && visitor.visit_field(&src_name, src_desc.as_ref())?)
							{
								let kind = if is_method { MappedElementKind::Method } else { MappedElementKind::Field };
								visitor.visit_dst_name(kind, 0, &dst_name.substring_from(dst_sep_pos + 1))?;

								// `visitor.visitDstDesc(kind, 0, dstDesc)`; null → skipped (see module doc)
								if let Some(dst_desc) = &dst_desc {
									visitor.visit_dst_desc(kind, 0, dst_desc)?;
								}

								visitor.visit_element_content(kind)?;
							}
						}
					}

					if !reader.next_line(0)? {
						break;
					}
				}

				if class_content_visit_pending {
					visitor.visit_element_content(MappedElementKind::Class)?;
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

	/// Recording visitor, a line-for-line copy of `Rec` in `testdata/srg_file_reader/SrgDump.java`
	/// (javac'd against mapping-io-0.8.0.jar; `expected.txt` = `java SrgDump < cases.txt`).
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

	/// `SrgDump.run(mode, in)`.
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

	/// `SrgDump.main` over `cases.txt`.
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

	/// All cases against the real library's output. The only difference allowed is the documented
	/// API divergence: Java's `visitDstDesc(kind, 0, null)` for SRG fields isn't issued.
	#[test]
	fn matches_real_library() {
		let cases = include_str!("testdata/srg_file_reader/cases.txt");
		let expected: String = include_str!("testdata/srg_file_reader/expected.txt")
			.lines()
			.filter(|l| !(l.starts_with("dstdesc ") && l.ends_with(" null")))
			.map(|l| format!("{}\n", l))
			.collect();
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
	fn srg_field_skips_null_dst_desc() {
		assert_eq!(
			run("plain", "FD: a/b c/d\n"),
			"header\nns source [target]\ncontent\nclass a\ndst CLASS 0 c\nelem CLASS\nfield b null\ndst FIELD 0 d\nelem FIELD\nend\n"
		);
	}
}
