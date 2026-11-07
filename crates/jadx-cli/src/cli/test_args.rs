//! jadx-rs only (no Java counterpart): hidden `--test-args <file>` option used by the Java test
//! bridge (tools/test-bridge). The file holds `arg.<JadxArgs field>=<value>` lines, as written by
//! the patched `IntegrationTest` (same format as tests/inputs/*/meta.txt; values may use `\n`, `\t`,
//! `\\` escapes). Each known field is applied to the CLI-built `JadxArgs` after normal option
//! processing, so tests run with their exact `JadxArgs`, including fields without a CLI flag
//! (runDebugChecks, disabledPasses, inlineMethods, ...). Unknown fields, object-valued fields
//! (`<...>`), `null`, and file/IO fields (inputFiles, outDir*) are ignored.
//!
//! Bridge-only lines (fields separated by a literal TAB, each field escaped like values):
//! - `bridge.nosave=`: don't save, only run the steps (Java `keepParentClassOnInput()` tests decompile
//!   just the top parent class, then the test class as top-level).
//! - `bridge.smali=<dir>`: write each top-level class's smali to `<dir>/<raw class name>.smali`.
//! - `bridge.meta=<dir>`: after the save, dump each generated class's `ICodeInfo` metadata
//!   (annotations with positions, line mapping) to `<dir>/<raw class name>.meta` (see `dump_meta`).
//! - `bridge.cd.comment=` / `bridge.cd.rename=`: `args.codeData` (`JadxCodeData`) entries.
//! - `bridge.res=<id>\t<type.name>`: mock resource table (Java `IntegrationTest.insertResources`).
//! - `step=...` (+ `step.cd.*`): actions run after the save, in order, emulating what the Java test
//!   did between code generations: `codeData` (replace code data, then `reloadCodeData()`),
//!   `aliasCls|aliasMth|aliasFld` (IR alias changes), `reload <cls> <n>` (`ClassNode.reloadCode()`),
//!   `notInner <cls>`, `decompile <cls> <n> [<dontUnload>]` (`DONT_UNLOAD_CLASS` set on the Java class
//!   at decompile time, default `true`). Code-producing steps write `<out>/steps/<n>.java` and
//!   `<n>.meta`.
//!
//! In this mode the decompiler runs like Java's `IntegrationTest` does: `AnnotatedCodeWriter` (the
//! `JadxArgs` default) and an in-memory code cache, instead of the CLI's `SimpleCodeWriter` and
//! `NoOpCodeCache`.

use jadx_core::api::args::integer_format::IntegerFormat;
use jadx_core::api::args::resource_name_source::ResourceNameSource;
use jadx_core::api::args::use_source_name_as_class_name_alias::UseSourceNameAsClassNameAlias;
use jadx_core::api::args::user_renames_mappings_mode::UserRenamesMappingsMode;
use jadx_core::api::comments_level::CommentsLevel;
use jadx_core::api::decompilation_mode::DecompilationMode;
use jadx_core::api::jadx_args::{JadxArgs, OutputFormatEnum, RenameEnum, UseKotlinMethodsForVarNames};
use jadx_java::java::util::{EnumSet, HashMap};
use jadx_java::java::{JList, JStr};

