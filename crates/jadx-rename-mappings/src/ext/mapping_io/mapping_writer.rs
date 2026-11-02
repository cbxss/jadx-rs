// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/MappingWriter.java
//! `public interface MappingWriter extends Closeable, MappingVisitor` and its two static
//! `create` factories (PORTING.md resolved question 19n).
//!
//! Java's `java.io.Writer` sink is a byte `OutputStream` here: each writer encodes its text as
//! UTF-8 itself (the encoding `Files.newBufferedWriter` uses).

use std::path::Path;

use jadx_java::java::exceptions::{throw, ILLEGAL_ARGUMENT_EXCEPTION};
use jadx_java::java::file::files;
use jadx_java::java::io::{BufferedOutputStream, OutputStream};
use jadx_java::java::{JResult, JavaThrowable};

use crate::ext::mapping_io::format::enigma::enigma_dir_writer::EnigmaDirWriter;
use crate::ext::mapping_io::format::enigma::enigma_file_writer::EnigmaFileWriter;
use crate::ext::mapping_io::format::intellij::migration_map_file_writer::MigrationMapFileWriter;
use crate::ext::mapping_io::format::jobf::jobf_file_writer::JobfFileWriter;
use crate::ext::mapping_io::format::mapping_format::MappingFormat;
use crate::ext::mapping_io::format::proguard::pro_guard_file_writer::ProGuardFileWriter;
use crate::ext::mapping_io::format::simple::recaf_simple_file_writer::RecafSimpleFileWriter;
use crate::ext::mapping_io::format::srg::csrg_file_writer::CsrgFileWriter;
use crate::ext::mapping_io::format::srg::jam_file_writer::JamFileWriter;
use crate::ext::mapping_io::format::srg::srg_file_writer::SrgFileWriter;
use crate::ext::mapping_io::format::srg::tsrg_file_writer::TsrgFileWriter;
use crate::ext::mapping_io::format::tiny::tiny1_file_writer::Tiny1FileWriter;
use crate::ext::mapping_io::format::tiny::tiny2_file_writer::Tiny2FileWriter;
use crate::ext::mapping_io::mapping_visitor::MappingVisitor;

/// `MappingWriter extends Closeable, MappingVisitor`. Java's interface default
/// `visitEnd() { close(); return true; }` can't be a default of the supertrait method, so every
/// writer's `visit_end` closes it and returns `true` itself.
pub trait MappingWriter: MappingVisitor {
	/// `Closeable.close()`.
	fn close(&mut self) -> JResult<()>;
}

/// `static MappingWriter create(Path file, MappingFormat format) throws IOException`.
///
/// Single-file formats open `Files.newBufferedWriter(file)` (UTF-8, CREATE/TRUNCATE_EXISTING/
/// WRITE; open failures are the NIO exceptions, e.g. `NoSuchFileException`) and delegate to the
/// `Writer` overload; `ENIGMA_DIR` → `new EnigmaDirWriter(file, true)`; any other directory
/// format → `null`.
pub fn create_path_mapping_format(file: &Path, format: MappingFormat) -> JResult<Option<Box<dyn MappingWriter>>> {
	if format.has_single_file() {
		// Files.newBufferedWriter(file): an 8192-unit buffer in front of the channel stream.
		let writer: Box<dyn OutputStream> = Box::new(BufferedOutputStream::new(files::new_output_stream(file)?));
		create_writer_mapping_format(writer, format)
	} else {
		match format {
			MappingFormat::EnigmaDir => Ok(Some(Box::new(EnigmaDirWriter::new(file.into(), true)?))),
			_ => Ok(None),
		}
	}
}

