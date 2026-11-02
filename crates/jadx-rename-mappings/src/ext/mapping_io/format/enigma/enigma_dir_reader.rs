// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/enigma/EnigmaDirReader.java
//! `net.fabricmc.mappingio.format.enigma.EnigmaDirReader` (PORTING.md resolved question 19n):
//! reads an Enigma mapping directory by walking it with `Files.walkFileTree` and feeding every
//! file whose name ends in `".mapping"` (`MappingFormat.ENIGMA_FILE.fileExt`) to
//! `EnigmaFileReader`. Path API only (there is no `Reader` overload). Static utility class →
//! free functions; overloads named by OwnershipGen's rule (`read(Path, MappingVisitor)` →
//! `read_path_mapping_visitor`, `read(Path, String, String, MappingVisitor)` →
//! `read_path_string_string_mapping_visitor`).
//!
//! The two anonymous classes of the jar are local structs: `EnigmaDirReader$1` (a
//! `ForwardingMappingVisitor` that hides the per-file header, forwards only the first
//! `visitContent` and makes every per-file `visitEnd` succeed) → [`DelegatingVisitor`];
//! `EnigmaDirReader$2` (a `SimpleFileVisitor<Path>`) → [`MappingFileVisitor`].
//!
//! Files are visited in directory iteration order (`readdir`, unsorted), as the JDK walker.
//! `Files.newBufferedReader(file)` (strict UTF-8) is [`new_buffered_reader`]: the file is opened
//! (and read) eagerly; decoding errors (`MalformedInputException "Input length = N"`) surface at
//! the first read of the reader, which is where the JDK reports them for files up to its 8192-byte
//! decode buffer (later chunks of bigger files would fail at a later read in Java).
//! A `close()` failure while the body already failed would be a suppressed exception in Java;
//! `JavaThrowable` has no suppressed list, so it is dropped (closing an in-memory reader cannot
//! fail anyway).

use std::path::Path;

use jadx_java::java::exceptions::{
	throw, JavaThrowable, ILLEGAL_STATE_EXCEPTION, IO_EXCEPTION, MALFORMED_INPUT_EXCEPTION,
};
use jadx_java::java::file::files;
use jadx_java::java::file::path::{FileVisitResult, FileVisitor, JPath};
use jadx_java::java::io::{BufferedReader, Charset, InputStream};
use jadx_java::java::util::EnumSet;
use jadx_java::java::{JResult, JStr};

use crate::ext::mapping_io::adapter::forwarding_mapping_visitor::ForwardingMappingVisitor;
use crate::ext::mapping_io::format::enigma::enigma_file_reader;
use crate::ext::mapping_io::format::mapping_format::MappingFormat;
use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;
use crate::ext::mapping_io::mapping_flag::MappingFlag;
use crate::ext::mapping_io::mapping_util::{NS_SOURCE_FALLBACK, NS_TARGET_FALLBACK};
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
use crate::ext::mapping_io::tree::memory_mapping_tree::MemoryMappingTree;

/// `public static void read(Path dir, MappingVisitor visitor)`: namespaces `"source"` /
/// `"target"` (`MappingUtil.NS_SOURCE_FALLBACK` / `NS_TARGET_FALLBACK`).
pub fn read_path_mapping_visitor(dir: &Path, visitor: &mut dyn MappingVisitor) -> JResult<()> {
	read_path_string_string_mapping_visitor(dir, &NS_SOURCE_FALLBACK, &NS_TARGET_FALLBACK, visitor)
}

