// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/enigma/EnigmaDirWriter.java
//! `public final class EnigmaDirWriter extends EnigmaWriterBase` (PORTING.md resolved question
//! 19n): one `.mapping` file per top-level class below `dir`. Checked against the 0.8.0 jar
//! (decompiled, `javap -c -p`) and the real library
//! (`testdata/enigma_dir_writer/Dump.java` → `testdata/enigma_dir_writer/expected.txt`).
//!
//! Subclass mechanics (PORTING.md resolved question 5): the writer is an [`EnigmaWriterBase`] of
//! kind [`EnigmaWriterBaseKind::EnigmaDirWriter`] carrying this class's fields. This file holds
//! the constructor and the bodies of the three overrides (`visitHeader`, `close`,
//! `visitClassContent`), which the base dispatches to for this kind; the bridge methods live in
//! the base file.
//!
//! `Files.newBufferedWriter(file, WRITE, APPEND, CREATE)` is a `BufferedOutputStream` over an
//! appending `FileOutputStream` (UTF-8 text is encoded by the base per write).
//! JAVA: an open failure there is a NIO `FileSystemException` subclass
//! (`AccessDeniedException: <file>`, ...); `FileOutputStream` reports it as
//! `FileNotFoundException("<file> (<reason>)")`. Only reachable when the parent directory, just
//! checked/created, is unwritable or the target is a directory.

use std::path::{Path, PathBuf};

use jadx_java::java::exceptions::{throw, RUNTIME_EXCEPTION};
use jadx_java::java::file::files;
use jadx_java::java::file::path::{
	FileVisitResult, FileVisitor, JPath, DIRECTORY_NOT_EMPTY_EXCEPTION, FILE_ALREADY_EXISTS_EXCEPTION,
	FILE_SYSTEM_EXCEPTION,
};
use jadx_java::java::file::File;
use jadx_java::java::io::{BufferedOutputStream, BufferedReader, FileOutputStream};
use jadx_java::java::{JResult, JStr, JavaThrowable};

use crate::ext::mapping_io::format::enigma::enigma_writer_base::{
	get_next_outer_end, EnigmaWriterBase, EnigmaWriterBaseKind,
};
use crate::ext::mapping_io::format::mapping_format::MappingFormat;

/// Java `EnigmaDirWriter`'s own fields: the payload of
/// [`EnigmaWriterBaseKind::EnigmaDirWriter`]; the writer itself is an [`EnigmaWriterBase`] of
/// that kind (PORTING.md resolved question 5, see `enigma_writer_base.rs`).
pub struct EnigmaDirWriter {
	/// `private final Path dir`
	dir: PathBuf,
	/// `private final boolean deleteExistingFiles`
	delete_existing_files: bool,
}

/// `"." + MappingFormat.ENIGMA_FILE.fileExt` (`".mapping"`).
fn dot_enigma_file_ext() -> JStr {
	JStr::from(format!(".{}", MappingFormat::EnigmaFile.file_ext().expect("NPE: ENIGMA_FILE.fileExt")))
}

/// The anonymous `SimpleFileVisitor<Path>` of `visitHeader()` (`EnigmaDirWriter$1`).
struct DeleteExistingVisitor<'a> {
	/// `EnigmaDirWriter.this.dir`
	dir: &'a Path,
}

impl FileVisitor for DeleteExistingVisitor<'_> {
	fn visit_file(&mut self, file: &Path) -> JResult<FileVisitResult> {
		let file_name = file.get_file_name().expect("NPE: getFileName()").to_jstring();
		if file_name.ends_with(&dot_enigma_file_ext()) {
			files::delete(file)?;
		}

		Ok(FileVisitResult::CONTINUE)
	}

	/// The override ignores `exc` (no `super` call).
	fn post_visit_directory(&mut self, file: &Path, _exc: Option<JavaThrowable>) -> JResult<FileVisitResult> {
		if !self.dir.java_equals(file) {
			match files::delete(file) {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&DIRECTORY_NOT_EMPTY_EXCEPTION) => {
					// ignore
				}
				Err(e) => return Err(e),
			}
		}

		Ok(FileVisitResult::CONTINUE)
	}
}

