// Ported from jadx-core/src/main/java/jadx/core/plugins/files/SingleDirFilesGetter.java

use std::path::PathBuf;

use crate::core::plugins::files::i_jadx_files_getter::IJadxFilesGetter;
use crate::core::utils::files::file_utils;
use crate::java::jstr::JStr;

/// Java `public class SingleDirFilesGetter implements IJadxFilesGetter`.
///
/// Use single directory for all jadx files.
///
/// TYPES.tsv: scope `value`, equality `identity`. Field `baseDir` is `Path` (final), which maps
/// to an owned `PathBuf` (OWNERSHIP.tsv `SingleDirFilesGetter.baseDir` -> `Path`).
pub struct SingleDirFilesGetter {
	base_dir: PathBuf,
}

impl SingleDirFilesGetter {
	/// Java `public SingleDirFilesGetter(Path baseDir)`. Single constructor -> `new`.
	pub fn new(base_dir: PathBuf) -> SingleDirFilesGetter {
		SingleDirFilesGetter { base_dir }
	}
}

impl IJadxFilesGetter for SingleDirFilesGetter {
	/// Java `Path getConfigDir()`.
	fn get_config_dir(&self) -> PathBuf {
		self.make_sub_dir(&JStr::from("config"))
	}

	/// Java `Path getCacheDir()`.
	fn get_cache_dir(&self) -> PathBuf {
		self.make_sub_dir(&JStr::from("cache"))
	}

	/// Java `Path getTempDir()`.
	fn get_temp_dir(&self) -> PathBuf {
		self.make_sub_dir(&JStr::from("temp"))
	}
}

impl SingleDirFilesGetter {
	/// Java `private Path makeSubDir(String subDir)`.
	///
	/// `FileUtils.makeDirs(Path)` is a static method -> free function in `file_utils`. Its
	/// parameter is `@Nullable` in Java, here it is always the non-null `dir`, so it is passed as
	/// `Some(&dir)` (the FileUtils port decides the Rust signature; see report).
	fn make_sub_dir(&self, sub_dir: &JStr) -> PathBuf {
		let dir = self.base_dir.join(sub_dir.to_string_lossy());
		file_utils::make_dirs_path(Some(&dir));
		dir
	}
}
