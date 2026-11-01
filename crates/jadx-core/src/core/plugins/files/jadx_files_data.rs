// Ported from jadx-core/src/main/java/jadx/core/plugins/files/JadxFilesData.java

use std::path::{Path, PathBuf};

use crate::api::plugins::data::i_jadx_files::IJadxFiles;
use crate::api::plugins::jadx_plugin_info::JadxPluginInfo;
use crate::core::plugins::files::i_jadx_files_getter::IJadxFilesGetter;
use crate::core::utils::files::file_utils::make_dirs_path;
use crate::ir::Shared;
use crate::java::jstr::JStr;
use crate::java::nio::file::JPath;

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
		// JAVA: Path dirPath = dir.resolve(PLUGINS_DATA_DIR).resolve(pluginInfo.getPluginId());
		// `JPath::resolve` applies UnixPath normalization and throws the unchecked
		// InvalidPathException for NUL or a lone surrogate in the plugin id, as Java does.
		let dir_path = dir.resolve(&JStr::from(PLUGINS_DATA_DIR)).resolve(self.plugin_info.get_plugin_id());
		// JAVA: FileUtils.makeDirs(dirPath);
		make_dirs_path(Some(dir_path.as_path()));
		dir_path
	}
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
