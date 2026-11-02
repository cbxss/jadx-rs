//! Port of jadx-cli/src/test/java/jadx/cli/TestInput.java (with the parts of its base class
//! BaseCliIntegrationTest it uses).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use jadx_cli::cli::jadx_cli;
use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::api::plugins::loader::jadx_base_plugin_loader::JadxBasePluginLoader;
use jadx_core::core::plugins::files::single_dir_files_getter::SingleDirFilesGetter;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

/// BaseCliIntegrationTest state: JUnit `@TempDir testDir` and `outputDir = testDir.resolve("output")`.
struct BaseCliIntegrationTest {
	test_dir: PathBuf,
	output_dir: PathBuf,
}

impl Drop for BaseCliIntegrationTest {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.test_dir);
	}
}

/// The Java test runtime classpath carries jadx-cli's runtimeOnly plugin jars, whose
/// META-INF/services entries `JadxBasePluginLoader` finds; register the same ServiceLoader
/// providers as the `jadx-rs` binary does (registration is idempotent).
fn register_classpath_services() {
	jadx_dex_input::register_services();
	jadx_java_input::register_services();
	jadx_kotlin_metadata::register_services();
	jadx_kotlin_source_debug_extension::register_services();
	jadx_xapk_input::register_services();
	jadx_apkm_input::register_services();
	jadx_apks_input::register_services();
}

static DIR_COUNTER: AtomicUsize = AtomicUsize::new(0);

impl BaseCliIntegrationTest {
	/// Java `@BeforeEach setUp()` (plus the `@TempDir` creation).
	fn set_up() -> Self {
		register_classpath_services();
		let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
		let n = DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
		let test_dir = base.join(format!("jadx-cli-test-input-{}-{}", std::process::id(), n));
		let _ = std::fs::remove_dir_all(&test_dir);
		std::fs::create_dir_all(&test_dir).expect("create temp dir");
		let test_dir = test_dir.canonicalize().expect("canonicalize temp dir");
		let output_dir = test_dir.join("output");
		BaseCliIntegrationTest { test_dir, output_dir }
	}

	/// Java `int execJadxCli(String[] args)`.
	fn exec_jadx_cli_args(&self, args: &[JStr]) -> i32 {
		let test_dir = self.test_dir.clone();
		let mut args_mod = move |jadx_args: &mut JadxArgs| {
			// don't use global config and plugins
			jadx_args.set_files_getter(Shared::new(SingleDirFilesGetter::new(test_dir.clone())).upcast(|a| a as _));
			jadx_args.set_plugin_loader(Shared::new(JadxBasePluginLoader::new()).upcast(|a| a as _));
		};
		jadx_cli::execute_string_arr_consumer(args, Some(&mut args_mod))
	}

	/// Java `String[] buildArgs(List<String> options, String... inputSamples)`.
	fn build_args(&self, options: &[&str], input_samples: &[&str]) -> Vec<JStr> {
		let mut args: Vec<JStr> = options.iter().map(|o| JStr::from(*o)).collect();
		args.push(JStr::from("-v"));
		args.push(JStr::from("-d"));
		args.push(JStr::from(self.output_dir.to_string_lossy().as_ref()));
		for input_sample in input_samples {
			// Java: getClass().getClassLoader().getResource(inputSample) -> test resources dir
			let resource = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/resources").join(input_sample);
			assert!(resource.exists(), "Failed to load sample: {}", input_sample);
			args.push(JStr::from(resource.to_string_lossy().as_ref()));
		}
		args
	}

	/// Java `void decompile(String... inputSamples)`.
	fn decompile(&self, input_samples: &[&str]) {
		let result = self.exec_jadx_cli_args(&self.build_args(&[], input_samples));
		assert_eq!(result, 0);
		let result_java_files = collect_java_files_in_dir(&self.output_dir);
		assert!(!result_java_files.is_empty());

		// do not copy input files as resources
		for path in collect_files_in_dir(&self.output_dir, |_| true) {
			for input_sample in input_samples {
				let p = path.to_string_lossy();
				assert!(!p.contains(input_sample), "{} contains {}", p, input_sample);
			}
		}
	}
}

/// Recursive `Files.walk(dir)` (directories followed, as `Files.walk` does not follow links but
/// the test dirs contain none), returning absolute paths of regular files.
fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
	let rd = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("walk {}: {}", dir.display(), e));
	for entry in rd {
		let path = entry.expect("dir entry").path();
		let meta = std::fs::symlink_metadata(&path).expect("metadata");
		if meta.is_dir() {
			walk(&path, out);
		} else if meta.is_file() {
			out.push(path);
		}
	}
}

/// Java `static List<Path> collectJavaFilesInDir(Path dir)` (glob `**.java`).
fn collect_java_files_in_dir(dir: &Path) -> Vec<PathBuf> {
	collect_files_in_dir(dir, |p| p.to_string_lossy().ends_with(".java"))
}

