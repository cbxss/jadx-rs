// Ported from jadx-core/src/main/java/jadx/core/export/OutDirs.java

use crate::core::utils::files::file_utils;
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
		OutDirs { src_out_dir, res_out_dir }
	}

	/// Java `public File getSrcOutDir()`.
	pub fn get_src_out_dir(&self) -> &File {
		&self.src_out_dir
	}

	/// Java `public File getResOutDir()`.
	pub fn get_res_out_dir(&self) -> &File {
		&self.res_out_dir
	}

	/// Java `public void makeDirs()`.
	pub fn make_dirs(&self) {
		file_utils::make_dirs_file(Some(&self.src_out_dir));
		file_utils::make_dirs_file(Some(&self.res_out_dir));
	}
}