/// `public static void read(Path dir, String sourceNs, String targetNs, MappingVisitor visitor)`.
pub fn read_path_string_string_mapping_visitor(
	dir: &Path,
	source_ns: &JStr,
	target_ns: &JStr,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	if !files::exists(dir) {
		return Err(JavaThrowable::new(&IO_EXCEPTION, format!("Directory does not exist: {}", dir.to_jstring())));
	}
	if !files::is_directory(dir) {
		return Err(JavaThrowable::new(&IO_EXCEPTION, format!("Not a directory: {}", dir.to_jstring())));
	}

	let flags: EnumSet<MappingFlag> = visitor.get_flags();
	// `MappingVisitor parentVisitor = null;` ... `parentVisitor = visitor; visitor = new MemoryMappingTree();`
	let mut tree: Option<MemoryMappingTree> = None;
	let mut parent_visitor: Option<&mut dyn MappingVisitor> = None;
	let visitor: &mut dyn MappingVisitor =
		if flags.contains(MappingFlag::NeedsElementUniqueness) || flags.contains(MappingFlag::NeedsMultiplePasses) {
			parent_visitor = Some(visitor);
			tree.insert(MemoryMappingTree::new())
		} else {
			visitor
		};

	if visitor.visit_header()? {
		visitor.visit_namespaces(source_ns, std::slice::from_ref(target_ns))?;
	}

	{
		let mut delegating_visitor = DelegatingVisitor::new(&mut *visitor);
		let mut file_visitor = MappingFileVisitor { source_ns, target_ns, delegating_visitor: &mut delegating_visitor };
		files::walk_file_tree(dir, &mut file_visitor)?;
	}

	if visitor.visit_end()? && parent_visitor.is_none() {
		return Ok(());
	}

	match parent_visitor {
		None => throw(JavaThrowable::new(
			&ILLEGAL_STATE_EXCEPTION,
			"repeated visitation requested without NEEDS_MULTIPLE_PASSES",
		)),
		// `((MappingTree) visitor).accept(parentVisitor)`: `visitor` is the tree here.
		Some(parent_visitor) => tree
			.as_ref()
			.expect("ClassCastException: visitor is not a MappingTree")
			.accept_mapping_visitor(parent_visitor),
	}
}

/// `EnigmaDirReader$1 extends ForwardingMappingVisitor`: every file is read with its own
/// `EnigmaFileReader.read`, so the header is hidden (`visitHeader` → false), `visitContent` is
/// forwarded only once (later calls repeat the first answer) and `visitEnd` never asks the file
/// reader for another pass.
struct DelegatingVisitor<'a> {
	base: ForwardingMappingVisitor<'a>,
	visited_content: bool,
	visit_content: bool,
}

impl<'a> DelegatingVisitor<'a> {
	fn new(next: &'a mut dyn MappingVisitor) -> Self {
		DelegatingVisitor { base: ForwardingMappingVisitor::new(next), visited_content: false, visit_content: false }
	}
}

impl MappingVisitor for DelegatingVisitor<'_> {
	fn get_flags(&self) -> EnumSet<MappingFlag> {
		self.base.get_flags()
	}

	fn reset(&mut self) {
		self.base.reset();
	}

	fn visit_header(&mut self) -> JResult<bool> {
		Ok(false)
	}

	fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
		self.base.visit_namespaces(src_namespace, dst_namespaces)
	}

	fn visit_metadata(&mut self, key: &JStr, value: Option<&JStr>) -> JResult<()> {
		self.base.visit_metadata(key, value)
	}

	fn visit_content(&mut self) -> JResult<bool> {
		if !self.visited_content {
			self.visited_content = true;
			self.visit_content = self.base.visit_content()?;
		}
		Ok(self.visit_content)
	}

	fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
		self.base.visit_class(src_name)
	}

	fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		self.base.visit_field(src_name, src_desc)
	}

	fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
		self.base.visit_method(src_name, src_desc)
	}

	fn visit_method_arg(&mut self, arg_position: i32, lv_index: i32, src_name: Option<&JStr>) -> JResult<bool> {
		self.base.visit_method_arg(arg_position, lv_index, src_name)
	}

	fn visit_method_var(
		&mut self,
		lvt_row_index: i32,
		lv_index: i32,
		start_op_idx: i32,
		end_op_idx: i32,
		src_name: Option<&JStr>,
	) -> JResult<bool> {
		self.base.visit_method_var(lvt_row_index, lv_index, start_op_idx, end_op_idx, src_name)
	}

	fn visit_end(&mut self) -> JResult<bool> {
		Ok(true)
	}

	fn visit_dst_name(&mut self, target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()> {
		self.base.visit_dst_name(target_kind, namespace, name)
	}

	fn visit_dst_desc(&mut self, target_kind: MappedElementKind, namespace: i32, desc: &JStr) -> JResult<()> {
		self.base.visit_dst_desc(target_kind, namespace, desc)
	}

	fn visit_element_content(&mut self, target_kind: MappedElementKind) -> JResult<bool> {
		self.base.visit_element_content(target_kind)
	}

	fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
		self.base.visit_comment(target_kind, comment)
	}
}