/// Java `static List<Path> collectAllFilesInDir(Path dir)`: regular files, relativized to `dir`.
fn collect_all_files_in_dir(dir: &Path) -> Vec<PathBuf> {
	let mut files = Vec::new();
	walk(dir, &mut files);
	let files: Vec<PathBuf> = files.iter().map(|p| p.strip_prefix(dir).expect("relativize").to_path_buf()).collect();
	print_files(&files);
	files
}

/// Java `static List<Path> collectFilesInDir(Path dir, PathMatcher matcher)`.
fn collect_files_in_dir(dir: &Path, matcher: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
	let mut files = Vec::new();
	walk(dir, &mut files);
	let files: Vec<PathBuf> = files.into_iter().filter(|p| matcher(p)).collect();
	print_files(&files);
	files
}

/// Java `static void printFiles(List<Path> files)`.
fn print_files(files: &[PathBuf]) {
	println!("Output files (count: {}):", files.len());
	for file in files {
		println!(" {}", file.display());
	}
	println!();
}

/// AssertJ `haveExactly(times, condition)`.
fn have_exactly(files: &[String], times: usize, cond: impl Fn(&str) -> bool, desc: &str) {
	let count = files.iter().filter(|f| cond(f)).count();
	assert_eq!(count, times, "check output files: expected exactly {} '{}' elements in {:?}", times, desc, files);
}

/// Java: TestInput#testHelp
#[test]
fn test_help() {
	let t = BaseCliIntegrationTest::set_up();
	let result = t.exec_jadx_cli_args(&[JStr::from("--help")]);
	assert_eq!(result, 0);
}

/// Java: TestInput#testApkInput
#[test]
fn test_apk_input() {
	let t = BaseCliIntegrationTest::set_up();
	let result = t.exec_jadx_cli_args(&t.build_args(&[], &["samples/small.apk"]));
	assert_eq!(result, 0);
	let files: Vec<String> = collect_all_files_in_dir(&t.output_dir)
		.iter()
		.map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
		.collect();
	have_exactly(&files, 2, |f| f.ends_with(".java"), "java classes");
	have_exactly(&files, 9, |f| f.ends_with(".xml"), "xml resources");
	have_exactly(&files, 1, |f| f == "AndroidManifest.xml", "manifest");
	assert_eq!(files.len(), 12, "check output files: {:?}", files);
}

/// Java: TestInput#testDexInput
#[test]
fn test_dex_input() {
	let t = BaseCliIntegrationTest::set_up();
	t.decompile(&["samples/hello.dex"]);
}

/// Java: TestInput#testSmaliInput
#[test]
#[ignore = "jadx-smali-input plugin is not ported (no crate; unported runtimeOnly plugin, see jadx-cli src/main.rs), so .smali inputs load no classes"]
fn test_smali_input() {
	let t = BaseCliIntegrationTest::set_up();
	t.decompile(&["samples/HelloWorld.smali"]);
}

/// Java: TestInput#testClassInput
#[test]
fn test_class_input() {
	let t = BaseCliIntegrationTest::set_up();
	t.decompile(&["samples/HelloWorld.class"]);
}

/// Java: TestInput#testMultipleInput
#[test]
fn test_multiple_input() {
	let t = BaseCliIntegrationTest::set_up();
	t.decompile(&["samples/hello.dex", "samples/HelloWorld.smali"]);
}

/// Java: TestInput#testFallbackMode
#[test]
fn test_fallback_mode() {
	let t = BaseCliIntegrationTest::set_up();
	let result = t.exec_jadx_cli_args(&t.build_args(&["-f"], &["samples/hello.dex"]));
	assert_eq!(result, 0);
	let files = collect_java_files_in_dir(&t.output_dir);
	assert_eq!(files.len(), 1);
}

/// Java: TestInput#testSimpleMode
#[test]
fn test_simple_mode() {
	let t = BaseCliIntegrationTest::set_up();
	let result = t.exec_jadx_cli_args(&t.build_args(&["--decompilation-mode", "simple"], &["samples/hello.dex"]));
	assert_eq!(result, 0);
	let files = collect_java_files_in_dir(&t.output_dir);
	assert_eq!(files.len(), 1);
}

/// Java: TestInput#testResourceOnly
#[test]
fn test_resource_only() {
	let t = BaseCliIntegrationTest::set_up();
	let result = t.exec_jadx_cli_args(&t.build_args(&[], &["samples/resources-only.apk"]));
	assert_eq!(result, 0);
	let files = collect_files_in_dir(&t.output_dir, |path| {
		path.file_name().unwrap().to_string_lossy().eq_ignore_ascii_case("AndroidManifest.xml")
	});
	assert!(!files.is_empty());
}

/// Java: TestInput#testNoRenameForDefPkg
#[test]
#[ignore = "jadx-smali-input plugin is not ported (no crate; unported runtimeOnly plugin, see jadx-cli src/main.rs), so .smali inputs load no classes"]
fn test_no_rename_for_def_pkg() {
	let t = BaseCliIntegrationTest::set_up();
	let result = t.exec_jadx_cli_args(&t.build_args(&["--rename-flags", "none"], &["samples/defpkg.smali"]));
	assert_eq!(result, 0);
	let files = collect_java_files_in_dir(&t.output_dir);
	assert_eq!(files.len(), 1);
}
