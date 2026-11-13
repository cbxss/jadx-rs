//! Port of jadx-core/src/test/java/jadx/tests/export/TestNonFinalResIds.java
//! (extends `jadx.tests.api.ExportGradleTest`).
//!
//! Resources: `src/test/resources/manifest/*` copied to `tests/resources/manifest/`.
//!
//! `ExportGradleTest` builds a bare `new RootNode(new JadxArgs())`. The port's `ExportGradle::init`
//! takes the owning `JadxDecompiler` (rule 13e), and `JadxDecompiler.root` is only created by
//! `load()`, which rejects empty input; so the harness loads the small `test-samples/hello.dex`
//! to get a `RootNode`. The export only reads the root's args / gradle info / app package, none of
//! which the loaded classes touch (no resources -> app package stays null, as in Java).

use std::path::PathBuf;
use std::sync::Once;

use jadx_core::api::i_code_info::ICodeInfo;
use jadx_core::api::impl_::simple_code_info::SimpleCodeInfo;
use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::api::jadx_decompiler::JadxDecompiler;
use jadx_core::api::resource_file::ResourceFile;
use jadx_core::api::resource_file_container::ResourceFileContainer;
use jadx_core::api::resource_file_content::ResourceFileContent;
use jadx_core::api::resource_type::ResourceType;
use jadx_core::core::export::export_gradle::ExportGradle;
use jadx_core::core::export::export_gradle_type::ExportGradleType;
use jadx_core::core::xmlgen::res_container;
use jadx_core::ir::Shared;
use jadx_core::java::io::File;
use jadx_core::java::{JList, JStr};

const MANIFEST_TESTS_DIR: &str = "manifest";

fn register_test_plugins() {
	static ONCE: Once = Once::new();
	ONCE.call_once(jadx_dex_input::register_services);
}

/// Java `@TempDir File exportDir`.
struct TempDir(PathBuf);

impl TempDir {
	fn new(name: &str) -> TempDir {
		let dir = std::env::temp_dir().join(format!("jadx-export-gradle-nfri-test-{}-{}", name, std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).expect("create temp dir");
		TempDir(dir)
	}

	fn file(&self) -> File {
		File::new(&JStr::from(self.0.to_str().expect("utf-8 temp path")))
	}
}

impl Drop for TempDir {
	fn drop(&mut self) {
		let _ = std::fs::remove_dir_all(&self.0);
	}
}

/// Java `abstract class ExportGradleTest`.
struct ExportGradleTest {
	root: Shared<JadxDecompiler>,
	export_dir: TempDir,
}

impl ExportGradleTest {
	fn new(name: &str) -> ExportGradleTest {
		register_test_plugins();
		let mut args = JadxArgs::new();
		let input = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/resources/test-samples/hello.dex");
		args.add_input_file(File::new(&JStr::from(input.to_str().expect("utf-8 path"))));
		let jadx = JadxDecompiler::new_jadx_args(args);
		jadx.get().load();
		ExportGradleTest { root: jadx, export_dir: TempDir::new(name) }
	}

	/// Java `protected ICodeInfo loadResource(String filename)`.
	fn load_resource(&self, filename: &str) -> Shared<dyn ICodeInfo> {
		Shared::new(SimpleCodeInfo::new(JStr::from(load_resource_content(MANIFEST_TESTS_DIR, filename).as_str())))
			.upcast(|a| a as _)
	}

	/// Java `protected void exportGradle(String manifestFilename, String stringsFileName)`.
	fn export_gradle(&self, manifest_filename: &str, strings_file_name: &str) {
		let android_manifest: ResourceFile = ResourceFileContent::new(
			JStr::from("AndroidManifest.xml"),
			ResourceType::MANIFEST,
			self.load_resource(manifest_filename),
		);
		let strings = res_container::text_resource(JStr::from(strings_file_name), self.load_resource(strings_file_name));
		let mut sub_files = JList::new();
		sub_files.add(strings);
		let arsc = res_container::resource_table(
			JStr::from("resources.arsc"),
			sub_files,
			Shared::new(SimpleCodeInfo::new(JStr::from("empty"))).upcast(|a| a as _),
		);
		let arsc_file: ResourceFile = ResourceFileContainer::new(JStr::from("resources.arsc"), ResourceType::ARSC, arsc);
		let resources: Vec<ResourceFile> = vec![android_manifest, arsc_file];

		let mut guard = self.root.get();
		guard
			.get_root()
			.get_args_handle()
			.get()
			.set_export_gradle_type(Some(ExportGradleType::ANDROID_APP));
		let mut export = ExportGradle::new(self.export_dir.file(), resources);
		{
			let out_dirs = export.init(&mut guard);
			assert!(out_dirs.get_src_out_dir().exists(), "src out dir should exist");
			assert!(out_dirs.get_res_out_dir().exists(), "res out dir should exist");
		}
		export.generate_gradle_files(guard.get_root());
	}

	/// Java `protected File getGradleProperiesFile()`.
	fn get_gradle_properies_file(&self) -> File {
		File::new_file_string(&self.export_dir.file(), &JStr::from("gradle.properties"))
	}

	/// Java `protected String getGradleProperties()`.
	fn get_gradle_properties(&self) -> String {
		load_file_content(&self.get_gradle_properies_file().to_path())
	}
}

fn load_file_content(path: &std::path::Path) -> String {
	std::fs::read_to_string(path).unwrap_or_else(|e| panic!("Loading file failed: {}: {}", path.display(), e))
}

fn load_resource_content(dir: &str, filename: &str) -> String {
	let res_path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/resources").join(dir).join(filename);
	std::fs::read_to_string(&res_path)
		.unwrap_or_else(|e| panic!("Loading file failed: {}/{}: {}", dir, filename, e))
}

/// Java: jadx.tests.export.TestNonFinalResIds#test
#[test]
fn test() {
	let _serial = crate::decompiler_test_lock();
	let t = ExportGradleTest::new("non-final-res-ids");
	t.root.get().get_root_mut().get_gradle_info_storage_mut().set_non_final_res_ids(false);
	t.export_gradle("OptionalTargetSdkVersion.xml", "strings.xml");
	assert!(!t.get_gradle_properies_file().exists());

	t.root.get().get_root_mut().get_gradle_info_storage_mut().set_non_final_res_ids(true);
	t.export_gradle("OptionalTargetSdkVersion.xml", "strings.xml");
	// JadxCodeAssertions.containsOne: exactly one occurrence
	let props = t.get_gradle_properties();
	let needle = "android.nonFinalResIds=false";
	assert_eq!(props.matches(needle).count(), 1, "expected exactly one {:?} in:\n{}", needle, props);

	t.root.get().close();
}