use std::any::Any;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use jadx_core::api::data::code_ref_type::CodeRefType;
use jadx_core::api::data::comment_style::CommentStyle;
use jadx_core::api::data::i_code_comment::ICodeComment;
use jadx_core::api::data::i_code_rename::ICodeRename;
use jadx_core::api::data::i_java_code_ref::IJavaCodeRef;
use jadx_core::api::data::i_java_node_ref::RefType;
use jadx_core::api::data::impl_::jadx_code_comment::JadxCodeComment;
use jadx_core::api::data::impl_::jadx_code_data::JadxCodeData;
use jadx_core::api::data::impl_::jadx_code_ref::JadxCodeRef;
use jadx_core::api::data::impl_::jadx_code_rename::JadxCodeRename;
use jadx_core::api::data::impl_::jadx_node_ref::JadxNodeRef;
use jadx_core::api::i_code_cache::ICodeCache;
use jadx_core::api::i_code_info::ICodeInfo;
use jadx_core::api::i_code_writer::ICodeWriter;
use jadx_core::api::impl_::annotated_code_writer::AnnotatedCodeWriter;
use jadx_core::api::impl_::in_memory_code_cache::InMemoryCodeCache;
use jadx_core::api::impl_::simple_code_info::SimpleCodeInfo;
use jadx_core::api::jadx_decompiler::JadxDecompiler;
use jadx_core::api::metadata::annotations::insn_code_offset::InsnCodeOffset;
use jadx_core::api::metadata::annotations::node_declare_ref::NodeDeclareRef;
use jadx_core::api::metadata::annotations::var_node::VarNodeData;
use jadx_core::api::metadata::annotations::var_ref::VarRef;
use jadx_core::api::metadata::i_code_annotation::AnnType;
use jadx_core::api::metadata::i_code_node_ref::CodeNodeRef;
use jadx_core::api::plugins::custom_resources_loader::CustomResourcesLoader;
use jadx_core::api::plugins::loader::jadx_base_plugin_loader::JadxBasePluginLoader;
use jadx_core::api::plugins::resources::i_res_table_parser_provider::IResTableParserProvider;
use jadx_core::api::plugins::resources::i_resources_loader::IResourcesLoader;
use jadx_core::api::resource_file::{self, ResourceFile};
use jadx_core::api::resource_type::ResourceType;
use jadx_core::api::resources_loader::{ResourcesLoadCx, ResourcesLoader};
use jadx_core::core::dex::attributes::a_flag::AFlag;
use jadx_core::core::dex::attributes::i_attribute_node::IAttributeNode;
use jadx_core::core::dex::info::class_info::ClassInfo;
use jadx_core::core::dex::info::field_info::FieldInfo;
use jadx_core::core::dex::info::method_info::MethodInfo;
use jadx_core::core::dex::nodes::class_node::ClassNode;
use jadx_core::core::dex::nodes::field_node::FieldNode;
use jadx_core::core::dex::nodes::method_node::MethodNode;
use jadx_core::core::dex::nodes::root_node::RootNode;
use jadx_core::core::xmlgen::binary_xml_strings::BinaryXMLStrings;
use jadx_core::core::xmlgen::entry::resource_entry::ResourceEntry;
use jadx_core::core::xmlgen::i_res_table_parser::IResTableParser;
use jadx_core::core::xmlgen::res_container::{self, ResContainer};
use jadx_core::core::xmlgen::resource_storage::ResourceStorage;
use jadx_core::ir::{ClassId, MethodId};
use jadx_java::java::exceptions::{java_try, throw};
use jadx_java::java::io::{Closeable, File, InputStream};
use jadx_java::java::object::JavaObject;
use jadx_java::java::util::JavaEnum;
use jadx_java::java::{JResult, JavaThrowable};
use jadx_java::shared::Shared;

use crate::cli::config::jadx_config_adapter::JadxConfigAdapter;
use crate::cli::jadx_app_common;
use crate::cli::jadx_cli_args::{self, JadxCLIArgs};
use crate::cli::plugins::jadx_files_getter::JadxFilesGetter;

/// Parsed `--test-args` file.
#[derive(Default)]
pub struct TestSpec {
	/// `arg.<field>=<value>`
	pub fields: Vec<(String, String)>,
	/// `bridge.meta=<dir>`
	pub meta_dir: Option<String>,
	/// `bridge.smali=<dir>`
	pub smali_dir: Option<String>,
	/// `bridge.nosave=`: skip the save, only run the steps
	pub no_save: bool,
	/// `bridge.cd.*` lines (`None` if Java's `args.codeData` was null)
	pub code_data: Option<Vec<Vec<String>>>,
	/// `bridge.res=<id>\t<name>`
	pub res_map: Vec<(i32, String)>,
	pub steps: Vec<Step>,
}

pub enum Step {
	CodeData(Vec<Vec<String>>),
	AliasCls(String, String),
	AliasMth(String, String, String),
	AliasFld(String, String, String),
	Reload(String, String),
	NotInner(String),
	/// class, step number, add `DONT_UNLOAD_CLASS` (Java `decompileAndCheck`; not for the top parent
	/// `decompile()` of `getClassNodeFromFiles`)
	Decompile(String, String, bool),
}

