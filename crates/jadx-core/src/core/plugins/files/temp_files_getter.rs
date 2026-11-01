// Ported from jadx-core/src/main/java/jadx/core/plugins/files/TempFilesGetter.java

use std::path::PathBuf;

use crate::core::plugins::files::i_jadx_files_getter::IJadxFilesGetter;
use crate::core::utils::files::file_utils::make_dirs_path;

/// Java `public class TempFilesGetter implements IJadxFilesGetter` (singleton).
///
/// TYPES.tsv: scope `value`, equality `identity`. The class has no instance fields, so the value is
/// a unit struct. `INSTANCE` is `instance()` (PORTING.md rule 5: static singleton on a value type).
#[derive(Clone, Copy, Debug)]
pub struct TempFilesGetter;

impl TempFilesGetter {
	/// Java `public static final TempFilesGetter INSTANCE = new TempFilesGetter();`
	pub fn instance() -> TempFilesGetter {
		TempFilesGetter::new()
	}
}

/// Java `private static final class TempRootHolder` (nested in `TempFilesGetter`, same file).
///
/// Java runs its `static {}` block on first access to `TEMP_ROOT_DIR`; a `LazyLock` is the same
/// first-use initialization (PORTING.md: static initializer → `LazyLock`).
mod temp_root_holder {
	use std::path::PathBuf;
	use std::sync::LazyLock;

	use crate::java::exceptions::{java_try, throw, EXCEPTION, RUNTIME_EXCEPTION};
	use crate::java::file::{files, File};
	use crate::java::{JStr, JavaThrowable};

	/// Java `public static final Path TEMP_ROOT_DIR;` (assigned in the `static {}` block).
	pub static TEMP_ROOT_DIR: LazyLock<PathBuf> = LazyLock::new(|| {
		// JAVA: try { TEMP_ROOT_DIR = Files.createTempDirectory("jadx-temp-");
		//             TEMP_ROOT_DIR.toFile().deleteOnExit(); }
		//       catch (Exception e) { throw new RuntimeException("Failed to create temp directory", e); }
		// JAVA: in a static initializer the RuntimeException surfaces as ExceptionInInitializerError;
		// here it unwinds out of the LazyLock initializer (same as file_utils.rs TEMP_ROOT_DIR).
		match java_try(|| {
			let dir: PathBuf = files::create_temp_directory(&JStr::from("jadx-temp-"))?;
			File::from_path(&dir).delete_on_exit();
			Ok(dir)
		}) {
			Ok(dir) => dir,
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				throw(JavaThrowable::new(&RUNTIME_EXCEPTION, "Failed to create temp directory").with_cause(e))
			}
			Err(e) => e.rethrow::<PathBuf>().unwrap_or_else(|e| throw(e)),
		}
	});
}

impl TempFilesGetter {
	/// Java `private TempFilesGetter() { }`
	fn new() -> TempFilesGetter {
		TempFilesGetter
	}
}

impl IJadxFilesGetter for TempFilesGetter {
	/// Java `public Path getConfigDir()`.
	fn get_config_dir(&self) -> PathBuf {
		self.make_sub_dir("config")
	}

	/// Java `public Path getCacheDir()`.
	fn get_cache_dir(&self) -> PathBuf {
		self.make_sub_dir("cache")
	}

	/// Java `public Path getTempDir()`.
	fn get_temp_dir(&self) -> PathBuf {
		self.make_sub_dir("tmp")
	}
}

impl TempFilesGetter {
	/// Java `private Path makeSubDir(String subDir)`.
	fn make_sub_dir(&self, sub_dir: &str) -> PathBuf {
		let dir: PathBuf = temp_root_holder::TEMP_ROOT_DIR.join(sub_dir);
		make_dirs_path(Some(&dir));
		dir
	}
}
