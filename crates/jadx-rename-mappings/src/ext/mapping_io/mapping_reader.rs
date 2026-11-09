// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/MappingReader.java
//! `net.fabricmc.mappingio.MappingReader` (mapping-io 0.8.0; PORTING.md resolved question 19n):
//! format auto-detection and dispatch to the 14 format readers. Static class → free functions;
//! overloads named by OwnershipGen's rule (parameter simple types appended).
//!
//! Reference: the 0.8.0 jar (no sources jar), decompiled. Expected outputs of the tests below
//! come from the real library: `testdata/MappingReaderDump.jsh` run with jshell against
//! `mapping-io-0.8.0.jar` over `testdata/mapping_reader/` (output in
//! `testdata/mapping_reader_dump.txt`).

use std::path::Path;

use jadx_java::java::exceptions::{throw, ILLEGAL_STATE_EXCEPTION, IO_EXCEPTION};
use jadx_java::java::io::{new_string, BufferedReader, Charset};
use jadx_java::java::nio::file::{FileVisitResult, FileVisitor, JPath};
use jadx_java::java::nio::files;
use jadx_java::java::{JList, JResult, JStr, JavaThrowable};

use super::format::enigma::{enigma_dir_reader, enigma_file_reader};
use super::format::intellij::migration_map_file_reader;
use super::format::jobf::jobf_file_reader;
use super::format::mapping_format::MappingFormat;
use super::format::proguard::pro_guard_file_reader;
use super::format::simple::recaf_simple_file_reader;
use super::format::srg::{jam_file_reader, srg_file_reader, tsrg_file_reader};
use super::format::tiny::{tiny1_file_reader, tiny2_file_reader};
use super::mapping_util::{NS_SOURCE_FALLBACK, NS_TARGET_FALLBACK};
use super::mapping_visitor::MappingVisitor;

/// `private static final int DETECT_HEADER_LEN = 4096`.
const DETECT_HEADER_LEN: i32 = 4096;

fn invalid_format() -> JavaThrowable {
	JavaThrowable::new(&IO_EXCEPTION, "invalid/unsupported mapping format")
}

/// `Files.newBufferedReader(path)` (UTF-8, REPORT on malformed input).
///
/// JAVA: `newBufferedReader` decodes lazily, so a `MalformedInputException` ("Input length = N")
/// surfaces when the format reader reaches the bad bytes (after it may have reported an earlier
/// syntax error or visited earlier elements); here the whole file is decoded up front and the
/// exception is thrown before the format reader runs. Same exception class and message.
fn new_buffered_reader(path: &Path) -> JResult<BufferedReader<'static>> {
	let text = files::read_string(path)?;
	Ok(BufferedReader::from_jstr(&text))
}

/// Java's `SimpleFileVisitor` subclass in `detectFormat(Path)` (`MappingReader$1`).
struct EnigmaDirDetector {
	enigma_ext: JStr,
	ret: Option<MappingFormat>,
}

impl FileVisitor for EnigmaDirDetector {
	fn visit_file(&mut self, file: &Path) -> JResult<FileVisitResult> {
		// file.getFileName().toString().endsWith(enigmaExt)
		let file_name = file.get_file_name().expect("NPE: getFileName()").to_jstring();
		if file_name.ends_with(&self.enigma_ext) {
			self.ret = Some(MappingFormat::EnigmaDir);
			return Ok(FileVisitResult::TERMINATE);
		}
		Ok(FileVisitResult::CONTINUE)
	}
}

/// `public static @Nullable MappingFormat detectFormat(Path path) throws IOException`
pub fn detect_format_path(path: &Path) -> JResult<Option<MappingFormat>> {
	if files::is_directory(path) {
		let enigma_ext = JStr::from(format!(".{}", MappingFormat::EnigmaFile.file_ext().expect("NPE: fileExt")));
		let mut visitor = EnigmaDirDetector { enigma_ext, ret: None };
		files::walk_file_tree(path, &mut visitor)?;
		return Ok(visitor.ret);
	}

	// try (Reader reader = new InputStreamReader(Files.newInputStream(path), StandardCharsets.UTF_8))
	// InputStreamReader: malformed input replaced with U+FFFD.
	let bytes = files::read_all_bytes(path)?;
	let text = new_string(&bytes, Charset::UTF_8);
	let file_name = path.get_file_name().expect("NPE: getFileName()").to_jstring();
	let dot_idx = file_name.last_index_of_char(b'.' as u16);
	let file_ext = if dot_idx >= 0 { Some(file_name.substring_from(dot_idx + 1)) } else { None };

	// detectFormat(reader, fileExt) wraps the fresh InputStreamReader in a new BufferedReader,
	// marks it, reads up to DETECT_HEADER_LEN chars and resets it to the start: the header is the
	// first min(4096, length) chars and detectSrgOrXsrg reads lines from the start.
	let units = &*text.as_utf16();
	let header = &units[..units.len().min(DETECT_HEADER_LEN as usize)];
	let mut br = BufferedReader::from_jstr(&text);
	let ret = detect_format_header(header, &mut br, file_ext.as_ref());
	br.close()?;
	ret
}

