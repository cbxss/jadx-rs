//! Port of jadx-plugins/jadx-kotlin-source-debug-extension/src/test/kotlin/TestSourceDebugExtension.kt
//! (a `SmaliTest`: `IntegrationTest.init` + `SmaliTest.getClassNodeFromSmaliFiles(pkg, testName,
//! clsName)` + `IntegrationTest.getClassNodeFromFiles` / `decompileAndCheck` /
//! `TestUtils.checkCode`, and the `JadxCodeAssertions.containsOne` / `countString` assertions).
//!
//! The port has no smali input plugin; the input is the DEX that the smali assembler (smali 3.0.9,
//! the version jadx-smali-input uses, with jadx-smali-input's default `apiLevel = 27`, one DEX per
//! smali file like `SmaliConvert`) produced from
//! `src/test/smali/deobf/TestKotlinSourceDebugExtension/C6.smali`, checked into
//! `tests/resources/smali/deobf/TestKotlinSourceDebugExtension/` next to the copied smali source.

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
use jadx_java::java::util::HashMap;
use jadx_kotlin_source_debug_extension::plugins::kotlin::smap::kotlin_smap_options::CLASS_ALIAS_SOURCE_DBG_OPT;

/// The Java test runtime classpath carries the jadx-kotlin-source-debug-extension plugin and the input plugins
/// (`testRuntimeOnly` jadx-smali-input / jadx-java-input; jadx-dex-input via jadx-core's test
/// output), whose META-INF/services entries the default `JadxBasePluginLoader` finds.
fn register_test_plugins() {
	static ONCE: Once = Once::new();
	ONCE.call_once(|| {
		jadx_dex_input::register_services();
		jadx_kotlin_source_debug_extension::register_services();
	});
}

/// Java `@TempDir Path testDir`.
struct TempDir(PathBuf);

impl TempDir {
	fn new(name: &str) -> TempDir {
		let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp");
		let dir = base.join(format!("kotlin-smap-test-{}-{}", name, std::process::id()));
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

/// Kotlin `private fun setupArgs(builder: MutableMap<String, Boolean>.() -> Unit = {})`.
fn setup_args(args: &mut JadxArgs, builder: impl FnOnce(&mut Vec<(JStr, bool)>)) {
	let mut all_off: Vec<(JStr, bool)> = vec![
		(CLASS_ALIAS_SOURCE_DBG_OPT.clone(), false),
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
/// `assertThat(getClassNodeFromSmaliFiles("deobf", "TestKotlinSourceDebugExtension", "C6")).code()`.
fn assert_that_class(mut args: JadxArgs, _test_dir: &TempDir) -> CodeAssert {
	// collectSmaliFiles("deobf", "TestKotlinSourceDebugExtension") -> the assembled DEX of each smali file
	let smali_dir =
		PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/resources/smali/deobf/TestKotlinSourceDebugExtension");
	let cls_name = "deobf.C6";
	for name in ["C6.dex"] {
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

/// Java: TestSourceDebugExtension#testRenameClass
#[test]
fn test_rename_class() {
	let (args, dir) = setup("rename-class", |m| set(m, &CLASS_ALIAS_SOURCE_DBG_OPT, true));
	assert_that_class(args, &dir)
		.contains_one("androidx.compose.ui")
		.contains_one("public final class ActualKt")
		.count_string(1, "reason: from SourceDebugExtension");
}
