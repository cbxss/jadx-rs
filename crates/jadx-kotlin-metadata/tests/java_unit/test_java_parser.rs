//! Port of jadx-plugins/jadx-kotlin-metadata/src/test/kotlin/TestJavaParser.kt (an `IntegrationTest`:
//! `IntegrationTest.init` + `getResourceFile` + `getClassNodeFromFiles(files, clsName)` /
//! `decompileAndCheck` / `TestUtils.checkCode`, and the `JadxCodeAssertions.doesNotContain`
//! assertion).
//!
//! The input is the prebuilt `src/test/resources/samples/MainKt.class`, copied to
//! `tests/resources/samples/MainKt.class`. The Java test runtime classpath has jadx-java-input but
//! not jadx-java-convert, so the `.class` file is loaded by the java-input plugin.

use std::path::PathBuf;
use std::sync::Once;

use jadx_core::api::args::generated_renames_mapping_file_mode::GeneratedRenamesMappingFileMode;
use jadx_core::api::comments_level::CommentsLevel;
use jadx_core::api::jadx_args::JadxArgs;
use jadx_core::api::jadx_decompiler::JadxDecompiler;
use jadx_core::core::dex::attributes::a_flag::AFlag;
use jadx_core::core::dex::attributes::a_type;
use jadx_core::core::dex::attributes::i_attribute_node::IAttributeNode;
use jadx_core::core::dex::attributes::nodes::jadx_comments_attr::JadxCommentsAttr;
use jadx_core::core::dex::info::class_info::ClassInfo;
use jadx_core::core::dex::nodes::class_node::ClassNode;
use jadx_core::java::io::File;
use jadx_core::java::JStr;

/// The Java test runtime classpath carries the jadx-kotlin-metadata plugin and the input plugins
/// (`testRuntimeOnly` jadx-smali-input / jadx-java-input; jadx-dex-input via jadx-core's test
/// output), whose META-INF/services entries the default `JadxBasePluginLoader` finds.
fn register_test_plugins() {
	static ONCE: Once = Once::new();
	ONCE.call_once(|| {
		jadx_dex_input::register_services();
		jadx_java_input::register_services();
		jadx_kotlin_metadata::register_services();
	});
}

/// Java `@TempDir Path testDir`.
struct TempDir(PathBuf);

impl TempDir {
	fn new(name: &str) -> TempDir {
		let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
		let dir = base.join(format!("jadx-kotlin-metadata-test-{}-{}", name, std::process::id()));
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

/// Java `IntegrationTest.init()` (args part).
fn init_args(test_dir: &TempDir) -> JadxArgs {
	let mut args = JadxArgs::new();
	args.set_out_dir(Some(test_dir.file()));
	args.set_show_inconsistent_code(true);
	args.set_threads_count(1);
	args.set_skip_resources(true);
	args.set_comments_level(CommentsLevel::DEBUG);
	args.set_deobfuscation_on(false);
	args.set_generated_renames_mapping_file_mode(GeneratedRenamesMappingFileMode::IGNORE);
	args.set_run_debug_checks(true);
	// use the same values on all systems
	args.set_fs_case_sensitive(false);
	args.set_code_new_line_str(JStr::from("\n"));
	args.set_code_indent_str(jadx_core::api::jadx_args::DEFAULT_INDENT_STR.clone());
	args
}

/// `IntegrationTest.getResourceFile(filePath)` (test resources root: `tests/resources`).
fn get_resource_file(file_path: &str) -> PathBuf {
	let resource = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/resources").join(file_path);
	assert!(resource.exists(), "Resource not found: {}", file_path);
	resource
}

/// `TestUtils.hasErrors(node, allowWarnInCode = false)`.
fn has_errors(node: &impl IAttributeNode) -> bool {
	node.contains_a_flag(AFlag::INCONSISTENT_CODE)
		|| node.contains_i_jadx_attr_type(&a_type::JADX_ERROR)
		|| node
			.get::<JadxCommentsAttr>(&a_type::JADX_COMMENTS)
			.is_some_and(|a| a.get_ref().get_comments().get(CommentsLevel::WARN).is_some())
}

/// `assertThat(getClassNodeFromFiles(files, clsName)).code()`.
fn get_class_node_from_files_code(mut args: JadxArgs, files: &[PathBuf], cls_name: &str) -> CodeAssert {
	// loadFiles(): setInputFiles; useDx = !isJavaInput() (default TEST_INPUT_PLUGIN "dx")
	for input in files {
		args.add_input_file(File::new(&JStr::from(input.to_str().expect("utf-8 path"))));
	}
	args.set_use_dx_input(true);
	let jadx = JadxDecompiler::new_jadx_args(args);
	jadx.get().load();

	let code_str;
	{
		let mut guard = jadx.get();
		let root = guard.get_root_mut();

		// getClassNodeFromFiles()
		let cls = root.resolve_class_string(&JStr::from(cls_name));
		let cls = cls.unwrap_or_else(|| panic!("Class not found: {}", cls_name));
		// removeParentClassOnInput == true
		let info = ClassNode::get_class_info(root, cls);
		assert_eq!(cls_name, ClassInfo::get_full_name(root, info).to_string());

		// decompileAndCheck(cls)
		root.arenas.classes[cls].add_a_flag(AFlag::DONT_UNLOAD_CLASS);
		root.with_class_unit(cls, |cx| ClassNode::decompile(cx, cls));
		let code = root.with_class_unit(cls, |cx| ClassNode::get_code(cx, cls));
		code_str = code.get_ref().get_code_str().to_string();
		println!("-----------------------------------------------------------");
		println!("{}", code_str);
		println!("-----------------------------------------------------------");

		// runChecks -> TestUtils.checkCode(cls, allowWarnInCode = false)
		assert!(!has_errors(&root.arenas.classes[cls]), "Inconsistent cls: {}", cls_name);
		for &mth in ClassNode::get_methods(root, cls) {
			assert!(!has_errors(&root.arenas.methods[mth]), "Method with problems in {}", cls_name);
		}
		if !root.arenas.classes[cls].contains_a_flag(AFlag::DONT_GENERATE) {
			assert!(!code_str.contains("inconsistent"), "code contains 'inconsistent':\n{}", code_str);
			assert!(!code_str.contains("JADX ERROR"), "code contains 'JADX ERROR':\n{}", code_str);
		}
		// compileClassNode: the port has no Java compiler; runAutoCheck: no source check method
	}
	jadx.get().close();

	// JadxClassNodeAssertions.code(): code is not blank
	assert!(!code_str.trim().is_empty(), "code is blank");
	CodeAssert(code_str)
}

/// `JadxCodeAssertions` (the subset used here).
struct CodeAssert(String);

impl CodeAssert {
	fn does_not_contain(&self, substring: &str) -> &Self {
		assert!(!self.0.contains(substring), "Expected code not to contain <{}>:\n{}", substring, self.0);
		self
	}
}

/// Java: TestJavaParser#test
#[test]
fn test() {
	let _serial = crate::decompiler_test_lock();
	register_test_plugins();
	let test_dir = TempDir::new("java-parser");
	let args = init_args(&test_dir);
	let sample_cls = get_resource_file("samples/MainKt.class");
	get_class_node_from_files_code(args, &[sample_cls], "MainKt")
		.does_not_contain("Exception occurred when reading Kotlin metadata");
}