/// `public static @Nullable MappingFormat detectFormat(Reader reader) throws IOException`
pub fn detect_format_reader(reader: &mut BufferedReader<'_>) -> JResult<Option<MappingFormat>> {
	detect_format_reader_string(reader, None)
}

/// `private static MappingFormat detectFormat(Reader reader, @Nullable String fileExt)`
fn detect_format_reader_string(reader: &mut BufferedReader<'_>, file_ext: Option<&JStr>) -> JResult<Option<MappingFormat>> {
	let mut buffer = vec![0u16; DETECT_HEADER_LEN as usize];
	let mut pos: i32 = 0;
	let buffer_len = buffer.len() as i32;

	// BufferedReader br = reader instanceof BufferedReader ? (BufferedReader) reader : new BufferedReader(reader);
	let br = reader;
	br.mark(DETECT_HEADER_LEN)?;

	while pos < buffer_len {
		let len = br.read_char_arr_int_int(&mut buffer, pos, buffer_len - pos)?;
		if len < 0 {
			break;
		}
		pos += len;
	}

	br.reset()?;

	detect_format_header(&buffer[..pos as usize], br, file_ext)
}

/// The part of `detectFormat(Reader, String)` after the header was read: `header` is
/// `buffer[0..pos]`, `br` is positioned at the start of the header again.
fn detect_format_header(
	header: &[u16],
	br: &mut BufferedReader<'_>,
	file_ext: Option<&JStr>,
) -> JResult<Option<MappingFormat>> {
	if header.len() < 3 {
		return Ok(None);
	}

	// switch (String.valueOf(buffer, 0, 3))
	let first3 = JStr::from_utf16(&header[..3]);
	if first3 == "v1\t" {
		return Ok(Some(MappingFormat::TinyFile));
	} else if first3 == "tin" {
		return Ok(Some(MappingFormat::Tiny2File));
	} else if first3 == "tsr" {
		return Ok(Some(MappingFormat::Tsrg2File));
	} else if first3 == "CLA" {
		return Ok(Some(MappingFormat::EnigmaFile));
	} else if first3 == "PK:" || first3 == "CL:" || first3 == "FD:" || first3 == "MD:" {
		return detect_srg_or_xsrg(br, file_ext).map(Some);
	} else if first3 == "CL " || first3 == "FD " || first3 == "MD " || first3 == "MP " {
		return Ok(Some(MappingFormat::JamFile));
	}

	// String headerStr = String.valueOf(buffer, 0, pos);
	let header_str = JStr::from_utf16(header);

	if header_str.contains(&JStr::from("<migrationMap>")) {
		return Ok(Some(MappingFormat::IntellijMigrationMapFile));
	}

	if (header_str.starts_with(&JStr::from("p "))
		|| header_str.starts_with(&JStr::from("c "))
		|| header_str.starts_with(&JStr::from("f "))
		|| header_str.starts_with(&JStr::from("m ")))
		&& header_str.contains(&JStr::from(" = "))
	{
		return Ok(Some(MappingFormat::JobfFile));
	}

	if header_str.contains(&JStr::from(" -> ")) {
		return Ok(Some(MappingFormat::ProguardFile));
	}

	if header_str.contains(&JStr::from("\n\t")) {
		return Ok(Some(MappingFormat::TsrgFile));
	}

	if let Some(ext) = file_ext {
		if *ext == MappingFormat::CsrgFile.file_ext().expect("NPE: fileExt") {
			return Ok(Some(MappingFormat::CsrgFile));
		}
	}

	// RECAF_SIMPLE_FILE is never detected
	Ok(None)
}