/// `Files.createDirectories(dir)` (JDK algorithm: create directly; otherwise find the nearest
/// existing ancestor of the absolute path and create each name below it).
///
/// JAVA: `provider.checkAccess(parent)` is `Files.exists` here (in Java only
/// `NoSuchFileException` moves the search up; other access errors are thrown there and surface
/// below at the first `createDirectory` instead).
fn create_directories(dir: &Path) -> JResult<PathBuf> {
	// attempt to create the directory
	match create_and_check_is_directory(dir) {
		Ok(()) => return Ok(dir.to_path_buf()),
		Err(x) if x.is_instance_of(&FILE_ALREADY_EXISTS_EXCEPTION) => {
			// file exists and is not a directory
			return Err(x);
		}
		Err(_) => {
			// parent may not exist or other reason
		}
	}

	// find a descendant that exists
	let dir = dir.to_absolute_path();
	let mut parent = dir.get_parent();
	while let Some(p) = &parent {
		if files::exists(p) {
			break;
		}
		parent = p.get_parent();
	}
	let Some(parent) = parent else {
		// unable to find existing parent
		return Err(JavaThrowable::new(
			&FILE_SYSTEM_EXCEPTION,
			format!("{}: Unable to determine if root directory exists", dir.to_jstring()),
		));
	};

	// create directories
	let mut child = parent.clone();
	for name in parent.relativize(&dir).iter() {
		child = child.resolve_path(Path::new(name));
		create_and_check_is_directory(&child)?;
	}
	Ok(dir)
}

/// `Files.createAndCheckIsDirectory(dir)`.
fn create_and_check_is_directory(dir: &Path) -> JResult<()> {
	match files::create_directory(dir) {
		Ok(_) => Ok(()),
		Err(x) if x.is_instance_of(&FILE_ALREADY_EXISTS_EXCEPTION) => {
			// isDirectory(dir, NOFOLLOW_LINKS)
			let is_dir = std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir());
			if !is_dir {
				return Err(x);
			}
			Ok(())
		}
		Err(x) => Err(x),
	}
}

impl EnigmaDirWriter {
	/// `public EnigmaDirWriter(Path dir, boolean deleteExistingFiles) throws IOException`
	pub fn new(dir: PathBuf, delete_existing_files: bool) -> JResult<EnigmaWriterBase> {
		// super(null)
		let dir = dir.to_absolute_path().normalize();
		EnigmaWriterBase::new_kind(
			EnigmaWriterBaseKind::EnigmaDirWriter(EnigmaDirWriter { dir, delete_existing_files }),
			None,
		)
	}

	/// `(EnigmaDirWriter) this`
	fn data(this: &EnigmaWriterBase) -> &EnigmaDirWriter {
		match &this.kind {
			EnigmaWriterBaseKind::EnigmaDirWriter(d) => d,
			EnigmaWriterBaseKind::EnigmaFileWriter => {
				panic!("ClassCastException: EnigmaFileWriter cannot be cast to EnigmaDirWriter")
			}
		}
	}

	/// `public boolean visitHeader() throws IOException`
	pub(crate) fn visit_header(this: &mut EnigmaWriterBase) -> JResult<bool> {
		let data = EnigmaDirWriter::data(this);
		if data.delete_existing_files && files::exists(&data.dir) {
			let mut visitor = DeleteExistingVisitor { dir: &data.dir };
			files::walk_file_tree(&data.dir, &mut visitor)?;
		}

		this.visit_header_base()
	}

	/// `public void close() throws IOException`
	pub(crate) fn close(this: &mut EnigmaWriterBase) -> JResult<()> {
		if let Some(writer) = this.writer.as_mut() {
			writer.close()?;
			this.writer = None;
			this.current_class = None;
		}
		Ok(())
	}

	/// `void visitClassContent() throws IOException`
	pub(crate) fn visit_class_content(this: &mut EnigmaWriterBase) -> JResult<()> {
		let mut name = match &this.dst_name {
			Some(dst_name) => dst_name.clone(),
			None => this.src_class_name.clone().expect("NPE: srcClassName"),
		};

		let switch_file = match &this.current_class {
			None => true,
			Some(current_class) => {
				let cc_len = current_class.len_utf16();
				!name.starts_with(current_class)
					|| (name.len_utf16() > cc_len && name.char_at(cc_len as i32) != b'$' as u16)
			}
		};

		if switch_file {
			let pos = get_next_outer_end(&name, 0);
			if pos >= 0 {
				name = name.substring(0, pos);
			}

			// currentClass = name;

			let dir = EnigmaDirWriter::data(this).dir.clone();
			let file = dir.resolve(&name.concat(&dot_enigma_file_ext())).normalize();

			if !file.java_starts_with(&dir) {
				throw(JavaThrowable::new(&RUNTIME_EXCEPTION, JStr::from("invalid name: ").concat(&name)));
			}

			if let Some(writer) = this.writer.as_mut() {
				writer.close()?;
			}

			this.current_class = Some(name);

			if files::exists(&file) {
				// initialize writtenClass with last CLASS entry

				let mut written_class_parts: Vec<JStr> = Vec::new();

				// Files.newBufferedReader(file): strict UTF-8 (MalformedInputException "Input length = N").
				// JAVA: decoded lazily there, up front here (same exception; nothing is written meanwhile).
				let mut reader = BufferedReader::from_jstr(&files::read_string(&file)?);
				let class_prefix: Vec<u16> = "CLASS ".encode_utf16().collect();
				while let Some(line) = reader.read_line()? {
					let units = &*line.as_utf16();
					let mut offset = 0usize;

					while offset < units.len() && units[offset] == b'\t' as u16 {
						offset += 1;
					}

					// line.startsWith("CLASS ", offset)
					if units[offset..].starts_with(&class_prefix) {
						let start = offset + 6;
						// line.indexOf(' ', start)
						let mut end =
							units[start..].iter().position(|&c| c == b' ' as u16).map_or(-1, |p| (start + p) as i32);
						if end < 0 {
							end = units.len() as i32;
						}

						let part = line.substring(start as i32, end);

						while written_class_parts.len() > offset {
							written_class_parts.remove(written_class_parts.len() - 1);
						}

						written_class_parts.push(part);
					}
				}

				// String.join("$", writtenClassParts)
				let mut joined = JStr::from("");
				for (i, part) in written_class_parts.iter().enumerate() {
					if i > 0 {
						joined = joined.concat(&JStr::from("$"));
					}
					joined = joined.concat(part);
				}
				this.last_written_class = joined;
			} else {
				this.last_written_class = JStr::from("");
				create_directories(&file.get_parent().expect("NPE: file.getParent()"))?;
			}

			// Files.newBufferedWriter(file, WRITE, APPEND, CREATE)
			let out = FileOutputStream::new_file_boolean(&File::from_path(&file), true)?;
			this.writer = Some(Box::new(BufferedOutputStream::new(out)));
		}

		this.write_mismatched_or_missing_classes()
	}
}

