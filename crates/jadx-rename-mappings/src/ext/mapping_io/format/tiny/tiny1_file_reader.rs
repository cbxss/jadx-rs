// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/tiny/Tiny1FileReader.java
//! `public final class Tiny1FileReader` (private constructor) → free functions. Overloads named
//! by OwnershipGen's rule: `getNamespaces(Reader)` → `get_namespaces_reader`,
//! `read(Reader, MappingVisitor)` → `read_reader_mapping_visitor`; the private
//! `ColumnFileReader` overloads → `*_column_file_reader*`.
//!
//! Control flow, exception texts and visit order checked against the 0.8.0 jar (`javap -c -p`
//! and a recording visitor run on the real library; see the tests). The `assert markIdx == 1`
//! after `reader.reset()` is a Java `assert` (disabled at runtime, `$assertionsDisabled`), so it
//! is not checked.

use std::sync::LazyLock;

use jadx_java::java::exceptions::{throw, JavaThrowable, ILLEGAL_STATE_EXCEPTION, IO_EXCEPTION, NULL_POINTER_EXCEPTION};
use jadx_java::java::io::BufferedReader;
use jadx_java::java::{JList, JResult, JStr};

use crate::ext::mapping_io::format::column_file_reader::ColumnFileReader;
use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::tree::memory_mapping_tree::MemoryMappingTree;

/// `static final String nextIntermediaryClassProperty` (package-private; also used by
/// `Tiny1FileWriter`).
pub static NEXT_INTERMEDIARY_CLASS_PROPERTY: LazyLock<JStr> = LazyLock::new(|| JStr::from("next-intermediary-class"));
/// `static final String nextIntermediaryFieldProperty`
pub static NEXT_INTERMEDIARY_FIELD_PROPERTY: LazyLock<JStr> = LazyLock::new(|| JStr::from("next-intermediary-field"));
/// `static final String nextIntermediaryMethodProperty`
pub static NEXT_INTERMEDIARY_METHOD_PROPERTY: LazyLock<JStr> =
	LazyLock::new(|| JStr::from("next-intermediary-method"));

const TAB: u16 = b'\t' as u16;

fn io_exception(msg: impl Into<JStr>) -> JavaThrowable {
	JavaThrowable::new(&IO_EXCEPTION, msg)
}

/// `public static List<String> getNamespaces(Reader reader) throws IOException`
pub fn get_namespaces_reader(reader: &mut BufferedReader<'_>) -> JResult<JList<JStr>> {
	get_namespaces_column_file_reader(&mut ColumnFileReader::new(reader, TAB, TAB))
}

/// `private static List<String> getNamespaces(ColumnFileReader reader) throws IOException`
fn get_namespaces_column_file_reader(reader: &mut ColumnFileReader) -> JResult<JList<JStr>> {
	if !reader.next_col_string(&JStr::from("v1"))? {
		// magic/version
		return Err(io_exception("invalid/unsupported tiny file: no tiny 1 header"));
	}

	let mut ret: JList<JStr> = JList::new();

	while let Some(ns) = reader.next_col()? {
		ret.add(ns);
	}

	Ok(ret)
}

/// `public static void read(Reader reader, MappingVisitor visitor) throws IOException`
pub fn read_reader_mapping_visitor(reader: &mut BufferedReader<'_>, visitor: &mut dyn MappingVisitor) -> JResult<()> {
	read_column_file_reader_mapping_visitor(&mut ColumnFileReader::new(reader, TAB, TAB), visitor)
}

