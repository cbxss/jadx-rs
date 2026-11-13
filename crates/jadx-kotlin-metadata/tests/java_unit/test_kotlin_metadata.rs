//! Port of jadx-plugins/jadx-kotlin-metadata/src/test/kotlin/TestKotlinMetadata.kt (a `SmaliTest`:
//! `IntegrationTest.init` + `SmaliTest.getClassNodeFromSmaliFiles(pkg, testName, clsName)` +
//! `IntegrationTest.getClassNodeFromFiles` / `decompileAndCheck` / `TestUtils.checkCode`, and the
//! `JadxCodeAssertions.containsOne` / `countString` assertions).
//!
//! The port has no smali input plugin; the inputs are the DEX files that the smali assembler (smali
//! 3.0.9, the version jadx-smali-input uses, with jadx-smali-input's default `apiLevel = 27`; one
//! DEX per smali file like `SmaliConvert`) produced from
//! `src/test/smali/deobf/TestKotlinMetadata/{a,a$b}.smali`, checked into
//! `tests/resources/smali/deobf/TestKotlinMetadata/` next to the copied smali sources.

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
use jadx_core::core::plugins::files::i_jadx_files_getter::IJadxFilesGetter;
use jadx_core::core::utils::files::file_utils;
use jadx_core::ir::Shared;
use jadx_core::java::io::File;
use jadx_core::java::JStr;
use jadx_java::java::util::HashMap;
use jadx_kotlin_metadata::plugins::kotlin::metadata::kotlin_metadata_options::{
	CLASS_ALIAS_OPT, COMPANION_OPT, DATA_CLASS_OPT, FIELDS_OPT, GETTERS_OPT, METHOD_ARGS_OPT, TO_STRING_OPT,
};