/// `private static MappingFormat detectSrgOrXsrg(BufferedReader reader, @Nullable String fileExt)`
fn detect_srg_or_xsrg(reader: &mut BufferedReader<'_>, file_ext: Option<&JStr>) -> JResult<MappingFormat> {
	let fd = JStr::from("FD:");
	let line = loop {
		match reader.read_line()? {
			None => {
				// MappingFormat.XSRG_FILE.fileExt.equals(fileExt)
				let xsrg_ext = MappingFormat::XsrgFile.file_ext().expect("NPE: fileExt");
				return Ok(if file_ext.is_some_and(|e| *e == xsrg_ext) {
					MappingFormat::XsrgFile
				} else {
					MappingFormat::SrgFile
				});
			}
			Some(line) if line.starts_with(&fd) => break line,
			Some(_) => {}
		}
	};

	let parts = line.split(&JStr::from(" "));

	if parts.len() < 5 || is_empty_or_starts_with_hash(&parts[3]) || is_empty_or_starts_with_hash(&parts[4]) {
		return Ok(MappingFormat::SrgFile);
	}

	Ok(MappingFormat::XsrgFile)
}

/// `private static boolean isEmptyOrStartsWithHash(String string)`
fn is_empty_or_starts_with_hash(string: &JStr) -> bool {
	string.is_empty() || string.starts_with(&JStr::from("#"))
}

/// `public static List<String> getNamespaces(Path file) throws IOException`
pub fn get_namespaces_path(file: &Path) -> JResult<JList<JStr>> {
	get_namespaces_path_mapping_format(file, None)
}

/// `public static List<String> getNamespaces(Path file, MappingFormat format) throws IOException`
pub fn get_namespaces_path_mapping_format(file: &Path, format: Option<MappingFormat>) -> JResult<JList<JStr>> {
	let format = match format {
		Some(f) => f,
		None => detect_format_path(file)?.ok_or_else(invalid_format)?,
	};

	if !format.features().has_namespaces() {
		// Arrays.asList(MappingUtil.NS_SOURCE_FALLBACK, MappingUtil.NS_TARGET_FALLBACK)
		return Ok(JList::from(vec![NS_SOURCE_FALLBACK.clone(), NS_TARGET_FALLBACK.clone()]));
	}

	// try (Reader reader = Files.newBufferedReader(file))
	let mut reader = new_buffered_reader(file)?;
	let ret = get_namespaces_reader_mapping_format(&mut reader, Some(format));
	reader.close()?;
	ret
}

/// `public static List<String> getNamespaces(Reader reader) throws IOException`
pub fn get_namespaces_reader(reader: &mut BufferedReader<'_>) -> JResult<JList<JStr>> {
	get_namespaces_reader_mapping_format(reader, None)
}

/// `public static List<String> getNamespaces(Reader reader, MappingFormat format) throws IOException`
pub fn get_namespaces_reader_mapping_format(
	reader: &mut BufferedReader<'_>,
	format: Option<MappingFormat>,
) -> JResult<JList<JStr>> {
	let format = match format {
		Some(f) => f,
		None => {
			// if (!reader.markSupported()) reader = new BufferedReader(reader); — always supported
			reader.mark(DETECT_HEADER_LEN)?;
			let detected = detect_format_reader(reader)?;
			reader.reset()?;
			detected.ok_or_else(invalid_format)?
		}
	};

	if !format.features().has_namespaces() {
		return Ok(JList::from(vec![NS_SOURCE_FALLBACK.clone(), NS_TARGET_FALLBACK.clone()]));
	}

	check_reader_compatible(format)?;

	match format {
		MappingFormat::TinyFile => tiny1_file_reader::get_namespaces_reader(reader),
		MappingFormat::Tiny2File => tiny2_file_reader::get_namespaces_reader(reader),
		MappingFormat::Tsrg2File => tsrg_file_reader::get_namespaces_reader(reader),
		_ => throw(JavaThrowable::without_message(&ILLEGAL_STATE_EXCEPTION)),
	}
}

/// `public static void read(Path path, MappingVisitor visitor) throws IOException`
pub fn read_path_mapping_visitor(path: &Path, visitor: &mut dyn MappingVisitor) -> JResult<()> {
	read_path_mapping_format_mapping_visitor(path, None, visitor)
}