/// `private static void read(ColumnFileReader reader, MappingVisitor visitor) throws IOException`
fn read_column_file_reader_mapping_visitor(reader: &mut ColumnFileReader, visitor: &mut dyn MappingVisitor) -> JResult<()> {
	if !reader.next_col_string(&JStr::from("v1"))? {
		// magic/version
		return Err(io_exception("invalid/unsupported tiny file: no tiny 1 header"));
	}

	let src_namespace = match reader.next_col()? {
		Some(ns) if !ns.is_empty() => ns,
		_ => return Err(io_exception("no source namespace in Tiny v1 header")),
	};

	let mut dst_namespaces: JList<JStr> = JList::new();

	while !reader.is_at_eol() {
		match reader.next_col()? {
			Some(dst_namespace) if !dst_namespace.is_empty() => dst_namespaces.add(dst_namespace),
			_ => return Err(io_exception("empty destination namespace in Tiny v1 header")),
		}
	}

	let dst_ns_count = dst_namespaces.len() as i32;
	let flags = visitor.get_flags();
	// `parentVisitor = visitor; visitor = new MemoryMappingTree();`: the tree stands in for
	// `visitor` during the passes and is replayed to the original (parent) visitor at the end.
	let mut tree: Option<MemoryMappingTree> = None;
	let mut reader_marked = false;

	if flags.contains(MappingFlag::NeedsElementUniqueness) || flags.contains(MappingFlag::NeedsHeaderMetadata) {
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

		loop {
			if visitor.visit_header()? {
				visitor.visit_namespaces(&src_namespace, &dst_namespaces)?;
			}

			if visitor.visit_content()? {
				let mut last_class: Option<JStr> = None;
				let mut visit_last_class = false;

				while reader.next_line(0)? {
					if reader.next_col_string(&JStr::from("CLASS"))? {
						// class: CLASS <names>...
						let src_name = match reader.next_col()? {
							Some(n) if !n.is_empty() => n,
							_ => {
								return Err(io_exception(format!("missing class-name-a in line {}", reader.get_line_number())))
							}
						};

						last_class = Some(src_name.clone());
						visit_last_class = visitor.visit_class(&src_name)?;

						if visit_last_class {
							read_dst_names(reader, MappedElementKind::Class, dst_ns_count, visitor)?;
							visit_last_class = visitor.visit_element_content(MappedElementKind::Class)?;
						}
					} else {
						let is_method = reader.next_col_string(&JStr::from("METHOD"))?;

						if is_method || reader.next_col_string(&JStr::from("FIELD"))? {
							// method/field: METHOD cls-a desc-a mtd-a mtd-b [mtd-c ...]
							let src_owner = match reader.next_col()? {
								Some(o) if !o.is_empty() => o,
								_ => {
									return Err(io_exception(format!(
										"missing class-name-a in line {}",
										reader.get_line_number()
									)))
								}
							};

							// `!srcOwner.equals(lastClass)`
							if last_class.as_ref() != Some(&src_owner) {
								last_class = Some(src_owner.clone());
								visit_last_class = visitor.visit_class(&src_owner)?
									&& visitor.visit_element_content(MappedElementKind::Class)?;
							}

							if visit_last_class {
								let src_desc = match reader.next_col()? {
									Some(d) if !d.is_empty() => d,
									_ => {
										return Err(io_exception(format!(
											"missing member-desc-a in line {}",
											reader.get_line_number()
										)))
									}
								};
								let src_name = match reader.next_col()? {
									Some(n) if !n.is_empty() => n,
									_ => {
										return Err(io_exception(format!(
											"missing member-name-a in line {}",
											reader.get_line_number()
										)))
									}
								};

								if (is_method && visitor.visit_method(&src_name, Some(&src_desc))?)
									|| (!is_method && visitor.visit_field(&src_name, Some(&src_desc))?)
								{
									let kind = if is_method { MappedElementKind::Method } else { MappedElementKind::Field };
									read_dst_names(reader, kind, dst_ns_count, visitor)?;
									visitor.visit_element_content(kind)?;
								}
							}
						} else {
							let line = reader.next_col()?;
							let prefix = JStr::from("# INTERMEDIARY-COUNTER ");
							let line = match line {
								Some(l) => l,
								None => throw(JavaThrowable::new(
									&NULL_POINTER_EXCEPTION,
									"Cannot invoke \"String.startsWith(String)\" because \"line\" is null",
								)),
							};

							if line.starts_with(&prefix) {
								let parts = line.substring_from(prefix.len_utf16() as i32).split(&JStr::from(" "));

								if parts.len() == 2 {
									let property: Option<&JStr> = if parts[0] == "class" {
										Some(&NEXT_INTERMEDIARY_CLASS_PROPERTY)
									} else if parts[0] == "field" {
										Some(&NEXT_INTERMEDIARY_FIELD_PROPERTY)
									} else if parts[0] == "method" {
										Some(&NEXT_INTERMEDIARY_METHOD_PROPERTY)
									} else {
										None
									};

									if let Some(property) = property {
										visitor.visit_metadata(property, Some(&parts[1]))?;
									}
								}
							}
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

/// `private static void readDstNames(ColumnFileReader reader, MappedElementKind subjectKind,
/// int dstNsCount, MappingVisitor visitor) throws IOException`
fn read_dst_names(
	reader: &mut ColumnFileReader,
	subject_kind: MappedElementKind,
	dst_ns_count: i32,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	for dst_ns in 0..dst_ns_count {
		let name = match reader.next_col()? {
			Some(n) => n,
			None => return Err(io_exception(format!("missing name columns in line {}", reader.get_line_number()))),
		};

		if !name.is_empty() {
			visitor.visit_dst_name(subject_kind, dst_ns, &name)?;
		}
	}

	Ok(())
}

#[cfg(test)]
mod tests {
	use super::*;
	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::util::EnumSet;

	/// Recording visitor, a line-for-line copy of the Java `Rec` used to produce the expected
	/// outputs below (javac'd against mapping-io-0.8.0.jar; each case printed by
	/// `Tiny1FileReader.read(new StringReader(in), rec)` / `getNamespaces(new StringReader(in))`,
	/// exceptions printed as `"! " + t`).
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
			self.l(format!("meta {} {}", key, value.map_or("null".to_string(), |v| v.to_string())));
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
			self.l(format!("field {} {}", src_name, src_desc.unwrap()));
			Ok(true)
		}

		fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
			self.l(format!("method {} {}", src_name, src_desc.unwrap()));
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

		fn visit_element_content(&mut self, target_kind: MappedElementKind) -> JResult<bool> {
			self.l(format!("elem {}", target_kind.name()));
			Ok(self.elem_ret)
		}

		fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
			self.l(format!("comment {} {}", target_kind.name(), comment));
			Ok(())
		}
	}

	/// Java `"! " + t` (`Throwable.toString()`).
	fn describe(t: &JavaThrowable) -> String {
		format!("! {}", t)
	}

	/// `mode` as in the Java driver: plain, multi (NEEDS_MULTIPLE_PASSES, 2 passes), nomark
	/// (2 passes without the flag), uniq (NEEDS_ELEMENT_UNIQUENESS), noclass, noelem,
	/// nocontent, noheader.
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
		let mut r = Rec::new(flags, passes);
		match mode {
			"noclass" => r.class_ret = false,
			"noelem" => r.elem_ret = false,
			"nocontent" => r.content_ret = false,
			"noheader" => r.header_ret = false,
			_ => {}
		}
		let text = JStr::from(input);
		let res = java_try(|| {
			let mut reader = BufferedReader::from_jstr(&text);
			read_reader_mapping_visitor(&mut reader, &mut r)
		});
		if let Err(t) = res {
			r.l(describe(&t));
		}
		r.sb
	}

	fn namespaces(input: &str) -> String {
		let text = JStr::from(input);
		let res = java_try(|| {
			let mut reader = BufferedReader::from_jstr(&text);
			get_namespaces_reader(&mut reader)
		});
		match res {
			Ok(list) => {
				let v: Vec<String> = list.iter().map(|s| s.to_string()).collect();
				format!("[{}]", v.join(", "))
			}
			Err(t) => describe(&t),
		}
	}

	const MAIN: &str = "v1\tofficial\tintermediary\tnamed\n\
		# INTERMEDIARY-COUNTER class 12\n\
		# INTERMEDIARY-COUNTER field 7\n\
		# INTERMEDIARY-COUNTER method 3\n\
		# INTERMEDIARY-COUNTER other 3\n\
		# INTERMEDIARY-COUNTER class 1 2\n\
		CLASS\ta\tclass_1\tcom/example/Foo\n\
		FIELD\ta\tI\tb\tfield_1\tcount\n\
		METHOD\ta\t()V\tc\tmethod_1\t\n\
		\n\
		CLASS\tb\tclass_2\t\n\
		METHOD\td\t(La;)V\te\tmethod_2\trun\n\
		FIELD\td\tJ\tf\tfield_3\tid\n\
		CLASS\td\tclass_4\tcom/example/D\r\n\
		CLASSES\tz\n";

	const MAIN_BODY: &str = "meta next-intermediary-class 12
meta next-intermediary-field 7
meta next-intermediary-method 3
class a
dst CLASS 0 class_1
dst CLASS 1 com/example/Foo
elem CLASS
field b I
dst FIELD 0 field_1
dst FIELD 1 count
elem FIELD
method c ()V
dst METHOD 0 method_1
elem METHOD
class b
dst CLASS 0 class_2
elem CLASS
class d
elem CLASS
method e (La;)V
dst METHOD 0 method_2
dst METHOD 1 run
elem METHOD
field f J
dst FIELD 0 field_3
dst FIELD 1 id
elem FIELD
class d
dst CLASS 0 class_4
dst CLASS 1 com/example/D
elem CLASS
end
";

	const NS_LINE: &str = "ns official [intermediary, named]\n";

	#[test]
	fn read_main_fixture() {
		assert_eq!(run("plain", MAIN), format!("header\n{}content\n{}", NS_LINE, MAIN_BODY));
	}

	#[test]
	fn read_main_fixture_without_header() {
		assert_eq!(run("noheader", MAIN), format!("header\ncontent\n{}", MAIN_BODY));
	}

	#[test]
	fn read_main_fixture_multiple_passes() {
		let pass = format!("header\n{}content\n{}", NS_LINE, MAIN_BODY);
		assert_eq!(run("multi", MAIN), format!("{}{}", pass, pass));
	}

	#[test]
	fn read_repeat_without_flag_is_illegal_state() {
		assert_eq!(
			run("nomark", MAIN),
			format!(
				"header\n{}content\n{}! java.lang.IllegalStateException: repeated visitation requested without NEEDS_MULTIPLE_PASSES\n",
				NS_LINE, MAIN_BODY
			)
		);
	}

	#[test]
	fn read_no_content() {
		assert_eq!(run("nocontent", MAIN), format!("header\n{}content\nend\n", NS_LINE));
	}

	#[test]
	fn read_class_visit_false_skips_members() {
		assert_eq!(
			run("noclass", MAIN),
			format!(
				"header\n{}content\nmeta next-intermediary-class 12\nmeta next-intermediary-field 7\n\
				 meta next-intermediary-method 3\nclass a\nclass b\nclass d\nclass d\nend\n",
				NS_LINE
			)
		);
	}

	#[test]
	fn read_class_element_content_false_skips_members() {
		assert_eq!(
			run("noelem", MAIN),
			format!(
				"header\n{}content\nmeta next-intermediary-class 12\nmeta next-intermediary-field 7\n\
				 meta next-intermediary-method 3\nclass a\ndst CLASS 0 class_1\ndst CLASS 1 com/example/Foo\n\
				 elem CLASS\nclass b\ndst CLASS 0 class_2\nelem CLASS\nclass d\nelem CLASS\nclass d\n\
				 dst CLASS 0 class_4\ndst CLASS 1 com/example/D\nelem CLASS\nend\n",
				NS_LINE
			)
		);
	}

	/// NEEDS_ELEMENT_UNIQUENESS: read into a `MemoryMappingTree`, then replayed to the visitor.
	#[test]
	fn read_element_uniqueness_through_tree() {
		let expected = "header
ns official [intermediary, named]
meta next-intermediary-class 12
meta next-intermediary-field 7
meta next-intermediary-method 3
content
class a
dst CLASS 0 class_1
dst CLASS 1 com/example/Foo
elem CLASS
field b I
dst FIELD 0 field_1
dst FIELD 1 count
elem FIELD
method c ()V
dst METHOD 0 method_1
elem METHOD
class b
dst CLASS 0 class_2
elem CLASS
class d
dst CLASS 0 class_4
dst CLASS 1 com/example/D
elem CLASS
field f J
dst FIELD 0 field_3
dst FIELD 1 id
elem FIELD
method e (La;)V
dst METHOD 0 method_2
dst METHOD 1 run
elem METHOD
end
";
		assert_eq!(run("uniq", MAIN), expected);
	}

	#[test]
	fn read_empty_class_name_and_uniqueness_error() {
		let input = format!("{}CLASS\t\tx\tx\n", MAIN);
		let err = "! java.io.IOException: missing class-name-a in line 16\n";
		assert_eq!(run("plain", &input), format!("header\n{}content\n{}{}", NS_LINE, MAIN_BODY.strip_suffix("end\n").unwrap(), err));
		assert_eq!(run("uniq", &input), err);
	}

	#[test]
	fn read_errors_and_edge_cases() {
		let hdr = "header\nns a [b]\ncontent\n";
		let cases: &[(&str, String)] = &[
			("v2\ta", "! java.io.IOException: invalid/unsupported tiny file: no tiny 1 header\n".into()),
			("", "! java.io.IOException: invalid/unsupported tiny file: no tiny 1 header\n".into()),
			("v1", "! java.io.IOException: no source namespace in Tiny v1 header\n".into()),
			("v1\t", "! java.io.IOException: no source namespace in Tiny v1 header\n".into()),
			("v1\ta\t\tb", "! java.io.IOException: empty destination namespace in Tiny v1 header\n".into()),
			("v1\ta\tb\t", "! java.io.IOException: empty destination namespace in Tiny v1 header\n".into()),
			("v1\ta\tb\nFIELD\t", format!("{}! java.io.IOException: missing class-name-a in line 2\n", hdr)),
			("v1\ta\tb\nFIELD\tx", format!("{}class x\nelem CLASS\n! java.io.IOException: missing member-desc-a in line 2\n", hdr)),
			(
				"v1\ta\tb\nMETHOD\tx\t()V",
				format!("{}class x\nelem CLASS\n! java.io.IOException: missing member-name-a in line 2\n", hdr),
			),
			(
				"v1\ta\tb\nMETHOD\tx\t()V\tm",
				format!("{}class x\nelem CLASS\nmethod m ()V\n! java.io.IOException: missing name columns in line 2\n", hdr),
			),
			(
				"v1\ta\tb\nMETHOD\tx\t\tm\tn",
				format!("{}class x\nelem CLASS\n! java.io.IOException: missing member-desc-a in line 2\n", hdr),
			),
			("v1\ta\tb\n\n\n\nCLASS\tq", format!("{}class q\n! java.io.IOException: missing name columns in line 5\n", hdr)),
			(
				"v1\ta\tb\r\nCLASS\tq\tr\r\nCLASS\ts\r\n",
				format!("{}class q\ndst CLASS 0 r\nelem CLASS\nclass s\n! java.io.IOException: missing name columns in line 3\n", hdr),
			),
			("v1\ta\tb\nCLASS\tq\tr\tEXTRA\n", format!("{}class q\ndst CLASS 0 r\nelem CLASS\nend\n", hdr)),
			("v1\ta\tb\nCLASSES\tz\n", format!("{}end\n", hdr)),
			("v1\ta\tb\nfoo\n\nCLASS\tq\tr", format!("{}class q\ndst CLASS 0 r\nelem CLASS\nend\n", hdr)),
			("v1\ta\tb\n\r", format!("{}end\n", hdr)),
			("v1\ta\tb\n\r\n", format!("{}end\n", hdr)),
			("v1\ta\tb\n\n", format!("{}end\n", hdr)),
			("v1\ta\tb\n\tx", format!("{}end\n", hdr)),
			("v1\ta\tb\n#\n\r\r", format!("{}end\n", hdr)),
			("v1\ta\tb\n# INTERMEDIARY-COUNTER class 5\tq", format!("{}meta next-intermediary-class 5\nend\n", hdr)),
			("v1\ta\tb\n# INTERMEDIARY-COUNTER  class 5", format!("{}end\n", hdr)),
			("v1\ta\tb\n# INTERMEDIARY-COUNTER class 5 ", format!("{}meta next-intermediary-class 5\nend\n", hdr)),
		];
		for (input, expected) in cases {
			assert_eq!(&run("plain", input), expected, "input {:?}", input);
		}
	}

	#[test]
	fn get_namespaces_matches_real_library() {
		let err = "! java.io.IOException: invalid/unsupported tiny file: no tiny 1 header";
		let cases: &[(&str, &str)] = &[
			(MAIN, "[official, intermediary, named]"),
			("v2\ta", err),
			("", err),
			("v1", "[]"),
			("v1\t", "[]"),
			("v1\ta\t\tb", "[a, , b]"),
			("v1\ta\tb\t", "[a, b]"),
			("v1\ta\tb\nFIELD\t", "[a, b]"),
			("v1\ta\tb\r\nCLASS\tq\tr\r\nCLASS\ts\r\n", "[a, b]"),
		];
		for (input, expected) in cases {
			assert_eq!(&namespaces(input), expected, "input {:?}", input);
		}
	}

	#[test]
	fn property_constants() {
		assert_eq!(*NEXT_INTERMEDIARY_CLASS_PROPERTY, "next-intermediary-class");
		assert_eq!(*NEXT_INTERMEDIARY_FIELD_PROPERTY, "next-intermediary-field");
		assert_eq!(*NEXT_INTERMEDIARY_METHOD_PROPERTY, "next-intermediary-method");
	}
}