/// `static MappingWriter create(Writer writer, MappingFormat format) throws IOException`.
///
/// A directory format unwinds `IllegalArgumentException("format " + format + " is not applicable
/// to a single writer")` (`format` prints `name()`).
pub fn create_writer_mapping_format(
	writer: Box<dyn OutputStream>,
	format: MappingFormat,
) -> JResult<Option<Box<dyn MappingWriter>>> {
	if !format.has_single_file() {
		throw(JavaThrowable::new(
			&ILLEGAL_ARGUMENT_EXCEPTION,
			format!("format {} is not applicable to a single writer", format.name()),
		));
	}

	let w: Box<dyn MappingWriter> = match format {
		MappingFormat::TinyFile => Box::new(Tiny1FileWriter::new(writer)),
		MappingFormat::Tiny2File => Box::new(Tiny2FileWriter::new(writer, false)),
		MappingFormat::EnigmaFile => Box::new(EnigmaFileWriter::new(writer)?),
		MappingFormat::SrgFile => Box::new(SrgFileWriter::new(writer, false)),
		MappingFormat::XsrgFile => Box::new(SrgFileWriter::new(writer, true)),
		MappingFormat::JamFile => Box::new(JamFileWriter::new(writer)),
		MappingFormat::CsrgFile => Box::new(CsrgFileWriter::new(writer)),
		MappingFormat::TsrgFile => Box::new(TsrgFileWriter::new(writer, false)),
		MappingFormat::Tsrg2File => Box::new(TsrgFileWriter::new(writer, true)),
		MappingFormat::ProguardFile => Box::new(ProGuardFileWriter::new_writer(writer)),
		MappingFormat::IntellijMigrationMapFile => Box::new(MigrationMapFileWriter::new(writer)),
		MappingFormat::RecafSimpleFile => Box::new(RecafSimpleFileWriter::new(writer)),
		MappingFormat::JobfFile => Box::new(JobfFileWriter::new(writer)),
		// switch default: `return null` (unreachable: every single-file format has a case)
		_ => return Ok(None),
	};
	Ok(Some(w))
}

#[cfg(test)]
mod tests {
	//! Expected texts were produced by the real mapping-io 0.8.0 jar through jshell:
	//! `MappingReader.read(Paths.get("in.tiny"), TINY_2_FILE, tree)` on [`FIXTURE`], then
	//! `tree.accept(MappingWriter.create(new StringWriter(), f))` for every `f` in
	//! `MappingFormat.values()`, plus the `Path` factory for `ENIGMA_DIR` / single files.

	use std::cell::RefCell;
	use std::path::PathBuf;
	use std::rc::Rc;

	use jadx_java::java::exceptions::java_try;
	use jadx_java::java::io::OutputStream;
	use jadx_java::java::JResult;

	use super::*;
	use crate::ext::mapping_io::mapping_reader;
	use crate::ext::mapping_io::tree::memory_mapping_tree::MemoryMappingTree;

	const FIXTURE: &str = "tiny\t2\t0\tofficial\tnamed\n\
		\tsomeKey\tsome value\n\
		c\ta\tcom/example/Foo\n\
		\tc\tA class comment\n\
		\tf\tI\tb\tcounter\n\
		\t\tc\tfield <comment> & \"q\"\n\
		\tm\t(ILa;)V\tc\tdoThing\n\
		\t\tc\tmethod comment\n\
		\t\tp\t1\t\tamount\n\
		\t\tp\t2\t\tother\n\
		\t\tv\t3\t5\t0\t\tlocalVar\n\
		c\ta$b\tcom/example/Foo$Inner\n\
		\tm\t()La;\td\tgetOuter\n\
		c\tc\tcom/example/Bar\n\
		\tf\tLa;\te\tfoo\n\
		c\td\t\n\
		\tm\t()V\te\trun\n";

	const ENIGMA_FOO: &str = "CLASS a com/example/Foo\n\
		\tCOMMENT A class comment\n\
		\tFIELD b counter I\n\
		\t\tCOMMENT field <comment> & \"q\"\n\
		\tMETHOD c doThing (ILa;)V\n\
		\t\tCOMMENT method comment\n\
		\t\tARG 1 amount\n\
		\t\tARG 2 other\n\
		\tCLASS b Inner\n\
		\t\tMETHOD d getOuter ()La;\n";