/// `public static void read(Path path, MappingFormat format, MappingVisitor visitor) throws IOException`
pub fn read_path_mapping_format_mapping_visitor(
	path: &Path,
	format: Option<MappingFormat>,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	let format = match format {
		Some(f) => f,
		None => detect_format_path(path)?.ok_or_else(invalid_format)?,
	};

	if format.has_single_file() {
		// try (Reader reader = Files.newBufferedReader(path))
		let mut reader = new_buffered_reader(path)?;
		let ret = read_reader_mapping_format_mapping_visitor(&mut reader, Some(format), visitor);
		reader.close()?;
		ret
	} else {
		match format {
			MappingFormat::EnigmaDir => enigma_dir_reader::read_path_mapping_visitor(path, visitor),
			_ => throw(JavaThrowable::without_message(&ILLEGAL_STATE_EXCEPTION)),
		}
	}
}

/// `public static void read(Reader reader, MappingVisitor visitor) throws IOException`
pub fn read_reader_mapping_visitor(reader: &mut BufferedReader<'_>, visitor: &mut dyn MappingVisitor) -> JResult<()> {
	read_reader_mapping_format_mapping_visitor(reader, None, visitor)
}

/// `public static void read(Reader reader, MappingFormat format, MappingVisitor visitor) throws IOException`
pub fn read_reader_mapping_format_mapping_visitor(
	reader: &mut BufferedReader<'_>,
	format: Option<MappingFormat>,
	visitor: &mut dyn MappingVisitor,
) -> JResult<()> {
	let format = match format {
		Some(f) => f,
		None => {
			// if (!reader.markSupported()) reader = new BufferedReader(reader); — always supported
			reader.mark(DETECT_HEADER_LEN)?;
			let detected = detect_format_reader(reader)?;
			reader.reset()?;
			detected.ok_or_else(invalid_format)?
		}
	};

	check_reader_compatible(format)?;

	match format {
		MappingFormat::TinyFile => tiny1_file_reader::read_reader_mapping_visitor(reader, visitor),
		MappingFormat::Tiny2File => tiny2_file_reader::read_reader_mapping_visitor(reader, visitor),
		MappingFormat::EnigmaFile => enigma_file_reader::read_reader_mapping_visitor(reader, visitor),
		MappingFormat::SrgFile | MappingFormat::XsrgFile => srg_file_reader::read_reader_mapping_visitor(reader, visitor),
		MappingFormat::JamFile => jam_file_reader::read_reader_mapping_visitor(reader, visitor),
		MappingFormat::CsrgFile | MappingFormat::TsrgFile | MappingFormat::Tsrg2File => {
			tsrg_file_reader::read_reader_mapping_visitor(reader, visitor)
		}
		MappingFormat::ProguardFile => pro_guard_file_reader::read_reader_mapping_visitor(reader, visitor),
		MappingFormat::IntellijMigrationMapFile => migration_map_file_reader::read_reader_mapping_visitor(reader, visitor),
		MappingFormat::RecafSimpleFile => recaf_simple_file_reader::read_reader_mapping_visitor(reader, visitor),
		MappingFormat::JobfFile => jobf_file_reader::read_reader_mapping_visitor(reader, visitor),
		// case ENIGMA_DIR: unreachable after checkReaderCompatible
		MappingFormat::EnigmaDir => throw(JavaThrowable::without_message(&ILLEGAL_STATE_EXCEPTION)),
	}
}

/// `private static void checkReaderCompatible(MappingFormat format) throws IOException`
fn check_reader_compatible(format: MappingFormat) -> JResult<()> {
	if !format.has_single_file() {
		return Err(JavaThrowable::new(
			&IO_EXCEPTION,
			format!("can't read mapping format {} using a Reader, use the Path based API", format.name_field()),
		));
	}
	Ok(())
}

#[cfg(test)]
mod tests {
	use std::fmt::Write as _;
	use std::path::PathBuf;

	use super::*;
	use crate::ext::mapping_io::mapped_element_kind::MappedElementKind;

	fn fixtures() -> PathBuf {
		PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/ext/mapping_io/testdata/mapping_reader")
	}

	fn list_str(l: &[JStr]) -> String {
		let items: Vec<String> = l.iter().map(|s| s.to_string()).collect();
		format!("[{}]", items.join(", "))
	}