#[cfg(test)]
mod tests {
	//! `testdata/enigma_dir_writer/Dump.java` drives the real 0.8.0 `EnigmaDirWriter` through the
	//! same visitor calls as [`run_scenarios`] and dumps the resulting directory trees
	//! (`java -cp mapping-io-0.8.0.jar Dump.java <dir>` → `expected.txt`).

	use jadx_java::java::exceptions::java_try;

	use super::*;
	use crate::ext::mapping_io::mapped_element_kind::MappedElementKind::*;
	use crate::ext::mapping_io::mapping_visitor::MappingVisitor;
	use crate::ext::mapping_io::mapping_writer::MappingWriter;

	const EXPECTED: &str = include_str!("testdata/enigma_dir_writer/expected.txt");

	fn s(v: &str) -> JStr {
		JStr::from(v)
	}

	fn tmp_dir(name: &str) -> PathBuf {
		let base = std::env::var_os("TMPDIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
		let dir = base.join(format!("jadx-rs-enigma-dir-writer-{}-{}", name, std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		dir
	}

	/// `Dump.dump(root)`: `Files.walk(root).sorted()` (Path byte order), dirs and files with
	/// their text (`\` → `\\`, tab → `\t`, newline → `\n` + line break).
	fn dump(root: &Path, out: &mut String) {
		fn walk(d: &Path, acc: &mut Vec<PathBuf>) {
			for e in std::fs::read_dir(d).unwrap() {
				let p = e.unwrap().path();
				acc.push(p.clone());
				if p.is_dir() {
					walk(&p, acc);
				}
			}
		}
		let mut paths = Vec::new();
		walk(root, &mut paths);
		paths.sort_by(|a, b| a.as_os_str().as_encoded_bytes().cmp(b.as_os_str().as_encoded_bytes()));
		for p in paths {
			let rel = p.strip_prefix(root).unwrap().display().to_string();
			if p.is_dir() {
				out.push_str(&format!("DIR {}\n", rel));
			} else {
				let text = std::fs::read_to_string(&p).unwrap();
				let text = text.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n\n");
				out.push_str(&format!("FILE {}\n{}<EOF>\n", rel, text));
			}
		}
	}

	fn cls(w: &mut EnigmaWriterBase, src: &str, dst: Option<&str>) -> JResult<()> {
		if w.visit_class(&s(src))? {
			if let Some(dst) = dst {
				w.visit_dst_name(Class, 0, &s(dst))?;
			}
			w.visit_element_content(Class)?;
		}
		Ok(())
	}

	fn run_scenarios(base: &Path) -> JResult<String> {
		let mut o = String::new();

		// scenario 1: non-contiguous classes of one file, nested inner, dirs cleanup
		let out = base.join("s1");
		std::fs::create_dir_all(out.join("old/deep")).unwrap();
		std::fs::write(out.join("old/deep/x.mapping"), "CLASS x\n").unwrap();
		std::fs::write(out.join("old/keep.txt"), "k\n").unwrap();
		std::fs::create_dir_all(out.join("empty")).unwrap();
		std::fs::write(out.join("top.mapping"), "CLASS top\n").unwrap();
		let mut w = EnigmaDirWriter::new(out.clone(), true)?;
		o.push_str(&format!("header {}\n", w.visit_header()?));
		w.visit_namespaces(&s("official"), &[s("named")])?;
		o.push_str(&format!("content {}\n", w.visit_content()?));
		cls(&mut w, "a", Some("com/example/Foo"))?;
		w.visit_comment(Class, &s("multi\nline\tcomment\\x\n"))?;
		if w.visit_field(&s("f"), Some(&s("I")))? {
			w.visit_dst_name(Field, 0, &s("count"))?;
			w.visit_element_content(Field)?;
		}
		o.push_str(&format!("fieldNoDesc {}\n", w.visit_field(&s("g"), None)?));
		if w.visit_method(&s("m"), Some(&s("()V")))? {
			w.visit_dst_name(Method, 0, &s("run"))?;
			w.visit_dst_name(Method, 1, &s("ignored"))?;
			w.visit_element_content(Method)?;
			if w.visit_method_arg(0, 1, None)? {
				w.visit_dst_name(MethodArg, 0, &s("p"))?;
				w.visit_element_content(MethodArg)?;
				w.visit_comment(MethodArg, &s("arg c"))?;
			}
			o.push_str(&format!("var {}\n", w.visit_method_var(0, 2, 0, 1, None)?));
		}
		cls(&mut w, "b", Some("com/example/Bar"))?;
		cls(&mut w, "a$c", Some("com/example/Foo$Inner"))?;
		cls(&mut w, "a$c$d", Some("com/example/Foo$Inner$Deep"))?;
		cls(&mut w, "a$e$f", None)?;
		cls(&mut w, "b$1", Some("com/example/Bar$1"))?;
		cls(&mut w, "pkg/x$y", Some("pkg/x$Y"))?;
		cls(&mut w, "nodst", None)?;
		cls(&mut w, "q", Some("q2/$Weird$In"))?;
		o.push_str(&format!("end {}\n", w.visit_end()?));
		dump(&out, &mut o);

		// scenario 2: deleteExisting=false, append to existing file
		let out2 = base.join("s2");
		std::fs::create_dir_all(out2.join("com")).unwrap();
		std::fs::write(out2.join("com/A.mapping"), "CLASS com/A\n\tCLASS B\n\t\tCLASS C X\n\tFIELD a b I\n").unwrap();
		std::fs::write(out2.join("stale.mapping"), "CLASS stale\n").unwrap();
		let mut w = EnigmaDirWriter::new(out2.clone(), false)?;
		o.push_str(&format!("header {}\n", w.visit_header()?));
		cls(&mut w, "com/A$B$C", None)?;
		cls(&mut w, "com/A$B$D", Some("com/A$B$E"))?;
		cls(&mut w, "com/A$Z", None)?;
		w.visit_end()?;
		dump(&out2, &mut o);

		// scenario 3: invalid name
		let out3 = base.join("s3");
		let mut w = EnigmaDirWriter::new(out3.clone(), true)?;
		w.visit_header()?;
		if let Err(t) = java_try(|| cls(&mut w, "a", Some("../../evil"))) {
			o.push_str(&format!("ERR {}\n", t));
		}
		o.push_str(&format!("exists {}\n", out3.exists()));

		// scenario 4: header on missing dir, then close without classes
		let out4 = base.join("s4/none");
		let mut w = EnigmaDirWriter::new(out4.clone(), true)?;
		o.push_str(&format!("header {}\n", w.visit_header()?));
		MappingWriter::close(&mut w)?;
		MappingWriter::close(&mut w)?;
		o.push_str(&format!("exists {}\n", out4.exists()));

		Ok(o)
	}

	#[test]
	fn matches_real_library() {
		let base = tmp_dir("scenarios");
		let got = run_scenarios(&base).unwrap();
		assert_eq!(got, EXPECTED);
	}

	#[test]
	fn relative_dir_is_made_absolute() {
		let w = EnigmaDirWriter::new(PathBuf::from("a/./b/../c"), true).unwrap();
		let dir = &EnigmaDirWriter::data(&w).dir;
		assert!(dir.is_absolute());
		assert!(dir.ends_with("a/c"));
	}

	#[test]
	fn create_directories_existing_file_in_the_way() {
		// Java (same calls): java.nio.file.FileAlreadyExistsException: <dir>/com
		let base = tmp_dir("in-the-way");
		let out = base.join("out");
		std::fs::create_dir_all(&out).unwrap();
		std::fs::write(out.join("com"), "not a dir").unwrap();
		let mut w = EnigmaDirWriter::new(out.clone(), false).unwrap();
		w.visit_header().unwrap();
		let err = cls(&mut w, "com/A", None).err().expect("FileAlreadyExistsException");
		assert_eq!(err.to_string(), format!("java.nio.file.FileAlreadyExistsException: {}", out.join("com").display()));
	}
}