/// Removes `--test-args <file>` from `args`, returning the parsed spec.
pub fn extract(args: &mut Vec<JStr>) -> Option<TestSpec> {
	let pos = args.iter().position(|a| a == "--test-args")?;
	if pos + 1 >= args.len() {
		eprintln!("--test-args requires a file argument");
		std::process::exit(1);
	}
	let file = args.remove(pos + 1).to_string();
	args.remove(pos);
	let text = match std::fs::read_to_string(&file) {
		Ok(t) => t,
		Err(e) => {
			eprintln!("--test-args: can't read {file}: {e}");
			std::process::exit(1);
		}
	};
	let mut spec = TestSpec::default();
	for line in text.lines() {
		if let Some(rest) = line.strip_prefix("arg.") {
			let Some((k, v)) = rest.split_once('=') else { continue };
			spec.fields.push((k.to_string(), unescape(v)));
			continue;
		}
		let Some((k, v)) = line.split_once('=') else { continue };
		let parts: Vec<String> = v.split('\t').map(unescape).collect();
		let p = |i: usize| parts.get(i).cloned().unwrap_or_default();
		match k {
			"bridge.meta" => spec.meta_dir = Some(p(0)),
			"bridge.smali" => spec.smali_dir = Some(p(0)),
			"bridge.nosave" => spec.no_save = true,
			"bridge.codeData" => {
				spec.code_data.get_or_insert_with(Vec::new);
			}
			"bridge.cd.comment" | "bridge.cd.rename" => {
				let mut entry = vec![k["bridge.cd.".len()..].to_string()];
				entry.extend(parts.iter().cloned());
				spec.code_data.get_or_insert_with(Vec::new).push(entry);
			}
			"bridge.res" => spec.res_map.push((p(0).parse().expect("--test-args: bad res id"), p(1))),
			"step" => spec.steps.push(match p(0).as_str() {
				"codeData" => Step::CodeData(Vec::new()),
				"aliasCls" => Step::AliasCls(p(1), p(2)),
				"aliasMth" => Step::AliasMth(p(1), p(2), p(3)),
				"aliasFld" => Step::AliasFld(p(1), p(2), p(3)),
				"reload" => Step::Reload(p(1), p(2)),
				"notInner" => Step::NotInner(p(1)),
				"decompile" => Step::Decompile(p(1), p(2), p(3) != "false"),
				o => panic!("--test-args: unknown step {o}"),
			}),
			"step.cd.comment" | "step.cd.rename" => {
				let Some(Step::CodeData(list)) = spec.steps.last_mut() else {
					panic!("--test-args: {k} outside a codeData step");
				};
				let mut entry = vec![k["step.cd.".len()..].to_string()];
				entry.extend(parts.iter().cloned());
				list.push(entry);
			}
			_ => {}
		}
	}
	Some(spec)
}

fn unescape(s: &str) -> String {
	let mut r = String::with_capacity(s.len());
	let mut it = s.chars();
	while let Some(c) = it.next() {
		if c != '\\' {
			r.push(c);
			continue;
		}
		match it.next() {
			Some('n') => r.push('\n'),
			Some('r') => r.push('\r'),
			Some('t') => r.push('\t'),
			Some(o) => r.push(o),
			None => r.push('\\'),
		}
	}
	r
}

