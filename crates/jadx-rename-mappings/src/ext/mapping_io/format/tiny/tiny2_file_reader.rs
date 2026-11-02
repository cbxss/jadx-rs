// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/tiny/Tiny2FileReader.java
//! `net.fabricmc.mappingio.format.tiny.Tiny2FileReader` (PORTING.md resolved question 19n):
//! reader for the Tiny v2 format (`tiny\t2\t<minor>\t<srcNs>\t<dstNs>*` header, tab-indented
//! sections). Static utility class → free functions; overloads named by OwnershipGen's rule
//! (`getNamespaces(Reader)` → `get_namespaces_reader`, `read(Reader, MappingVisitor)` →
//! `read_reader_mapping_visitor`; the private `ColumnFileReader` overloads likewise).
//!
//! The `assert markIdx == 1` after `reader.reset()` is not ported: Java assertions are disabled
//! by default (`$assertionsDisabled`), so it never fires in a normal JVM.

use jadx_java::java::exceptions::{throw, JavaThrowable, ILLEGAL_STATE_EXCEPTION, IO_EXCEPTION};
use jadx_java::java::io::BufferedReader;
use jadx_java::java::{JList, JResult, JStr};

use crate::ext::mapping_io::format::column_file_reader::ColumnFileReader;
use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;

const TAB: u16 = b'\t' as u16;

fn io_exception(msg: impl Into<JStr>) -> JavaThrowable {
	JavaThrowable::new(&IO_EXCEPTION, msg)
}

/// `new IOException("<msg> in line " + reader.getLineNumber())`.
fn io_exception_in_line(msg: &str, reader: &ColumnFileReader<'_, '_>) -> JavaThrowable {
	io_exception(format!("{} in line {}", msg, reader.get_line_number()))
}

/// `!reader.nextCol("tiny") || reader.nextIntCol() != 2 || reader.nextIntCol() < 0`
/// (short-circuit order kept).
fn check_header(reader: &mut ColumnFileReader<'_, '_>) -> JResult<()> {
	if !reader.next_col_string(&JStr::from("tiny"))? || reader.next_int_col()? != 2 || reader.next_int_col()? < 0 {
		return Err(io_exception("invalid/unsupported tiny file: no tiny 2 header"));
	}
	Ok(())
}

/// `public static List<String> getNamespaces(Reader reader)`.
pub fn get_namespaces_reader(reader: &mut BufferedReader<'_>) -> JResult<JList<JStr>> {
	get_namespaces_column_file_reader(&mut ColumnFileReader::new(reader, TAB, TAB))
}

/// `private static List<String> getNamespaces(ColumnFileReader reader)`.
fn get_namespaces_column_file_reader(reader: &mut ColumnFileReader<'_, '_>) -> JResult<JList<JStr>> {
	check_header(reader)?;
	let mut ret: JList<JStr> = JList::new();
	while let Some(ns) = reader.next_col()? {
		ret.add(ns);
	}
	Ok(ret)
}

/// `public static void read(Reader reader, MappingVisitor visitor)`.
pub fn read_reader_mapping_visitor(reader: &mut BufferedReader<'_>, visitor: &mut dyn MappingVisitor) -> JResult<()> {
	read_column_file_reader_mapping_visitor(&mut ColumnFileReader::new(reader, TAB, TAB), visitor)
}

