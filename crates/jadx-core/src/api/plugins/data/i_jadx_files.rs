// Ported from jadx-core/src/main/java/jadx/api/plugins/data/IJadxFiles.java

use std::path::PathBuf;

/// Java `public interface IJadxFiles`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity`; implementor `JadxFilesData`
/// (`jadx.core.plugins.files.JadxFilesData`).
///
/// No fields. All three members are getters returning `java.nio.file.Path`, which is an immutable
/// value; it maps to an owned `PathBuf` (no `cx`/`root`, no `&mut`). None of the members is
/// overloaded in OVERLOADS.tsv, so each keeps its plain snake_case name.
pub trait IJadxFiles {
	/// Java `Path getPluginCacheDir()`: plugin cache directory.
	fn get_plugin_cache_dir(&self) -> PathBuf;

	/// Java `Path getPluginConfigDir()`: plugin config directory.
	fn get_plugin_config_dir(&self) -> PathBuf;

	/// Java `Path getPluginTempDir()`: plugin temp directory.
	fn get_plugin_temp_dir(&self) -> PathBuf;
}