	/// (format, exact `StringWriter` output of the real library).
	const EXPECTED: &[(MappingFormat, &str)] = &[
		(
			MappingFormat::TinyFile,
			"v1\tofficial\tnamed\n\
			CLASS\ta\tcom/example/Foo\n\
			FIELD\ta\tI\tb\tcounter\n\
			METHOD\ta\t(ILa;)V\tc\tdoThing\n\
			CLASS\ta$b\tcom/example/Foo$Inner\n\
			METHOD\ta$b\t()La;\td\tgetOuter\n\
			CLASS\tc\tcom/example/Bar\n\
			FIELD\tc\tLa;\te\tfoo\n\
			METHOD\td\t()V\te\trun\n",
		),
		(MappingFormat::Tiny2File, FIXTURE),
		(
			MappingFormat::EnigmaFile,
			"CLASS a com/example/Foo\n\
			\tCOMMENT A class comment\n\
			\tFIELD b counter I\n\
			\t\tCOMMENT field <comment> & \"q\"\n\
			\tMETHOD c doThing (ILa;)V\n\
			\t\tCOMMENT method comment\n\
			\t\tARG 1 amount\n\
			\t\tARG 2 other\n\
			\tCLASS b Inner\n\
			\t\tMETHOD d getOuter ()La;\n\
			CLASS c com/example/Bar\n\
			\tFIELD e foo La;\n\
			CLASS d\n\
			\tMETHOD e run ()V\n",
		),
		(
			MappingFormat::ProguardFile,
			"a -> com.example.Foo:\n    int b -> counter\n    void c(int,a) -> doThing\n\
			a$b -> com.example.Foo$Inner:\n    a d() -> getOuter\n\
			c -> com.example.Bar:\n    a e -> foo\n\
			d -> d:\n    void e() -> run\n",
		),
		(
			MappingFormat::SrgFile,
			"CL: a com/example/Foo\n\
			FD: a/b com/example/Foo/counter\n\
			MD: a/c (ILa;)V com/example/Foo/doThing (ILcom/example/Foo;)V\n\
			CL: a$b com/example/Foo$Inner\n\
			MD: a$b/d ()La; com/example/Foo$Inner/getOuter ()Lcom/example/Foo;\n\
			CL: c com/example/Bar\n\
			FD: c/e com/example/Bar/foo\n\
			MD: d/e ()V d/run ()V\n",
		),
		(
			MappingFormat::XsrgFile,
			"CL: a com/example/Foo\n\
			FD: a/b I com/example/Foo/counter I\n\
			MD: a/c (ILa;)V com/example/Foo/doThing (ILcom/example/Foo;)V\n\
			CL: a$b com/example/Foo$Inner\n\
			MD: a$b/d ()La; com/example/Foo$Inner/getOuter ()Lcom/example/Foo;\n\
			CL: c com/example/Bar\n\
			FD: c/e La; com/example/Bar/foo Lcom/example/Foo;\n\
			MD: d/e ()V d/run ()V\n",
		),
		(
			MappingFormat::JamFile,
			"CL a com/example/Foo\n\
			CL a$b com/example/Foo$Inner\n\
			CL c com/example/Bar\n\
			FD a b I counter\n\
			MD a c (ILa;)V doThing\n\
			MD a$b d ()La; getOuter\n\
			FD c e La; foo\n\
			MD d e ()V run\n",
		),
		(
			MappingFormat::CsrgFile,
			"a com/example/Foo\n\
			a b counter\n\
			a c (ILa;)V doThing\n\
			a$b com/example/Foo$Inner\n\
			a$b d ()La; getOuter\n\
			c com/example/Bar\n\
			c e foo\n\
			d e ()V run\n",
		),
		(
			MappingFormat::TsrgFile,
			"a com/example/Foo\n\
			\tb counter\n\
			\tc (ILa;)V doThing\n\
			a$b com/example/Foo$Inner\n\
			\td ()La; getOuter\n\
			c com/example/Bar\n\
			\te foo\n\
			d d\n\
			\te ()V run\n",
		),
		(
			// `StringWriter.write((String) null)` appends "null"; through the Path factory's
			// BufferedWriter the same write NPEs (see `tsrg2_path_null_arg_name_npe`).
			MappingFormat::Tsrg2File,
			"tsrg2 official named\n\
			a com/example/Foo\n\
			\tb I counter\n\
			\tc (ILa;)V doThing\n\
			\t\t1 null amount\n\
			\t\t2 null other\n\
			a$b com/example/Foo$Inner\n\
			\td ()La; getOuter\n\
			c com/example/Bar\n\
			\te La; foo\n\
			d d\n\
			\te ()V run\n",
		),
		(
			MappingFormat::IntellijMigrationMapFile,
			"<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
			<migrationMap>\n\
			\t<someKey value=\"some value\"/>\n\
			\t<entry oldName=\"a\" newName=\"com.example.Foo\" type=\"class\"/>\n\
			\t<entry oldName=\"a$b\" newName=\"com.example.Foo$Inner\" type=\"class\"/>\n\
			\t<entry oldName=\"c\" newName=\"com.example.Bar\" type=\"class\"/>\n\
			\t<name value=\"Unnamed migration map\"/>\n\
			\t<order value=\"0\"/>\n\
			</migrationMap>\n",
		),
		(
			MappingFormat::RecafSimpleFile,
			"a com/example/Foo\n\
			a.b I counter\n\
			a.c(ILa;)V doThing\n\
			a$b com/example/Foo$Inner\n\
			a$b.d()La; getOuter\n\
			c com/example/Bar\n\
			c.e La; foo\n\
			d.e()V run\n",
		),
		(
			MappingFormat::JobfFile,
			"f a.b:I = counter\n\
			m a.c(ILa;)V = doThing\n\
			m a$b.d()La; = getOuter\n\
			f c.e:La; = foo\n\
			m d.e()V = run\n",
		),
	];