/// `[a, b, c]` -> `["a", "b", "c"]`.
fn list(v: &str) -> Vec<String> {
	let inner = v.trim().trim_start_matches('[').trim_end_matches(']');
	inner.split(", ").map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

/// Plugin ids registered by main.rs that are not on Java's jadx-core test classpath.
const TEST_CLASSPATH_ABSENT_PLUGINS: &[&str] =
	&["rename-mappings", "kotlin-metadata", "kotlin-smap", "xapk-input", "aab-input", "apkm-input", "apks-input"];

/// Applies the parsed fields onto `args`.
pub fn apply(fields: &[(String, String)], args: &mut JadxArgs) {
	for (k, v) in fields {
		if v == "null" || (v.starts_with('<') && v.ends_with('>')) {
			continue;
		}
		let b = || v == "true";
		let i = || v.parse::<i32>().unwrap_or_else(|_| panic!("--test-args: bad int {k}={v}"));
		let e = || JStr::from(v.as_str());
		match k.as_str() {
			"threadsCount" => args.set_threads_count(i()),
			"cfgOutput" => args.set_cfg_output(b()),
			"rawCFGOutput" => args.set_raw_cfg_output(b()),
			"showInconsistentCode" => args.set_show_inconsistent_code(b()),
			"useImports" => args.set_use_imports(b()),
			"debugInfo" => args.set_debug_info(b()),
			"insertDebugLines" => args.set_insert_debug_lines(b()),
			"extractFinally" => args.set_extract_finally(b()),
			"inlineAnonymousClasses" => args.set_inline_anonymous_classes(b()),
			"inlineMethods" => args.set_inline_methods(b()),
			"allowInlineKotlinLambda" => args.set_allow_inline_kotlin_lambda(b()),
			"moveInnerClasses" => args.set_move_inner_classes(b()),
			"skipResources" => args.set_skip_resources(b()),
			"skipSources" => args.set_skip_sources(b()),
			"useHeadersForDetectResourceExtensions" => args.set_use_headers_for_detect_resource_extensions(b()),
			"includeDependencies" => args.set_include_dependencies(b()),
			"userRenamesMappingsMode" => args.set_user_renames_mappings_mode(UserRenamesMappingsMode::value_of(e())),
			"deobfuscationOn" => args.set_deobfuscation_on(b()),
			"useSourceNameAsClassNameAlias" => {
				args.set_use_source_name_as_class_name_alias(UseSourceNameAsClassNameAlias::value_of(e()))
			}
			"sourceNameRepeatLimit" => args.set_source_name_repeat_limit(i()),
			// generatedRenamesMappingFileMode: the bridge never reads/writes a mapping file
			"resourceNameSource" => args.set_resource_name_source(ResourceNameSource::value_of(e())),
			"deobfuscationMinLength" => args.set_deobfuscation_min_length(i()),
			"deobfuscationMaxLength" => args.set_deobfuscation_max_length(i()),
			"deobfuscationWhitelist" => {
				args.set_deobfuscation_whitelist(JList::from(list(v).into_iter().map(JStr::from).collect::<Vec<_>>()))
			}
			"escapeUnicode" => args.set_escape_unicode(b()),
			"replaceConsts" => args.set_replace_consts(b()),
			"respectBytecodeAccModifiers" => args.set_respect_bytecode_acc_modifiers(b()),
			"restoreSwitchOverString" => args.set_restore_switch_over_string(b()),
			"skipXmlPrettyPrint" => args.set_skip_xml_pretty_print(b()),
			"fsCaseSensitive" => args.set_fs_case_sensitive(b()),
			"renameFlags" => {
				let mut set = EnumSet::none_of();
				for f in list(v) {
					set.add(RenameEnum::value_of(JStr::from(f.as_str())));
				}
				args.set_rename_flags(set);
			}
			"outputFormat" => args.set_output_format(OutputFormatEnum::value_of(e())),
			"decompilationMode" => args.set_decompilation_mode(DecompilationMode::value_of(e())),
			"codeNewLineStr" => args.set_code_new_line_str(e()),
			"codeIndentStr" => args.set_code_indent_str(e()),
			"commentsLevel" => args.set_comments_level(CommentsLevel::value_of(e())),
			"integerFormat" => args.set_integer_format(IntegerFormat::value_of(e())),
			"typeUpdatesLimitCount" => args.set_type_updates_limit_count(i()),
			"useKotlinMethodsForVarNames" => {
				args.set_use_kotlin_methods_for_var_names(UseKotlinMethodsForVarNames::value_of(e()))
			}
			"skipFilesSave" => args.set_skip_files_save(b()),
			"runDebugChecks" => args.set_run_debug_checks(b()),
			"disabledPasses" => {
				let passes = args.get_disabled_passes_mut();
				for p in list(v) {
					passes.add(JStr::from(p.as_str()));
				}
			}
			"pluginOptions" => {
				let inner = v.trim().trim_start_matches('{').trim_end_matches('}');
				let mut map = HashMap::new();
				for kv in inner.split(", ").filter(|s| !s.is_empty()) {
					if let Some((pk, pv)) = kv.split_once('=') {
						// java-convert.* only affects Java's class->DEX conversion; the bridge passes DEX
						if pk.starts_with("java-convert.") {
							continue;
						}
						map.insert(JStr::from(pk), JStr::from(pv));
					}
				}
				args.set_plugin_options(map);
			}
			"loadJadxClsSetFile" => args.set_load_jadx_cls_set_file(b()),
			_ => {}
		}
	}
	// Java's tests run with jadx-core's test classpath, which has only the dex, smali, java-convert,
	// java-input and raung input plugins (jadx-core/build.gradle.kts); main.rs registers every plugin
	// of jadx-cli's classpath, so the ones the tests don't have are disabled here.
	let mut disabled = args.get_disabled_plugins().clone();
	for id in TEST_CLASSPATH_ABSENT_PLUGINS {
		disabled.add(JStr::from(*id));
	}
	args.set_disabled_plugins(disabled);
}

// ---- test-mode run (Java `IntegrationTest.loadFiles` + `JadxCLI.runSave`, plus the bridge extras) ----

/// Code cache used in test mode: `InMemoryCodeCache` semantics (as in Java's `IntegrationTest`),
/// plus a log of every added code info so metadata can be dumped after the save.
struct RecordingCodeCache {
	inner: InMemoryCodeCache,
	added: Arc<Mutex<Vec<(JStr, Shared<dyn ICodeInfo>)>>>,
}

impl ICodeCache for RecordingCodeCache {
	fn add(&mut self, cls_full_name: &JStr, code_info: Shared<dyn ICodeInfo>) {
		self.added.lock().unwrap().push((cls_full_name.clone(), code_info.clone()));
		self.inner.add(cls_full_name, code_info);
	}

	fn remove(&mut self, cls_full_name: &JStr) {
		self.inner.remove(cls_full_name);
	}

	fn get(&self, cls_full_name: &JStr) -> Shared<dyn ICodeInfo> {
		self.inner.get(cls_full_name)
	}

	fn get_code(&self, cls_full_name: &JStr) -> Option<JStr> {
		self.inner.get_code(cls_full_name)
	}

	fn contains(&self, cls_full_name: &JStr) -> bool {
		self.inner.contains(cls_full_name)
	}
}

impl Closeable for RecordingCodeCache {
	fn close(&mut self) -> JResult<()> {
		self.inner.close()
	}
}

/// Java `IntegrationTest.insertResources`: the mock 'arsc' input file.
struct MockResLoader {
	decompiler: Shared<JadxDecompiler>,
	file: JStr,
}

impl CustomResourcesLoader for MockResLoader {
	fn load(&mut self, _loader: &ResourcesLoader, _cx: &mut ResourcesLoadCx<'_>, list: &mut JList<ResourceFile>, file: &File) -> bool {
		if file.get_absolute_path() == self.file {
			list.add(resource_file::create_resource_file_jadx_decompiler_file_resource_type(
				&self.decompiler,
				file,
				ResourceType::ARSC,
			));
			return true;
		}
		false
	}
}

impl Closeable for MockResLoader {
	fn close(&mut self) -> JResult<()> {
		Ok(())
	}
}

/// Java `IntegrationTest.insertResources`: res table parser returning the prepared storage.
struct MockResTableParser {
	name: JStr,
	storage: ResourceStorage,
	// Java `getStrings()` returns `new BinaryXMLStrings()` (empty, non-null)
	strings: BinaryXMLStrings,
}

impl IResTableParser for MockResTableParser {
	fn decode(&mut self, _root: &mut RootNode, _input_stream: &mut dyn InputStream) -> JResult<()> {
		Ok(())
	}

	fn decode_files(&self, _root: &mut RootNode) -> ResContainer {
		res_container::text_resource(self.name.clone(), Shared::new(SimpleCodeInfo::new(self.name.clone())).upcast(|a| a as _))
	}

	fn get_res_storage(&self) -> &ResourceStorage {
		&self.storage
	}

	fn get_strings(&self) -> Option<&BinaryXMLStrings> {
		Some(&self.strings)
	}
}

struct MockResTableParserProvider {
	file: JStr,
	parser: Shared<dyn IResTableParser>,
}

impl JavaObject for MockResTableParserProvider {
	fn java_class_name(&self) -> &'static str {
		"jadx.tests.api.IntegrationTest$3"
	}
}

