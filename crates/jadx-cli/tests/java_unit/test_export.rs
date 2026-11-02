//! Port of jadx-cli/src/test/java/jadx/cli/TestExport.java (with the parts of its base class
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
		let test_dir = base.join(format!("jadx-cli-test-export-{}-{}", std::process::id(), n));
		let _ = std::fs::remove_dir_all(&test_dir);
		std::fs::create_dir_all(&test_dir).expect("create temp dir");
		let test_dir = test_dir.canonicalize().expect("canonicalize temp dir");
		let output_dir = test_dir.join("output");
		BaseCliIntegrationTest { test_dir, output_dir }
	}

	/// Java `int execJadxCli(String sampleName, String... options)`.
	fn exec_jadx_cli(&self, sample_name: &str, options: &[&str]) -> i32 {
		let args = self.build_args(options, &[sample_name]);
		self.exec_jadx_cli_args(&args)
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

	/// Java `String pathToUniformString(Path path)`.
	fn path_to_uniform_string(&self, path: &Path) -> String {
		path.to_string_lossy().replace('\\', "/")
	}

	/// Java `Path printFileContent(Path file)`.
	fn print_file_content(&self, file: PathBuf) -> PathBuf {
		let content = std::fs::read_to_string(self.output_dir.join(&file))
			.unwrap_or_else(|e| panic!("Failed to load file: {}: {}", file.display(), e));
		let spacer = "=".repeat(70);
		println!("File content: {}\n{}\n{}\n{}", file.display(), spacer, content, spacer);
		file
	}
}

/// Java `static List<Path> collectAllFilesInDir(Path dir)`: regular files, relativized to `dir`.
fn collect_all_files_in_dir(dir: &Path) -> Vec<PathBuf> {
	fn walk(dir: &Path, root: &Path, out: &mut Vec<PathBuf>) {
		let rd = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("walk {}: {}", dir.display(), e));
		for entry in rd {
			let path = entry.expect("dir entry").path();
			let meta = std::fs::metadata(&path).expect("metadata");
			if meta.is_dir() {
				walk(&path, root, out);
			} else if meta.is_file() {
				out.push(path.strip_prefix(root).expect("relativize").to_path_buf());
			}
		}
	}
	let mut files = Vec::new();
	walk(dir, dir, &mut files);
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
	assert_eq!(count, times, "expected exactly {} '{}' elements in {:?}", times, desc, files);
}

/// AssertJ `hasSize(n)`.
fn has_size(files: &[String], n: usize) {
	assert_eq!(files.len(), n, "unexpected size of {:?}", files);
}

/// Java: TestExport#testBasicExport
#[test]
fn test_basic_export() {
	let t = BaseCliIntegrationTest::set_up();
	let result = t.exec_jadx_cli("samples/small.apk", &[]);
	assert_eq!(result, 0);
	let files: Vec<String> =
		collect_all_files_in_dir(&t.output_dir).iter().map(|p| t.path_to_uniform_string(p)).collect();
	have_exactly(&files, 2, |f| f.starts_with("sources/") && f.ends_with(".java"), "sources");
	have_exactly(&files, 10, |f| f.starts_with("resources/"), "resources");
	have_exactly(&files, 1, |f| f == "resources/AndroidManifest.xml", "manifest");
	has_size(&files, 12);
}

/// Java: TestExport#testGradleExportApk
#[test]
fn test_gradle_export_apk() {
	let t = BaseCliIntegrationTest::set_up();
	let result = t.exec_jadx_cli("samples/small.apk", &["--export-gradle"]);
	assert_eq!(result, 0);
	// check output files
	let files: Vec<String> =
		collect_all_files_in_dir(&t.output_dir).iter().map(|p| t.path_to_uniform_string(p)).collect();
	have_exactly(&files, 2, |f| f.ends_with(".java"), "java classes");
	have_exactly(&files, 0, |f| f.ends_with("classes.dex"), "dex files");
	has_size(&files, 15);
}

/// Java: TestExport#testGradleExportAAR
#[test]
fn test_gradle_export_aar() {
	let t = BaseCliIntegrationTest::set_up();
	let result = t.exec_jadx_cli("samples/test-lib.aar", &["--export-gradle"]);
	assert_eq!(result, 0);
	// check output files
	let files: Vec<String> = collect_all_files_in_dir(&t.output_dir)
		.into_iter()
		.map(|p| t.print_file_content(p))
		.map(|p| t.path_to_uniform_string(&p))
		.collect();
	have_exactly(&files, 1, |f| f.starts_with("lib/src/main/java/") && f.ends_with(".java"), "java");
	have_exactly(&files, 0, |f| f.ends_with(".jar"), "jar files");
	has_size(&files, 8);
}

/// Java: TestExport#testGradleExportSimpleJava
#[test]
fn test_gradle_export_simple_java() {
	let t = BaseCliIntegrationTest::set_up();
	let result = t.exec_jadx_cli("samples/HelloWorld.class", &["--export-gradle"]);
	assert_eq!(result, 0);
	// check output files
	let files: Vec<String> = collect_all_files_in_dir(&t.output_dir)
		.into_iter()
		.map(|p| t.print_file_content(p))
		.map(|p| t.path_to_uniform_string(&p))
		.collect();
	have_exactly(&files, 1, |f| f.ends_with(".java") && f.starts_with("app/src/main/java/"), "java");
	have_exactly(&files, 0, |f| f.ends_with(".class"), "class files");
	have_exactly(&files, 1, |f| f == "settings.gradle.kts", "settings");
	have_exactly(&files, 1, |f| f == "app/build.gradle.kts", "build");
	has_size(&files, 3);
}

/// Java: TestExport#testGradleExportInvalidType
#[test]
fn test_gradle_export_invalid_type() {
	let t = BaseCliIntegrationTest::set_up();
	let result = t.exec_jadx_cli("samples/HelloWorld.class", &["--export-gradle-type", "android-app"]);
	assert_eq!(result, 0);
	// expect output in 'android-app' template, but most fields will be set to UNKNOWN.
	// check output files
	let files: Vec<String> = collect_all_files_in_dir(&t.output_dir)
		.into_iter()
		.map(|p| t.print_file_content(p))
		.map(|p| t.path_to_uniform_string(&p))
		.collect();
	have_exactly(&files, 1, |f| f.ends_with(".java") && f.starts_with("app/src/main/java/"), "java");
	have_exactly(&files, 1, |f| f == "settings.gradle", "settings");
	have_exactly(&files, 1, |f| f == "build.gradle", "build");
	have_exactly(&files, 1, |f| f == "app/build.gradle", "app build");
	has_size(&files, 4);
}
