// Ported from jadx-core/src/main/java/jadx/api/JadxArgs.java

// Java `java.nio.file.Path` maps to `PathBuf` (same mapping as `IJadxFilesGetter`); its
// `toString()` is `crate::java::nio::file::JPath::to_jstring`.

use std::path::PathBuf;
use std::sync::LazyLock;

use crate::api::args::generated_renames_mapping_file_mode::{self, GeneratedRenamesMappingFileMode};
use crate::api::args::integer_format::IntegerFormat;
use crate::api::args::resource_name_source::ResourceNameSource;
use crate::api::args::use_source_name_as_class_name_alias::{self, UseSourceNameAsClassNameAlias};
use crate::api::args::user_renames_mappings_mode::{self, UserRenamesMappingsMode};
use crate::api::comments_level::CommentsLevel;
use crate::api::data::i_code_data::ICodeData;
use crate::api::decompilation_mode::DecompilationMode;
use crate::api::deobf::i_alias_provider::IAliasProvider;
use crate::api::deobf::i_rename_condition::IRenameCondition;
use crate::api::i_code_cache::ICodeCache;
use crate::api::i_code_writer::ICodeWriter;
use crate::api::impl_::annotated_code_writer::AnnotatedCodeWriter;
use crate::api::impl_::in_memory_code_cache::InMemoryCodeCache;
use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::plugins::data::jadx_plugin_runtime_data::JadxPluginRuntimeData;
use crate::api::plugins::loader::jadx_base_plugin_loader::JadxBasePluginLoader;
use crate::api::plugins::loader::jadx_plugin_loader::JadxPluginLoader;
use crate::api::security::i_jadx_security::IJadxSecurity;
use crate::api::security::impl_::jadx_security::JadxSecurity;
use crate::api::security::jadx_security_flag;
use crate::api::usage::i_usage_info_cache::IUsageInfoCache;
use crate::api::usage::impl_::in_memory_usage_info_cache::InMemoryUsageInfoCache;
use crate::core::deobf::conditions::deobf_whitelist;
use crate::core::deobf::conditions::jadx_rename_conditions;
use crate::core::deobf::deobf_alias_provider::DeobfAliasProvider;
use crate::core::export::export_gradle_type::ExportGradleType;
use crate::core::plugins::files::i_jadx_files_getter::IJadxFilesGetter;
use crate::core::plugins::jadx_plugin_manager::JadxPluginManager;
use crate::core::plugins::files::temp_files_getter::TempFilesGetter;
use crate::core::utils::files::file_utils;
use crate::ir::Shared;
use crate::java::exceptions::{java_try, EXCEPTION};
use crate::java::io::{Closeable, File};
use crate::java::nio::file::JPath;
use crate::java::util::{EnumSet, HashMap, HashSet, JavaEnum};
use crate::java::{JList, JResult, JStr, JStrBuilder};

// Java: `private static final Logger LOG = LoggerFactory.getLogger(JadxArgs.class);`
// -> `tracing` macros.

/// Java `public static final int DEFAULT_THREADS_COUNT = Math.max(1,
/// Runtime.getRuntime().availableProcessors() / 2);`
pub static DEFAULT_THREADS_COUNT: LazyLock<i32> = LazyLock::new(|| {
	let processors: i32 = std::thread::available_parallelism().map(|n| n.get() as i32).unwrap_or(1);
	std::cmp::max(1, processors / 2)
});

/// Java `public static final String DEFAULT_NEW_LINE_STR = System.lineSeparator();`
pub static DEFAULT_NEW_LINE_STR: LazyLock<JStr> =
	LazyLock::new(|| JStr::from(if cfg!(windows) { "\r\n" } else { "\n" }));
/// Java `public static final String DEFAULT_INDENT_STR = "    ";`
pub static DEFAULT_INDENT_STR: LazyLock<JStr> = LazyLock::new(|| JStr::from("    "));

/// Java `public static final String DEFAULT_OUT_DIR = "jadx-output";`
pub static DEFAULT_OUT_DIR: LazyLock<JStr> = LazyLock::new(|| JStr::from("jadx-output"));
/// Java `public static final String DEFAULT_SRC_DIR = "sources";`
pub static DEFAULT_SRC_DIR: LazyLock<JStr> = LazyLock::new(|| JStr::from("sources"));
/// Java `public static final String DEFAULT_RES_DIR = "resources";`
pub static DEFAULT_RES_DIR: LazyLock<JStr> = LazyLock::new(|| JStr::from("resources"));

/// Java `Function<JadxArgs, ICodeWriter>`.
pub type CodeWriterProvider = Box<dyn Fn(&JadxArgs) -> Shared<dyn ICodeWriter>>;

/// Java `Predicate<String>`.
pub type ClassFilter = Box<dyn Fn(&JStr) -> bool>;

/// Java `public enum RenameEnum` (nested in `JadxArgs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RenameEnum {
	CASE,
	VALID,
	PRINTABLE,
}

impl JavaEnum for RenameEnum {
	const VALUES: &'static [Self] = &[RenameEnum::CASE, RenameEnum::VALID, RenameEnum::PRINTABLE];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl RenameEnum {
	/// Java compiler-generated `RenameEnum.valueOf(String)` (`Enum.valueOf`): exact constant-name
	/// lookup, no case folding; a miss throws `IllegalArgumentException` with the JDK message.
	pub fn value_of(name: JStr) -> RenameEnum {
		for &e in <Self as crate::java::util::JavaEnum>::VALUES {
			if name == e.name() {
				return e;
			}
		}
		crate::java::exceptions::throw(crate::java::JavaThrowable::new(
			&crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION,
			format!("No enum constant jadx.api.JadxArgs.RenameEnum.{}", name),
		))
	}

	/// Java `Enum.name()`.
	pub fn name(self) -> &'static str {
		match self {
			RenameEnum::CASE => "CASE",
			RenameEnum::VALID => "VALID",
			RenameEnum::PRINTABLE => "PRINTABLE",
		}
	}

	/// Java `Enum.toString()` (not overridden, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

/// Java `public enum OutputFormatEnum` (nested in `JadxArgs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OutputFormatEnum {
	JAVA,
	JSON,
}

