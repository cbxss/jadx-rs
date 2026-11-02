//! Port of jadx-plugins/jadx-rename-mappings/src/test/java/jadx/plugins/mappings/BaseRenameMappingsTest.java

use std::path::PathBuf;
use std::sync::Once;

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::api::java_class::JavaClass;
use jadx_core::api::plugins::loader::jadx_base_plugin_loader::JadxBasePluginLoader;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::plugins::files::single_dir_files_getter::SingleDirFilesGetter;
use jadx_java::java::file::File;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;
use jadx_core::api::java_node::JavaNode;

/// The Java test runtime classpath carries jadx-rename-mappings and the input plugins
/// (`testRuntimeOnly` jadx-dex-input / jadx-smali-input), whose META-INF/services entries the
/// default `JadxBasePluginLoader` finds. jadx-smali-input is not ported: the tests load the DEX
/// assembled from their `.smali` resources (see `load_resource_file`).
fn register_test_plugins() {
	static ONCE: Once = Once::new();
	ONCE.call_once(|| {
		jadx_dex_input::register_services();
		jadx_rename_mappings::register_services();
	});
}

/// Java `@TempDir Path testDir`.
pub struct TempDir(pub PathBuf);

impl TempDir {
	fn new(name: &str) -> TempDir {
		let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
		let dir = base.join(format!("jadx-rename-mappings-test-{}-{}", name, std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).expect("create temp dir");
		TempDir(dir)
	}
}

impl Drop for TempDir {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.0);
	}
}

/// Java `public class BaseRenameMappingsTest`. (`test_dir` is held for its `Drop`; `output_dir`
/// mirrors the Java field, unread by the ported tests.)
#[allow(dead_code)]
pub struct BaseRenameMappingsTest {
	pub test_dir: TempDir,
	pub output_dir: PathBuf,
	pub jadx_args: JadxArgs,
	pub test_res_dir: String,
}

impl BaseRenameMappingsTest {
	/// Java `@BeforeEach public void setUp()`.
	pub fn set_up(name: &str) -> BaseRenameMappingsTest {
		register_test_plugins();
		let test_dir = TempDir::new(name);
		let output_dir = test_dir.0.join("output");
		let mut jadx_args = JadxArgs::new();
		jadx_args.set_out_dir(Some(File::new(&JStr::from(output_dir.to_str().expect("utf-8 path")))));
		jadx_args.set_files_getter(Shared::new(SingleDirFilesGetter::new(test_dir.0.clone())).upcast(|a| a as _));
		jadx_args.set_plugin_loader(Shared::new(JadxBasePluginLoader::new()).upcast(|a| a as _));
		BaseRenameMappingsTest { test_dir, output_dir, jadx_args, test_res_dir: String::new() }
	}

	/// Java `public File loadResourceFile(String fileName)` (test resources root: `tests/resources`).
	pub fn load_resource_file(&self, file_name: &str) -> PathBuf {
		let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/resources").join(&self.test_res_dir).join(file_name);
		assert!(path.exists(), "Failed to load resource file: {}/{}", self.test_res_dir, file_name);
		path
	}

	/// Java `public void printClassesCode(List<JavaClass> classes)`.
	pub fn print_classes_code(&self, root: &mut RootNode, classes: &[JavaClass]) {
		tracing::debug!("Printing code for {} classes:", classes.len());
		for j_cls in classes {
			let name = j_cls.get_full_name(root);
			let code = j_cls.get_code(root);
			tracing::debug!("Class: {}\n{}\n---\n", name, code);
		}
	}
}