/// `EnigmaDirReader$2 extends SimpleFileVisitor<Path>` (captures `sourceNs`, `targetNs`,
/// `delegatingVisitor`); only `visitFile` is overridden.
struct MappingFileVisitor<'s, 'v> {
	source_ns: &'s JStr,
	target_ns: &'s JStr,
	delegating_visitor: &'v mut dyn MappingVisitor,
}

impl FileVisitor for MappingFileVisitor<'_, '_> {
	fn visit_file(&mut self, file: &Path) -> JResult<FileVisitResult> {
		let file_name = file.get_file_name().expect("NPE: Path.getFileName()").to_jstring();
		// `"." + MappingFormat.ENIGMA_FILE.fileExt`
		let suffix = JStr::from(format!(".{}", MappingFormat::EnigmaFile.file_ext().unwrap_or("null")));

		if file_name.ends_with(&suffix) {
			// try (BufferedReader reader = Files.newBufferedReader(file)) { .. }
			let mut reader = new_buffered_reader(file)?;
			let result = enigma_file_reader::read_reader_string_string_mapping_visitor(
				&mut reader,
				self.source_ns,
				self.target_ns,
				&mut *self.delegating_visitor,
			);
			match result {
				Ok(()) => reader.close()?,
				Err(e) => {
					let _suppressed = reader.close();
					return Err(e);
				}
			}
		}

		Ok(FileVisitResult::CONTINUE)
	}
}

/// `Files.newBufferedReader(path)`: UTF-8 with `CodingErrorAction.REPORT`.
fn new_buffered_reader(path: &Path) -> JResult<BufferedReader<'static>> {
	let bytes = files::read_all_bytes(path)?;
	let stream = StrictUtf8Stream { bytes, pos: 0, checked: false };
	Ok(BufferedReader::new_input_stream_reader(Box::new(stream), Charset::UTF_8))
}

/// Byte source behind [`new_buffered_reader`]: hands the file bytes to the UTF-8 decoder only
/// once they are known to be well-formed, otherwise fails the read with the JDK decoder's
/// `MalformedInputException`.
struct StrictUtf8Stream {
	bytes: Vec<i8>,
	pos: usize,
	checked: bool,
}

impl StrictUtf8Stream {
	fn check(&mut self) -> JResult<()> {
		if !self.checked {
			let raw: Vec<u8> = self.bytes.iter().map(|&b| b as u8).collect();
			if let Err(e) = std::str::from_utf8(&raw) {
				let len = e.error_len().unwrap_or(1);
				return Err(JavaThrowable::new(&MALFORMED_INPUT_EXCEPTION, format!("Input length = {}", len)));
			}
			self.checked = true;
		}
		Ok(())
	}
}

impl InputStream for StrictUtf8Stream {
	fn read(&mut self) -> JResult<i32> {
		self.check()?;
		match self.bytes.get(self.pos) {
			Some(&b) => {
				self.pos += 1;
				Ok(b as u8 as i32)
			}
			None => Ok(-1),
		}
	}

	fn read_all_bytes(&mut self) -> JResult<Vec<i8>> {
		self.check()?;
		let rest = self.bytes[self.pos..].to_vec();
		self.pos = self.bytes.len();
		Ok(rest)
	}
}

#[cfg(test)]
mod tests {
	use std::cell::RefCell;
	use std::path::PathBuf;
	use std::rc::Rc;

	use jadx_java::java::exceptions::java_try;

	use super::*;

	/// Fixture root, relative to the crate root (the cwd of `cargo test`, and of the Java
	/// generator, so the paths in error messages match).
	const DIR: &str = "src/ext/mapping_io/format/enigma/testdata/enigma_dir_reader/";
	const EXPECTED: &str = include_str!("testdata/enigma_dir_reader/expected.txt");

	/// Port of the recording visitor `Rec` of `testdata/enigma_dir_reader/EnigmaDirReaderTest.java`.
	struct Rec {
		out: Rc<RefCell<String>>,
		flags: EnumSet<MappingFlag>,
		end_false: i32,
		header: bool,
		content: bool,
	}

	fn opt(s: Option<&JStr>) -> String {
		s.map_or_else(|| "null".to_string(), |s| s.to_string())
	}