impl IResTableParserProvider for MockResTableParserProvider {
	fn get_parser(&self, _root: &RootNode, res_file: &ResourceFile) -> Option<Shared<dyn IResTableParser>> {
		if res_file.get_original_name() == &self.file {
			return Some(self.parser.clone());
		}
		None
	}
}

fn enum_by_name<T: JavaEnum + Copy>(name: &str, n: impl Fn(T) -> &'static str) -> T {
	*T::VALUES.iter().find(|v| n(**v) == name).unwrap_or_else(|| panic!("--test-args: bad enum value {name}"))
}

fn opt(s: &str) -> Option<JStr> {
	if s == "null" { None } else { Some(JStr::from(s)) }
}

/// `[kind, refType, declCls, shortId, codeRefType, index, (style, comment) | newName]`
fn build_code_data(entries: &[Vec<String>], cd: &mut JadxCodeData) {
	let mut comments: Vec<Shared<dyn ICodeComment>> = Vec::new();
	let mut renames: Vec<Shared<dyn ICodeRename>> = Vec::new();
	for e in entries {
		let f = |i: usize| e.get(i).map(String::as_str).unwrap_or("null");
		let node_ref = JadxNodeRef::new_ref_type_string_string(
			enum_by_name::<RefType>(f(1), RefType::name),
			JStr::from(f(2)),
			opt(f(3)),
		);
		let code_ref: Option<Box<dyn IJavaCodeRef>> = if f(4) == "null" {
			None
		} else {
			let t = enum_by_name::<CodeRefType>(f(4), CodeRefType::name);
			Some(Box::new(JadxCodeRef::new_code_ref_type_int(t, f(5).parse().expect("bad code ref index"))))
		};
		match f(0) {
			"comment" => {
				let style = CommentStyle::value_of(&JStr::from(f(6))).expect("bad comment style");
				let c = JadxCodeComment::new_i_java_node_ref_i_java_code_ref_string_comment_style(
					Box::new(node_ref),
					code_ref,
					JStr::from(f(7)),
					style,
				);
				comments.push(Shared::new(c).upcast(|a| a as _));
			}
			_ => {
				let r = JadxCodeRename::new_i_java_node_ref_i_java_code_ref_string(Box::new(node_ref), code_ref, JStr::from(f(6)));
				renames.push(Shared::new(r).upcast(|a| a as _));
			}
		}
	}
	cd.set_comments(JList::from(comments));
	cd.set_renames(JList::from(renames));
}