impl JavaEnum for OutputFormatEnum {
	const VALUES: &'static [Self] = &[OutputFormatEnum::JAVA, OutputFormatEnum::JSON];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl OutputFormatEnum {
	/// Java compiler-generated `OutputFormatEnum.valueOf(String)` (`Enum.valueOf`): exact constant-name
	/// lookup, no case folding; a miss throws `IllegalArgumentException` with the JDK message.
	pub fn value_of(name: JStr) -> OutputFormatEnum {
		for &e in <Self as crate::java::util::JavaEnum>::VALUES {
			if name == e.name() {
				return e;
			}
		}
		crate::java::exceptions::throw(crate::java::JavaThrowable::new(
			&crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION,
			format!("No enum constant jadx.api.JadxArgs.OutputFormatEnum.{}", name),
		))
	}

	/// Java `Enum.name()`.
	pub fn name(self) -> &'static str {
		match self {
			OutputFormatEnum::JAVA => "JAVA",
			OutputFormatEnum::JSON => "JSON",
		}
	}

	/// Java `Enum.toString()` (not overridden, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

/// Java `public enum UseKotlinMethodsForVarNames` (nested in `JadxArgs`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum UseKotlinMethodsForVarNames {
	DISABLE,
	APPLY,
	APPLY_AND_HIDE,
}

impl JavaEnum for UseKotlinMethodsForVarNames {
	const VALUES: &'static [Self] = &[
		UseKotlinMethodsForVarNames::DISABLE,
		UseKotlinMethodsForVarNames::APPLY,
		UseKotlinMethodsForVarNames::APPLY_AND_HIDE,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl UseKotlinMethodsForVarNames {
	/// Java compiler-generated `UseKotlinMethodsForVarNames.valueOf(String)` (`Enum.valueOf`): exact constant-name
	/// lookup, no case folding; a miss throws `IllegalArgumentException` with the JDK message.
	pub fn value_of(name: JStr) -> UseKotlinMethodsForVarNames {
		for &e in <Self as crate::java::util::JavaEnum>::VALUES {
			if name == e.name() {
				return e;
			}
		}
		crate::java::exceptions::throw(crate::java::JavaThrowable::new(
			&crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION,
			format!("No enum constant jadx.api.JadxArgs.UseKotlinMethodsForVarNames.{}", name),
		))
	}

	/// Java `Enum.name()`.
	pub fn name(self) -> &'static str {
		match self {
			UseKotlinMethodsForVarNames::DISABLE => "DISABLE",
			UseKotlinMethodsForVarNames::APPLY => "APPLY",
			UseKotlinMethodsForVarNames::APPLY_AND_HIDE => "APPLY_AND_HIDE",
		}
	}

	/// Java `Enum.toString()` (not overridden, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

/// Java `public class JadxArgs implements Closeable`.
///
/// TYPES.tsv: scope `value`, equality `identity`. Interface-typed fields with identity equality and
/// an empty Rust column are `Shared<dyn I>` handles (PORTING.md resolved question 9), including
/// the plugin loader (`load(&mut self)` goes through `Shared::get()`).
///
/// Fields OWNERSHIP.tsv marks nullable only because of the null checks in `close()` (`codeCache`,
/// `usageInfoCache`, `pluginLoader`) stay `Option` as the table says; no Java code stores null in
/// them, so their setters take the value and their getters return it (every Java caller
/// dereferences the result).
pub struct JadxArgs {
	input_files: JList<File>,

	out_dir: Option<File>,
	out_dir_src: Option<File>,
	out_dir_res: Option<File>,

	code_cache: Option<Shared<dyn ICodeCache>>,

	/// Usage data cache. Saves use places of classes, methods and fields between code reloads.
	/// Can be set to `jadx.api.usage.impl.EmptyUsageInfoCache` if code reload not needed.
	usage_info_cache: Option<Shared<dyn IUsageInfoCache>>,

	code_writer_provider: CodeWriterProvider,

	threads_count: i32,

	cfg_output: bool,
	raw_cfg_output: bool,

	show_inconsistent_code: bool,

	use_imports: bool,
	debug_info: bool,
	insert_debug_lines: bool,
	extract_finally: bool,
	inline_anonymous_classes: bool,
	inline_methods: bool,
	allow_inline_kotlin_lambda: bool,
	move_inner_classes: bool,

	skip_resources: bool,
	skip_sources: bool,
	use_headers_for_detect_resource_extensions: bool,

	/// Predicate that allows to filter the classes to be process based on their full name
	class_filter: Option<ClassFilter>,

	/// Save dependencies for classes accepted by `classFilter`
	include_dependencies: bool,

	/// Java initializer `= null`. OWNERSHIP.tsv says non-null `Path`, but the field initializer is
	/// an explicit null that stays unless a caller sets it, so it is `Option`.
	user_renames_mappings_path: Option<PathBuf>,
	user_renames_mappings_mode: UserRenamesMappingsMode,

	deobfuscation_on: bool,
	use_source_name_as_class_name_alias: UseSourceNameAsClassNameAlias,
	source_name_repeat_limit: i32,

	/// Java initializer `= null` (see `user_renames_mappings_path`).
	generated_renames_mapping_file: Option<File>,
	generated_renames_mapping_file_mode: GeneratedRenamesMappingFileMode,
	resource_name_source: ResourceNameSource,

	deobfuscation_min_length: i32,
	deobfuscation_max_length: i32,

	/// List of classes and packages (ends with '.*') to exclude from deobfuscation
	deobfuscation_whitelist: JList<JStr>,

	/// Nodes alias provider for deobfuscator and rename visitor
	alias_provider: Shared<dyn IAliasProvider>,

	/// Condition to rename node in deobfuscator
	rename_condition: Shared<dyn IRenameCondition>,

	escape_unicode: bool,
	replace_consts: bool,
	respect_bytecode_acc_modifiers: bool,
	export_gradle_type: Option<ExportGradleType>,

	restore_switch_over_string: bool,

	skip_xml_pretty_print: bool,

	fs_case_sensitive: bool,

	rename_flags: EnumSet<RenameEnum>,

	output_format: OutputFormatEnum,

	decompilation_mode: DecompilationMode,

	code_data: Option<Shared<dyn ICodeData>>,

	code_new_line_str: JStr,

	code_indent_str: JStr,

	comments_level: CommentsLevel,

	integer_format: IntegerFormat,

	/// Maximum updates allowed total in method per one instruction.
	/// Should be more or equal 1, default value is 10.
	type_updates_limit_count: i32,

	use_dx_input: bool,

	use_kotlin_methods_for_var_names: UseKotlinMethodsForVarNames,