	fn opt(s: Option<&JStr>) -> String {
		s.map_or_else(|| "null".to_string(), |s| s.to_string())
	}

	fn fmt_opt(f: Option<MappingFormat>) -> &'static str {
		f.map_or("null", |f| f.name())
	}

	/// The jshell script's `Rec` visitor: prints every call, accepts everything.
	struct Rec<'a> {
		out: &'a mut String,
	}

	impl MappingVisitor for Rec<'_> {
		fn visit_namespaces(&mut self, src_namespace: &JStr, dst_namespaces: &[JStr]) -> JResult<()> {
			writeln!(self.out, "namespaces {} {}", src_namespace, list_str(dst_namespaces)).unwrap();
			Ok(())
		}
		fn visit_metadata(&mut self, key: &JStr, value: Option<&JStr>) -> JResult<()> {
			writeln!(self.out, "metadata {} {}", key, opt(value)).unwrap();
			Ok(())
		}
		fn visit_class(&mut self, src_name: &JStr) -> JResult<bool> {
			writeln!(self.out, "class {}", src_name).unwrap();
			Ok(true)
		}
		fn visit_field(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
			writeln!(self.out, "field {} {}", src_name, opt(src_desc)).unwrap();
			Ok(true)
		}
		fn visit_method(&mut self, src_name: &JStr, src_desc: Option<&JStr>) -> JResult<bool> {
			writeln!(self.out, "method {} {}", src_name, opt(src_desc)).unwrap();
			Ok(true)
		}
		fn visit_method_arg(&mut self, arg_position: i32, lv_index: i32, src_name: Option<&JStr>) -> JResult<bool> {
			writeln!(self.out, "arg {} {} {}", arg_position, lv_index, opt(src_name)).unwrap();
			Ok(true)
		}
		fn visit_method_var(
			&mut self,
			lvt_row_index: i32,
			lv_index: i32,
			start_op_idx: i32,
			end_op_idx: i32,
			src_name: Option<&JStr>,
		) -> JResult<bool> {
			writeln!(self.out, "var {} {} {} {} {}", lvt_row_index, lv_index, start_op_idx, end_op_idx, opt(src_name))
				.unwrap();
			Ok(true)
		}
		fn visit_end(&mut self) -> JResult<bool> {
			writeln!(self.out, "end").unwrap();
			Ok(true)
		}
		fn visit_dst_name(&mut self, target_kind: MappedElementKind, namespace: i32, name: &JStr) -> JResult<()> {
			writeln!(self.out, "dst_name {} {} {}", target_kind.name(), namespace, name).unwrap();
			Ok(())
		}
		fn visit_dst_desc(&mut self, target_kind: MappedElementKind, namespace: i32, desc: &JStr) -> JResult<()> {
			writeln!(self.out, "dst_desc {} {} {}", target_kind.name(), namespace, desc).unwrap();
			Ok(())
		}
		fn visit_element_content(&mut self, target_kind: MappedElementKind) -> JResult<bool> {
			writeln!(self.out, "content {}", target_kind.name()).unwrap();
			Ok(true)
		}
		fn visit_comment(&mut self, target_kind: MappedElementKind, comment: &JStr) -> JResult<()> {
			writeln!(self.out, "comment {} {}", target_kind.name(), comment).unwrap();
			Ok(())
		}
	}

	/// Reproduces `testdata/MappingReaderDump.jsh` line for line.
	fn dump() -> String {
		let dir = fixtures();
		let mut names: Vec<String> =
			std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
		names.sort();
		let mut out = String::new();
		for n in &names {
			let p = dir.join(n);
			writeln!(out, "== {}", n).unwrap();
			match detect_format_path(&p) {
				Ok(f) => writeln!(out, "detect {}", fmt_opt(f)).unwrap(),
				Err(e) => writeln!(out, "detect ! {}", e).unwrap(),
			}
			match get_namespaces_path_mapping_format(&p, None) {
				Ok(l) => writeln!(out, "namespaces {}", list_str(&l)).unwrap(),
				Err(e) => writeln!(out, "getNamespaces ! {}", e).unwrap(),
			}
			if !n.ends_with("_marker.xml") {
				if let Err(e) = read_path_mapping_format_mapping_visitor(&p, None, &mut Rec { out: &mut out }) {
					writeln!(out, "read ! {}", e).unwrap();
				}
			}
			if !p.is_dir() {
				// new String(Files.readAllBytes(p), "UTF-8"): lenient
				let bytes: Vec<i8> = std::fs::read(&p).unwrap().into_iter().map(|b| b as i8).collect();
				let content = new_string(&bytes, Charset::UTF_8);
				match detect_format_reader(&mut BufferedReader::from_jstr(&content)) {
					Ok(f) => writeln!(out, "reader detect {}", fmt_opt(f)).unwrap(),
					Err(e) => writeln!(out, "reader detect ! {}", e).unwrap(),
				}
				match get_namespaces_reader_mapping_format(&mut BufferedReader::from_jstr(&content), None) {
					Ok(l) => writeln!(out, "reader namespaces {}", list_str(&l)).unwrap(),
					Err(e) => writeln!(out, "reader getNamespaces ! {}", e).unwrap(),
				}
				if !n.ends_with("_marker.xml") {
					writeln!(out, "reader read").unwrap();
					let mut reader = BufferedReader::from_jstr(&content);
					if let Err(e) = read_reader_mapping_format_mapping_visitor(&mut reader, None, &mut Rec { out: &mut out }) {
						writeln!(out, "reader read ! {}", e).unwrap();
					}
				}
			}
		}
		for &f in MappingFormat::values() {
			if f == MappingFormat::IntellijMigrationMapFile {
				continue;
			}
			let mut reader = BufferedReader::from_jstr(&JStr::from(""));
			match read_reader_mapping_format_mapping_visitor(&mut reader, Some(f), &mut Rec { out: &mut out }) {
				Ok(()) => writeln!(out, "empty {}", f.name()).unwrap(),
				Err(e) => writeln!(out, "empty {} ! {}", f.name(), e).unwrap(),
			}
		}
		writeln!(out, "== recaf explicit").unwrap();
		read_path_mapping_format_mapping_visitor(
			&dir.join("recaf.txt"),
			Some(MappingFormat::RecafSimpleFile),
			&mut Rec { out: &mut out },
		)
		.unwrap();
		out
	}

	#[test]
	fn matches_real_mapping_io() {
		let expected = std::fs::read_to_string(fixtures().join("../mapping_reader_dump.txt")).unwrap();
		let actual = dump();
		// SrgFileReader's `visitDstDesc(FIELD, 0, null)` for SRG fields is not made in Rust
		// (srg_file_reader.rs module doc: `visit_dst_desc` takes a non-null descriptor).
		let exp: Vec<&str> = expected.lines().filter(|l| *l != "dst_desc FIELD 0 null").collect();
		let act: Vec<&str> = actual.lines().collect();
		for (i, (e, a)) in exp.iter().zip(act.iter()).enumerate() {
			assert_eq!(e, a, "first difference at line {}", i + 1);
		}
		assert_eq!(exp.len(), act.len(), "line count");
	}

	#[test]
	fn detect_path_heuristics() {
		let d = fixtures();
		let det = |n: &str| detect_format_path(&d.join(n)).unwrap();
		assert_eq!(det("tiny1.tiny"), Some(MappingFormat::TinyFile));
		assert_eq!(det("tiny2.tiny"), Some(MappingFormat::Tiny2File));
		assert_eq!(det("tsrg2.tsrg"), Some(MappingFormat::Tsrg2File));
		assert_eq!(det("enigma.mapping"), Some(MappingFormat::EnigmaFile));
		assert_eq!(det("enigma_dir"), Some(MappingFormat::EnigmaDir));
		assert_eq!(det("empty_dir"), None);
		assert_eq!(det("srg.srg"), Some(MappingFormat::SrgFile));
		assert_eq!(det("xsrg.xsrg"), Some(MappingFormat::XsrgFile));
		assert_eq!(det("srg_hash.xsrg"), Some(MappingFormat::SrgFile));
		assert_eq!(det("xsrg_nofd.xsrg"), Some(MappingFormat::XsrgFile));
		assert_eq!(det("srg_nofd.srg"), Some(MappingFormat::SrgFile));
		assert_eq!(det("jam.jam"), Some(MappingFormat::JamFile));
		assert_eq!(det("csrg.csrg"), Some(MappingFormat::CsrgFile));
		assert_eq!(det("csrg_wrong_ext.txt"), None);
		assert_eq!(det("tsrg.tsrg"), Some(MappingFormat::TsrgFile));
		assert_eq!(det("migration.xml"), Some(MappingFormat::IntellijMigrationMapFile));
		assert_eq!(det("edge_marker.xml"), Some(MappingFormat::IntellijMigrationMapFile));
		assert_eq!(det("late_marker.xml"), None);
		assert_eq!(det("proguard.txt"), Some(MappingFormat::ProguardFile));
		assert_eq!(det("recaf.txt"), None);
		assert_eq!(det("jobf.jobf"), Some(MappingFormat::JobfFile));
		assert_eq!(det("jobf_pkg.jobf"), Some(MappingFormat::JobfFile));
		assert_eq!(det("short.txt"), None);
		assert_eq!(det("empty.txt"), None);
		// lenient decoding during detection, strict when reading
		assert_eq!(det("malformed.tiny"), Some(MappingFormat::TinyFile));
	}

	#[test]
	fn errors() {
		let d = fixtures();
		let e = read_path_mapping_format_mapping_visitor(&d.join("short.txt"), None, &mut Rec { out: &mut String::new() })
			.unwrap_err();
		assert_eq!(e.to_string(), "java.io.IOException: invalid/unsupported mapping format");
		let e = read_path_mapping_format_mapping_visitor(&d.join("malformed.tiny"), None, &mut Rec { out: &mut String::new() })
			.unwrap_err();
		assert_eq!(e.to_string(), "java.nio.charset.MalformedInputException: Input length = 1");
		assert!(e.is_instance_of(&IO_EXCEPTION));
		let mut reader = BufferedReader::from_jstr(&JStr::from("CLASS a b\n"));
		let e = read_reader_mapping_format_mapping_visitor(
			&mut reader,
			Some(MappingFormat::EnigmaDir),
			&mut Rec { out: &mut String::new() },
		)
		.unwrap_err();
		assert_eq!(
			e.to_string(),
			"java.io.IOException: can't read mapping format Enigma directory using a Reader, use the Path based API"
		);
		// missing file: Files.newInputStream → NoSuchFileException(path)
		let missing = d.join("does_not_exist.tiny");
		let e = detect_format_path(&missing).unwrap_err();
		assert!(e.is_instance_of(&IO_EXCEPTION));
	}

	#[test]
	fn namespaces() {
		let d = fixtures();
		let ns = |n: &str, f: Option<MappingFormat>| {
			get_namespaces_path_mapping_format(&d.join(n), f).unwrap().iter().map(|s| s.to_string()).collect::<Vec<_>>()
		};
		assert_eq!(ns("tiny1.tiny", None), ["official", "named"]);
		assert_eq!(ns("tsrg2.tsrg", None), ["left", "right"]);
		assert_eq!(ns("srg.srg", None), ["source", "target"]);
		// no namespaces: fallback without opening the file
		assert_eq!(ns("does_not_exist.srg", Some(MappingFormat::SrgFile)), ["source", "target"]);
		assert_eq!(ns("enigma_dir", None), ["source", "target"]);
	}

	#[test]
	fn reader_detect_leaves_reader_at_start() {
		// detectFormat(Reader) resets to the mark after reading the header
		let mut reader = BufferedReader::from_jstr(&JStr::from("v1\tofficial\tnamed\nCLASS\ta\tb\n"));
		assert_eq!(detect_format_reader(&mut reader).unwrap(), Some(MappingFormat::TinyFile));
		assert_eq!(reader.read_line().unwrap().unwrap(), "v1\tofficial\tnamed");
		// no extension through the Reader API: XSRG only via an FD: line
		let mut reader = BufferedReader::from_jstr(&JStr::from("CL: a b\n"));
		assert_eq!(detect_format_reader(&mut reader).unwrap(), Some(MappingFormat::SrgFile));
		let mut reader = BufferedReader::from_jstr(&JStr::from("FD: a/b I c/d I\n"));
		assert_eq!(detect_format_reader(&mut reader).unwrap(), Some(MappingFormat::XsrgFile));
		// fewer than 3 chars
		let mut reader = BufferedReader::from_jstr(&JStr::from("v1"));
		assert_eq!(detect_format_reader(&mut reader).unwrap(), None);
	}
}