/// Test-mode replacement of `JadxCLI.execute(args, argsMod)`: same arg processing and save, plus
/// the bridge extras (see the module doc). Returns the process exit code.
pub fn run(args: &[JStr], spec: &TestSpec) -> i32 {
	let r: Result<i32, JavaThrowable> = java_try(|| {
		let mut config_adapter = JadxConfigAdapter::new_class_string(PhantomData::<JadxCLIArgs>, JStr::from("cli"));
		let Some(cli_args) = jadx_cli_args::process_args_string_arr_t_jadx_config_adapter(
			args,
			Shared::new(JadxCLIArgs::new()),
			Some(&mut config_adapter),
		) else {
			return Ok(0);
		};
		let mut jadx_args: JadxArgs = cli_args.get_ref().to_jadx_args();
		let added = Arc::new(Mutex::new(Vec::new()));
		let cache = RecordingCodeCache { inner: InMemoryCodeCache::new(), added: added.clone() };
		jadx_args.set_code_cache(Shared::new(cache).upcast(|a| a as _));
		// no EmptyUsageInfoCache (JadxCLI sets one): IntegrationTest keeps the JadxArgs default
		// InMemoryUsageInfoCache, needed by ClassNode.reloadCode() (restoreUsageData)
		jadx_args.set_plugin_loader(Shared::new(JadxBasePluginLoader::new()).upcast(|a| a as _));
		jadx_args.set_files_getter(Shared::new(JadxFilesGetter::instance()).upcast(|a| a as _));
		// Java JadxArgs default (IntegrationTest keeps it), also needed for the metadata dump
		jadx_args.set_code_writer_provider(Box::new(|a: &JadxArgs| -> Shared<dyn ICodeWriter> {
			Shared::new(AnnotatedCodeWriter::new(a)).upcast(|w| w as _)
		}));
		jadx_app_common::apply_env_vars(&mut jadx_args);
		apply(&spec.fields, &mut jadx_args);
		let code_data: Option<Shared<JadxCodeData>> = spec.code_data.as_ref().map(|entries| {
			let mut cd = JadxCodeData::new();
			build_code_data(entries, &mut cd);
			Shared::new(cd)
		});
		if let Some(cd) = &code_data {
			jadx_args.set_code_data(Some(cd.clone().upcast(|a| a as _)));
		}
		let out_dir: PathBuf = jadx_args.get_out_dir().expect("--test-args: no output dir").to_path();
		let mut res_file: Option<JStr> = None;
		if !spec.res_map.is_empty() {
			let path = out_dir.join("test-res-table");
			std::fs::create_dir_all(&out_dir).expect("mkdir");
			std::fs::write(&path, "test-res-table").expect("write mock res table");
			let f = File::new(&JStr::from(path.to_string_lossy().as_ref()));
			res_file = Some(f.get_absolute_path());
			jadx_args.get_input_files_mut().add(f);
		}
		let security = jadx_args.get_security();
		let jadx = JadxDecompiler::new_jadx_args(jadx_args);
		if let Some(file) = &res_file {
			let mut storage = ResourceStorage::new(security);
			for (id, name) in &spec.res_map {
				// Java `name.split("\\.")` (trailing empty strings removed), then parts[0], parts[1]
				let mut parts: Vec<&str> = name.split('.').collect();
				while parts.len() > 1 && parts.last() == Some(&"") {
					parts.pop();
				}
				let (t, n) = (parts[0], *parts.get(1).expect("res name without '.'"));
				storage.add(Shared::new(ResourceEntry::new(*id, JStr::from(""), JStr::from(t), JStr::from(n), JStr::from(""))));
			}
			let loader = MockResLoader { decompiler: jadx.clone(), file: file.clone() };
			jadx.get().add_custom_resources_loader(Shared::new(loader).upcast(|a| a as _));
			let parser = MockResTableParser { name: JStr::from("test-res-table"), storage, strings: BinaryXMLStrings::new() };
			let provider = MockResTableParserProvider { file: file.clone(), parser: Shared::new(parser).upcast(|a| a as _) };
			jadx.get().get_resources_loader_mut().add_res_table_parser_provider(Shared::new(provider).upcast(|a| a as _));
		}
		let r: Result<i32, JavaThrowable> = java_try(|| {
			jadx.get().load();
			// Java JadxCLI.checkForErrors
			if jadx.get_ref().get_root().get_classes().is_empty() {
				if jadx.get_ref().get_args().is_skip_resources() {
					tracing::error!("Load failed! No classes for decompile!");
					return Ok(2);
				}
				if !jadx.get_ref().get_args().is_skip_sources() {
					tracing::warn!("No classes to decompile; decoding resources only");
					jadx.get_ref().get_args_mut().set_skip_sources(true);
				}
			}
			let load_errors_count: i32 = jadx.get_ref().get_errors_count();
			if load_errors_count > 0 {
				tracing::error!("Loading finished with errors! Count: {}", load_errors_count);
				// continue processing
			}
			if !spec.no_save {
				JadxDecompiler::save(&jadx);
			}
			if let Some(dir) = &spec.meta_dir {
				let dir = PathBuf::from(dir);
				std::fs::create_dir_all(&dir).expect("mkdir meta");
				let entries: Vec<(JStr, Shared<dyn ICodeInfo>)> = std::mem::take(&mut *added.lock().unwrap());
				let d = jadx.get_ref();
				for (name, code) in entries {
					std::fs::write(dir.join(format!("{name}.meta")), dump_meta(d.get_root(), &code)).expect("write meta");
				}
			}
			run_steps(&jadx, &spec.steps, code_data.as_ref(), &out_dir.join("steps"));
			if let Some(dir) = &spec.smali_dir {
				let dir = PathBuf::from(dir);
				std::fs::create_dir_all(&dir).expect("mkdir smali");
				let mut d = jadx.get();
				let root = d.get_root_mut();
				let classes: Vec<ClassId> =
					root.get_classes().iter().copied().filter(|c| !ClassNode::is_inner(root, *c)).collect();
				for cls in classes {
					let name = ClassNode::get_raw_name(root, cls).to_string();
					let smali = ClassNode::get_disassembled_code(root, cls).to_string();
					std::fs::write(dir.join(format!("{name}.smali")), smali).expect("write smali");
				}
			}
			let errors_count: i32 = jadx.get_ref().get_errors_count();
			if errors_count != 0 {
				jadx.get_ref().print_errors_report();
				tracing::error!("finished with errors, count: {}", errors_count);
				return Ok(3);
			}
			Ok(0)
		});
		jadx.get().close();
		match r {
			Ok(v) => Ok(v),
			Err(e) => throw(e),
		}
	});
	match r {
		Ok(v) => v,
		Err(e) => {
			tracing::error!("Process error:\n{}", e);
			1
		}
	}
}