/// The Java test runtime classpath carries the jadx-kotlin-metadata plugin and the input plugins
/// (`testRuntimeOnly` jadx-smali-input / jadx-java-input; jadx-dex-input via jadx-core's test
/// output), whose META-INF/services entries the default `JadxBasePluginLoader` finds.
fn register_test_plugins() {
	static ONCE: Once = Once::new();
	ONCE.call_once(|| {
		jadx_dex_input::register_services();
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

/// Java `jadx.tests.api.utils.TestFilesGetter` (jadx-core test sources).
///
/// Without it every decompiler uses the process-wide `TempFilesGetter` root, and one test's
/// `JadxDecompiler.close()` (`deleteDirIfExists(getTempDir())`) deletes the shared `tmp` dir while
/// another test thread's `makeDirs` is checking it, failing with `Can't create directory`.
struct TestFilesGetter {
	test_dir: PathBuf,
}

impl TestFilesGetter {
	/// Java `private Path makeSubDir(String config)`.
	fn make_sub_dir(&self, config: &str) -> PathBuf {
		let dir = self.test_dir.join(config);
		file_utils::make_dirs_path(Some(&dir));
		dir
	}
}

impl IJadxFilesGetter for TestFilesGetter {
	fn get_config_dir(&self) -> PathBuf {
		self.make_sub_dir("config")
	}

	fn get_cache_dir(&self) -> PathBuf {
		self.make_sub_dir("cache")
	}

	fn get_temp_dir(&self) -> PathBuf {
		self.test_dir.clone()
	}
}

/// Java `IntegrationTest.init()` (args part).
fn init_args(test_dir: &TempDir) -> JadxArgs {
	let mut args = JadxArgs::new();
	args.set_out_dir(Some(test_dir.file()));
	// args.setFilesGetter(new TestFilesGetter(testDir))
	args.set_files_getter(Shared::new(TestFilesGetter { test_dir: test_dir.0.clone() }).upcast(|a| a as _));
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

/// Kotlin `private fun setupArgs(builder: MutableMap<String, Boolean>.() -> Unit = {})`.
fn setup_args(args: &mut JadxArgs, builder: impl FnOnce(&mut Vec<(JStr, bool)>)) {
	let mut all_off: Vec<(JStr, bool)> = vec![
		(CLASS_ALIAS_OPT.clone(), false),
		(METHOD_ARGS_OPT.clone(), false),
		(FIELDS_OPT.clone(), false),
		(COMPANION_OPT.clone(), false),
		(DATA_CLASS_OPT.clone(), false),
		(TO_STRING_OPT.clone(), false),
		(GETTERS_OPT.clone(), false),
	];
	builder(&mut all_off);
	let mut opts: HashMap<JStr, JStr> = HashMap::new();
	for (k, v) in all_off {
		opts.insert(k, JStr::from(if v { "yes" } else { "no" }));
	}
	args.set_plugin_options(opts);
}

/// Kotlin `this[key] = value` on the `MutableMap<String, Boolean>` builder receiver.
fn set(map: &mut Vec<(JStr, bool)>, key: &JStr, value: bool) {
	match map.iter_mut().find(|(k, _)| k == key) {
		Some(entry) => entry.1 = value,
		None => map.push((key.clone(), value)),
	}
}

/// `TestUtils.hasErrors(node, allowWarnInCode = false)`.
fn has_errors(node: &impl IAttributeNode) -> bool {
	node.contains_a_flag(AFlag::INCONSISTENT_CODE)
		|| node.contains_i_jadx_attr_type(&a_type::JADX_ERROR)
		|| node
			.get::<JadxCommentsAttr>(&a_type::JADX_COMMENTS)
			.is_some_and(|a| a.get_ref().get_comments().get(CommentsLevel::WARN).is_some())
}

/// Kotlin `assertThatClass()`:
/// `assertThat(getClassNodeFromSmaliFiles("deobf", "TestKotlinMetadata", "a")).code()`.
fn assert_that_class(mut args: JadxArgs, _test_dir: &TempDir) -> CodeAssert {
	// collectSmaliFiles("deobf", "TestKotlinMetadata") -> the assembled DEX of each smali file
	let smali_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/resources/smali/deobf/TestKotlinMetadata");
	let cls_name = "deobf.a";
	for name in ["a$b.dex", "a.dex"] {
		let input = smali_dir.join(name);
		assert!(input.exists(), "input not found: {}", input.display());
		args.add_input_file(File::new(&JStr::from(input.to_str().expect("utf-8 path"))));
	}
	// loadFiles(): setUseDxInput(true) (SmaliTest.init: useDexInput)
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
		// compileClassNode: the port has no Java compiler; runAutoCheck: no check method in smali
	}
	jadx.get().close();

	// JadxClassNodeAssertions.code(): code is not blank
	assert!(!code_str.trim().is_empty(), "code is blank");
	CodeAssert(code_str)
}

/// `JadxCodeAssertions` (the subset used here).
struct CodeAssert(String);

impl CodeAssert {
	fn contains_one(&self, substring: &str) -> &Self {
		self.count_string(1, substring)
	}

	fn count_string(&self, count: usize, substring: &str) -> &Self {
		let actual_count = count_substr(&self.0, substring);
		assert_eq!(
			actual_count, count,
			"Expected a substring <{}> count <{}> but was <{}> in code:\n{}",
			substring, count, actual_count, self.0
		);
		self
	}
}

/// `TestUtils.count(string, substring)` (overlapping matches: the search restarts at `idx + 1`).
fn count_substr(string: &str, substring: &str) -> usize {
	assert!(!substring.is_empty(), "Substring can't be null or empty");
	let mut count = 0;
	let mut idx = 0;
	while let Some(pos) = string[idx..].find(substring) {
		idx += pos;
		idx += string[idx..].chars().next().map_or(1, char::len_utf8);
		count += 1;
	}
	count
}

fn setup(name: &str, builder: impl FnOnce(&mut Vec<(JStr, bool)>)) -> (JadxArgs, TempDir) {
	register_test_plugins();
	let test_dir = TempDir::new(name);
	let mut args = init_args(&test_dir);
	setup_args(&mut args, builder);
	(args, test_dir)
}

/// Java: TestKotlinMetadata#testMethodArgs
#[test]
fn test_method_args() {
	let _serial = crate::decompiler_test_lock();
	let (args, dir) = setup("method-args", |m| set(m, &METHOD_ARGS_OPT, true));
	assert_that_class(args, &dir).contains_one("public boolean equals(Object other) {");
}

/// Java: TestKotlinMetadata#testIgnoreMethodArgs
#[test]
fn test_ignore_method_args() {
	let _serial = crate::decompiler_test_lock();
	let (args, dir) = setup("ignore-method-args", |_| {});
	assert_that_class(args, &dir).contains_one("public boolean equals(Object obj) {");
}

/// Java: TestKotlinMetadata#testFields
#[test]
fn test_fields() {
	let _serial = crate::decompiler_test_lock();
	let (args, dir) = setup("fields", |m| set(m, &FIELDS_OPT, true));
	assert_that_class(args, &dir)
		.contains_one("private final String name;")
		.contains_one("private final int id;")
		.contains_one("private short inner;")
		.count_string(3, "reason: from kotlin metadata");
}

/// Java: TestKotlinMetadata#testIgnoreFields
#[test]
fn test_ignore_fields() {
	let _serial = crate::decompiler_test_lock();
	let (args, dir) = setup("ignore-fields", |_| {});
	assert_that_class(args, &dir)
		.contains_one("private final String a;")
		.contains_one("private final int b;")
		.contains_one("private short c;")
		.count_string(0, "reason: from kotlin metadata");
}

/// Java: TestKotlinMetadata#testCompanion
#[test]
fn test_companion() {
	let _serial = crate::decompiler_test_lock();
	let (args, dir) = setup("companion", |m| set(m, &COMPANION_OPT, true));
	assert_that_class(args, &dir)
		.contains_one("public static final Companion INSTANCE = new Companion(null);")
		.contains_one("public static final class Companion {")
		.count_string(2, "reason: from kotlin metadata");
}

/// Java: TestKotlinMetadata#testIgnoreCompanion
#[test]
fn test_ignore_companion() {
	let _serial = crate::decompiler_test_lock();
	let (args, dir) = setup("ignore-companion", |_| {});
	assert_that_class(args, &dir)
		.contains_one("public static final b d = new b(null);")
		.contains_one("public static final class b {")
		.count_string(0, "reason: from kotlin metadata");
}

/// Java: TestKotlinMetadata#testDataClass
#[test]
fn test_data_class() {
	let _serial = crate::decompiler_test_lock();
	let (args, dir) = setup("data-class", |m| set(m, &DATA_CLASS_OPT, true));
	assert_that_class(args, &dir).contains_one("/* data */");
}

/// Java: TestKotlinMetadata#testIgnoreDataClass
#[test]
fn test_ignore_data_class() {
	let _serial = crate::decompiler_test_lock();
	let (args, dir) = setup("ignore-data-class", |_| {});
	assert_that_class(args, &dir).count_string(0, "/* data */");
}

/// Java: TestKotlinMetadata#testToString
#[test]
fn test_to_string() {
	let _serial = crate::decompiler_test_lock();
	let (args, dir) = setup("to-string", |m| set(m, &TO_STRING_OPT, true));
	assert_that_class(args, &dir)
		.contains_one("public final class DataClassSample {")
		.contains_one("private final String name;")
		.contains_one("private final int id;")
		.count_string(3, "reason: from toString");
}

/// Java: TestKotlinMetadata#testIgnoreToString
#[test]
fn test_ignore_to_string() {
	let _serial = crate::decompiler_test_lock();
	let (args, dir) = setup("ignore-to-string", |_| {});
	assert_that_class(args, &dir)
		.contains_one("public final class a {")
		.contains_one("private final String a;")
		.contains_one("private final int b;")
		.count_string(0, "reason: from toString");
}

/// Java: TestKotlinMetadata#testGetters
#[test]
fn test_getters() {
	let _serial = crate::decompiler_test_lock();
	let (args, dir) = setup("getters", |m| set(m, &GETTERS_OPT, true));
	assert_that_class(args, &dir)
		.contains_one("public final String getA() {")
		.count_string(1, "reason: from getter");
}

/// Java: TestKotlinMetadata#testGettersAlias
#[test]
fn test_getters_alias() {
	let _serial = crate::decompiler_test_lock();
	let (args, dir) = setup("getters-alias", |m| {
		set(m, &FIELDS_OPT, true);
		set(m, &GETTERS_OPT, true);
	});
	assert_that_class(args, &dir)
		.contains_one("public final String getName() {")
		.count_string(1, "reason: from getter");
}

/// Java: TestKotlinMetadata#testIgnoreGetters
#[test]
fn test_ignore_getters() {
	let _serial = crate::decompiler_test_lock();
	let (args, dir) = setup("ignore-getters", |_| {});
	assert_that_class(args, &dir).count_string(0, "reason: from getter");
}
