//! Port of jadx-core/src/test/java/jadx/api/JadxDecompilerTest.java

use std::path::PathBuf;
use std::sync::Once;

use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::api::jadx_decompiler::JadxDecompiler;
use jadx_core::api::java_class::JavaClass;
use jadx_core::api::java_node::JavaNode;
use jadx_core::api::java_package::JavaPackage;
use jadx_core::api::metadata::i_code_node_ref::CodeNodeRef;
use jadx_core::api::resource_file::ResourceFile;
use jadx_core::api::resource_type::ResourceType;
use jadx_core::core::dex::nodes::package_node;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::ir::PackageId;
use jadx_core::java::io::{File, FileInputStream};
use jadx_core::java::JStr;
use jadx_dex_input::plugins::input::dex::dex_input_plugin::DexInputPlugin;

/// Java test classpath: jadx-core's `testImplementation(project(":jadx-plugins:jadx-dex-input"))`
/// puts the dex input plugin's `META-INF/services` entry on the classpath. The other test plugins
/// (smali, java-convert, java-input, raung) do not accept `.apk`/`.dex` inputs.
fn register_test_plugins() {
	static ONCE: Once = Once::new();
	ONCE.call_once(jadx_dex_input::register_services);
}

/// Java `@TempDir File testDir`: a fresh directory per test.
struct TempDir(PathBuf);