fn resolve_cls(root: &RootNode, raw: &str) -> ClassId {
	root.resolve_raw_class(&JStr::from(raw)).unwrap_or_else(|| panic!("--test-args: class not found: {raw}"))
}

fn run_steps(jadx: &Shared<JadxDecompiler>, steps: &[Step], code_data: Option<&Shared<JadxCodeData>>, out: &Path) {
	for step in steps {
		let mut d = jadx.get();
		let write = |root: &RootNode, n: &str, code: &Shared<dyn ICodeInfo>| {
			std::fs::create_dir_all(out).expect("mkdir steps");
			std::fs::write(out.join(format!("{n}.java")), code.get_ref().get_code_str().to_string()).expect("write step code");
			std::fs::write(out.join(format!("{n}.meta")), dump_meta(root, code)).expect("write step meta");
		};
		match step {
			Step::CodeData(entries) => {
				let cd = code_data.expect("--test-args: codeData step without initial codeData");
				build_code_data(entries, &mut cd.get());
				d.reload_code_data();
			}
			Step::AliasCls(cls, name) => {
				let root = d.get_root_mut();
				let id = resolve_cls(root, cls);
				let info = ClassNode::get_class_info(root, id);
				ClassInfo::change_short_name(root, info, Some(&JStr::from(name.as_str())));
			}
			Step::AliasMth(cls, short_id, name) => {
				let root = d.get_root_mut();
				let id = resolve_cls(root, cls);
				let mth = ClassNode::search_method_by_short_id(root, id, &JStr::from(short_id.as_str()))
					.unwrap_or_else(|| panic!("--test-args: method not found: {cls}.{short_id}"));
				let info = MethodNode::get_method_info(root, mth);
				MethodInfo::set_alias(root, info, JStr::from(name.as_str()));
			}
			Step::AliasFld(cls, short_id, name) => {
				let root = d.get_root_mut();
				let id = resolve_cls(root, cls);
				let fld = ClassNode::search_field_by_short_id(root, id, &JStr::from(short_id.as_str()))
					.unwrap_or_else(|| panic!("--test-args: field not found: {cls}.{short_id}"));
				let info = FieldNode::get_field_info(root, fld);
				FieldInfo::set_alias(root, info, JStr::from(name.as_str()));
			}
			Step::NotInner(cls) => {
				let root = d.get_root_mut();
				let id = resolve_cls(root, cls);
				ClassNode::not_inner(root, id);
			}
			Step::Reload(cls, n) => {
				let root = d.get_root_mut();
				let id = resolve_cls(root, cls);
				let code = root.with_class_unit(id, |cx| ClassNode::reload_code(cx, id));
				write(root, n, &code);
			}
			Step::Decompile(cls, n, dont_unload) => {
				let root = d.get_root_mut();
				let id = resolve_cls(root, cls);
				// Java IntegrationTest.decompileAndCheck: 'cls.add(AFlag.DONT_UNLOAD_CLASS)' before decompile
				if *dont_unload {
					root.arenas.classes[id].add_a_flag(AFlag::DONT_UNLOAD_CLASS);
				}
				let code = root.with_class_unit(id, |cx| ClassNode::decompile(cx, id));
				write(root, n, &code);
			}
		}
	}
}