	fn expected(format: MappingFormat) -> &'static str {
		EXPECTED.iter().find(|(f, _)| *f == format).map(|(_, s)| *s).unwrap()
	}

	/// `StringWriter` stand-in: collects the bytes in a buffer the test keeps a handle to.
	#[derive(Clone, Default)]
	struct SharedSink(Rc<RefCell<Vec<u8>>>);

	impl OutputStream for SharedSink {
		fn write(&mut self, b: i32) -> JResult<()> {
			self.0.borrow_mut().push(b as u8);
			Ok(())
		}
	}

	impl SharedSink {
		fn text(&self) -> String {
			String::from_utf8(self.0.borrow().clone()).unwrap()
		}
	}

	fn tmp_dir(name: &str) -> PathBuf {
		let base = std::env::var_os("TMPDIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
		let dir = base.join(format!("jadx-rs-mapping-writer-{}-{}", name, std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		dir
	}

	fn fixture_tree(name: &str) -> MemoryMappingTree {
		let dir = tmp_dir(&format!("fixture-{}", name));
		let path = dir.join("in.tiny");
		std::fs::write(&path, FIXTURE).unwrap();
		let mut tree = MemoryMappingTree::new();
		mapping_reader::read_path_mapping_format_mapping_visitor(&path, Some(MappingFormat::Tiny2File), &mut tree)
			.unwrap();
		tree
	}

	fn write_to_string(tree: &MemoryMappingTree, format: MappingFormat) -> String {
		let sink = SharedSink::default();
		let mut w = create_writer_mapping_format(Box::new(sink.clone()), format).unwrap().unwrap();
		tree.accept_mapping_visitor(&mut *w).unwrap();
		sink.text()
	}

	#[test]
	fn writer_factory_every_single_file_format() {
		let tree = fixture_tree("all");
		let mut covered = 0;
		for &format in MappingFormat::values() {
			if format == MappingFormat::EnigmaDir {
				continue;
			}
			if format == MappingFormat::Tsrg2File {
				// The Rust writers always have the `BufferedWriter` semantics of the Path factory
				// (tsrg_file_writer.rs module doc): the null arg name NPEs instead of the
				// `StringWriter` "null" text of the jshell transcript in EXPECTED.
				let err = java_try(|| Ok(write_to_string(&tree, format))).err().expect("NullPointerException");
				assert_eq!(
					err.to_string(),
					"java.lang.NullPointerException: Cannot invoke \"String.length()\" because \"str\" is null"
				);
				covered += 1;
				continue;
			}
			assert_eq!(write_to_string(&tree, format), expected(format), "format {}", format.name());
			covered += 1;
		}
		assert_eq!(covered, 13);
	}

	#[test]
	fn writer_factory_rejects_dir_format() {
		let err = java_try(|| create_writer_mapping_format(Box::new(SharedSink::default()), MappingFormat::EnigmaDir))
			.err()
			.expect("IllegalArgumentException");
		assert_eq!(
			err.to_string(),
			"java.lang.IllegalArgumentException: format ENIGMA_DIR is not applicable to a single writer"
		);
	}

	#[test]
	fn path_factory_single_file() {
		let tree = fixture_tree("single");
		let dir = tmp_dir("single");
		for format in [MappingFormat::SrgFile, MappingFormat::EnigmaFile, MappingFormat::IntellijMigrationMapFile] {
			let path = dir.join(format!("out.{}", format.file_ext().unwrap()));
			let mut w = create_path_mapping_format(&path, format).unwrap().unwrap();
			tree.accept_mapping_visitor(&mut *w).unwrap();
			drop(w);
			assert_eq!(std::fs::read_to_string(&path).unwrap(), expected(format), "format {}", format.name());
		}
	}

	#[test]
	fn path_factory_truncates_existing_file() {
		let tree = fixture_tree("trunc");
		let dir = tmp_dir("trunc");
		let path = dir.join("out.csrg");
		std::fs::write(&path, "x".repeat(4096)).unwrap();
		let mut w = create_path_mapping_format(&path, MappingFormat::CsrgFile).unwrap().unwrap();
		tree.accept_mapping_visitor(&mut *w).unwrap();
		drop(w);
		assert_eq!(std::fs::read_to_string(&path).unwrap(), expected(MappingFormat::CsrgFile));
	}

	#[test]
	fn path_factory_missing_parent() {
		// Java: java.nio.file.NoSuchFileException: <path as given>
		let dir = tmp_dir("missing");
		let path = dir.join("nodir").join("out.tsrg");
		let err = create_path_mapping_format(&path, MappingFormat::Tsrg2File).err().expect("NoSuchFileException");
		assert_eq!(err.to_string(), format!("java.nio.file.NoSuchFileException: {}", path.display()));
		assert!(!path.exists());
	}

	#[test]
	fn tsrg2_path_null_arg_name_npe() {
		// Java: TsrgFileWriter.write(null) → Writer.write(String) on the BufferedWriter →
		// java.lang.NullPointerException: Cannot invoke "String.length()" because "str" is null;
		// the file is left empty (nothing flushed).
		let tree = fixture_tree("npe");
		let dir = tmp_dir("npe");
		let path = dir.join("out.tsrg");
		let mut w = create_path_mapping_format(&path, MappingFormat::Tsrg2File).unwrap().unwrap();
		let err = java_try(|| tree.accept_mapping_visitor(&mut *w)).err().expect("NullPointerException");
		assert_eq!(
			err.to_string(),
			"java.lang.NullPointerException: Cannot invoke \"String.length()\" because \"str\" is null"
		);
		drop(w);
		assert_eq!(std::fs::read(&path).unwrap().len(), 0);
	}

	fn list_tree(root: &Path) -> Vec<String> {
		fn walk(d: &Path, root: &Path, acc: &mut Vec<String>) {
			for e in std::fs::read_dir(d).unwrap() {
				let p = e.unwrap().path();
				let rel = p.strip_prefix(root).unwrap().display().to_string();
				if p.is_dir() {
					acc.push(format!("{}/", rel));
					walk(&p, root, acc);
				} else {
					acc.push(rel);
				}
			}
		}
		let mut acc = Vec::new();
		walk(root, root, &mut acc);
		acc.sort();
		acc
	}

	#[test]
	fn path_factory_enigma_dir() {
		let tree = fixture_tree("enigma");
		let dir = tmp_dir("enigma");
		let out = dir.join("outdir");
		std::fs::create_dir_all(out.join("sub")).unwrap();
		std::fs::write(out.join("stale.txt"), "x\n").unwrap();
		std::fs::write(out.join("sub").join("s.mapping"), "y\n").unwrap();

		let mut w = create_path_mapping_format(&out, MappingFormat::EnigmaDir).unwrap().unwrap();
		tree.accept_mapping_visitor(&mut *w).unwrap();
		drop(w);

		// Java (deleteDstDir = true): old `.mapping` files and the emptied dir go, others stay.
		assert_eq!(
			list_tree(&out),
			["com/", "com/example/", "com/example/Bar.mapping", "com/example/Foo.mapping", "d.mapping", "stale.txt"]
		);
		assert_eq!(std::fs::read_to_string(out.join("com/example/Foo.mapping")).unwrap(), ENIGMA_FOO);
		assert_eq!(
			std::fs::read_to_string(out.join("com/example/Bar.mapping")).unwrap(),
			"CLASS c com/example/Bar\n\tFIELD e foo La;\n"
		);
		assert_eq!(std::fs::read_to_string(out.join("d.mapping")).unwrap(), "CLASS d\n\tMETHOD e run ()V\n");
	}

	#[test]
	fn path_factory_enigma_dir_not_created_eagerly() {
		// Java: `MappingWriter.create(Paths.get("newdir/a/b"), ENIGMA_DIR)` creates nothing yet.
		let dir = tmp_dir("lazy");
		let out = dir.join("newdir").join("a").join("b");
		let w = create_path_mapping_format(&out, MappingFormat::EnigmaDir).unwrap();
		assert!(w.is_some());
		assert!(!dir.join("newdir").exists());
	}
}
