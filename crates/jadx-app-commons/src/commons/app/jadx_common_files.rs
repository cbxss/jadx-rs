// Ported from jadx-commons/jadx-app-commons/src/main/java/jadx/commons/app/JadxCommonFiles.java

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use jadx_java::java::exceptions::{RUNTIME_EXCEPTION, java_try, throw};
use jadx_java::java::{JResult, JavaThrowable};

use super::jadx_common_env;
use super::project_directories::ProjectDirectories;

/// Java `static { DirsLoader loader = new DirsLoader(); CONFIG_DIR = ..; CACHE_DIR = ..; }`.
static DIRS: LazyLock<(PathBuf, PathBuf)> = LazyLock::new(|| {
	let loader = DirsLoader::new();
	(loader.get_config_dir().to_path_buf(), loader.get_cache_dir().to_path_buf())
});

/// Java `public static Path getConfigDir()`.
pub fn get_config_dir() -> PathBuf {
	DIRS.0.clone()
}

/// Java `public static Path getCacheDir()`.
pub fn get_cache_dir() -> PathBuf {
	DIRS.1.clone()
}

/// Java `private static final class DirsLoader`.
struct DirsLoader {
	config_dir: PathBuf,
	cache_dir: PathBuf,
}

impl DirsLoader {
	fn new() -> DirsLoader {
		match java_try(|| {
			let pd_ref: RefCell<Option<ProjectDirectories>> = RefCell::new(None);
			let config_dir = Self::load_env_dir("JADX_CONFIG_DIR", || Self::load_dirs(&pd_ref).config_dir)?;
			let cache_dir = Self::load_env_dir("JADX_CACHE_DIR", || Self::load_dirs(&pd_ref).cache_dir)?;
			Ok((config_dir, cache_dir))
		}) {
			Ok((config_dir, cache_dir)) => DirsLoader { config_dir, cache_dir },
			// catch (Exception e)
			Err(e) => throw(JavaThrowable::new(&RUNTIME_EXCEPTION, "Failed to init common directories").with_cause(e)),
		}
	}

	fn load_env_dir(env_var: &str, dir_func: impl FnOnce() -> String) -> JResult<PathBuf> {
		let env_dir = jadx_common_env::get(env_var, None);
		let dir_str: String = match env_dir {
			Some(env_dir) => env_dir.to_string_lossy(),
			None => dir_func(),
		};
		// Path.of(dirStr).toAbsolutePath()
		let path = std::path::absolute(Path::new(&dir_str)).map_err(io_exception)?;
		std::fs::create_dir_all(&path).map_err(io_exception)?;
		Ok(path)
	}

	fn load_dirs(pd_ref: &RefCell<Option<ProjectDirectories>>) -> ProjectDirectories {
		if let Some(current_dirs) = pd_ref.borrow().as_ref() {
			return current_dirs.clone();
		}
		tracing::debug!("Loading system dirs ...");
		let start: i64 = jadx_java::java::lang::System::current_time_millis();

		// JAVA: DirsLoader::getWinDirs supplier (Windows only) is not ported.
		let loaded_dirs = ProjectDirectories::from("io.github", "skylot", "jadx");

		if tracing::enabled!(tracing::Level::DEBUG) {
			tracing::debug!(
				"Loaded system dirs ({}ms): config: {}, cache: {}",
				jadx_java::java::lang::System::current_time_millis() - start,
				loaded_dirs.config_dir,
				loaded_dirs.cache_dir
			);
		}
		*pd_ref.borrow_mut() = Some(loaded_dirs.clone());
		loaded_dirs
	}

	fn get_cache_dir(&self) -> &Path {
		&self.cache_dir
	}

	fn get_config_dir(&self) -> &Path {
		&self.config_dir
	}
}

fn io_exception(e: std::io::Error) -> JavaThrowable {
	JavaThrowable::new(&jadx_java::java::exceptions::IO_EXCEPTION, e.to_string())
}