	impl Rec {
		fn log(&self, s: String) {
			let mut o = self.out.borrow_mut();
			o.push_str(&s);
			o.push('\n');
		}
	}

	impl MappingVisitor for Rec {
		fn get_flags(&self) -> EnumSet<MappingFlag> {
			self.flags
		}
		fn visit_header(&mut self) -> JResult<bool> {
			self.log("visitHeader".into());
			Ok(self.header)
		}
		fn visit_namespaces(&mut self, s: &JStr, d: &[JStr]) -> JResult<()> {
			let list: Vec<String> = d.iter().map(|x| x.to_string()).collect();
			self.log(format!("visitNamespaces {} [{}]", s, list.join(", ")));
			Ok(())
		}
		fn visit_metadata(&mut self, k: &JStr, v: Option<&JStr>) -> JResult<()> {
			self.log(format!("visitMetadata {} {}", k, opt(v)));
			Ok(())
		}
		fn visit_content(&mut self) -> JResult<bool> {
			self.log("visitContent".into());
			Ok(self.content)
		}
		fn visit_class(&mut self, n: &JStr) -> JResult<bool> {
			self.log(format!("visitClass {}", n));
			Ok(true)
		}
		fn visit_field(&mut self, n: &JStr, d: Option<&JStr>) -> JResult<bool> {
			self.log(format!("visitField {} {}", n, opt(d)));
			Ok(true)
		}
		fn visit_method(&mut self, n: &JStr, d: Option<&JStr>) -> JResult<bool> {
			self.log(format!("visitMethod {} {}", n, opt(d)));
			Ok(true)
		}
		fn visit_method_arg(&mut self, a: i32, l: i32, n: Option<&JStr>) -> JResult<bool> {
			self.log(format!("visitMethodArg {} {} {}", a, l, opt(n)));
			Ok(true)
		}
		fn visit_method_var(&mut self, a: i32, l: i32, s: i32, e: i32, n: Option<&JStr>) -> JResult<bool> {
			self.log(format!("visitMethodVar {} {} {} {} {}", a, l, s, e, opt(n)));
			Ok(true)
		}
		fn visit_end(&mut self) -> JResult<bool> {
			self.log("visitEnd".into());
			let r = self.end_false <= 0;
			self.end_false -= 1;
			Ok(r)
		}
		fn visit_dst_name(&mut self, k: MappedElementKind, ns: i32, n: &JStr) -> JResult<()> {
			self.log(format!("visitDstName {} {} {}", k.name(), ns, n));
			Ok(())
		}
		fn visit_dst_desc(&mut self, k: MappedElementKind, ns: i32, n: &JStr) -> JResult<()> {
			self.log(format!("visitDstDesc {} {} {}", k.name(), ns, n));
			Ok(())
		}
		fn visit_element_content(&mut self, k: MappedElementKind) -> JResult<bool> {
			self.log(format!("visitElementContent {}", k.name()));
			Ok(true)
		}
		fn visit_comment(&mut self, k: MappedElementKind, c: &JStr) -> JResult<()> {
			self.log(format!("visitComment {} {}", k.name(), c.to_string().replace('\n', "\\n")));
			Ok(())
		}
	}

	fn none() -> EnumSet<MappingFlag> {
		EnumSet::none_of()
	}

	fn flag(f: MappingFlag) -> EnumSet<MappingFlag> {
		let mut s = EnumSet::none_of();
		s.add(f);
		s
	}

	/// `run(name, dir, flags, endFalse, header, content, custom)` of the generator.
	#[allow(clippy::too_many_arguments)]
	fn run(
		name: &str,
		dir: &str,
		flags: EnumSet<MappingFlag>,
		end_false: i32,
		header: bool,
		content: bool,
		custom: bool,
	) -> String {
		let out = Rc::new(RefCell::new(format!("== {}\n", name)));
		let mut rec = Rec { out: out.clone(), flags, end_false, header, content };
		let path = PathBuf::from(format!("{}{}", DIR, dir));
		let res = java_try(|| {
			if custom {
				read_path_string_string_mapping_visitor(&path, &JStr::from("official"), &JStr::from("named"), &mut rec)
			} else {
				read_path_mapping_visitor(&path, &mut rec)
			}
		});
		if let Err(e) = res {
			let msg = e.get_message().map_or_else(|| "null".to_string(), |m| m.to_string());
			out.borrow_mut().push_str(&format!("EXC {}: {}\n", e.class.name, msg));
		}
		let s = out.borrow().clone();
		s
	}