	/// Additional files structure info.
	/// Defaults to tmp dirs.
	files_getter: Shared<dyn IJadxFilesGetter>,

	/// Additional data validation and security checks
	security: Shared<dyn IJadxSecurity>,

	/// Don't save files (can be using for performance testing)
	skip_files_save: bool,

	/// Run additional expensive checks to verify internal invariants and info integrity
	run_debug_checks: bool,

	/// Passes to exclude from processing.
	disabled_passes: JList<JStr>,

	plugin_options: HashMap<JStr, JStr>,

	disabled_plugins: HashSet<JStr>,

	plugin_loader: Option<Shared<dyn JadxPluginLoader>>,

	load_jadx_cls_set_file: bool,
}

impl JadxArgs {
	/// Java `public JadxArgs()`: use default options (all field initializers).
	pub fn new() -> JadxArgs {
		JadxArgs {
			input_files: JList::with_capacity(1),
			out_dir: None,
			out_dir_src: None,
			out_dir_res: None,
			code_cache: Some(Shared::new(InMemoryCodeCache::new()).upcast(|a| a as _)),
			usage_info_cache: Some(Shared::new(InMemoryUsageInfoCache::new()).upcast(|a| a as _)),
			// JAVA: AnnotatedCodeWriter::new
			code_writer_provider: Box::new(|args: &JadxArgs| -> Shared<dyn ICodeWriter> {
				Shared::new(AnnotatedCodeWriter::new(args)).upcast(|a| a as _)
			}),
			threads_count: *DEFAULT_THREADS_COUNT,
			cfg_output: false,
			raw_cfg_output: false,
			show_inconsistent_code: false,
			use_imports: true,
			debug_info: true,
			insert_debug_lines: false,
			extract_finally: true,
			inline_anonymous_classes: true,
			inline_methods: true,
			allow_inline_kotlin_lambda: true,
			move_inner_classes: true,
			skip_resources: false,
			skip_sources: false,
			use_headers_for_detect_resource_extensions: false,
			class_filter: None,
			include_dependencies: false,
			user_renames_mappings_path: None,
			user_renames_mappings_mode: user_renames_mappings_mode::get_default(),
			deobfuscation_on: false,
			use_source_name_as_class_name_alias: use_source_name_as_class_name_alias::get_default(),
			source_name_repeat_limit: 10,
			generated_renames_mapping_file: None,
			generated_renames_mapping_file_mode: generated_renames_mapping_file_mode::get_default(),
			resource_name_source: ResourceNameSource::AUTO,
			deobfuscation_min_length: 0,
			deobfuscation_max_length: i32::MAX,
			// JAVA: `= DeobfWhitelist.DEFAULT_LIST` aliases the static list; no code mutates it
			// (it is a fixed-size `Arrays.asList`), so a copy is observably the same.
			deobfuscation_whitelist: deobf_whitelist::DEFAULT_LIST.clone(),
			alias_provider: Shared::new(DeobfAliasProvider::new()).upcast(|a| a as _),
			rename_condition: jadx_rename_conditions::build_default(),
			escape_unicode: false,
			replace_consts: true,
			respect_bytecode_acc_modifiers: false,
			export_gradle_type: None,
			restore_switch_over_string: true,
			skip_xml_pretty_print: false,
			fs_case_sensitive: false,
			rename_flags: {
				// JAVA: EnumSet.allOf(RenameEnum.class)
				let mut set = EnumSet::none_of();
				for flag in RenameEnum::VALUES {
					set.add(*flag);
				}
				set
			},
			output_format: OutputFormatEnum::JAVA,
			decompilation_mode: DecompilationMode::AUTO,
			code_data: None,
			code_new_line_str: DEFAULT_NEW_LINE_STR.clone(),
			code_indent_str: DEFAULT_INDENT_STR.clone(),
			comments_level: CommentsLevel::INFO,
			integer_format: IntegerFormat::AUTO,
			type_updates_limit_count: 10,
			use_dx_input: false,
			use_kotlin_methods_for_var_names: UseKotlinMethodsForVarNames::APPLY,
			// JAVA: TempFilesGetter.INSTANCE (PORTING.md rule 5: `instance()`)
			files_getter: Shared::new(TempFilesGetter::instance()).upcast(|a| a as _),
			security: Shared::new(JadxSecurity::new_set(jadx_security_flag::all())).upcast(|a| a as _),
			skip_files_save: false,
			run_debug_checks: false,
			disabled_passes: JList::new(),
			plugin_options: HashMap::new(),
			disabled_plugins: HashSet::new(),
			plugin_loader: Some(Shared::new(JadxBasePluginLoader::new()).upcast(|a| a as _)),
			load_jadx_cls_set_file: true,
		}
	}

	pub fn set_root_dir(&mut self, root_dir: File) {
		self.set_out_dir(Some(root_dir.clone()));
		self.set_out_dir_src(Some(File::new_file_string(&root_dir, &DEFAULT_SRC_DIR)));
		self.set_out_dir_res(Some(File::new_file_string(&root_dir, &DEFAULT_RES_DIR)));
	}

	/// Java `@Override public void close()`.
	pub fn close(&mut self) {
		let r: JResult<()> = java_try(|| {
			if let Some(code_cache) = &self.code_cache {
				code_cache.get().close()?;
			}
			if let Some(usage_info_cache) = &self.usage_info_cache {
				usage_info_cache.get().close()?;
			}
			if let Some(plugin_loader) = &self.plugin_loader {
				plugin_loader.get().close()?;
			}
			Ok(())
		});
		match r {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				tracing::error!("Failed to close JadxArgs\n{}", e);
			}
			Err(e) => {
				let _: JResult<()> = e.rethrow();
			}
		}
	}

	pub fn get_input_files(&self) -> &JList<File> {
		&self.input_files
	}

	/// `_mut` twin of `getInputFiles()`: Java callers mutate the returned live list.
	pub fn get_input_files_mut(&mut self) -> &mut JList<File> {
		&mut self.input_files
	}

	pub fn add_input_file(&mut self, input_file: File) {
		self.input_files.add(input_file);
	}

	pub fn set_input_file(&mut self, input_file: File) {
		self.add_input_file(input_file);
	}

	pub fn set_input_files(&mut self, input_files: JList<File>) {
		self.input_files = input_files;
	}

	pub fn get_out_dir(&self) -> Option<&File> {
		self.out_dir.as_ref()
	}

