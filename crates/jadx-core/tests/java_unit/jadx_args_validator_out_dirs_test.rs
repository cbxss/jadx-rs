//! Port of jadx-core/src/test/java/jadx/api/JadxArgsValidatorOutDirsTest.java

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use jadx_core::api::jadx_args::{self, JadxArgs};
use jadx_core::api::jadx_args_validator;
use jadx_core::api::jadx_decompiler::JadxDecompiler;
use jadx_core::core::utils::files::file_utils::to_file;
use jadx_core::java::io::File;
use jadx_core::java::JStr;

/// Java `@TempDir Path testDir;` — a fresh directory per test, removed on drop.
struct TempDir(PathBuf);

impl TempDir {
	fn new() -> TempDir {
		static COUNTER: AtomicU64 = AtomicU64::new(0);
		let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
		let n = COUNTER.fetch_add(1, Ordering::Relaxed);
		let dir = std::env::temp_dir().join(format!("junit-{}-{}-{}", std::process::id(), nanos, n));
		std::fs::create_dir_all(&dir).expect("create temp dir");
		TempDir(dir)
	}
}

impl Drop for TempDir {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.0);
	}
}

struct Fixture {
	args: Option<JadxArgs>,
	test_dir: TempDir,
}

fn s(v: Option<&str>) -> Option<JStr> {
	v.map(JStr::from)
}

impl Fixture {
	fn new() -> Fixture {
		Fixture { args: None, test_dir: TempDir::new() }
	}

	fn set_out_dirs(&mut self, out_dir: Option<&str>, src_dir: Option<&str>, res_dir: Option<&str>) {
		let mut args = self.make_args();
		args.set_out_dir(to_file(s(out_dir).as_ref()));
		args.set_out_dir_src(to_file(s(src_dir).as_ref()));
		args.set_out_dir_res(to_file(s(res_dir).as_ref()));
		tracing::debug!("Set dirs: out={:?}, src={:?}, res={:?}", out_dir, src_dir, res_dir);
		self.args = Some(args);
	}

	fn check_out_dirs(&mut self, out_dir: &str, src_dir: &str, res_dir: &str) {
		// Java: JadxArgsValidator.validate(new JadxDecompiler(args)); — the decompiler shares
		// the same JadxArgs object, so read the validated values back through it.
		let jadx = JadxDecompiler::new_jadx_args(self.args.take().expect("args"));
		jadx_args_validator::validate(&mut jadx.get());
		let jadx_ref = jadx.get_ref();
		let args = jadx_ref.get_args();
		assert_eq!(args.get_out_dir().cloned(), to_file(Some(&JStr::from(out_dir))));
		assert_eq!(args.get_out_dir_src().cloned(), to_file(Some(&JStr::from(src_dir))));
		assert_eq!(args.get_out_dir_res().cloned(), to_file(Some(&JStr::from(res_dir))));
	}

	fn make_args(&self) -> JadxArgs {
		// Java: Files.createTempFile(testDir, "test-", ".apk")
		static COUNTER: AtomicU64 = AtomicU64::new(0);
		let n = COUNTER.fetch_add(1, Ordering::Relaxed);
		let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
		let path = self.test_dir.0.join(format!("test-{}{}.apk", nanos, n));
		std::fs::File::create(&path).expect("create temp file");
		let mut args = JadxArgs::new();
		args.get_input_files_mut().add(File::new(&JStr::from(path.to_str().expect("utf8 path"))));
		args
	}
}

/// Java: jadx.api.JadxArgsValidatorOutDirsTest#checkAllSet
#[test]
fn check_all_set() {
	let mut f = Fixture::new();
	f.set_out_dirs(Some("r"), Some("s"), Some("r"));
	f.check_out_dirs("r", "s", "r");
}

/// Java: jadx.api.JadxArgsValidatorOutDirsTest#checkRootOnly
#[test]
fn check_root_only() {
	let mut f = Fixture::new();
	f.set_out_dirs(Some("out"), None, None);
	f.check_out_dirs(
		"out",
		&format!("out/{}", *jadx_args::DEFAULT_SRC_DIR),
		&format!("out/{}", *jadx_args::DEFAULT_RES_DIR),
	);
}

/// Java: jadx.api.JadxArgsValidatorOutDirsTest#checkSrcOnly
#[test]
fn check_src_only() {
	let mut f = Fixture::new();
	f.set_out_dirs(None, Some("src"), None);
	f.check_out_dirs("src", "src", &format!("src/{}", *jadx_args::DEFAULT_RES_DIR));
}

/// Java: jadx.api.JadxArgsValidatorOutDirsTest#checkResOnly
#[test]
fn check_res_only() {
	let mut f = Fixture::new();
	f.set_out_dirs(None, None, Some("res"));
	f.check_out_dirs("res", &format!("res/{}", *jadx_args::DEFAULT_SRC_DIR), "res");
}

/// Java: jadx.api.JadxArgsValidatorOutDirsTest#checkNone
#[test]
fn check_none() {
	let mut f = Fixture::new();
	f.set_out_dirs(None, None, None);
	let input_file_base: String =
		f.args.as_ref().expect("args").get_input_files()[0].get_name().to_string().replace(".apk", "");
	f.check_out_dirs(
		&input_file_base,
		&format!("{}/{}", input_file_base, *jadx_args::DEFAULT_SRC_DIR),
		&format!("{}/{}", input_file_base, *jadx_args::DEFAULT_RES_DIR),
	);
}