	/// The `== name` section of `expected.txt` (header line included).
	fn section(name: &str) -> String {
		let header = format!("== {}\n", name);
		let start = EXPECTED.find(&header).unwrap_or_else(|| panic!("no fixture section {}", name));
		let rest = &EXPECTED[start + header.len()..];
		let end = rest.find("\n== ").map_or(rest.len(), |i| i + 1);
		format!("{}{}", header, &rest[..end])
	}

	#[allow(clippy::too_many_arguments)]
	fn check(name: &str, dir: &str, flags: EnumSet<MappingFlag>, end_false: i32, header: bool, content: bool, custom: bool) {
		assert_eq!(run(name, dir, flags, end_false, header, content, custom), section(name));
	}

	#[test]
	fn single_directory_skips_non_mapping_files() {
		check("single", "single", none(), 0, true, true, false);
	}

	#[test]
	fn custom_namespaces() {
		check("custom-ns", "single", none(), 0, true, true, true);
	}

	#[test]
	fn nested_directories_are_walked() {
		check("nested", "nested", none(), 0, true, true, false);
	}

	#[test]
	fn header_declined_skips_namespaces() {
		check("no-header", "nested", none(), 0, false, true, false);
	}

	#[test]
	fn content_declined_is_asked_once() {
		check("no-content", "nested", none(), 0, true, false, false);
	}

	#[test]
	fn directory_without_mapping_files() {
		check("no-mapping-files", "nomap", none(), 0, true, true, false);
	}

	#[test]
	fn multiple_passes_go_through_memory_tree() {
		check("multiple-passes", "single", flag(MappingFlag::NeedsMultiplePasses), 1, true, true, false);
	}

	#[test]
	fn element_uniqueness_goes_through_memory_tree() {
		check("uniqueness", "nested", flag(MappingFlag::NeedsElementUniqueness), 0, true, true, true);
	}

	#[test]
	fn repeated_visitation_without_flag_is_illegal_state() {
		check("repeat-without-flag", "nested", none(), 1, true, true, false);
	}

	#[test]
	fn file_reader_errors_propagate() {
		check("bad-file", "bad", none(), 0, true, true, false);
	}

	#[test]
	fn malformed_utf8_surfaces_at_first_read() {
		check("bad-utf8", "bad_utf8", none(), 0, true, true, false);
	}

	#[test]
	fn missing_directory() {
		check("missing", "missing", none(), 0, true, true, false);
	}

	#[test]
	fn regular_file_is_not_a_directory() {
		check("not-a-directory", "notdir_parent/plain.mapping", none(), 0, true, true, false);
	}

	/// Two mapping files in one directory: they are read in directory iteration order (as the
	/// JDK walker), each through its own `EnigmaFileReader` pass, under one header/content/end.
	#[test]
	fn several_files_follow_directory_order() {
		let tmp = files::create_temp_directory(&JStr::from("enigma_dir_reader")).unwrap();
		std::fs::write(tmp.join("a.mapping"), "CLASS a pkg/A\n").unwrap();
		std::fs::write(tmp.join("b.mapping"), "CLASS b pkg/B\n").unwrap();
		std::fs::write(tmp.join("c.txt"), "CLASS c pkg/C\n").unwrap();
		let order: Vec<String> = std::fs::read_dir(&tmp)
			.unwrap()
			.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
			.filter(|n| n.ends_with(".mapping"))
			.collect();

		let out = Rc::new(RefCell::new(String::new()));
		let mut rec = Rec { out: out.clone(), flags: none(), end_false: 0, header: true, content: true };
		let res = read_path_mapping_visitor(&tmp, &mut rec);
		std::fs::remove_dir_all(&tmp).unwrap();
		res.unwrap();

		let mut expected = String::from("visitHeader\nvisitNamespaces source [target]\nvisitContent\n");
		for n in order {
			let c = &n[..1];
			expected.push_str(&format!(
				"visitClass {c}\nvisitDstName CLASS 0 pkg/{}\nvisitElementContent CLASS\n",
				c.to_uppercase()
			));
		}
		expected.push_str("visitEnd\n");
		assert_eq!(*out.borrow(), expected);
	}
}