	pub fn set_out_dir(&mut self, out_dir: Option<File>) {
		self.out_dir = out_dir;
	}

	pub fn get_out_dir_src(&self) -> Option<&File> {
		self.out_dir_src.as_ref()
	}

	pub fn set_out_dir_src(&mut self, out_dir_src: Option<File>) {
		self.out_dir_src = out_dir_src;
	}

	pub fn get_out_dir_res(&self) -> Option<&File> {
		self.out_dir_res.as_ref()
	}

	pub fn set_out_dir_res(&mut self, out_dir_res: Option<File>) {
		self.out_dir_res = out_dir_res;
	}

	pub fn get_threads_count(&self) -> i32 {
		self.threads_count
	}

	pub fn set_threads_count(&mut self, threads_count: i32) {
		self.threads_count = std::cmp::max(1, threads_count); // make sure threadsCount >= 1
	}

	pub fn is_cfg_output(&self) -> bool {
		self.cfg_output
	}

	pub fn set_cfg_output(&mut self, cfg_output: bool) {
		self.cfg_output = cfg_output;
	}

	pub fn is_raw_cfg_output(&self) -> bool {
		self.raw_cfg_output
	}

	pub fn set_raw_cfg_output(&mut self, raw_cfg_output: bool) {
		self.raw_cfg_output = raw_cfg_output;
	}

	pub fn is_fallback_mode(&self) -> bool {
		self.decompilation_mode == DecompilationMode::FALLBACK
	}

	/// Deprecated: use 'decompilation mode' property
	#[deprecated]
	pub fn set_fallback_mode(&mut self, fallback_mode: bool) {
		if fallback_mode {
			self.decompilation_mode = DecompilationMode::FALLBACK;
		}
	}

	pub fn is_show_inconsistent_code(&self) -> bool {
		self.show_inconsistent_code
	}

	pub fn set_show_inconsistent_code(&mut self, show_inconsistent_code: bool) {
		self.show_inconsistent_code = show_inconsistent_code;
	}

	pub fn is_use_imports(&self) -> bool {
		self.use_imports
	}

	pub fn set_use_imports(&mut self, use_imports: bool) {
		self.use_imports = use_imports;
	}

	pub fn is_debug_info(&self) -> bool {
		self.debug_info
	}

	pub fn set_debug_info(&mut self, debug_info: bool) {
		self.debug_info = debug_info;
	}

	pub fn is_insert_debug_lines(&self) -> bool {
		self.insert_debug_lines
	}

	pub fn set_insert_debug_lines(&mut self, insert_debug_lines: bool) {
		self.insert_debug_lines = insert_debug_lines;
	}

	pub fn is_inline_anonymous_classes(&self) -> bool {
		self.inline_anonymous_classes
	}

	pub fn set_inline_anonymous_classes(&mut self, inline_anonymous_classes: bool) {
		self.inline_anonymous_classes = inline_anonymous_classes;
	}

	pub fn is_inline_methods(&self) -> bool {
		self.inline_methods
	}

	pub fn set_inline_methods(&mut self, inline_methods: bool) {
		self.inline_methods = inline_methods;
	}

	pub fn is_allow_inline_kotlin_lambda(&self) -> bool {
		self.allow_inline_kotlin_lambda
	}

	pub fn set_allow_inline_kotlin_lambda(&mut self, allow_inline_kotlin_lambda: bool) {
		self.allow_inline_kotlin_lambda = allow_inline_kotlin_lambda;
	}

	pub fn is_move_inner_classes(&self) -> bool {
		self.move_inner_classes
	}

	pub fn set_move_inner_classes(&mut self, move_inner_classes: bool) {
		self.move_inner_classes = move_inner_classes;
	}

	pub fn is_extract_finally(&self) -> bool {
		self.extract_finally
	}

	pub fn set_extract_finally(&mut self, extract_finally: bool) {
		self.extract_finally = extract_finally;
	}

	pub fn is_skip_resources(&self) -> bool {
		self.skip_resources
	}

	pub fn set_skip_resources(&mut self, skip_resources: bool) {
		self.skip_resources = skip_resources;
	}

	pub fn is_skip_sources(&self) -> bool {
		self.skip_sources
	}

	pub fn set_skip_sources(&mut self, skip_sources: bool) {
		self.skip_sources = skip_sources;
	}

	pub fn set_include_dependencies(&mut self, include_dependencies: bool) {
		self.include_dependencies = include_dependencies;
	}

	pub fn is_include_dependencies(&self) -> bool {
		self.include_dependencies
	}

	pub fn get_class_filter(&self) -> Option<&dyn Fn(&JStr) -> bool> {
		self.class_filter.as_deref()
	}

	pub fn set_class_filter(&mut self, class_filter: Option<ClassFilter>) {
		self.class_filter = class_filter;
	}

	pub fn get_user_renames_mappings_path(&self) -> Option<&PathBuf> {
		self.user_renames_mappings_path.as_ref()
	}

	pub fn set_user_renames_mappings_path(&mut self, path: Option<PathBuf>) {
		self.user_renames_mappings_path = path;
	}

	pub fn get_user_renames_mappings_mode(&self) -> UserRenamesMappingsMode {
		self.user_renames_mappings_mode
	}

	pub fn set_user_renames_mappings_mode(&mut self, mode: UserRenamesMappingsMode) {
		self.user_renames_mappings_mode = mode;
	}

	pub fn is_deobfuscation_on(&self) -> bool {
		self.deobfuscation_on
	}

	pub fn set_deobfuscation_on(&mut self, deobfuscation_on: bool) {
		self.deobfuscation_on = deobfuscation_on;
	}

	pub fn is_deobfuscation_force_save(&self) -> bool {
		self.generated_renames_mapping_file_mode == GeneratedRenamesMappingFileMode::OVERWRITE
	}

	pub fn set_deobfuscation_force_save(&mut self, deobfuscation_force_save: bool) {
		if deobfuscation_force_save {
			self.generated_renames_mapping_file_mode = GeneratedRenamesMappingFileMode::OVERWRITE;
		}
	}

	pub fn get_generated_renames_mapping_file_mode(&self) -> GeneratedRenamesMappingFileMode {
		self.generated_renames_mapping_file_mode
	}

	pub fn set_generated_renames_mapping_file_mode(&mut self, mode: GeneratedRenamesMappingFileMode) {
		self.generated_renames_mapping_file_mode = mode;
	}

