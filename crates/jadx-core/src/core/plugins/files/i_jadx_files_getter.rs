// Ported from jadx-core/src/main/java/jadx/core/plugins/files/IJadxFilesGetter.java

use std::path::PathBuf;

/// Java `public interface IJadxFilesGetter`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity`; implementors `SingleDirFilesGetter`,
/// `TempFilesGetter`, `JadxFilesGetter` (`jadx.core.plugins.files`), plus the test-only
/// `TestFilesGetter` (`jadx-core/src/test/java/jadx/tests/api/utils/TestFilesGetter.java`).
///
/// Handle: one getter object is aliased by its holders (`JadxArgs.filesGetter`,
/// `AppContext.filesGetter`, `JadxFilesData.filesGetter`), so it is held as
/// `Shared<dyn IJadxFilesGetter>` (PORTING.md rule 9). Java `==` is never used on it.
///
/// No fields. All three members are getters returning `java.nio.file.Path`, which is an immutable
/// value; it maps to an owned `PathBuf` (same mapping as `IJadxFiles`). No cx/root, no `&mut`.
/// None of the members is overloaded in OVERLOADS.tsv, so each keeps its plain snake_case name.
pub trait IJadxFilesGetter {
	/// Java `Path getConfigDir()`.
	///
	/// Implementors create the directory before returning it (Java `FileUtils.makeDirs` side
	/// effect); callers rely on it existing.
	fn get_config_dir(&self) -> PathBuf;

	/// Java `Path getCacheDir()`.
	///
	/// Implementors create the directory before returning it (Java `FileUtils.makeDirs` side
	/// effect); callers rely on it existing.
	fn get_cache_dir(&self) -> PathBuf;

	/// Java `Path getTempDir()`.
	///
	/// Implementors create the directory before returning it (Java `FileUtils.makeDirs` side
	/// effect); callers rely on it existing (`JadxDecompiler` passes it to `updateTempRootDir` and
	/// `deleteDirIfExists`).
	fn get_temp_dir(&self) -> PathBuf;
}