/// `private static void read(ColumnFileReader reader, MappingVisitor visitor)`.
fn read_column_file_reader_mapping_visitor(
	reader: &mut ColumnFileReader<'_, '_>,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	check_header(reader)?;

	let src_namespace = match reader.next_col()? {
		Some(ns) if !ns.is_empty() => ns,
		_ => return Err(io_exception("no source namespace in Tiny v2 header")),
	};

	let mut dst_namespaces: JList<JStr> = JList::new();
	while !reader.is_at_eol() {
		match reader.next_col()? {
			Some(ns) if !ns.is_empty() => dst_namespaces.add(ns),
			_ => return Err(io_exception("empty destination namespace in Tiny v2 header")),
		}
	}

	let dst_ns_count = dst_namespaces.len() as i32;
	let mut reader_marked = false;

	if visitor.get_flags().contains(MappingFlag::NeedsMultiplePasses) {
		reader.mark();
		reader_marked = true;
	}

	let mut first_iteration = true;
	let mut escape_names = false;

	loop {
		let visit_header = visitor.visit_header()?;

		if visit_header {
			visitor.visit_namespaces(&src_namespace, &dst_namespaces)?;
		}

		if visit_header || first_iteration {
			while reader.next_line(1)? {
				if !visit_header {
					if !escape_names && reader.next_col_string(&JStr::from("escaped-names"))? {
						escape_names = true;
					}
				} else {
					let key = match reader.next_col()? {
						Some(k) => k,
						None => return Err(io_exception_in_line("missing property key", reader)),
					};
					let value = reader.next_col_boolean(true)?;

					if key == "escaped-names" {
						escape_names = true;
					}

					visitor.visit_metadata(&key, value.as_ref())?;
				}
			}
		}

		if visitor.visit_content()? {
			while reader.next_line(0)? {
				if reader.next_col_string(&JStr::from("c"))? {
					// class: c <names-for-each-namespace>
					let src_name = match reader.next_col_boolean(escape_names)? {
						Some(n) if !n.is_empty() => n,
						_ => return Err(io_exception_in_line("missing class-name-a", reader)),
					};

					if visitor.visit_class(&src_name)? {
						read_class(reader, dst_ns_count, escape_names, visitor)?;
					}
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

		first_iteration = false;
		let _mark_idx = reader.reset();
		// assert markIdx == 1; (assertions disabled, see module doc)
	}

	Ok(())
}

fn read_class(
	reader: &mut ColumnFileReader<'_, '_>,
	dst_ns_count: i32,
	escape_names: bool,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	read_dst_names(reader, MappedElementKind::Class, dst_ns_count, escape_names, visitor)?;
	if !visitor.visit_element_content(MappedElementKind::Class)? {
		return Ok(());
	}

	while reader.next_line(1)? {
		if reader.next_col_string(&JStr::from("f"))? {
			// field: f <descA> <names-for-each-namespace>
			let src_desc = match reader.next_col_boolean(escape_names)? {
				Some(d) if !d.is_empty() => d,
				_ => return Err(io_exception_in_line("missing field-desc-a", reader)),
			};
			let src_name = match reader.next_col_boolean(escape_names)? {
				Some(n) if !n.is_empty() => n,
				_ => return Err(io_exception_in_line("missing field-name-a", reader)),
			};

			if visitor.visit_field(&src_name, Some(&src_desc))? {
				read_element(reader, MappedElementKind::Field, dst_ns_count, escape_names, visitor)?;
			}
		} else if reader.next_col_string(&JStr::from("m"))? {
			// method: m <descA> <names-for-each-namespace>
			let src_desc = match reader.next_col_boolean(escape_names)? {
				Some(d) if !d.is_empty() => d,
				_ => return Err(io_exception_in_line("missing method-desc-a", reader)),
			};
			let src_name = match reader.next_col_boolean(escape_names)? {
				Some(n) if !n.is_empty() => n,
				_ => return Err(io_exception_in_line("missing method-name-a", reader)),
			};

			if visitor.visit_method(&src_name, Some(&src_desc))? {
				read_method(reader, dst_ns_count, escape_names, visitor)?;
			}
		} else if reader.next_col_string(&JStr::from("c"))? {
			// comment: c <comment>
			read_comment(reader, MappedElementKind::Class, visitor)?;
		}
	}

	Ok(())
}

fn read_method(
	reader: &mut ColumnFileReader<'_, '_>,
	dst_ns_count: i32,
	escape_names: bool,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	read_dst_names(reader, MappedElementKind::Method, dst_ns_count, escape_names, visitor)?;
	if !visitor.visit_element_content(MappedElementKind::Method)? {
		return Ok(());
	}

	while reader.next_line(2)? {
		if reader.next_col_string(&JStr::from("p"))? {
			// method parameter: p <lv-index> <names>
			let lv_index = reader.next_int_col()?;
			if lv_index < 0 {
				return Err(io_exception_in_line("missing/invalid parameter-lv-index", reader));
			}
			let src_name = match reader.next_col_boolean(escape_names)? {
				Some(n) => n,
				None => return Err(io_exception_in_line("missing parameter-name-a column", reader)),
			};
			let src_name = if src_name.is_empty() { None } else { Some(src_name) };

			if visitor.visit_method_arg(-1, lv_index, src_name.as_ref())? {
				read_element(reader, MappedElementKind::MethodArg, dst_ns_count, escape_names, visitor)?;
			}
		} else if reader.next_col_string(&JStr::from("v"))? {
			// method variable: v <lv-index> <lv-start-offset> <optional-lvt-index> <names>
			let lv_index = reader.next_int_col()?;
			if lv_index < 0 {
				return Err(io_exception_in_line("missing/invalid variable-lv-index", reader));
			}
			let start_op_idx = reader.next_int_col()?;
			if start_op_idx < 0 {
				return Err(io_exception_in_line("missing/invalid variable-lv-start-offset", reader));
			}
			let lvt_row_index = reader.next_int_col()?;
			let src_name = match reader.next_col_boolean(escape_names)? {
				Some(n) => n,
				None => return Err(io_exception_in_line("missing variable-name-a column", reader)),
			};
			let src_name = if src_name.is_empty() { None } else { Some(src_name) };

			if visitor.visit_method_var(lvt_row_index, lv_index, start_op_idx, -1, src_name.as_ref())? {
				read_element(reader, MappedElementKind::MethodVar, dst_ns_count, escape_names, visitor)?;
			}
		} else if reader.next_col_string(&JStr::from("c"))? {
			// comment: c <comment>
			read_comment(reader, MappedElementKind::Method, visitor)?;
		}
	}

	Ok(())
}

fn read_element(
	reader: &mut ColumnFileReader<'_, '_>,
	kind: MappedElementKind,
	dst_ns_count: i32,
	escape_names: bool,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	read_dst_names(reader, kind, dst_ns_count, escape_names, visitor)?;
	if !visitor.visit_element_content(kind)? {
		return Ok(());
	}

	while reader.next_line(kind.level() + 1)? {
		if reader.next_col_string(&JStr::from("c"))? {
			// comment: c <comment>
			read_comment(reader, kind, visitor)?;
		}
	}

	Ok(())
}

fn read_comment(
	reader: &mut ColumnFileReader<'_, '_>,
	subject_kind: MappedElementKind,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	let comment = match reader.next_col_boolean(true)? {
		Some(c) => c,
		None => return Err(io_exception_in_line("missing comment", reader)),
	};

	visitor.visit_comment(subject_kind, &comment)
}

fn read_dst_names(
	reader: &mut ColumnFileReader<'_, '_>,
	subject_kind: MappedElementKind,
	dst_ns_count: i32,
	escape_names: bool,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	for dst_ns in 0..dst_ns_count {
		let name = match reader.next_col_boolean(escape_names)? {
			Some(n) => n,
			None => return Err(io_exception_in_line("missing name columns", reader)),
		};

		if !name.is_empty() {
			visitor.visit_dst_name(subject_kind, dst_ns, &name)?;
		}
	}

	Ok(())
}

#[cfg(test)]
mod tests {
	//! Expected outputs come from the real mapping-io 0.8.0 jar: `testdata/tiny2_file_reader/Dump.java`
	//! (`javac -cp mapping-io-0.8.0.jar Dump.java; java -cp mapping-io-0.8.0.jar:. Dump <mode> <file>`)
	//! prints every visitor call, then `EXC <Throwable.toString()>` if `read`/`getNamespaces` threw.
	use super::*;
	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::util::EnumSet;

	/// Java `Dump.Rec`: records each visit as one line.
	struct Rec {
		sb: String,
		passes: i32,
		multi: bool,
		skip_header2: bool,
		no_hdr: bool,
		pass: i32,
	}

	impl Rec {
		fn new(passes: i32, multi: bool, skip_header2: bool) -> Rec {
			Rec { sb: String::new(), passes, multi, skip_header2, no_hdr: false, pass: 0 }
		}

		fn p(&mut self, s: String) {
			self.sb.push_str(&s);
			self.sb.push('\n');
		}
	}

	fn opt(s: Option<&JStr>) -> String {
		s.map_or_else(|| "null".to_string(), |s| s.to_string())
	}

	impl MappingVisitor for Rec {
		fn get_flags(&self) -> EnumSet<MappingFlag> {
			let mut s = EnumSet::none_of();
			if self.multi {
				s.add(MappingFlag::NeedsMultiplePasses);
			}
			s
		}
		fn visit_header(&mut self) -> JResult<bool> {
			self.p("header".into());
			Ok(!(self.skip_header2 && self.pass > 0) && !self.no_hdr)
		}
		fn visit_namespaces(&mut self, src: &JStr, dst: &[JStr]) -> JResult<()> {
			let d: Vec<String> = dst.iter().map(|s| s.to_string()).collect();
			self.p(format!("namespaces {} [{}]", src, d.join(", ")));
			Ok(())
		}
		fn visit_metadata(&mut self, key: &JStr, value: Option<&JStr>) -> JResult<()> {
			self.p(format!("metadata {} {}", key, opt(value)));
			Ok(())
		}
		fn visit_content(&mut self) -> JResult<bool> {
			self.p("content".into());
			Ok(true)
		}
		fn visit_class(&mut self, n: &JStr) -> JResult<bool> {
			self.p(format!("class {}", n));
			Ok(*n != "skip")
		}
		fn visit_field(&mut self, n: &JStr, d: Option<&JStr>) -> JResult<bool> {
			self.p(format!("field {} {}", n, opt(d)));
			Ok(true)
		}
		fn visit_method(&mut self, n: &JStr, d: Option<&JStr>) -> JResult<bool> {
			self.p(format!("method {} {}", n, opt(d)));
			Ok(true)
		}
		fn visit_method_arg(&mut self, a: i32, l: i32, n: Option<&JStr>) -> JResult<bool> {
			self.p(format!("arg {} {} {}", a, l, opt(n)));
			Ok(true)
		}
		fn visit_method_var(&mut self, r: i32, l: i32, s: i32, e: i32, n: Option<&JStr>) -> JResult<bool> {
			self.p(format!("var {} {} {} {} {}", r, l, s, e, opt(n)));
			Ok(true)
		}
		fn visit_end(&mut self) -> JResult<bool> {
			self.p("end".into());
			self.pass += 1;
			Ok(self.pass >= self.passes)
		}
		fn visit_dst_name(&mut self, k: MappedElementKind, ns: i32, n: &JStr) -> JResult<()> {
			self.p(format!("dstName {} {} {}", k.name(), ns, n));
			Ok(())
		}
		fn visit_element_content(&mut self, k: MappedElementKind) -> JResult<bool> {
			self.p(format!("elementContent {}", k.name()));
			Ok(true)
		}
		fn visit_comment(&mut self, k: MappedElementKind, c: &JStr) -> JResult<()> {
			self.p(format!("comment {} {}", k.name(), c));
			Ok(())
		}
	}

	/// `Dump <mode> <file>` with mode `read` / `multi` / `nohdr` / `bad` / `ns`.
	fn dump(mode: &str, input: &str) -> String {
		let mut br = BufferedReader::from_jstr(&JStr::from(input));
		if mode == "ns" {
			return match java_try(|| get_namespaces_reader(&mut br)) {
				Ok(l) => {
					let v: Vec<String> = l.iter().map(|s| s.to_string()).collect();
					format!("[{}]\n", v.join(", "))
				}
				Err(t) => format!("EXC {}\n", t),
			};
		}
		let mut r = match mode {
			"read" => Rec::new(1, false, false),
			"multi" => Rec::new(2, true, true),
			"nohdr" => {
				let mut r = Rec::new(2, true, false);
				r.no_hdr = true;
				r
			}
			_ => Rec::new(2, false, false),
		};
		let res = java_try(|| read_reader_mapping_visitor(&mut br, &mut r));
		let mut out = r.sb;
		if let Err(t) = res {
			out.push_str(&format!("EXC {}\n", t));
		}
		out
	}

	const BASIC: &str = include_str!("../testdata/tiny2_file_reader/basic.tiny");

	#[test]
	fn basic_read() {
		assert_eq!(dump("read", BASIC), include_str!("../testdata/tiny2_file_reader/basic.read.txt"));
	}

	#[test]
	fn basic_multi_pass_header_skipped_on_second_pass() {
		assert_eq!(dump("multi", BASIC), include_str!("../testdata/tiny2_file_reader/basic.multi.txt"));
	}

	#[test]
	fn basic_namespaces() {
		assert_eq!(dump("ns", BASIC), "[official, intermediary, named]\n");
	}

	const HDR_A_B: &str = "header\nnamespaces a [b]\ncontent\n";
	const CLASS_X_Y: &str = "class x\ndstName CLASS 0 y\nelementContent CLASS\n";
	const METHOD_M: &str = "method m ()V\ndstName METHOD 0 n\nelementContent METHOD\n";

	#[test]
	fn header_errors() {
		let bad = "EXC java.io.IOException: invalid/unsupported tiny file: no tiny 2 header\n";
		for input in ["tiny\t1\t0\ta\tb\n", "tiny\t2\t-1\ta\n", "tinyx\t2\t0\ta\n"] {
			assert_eq!(dump("read", input), bad, "{:?}", input);
			assert_eq!(dump("ns", input), bad, "{:?}", input);
		}
		assert_eq!(dump("read", "tiny\t2\t0\n"), "EXC java.io.IOException: no source namespace in Tiny v2 header\n");
		assert_eq!(dump("ns", "tiny\t2\t0\n"), "[]\n");
		assert_eq!(
			dump("read", "tiny\t2\t0\ta\t\tb\n"),
			"EXC java.io.IOException: empty destination namespace in Tiny v2 header\n"
		);
		assert_eq!(dump("ns", "tiny\t2\t0\ta\t\tb\n"), "[a, , b]\n");
		assert_eq!(dump("read", "tiny\t2\t1\ta\n"), "header\nnamespaces a []\ncontent\nend\n");
		assert_eq!(dump("ns", "tiny\t2\t1\ta\n"), "[a]\n");
	}

	#[test]
	fn empty_property_key_line() {
		assert_eq!(
			dump("read", "tiny\t2\t0\ta\tb\n\t\nc\tx\ty\n"),
			format!("header\nnamespaces a [b]\nmetadata  null\ncontent\n{}end\n", CLASS_X_Y)
		);
	}

	#[test]
	fn content_errors() {
		let pre_class = format!("{}{}", HDR_A_B, CLASS_X_Y);
		let pre_method = format!("{}{}", pre_class, METHOD_M);
		let m = "tiny\t2\t0\ta\tb\nc\tx\ty\n\tm\t()V\tm\tn\n";
		let cases: Vec<(String, String, &str)> = vec![
			("tiny\t2\t0\ta\tb\nc\t\tx\n".into(), HDR_A_B.into(), "missing class-name-a in line 2"),
			("tiny\t2\t0\ta\tb\nc\tx\n".into(), format!("{}class x\n", HDR_A_B), "missing name columns in line 2"),
			("tiny\t2\t0\ta\tb\nc\tx\ty\n\tf\tI\n".into(), pre_class.clone(), "missing field-name-a in line 3"),
			("tiny\t2\t0\ta\tb\nc\tx\ty\n\tf\t\tn\tm\n".into(), pre_class.clone(), "missing field-desc-a in line 3"),
			("tiny\t2\t0\ta\tb\nc\tx\ty\n\tm\t()V\n".into(), pre_class.clone(), "missing method-name-a in line 3"),
			(format!("{}\t\tp\t-1\ta\tb\n", m), pre_method.clone(), "missing/invalid parameter-lv-index in line 4"),
			(format!("{}\t\tp\t1\n", m), pre_method.clone(), "missing parameter-name-a column in line 4"),
			(format!("{}\t\tv\tq\n", m), pre_method.clone(), "invalid number in line 4: q"),
			(format!("{}\t\tv\t1\t-3\n", m), pre_method.clone(), "missing/invalid variable-lv-start-offset in line 4"),
			(format!("{}\t\tv\t1\t2\t3\n", m), pre_method.clone(), "missing variable-name-a column in line 4"),
			("tiny\t2\t0\ta\tb\nc\tx\ty\n\tc\n".into(), pre_class.clone(), "missing comment in line 3"),
		];
		for (input, events, msg) in cases {
			assert_eq!(dump("read", &input), format!("{}EXC java.io.IOException: {}\n", events, msg), "{:?}", input);
			assert_eq!(dump("ns", &input), "[a, b]\n", "{:?}", input);
		}
	}

	#[test]
	fn crlf_line_endings() {
		assert_eq!(
			dump("read", "tiny\t2\t0\ta\tb\r\nc\tx\ty\r\n\tm\t()V\tm\tn\r\n"),
			format!("{}{}{}end\n", HDR_A_B, CLASS_X_Y, METHOD_M)
		);
	}

	#[test]
	fn escaped_names() {
		let input = "tiny\t2\t0\ta\tb\n\tescaped-names\nc\tx\\ty\tz\\0w\n";
		let body = "content\nclass x\ty\ndstName CLASS 0 z\u{0}w\nelementContent CLASS\nend\n";
		assert_eq!(dump("read", input), format!("header\nnamespaces a [b]\nmetadata escaped-names null\n{}", body));
		// visitHeader false on every pass: escaped-names still detected on the first pass
		assert_eq!(dump("nohdr", input), format!("header\n{}header\n{}", body, body));
		// only a key column "escaped-names" counts, not a value
		let input = "tiny\t2\t0\ta\tb\n\tfoo\tescaped-names\n\tescaped-names\nc\tx\\ty\tz\n";
		let body = "content\nclass x\ty\ndstName CLASS 0 z\nelementContent CLASS\nend\n";
		assert_eq!(dump("nohdr", input), format!("header\n{}header\n{}", body, body));
		// without the property names are not unescaped
		assert_eq!(
			dump("read", "tiny\t2\t0\tsrc\tdst\nc\ta\\tb\tB\n"),
			"header\nnamespaces src [dst]\ncontent\nclass a\\tb\ndstName CLASS 0 B\nelementContent CLASS\nend\n"
		);
	}

	#[test]
	fn repeated_visitation_without_multiple_passes_flag() {
		let pass = "header\nnamespaces src [dst]\ncontent\nclass a\\tb\ndstName CLASS 0 B\nelementContent CLASS\nend\n";
		assert_eq!(
			dump("bad", "tiny\t2\t0\tsrc\tdst\nc\ta\\tb\tB\n"),
			format!(
				"{}EXC java.lang.IllegalStateException: repeated visitation requested without NEEDS_MULTIPLE_PASSES\n",
				pass
			)
		);
	}
}