impl TempDir {
	fn new(name: &str) -> TempDir {
		let dir = std::env::temp_dir().join(format!("jadx-decompiler-test-{}-{}", name, std::process::id()));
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

const TEST_SAMPLES_DIR: &str = "test-samples/";

/// Java `public static File getFileFromSampleDir(String fileName)`; the class loader resource
/// root is `src/test/resources`, here `tests/resources`.
fn get_file_from_sample_dir(file_name: &str) -> File {
	let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/resources").join(TEST_SAMPLES_DIR).join(file_name);
	// assertThat(resource).isNotNull();
	assert!(path.exists(), "resource not found: {}", path.display());
	File::new(&JStr::from(path.to_str().expect("utf-8 path")))
}

/// AssertJ `JadxCodeAssertions.containsOne(substring)`: exactly one occurrence.
fn assert_contains_one(code: &str, substring: &str) {
	let count = code.matches(substring).count();
	assert_eq!(count, 1, "expected exactly one occurrence of {:?} in:\n{}", substring, code);
}

/// Java: jadx.api.JadxDecompilerTest#testExampleUsage
#[test]
fn test_example_usage() {
	let _serial = crate::decompiler_test_lock();
	register_test_plugins();
	let test_dir = TempDir::new("example-usage");
	let sample_apk = get_file_from_sample_dir("app-with-fake-dex.apk");

	// test simple apk loading
	let mut args = JadxArgs::new();
	args.get_input_files_mut().add(sample_apk);
	args.set_out_dir(Some(test_dir.file()));

	// try (JadxDecompiler jadx = new JadxDecompiler(args)) { ... }
	let jadx = JadxDecompiler::new_jadx_args(args);
	jadx.get().load();
	JadxDecompiler::save(&jadx);
	jadx.get_ref().print_errors_report();

	// test class print
	{
		let mut guard = jadx.get();
		let classes: Vec<JavaClass> = guard.get_classes().to_vec();
		for cls in &classes {
			println!("{}", cls.get_code(guard.get_root_mut()));
		}
	}

	assert_eq!(jadx.get().get_classes().len(), 3);
	assert_eq!(jadx.get_ref().get_errors_count(), 0);
	jadx.get().close();
}

/// Java: jadx.api.JadxDecompilerTest#testDirectDexInput
#[test]
fn test_direct_dex_input() {
	let _serial = crate::decompiler_test_lock();
	register_test_plugins();
	// try (JadxDecompiler jadx = new JadxDecompiler(); InputStream in = new FileInputStream(...)) { ... }
	let jadx = JadxDecompiler::new();
	let mut in_ = FileInputStream::new(&get_file_from_sample_dir("hello.dex")).expect("FileInputStream");
	let loader = DexInputPlugin::new().get_ref().load_dex_from_input_stream(&mut in_, Some(&JStr::from("input")));
	jadx.get().add_custom_code_loader(loader);
	jadx.get().load();
	{
		let mut guard = jadx.get();
		let classes: Vec<JavaClass> = guard.get_classes().to_vec();
		for cls in &classes {
			println!("{}", cls.get_code(guard.get_root_mut()));
		}
	}
	assert_eq!(jadx.get().get_classes().len(), 1);
	assert_eq!(jadx.get_ref().get_errors_count(), 0);
	jadx.get().close();
}

/// Java: jadx.api.JadxDecompilerTest#testResourcesLoad
#[test]
fn test_resources_load() {
	let _serial = crate::decompiler_test_lock();
	register_test_plugins();
	let test_dir = TempDir::new("resources-load");
	let sample_apk = get_file_from_sample_dir("app-with-fake-dex.apk");

	let mut args = JadxArgs::new();
	args.get_input_files_mut().add(sample_apk);
	args.set_out_dir(Some(test_dir.file()));
	args.set_skip_sources(true);
	let jadx = JadxDecompiler::new_jadx_args(args);
	jadx.get().load();
	let resources: Vec<ResourceFile> = jadx.get().get_resources().to_vec();
	assert_eq!(resources.len(), 8);
	let arsc: &ResourceFile =
		resources.iter().find(|r| r.get_type() == ResourceType::ARSC).expect("NoSuchElementException: no ARSC resource");
	let res_container = arsc.load_content();
	let xml_res = res_container
		.get_sub_files()
		.iter()
		.find(|r| *r.get_name() == "res/values/colors.xml")
		.expect("NoSuchElementException: no res/values/colors.xml");
	let text = xml_res.get_text().get_ref().get_code_str();
	assert_contains_one(&text.to_string(), "<color name=\"colorPrimary\">#008577</color>");
	jadx.get().close();
}

fn full_names(root: &RootNode, pkgs: &[JavaPackage]) -> Vec<String> {
	pkgs.iter().map(|p| p.get_full_name(root).to_string()).collect()
}

/// Java: jadx.api.JadxDecompilerTest#testConvertPackageHierarchy
#[test]
fn test_convert_package_hierarchy() {
	let _serial = crate::decompiler_test_lock();
	let jadx = JadxDecompiler::new();
	let mut root = RootNode::new_jadx_decompiler(jadx.clone(), &jadx.get_ref());
	let leaf_pkg_node: PackageId = package_node::get_or_build(&mut root, &JStr::from("com.example.app"));
	let middle_pkg_node = root.arenas.packages[leaf_pkg_node].get_parent_pkg().expect("NPE: parentPkg");
	let root_pkg_node = root.arenas.packages[middle_pkg_node].get_parent_pkg().expect("NPE: parentPkg");

	let root_pkg: JavaPackage = JadxDecompiler::convert_package_node(&jadx, &mut root, root_pkg_node);

	assert_eq!(root_pkg.get_full_name(&root).to_string(), "com");
	assert!(root_pkg.is_root(&root));
	assert!(!root_pkg.is_leaf(&root));
	assert_eq!(full_names(&root, root_pkg.get_sub_packages()), vec!["com.example"]);
	let middle_pkg: &JavaPackage = &root_pkg.get_sub_packages()[0];
	assert_eq!(middle_pkg.get_full_name(&root).to_string(), "com.example");
	assert_eq!(full_names(&root, middle_pkg.get_sub_packages()), vec!["com.example.app"]);
	let leaf_pkg: &JavaPackage = &middle_pkg.get_sub_packages()[0];
	assert_eq!(leaf_pkg.get_full_name(&root).to_string(), "com.example.app");
	assert!(leaf_pkg.is_leaf(&root));
}

fn pkg_of(node_ref: &CodeNodeRef) -> Option<PackageId> {
	match node_ref {
		CodeNodeRef::Pkg(p) => Some(*p),
		_ => None,
	}
}

/// Java: jadx.api.JadxDecompilerTest#testGetJavaNodeByRefReusesConvertedPackage
///
/// `JavaPackage` is a value type in the port (TYPES.tsv: value scope; `Clone` copies the handle,
/// `convertPackageNode` caches and returns clones), so AssertJ `isSameAs` is checked as "refers to
/// the same `PackageNode`" plus "the conversion was cached on the `PackageNode`".
#[test]
fn test_get_java_node_by_ref_reuses_converted_package() {
	let _serial = crate::decompiler_test_lock();
	let jadx = JadxDecompiler::new();
	let mut root = RootNode::new_jadx_decompiler(jadx.clone(), &jadx.get_ref());
	let pkg_node: PackageId = package_node::get_or_build(&mut root, &JStr::from("com.example"));

	let java_node: Option<Box<dyn JavaNode>> =
		JadxDecompiler::get_java_node_by_ref(&jadx, &mut root, &CodeNodeRef::Pkg(pkg_node));

	// assertThat(javaNode).isNotNull();
	let java_node = java_node.expect("javaNode is null");
	// assertThat(javaNode.getCodeNodeRef()).isSameAs(pkgNode);
	assert_eq!(pkg_of(&java_node.get_code_node_ref()), Some(pkg_node));
	// the converted package is stored on the PackageNode (what makes later calls return it)
	let cached = root.arenas.packages[pkg_node].get_java_node().expect("converted package not cached");
	assert_eq!(pkg_of(&cached.get_code_node_ref()), Some(pkg_node));
	// assertThat(jadx.getJavaNodeByRef(pkgNode)).isSameAs(javaNode);
	let again = JadxDecompiler::get_java_node_by_ref(&jadx, &mut root, &CodeNodeRef::Pkg(pkg_node)).expect("javaNode is null");
	assert_eq!(pkg_of(&again.get_code_node_ref()), Some(pkg_node));
	// assertThat(jadx.convertPackageNode(pkgNode)).isSameAs(javaNode);
	let converted = JadxDecompiler::convert_package_node(&jadx, &mut root, pkg_node);
	assert_eq!(converted.get_pkg_node(), pkg_node);
}
