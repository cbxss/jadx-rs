// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/simple/RecafSimpleFileReader.java
//! `public final class RecafSimpleFileReader` (private constructor) → free functions. Reads the
//! Recaf Simple format: one mapping per line, columns separated by `' '`:
//! `cls dst` (class), `cls.name dst` (field without descriptor), `cls.name desc dst` (field with
//! descriptor), `cls.name(args)ret dst` (method). Blank lines and lines starting with `#` (after
//! `trim()`) are skipped. Only reached through an explicit `RECAF_SIMPLE_FILE` format (never
//! auto-detected).
//!
//! Overloads named by OwnershipGen's rule: `read(Reader, MappingVisitor)` →
//! `read_reader_mapping_visitor`, `read(Reader, String, String, MappingVisitor)` →
//! `read_reader_string_string_mapping_visitor`; the private `ColumnFileReader` overload →
//! `read_column_file_reader_string_string_mapping_visitor`.
//!
//! Control flow, exception texts and visit order checked against the 0.8.0 jar (`javap -c -p`
//! and a recording visitor run on the real library; see `testdata/recaf_simple_file_reader`).
//! Unlike the SRG reader there is no pending class-content visit: a class line visits its
//! element content right away; a member line whose owner differs from the last class visits the
//! owner class (no dst name) and its element content first. The `assert markIdx == 1` after
//! `reader.reset()` is a Java `assert` (disabled at runtime).

use jadx_java::java::exceptions::{throw, JavaThrowable, ILLEGAL_STATE_EXCEPTION, IO_EXCEPTION};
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
		let hash = JStr::from("#");
		let space = JStr::from(" ");
		let open_paren = JStr::from("(");

		loop {
			if visitor.visit_header()? {
				visitor.visit_namespaces(source_ns, &target_namespaces)?;
			}

			if visitor.visit_content()? {
				let mut last_class: Option<JStr> = None;
				let mut visit_last_class = false;

				loop {
					// `continue` in the Java do-while body = `break 'line` (falls to `nextLine`)
					'line: {
						// Skip comments and empty lines
						let Some(line) = reader.next_cols(true)? else { break 'line };
						if line.trim().is_empty() || line.trim().starts_with(&hash) {
							break 'line;
						}

						let parts = line.split(&space);

						if parts.len() < 2 {
							return Err(insufficient_column_count(reader));
						}

						let dot_pos = parts[0].last_index_of_char(DOT);

						if dot_pos < 0 {
							// class: <src> <dst>
							let src_name = parts[0].clone();
							let dst_name = parts[1].clone();
							last_class = Some(src_name.clone());
							visit_last_class = visitor.visit_class(&src_name)?;

							if visit_last_class {
								visitor.visit_dst_name(MappedElementKind::Class, 0, &dst_name)?;
								visit_last_class = visitor.visit_element_content(MappedElementKind::Class)?;
							}

							break 'line;
						}

						// member: owner class first
						let owner = parts[0].substring(0, dot_pos);

						if last_class.as_ref() != Some(&owner) {
							last_class = Some(owner.clone());
							visit_last_class = visitor.visit_class(&owner)?
								&& visitor.visit_element_content(MappedElementKind::Class)?;
						}

						if !visit_last_class {
							break 'line;
						}

						let member_identifier = parts[0].substring_from(dot_pos + 1);
						let (src_name, src_desc, dst_name, is_method): (JStr, Option<JStr>, JStr, bool) = if parts.len() >= 3 {
							// field with descriptor: <cls>.<name> <desc> <dst>
							(member_identifier, Some(parts[1].clone()), parts[2].clone(), false)
						} else if parts.len() == 2 {
							// field without descriptor or method: <cls>.<name>[(<args>)<ret>] <dst>
							let method_desc_pos = member_identifier.last_index_of(&open_paren);

							if method_desc_pos < 0 {
								(member_identifier, None, parts[1].clone(), false)
							} else {
								(
									member_identifier.substring(0, method_desc_pos),
									Some(member_identifier.substring_from(method_desc_pos)),
									parts[1].clone(),
									true,
								)
							}
						} else {
							// unreachable (`parts.length < 2` threw above); kept as in Java
							return Err(insufficient_column_count(reader));
						};

						if !is_method && visitor.visit_field(&src_name, src_desc.as_ref())? {
							visitor.visit_dst_name(MappedElementKind::Field, 0, &dst_name)?;
							visitor.visit_element_content(MappedElementKind::Field)?;
						} else if is_method && visitor.visit_method(&src_name, src_desc.as_ref())? {
							visitor.visit_dst_name(MappedElementKind::Method, 0, &dst_name)?;
							visitor.visit_element_content(MappedElementKind::Method)?;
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

/// `private static void insufficientColumnCount(ColumnFileReader reader) throws IOException`
/// (always throws; returned as the `Err` for the caller to propagate).
fn insufficient_column_count(reader: &ColumnFileReader) -> JavaThrowable {
	JavaThrowable::new(
		&IO_EXCEPTION,
		format!("Invalid Recaf Simple line {}: Insufficient column count!", reader.get_line_number()),
	)
}

#[cfg(test)]
mod tests {
	use super::*;
	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::util::EnumSet;

	/// Recording visitor, a line-for-line copy of `Rec` in
	/// `testdata/recaf_simple_file_reader/RecafDump.java` (javac'd against mapping-io-0.8.0.jar;
	/// `expected.txt` = `java RecafDump < cases.txt`).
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

	/// `RecafDump.run(mode, in)`.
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

	/// `RecafDump.main` over `cases.txt`.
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
		let cases = include_str!("testdata/recaf_simple_file_reader/cases.txt");
		let expected = include_str!("testdata/recaf_simple_file_reader/expected.txt");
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
	fn insufficient_columns_reports_line_number() {
		assert_eq!(
			run("plain", "a b\nc\n"),
			"header\nns source [target]\ncontent\nclass a\ndst CLASS 0 b\nelem CLASS\n\
			 ! java.io.IOException: Invalid Recaf Simple line 2: Insufficient column count!\n"
		);
	}
}
