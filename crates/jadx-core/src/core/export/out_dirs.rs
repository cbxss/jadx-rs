// Ported from jadx-core/src/main/java/jadx/core/export/OutDirs.java

// GUIDE GAP (reported): `java.io.File` has no row in TYPES.tsv and no `crate::java::io` module
// exists in the shared core yet. The field types and signatures keep the Java shape; every body
// that needs a `File` value is a todo! until phase 4 adds `java::io::File` (shared with
// `core/utils/files/file_utils.rs` and `core/export/template_file.rs`).
use crate::java::io::File;

/// Java `class OutDirs`: holds the source and resource output directories (both `final`, never
/// null). Identity equality (TYPES.tsv `value`/`identity`), so no `PartialEq`.
#[derive(Debug)]
pub struct OutDirs {
	src_out_dir: File,
	res_out_dir: File,
}

impl OutDirs {
	/// Java `public OutDirs(File srcOutDir, File resOutDir)`.
	pub fn new(src_out_dir: File, res_out_dir: File) -> OutDirs {
		todo!("OutDirs.java:11: needs crate::java::io::File (java.io.File not in shared core or TYPES.tsv)")
	}

	/// Java `public File getSrcOutDir()`.
	pub fn get_src_out_dir(&self) -> &File {
		todo!("OutDirs.java:16: needs crate::java::io::File (java.io.File not in shared core or TYPES.tsv)")
	}

	/// Java `public File getResOutDir()`.
	pub fn get_res_out_dir(&self) -> &File {
		todo!("OutDirs.java:20: needs crate::java::io::File (java.io.File not in shared core or TYPES.tsv)")
	}

	/// Java `public void makeDirs()`.
	pub fn make_dirs(&self) {
		todo!("OutDirs.java:24: needs crate::java::io::File (java.io.File not in shared core or TYPES.tsv); FileUtils.makeDirs(srcOutDir) then makeDirs(resOutDir)")
	}
}