	pub fn get_use_source_name_as_class_name_alias(&self) -> UseSourceNameAsClassNameAlias {
		self.use_source_name_as_class_name_alias
	}

	pub fn set_use_source_name_as_class_name_alias(
		&mut self,
		use_source_name_as_class_name_alias: UseSourceNameAsClassNameAlias,
	) {
		self.use_source_name_as_class_name_alias = use_source_name_as_class_name_alias;
	}

	pub fn get_source_name_repeat_limit(&self) -> i32 {
		self.source_name_repeat_limit
	}

	pub fn set_source_name_repeat_limit(&mut self, source_name_repeat_limit: i32) {
		self.source_name_repeat_limit = source_name_repeat_limit;
	}

	/// @deprecated Use `get_use_source_name_as_class_name_alias()` instead.
	#[deprecated]
	pub fn is_use_source_name_as_class_alias(&self) -> bool {
		self.get_use_source_name_as_class_name_alias().to_boolean()
	}

	/// @deprecated Use `set_use_source_name_as_class_name_alias(UseSourceNameAsClassNameAlias)`
	/// instead.
	#[deprecated]
	pub fn set_use_source_name_as_class_alias(&mut self, use_source_name_as_class_alias: bool) {
		let use_source_name_as_class_name_alias = use_source_name_as_class_name_alias::create(use_source_name_as_class_alias);
		self.set_use_source_name_as_class_name_alias(use_source_name_as_class_name_alias);
	}

	pub fn get_deobfuscation_min_length(&self) -> i32 {
		self.deobfuscation_min_length
	}

	pub fn set_deobfuscation_min_length(&mut self, deobfuscation_min_length: i32) {
		self.deobfuscation_min_length = deobfuscation_min_length;
	}

	pub fn get_deobfuscation_max_length(&self) -> i32 {
		self.deobfuscation_max_length
	}

	pub fn set_deobfuscation_max_length(&mut self, deobfuscation_max_length: i32) {
		self.deobfuscation_max_length = deobfuscation_max_length;
	}

	pub fn get_deobfuscation_whitelist(&self) -> &JList<JStr> {
		&self.deobfuscation_whitelist
	}

	pub fn set_deobfuscation_whitelist(&mut self, deobfuscation_whitelist: JList<JStr>) {
		self.deobfuscation_whitelist = deobfuscation_whitelist;
	}

	pub fn get_generated_renames_mapping_file(&self) -> Option<&File> {
		self.generated_renames_mapping_file.as_ref()
	}

	pub fn set_generated_renames_mapping_file(&mut self, file: Option<File>) {
		self.generated_renames_mapping_file = file;
	}

	pub fn get_resource_name_source(&self) -> ResourceNameSource {
		self.resource_name_source
	}

	pub fn set_resource_name_source(&mut self, resource_name_source: ResourceNameSource) {
		self.resource_name_source = resource_name_source;
	}

	pub fn get_alias_provider(&self) -> Shared<dyn IAliasProvider> {
		self.alias_provider.clone()
	}

	pub fn set_alias_provider(&mut self, alias_provider: Shared<dyn IAliasProvider>) {
		self.alias_provider = alias_provider;
	}

	pub fn get_rename_condition(&self) -> Shared<dyn IRenameCondition> {
		self.rename_condition.clone()
	}

	pub fn set_rename_condition(&mut self, rename_condition: Shared<dyn IRenameCondition>) {
		self.rename_condition = rename_condition;
	}

	pub fn is_escape_unicode(&self) -> bool {
		self.escape_unicode
	}

	pub fn set_escape_unicode(&mut self, escape_unicode: bool) {
		self.escape_unicode = escape_unicode;
	}

	pub fn is_replace_consts(&self) -> bool {
		self.replace_consts
	}

	pub fn set_replace_consts(&mut self, replace_consts: bool) {
		self.replace_consts = replace_consts;
	}

	pub fn is_respect_bytecode_acc_modifiers(&self) -> bool {
		self.respect_bytecode_acc_modifiers
	}

	pub fn set_respect_bytecode_acc_modifiers(&mut self, respect_bytecode_acc_modifiers: bool) {
		self.respect_bytecode_acc_modifiers = respect_bytecode_acc_modifiers;
	}

	pub fn is_export_as_gradle_project(&self) -> bool {
		self.export_gradle_type.is_some()
	}

	pub fn set_export_as_gradle_project(&mut self, export_as_gradle_project: bool) {
		if export_as_gradle_project {
			if self.export_gradle_type.is_none() {
				self.export_gradle_type = Some(ExportGradleType::AUTO);
			}
		} else {
			self.export_gradle_type = None;
		}
	}

	pub fn get_export_gradle_type(&self) -> Option<ExportGradleType> {
		self.export_gradle_type
	}

	pub fn set_export_gradle_type(&mut self, export_gradle_type: Option<ExportGradleType>) {
		self.export_gradle_type = export_gradle_type;
	}

	pub fn is_restore_switch_over_string(&self) -> bool {
		self.restore_switch_over_string
	}

	pub fn set_restore_switch_over_string(&mut self, restore_switch_over_string: bool) {
		self.restore_switch_over_string = restore_switch_over_string;
	}

	pub fn is_skip_xml_pretty_print(&self) -> bool {
		self.skip_xml_pretty_print
	}

	pub fn set_skip_xml_pretty_print(&mut self, skip_xml_pretty_print: bool) {
		self.skip_xml_pretty_print = skip_xml_pretty_print;
	}

	pub fn is_fs_case_sensitive(&self) -> bool {
		self.fs_case_sensitive
	}

	pub fn set_fs_case_sensitive(&mut self, fs_case_sensitive: bool) {
		self.fs_case_sensitive = fs_case_sensitive;
	}

	pub fn is_rename_case_sensitive(&self) -> bool {
		self.rename_flags.contains(RenameEnum::CASE)
	}

	pub fn set_rename_case_sensitive(&mut self, rename_case_sensitive: bool) {
		self.update_rename_flag(rename_case_sensitive, RenameEnum::CASE);
	}

	pub fn is_rename_valid(&self) -> bool {
		self.rename_flags.contains(RenameEnum::VALID)
	}

	pub fn set_rename_valid(&mut self, rename_valid: bool) {
		self.update_rename_flag(rename_valid, RenameEnum::VALID);
	}

	pub fn is_rename_printable(&self) -> bool {
		self.rename_flags.contains(RenameEnum::PRINTABLE)
	}

