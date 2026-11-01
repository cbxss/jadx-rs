// Ported from jadx-cli/src/main/java/jadx/cli/plugins/JadxFilesGetter.java

use std::path::PathBuf;

use jadx_core::core::plugins::files::i_jadx_files_getter::IJadxFilesGetter;

/// Java `public class JadxFilesGetter implements IJadxFilesGetter` (singleton).
///
/// TYPES.tsv: scope `value`, equality `identity`. The class has no fields, so the value is a
/// unit struct. `INSTANCE` is `instance()` (PORTING.md rule 5: static singleton on a value type).
#[derive(Clone, Copy, Debug)]
pub struct JadxFilesGetter;

impl JadxFilesGetter {
	/// Java `public static final JadxFilesGetter INSTANCE = new JadxFilesGetter();`
	pub fn instance() -> JadxFilesGetter {
		JadxFilesGetter::new()
	}
}

impl IJadxFilesGetter for JadxFilesGetter {
	/// Java `public Path getConfigDir()`.
	fn get_config_dir(&self) -> PathBuf {
		todo!("JadxFilesGetter.java:15: needs JadxCommonFiles.getConfigDir() (jadx-commons/jadx-app-commons, not in port-map or TYPES.tsv)")
	}

	/// Java `public Path getCacheDir()`.
	fn get_cache_dir(&self) -> PathBuf {
		todo!("JadxFilesGetter.java:20: needs JadxCommonFiles.getCacheDir() (jadx-commons/jadx-app-commons, not in port-map or TYPES.tsv)")
	}

	/// Java `public Path getTempDir()`.
	fn get_temp_dir(&self) -> PathBuf {
		todo!("JadxFilesGetter.java:25: needs JadxTempFiles.getTempRootDir() (jadx-commons/jadx-app-commons, not in port-map or TYPES.tsv)")
	}
}

impl JadxFilesGetter {
	/// Java `private JadxFilesGetter() { // singleton }`
	fn new() -> JadxFilesGetter {
		JadxFilesGetter
	}
}
