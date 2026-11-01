// Ported from jadx-core/src/main/java/jadx/core/plugins/files/JadxFilesData.java

use std::path::{Path, PathBuf};

use crate::api::plugins::data::i_jadx_files::IJadxFiles;
use crate::api::plugins::jadx_plugin_info::JadxPluginInfo;
use crate::core::plugins::files::i_jadx_files_getter::IJadxFilesGetter;
use crate::core::utils::files::file_utils::make_dirs_path;
use crate::ir::Shared;

/// Java `private static final String PLUGINS_DATA_DIR = "plugins-data";`
const PLUGINS_DATA_DIR: &str = "plugins-data";

/// Java `public class JadxFilesData implements IJadxFiles`.
///
/// TYPES.tsv: scope `value`, equality `identity`. Both fields are `final` (OWNERSHIP.tsv).
/// `pluginInfo: JadxPluginInfo` is a value. `filesGetter` is an interface object that the caller
/// passes as `appContext.getFilesGetter()`, which is an alias of the `AppContext` getter object
/// (`PluginContext.files()`), so it is held as `Shared<dyn IJadxFilesGetter>`, the same handle
/// `AppContext` uses. OWNERSHIP.tsv lists the field as plain `IJadxFilesGetter` (value); a
/// `Box` cannot hold the alias, so that row needs reconciling (see report).
pub struct JadxFilesData {
	plugin_info: JadxPluginInfo,
	files_getter: Shared<dyn IJadxFilesGetter>,
}

impl JadxFilesData {
	/// Java `public JadxFilesData(JadxPluginInfo pluginInfo, IJadxFilesGetter filesGetter)`.
	pub fn new(plugin_info: JadxPluginInfo, files_getter: Shared<dyn IJadxFilesGetter>) -> JadxFilesData {
		JadxFilesData {
			plugin_info,
			files_getter,
		}
	}

	/// Java `private Path toPluginPath(Path dir)`.
	fn to_plugin_path(&self, dir: &Path) -> PathBuf {
		// Java line 36: `dir.resolve(PLUGINS_DATA_DIR).resolve(pluginInfo.getPluginId())`.
		let base = dir.join(PLUGINS_DATA_DIR);
		// Java `UnixPath.resolve` throws InvalidPathException (unchecked) for an id that cannot be
		// encoded as a path: a lone surrogate or NUL. The exception class (java.nio.file, extends
		// IllegalArgumentException) is not ported yet, so that case is a todo, not a lossy path.
		let id = match String::from_utf16(self.plugin_info.get_plugin_id().as_utf16()) {
			Ok(id) if !id.contains('\0') => id,
			_ => todo!(
				"JadxFilesData.java:36: Path.resolve throws InvalidPathException for lone surrogates or NUL in plugin id; java.nio.file.InvalidPathException not ported"
			),
		};
		let segment = unix_path_normalize(&id);
		// Java `Path.resolve("")` returns the base unchanged; `PathBuf::join("")` would add a
		// trailing separator, so the empty case skips the join.
		let dir_path = if segment.is_empty() {
			base
		} else {
			base.join(segment)
		};
		make_dirs_path(Some(dir_path.as_path()));
		dir_path
	}
}

/// Java `UnixPath` normalization applied by `resolve(String)`: redundant and trailing slashes are
/// removed, a leading slash is kept (an absolute id replaces the base, as in `resolve`).
/// `.` and `..` are not removed (Java keeps them too).
fn unix_path_normalize(s: &str) -> String {
	let mut out = String::new();
	if s.starts_with('/') {
		out.push('/');
	}
	for seg in s.split('/').filter(|seg| !seg.is_empty()) {
		if !out.is_empty() && !out.ends_with('/') {
			out.push('/');
		}
		out.push_str(seg);
	}
	out
}

impl IJadxFiles for JadxFilesData {
	/// Java `public Path getPluginCacheDir()`.
	fn get_plugin_cache_dir(&self) -> PathBuf {
		let dir = self.files_getter.get().get_cache_dir();
		self.to_plugin_path(&dir)
	}

	/// Java `public Path getPluginConfigDir()`.
	fn get_plugin_config_dir(&self) -> PathBuf {
		let dir = self.files_getter.get().get_config_dir();
		self.to_plugin_path(&dir)
	}

	/// Java `public Path getPluginTempDir()`.
	fn get_plugin_temp_dir(&self) -> PathBuf {
		let dir = self.files_getter.get().get_temp_dir();
		self.to_plugin_path(&dir)
	}
}