	pub fn set_rename_printable(&mut self, rename_printable: bool) {
		self.update_rename_flag(rename_printable, RenameEnum::PRINTABLE);
	}

	fn update_rename_flag(&mut self, enabled: bool, flag: RenameEnum) {
		if enabled {
			self.rename_flags.add(flag);
		} else {
			self.rename_flags.remove(flag);
		}
	}

	pub fn set_rename_flags(&mut self, rename_flags: EnumSet<RenameEnum>) {
		self.rename_flags = rename_flags;
	}

	pub fn get_rename_flags(&self) -> &EnumSet<RenameEnum> {
		&self.rename_flags
	}

	pub fn get_output_format(&self) -> OutputFormatEnum {
		self.output_format
	}

	pub fn is_json_output(&self) -> bool {
		self.output_format == OutputFormatEnum::JSON
	}

	pub fn set_output_format(&mut self, output_format: OutputFormatEnum) {
		self.output_format = output_format;
	}

	pub fn get_decompilation_mode(&self) -> DecompilationMode {
		self.decompilation_mode
	}

	pub fn set_decompilation_mode(&mut self, decompilation_mode: DecompilationMode) {
		self.decompilation_mode = decompilation_mode;
	}

	pub fn get_code_cache(&self) -> Shared<dyn ICodeCache> {
		// JAVA: returns the field; never null (no Java code stores null), callers dereference it.
		self.code_cache.clone().expect("NPE: JadxArgs.codeCache is null")
	}

	pub fn set_code_cache(&mut self, code_cache: Shared<dyn ICodeCache>) {
		self.code_cache = Some(code_cache);
	}

	pub fn get_code_writer_provider(&self) -> &dyn Fn(&JadxArgs) -> Shared<dyn ICodeWriter> {
		&*self.code_writer_provider
	}

	pub fn set_code_writer_provider(&mut self, code_writer_provider: CodeWriterProvider) {
		self.code_writer_provider = code_writer_provider;
	}

	pub fn get_usage_info_cache(&self) -> Shared<dyn IUsageInfoCache> {
		// JAVA: returns the field; never null (no Java code stores null), callers dereference it.
		self.usage_info_cache.clone().expect("NPE: JadxArgs.usageInfoCache is null")
	}

	pub fn set_usage_info_cache(&mut self, usage_info_cache: Shared<dyn IUsageInfoCache>) {
		self.usage_info_cache = Some(usage_info_cache);
	}

	pub fn get_code_data(&self) -> Option<Shared<dyn ICodeData>> {
		self.code_data.clone()
	}

	pub fn set_code_data(&mut self, code_data: Option<Shared<dyn ICodeData>>) {
		self.code_data = code_data;
	}

	pub fn get_code_indent_str(&self) -> &JStr {
		&self.code_indent_str
	}

	pub fn set_code_indent_str(&mut self, code_indent_str: JStr) {
		self.code_indent_str = code_indent_str;
	}

	pub fn get_code_new_line_str(&self) -> &JStr {
		&self.code_new_line_str
	}

	pub fn set_code_new_line_str(&mut self, code_new_line_str: JStr) {
		self.code_new_line_str = code_new_line_str;
	}

	pub fn get_comments_level(&self) -> CommentsLevel {
		self.comments_level
	}

	pub fn set_comments_level(&mut self, comments_level: CommentsLevel) {
		self.comments_level = comments_level;
	}

	pub fn get_integer_format(&self) -> IntegerFormat {
		self.integer_format
	}

	pub fn set_integer_format(&mut self, format: IntegerFormat) {
		self.integer_format = format;
	}

	pub fn get_type_updates_limit_count(&self) -> i32 {
		self.type_updates_limit_count
	}

	pub fn set_type_updates_limit_count(&mut self, type_updates_limit_count: i32) {
		self.type_updates_limit_count = std::cmp::max(1, type_updates_limit_count);
	}

	pub fn is_use_dx_input(&self) -> bool {
		self.use_dx_input
	}

	pub fn set_use_dx_input(&mut self, use_dx_input: bool) {
		self.use_dx_input = use_dx_input;
	}

	pub fn get_use_kotlin_methods_for_var_names(&self) -> UseKotlinMethodsForVarNames {
		self.use_kotlin_methods_for_var_names
	}

	pub fn set_use_kotlin_methods_for_var_names(&mut self, use_kotlin_methods_for_var_names: UseKotlinMethodsForVarNames) {
		self.use_kotlin_methods_for_var_names = use_kotlin_methods_for_var_names;
	}

	pub fn get_files_getter(&self) -> Shared<dyn IJadxFilesGetter> {
		self.files_getter.clone()
	}

	pub fn set_files_getter(&mut self, files_getter: Shared<dyn IJadxFilesGetter>) {
		self.files_getter = files_getter;
	}

	pub fn get_security(&self) -> Shared<dyn IJadxSecurity> {
		self.security.clone()
	}

	pub fn set_security(&mut self, security: Shared<dyn IJadxSecurity>) {
		self.security = security;
	}

	pub fn is_skip_files_save(&self) -> bool {
		self.skip_files_save
	}

	pub fn set_skip_files_save(&mut self, skip_files_save: bool) {
		self.skip_files_save = skip_files_save;
	}

	pub fn is_run_debug_checks(&self) -> bool {
		self.run_debug_checks
	}

	pub fn set_run_debug_checks(&mut self, run_debug_checks: bool) {
		self.run_debug_checks = run_debug_checks;
	}

	pub fn get_disabled_passes(&self) -> &JList<JStr> {
		&self.disabled_passes
	}

	/// `_mut` twin of `getDisabledPasses()`: Java callers add to the returned live list.
	pub fn get_disabled_passes_mut(&mut self) -> &mut JList<JStr> {
		&mut self.disabled_passes
	}

	pub fn get_plugin_options(&self) -> &HashMap<JStr, JStr> {
		&self.plugin_options
	}

	/// `_mut` twin of `getPluginOptions()`: Java callers may put into the returned live map.
	pub fn get_plugin_options_mut(&mut self) -> &mut HashMap<JStr, JStr> {
		&mut self.plugin_options
	}

	pub fn set_plugin_options(&mut self, plugin_options: HashMap<JStr, JStr>) {
		self.plugin_options = plugin_options;
	}

	pub fn get_disabled_plugins(&self) -> &HashSet<JStr> {
		&self.disabled_plugins
	}

