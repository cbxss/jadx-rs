// Ported from jadx-commons/jadx-app-commons/src/main/java/jadx/commons/app/JadxTempFiles.java

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use jadx_java::java::exceptions::{IO_EXCEPTION, RUNTIME_EXCEPTION, java_try, throw};
use jadx_java::java::{JResult, JavaThrowable};

const JADX_TMP_INSTANCE_PREFIX: &str = "jadx-instance-";

static TEMP_ROOT_DIR: LazyLock<PathBuf> = LazyLock::new(create_temp_root_dir);

/// Java `public static Path getTempRootDir()`.
pub fn get_temp_root_dir() -> PathBuf {
	TEMP_ROOT_DIR.clone()
}

/// Java `private static Path createTempRootDir()`.
fn create_temp_root_dir() -> PathBuf {
	match java_try(|| {
		let jadx_tmp_dir = std::env::var_os("JADX_TMP_DIR");
		let dir: PathBuf;
		if let Some(jadx_tmp_dir) = jadx_tmp_dir {
			let custom_tmp_root_dir = PathBuf::from(jadx_tmp_dir);
			std::fs::create_dir_all(&custom_tmp_root_dir).map_err(io_exception)?;
			dir = create_temp_directory(&custom_tmp_root_dir, JADX_TMP_INSTANCE_PREFIX)?;
		} else {
			// JAVA: Files.createTempDirectory(prefix) uses java.io.tmpdir ("/tmp"); std::env::temp_dir()
			// honors TMPDIR (DIVERGENCES.md `java.io.tmpdir` row).
			dir = create_temp_directory(&std::env::temp_dir(), JADX_TMP_INSTANCE_PREFIX)?;
		}
		// JAVA: dir.toFile().deleteOnExit() (removes the dir at JVM exit if empty) is not reproduced.
		Ok(dir)
	}) {
		Ok(dir) => dir,
		Err(e) => throw(JavaThrowable::new(&RUNTIME_EXCEPTION, "Failed to create temp root directory").with_cause(e)),
	}
}

/// `Files.createTempDirectory(dir, prefix)`: `<prefix><random unsigned long>`, created atomically,
/// with owner-only permissions 0700 (rwx------) on POSIX, as in Java's `TempFileHelper`.
fn create_temp_directory(dir: &Path, prefix: &str) -> JResult<PathBuf> {
	use std::hash::{BuildHasher, Hasher};
	loop {
		let mut h = std::collections::hash_map::RandomState::new().build_hasher();
		h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
		h.write_u32(std::process::id());
		let path = dir.join(format!("{prefix}{}", h.finish()));
		// JAVA: TempFileHelper creates the directory with PosixFilePermissions rwx------ on POSIX.
		#[cfg(unix)]
		let res = {
			use std::os::unix::fs::DirBuilderExt;
			std::fs::DirBuilder::new().mode(0o700).create(&path)
		};
		#[cfg(not(unix))]
		let res = std::fs::create_dir(&path);
		match res {
			Ok(()) => return Ok(path),
			Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
			Err(e) => return Err(io_exception(e)),
		}
	}
}

fn io_exception(e: std::io::Error) -> JavaThrowable {
	JavaThrowable::new(&IO_EXCEPTION, e.to_string())
}