fn esc(s: &str) -> String {
	s.replace('\\', "\\\\").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t")
}

fn mth_desc(root: &RootNode, mth: MethodId) -> String {
	let cls = MethodNode::get_parent_class(root, mth);
	let info = MethodNode::get_method_info(root, mth);
	format!("{}\t{}", esc(&ClassNode::get_raw_name(root, cls).to_string()), esc(&MethodInfo::get_short_id(root, info).to_string()))
}

fn node_desc(root: &RootNode, node: &CodeNodeRef) -> String {
	match node {
		CodeNodeRef::Class(id) => format!("CLS\t{}", esc(&ClassNode::get_raw_name(root, *id).to_string())),
		CodeNodeRef::Method(id) => format!("MTH\t{}", mth_desc(root, *id)),
		CodeNodeRef::Field(id) => {
			let cls = FieldNode::get_parent_class(root, *id);
			let info = FieldNode::get_field_info(root, *id);
			format!(
				"FLD\t{}\t{}",
				esc(&ClassNode::get_raw_name(root, cls).to_string()),
				esc(&FieldInfo::get_short_id(root, info).to_string())
			)
		}
		CodeNodeRef::Pkg(id) => format!("PKG\t{}", esc(&root.arenas.packages[*id].get_pkg_info().get_full_name().to_string())),
		CodeNodeRef::Var(v) => var_desc(root, v),
	}
}

fn var_desc(root: &RootNode, v: &VarNodeData) -> String {
	format!(
		"VAR\t{}\t{}\t{}\t{}\t{}\t{}",
		mth_desc(root, v.get_mth()),
		v.get_reg(),
		v.get_ssa(),
		v.get_type().map(|t| esc(&t.to_jstring().to_string())).unwrap_or_else(|| "null".to_string()),
		v.get_name().map(|n| esc(&n.to_string())).unwrap_or_else(|| "null".to_string()),
		v.get_def_position()
	)
}

/// Text form of an `ICodeInfo`'s metadata, read back by the Java bridge (`JadxRsBridge.readMeta`):
/// `L <line> <source line>` per line mapping entry, `A <pos> <annotation>` per annotation, where
/// annotation is `CLS raw | MTH cls shortId | FLD cls shortId | PKG name |
/// VAR cls mthShortId reg ssa type name defPos | DECL <node> | VREF refPos | OFF offset | END |
/// UNK javaClass`.
fn dump_meta(root: &RootNode, code: &Shared<dyn ICodeInfo>) -> String {
	let md = code.get_ref().get_code_metadata();
	let md = md.get_ref();
	let mut out = String::new();
	// map iteration order kept (the Java side rebuilds it as a LinkedHashMap)
	for (k, v) in md.get_line_mapping().iter() {
		out.push_str(&format!("L\t{k}\t{v}\n"));
	}
	for (pos, ann) in md.get_as_map().iter() {
		let desc = if let Some(d) = ann.downcast::<NodeDeclareRef>(|a| a as &dyn Any) {
			format!("DECL\t{}", node_desc(root, d.get_ref().get_node()))
		} else if let Some(n) = ann.downcast::<CodeNodeRef>(|a| a as &dyn Any) {
			node_desc(root, &n.get_ref())
		} else if let Some(v) = ann.downcast::<VarNodeData>(|a| a as &dyn Any) {
			var_desc(root, &v.get_ref())
		} else if let Some(r) = ann.downcast::<VarRef>(|a| a as &dyn Any) {
			format!("VREF\t{}", r.get_ref().get_ref_pos())
		} else if let Some(o) = ann.downcast::<InsnCodeOffset>(|a| a as &dyn Any) {
			format!("OFF\t{}", o.get_ref().get_offset())
		} else if ann.get_ref().get_ann_type() == AnnType::END {
			"END".to_string()
		} else {
			format!("UNK\t{}", ann.get_ref().java_class_name())
		};
		out.push_str(&format!("A\t{pos}\t{desc}\n"));
	}
	out
}