	pub fn set_disabled_plugins(&mut self, disabled_plugins: HashSet<JStr>) {
		self.disabled_plugins = disabled_plugins;
	}

	pub fn get_plugin_loader(&self) -> Shared<dyn JadxPluginLoader> {
		// JAVA: returns the field; never null (no Java code stores null), callers dereference it.
		self.plugin_loader.clone().expect("NPE: JadxArgs.pluginLoader is null")
	}

	pub fn set_plugin_loader(&mut self, plugin_loader: Shared<dyn JadxPluginLoader>) {
		self.plugin_loader = Some(plugin_loader);
	}

	pub fn is_load_jadx_cls_set_file(&self) -> bool {
		self.load_jadx_cls_set_file
	}

	pub fn set_load_jadx_cls_set_file(&mut self, load_jadx_cls_set_file: bool) {
		self.load_jadx_cls_set_file = load_jadx_cls_set_file;
	}

	pub fn set_use_headers_for_detect_resource_extensions(&mut self, use_headers_for_detect_resource_extensions: bool) {
		self.use_headers_for_detect_resource_extensions = use_headers_for_detect_resource_extensions;
	}

	pub fn is_use_headers_for_detect_resource_extensions(&self) -> bool {
		self.use_headers_for_detect_resource_extensions
	}

	/// Hash of all options that can change result code
	pub fn make_code_args_hash(&self, decompiler: Option<&JadxDecompiler>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("args:");
		sb.append(&self.decompilation_mode.to_jstring());
		append_bool(&mut sb, self.use_imports);
		append_bool(&mut sb, self.show_inconsistent_code);
		append_bool(&mut sb, self.inline_anonymous_classes);
		append_bool(&mut sb, self.inline_methods);
		append_bool(&mut sb, self.move_inner_classes);
		append_bool(&mut sb, self.allow_inline_kotlin_lambda);
		append_bool(&mut sb, self.deobfuscation_on);
		sb.append_str(&self.deobfuscation_min_length.to_string());
		sb.append_str(&self.deobfuscation_max_length.to_string());
		sb.append(&str_list_to_jstring(&self.deobfuscation_whitelist));
		sb.append(&self.use_source_name_as_class_name_alias.to_jstring());
		sb.append_str(&self.source_name_repeat_limit.to_string());
		sb.append(&self.resource_name_source.to_jstring());
		append_bool(&mut sb, self.use_headers_for_detect_resource_extensions);
		sb.append(&self.use_kotlin_methods_for_var_names.to_jstring());
		append_bool(&mut sb, self.insert_debug_lines);
		append_bool(&mut sb, self.extract_finally);
		append_bool(&mut sb, self.debug_info);
		append_bool(&mut sb, self.escape_unicode);
		append_bool(&mut sb, self.replace_consts);
		append_bool(&mut sb, self.restore_switch_over_string);
		append_bool(&mut sb, self.respect_bytecode_acc_modifiers);
		append_bool(&mut sb, self.fs_case_sensitive);
		sb.append(&rename_flags_to_jstring(&self.rename_flags));
		sb.append(&self.comments_level.to_jstring());
		append_bool(&mut sb, self.use_dx_input);
		sb.append(&self.integer_format.to_jstring());
		sb.append_str(&self.type_updates_limit_count.to_string());
		sb.append_str("|");
		sb.append(&build_plugins_hash(decompiler));
		let arg_str: JStr = sb.build();
		file_utils::md5_sum_string(&arg_str)
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("JadxArgs{");
		sb.append_str("inputFiles=");
		sb.append(&file_list_to_jstring(&self.input_files));
		sb.append_str(", outDir=");
		sb.append(&opt_file_to_jstring(self.out_dir.as_ref()));
		sb.append_str(", outDirSrc=");
		sb.append(&opt_file_to_jstring(self.out_dir_src.as_ref()));
		sb.append_str(", outDirRes=");
		sb.append(&opt_file_to_jstring(self.out_dir_res.as_ref()));
		sb.append_str(", threadsCount=");
		sb.append_str(&self.threads_count.to_string());
		sb.append_str(", decompilationMode=");
		sb.append(&self.decompilation_mode.to_jstring());
		sb.append_str(", showInconsistentCode=");
		append_bool(&mut sb, self.show_inconsistent_code);
		sb.append_str(", useImports=");
		append_bool(&mut sb, self.use_imports);
		sb.append_str(", skipResources=");
		append_bool(&mut sb, self.skip_resources);
		sb.append_str(", skipSources=");
		append_bool(&mut sb, self.skip_sources);
		sb.append_str(", includeDependencies=");
		append_bool(&mut sb, self.include_dependencies);
		sb.append_str(", userRenamesMappingsPath=");
		match &self.user_renames_mappings_path {
			// JAVA: Path.toString()
			Some(path) => sb.append(&path.to_jstring()),
			None => sb.append_str("null"),
		};
		sb.append_str(", userRenamesMappingsMode=");
		sb.append(&self.user_renames_mappings_mode.to_jstring());
		sb.append_str(", deobfuscationOn=");
		append_bool(&mut sb, self.deobfuscation_on);
		sb.append_str(", generatedRenamesMappingFile=");
		sb.append(&opt_file_to_jstring(self.generated_renames_mapping_file.as_ref()));
		sb.append_str(", generatedRenamesMappingFileMode=");
		sb.append(&self.generated_renames_mapping_file_mode.to_jstring());
		sb.append_str(", resourceNameSource=");
		sb.append(&self.resource_name_source.to_jstring());
		sb.append_str(", useSourceNameAsClassNameAlias=");
		sb.append(&self.use_source_name_as_class_name_alias.to_jstring());
		sb.append_str(", sourceNameRepeatLimit=");
		sb.append_str(&self.source_name_repeat_limit.to_string());
		sb.append_str(", useKotlinMethodsForVarNames=");
		sb.append(&self.use_kotlin_methods_for_var_names.to_jstring());
		sb.append_str(", insertDebugLines=");
		append_bool(&mut sb, self.insert_debug_lines);
		sb.append_str(", extractFinally=");
		append_bool(&mut sb, self.extract_finally);
		sb.append_str(", deobfuscationMinLength=");
		sb.append_str(&self.deobfuscation_min_length.to_string());
		sb.append_str(", deobfuscationMaxLength=");
		sb.append_str(&self.deobfuscation_max_length.to_string());
		sb.append_str(", deobfuscationWhitelist=");
		sb.append(&str_list_to_jstring(&self.deobfuscation_whitelist));
		sb.append_str(", escapeUnicode=");
		append_bool(&mut sb, self.escape_unicode);
		sb.append_str(", replaceConsts=");
		append_bool(&mut sb, self.replace_consts);
		sb.append_str(", restoreSwitchOverString=");
		append_bool(&mut sb, self.restore_switch_over_string);
		sb.append_str(", respectBytecodeAccModifiers=");
		append_bool(&mut sb, self.respect_bytecode_acc_modifiers);
		sb.append_str(", exportGradleType=");
		match self.export_gradle_type {
			Some(t) => sb.append(&t.to_jstring()),
			None => sb.append_str("null"),
		};
		sb.append_str(", skipXmlPrettyPrint=");
		append_bool(&mut sb, self.skip_xml_pretty_print);
		sb.append_str(", fsCaseSensitive=");
		append_bool(&mut sb, self.fs_case_sensitive);
		sb.append_str(", renameFlags=");
		sb.append(&rename_flags_to_jstring(&self.rename_flags));
		sb.append_str(", outputFormat=");
		sb.append(&self.output_format.to_jstring());
		sb.append_str(", commentsLevel=");
		sb.append(&self.comments_level.to_jstring());
		sb.append_str(", codeCache=");
		match &self.code_cache {
			// JAVA: codeCache.toString() through the Closeable supertrait hook
			Some(code_cache) => {
				sb.append(&Closeable::to_jstring(&*code_cache.get_ref()));
			}
			None => {
				sb.append_str("null");
			}
		}
		sb.append_str(", codeWriter=");
		// JAVA: codeWriterProvider.apply(this).getClass().getSimpleName()
		// Once `ICodeWriter: JavaObject` (PORTING "Erased values"):
		//   sb.append_str(code_writer.get_ref().java_simple_name());
		let _code_writer: Shared<dyn ICodeWriter> = (self.code_writer_provider)(self);
		sb.append_str(todo!(
			"needs i_code_writer::ICodeWriter: JavaObject supertrait (and impl JavaObject for SimpleCodeWriter) for getClass().getSimpleName()"
		));
		sb.append_str(", useDxInput=");
		append_bool(&mut sb, self.use_dx_input);
		sb.append_str(", pluginOptions=");
		sb.append(&str_map_to_jstring(&self.plugin_options));
		sb.append_str(", cfgOutput=");
		append_bool(&mut sb, self.cfg_output);
		sb.append_str(", rawCFGOutput=");
		append_bool(&mut sb, self.raw_cfg_output);
		sb.append_str(", useHeadersForDetectResourceExtensions=");
		append_bool(&mut sb, self.use_headers_for_detect_resource_extensions);
		sb.append_str(", typeUpdatesLimitCount=");
		sb.append_str(&self.type_updates_limit_count.to_string());
		sb.append_char(b'}' as u16);
		sb.build()
	}
}

impl Default for JadxArgs {
	fn default() -> Self {
		JadxArgs::new()
	}
}

/// Java `implements Closeable`; `JadxArgs.close()` declares no checked exception and catches
/// everything itself, so this never returns `Err`.
impl Closeable for JadxArgs {
	fn close(&mut self) -> JResult<()> {
		JadxArgs::close(self);
		Ok(())
	}

	/// Java `toString()` seen through `Closeable`: the `JadxArgs` override.
	fn to_jstring(&self) -> JStr {
		JadxArgs::to_jstring(self)
	}
}

/// Java `private static String buildPluginsHash(@Nullable JadxDecompiler decompiler)`.
fn build_plugins_hash(decompiler: Option<&JadxDecompiler>) -> JStr {
	let decompiler = match decompiler {
		None => return JStr::from(""),
		Some(d) => d,
	};
	// JAVA: .stream().map(PluginContext::getInputsHash).collect(Collectors.joining(":"))
	let mut sb = JStrBuilder::new();
	let mut first = true;
	let plugin_manager: Shared<JadxPluginManager> = decompiler.get_plugin_manager();
	let plugin_manager = plugin_manager.get_ref();
	for context_key in plugin_manager.get_resolved_plugin_contexts().iter() {
		let hash: JStr = context_key.context().get_ref().get_inputs_hash();
		if !first {
			sb.append_str(":");
		}
		first = false;
		sb.append(&hash);
	}
	sb.build()
}

/// Java string concatenation of a `boolean`: `"true"` / `"false"`.
fn append_bool(sb: &mut JStrBuilder, v: bool) {
	sb.append_str(if v { "true" } else { "false" });
}

/// Java `String.valueOf(File)` for a possibly-null `File` field: `"null"` or `File.toString()`.
fn opt_file_to_jstring(file: Option<&File>) -> JStr {
	match file {
		Some(f) => f.to_jstring(),
		None => JStr::from("null"),
	}
}

/// Java `AbstractCollection.toString()` of a `List<File>`: `[a, b]`.
fn file_list_to_jstring(list: &JList<File>) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_str("[");
	for (i, f) in list.iter().enumerate() {
		if i != 0 {
			sb.append_str(", ");
		}
		sb.append(&f.to_jstring());
	}
	sb.append_str("]");
	sb.build()
}

/// Java `AbstractCollection.toString()` of a `List<String>`: `[a, b]`.
fn str_list_to_jstring(list: &JList<JStr>) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_str("[");
	for (i, s) in list.iter().enumerate() {
		if i != 0 {
			sb.append_str(", ");
		}
		sb.append(s);
	}
	sb.append_str("]");
	sb.build()
}

/// Java `AbstractCollection.toString()` of the `EnumSet<RenameEnum>`: ordinal order, `[A, B]`.
fn rename_flags_to_jstring(set: &EnumSet<RenameEnum>) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_str("[");
	for (i, e) in set.iter().enumerate() {
		if i != 0 {
			sb.append_str(", ");
		}
		sb.append(&e.to_jstring());
	}
	sb.append_str("]");
	sb.build()
}

/// Java `AbstractMap.toString()` of a `HashMap<String, String>`: `{k=v, k2=v2}` in the map's
/// (Java) iteration order.
fn str_map_to_jstring(map: &HashMap<JStr, JStr>) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_str("{");
	for (i, (k, v)) in map.iter().enumerate() {
		if i != 0 {
			sb.append_str(", ");
		}
		sb.append(k);
		sb.append_str("=");
		sb.append(v);
	}
	sb.append_str("}");
	sb.build()
}
