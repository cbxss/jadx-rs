// Ported from jadx-cli/src/main/java/jadx/cli/JadxCLIArgs.java
//!
//! `public class JadxCLIArgs implements IJadxConfig`: command line options of the jadx CLI.
//!
//! JCommander (`@Parameter`, `@DynamicParameter`, `IStringConverter`) is an external reflection
//! library (PORTING.md "External libraries": `crate::ext::jcommander`): each field keeps its
//! annotation as a doc comment, and the same data is the `JADX_CLI_ARGS_FIELDS` table at the end
//! of this file (`impl JCommanderObject for JadxCLIArgs`: field table + `Field.get/set`). The
//! converter classes keep their `convert` bodies as inherent methods; the table binds them.
//!
//! Java's generic `<T extends JadxCLIArgs>` static methods are ported for `T = JadxCLIArgs`: the
//! only subclasses (`JadxGUIArgs`, `JadxSettingsData`) live in jadx-gui, outside the port scope.
//!
//! Fields are `pub`: Java `protected` fields are read directly by `LogHelper`, `JadxCLI` and the
//! jadx-gui subclasses (same package / subclass access).

use jadx_app_commons::commons::app::{jadx_common_files, jadx_temp_files};
use std::path::{Path, PathBuf};

use jadx_java::java::exceptions::{java_try, throw, EXCEPTION};
use jadx_java::java::file::path::JPath;
use jadx_java::java::io::File;
use jadx_java::java::util::{EnumSet, HashMap, HashSet, JavaEnum};
use jadx_java::java::{JList, JStr, JStrBuilder};
use jadx_java::shared::Shared;

use jadx_core::api::args::generated_renames_mapping_file_mode::{self, GeneratedRenamesMappingFileMode};
use jadx_core::api::args::integer_format::IntegerFormat;
use jadx_core::api::args::resource_name_source::ResourceNameSource;
use jadx_core::api::args::use_source_name_as_class_name_alias::{self, UseSourceNameAsClassNameAlias};
use jadx_core::api::args::user_renames_mappings_mode::{self, UserRenamesMappingsMode};
use jadx_core::api::comments_level::CommentsLevel;
use jadx_core::api::decompilation_mode::DecompilationMode;
use jadx_core::api::jadx_args::{self, JadxArgs, OutputFormatEnum, RenameEnum, UseKotlinMethodsForVarNames};
use jadx_core::api::jadx_decompiler;
use jadx_core::core::deobf::conditions::deobf_whitelist;
use jadx_core::core::export::export_gradle_type::ExportGradleType;
use jadx_core::core::utils::exceptions::jadx_args_validate_exception;
use jadx_core::core::utils::exceptions::jadx_runtime_exception;
use jadx_core::core::utils::files::file_utils;
use jadx_core::core::utils::utils;

use crate::cli::config::i_jadx_config::IJadxConfig;
use crate::cli::config::jadx_config_adapter::JadxConfigAdapter;
use crate::cli::j_commander_wrapper::JCommanderWrapper;
use crate::cli::log_helper::{self, LogLevelEnum};
use crate::ext::jcommander::{DynamicParameter, FieldType, JCommanderObject, Parameter, ParameterAnnotation, ParameterField};
use jadx_java::java::ext::gson::{self as gson, JSON_IO_EXCEPTION};
use jadx_java::java::reflect::{Annotation, JField, JValue, Reflect};
use jadx_java::java::JavaThrowable;

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(JadxCLIArgs.class);
// -> `tracing` macros (PORTING.md).

pub struct JadxCLIArgs {
	/// `@JadxConfigExclude @Parameter(description = "<input files> (.apk, .dex, .jar, .class, .smali, .zip, .aar, .arsc, .aab, .xapk, .apkm, .jadx.kts)")`
	pub files: Vec<JStr>,

	/// `@JadxConfigExclude @Parameter(names = { "-d", "--output-dir" }, description = "output directory")`
	pub out_dir: Option<JStr>,

	/// `@JadxConfigExclude @Parameter(names = { "-ds", "--output-dir-src" }, description = "output directory for sources")`
	pub out_dir_src: Option<JStr>,

	/// `@JadxConfigExclude @Parameter(names = { "-dr", "--output-dir-res" }, description = "output directory for resources")`
	pub out_dir_res: Option<JStr>,

	/// `@Parameter(names = { "-r", "--no-res" }, description = "do not decode resources")`
	pub skip_resources: bool,

	/// `@Parameter(names = { "-s", "--no-src" }, description = "do not decompile source code")`
	pub skip_sources: bool,

	/// `@Parameter(names = { "-j", "--threads-count" }, description = "processing threads count")`
	pub threads_count: i32,

	/// `@JadxConfigExclude @Parameter(names = { "--single-class" }, description = "decompile a single class, full name, raw or alias")`
	// JAVA: initialized to null and null-checked by SingleClassMode; OWNERSHIP.tsv says `JStr`
	// (needs an overrides.tsv row, see guide_gaps), so `Option<JStr>` here.
	pub single_class: Option<JStr>,

	/// `@JadxConfigExclude @Parameter(names = { "--single-class-output" }, description = "file or dir for write if decompile a single class")`
	// JAVA: initialized to null (same table note as `single_class`).
	pub single_class_output: Option<JStr>,

	/// `@Parameter(names = { "--output-format" }, description = "can be 'java' or 'json'")`
	pub output_format: JStr,

	/// `@Parameter(names = { "-e", "--export-gradle" }, description = "save as gradle project (set '--export-gradle-type' to 'auto')")`
	pub export_as_gradle_project: bool,

	/// `@Parameter(names = { "--export-gradle-type" }, description = "Gradle project template for export:"
	/// + "\n 'auto' - detect automatically" + "\n 'android-app' - Android Application (apk)"
	/// + "\n 'android-library' - Android Library (aar)" + "\n 'simple-java' - simple Java",
	/// converter = ExportGradleTypeConverter.class)`
	pub export_gradle_type: Option<ExportGradleType>,

	/// `@Parameter(names = { "-m", "--decompilation-mode" }, description = "code output mode:"
	/// + "\n 'auto' - trying best options (default)"
	/// + "\n 'restructure' - restore code structure (normal java code)"
	/// + "\n 'simple' - simplified instructions (linear, with goto's)"
	/// + "\n 'fallback' - raw instructions without modifications",
	/// converter = DecompilationModeConverter.class)`
	// JAVA: nullable reference (Gson stores null for an unknown/null enum value).
	pub decompilation_mode: Option<DecompilationMode>,

	/// `@Parameter(names = { "--show-bad-code" }, description = "show inconsistent code (incorrectly decompiled)")`
	pub show_inconsistent_code: bool,

	/// `@Parameter(names = { "--no-xml-pretty-print" }, description = "do not prettify XML")`
	pub skip_xml_pretty_print: bool,

	/// `@Parameter(names = { "--no-imports" }, description = "disable use of imports, always write entire package name")`
	pub use_imports: bool,

	/// `@Parameter(names = { "--no-debug-info" }, description = "disable debug info parsing and processing")`
	pub debug_info: bool,

	/// `@Parameter(names = { "--add-debug-lines" }, description = "add comments with debug line numbers if available")`
	pub add_debug_lines: bool,

	/// `@Parameter(names = { "--no-inline-anonymous" }, description = "disable anonymous classes inline")`
	pub inline_anonymous_classes: bool,

	/// `@Parameter(names = { "--no-inline-methods" }, description = "disable methods inline")`
	pub inline_methods: bool,

	/// `@Parameter(names = { "--no-move-inner-classes" }, description = "disable move inner classes into parent")`
	pub move_inner_classes: bool,

	/// `@Parameter(names = { "--no-inline-kotlin-lambda" }, description = "disable inline for Kotlin lambdas")`
	pub allow_inline_kotlin_lambda: bool,

	/// `@Parameter(names = "--no-finally", description = "don't extract finally block")`
	pub extract_finally: bool,

	/// `@Parameter(names = "--no-restore-switch-over-string", description = "don't restore switch over string")`
	pub restore_switch_over_string: bool,

	/// `@Parameter(names = "--no-replace-consts", description = "don't replace constant value with matching constant field")`
	pub replace_consts: bool,

	/// `@Parameter(names = { "--escape-unicode" }, description = "escape non latin characters in strings (with \\u)")`
	pub escape_unicode: bool,

	/// `@Parameter(names = { "--respect-bytecode-access-modifiers" }, description = "don't change original access modifiers")`
	pub respect_bytecode_access_modifiers: bool,

	/// `@Parameter(names = { "--mappings-path" }, description = "deobfuscation mappings file or directory.
	/// Allowed formats: Tiny and Tiny v2 (both '.tiny'), Enigma (.mapping) or Enigma directory")`
	pub user_renames_mappings_path: Option<PathBuf>,

	/// `@Parameter(names = { "--mappings-mode" }, description = "set mode for handling the deobfuscation mapping file:"
	/// + "\n 'read' - just read, user can always save manually (default)"
	/// + "\n 'read-and-autosave-every-change' - read and autosave after every change"
	/// + "\n 'read-and-autosave-before-closing' - read and autosave before exiting the app or closing the project"
	/// + "\n 'ignore' - don't read or save (can be used to skip loading mapping files referenced in the project file)")`
	// JAVA: nullable reference (Gson stores null for an unknown/null enum value).
	pub user_renames_mappings_mode: Option<UserRenamesMappingsMode>,

	/// `@Parameter(names = { "--deobf" }, description = "activate deobfuscation")`
	pub deobfuscation_on: bool,

	/// `@Parameter(names = { "--deobf-min" }, description = "min length of name, renamed if shorter")`
	pub deobfuscation_min_length: i32,

	/// `@Parameter(names = { "--deobf-max" }, description = "max length of name, renamed if longer")`
	pub deobfuscation_max_length: i32,

	/// `@Parameter(names = { "--deobf-whitelist" }, description = "space separated list of classes (full name)
	/// and packages (ends with '.*') to exclude from deobfuscation")`
	pub deobfuscation_whitelist_str: JStr,

	/// `@JadxConfigExclude @Parameter(names = { "--deobf-cfg-file" }, description = "deobfuscation mappings file
	/// used for JADX auto-generated names (in the JOBF file format)," + " default: same dir and name as input file
	/// with '.jobf' extension")`
	pub generated_renames_mapping_file: Option<JStr>,

	/// `@Parameter(names = { "--deobf-cfg-file-mode" }, description = "set mode for handling the JADX
	/// auto-generated names' deobfuscation map file:" + "\n 'read' - read if found, don't save (default)"
	/// + "\n 'read-or-save' - read if found, save otherwise (don't overwrite)"
	/// + "\n 'overwrite' - don't read, always save" + "\n 'ignore' - don't read and don't save",
	/// converter = DeobfuscationMapFileModeConverter.class)`
	// JAVA: nullable reference (Gson stores null for an unknown/null enum value).
	pub generated_renames_mapping_file_mode: Option<GeneratedRenamesMappingFileMode>,

	/// `@SuppressWarnings("DeprecatedIsStillUsed") @Parameter(names = { "--deobf-use-sourcename" },
	/// description = "use source file name as class name alias." + "\nDEPRECATED, use
	/// \"--use-source-name-as-class-name-alias\" instead", hidden = true) @Deprecated`
	pub deobfuscation_use_source_name_as_alias: Option<bool>,

	/// `@Parameter(names = { "--deobf-res-name-source" }, description = "better name source for resources:"
	/// + "\n 'auto' - automatically select best name (default)" + "\n 'resources' - use resources names"
	/// + "\n 'code' - use R class fields names", converter = ResourceNameSourceConverter.class)`
	// JAVA: nullable reference (Gson stores null for an unknown/null enum value).
	pub resource_name_source: Option<ResourceNameSource>,

	/// `@Parameter(names = { "--use-source-name-as-class-name-alias" }, description = "use source name as class name alias:"
	/// + "\n 'always' - always use source name if it's available"
	/// + "\n 'if-better' - use source name if it seems better than the current one"
	/// + "\n 'never' - never use source name, even if it's available",
	/// converter = UseSourceNameAsClassNameConverter.class)`
	pub use_source_name_as_class_name_alias: Option<UseSourceNameAsClassNameAlias>,

	/// `@Parameter(names = { "--source-name-repeat-limit" }, description = "allow using source name if it appears less than a limit number")`
	pub source_name_repeat_limit: i32,

	/// `@Parameter(names = { "--use-kotlin-methods-for-var-names" }, description = "use kotlin intrinsic methods
	/// to rename variables, values: disable, apply, apply-and-hide", converter = UseKotlinMethodsForVarNamesConverter.class)`
	// JAVA: nullable reference (Gson stores null for an unknown/null enum value).
	pub use_kotlin_methods_for_var_names: Option<UseKotlinMethodsForVarNames>,

	/// `@Parameter(names = { "--use-headers-for-detect-resource-extensions" }, description = "Use headers for
	/// detect resource extensions if resource obfuscated")`
	pub use_headers_for_detect_resource_extensions: bool,

	/// `@Parameter(names = { "--rename-flags" }, description = "fix options (comma-separated list of):"
	/// + "\n 'case' - fix case sensitivity issues (according to --fs-case-sensitive option),"
	/// + "\n 'valid' - rename java identifiers to make them valid,"
	/// + "\n 'printable' - remove non-printable chars from identifiers,"
	/// + "\nor single 'none' - to disable all renames" + "\nor single 'all' - to enable all (default)",
	/// listConverter = RenameConverter.class)`
	pub rename_flags: EnumSet<RenameEnum>,
	// JAVA: Gson reads the declared `Set<RenameEnum>` into a `LinkedHashSet` (not an `EnumSet`), so a
	// config can leave a null element in it (unknown/null enum entry) or null in the field itself
	// (JSON null); the NPE only happens later at the use sites. This records that state.
	rename_flags_null: RenameFlagsNull,

	/// `@Parameter(names = { "--integer-format" }, description = "how integers are displayed:"
	/// + "\n 'auto' - automatically select (default)" + "\n 'decimal' - use decimal"
	/// + "\n 'hexadecimal' - use hexadecimal", converter = IntegerFormatConverter.class)`
	// JAVA: nullable reference (Gson stores null for an unknown/null enum value).
	pub integer_format: Option<IntegerFormat>,

	/// `@Parameter(names = { "--type-update-limit" }, description = "type update limit count (per one instruction)")`
	pub type_updates_limit_count: i32,

	/// `@Parameter(names = { "--fs-case-sensitive" }, description = "treat filesystem as case sensitive, false by default")`
	pub fs_case_sensitive: bool,

	/// `@Parameter(names = { "--cfg" }, description = "save methods control flow graph to dot file")`
	pub cfg_output: bool,

	/// `@Parameter(names = { "--raw-cfg" }, description = "save methods control flow graph (use raw instructions)")`
	pub raw_cfg_output: bool,

	/// `@Parameter(names = { "--call-graph" }, description = "save app call graph in format: 'dot' or 'json'",
	/// converter = CallGraphSaveModeConverter.class)`
	// JAVA: nullable reference (Gson stores null for an unknown/null enum value).
	pub call_graph_save_mode: Option<CallGraphSaveMode>,

	/// `@Parameter(names = { "-f", "--fallback" }, description = "set '--decompilation-mode' to 'fallback' (deprecated)")`
	pub fallback_mode: bool,

	/// `@Parameter(names = { "--use-dx" }, description = "use dx/d8 to convert java bytecode")`
	pub use_dx: bool,

	/// `@Parameter(names = { "--comments-level" }, description = "set code comments level, values: error, warn,
	/// info, debug, user-only, none", converter = CommentsLevelConverter.class)`
	// JAVA: nullable reference (Gson stores null for an unknown/null enum value).
	pub comments_level: Option<CommentsLevel>,

	/// `@Parameter(names = { "--log-level" }, description = "set log level, values: quiet, progress, error,
	/// warn, info, debug", converter = LogLevelConverter.class)`
	// JAVA: nullable reference (Gson stores null for an unknown/null enum value).
	pub log_level: Option<LogLevelEnum>,

	/// `@JadxConfigExclude @Parameter(names = { "-v", "--verbose" }, description = "verbose output (set --log-level to DEBUG)")`
	pub verbose: bool,

	/// `@JadxConfigExclude @Parameter(names = { "-q", "--quiet" }, description = "turn off output (set --log-level to QUIET)")`
	pub quiet: bool,

	/// `@JadxConfigExclude @Parameter(names = { "--disable-plugins" }, description = "comma separated list of plugin ids to disable")`
	pub disable_plugins: JStr,

	/// `@JadxConfigExclude @Parameter(names = { "--config" }, defaultValueDescription = "<config-ref>",
	/// description = "load configuration from file, <config-ref> can be:" + "\n path to '.json' file"
	/// + "\n short name - uses file with this name from config directory"
	/// + "\n 'none' - to disable config loading")`
	pub config: JStr,

	/// `@JadxConfigExclude @Parameter(names = { "--save-config" }, defaultValueDescription = "<config-ref>",
	/// description = "save current options into configuration file and exit, <config-ref> can be:"
	/// + "\n empty - for default config" + "\n path to '.json' file"
	/// + "\n short name - file will be saved in config directory")`
	// JAVA: initialized to null and checked `!= null` (JadxCLIArgs.java:406); OWNERSHIP.tsv says
	// `JStr` (needs an overrides.tsv row, see guide_gaps), so `Option<JStr>` here.
	pub save_config: Option<JStr>,

	/// `@JadxConfigExclude @Parameter(names = { "--print-files" }, description = "print files and directories used by jadx (config, cache, temp)")`
	pub print_files: bool,

	/// `@JadxConfigExclude @Parameter(names = { "--version" }, description = "print jadx version")`
	pub print_version: bool,

	/// `@JadxConfigExclude @Parameter(names = { "-h", "--help" }, description = "print this help", help = true)`
	pub print_help: bool,

	/// `@DynamicParameter(names = "-P", description = "Plugin options", hidden = true)`
	pub plugin_options: HashMap<JStr, JStr>,
}

impl IJadxConfig for JadxCLIArgs {}

/// Gson instantiates the config class through its no-args constructor (`disableJdkUnsafe`).
impl Default for JadxCLIArgs {
	fn default() -> Self {
		JadxCLIArgs::new()
	}
}

impl JadxCLIArgs {
	/// Java implicit default constructor (field initializers in declaration order).
	pub fn new() -> JadxCLIArgs {
		JadxCLIArgs {
			// Collections.emptyList()
			files: Vec::new(),
			out_dir: None,
			out_dir_src: None,
			out_dir_res: None,
			skip_resources: false,
			skip_sources: false,
			threads_count: *jadx_args::DEFAULT_THREADS_COUNT,
			single_class: None,
			single_class_output: None,
			output_format: JStr::from("java"),
			export_as_gradle_project: false,
			export_gradle_type: None,
			decompilation_mode: Some(DecompilationMode::AUTO),
			show_inconsistent_code: false,
			skip_xml_pretty_print: false,
			use_imports: true,
			debug_info: true,
			add_debug_lines: false,
			inline_anonymous_classes: true,
			inline_methods: true,
			move_inner_classes: true,
			allow_inline_kotlin_lambda: true,
			extract_finally: true,
			restore_switch_over_string: true,
			replace_consts: true,
			escape_unicode: false,
			respect_bytecode_access_modifiers: false,
			user_renames_mappings_path: None,
			user_renames_mappings_mode: Some(user_renames_mappings_mode::get_default()),
			deobfuscation_on: false,
			deobfuscation_min_length: 3,
			deobfuscation_max_length: 64,
			deobfuscation_whitelist_str: deobf_whitelist::DEFAULT_STR.clone(),
			generated_renames_mapping_file: None,
			generated_renames_mapping_file_mode: Some(generated_renames_mapping_file_mode::get_default()),
			deobfuscation_use_source_name_as_alias: None,
			resource_name_source: Some(ResourceNameSource::AUTO),
			use_source_name_as_class_name_alias: None,
			source_name_repeat_limit: 10,
			use_kotlin_methods_for_var_names: Some(UseKotlinMethodsForVarNames::APPLY),
			use_headers_for_detect_resource_extensions: false,
			// EnumSet.allOf(RenameEnum.class)
			rename_flags: rename_enum_all_of(),
			rename_flags_null: RenameFlagsNull::No,
			integer_format: Some(IntegerFormat::AUTO),
			type_updates_limit_count: 10,
			fs_case_sensitive: false,
			cfg_output: false,
			raw_cfg_output: false,
			call_graph_save_mode: Some(CallGraphSaveMode::NONE),
			fallback_mode: false,
			use_dx: false,
			comments_level: Some(CommentsLevel::INFO),
			log_level: Some(LogLevelEnum::PROGRESS),
			verbose: false,
			quiet: false,
			disable_plugins: JStr::from(""),
			config: JStr::from(""),
			save_config: None,
			print_files: false,
			print_version: false,
			print_help: false,
			plugin_options: HashMap::new(),
		}
	}

	/// Obsolete method without config support,
	/// prefer [`process_args_string_arr_t_jadx_config_adapter`]
	///
	/// Java `public boolean processArgs(String[] args)`: `return processArgs(args, this, null) != null;`
	pub fn process_args_string_arr(&mut self, args: &[JStr]) -> bool {
		// JAVA: `this` is passed and JCommander mutates it in place (aliased through
		// JCommanderWrapper). `self`'s state is moved into a `Shared` handle for the call and moved
		// back on every outcome (result, early stop, throw), so `this` keeps Java's parsed values.
		let this: Shared<JadxCLIArgs> = Shared::new(std::mem::replace(self, JadxCLIArgs::new()));
		let r = java_try(|| Ok(process_args_string_arr_t_jadx_config_adapter(args, this.clone(), None)));
		*self = std::mem::replace(&mut *this.get(), JadxCLIArgs::new());
		match r {
			Ok(result) => result.is_some(),
			Err(e) => throw(e),
		}
	}

	/// Java `public boolean process(JCommanderWrapper jcw)`.
	pub fn process(&self, jcw: &mut JCommanderWrapper) -> bool {
		if jcw.process_commands() {
			return false;
		}
		if self.print_help {
			jcw.print_usage();
			return false;
		}
		if self.print_version {
			// JAVA: System.out.println(JadxDecompiler.getVersion());
			println!("{}", crate::cli::jadx_cli::get_version());
			return false;
		}
		// unknown options added to 'files', run checks
		for file_name in &self.files {
			if file_name.starts_with(&JStr::from("-")) {
				throw(jadx_args_validate_exception::new_string(Some(
					JStr::from("Unknown option: ").concat(file_name),
				)));
			}
		}
		true
	}

	/// Java `public void verify()`.
	pub fn verify(&self) {
		if self.threads_count <= 0 {
			let mut msg = JStrBuilder::new();
			msg.append_str("Threads count must be positive, got: ");
			msg.append_str(&self.threads_count.to_string());
			throw(jadx_args_validate_exception::new_string(Some(msg.build())));
		}
	}

	/// Java `public JadxArgs toJadxArgs()`.
	pub fn to_jadx_args(&self) -> JadxArgs {
		let mut args = JadxArgs::new();
		// Collectors.toList() -> ArrayList
		args.set_input_files(JList::from(
			self.files
				.iter()
				// JAVA: FileUtils.toFile(null) -> null; list elements are never null (they come
				// from JCommander's unknown options), so the result is always present.
				.map(|f| file_utils::to_file(Some(f)).expect("NPE: FileUtils.toFile"))
				.collect::<Vec<File>>(),
		));
		args.set_out_dir(file_utils::to_file(self.out_dir.as_ref()));
		args.set_out_dir_src(file_utils::to_file(self.out_dir_src.as_ref()));
		args.set_out_dir_res(file_utils::to_file(self.out_dir_res.as_ref()));
		args.set_output_format(OutputFormatEnum::value_of(self.output_format.to_upper_case()));
		args.set_threads_count(self.threads_count);
		args.set_skip_sources(self.skip_sources);
		args.set_skip_resources(self.skip_resources);
		// JAVA: the CLI enum fields are nullable (a config with an unknown enum value loads as null)
		// and JadxArgs stores the null; JadxArgs's enum fields are non-null here, so the NPE Java
		// raises at the first dereference is raised at the store instead.
		if self.fallback_mode {
			args.set_decompilation_mode(DecompilationMode::FALLBACK);
		} else {
			args.set_decompilation_mode(self.decompilation_mode.expect("NPE: JadxCLIArgs.java:476: decompilationMode"));
		}
		args.set_show_inconsistent_code(self.show_inconsistent_code);
		args.set_cfg_output(self.cfg_output);
		args.set_raw_cfg_output(self.raw_cfg_output);
		args.set_replace_consts(self.replace_consts);
		if let Some(user_renames_mappings_path) = &self.user_renames_mappings_path {
			args.set_user_renames_mappings_path(Some(user_renames_mappings_path.clone()));
		}
		args.set_user_renames_mappings_mode(
			self.user_renames_mappings_mode.expect("NPE: JadxCLIArgs.java:485: userRenamesMappingsMode"),
		);
		args.set_deobfuscation_on(self.deobfuscation_on);
		// JAVA: FileUtils.toFile(generatedRenamesMappingFile) is null when the option is unset.
		args.set_generated_renames_mapping_file(file_utils::to_file(self.generated_renames_mapping_file.as_ref()));
		args.set_generated_renames_mapping_file_mode(
			self.generated_renames_mapping_file_mode.expect("NPE: JadxCLIArgs.java:488: generatedRenamesMappingFileMode"),
		);
		args.set_deobfuscation_min_length(self.deobfuscation_min_length);
		args.set_deobfuscation_max_length(self.deobfuscation_max_length);
		// JAVA: Arrays.asList(split) is a fixed-size list (add/remove throw UOE); the shared core has
		// no fixed-size JList, so a plain one is passed (see guide_gaps).
		args.set_deobfuscation_whitelist(JList::from(self.deobfuscation_whitelist_str.split(&JStr::from(" "))));
		args.set_use_source_name_as_class_name_alias(self.get_use_source_name_as_class_name_alias());
		args.set_use_headers_for_detect_resource_extensions(self.use_headers_for_detect_resource_extensions);
		args.set_source_name_repeat_limit(self.source_name_repeat_limit);
		args.set_use_kotlin_methods_for_var_names(
			self.use_kotlin_methods_for_var_names.expect("NPE: JadxCLIArgs.java:495: useKotlinMethodsForVarNames"),
		);
		args.set_resource_name_source(self.resource_name_source.expect("NPE: JadxCLIArgs.java:496: resourceNameSource"));
		args.set_escape_unicode(self.escape_unicode);
		args.set_respect_bytecode_acc_modifiers(self.respect_bytecode_access_modifiers);
		args.set_export_gradle_type(self.export_gradle_type);
		if self.export_as_gradle_project && self.export_gradle_type.is_none() {
			args.set_export_gradle_type(Some(ExportGradleType::AUTO));
		}
		args.set_skip_xml_pretty_print(self.skip_xml_pretty_print);
		args.set_use_imports(self.use_imports);
		args.set_debug_info(self.debug_info);
		args.set_insert_debug_lines(self.add_debug_lines);
		args.set_inline_anonymous_classes(self.inline_anonymous_classes);
		args.set_inline_methods(self.inline_methods);
		args.set_move_inner_classes(self.move_inner_classes);
		args.set_allow_inline_kotlin_lambda(self.allow_inline_kotlin_lambda);
		args.set_extract_finally(self.extract_finally);
		args.set_restore_switch_over_string(self.restore_switch_over_string);
		args.set_rename_flags(self.build_enum_set_for_rename_flags());
		args.set_fs_case_sensitive(self.fs_case_sensitive);
		args.set_comments_level(self.comments_level.expect("NPE: JadxCLIArgs.java:515: commentsLevel"));
		args.set_integer_format(self.integer_format.expect("NPE: JadxCLIArgs.java:516: integerFormat"));
		args.set_type_updates_limit_count(self.type_updates_limit_count);
		args.set_use_dx_input(self.use_dx);
		// JAVA: the map object itself is shared with JadxArgs (aliasing); no Java caller mutates
		// either side afterwards, so a copy is stored.
		args.set_plugin_options(self.plugin_options.clone());
		let mut disabled_plugins: HashSet<JStr> = HashSet::new();
		for s in self.disable_plugins.split(&JStr::from(",")) {
			disabled_plugins.add(s.trim());
		}
		args.set_disabled_plugins(disabled_plugins);
		args
	}

	/// Java `private EnumSet<RenameEnum> buildEnumSetForRenameFlags()`.
	fn build_enum_set_for_rename_flags(&self) -> EnumSet<RenameEnum> {
		let mut set: EnumSet<RenameEnum> = EnumSet::none_of();
		match self.rename_flags_null {
			RenameFlagsNull::No => {}
			RenameFlagsNull::Field => panic!("NPE: JadxCLIArgs.java:526: EnumSet.addAll(null)"),
			RenameFlagsNull::Element => panic!("NPE: JadxCLIArgs.java:526: EnumSet.add(null)"),
		}
		set.add_all(&self.rename_flags);
		set
	}

	pub fn get_files(&self) -> &[JStr] {
		&self.files
	}

	pub fn set_files(&mut self, files: Vec<JStr>) {
		self.files = files;
	}

	pub fn get_out_dir(&self) -> Option<&JStr> {
		self.out_dir.as_ref()
	}

	pub fn get_out_dir_src(&self) -> Option<&JStr> {
		self.out_dir_src.as_ref()
	}

	pub fn get_out_dir_res(&self) -> Option<&JStr> {
		self.out_dir_res.as_ref()
	}

	pub fn get_single_class(&self) -> Option<&JStr> {
		self.single_class.as_ref()
	}

	pub fn get_single_class_output(&self) -> Option<&JStr> {
		self.single_class_output.as_ref()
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

	pub fn get_threads_count(&self) -> i32 {
		self.threads_count
	}

	pub fn set_threads_count(&mut self, threads_count: i32) {
		self.threads_count = threads_count;
	}

	pub fn is_fallback_mode(&self) -> bool {
		self.fallback_mode
	}

	pub fn is_use_dx(&self) -> bool {
		self.use_dx
	}

	pub fn set_use_dx(&mut self, use_dx: bool) {
		self.use_dx = use_dx;
	}

	pub fn get_decompilation_mode(&self) -> Option<DecompilationMode> {
		self.decompilation_mode
	}

	pub fn set_decompilation_mode(&mut self, decompilation_mode: Option<DecompilationMode>) {
		self.decompilation_mode = decompilation_mode;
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

	pub fn is_add_debug_lines(&self) -> bool {
		self.add_debug_lines
	}

	pub fn set_add_debug_lines(&mut self, add_debug_lines: bool) {
		self.add_debug_lines = add_debug_lines;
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

	pub fn is_move_inner_classes(&self) -> bool {
		self.move_inner_classes
	}

	pub fn set_move_inner_classes(&mut self, move_inner_classes: bool) {
		self.move_inner_classes = move_inner_classes;
	}

	pub fn is_allow_inline_kotlin_lambda(&self) -> bool {
		self.allow_inline_kotlin_lambda
	}

	pub fn set_allow_inline_kotlin_lambda(&mut self, allow_inline_kotlin_lambda: bool) {
		self.allow_inline_kotlin_lambda = allow_inline_kotlin_lambda;
	}

	pub fn is_extract_finally(&self) -> bool {
		self.extract_finally
	}

	pub fn set_extract_finally(&mut self, extract_finally: bool) {
		self.extract_finally = extract_finally;
	}

	pub fn is_restore_switch_over_string(&self) -> bool {
		self.restore_switch_over_string
	}

	pub fn set_restore_switch_over_string(&mut self, restore_switch_over_string: bool) {
		self.restore_switch_over_string = restore_switch_over_string;
	}

	pub fn get_user_renames_mappings_path(&self) -> Option<&Path> {
		self.user_renames_mappings_path.as_deref()
	}

	pub fn set_user_renames_mappings_path(&mut self, user_renames_mappings_path: Option<PathBuf>) {
		self.user_renames_mappings_path = user_renames_mappings_path;
	}

	pub fn get_user_renames_mappings_mode(&self) -> Option<UserRenamesMappingsMode> {
		self.user_renames_mappings_mode
	}

	pub fn set_user_renames_mappings_mode(&mut self, user_renames_mappings_mode: Option<UserRenamesMappingsMode>) {
		self.user_renames_mappings_mode = user_renames_mappings_mode;
	}

	pub fn is_deobfuscation_on(&self) -> bool {
		self.deobfuscation_on
	}

	pub fn set_deobfuscation_on(&mut self, deobfuscation_on: bool) {
		self.deobfuscation_on = deobfuscation_on;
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

	pub fn get_deobfuscation_whitelist_str(&self) -> &JStr {
		&self.deobfuscation_whitelist_str
	}

	pub fn set_deobfuscation_whitelist_str(&mut self, deobfuscation_whitelist_str: JStr) {
		self.deobfuscation_whitelist_str = deobfuscation_whitelist_str;
	}

	pub fn get_generated_renames_mapping_file(&self) -> Option<&JStr> {
		self.generated_renames_mapping_file.as_ref()
	}

	pub fn set_generated_renames_mapping_file(&mut self, generated_renames_mapping_file: Option<JStr>) {
		self.generated_renames_mapping_file = generated_renames_mapping_file;
	}

	pub fn get_generated_renames_mapping_file_mode(&self) -> Option<GeneratedRenamesMappingFileMode> {
		self.generated_renames_mapping_file_mode
	}

	pub fn set_generated_renames_mapping_file_mode(
		&mut self,
		generated_renames_mapping_file_mode: Option<GeneratedRenamesMappingFileMode>,
	) {
		self.generated_renames_mapping_file_mode = generated_renames_mapping_file_mode;
	}

	pub fn get_source_name_repeat_limit(&self) -> i32 {
		self.source_name_repeat_limit
	}

	pub fn set_source_name_repeat_limit(&mut self, source_name_repeat_limit: i32) {
		self.source_name_repeat_limit = source_name_repeat_limit;
	}

	/// Java `public UseSourceNameAsClassNameAlias getUseSourceNameAsClassNameAlias()`.
	// noinspection deprecation
	#[allow(deprecated)]
	pub fn get_use_source_name_as_class_name_alias(&self) -> UseSourceNameAsClassNameAlias {
		if let Some(use_source_name_as_class_name_alias) = self.use_source_name_as_class_name_alias {
			use_source_name_as_class_name_alias
		} else if let Some(deobfuscation_use_source_name_as_alias) = self.deobfuscation_use_source_name_as_alias {
			use_source_name_as_class_name_alias::create(deobfuscation_use_source_name_as_alias)
		} else {
			use_source_name_as_class_name_alias::get_default()
		}
	}

	pub fn set_use_source_name_as_class_name_alias(
		&mut self,
		use_source_name_as_class_name_alias: Option<UseSourceNameAsClassNameAlias>,
	) {
		self.use_source_name_as_class_name_alias = use_source_name_as_class_name_alias;
	}

	/// @deprecated Use [`Self::get_use_source_name_as_class_name_alias`] instead.
	#[deprecated(note = "Use get_use_source_name_as_class_name_alias() instead.")]
	#[allow(deprecated)] // JAVA: deprecated method delegating to deprecated toBoolean()
	pub fn is_deobfuscation_use_source_name_as_alias(&self) -> bool {
		self.get_use_source_name_as_class_name_alias().to_boolean()
	}

	pub fn set_deobfuscation_use_source_name_as_alias(&mut self, deobfuscation_use_source_name_as_alias: Option<bool>) {
		self.deobfuscation_use_source_name_as_alias = deobfuscation_use_source_name_as_alias;
	}

	pub fn get_resource_name_source(&self) -> Option<ResourceNameSource> {
		self.resource_name_source
	}

	pub fn set_resource_name_source(&mut self, resource_name_source: Option<ResourceNameSource>) {
		self.resource_name_source = resource_name_source;
	}

	pub fn get_use_kotlin_methods_for_var_names(&self) -> Option<UseKotlinMethodsForVarNames> {
		self.use_kotlin_methods_for_var_names
	}

	pub fn set_use_kotlin_methods_for_var_names(&mut self, use_kotlin_methods_for_var_names: Option<UseKotlinMethodsForVarNames>) {
		self.use_kotlin_methods_for_var_names = use_kotlin_methods_for_var_names;
	}

	pub fn get_integer_format(&self) -> Option<IntegerFormat> {
		self.integer_format
	}

	pub fn set_integer_format(&mut self, integer_format: Option<IntegerFormat>) {
		self.integer_format = integer_format;
	}

	pub fn get_type_updates_limit_count(&self) -> i32 {
		self.type_updates_limit_count
	}

	pub fn set_type_updates_limit_count(&mut self, type_updates_limit_count: i32) {
		self.type_updates_limit_count = type_updates_limit_count;
	}

	pub fn is_escape_unicode(&self) -> bool {
		self.escape_unicode
	}

	pub fn set_escape_unicode(&mut self, escape_unicode: bool) {
		self.escape_unicode = escape_unicode;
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

	pub fn get_call_graph_save_mode(&self) -> Option<CallGraphSaveMode> {
		self.call_graph_save_mode
	}

	pub fn set_call_graph_save_mode(&mut self, call_graph_save_mode: Option<CallGraphSaveMode>) {
		self.call_graph_save_mode = call_graph_save_mode;
	}

	pub fn is_replace_consts(&self) -> bool {
		self.replace_consts
	}

	pub fn set_replace_consts(&mut self, replace_consts: bool) {
		self.replace_consts = replace_consts;
	}

	pub fn is_respect_bytecode_access_modifiers(&self) -> bool {
		self.respect_bytecode_access_modifiers
	}

	pub fn set_respect_bytecode_access_modifiers(&mut self, respect_bytecode_access_modifiers: bool) {
		self.respect_bytecode_access_modifiers = respect_bytecode_access_modifiers;
	}

	pub fn is_export_as_gradle_project(&self) -> bool {
		self.export_as_gradle_project
	}

	pub fn set_export_as_gradle_project(&mut self, export_as_gradle_project: bool) {
		self.export_as_gradle_project = export_as_gradle_project;
	}

	pub fn is_skip_xml_pretty_print(&self) -> bool {
		self.skip_xml_pretty_print
	}

	pub fn set_skip_xml_pretty_print(&mut self, skip_xml_pretty_print: bool) {
		self.skip_xml_pretty_print = skip_xml_pretty_print;
	}

	pub fn is_rename_case_sensitive(&self) -> bool {
		self.check_rename_flags_not_null();
		self.rename_flags.contains(RenameEnum::CASE)
	}

	pub fn is_rename_valid(&self) -> bool {
		self.check_rename_flags_not_null();
		self.rename_flags.contains(RenameEnum::VALID)
	}

	pub fn is_rename_printable(&self) -> bool {
		self.check_rename_flags_not_null();
		self.rename_flags.contains(RenameEnum::PRINTABLE)
	}

	pub fn is_fs_case_sensitive(&self) -> bool {
		self.fs_case_sensitive
	}

	pub fn set_fs_case_sensitive(&mut self, fs_case_sensitive: bool) {
		self.fs_case_sensitive = fs_case_sensitive;
	}

	pub fn is_use_headers_for_detect_resource_extensions(&self) -> bool {
		self.use_headers_for_detect_resource_extensions
	}

	pub fn set_use_headers_for_detect_resource_extensions(&mut self, use_headers_for_detect_resource_extensions: bool) {
		self.use_headers_for_detect_resource_extensions = use_headers_for_detect_resource_extensions;
	}

	pub fn get_comments_level(&self) -> Option<CommentsLevel> {
		self.comments_level
	}

	pub fn set_comments_level(&mut self, comments_level: Option<CommentsLevel>) {
		self.comments_level = comments_level;
	}

	pub fn get_log_level(&self) -> Option<LogLevelEnum> {
		self.log_level
	}

	pub fn set_log_level(&mut self, log_level: Option<LogLevelEnum>) {
		self.log_level = log_level;
	}

	pub fn get_plugin_options(&self) -> &HashMap<JStr, JStr> {
		&self.plugin_options
	}

	pub fn set_plugin_options(&mut self, plugin_options: HashMap<JStr, JStr>) {
		self.plugin_options = plugin_options;
	}

	pub fn get_disable_plugins(&self) -> &JStr {
		&self.disable_plugins
	}

	pub fn set_disable_plugins(&mut self, disable_plugins: JStr) {
		self.disable_plugins = disable_plugins;
	}

	pub fn set_export_gradle_type(&mut self, export_gradle_type: Option<ExportGradleType>) {
		self.export_gradle_type = export_gradle_type;
	}

	pub fn set_output_format(&mut self, output_format: JStr) {
		self.output_format = output_format;
	}

	// JAVA: returns null / a set with a null element after such a config load (see
	// `rename_flags_null`); no Rust caller.
	pub fn get_rename_flags(&self) -> &EnumSet<RenameEnum> {
		&self.rename_flags
	}

	pub fn set_rename_flags(&mut self, rename_flags: EnumSet<RenameEnum>) {
		self.rename_flags = rename_flags;
		self.rename_flags_null = RenameFlagsNull::No;
	}

	/// `renameFlags.contains(..)` on a null field NPEs (a null element is fine).
	fn check_rename_flags_not_null(&self) {
		if self.rename_flags_null == RenameFlagsNull::Field {
			panic!("NPE: JadxCLIArgs.renameFlags is null");
		}
	}

	pub fn get_config(&self) -> &JStr {
		&self.config
	}
}

/// Java `public static <T extends JadxCLIArgs> @Nullable T processArgs(String[] args, T argsObj,
/// @Nullable JadxConfigAdapter<T> configAdapter)` (ported for `T = JadxCLIArgs`, see module doc).
///
/// `argsObj` is aliased (the caller's object, JCommander writes into it through
/// `JCommanderWrapper`), so it is a `Shared` handle; the returned handle is `argsObj` itself or
/// the loaded config object.
pub fn process_args_string_arr_t_jadx_config_adapter(
	args: &[JStr],
	args_obj: Shared<JadxCLIArgs>,
	mut config_adapter: Option<&mut JadxConfigAdapter<JadxCLIArgs>>,
) -> Option<Shared<JadxCLIArgs>> {
	let mut args_obj: Shared<JadxCLIArgs> = args_obj;
	let mut jcw = JCommanderWrapper::new(args_obj.clone());
	if !jcw.parse(args) {
		return None;
	}
	apply_args(&mut args_obj.get());

	// process commands and early exit flags
	// JAVA: `process` re-enters `argsObj` through `jcw` (printUsage): read guard only.
	if !args_obj.get_ref().process(&mut jcw) {
		return None;
	}
	if let Some(config_adapter) = config_adapter.as_deref_mut() {
		let print_files = args_obj.get_ref().print_files;
		if print_files {
			print_files_and_dirs(&config_adapter.get_default_config_file_name());
			return None;
		}
		let config_ref: JStr = args_obj.get_ref().config.clone();
		if !config_ref.equals_ignore_case(&JStr::from("none")) {
			// load config file and merge with command line args
			let jcw_ref = &jcw;
			let args_obj_ref = &mut args_obj;
			match java_try(|| {
				config_adapter.use_config_ref(config_ref);
				let config_obj: Option<JadxCLIArgs> = config_adapter.load();
				if let Some(mut config_obj) = config_obj {
					jcw_ref.override_provided(&mut config_obj);
					*args_obj_ref = Shared::new(config_obj);
				}
				Ok(())
			}) {
				Ok(()) => {}
				// catch (Exception e)
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					// LOG.error(msg, e): message, then the throwable's stack trace (DIVERGENCES.md
					// `Utils.getStackTrace` fixed frame form).
					tracing::error!(
						"Config load failed, continue with default values\n{}",
						utils::get_full_stack_trace(&e)
					);
				}
				Err(e) => {
					let _: JResultUnit = e.rethrow();
				}
			}
		}
	}
	// verify result object
	args_obj.get_ref().verify();
	apply_args(&mut args_obj.get());

	// save config if requested
	let save_config_set = args_obj.get_ref().save_config.is_some();
	if save_config_set {
		save_config(&args_obj.get_ref(), config_adapter);
		return None;
	}
	Some(args_obj)
}

/// `e.rethrow()` in a `catch` whose Java body cannot return a value: an unchecked throwable
/// unwinds; `catch (Exception e)` already took every checked one.
type JResultUnit = jadx_java::java::JResult<()>;

/// Java `private static <T extends JadxCLIArgs> void applyArgs(T argsObj)`.
fn apply_args(args_obj: &mut JadxCLIArgs) {
	// apply log levels
	log_helper::init_log_level(args_obj);
	log_helper::apply_log_levels();
}

/// Java `private static void printFilesAndDirs(String defaultConfigFileName)`.
fn print_files_and_dirs(default_config_file_name: &JStr) {
	println!("Files and directories used by jadx:");
	let abs = |p: std::path::PathBuf| std::path::absolute(&p).unwrap_or(p).display().to_string();
	println!(
		" - default config file: {}",
		abs(jadx_common_files::get_config_dir().join(default_config_file_name.to_string_lossy()))
	);
	println!(" - config directory:    {}", abs(jadx_common_files::get_config_dir()));
	println!(" - cache directory:     {}", abs(jadx_common_files::get_cache_dir()));
	println!(
		" - temp directory:      {}",
		abs(jadx_temp_files::get_temp_root_dir().parent().expect("NPE: getParent()").to_path_buf())
	);
}

/// Java `private static <T extends JadxCLIArgs> void saveConfig(T argsObj, @Nullable JadxConfigAdapter<T> configAdapter)`.
fn save_config(args_obj: &JadxCLIArgs, config_adapter: Option<&mut JadxConfigAdapter<JadxCLIArgs>>) {
	let Some(config_adapter) = config_adapter else {
		throw(jadx_runtime_exception::new_string(Some(JStr::from(
			"Config adapter set to null, can't save config",
		))));
	};
	// JAVA: argsObj.saveConfig is non-null here (the only caller checks `!= null`).
	config_adapter.use_config_ref(args_obj.save_config.clone().expect("NPE: saveConfig"));
	config_adapter.save(args_obj);
	let config_path: &Path = config_adapter.get_config_path().expect("NPE: configPath");
	println!("Config saved to {}", config_path.to_absolute_path().to_jstring());
}

/// Java `public enum CallGraphSaveMode`.
#[allow(clippy::upper_case_acronyms)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CallGraphSaveMode {
	NONE,
	DOT,
	JSON,
}

impl JavaEnum for CallGraphSaveMode {
	const VALUES: &'static [Self] = &[CallGraphSaveMode::NONE, CallGraphSaveMode::DOT, CallGraphSaveMode::JSON];

	fn ordinal(self) -> usize {
		self as usize
	}
}

impl CallGraphSaveMode {
	/// Java compiler-generated `CallGraphSaveMode.valueOf(String)` (`Enum.valueOf`): exact name
	/// lookup; a miss throws `IllegalArgumentException` with the JDK message.
	pub fn value_of(name: JStr) -> CallGraphSaveMode {
		for &e in Self::VALUES {
			if name == e.name() {
				return e;
			}
		}
		jadx_java::jthrow!(
			jadx_java::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION,
			"No enum constant jadx.cli.JadxCLIArgs.CallGraphSaveMode.{}",
			name
		);
	}

	/// Java `Enum.name()`.
	pub fn name(self) -> &'static str {
		match self {
			CallGraphSaveMode::NONE => "NONE",
			CallGraphSaveMode::DOT => "DOT",
			CallGraphSaveMode::JSON => "JSON",
		}
	}

	/// Java `Enum.toString()` (not overridden: `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

/// Java `static class RenameConverter implements IStringConverter<Set<RenameEnum>>`.
pub struct RenameConverter {
	param_name: JStr,
}

impl RenameConverter {
	/// Java `RenameConverter(String paramName)`.
	pub fn new(param_name: JStr) -> RenameConverter {
		RenameConverter { param_name }
	}

	/// Java `@Override public Set<RenameEnum> convert(String value)`.
	pub fn convert(&self, value: &JStr) -> EnumSet<RenameEnum> {
		if value.equals_ignore_case(&JStr::from("NONE")) {
			return EnumSet::none_of();
		}
		if value.equals_ignore_case(&JStr::from("ALL")) {
			return rename_enum_all_of();
		}
		let mut set: EnumSet<RenameEnum> = EnumSet::none_of();
		for s in value.split(&JStr::from(",")) {
			match java_try(|| {
				set.add(RenameEnum::value_of(s.trim().to_upper_case_root()));
				Ok(())
			}) {
				Ok(()) => {}
				// catch (Exception e)
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					let mut msg = JStrBuilder::new();
					msg.append_char(b'\'' as u16);
					msg.append(&s);
					msg.append_str("' is unknown for parameter ");
					msg.append(&self.param_name);
					msg.append_str(", possible values are ");
					msg.append(&enum_values_string(RenameEnum::VALUES, RenameEnum::name));
					throw(jadx_args_validate_exception::new_string(Some(msg.build())));
				}
				Err(e) => {
					let _: JResultUnit = e.rethrow();
				}
			}
		}
		set
	}
}

/// Java `public static class CommentsLevelConverter extends BaseEnumConverter<CommentsLevel>`.
pub struct CommentsLevelConverter;

impl CommentsLevelConverter {
	/// `super(CommentsLevel::valueOf, CommentsLevel::values);`
	#[allow(clippy::new_ret_no_self)]
	pub fn new() -> BaseEnumConverter<CommentsLevel> {
		BaseEnumConverter::new_kind(
			BaseEnumConverterKind::CommentsLevelConverter,
			Box::new(CommentsLevel::value_of),
			Box::new(|| CommentsLevel::VALUES.into()),
			CommentsLevel::name,
		)
	}
}

/// Java `public static class UseKotlinMethodsForVarNamesConverter extends BaseEnumConverter<UseKotlinMethodsForVarNames>`.
pub struct UseKotlinMethodsForVarNamesConverter;

impl UseKotlinMethodsForVarNamesConverter {
	/// `super(UseKotlinMethodsForVarNames::valueOf, UseKotlinMethodsForVarNames::values);`
	#[allow(clippy::new_ret_no_self)]
	pub fn new() -> BaseEnumConverter<UseKotlinMethodsForVarNames> {
		BaseEnumConverter::new_kind(
			BaseEnumConverterKind::UseKotlinMethodsForVarNamesConverter,
			Box::new(UseKotlinMethodsForVarNames::value_of),
			Box::new(|| UseKotlinMethodsForVarNames::VALUES.into()),
			UseKotlinMethodsForVarNames::name,
		)
	}
}

/// Java `public static class DeobfuscationMapFileModeConverter extends BaseEnumConverter<GeneratedRenamesMappingFileMode>`.
pub struct DeobfuscationMapFileModeConverter;

impl DeobfuscationMapFileModeConverter {
	/// `super(GeneratedRenamesMappingFileMode::valueOf, GeneratedRenamesMappingFileMode::values);`
	#[allow(clippy::new_ret_no_self)]
	pub fn new() -> BaseEnumConverter<GeneratedRenamesMappingFileMode> {
		BaseEnumConverter::new_kind(
			BaseEnumConverterKind::DeobfuscationMapFileModeConverter,
			Box::new(GeneratedRenamesMappingFileMode::value_of),
			Box::new(|| GeneratedRenamesMappingFileMode::VALUES.into()),
			GeneratedRenamesMappingFileMode::name,
		)
	}
}

/// Java `public static class ResourceNameSourceConverter extends BaseEnumConverter<ResourceNameSource>`.
pub struct ResourceNameSourceConverter;

impl ResourceNameSourceConverter {
	/// `super(ResourceNameSource::valueOf, ResourceNameSource::values);`
	#[allow(clippy::new_ret_no_self)]
	pub fn new() -> BaseEnumConverter<ResourceNameSource> {
		BaseEnumConverter::new_kind(
			BaseEnumConverterKind::ResourceNameSourceConverter,
			Box::new(ResourceNameSource::value_of),
			Box::new(|| ResourceNameSource::VALUES.into()),
			ResourceNameSource::name,
		)
	}
}

/// Java `public static class UseSourceNameAsClassNameConverter extends BaseEnumConverter<UseSourceNameAsClassNameAlias>`.
pub struct UseSourceNameAsClassNameConverter;

impl UseSourceNameAsClassNameConverter {
	/// `super(UseSourceNameAsClassNameAlias::valueOf, UseSourceNameAsClassNameAlias::values);`
	#[allow(clippy::new_ret_no_self)]
	pub fn new() -> BaseEnumConverter<UseSourceNameAsClassNameAlias> {
		BaseEnumConverter::new_kind(
			BaseEnumConverterKind::UseSourceNameAsClassNameConverter,
			Box::new(UseSourceNameAsClassNameAlias::value_of),
			Box::new(|| UseSourceNameAsClassNameAlias::VALUES.into()),
			UseSourceNameAsClassNameAlias::name,
		)
	}
}

/// Java `public static class DecompilationModeConverter extends BaseEnumConverter<DecompilationMode>`.
pub struct DecompilationModeConverter;

impl DecompilationModeConverter {
	/// `super(DecompilationMode::valueOf, DecompilationMode::values);`
	#[allow(clippy::new_ret_no_self)]
	pub fn new() -> BaseEnumConverter<DecompilationMode> {
		BaseEnumConverter::new_kind(
			BaseEnumConverterKind::DecompilationModeConverter,
			Box::new(DecompilationMode::value_of),
			Box::new(|| DecompilationMode::VALUES.into()),
			DecompilationMode::name,
		)
	}
}

/// Java `public static class ExportGradleTypeConverter extends BaseEnumConverter<ExportGradleType>`.
pub struct ExportGradleTypeConverter;

impl ExportGradleTypeConverter {
	/// `super(ExportGradleType::valueOf, ExportGradleType::values);`
	#[allow(clippy::new_ret_no_self)]
	pub fn new() -> BaseEnumConverter<ExportGradleType> {
		BaseEnumConverter::new_kind(
			BaseEnumConverterKind::ExportGradleTypeConverter,
			Box::new(ExportGradleType::value_of),
			Box::new(|| ExportGradleType::VALUES.into()),
			ExportGradleType::name,
		)
	}
}

/// Java `public static class LogLevelConverter extends BaseEnumConverter<LogHelper.LogLevelEnum>`.
pub struct LogLevelConverter;

impl LogLevelConverter {
	/// `super(LogHelper.LogLevelEnum::valueOf, LogHelper.LogLevelEnum::values);`
	#[allow(clippy::new_ret_no_self)]
	pub fn new() -> BaseEnumConverter<LogLevelEnum> {
		BaseEnumConverter::new_kind(
			BaseEnumConverterKind::LogLevelConverter,
			Box::new(LogLevelEnum::value_of),
			Box::new(|| LogLevelEnum::VALUES.into()),
			LogLevelEnum::name,
		)
	}
}

/// Java `public static class IntegerFormatConverter extends BaseEnumConverter<IntegerFormat>`.
pub struct IntegerFormatConverter;

impl IntegerFormatConverter {
	/// `super(IntegerFormat::valueOf, IntegerFormat::values);`
	#[allow(clippy::new_ret_no_self)]
	pub fn new() -> BaseEnumConverter<IntegerFormat> {
		BaseEnumConverter::new_kind(
			BaseEnumConverterKind::IntegerFormatConverter,
			Box::new(IntegerFormat::value_of),
			Box::new(|| IntegerFormat::VALUES.into()),
			IntegerFormat::name,
		)
	}
}

/// Java `public static class CallGraphSaveModeConverter extends BaseEnumConverter<CallGraphSaveMode>`.
pub struct CallGraphSaveModeConverter;

impl CallGraphSaveModeConverter {
	/// `super(CallGraphSaveMode::valueOf, CallGraphSaveMode::values);`
	#[allow(clippy::new_ret_no_self)]
	pub fn new() -> BaseEnumConverter<CallGraphSaveMode> {
		BaseEnumConverter::new_kind(
			BaseEnumConverterKind::CallGraphSaveModeConverter,
			Box::new(CallGraphSaveMode::value_of),
			Box::new(|| CallGraphSaveMode::VALUES.into()),
			CallGraphSaveMode::name,
		)
	}
}

/// Java `public abstract static class BaseEnumConverter<E extends Enum<E>> implements IStringConverter<E>`.
///
/// Abstract base (PORTING.md resolved questions 2/5): `kind` records the subclass; the subclasses
/// add no fields and override nothing, so every method body lives here.
pub struct BaseEnumConverter<E: Copy + 'static> {
	pub(crate) kind: BaseEnumConverterKind,
	parse: Box<dyn Fn(JStr) -> E>,
	values: Box<dyn Fn() -> Box<[E]>>,
	/// Java `Enum.name()` of `E` (the shared `JavaEnum` has no `name()`, see guide_gaps).
	name: fn(E) -> &'static str,
}

/// Subclasses of `BaseEnumConverter` (TYPES.tsv implementors); the base is abstract.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BaseEnumConverterKind {
	CommentsLevelConverter,
	UseKotlinMethodsForVarNamesConverter,
	DeobfuscationMapFileModeConverter,
	ResourceNameSourceConverter,
	UseSourceNameAsClassNameConverter,
	DecompilationModeConverter,
	ExportGradleTypeConverter,
	LogLevelConverter,
	IntegerFormatConverter,
	CallGraphSaveModeConverter,
}

impl<E: Copy + 'static> BaseEnumConverter<E> {
	/// Java `public BaseEnumConverter(Function<String, E> parse, Supplier<E[]> values)` (`super(..)`).
	pub(crate) fn new_kind(
		kind: BaseEnumConverterKind,
		parse: Box<dyn Fn(JStr) -> E>,
		values: Box<dyn Fn() -> Box<[E]>>,
		name: fn(E) -> &'static str,
	) -> BaseEnumConverter<E> {
		BaseEnumConverter { kind, parse, values, name }
	}

	/// Java `@Override public E convert(String value)`.
	pub fn convert(&self, value: &JStr) -> E {
		match java_try(|| Ok((self.parse)(string_as_enum_name(value)))) {
			Ok(v) => v,
			// catch (Exception e)
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let mut msg = JStrBuilder::new();
				msg.append_char(b'\'' as u16);
				msg.append(value);
				msg.append_str("' is unknown, possible values are: ");
				msg.append(&enum_values_string(&(self.values)(), self.name));
				throw(jadx_args_validate_exception::new_string(Some(msg.build())));
			}
			Err(e) => match e.rethrow() {
				Ok(v) => v,
				Err(e) => throw(e),
			},
		}
	}
}

/// Java `public static String enumValuesString(Enum<?>[] values)`.
///
/// `name` is `Enum.name()` of the element type, passed explicitly because the shared `JavaEnum`
/// has no `name()` (see guide_gaps).
pub fn enum_values_string<E: Copy>(values: &[E], name: fn(E) -> &'static str) -> JStr {
	// Stream.of(values).map(v -> v.name().replace('_', '-').toLowerCase(Locale.ROOT))
	//     .collect(Collectors.joining(", "))
	let mut sb = JStrBuilder::new();
	let mut first = true;
	for &v in values {
		let s = JStr::from(name(v)).replace(&JStr::from("_"), &JStr::from("-")).to_lower_case_root();
		if !first {
			sb.append_str(", ");
		}
		first = false;
		sb.append(&s);
	}
	sb.build()
}

/// Java `private static String stringAsEnumName(String value)`.
fn string_as_enum_name(value: &JStr) -> JStr {
	// inverse of enumValuesString conversion
	value.replace(&JStr::from("-"), &JStr::from("_")).to_upper_case_root()
}

// ---------------------------------------------------------------------------------------------
// JCommander reflection (PORTING.md "External libraries": JCommander + reflection on the args
// class). The `@Parameter` / `@DynamicParameter` annotations above, as data: one entry per field
// in declaration order (`getDeclaredFields`), with `Field.get` / `Field.set` over the boxed view.
// ---------------------------------------------------------------------------------------------

/// `Enum.name()` of the ported enums used as option types (the shared `JavaEnum` has no `name()`).
trait EnumName: JavaEnum {
	fn enum_name(self) -> &'static str;
	fn enum_value_of(name: JStr) -> Self;
}

macro_rules! enum_name_impl {
	($($t:ty),*) => {$(
		impl EnumName for $t {
			fn enum_name(self) -> &'static str {
				self.name()
			}
			fn enum_value_of(name: JStr) -> Self {
				<$t>::value_of(name)
			}
		}
	)*};
}

enum_name_impl!(
	ExportGradleType,
	DecompilationMode,
	UserRenamesMappingsMode,
	GeneratedRenamesMappingFileMode,
	ResourceNameSource,
	UseSourceNameAsClassNameAlias,
	UseKotlinMethodsForVarNames,
	RenameEnum,
	IntegerFormat,
	CallGraphSaveMode,
	CommentsLevel,
	LogLevelEnum
);

/// `EnumSet.allOf(E.class)` as constant names.
fn enum_constants<E: EnumName>() -> Vec<&'static str> {
	E::VALUES.iter().map(|e| e.enum_name()).collect()
}

fn enum_jvalue<E: EnumName>(e: E) -> JValue {
	JValue::Enum(e.enum_name())
}

fn opt_enum_jvalue<E: EnumName>(e: Option<E>) -> JValue {
	match e {
		Some(e) => enum_jvalue(e),
		None => JValue::Null,
	}
}

fn jvalue_opt_enum<E: EnumName>(v: JValue) -> Option<E> {
	match v {
		JValue::Enum(name) => Some(E::enum_value_of(JStr::from(name))),
		JValue::Null => None,
		other => unreachable!("enum field set to {:?}", other),
	}
}

fn jvalue_enum<E: EnumName>(v: JValue) -> E {
	jvalue_opt_enum(v).expect("NPE: primitive-like enum field set to null")
}

fn opt_str_jvalue(v: &Option<JStr>) -> JValue {
	match v {
		Some(s) => JValue::Str(s.clone()),
		None => JValue::Null,
	}
}

fn jvalue_opt_str(v: JValue) -> Option<JStr> {
	match v {
		JValue::Str(s) => Some(s),
		JValue::Null => None,
		other => unreachable!("String field set to {:?}", other),
	}
}

fn jvalue_bool(v: JValue) -> bool {
	match v {
		JValue::Bool(b) => b,
		other => unreachable!("boolean field set to {:?}", other),
	}
}

fn jvalue_opt_bool(v: JValue) -> Option<bool> {
	match v {
		JValue::Bool(b) => Some(b),
		JValue::Null => None,
		other => unreachable!("Boolean field set to {:?}", other),
	}
}

fn jvalue_int(v: JValue) -> i32 {
	match v {
		JValue::Int(i) => i,
		other => unreachable!("int field set to {:?}", other),
	}
}

/// Null state of `JadxCLIArgs.renameFlags` after a Gson config load (see the field).
#[derive(Clone, Copy, PartialEq, Eq)]
enum RenameFlagsNull {
	No,
	/// the field itself is null
	Field,
	/// the `LinkedHashSet` contains a null element
	Element,
}

/// `EnumSet.allOf(RenameEnum.class)`.
fn rename_enum_all_of() -> EnumSet<RenameEnum> {
	let mut set = EnumSet::none_of();
	for &e in RenameEnum::VALUES {
		set.add(e);
	}
	set
}

/// JCommander instantiates `converter = XConverter.class` (no-arg constructor) per value.
macro_rules! enum_converter_fn {
	($fn_name:ident, $conv:ident) => {
		fn $fn_name(_option_name: &JStr, value: &JStr) -> JValue {
			enum_jvalue($conv::new().convert(value))
		}
	};
}
enum_converter_fn!(convert_call_graph_save_mode_converter, CallGraphSaveModeConverter);
enum_converter_fn!(convert_comments_level_converter, CommentsLevelConverter);
enum_converter_fn!(convert_decompilation_mode_converter, DecompilationModeConverter);
enum_converter_fn!(convert_deobfuscation_map_file_mode_converter, DeobfuscationMapFileModeConverter);
enum_converter_fn!(convert_export_gradle_type_converter, ExportGradleTypeConverter);
enum_converter_fn!(convert_integer_format_converter, IntegerFormatConverter);
enum_converter_fn!(convert_log_level_converter, LogLevelConverter);
enum_converter_fn!(convert_resource_name_source_converter, ResourceNameSourceConverter);
enum_converter_fn!(convert_use_kotlin_methods_for_var_names_converter, UseKotlinMethodsForVarNamesConverter);
enum_converter_fn!(convert_use_source_name_as_class_name_converter, UseSourceNameAsClassNameConverter);

/// `listConverter = RenameConverter.class`: instantiated with its `(String paramName)` constructor,
/// so it receives the option name.
fn rename_converter(option_name: &JStr, value: &JStr) -> JValue {
	let set = RenameConverter::new(option_name.clone()).convert(value);
	JValue::List(set.iter().map(enum_jvalue).collect())
}

static JADX_CLI_ARGS_FIELDS: [ParameterField; 61] = [
	ParameterField {
		name: "files",
		field_type: FieldType::List,
		annotation: ParameterAnnotation::Parameter(Parameter {
			description: "<input files> (.apk, .dex, .jar, .class, .smali, .zip, .aar, .arsc, .aab, .xapk, .apkm, .jadx.kts)",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "outDir",
		field_type: FieldType::String,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["-d", "--output-dir"],
			description: "output directory",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "outDirSrc",
		field_type: FieldType::String,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["-ds", "--output-dir-src"],
			description: "output directory for sources",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "outDirRes",
		field_type: FieldType::String,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["-dr", "--output-dir-res"],
			description: "output directory for resources",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "skipResources",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["-r", "--no-res"],
			description: "do not decode resources",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "skipSources",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["-s", "--no-src"],
			description: "do not decompile source code",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "threadsCount",
		field_type: FieldType::Int,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["-j", "--threads-count"],
			description: "processing threads count",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "singleClass",
		field_type: FieldType::String,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--single-class"],
			description: "decompile a single class, full name, raw or alias",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "singleClassOutput",
		field_type: FieldType::String,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--single-class-output"],
			description: "file or dir for write if decompile a single class",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "outputFormat",
		field_type: FieldType::String,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--output-format"],
			description: "can be 'java' or 'json'",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "exportAsGradleProject",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["-e", "--export-gradle"],
			description: "save as gradle project (set '--export-gradle-type' to 'auto')",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "exportGradleType",
		field_type: FieldType::Enum(enum_constants::<ExportGradleType>),
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--export-gradle-type"],
			description: "Gradle project template for export:\n 'auto' - detect automatically\n 'android-app' - Android Application (apk)\n 'android-library' - Android Library (aar)\n 'simple-java' - simple Java",
			converter: Some(convert_export_gradle_type_converter),
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "decompilationMode",
		field_type: FieldType::Enum(enum_constants::<DecompilationMode>),
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["-m", "--decompilation-mode"],
			description: "code output mode:\n 'auto' - trying best options (default)\n 'restructure' - restore code structure (normal java code)\n 'simple' - simplified instructions (linear, with goto's)\n 'fallback' - raw instructions without modifications",
			converter: Some(convert_decompilation_mode_converter),
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "showInconsistentCode",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--show-bad-code"],
			description: "show inconsistent code (incorrectly decompiled)",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "skipXmlPrettyPrint",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--no-xml-pretty-print"],
			description: "do not prettify XML",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "useImports",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--no-imports"],
			description: "disable use of imports, always write entire package name",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "debugInfo",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--no-debug-info"],
			description: "disable debug info parsing and processing",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "addDebugLines",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--add-debug-lines"],
			description: "add comments with debug line numbers if available",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "inlineAnonymousClasses",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--no-inline-anonymous"],
			description: "disable anonymous classes inline",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "inlineMethods",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--no-inline-methods"],
			description: "disable methods inline",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "moveInnerClasses",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--no-move-inner-classes"],
			description: "disable move inner classes into parent",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "allowInlineKotlinLambda",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--no-inline-kotlin-lambda"],
			description: "disable inline for Kotlin lambdas",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "extractFinally",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--no-finally"],
			description: "don't extract finally block",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "restoreSwitchOverString",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--no-restore-switch-over-string"],
			description: "don't restore switch over string",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "replaceConsts",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--no-replace-consts"],
			description: "don't replace constant value with matching constant field",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "escapeUnicode",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--escape-unicode"],
			description: "escape non latin characters in strings (with \\u)",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "respectBytecodeAccessModifiers",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--respect-bytecode-access-modifiers"],
			description: "don't change original access modifiers",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "userRenamesMappingsPath",
		field_type: FieldType::Path,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--mappings-path"],
			description: "deobfuscation mappings file or directory. Allowed formats: Tiny and Tiny v2 (both '.tiny'), Enigma (.mapping) or Enigma directory",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "userRenamesMappingsMode",
		field_type: FieldType::Enum(enum_constants::<UserRenamesMappingsMode>),
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--mappings-mode"],
			description: "set mode for handling the deobfuscation mapping file:\n 'read' - just read, user can always save manually (default)\n 'read-and-autosave-every-change' - read and autosave after every change\n 'read-and-autosave-before-closing' - read and autosave before exiting the app or closing the project\n 'ignore' - don't read or save (can be used to skip loading mapping files referenced in the project file)",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "deobfuscationOn",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--deobf"],
			description: "activate deobfuscation",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "deobfuscationMinLength",
		field_type: FieldType::Int,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--deobf-min"],
			description: "min length of name, renamed if shorter",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "deobfuscationMaxLength",
		field_type: FieldType::Int,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--deobf-max"],
			description: "max length of name, renamed if longer",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "deobfuscationWhitelistStr",
		field_type: FieldType::String,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--deobf-whitelist"],
			description: "space separated list of classes (full name) and packages (ends with '.*') to exclude from deobfuscation",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "generatedRenamesMappingFile",
		field_type: FieldType::String,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--deobf-cfg-file"],
			description: "deobfuscation mappings file used for JADX auto-generated names (in the JOBF file format), default: same dir and name as input file with '.jobf' extension",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "generatedRenamesMappingFileMode",
		field_type: FieldType::Enum(enum_constants::<GeneratedRenamesMappingFileMode>),
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--deobf-cfg-file-mode"],
			description: "set mode for handling the JADX auto-generated names' deobfuscation map file:\n 'read' - read if found, don't save (default)\n 'read-or-save' - read if found, save otherwise (don't overwrite)\n 'overwrite' - don't read, always save\n 'ignore' - don't read and don't save",
			converter: Some(convert_deobfuscation_map_file_mode_converter),
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "deobfuscationUseSourceNameAsAlias",
		field_type: FieldType::BooleanBoxed,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--deobf-use-sourcename"],
			description: "use source file name as class name alias.\nDEPRECATED, use \"--use-source-name-as-class-name-alias\" instead",
			hidden: true,
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "resourceNameSource",
		field_type: FieldType::Enum(enum_constants::<ResourceNameSource>),
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--deobf-res-name-source"],
			description: "better name source for resources:\n 'auto' - automatically select best name (default)\n 'resources' - use resources names\n 'code' - use R class fields names",
			converter: Some(convert_resource_name_source_converter),
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "useSourceNameAsClassNameAlias",
		field_type: FieldType::Enum(enum_constants::<UseSourceNameAsClassNameAlias>),
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--use-source-name-as-class-name-alias"],
			description: "use source name as class name alias:\n 'always' - always use source name if it's available\n 'if-better' - use source name if it seems better than the current one\n 'never' - never use source name, even if it's available",
			converter: Some(convert_use_source_name_as_class_name_converter),
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "sourceNameRepeatLimit",
		field_type: FieldType::Int,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--source-name-repeat-limit"],
			description: "allow using source name if it appears less than a limit number",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "useKotlinMethodsForVarNames",
		field_type: FieldType::Enum(enum_constants::<UseKotlinMethodsForVarNames>),
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--use-kotlin-methods-for-var-names"],
			description: "use kotlin intrinsic methods to rename variables, values: disable, apply, apply-and-hide",
			converter: Some(convert_use_kotlin_methods_for_var_names_converter),
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "useHeadersForDetectResourceExtensions",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--use-headers-for-detect-resource-extensions"],
			description: "Use headers for detect resource extensions if resource obfuscated",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "renameFlags",
		field_type: FieldType::Set,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--rename-flags"],
			description: "fix options (comma-separated list of):\n 'case' - fix case sensitivity issues (according to --fs-case-sensitive option),\n 'valid' - rename java identifiers to make them valid,\n 'printable' - remove non-printable chars from identifiers,\nor single 'none' - to disable all renames\nor single 'all' - to enable all (default)",
			list_converter: Some(rename_converter),
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "integerFormat",
		field_type: FieldType::Enum(enum_constants::<IntegerFormat>),
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--integer-format"],
			description: "how integers are displayed:\n 'auto' - automatically select (default)\n 'decimal' - use decimal\n 'hexadecimal' - use hexadecimal",
			converter: Some(convert_integer_format_converter),
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "typeUpdatesLimitCount",
		field_type: FieldType::Int,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--type-update-limit"],
			description: "type update limit count (per one instruction)",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "fsCaseSensitive",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--fs-case-sensitive"],
			description: "treat filesystem as case sensitive, false by default",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "cfgOutput",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--cfg"],
			description: "save methods control flow graph to dot file",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "rawCfgOutput",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--raw-cfg"],
			description: "save methods control flow graph (use raw instructions)",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "callGraphSaveMode",
		field_type: FieldType::Enum(enum_constants::<CallGraphSaveMode>),
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--call-graph"],
			description: "save app call graph in format: 'dot' or 'json'",
			converter: Some(convert_call_graph_save_mode_converter),
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "fallbackMode",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["-f", "--fallback"],
			description: "set '--decompilation-mode' to 'fallback' (deprecated)",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "useDx",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--use-dx"],
			description: "use dx/d8 to convert java bytecode",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "commentsLevel",
		field_type: FieldType::Enum(enum_constants::<CommentsLevel>),
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--comments-level"],
			description: "set code comments level, values: error, warn, info, debug, user-only, none",
			converter: Some(convert_comments_level_converter),
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "logLevel",
		field_type: FieldType::Enum(enum_constants::<LogLevelEnum>),
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--log-level"],
			description: "set log level, values: quiet, progress, error, warn, info, debug",
			converter: Some(convert_log_level_converter),
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "verbose",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["-v", "--verbose"],
			description: "verbose output (set --log-level to DEBUG)",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "quiet",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["-q", "--quiet"],
			description: "turn off output (set --log-level to QUIET)",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "disablePlugins",
		field_type: FieldType::String,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--disable-plugins"],
			description: "comma separated list of plugin ids to disable",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "config",
		field_type: FieldType::String,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--config"],
			description: "load configuration from file, <config-ref> can be:\n path to '.json' file\n short name - uses file with this name from config directory\n 'none' - to disable config loading",
			default_value_description: "<config-ref>",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "saveConfig",
		field_type: FieldType::String,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--save-config"],
			description: "save current options into configuration file and exit, <config-ref> can be:\n empty - for default config\n path to '.json' file\n short name - file will be saved in config directory",
			default_value_description: "<config-ref>",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "printFiles",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--print-files"],
			description: "print files and directories used by jadx (config, cache, temp)",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "printVersion",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["--version"],
			description: "print jadx version",
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "printHelp",
		field_type: FieldType::Boolean,
		annotation: ParameterAnnotation::Parameter(Parameter {
			names: &["-h", "--help"],
			description: "print this help",
			help: true,
			..Parameter::DEFAULT
		}),
	},
	ParameterField {
		name: "pluginOptions",
		field_type: FieldType::Map,
		annotation: ParameterAnnotation::DynamicParameter(DynamicParameter {
			names: &["-P"],
			description: "Plugin options",
			hidden: true,
			..DynamicParameter::DEFAULT
		}),
	},
];

impl JCommanderObject for JadxCLIArgs {
	fn parameter_fields(&self) -> &'static [ParameterField] {
		&JADX_CLI_ARGS_FIELDS
	}

	fn jc_get(&self, name: &str) -> JValue {
		match name {
			"files" => JValue::List(self.files.iter().map(|f| JValue::Str(f.clone())).collect()),
			"outDir" => opt_str_jvalue(&self.out_dir),
			"outDirSrc" => opt_str_jvalue(&self.out_dir_src),
			"outDirRes" => opt_str_jvalue(&self.out_dir_res),
			"skipResources" => JValue::Bool(self.skip_resources),
			"skipSources" => JValue::Bool(self.skip_sources),
			"threadsCount" => JValue::Int(self.threads_count),
			"singleClass" => opt_str_jvalue(&self.single_class),
			"singleClassOutput" => opt_str_jvalue(&self.single_class_output),
			"outputFormat" => JValue::Str(self.output_format.clone()),
			"exportAsGradleProject" => JValue::Bool(self.export_as_gradle_project),
			"exportGradleType" => opt_enum_jvalue(self.export_gradle_type),
			"decompilationMode" => opt_enum_jvalue(self.decompilation_mode),
			"showInconsistentCode" => JValue::Bool(self.show_inconsistent_code),
			"skipXmlPrettyPrint" => JValue::Bool(self.skip_xml_pretty_print),
			"useImports" => JValue::Bool(self.use_imports),
			"debugInfo" => JValue::Bool(self.debug_info),
			"addDebugLines" => JValue::Bool(self.add_debug_lines),
			"inlineAnonymousClasses" => JValue::Bool(self.inline_anonymous_classes),
			"inlineMethods" => JValue::Bool(self.inline_methods),
			"moveInnerClasses" => JValue::Bool(self.move_inner_classes),
			"allowInlineKotlinLambda" => JValue::Bool(self.allow_inline_kotlin_lambda),
			"extractFinally" => JValue::Bool(self.extract_finally),
			"restoreSwitchOverString" => JValue::Bool(self.restore_switch_over_string),
			"replaceConsts" => JValue::Bool(self.replace_consts),
			"escapeUnicode" => JValue::Bool(self.escape_unicode),
			"respectBytecodeAccessModifiers" => JValue::Bool(self.respect_bytecode_access_modifiers),
			"userRenamesMappingsPath" => self.user_renames_mappings_path.as_ref().map_or(JValue::Null, |p| JValue::Str(JStr::from(p.to_string_lossy().into_owned()))),
			"userRenamesMappingsMode" => opt_enum_jvalue(self.user_renames_mappings_mode),
			"deobfuscationOn" => JValue::Bool(self.deobfuscation_on),
			"deobfuscationMinLength" => JValue::Int(self.deobfuscation_min_length),
			"deobfuscationMaxLength" => JValue::Int(self.deobfuscation_max_length),
			"deobfuscationWhitelistStr" => JValue::Str(self.deobfuscation_whitelist_str.clone()),
			"generatedRenamesMappingFile" => opt_str_jvalue(&self.generated_renames_mapping_file),
			"generatedRenamesMappingFileMode" => opt_enum_jvalue(self.generated_renames_mapping_file_mode),
			"deobfuscationUseSourceNameAsAlias" => self.deobfuscation_use_source_name_as_alias.map_or(JValue::Null, JValue::Bool),
			"resourceNameSource" => opt_enum_jvalue(self.resource_name_source),
			"useSourceNameAsClassNameAlias" => opt_enum_jvalue(self.use_source_name_as_class_name_alias),
			"sourceNameRepeatLimit" => JValue::Int(self.source_name_repeat_limit),
			"useKotlinMethodsForVarNames" => opt_enum_jvalue(self.use_kotlin_methods_for_var_names),
			"useHeadersForDetectResourceExtensions" => JValue::Bool(self.use_headers_for_detect_resource_extensions),
			"renameFlags" => match self.rename_flags_null {
				RenameFlagsNull::Field => JValue::Null,
				// JAVA: `LinkedHashSet` keeps insertion order (null at its read position); the
				// EnumSet order is used here with the null element last.
				RenameFlagsNull::Element => {
					let mut items: Vec<JValue> = self.rename_flags.iter().map(enum_jvalue).collect();
					items.push(JValue::Null);
					JValue::List(items)
				}
				RenameFlagsNull::No => JValue::List(self.rename_flags.iter().map(enum_jvalue).collect()),
			},
			"integerFormat" => opt_enum_jvalue(self.integer_format),
			"typeUpdatesLimitCount" => JValue::Int(self.type_updates_limit_count),
			"fsCaseSensitive" => JValue::Bool(self.fs_case_sensitive),
			"cfgOutput" => JValue::Bool(self.cfg_output),
			"rawCfgOutput" => JValue::Bool(self.raw_cfg_output),
			"callGraphSaveMode" => opt_enum_jvalue(self.call_graph_save_mode),
			"fallbackMode" => JValue::Bool(self.fallback_mode),
			"useDx" => JValue::Bool(self.use_dx),
			"commentsLevel" => opt_enum_jvalue(self.comments_level),
			"logLevel" => opt_enum_jvalue(self.log_level),
			"verbose" => JValue::Bool(self.verbose),
			"quiet" => JValue::Bool(self.quiet),
			"disablePlugins" => JValue::Str(self.disable_plugins.clone()),
			"config" => JValue::Str(self.config.clone()),
			"saveConfig" => opt_str_jvalue(&self.save_config),
			"printFiles" => JValue::Bool(self.print_files),
			"printVersion" => JValue::Bool(self.print_version),
			"printHelp" => JValue::Bool(self.print_help),
			"pluginOptions" => JValue::Map(self.plugin_options.iter().map(|(k, v)| (k.clone(), JValue::Str(v.clone()))).collect()),
			_ => unreachable!("JadxCLIArgs has no field {}", name),
		}
	}

	fn jc_set(&mut self, name: &str, v: JValue) {
		match name {
			"files" => self.files = match v {
				JValue::List(items) => items.into_iter().map(|i| jvalue_opt_str(i).expect("NPE: list element")).collect(),
				other => unreachable!("List field set to {:?}", other),
			},
			"outDir" => self.out_dir = jvalue_opt_str(v),
			"outDirSrc" => self.out_dir_src = jvalue_opt_str(v),
			"outDirRes" => self.out_dir_res = jvalue_opt_str(v),
			"skipResources" => self.skip_resources = jvalue_bool(v),
			"skipSources" => self.skip_sources = jvalue_bool(v),
			"threadsCount" => self.threads_count = jvalue_int(v),
			"singleClass" => self.single_class = jvalue_opt_str(v),
			"singleClassOutput" => self.single_class_output = jvalue_opt_str(v),
			"outputFormat" => self.output_format = jvalue_opt_str(v).expect("NPE: String field set to null"),
			"exportAsGradleProject" => self.export_as_gradle_project = jvalue_bool(v),
			"exportGradleType" => self.export_gradle_type = jvalue_opt_enum(v),
			"decompilationMode" => self.decompilation_mode = jvalue_opt_enum(v),
			"showInconsistentCode" => self.show_inconsistent_code = jvalue_bool(v),
			"skipXmlPrettyPrint" => self.skip_xml_pretty_print = jvalue_bool(v),
			"useImports" => self.use_imports = jvalue_bool(v),
			"debugInfo" => self.debug_info = jvalue_bool(v),
			"addDebugLines" => self.add_debug_lines = jvalue_bool(v),
			"inlineAnonymousClasses" => self.inline_anonymous_classes = jvalue_bool(v),
			"inlineMethods" => self.inline_methods = jvalue_bool(v),
			"moveInnerClasses" => self.move_inner_classes = jvalue_bool(v),
			"allowInlineKotlinLambda" => self.allow_inline_kotlin_lambda = jvalue_bool(v),
			"extractFinally" => self.extract_finally = jvalue_bool(v),
			"restoreSwitchOverString" => self.restore_switch_over_string = jvalue_bool(v),
			"replaceConsts" => self.replace_consts = jvalue_bool(v),
			"escapeUnicode" => self.escape_unicode = jvalue_bool(v),
			"respectBytecodeAccessModifiers" => self.respect_bytecode_access_modifiers = jvalue_bool(v),
			"userRenamesMappingsPath" => self.user_renames_mappings_path = jvalue_opt_str(v).map(|s| PathBuf::from(s.to_string_lossy())),
			"userRenamesMappingsMode" => self.user_renames_mappings_mode = jvalue_opt_enum(v),
			"deobfuscationOn" => self.deobfuscation_on = jvalue_bool(v),
			"deobfuscationMinLength" => self.deobfuscation_min_length = jvalue_int(v),
			"deobfuscationMaxLength" => self.deobfuscation_max_length = jvalue_int(v),
			"deobfuscationWhitelistStr" => self.deobfuscation_whitelist_str = jvalue_opt_str(v).expect("NPE: String field set to null"),
			"generatedRenamesMappingFile" => self.generated_renames_mapping_file = jvalue_opt_str(v),
			"generatedRenamesMappingFileMode" => self.generated_renames_mapping_file_mode = jvalue_opt_enum(v),
			"deobfuscationUseSourceNameAsAlias" => self.deobfuscation_use_source_name_as_alias = jvalue_opt_bool(v),
			"resourceNameSource" => self.resource_name_source = jvalue_opt_enum(v),
			"useSourceNameAsClassNameAlias" => self.use_source_name_as_class_name_alias = jvalue_opt_enum(v),
			"sourceNameRepeatLimit" => self.source_name_repeat_limit = jvalue_int(v),
			"useKotlinMethodsForVarNames" => self.use_kotlin_methods_for_var_names = jvalue_opt_enum(v),
			"useHeadersForDetectResourceExtensions" => self.use_headers_for_detect_resource_extensions = jvalue_bool(v),
			"renameFlags" => {
				self.rename_flags = match v {
					JValue::List(items) => {
						let mut set = EnumSet::none_of();
						for i in items {
							set.add(jvalue_enum::<RenameEnum>(i));
						}
						set
					}
					other => unreachable!("Set field set to {:?}", other),
				};
				self.rename_flags_null = RenameFlagsNull::No;
			}
			"integerFormat" => self.integer_format = jvalue_opt_enum(v),
			"typeUpdatesLimitCount" => self.type_updates_limit_count = jvalue_int(v),
			"fsCaseSensitive" => self.fs_case_sensitive = jvalue_bool(v),
			"cfgOutput" => self.cfg_output = jvalue_bool(v),
			"rawCfgOutput" => self.raw_cfg_output = jvalue_bool(v),
			"callGraphSaveMode" => self.call_graph_save_mode = jvalue_opt_enum(v),
			"fallbackMode" => self.fallback_mode = jvalue_bool(v),
			"useDx" => self.use_dx = jvalue_bool(v),
			"commentsLevel" => self.comments_level = jvalue_opt_enum(v),
			"logLevel" => self.log_level = jvalue_opt_enum(v),
			"verbose" => self.verbose = jvalue_bool(v),
			"quiet" => self.quiet = jvalue_bool(v),
			"disablePlugins" => self.disable_plugins = jvalue_opt_str(v).expect("NPE: String field set to null"),
			"config" => self.config = jvalue_opt_str(v).expect("NPE: String field set to null"),
			"saveConfig" => self.save_config = jvalue_opt_str(v),
			"printFiles" => self.print_files = jvalue_bool(v),
			"printVersion" => self.print_version = jvalue_bool(v),
			"printHelp" => self.print_help = jvalue_bool(v),
			"pluginOptions" => self.plugin_options = match v {
				JValue::Map(entries) => {
					let mut map = HashMap::new();
					for (k, val) in entries {
						map.insert(k, jvalue_opt_str(val).expect("NPE: map value"));
					}
					map
				}
				other => unreachable!("Map field set to {:?}", other),
			},
			_ => unreachable!("JadxCLIArgs has no field {}", name),
		}
	}
}

// ---------------------------------------------------------------------------------------------
// Gson reflection (`JadxConfigAdapter`: `gson.toJson(configObject, JadxCLIArgs.class)` /
// `gson.fromJson(reader, JadxCLIArgs.class)`)
// ---------------------------------------------------------------------------------------------

/// `@JadxConfigExclude` (runtime-retained marker, read by `JadxConfigAdapter`'s exclusion strategy).
static JADX_CONFIG_EXCLUDE: [Annotation; 1] = [Annotation::Custom("JadxConfigExclude")];

/// Fields carrying `@JadxConfigExclude` (JadxCLIArgs.java).
const CONFIG_EXCLUDED_FIELDS: &[&str] = &[
	"files",
	"outDir",
	"outDirSrc",
	"outDirRes",
	"singleClass",
	"singleClassOutput",
	"generatedRenamesMappingFile",
	"verbose",
	"quiet",
	"disablePlugins",
	"config",
	"saveConfig",
	"printFiles",
	"printVersion",
	"printHelp",
];

/// Gson's `EnumTypeAdapter.read`: lookup by `name()` (no constant has `@SerializedName`), then by
/// `toString()`; an unknown string reads as `null`.
fn gson_read_enum<E: EnumName>(v: JValue, to_string: fn(E) -> JStr) -> Option<E> {
	let s: JStr = gson::read_enum_name(v)?;
	for &e in E::VALUES {
		if s == e.enum_name() {
			return Some(e);
		}
	}
	for &e in E::VALUES {
		if to_string(e) == s {
			return Some(e);
		}
	}
	None
}

/// `Enum.toString()` for the enums that don't override it.
fn enum_name_to_string<E: EnumName>(e: E) -> JStr {
	JStr::from(e.enum_name())
}

impl Reflect for JadxCLIArgs {
	/// `getDeclaredFields()` order (no superclass fields besides `Object`'s); `LOG` is static.
	fn get_fields(&self) -> Vec<JField> {
		JADX_CLI_ARGS_FIELDS
			.iter()
			.map(|f| {
				let annotations: &'static [Annotation] =
					if CONFIG_EXCLUDED_FIELDS.contains(&f.name) { &JADX_CONFIG_EXCLUDE } else { &[] };
				let value = match f.name {
					"userRenamesMappingsPath" => match &self.user_renames_mappings_path {
						None => JValue::Null,
						// JAVA: Gson has no adapter for `java.nio.file.Path`; the runtime type
						// `sun.nio.fs.UnixPath` gets the reflective adapter, whose
						// `ReflectionHelper.makeAccessible` fails on the closed `java.base` module.
						Some(_) => throw(JavaThrowable::new(
							&JSON_IO_EXCEPTION,
							"Failed making field 'sun.nio.fs.UnixPath#fs' accessible; either increase its visibility or write a custom TypeAdapter for its declaring type.\nSee https://github.com/google/gson/blob/main/Troubleshooting.md#reflection-inaccessible",
						)),
					},
					name => self.jc_get(name),
				};
				JField { name: f.name, annotations, value }
			})
			.collect()
	}

	/// `ReflectiveTypeAdapterFactory` field store, with Gson's per-type reading rules.
	fn set_field(&mut self, name: &str, v: JValue) {
		match name {
			"files" => gson::assign(&mut self.files, v),
			"outDir" => gson::assign(&mut self.out_dir, v),
			"outDirSrc" => gson::assign(&mut self.out_dir_src, v),
			"outDirRes" => gson::assign(&mut self.out_dir_res, v),
			"skipResources" => gson::assign(&mut self.skip_resources, v),
			"skipSources" => gson::assign(&mut self.skip_sources, v),
			"threadsCount" => gson::assign(&mut self.threads_count, v),
			"singleClass" => gson::assign(&mut self.single_class, v),
			"singleClassOutput" => gson::assign(&mut self.single_class_output, v),
			"outputFormat" => gson::assign(&mut self.output_format, v),
			"exportAsGradleProject" => gson::assign(&mut self.export_as_gradle_project, v),
			"exportGradleType" => self.export_gradle_type = gson_read_enum(v, |e: ExportGradleType| e.to_jstring()),
			"decompilationMode" => self.decompilation_mode = gson_read_enum(v, enum_name_to_string),
			"showInconsistentCode" => gson::assign(&mut self.show_inconsistent_code, v),
			"skipXmlPrettyPrint" => gson::assign(&mut self.skip_xml_pretty_print, v),
			"useImports" => gson::assign(&mut self.use_imports, v),
			"debugInfo" => gson::assign(&mut self.debug_info, v),
			"addDebugLines" => gson::assign(&mut self.add_debug_lines, v),
			"inlineAnonymousClasses" => gson::assign(&mut self.inline_anonymous_classes, v),
			"inlineMethods" => gson::assign(&mut self.inline_methods, v),
			"moveInnerClasses" => gson::assign(&mut self.move_inner_classes, v),
			"allowInlineKotlinLambda" => gson::assign(&mut self.allow_inline_kotlin_lambda, v),
			"extractFinally" => gson::assign(&mut self.extract_finally, v),
			"restoreSwitchOverString" => gson::assign(&mut self.restore_switch_over_string, v),
			"replaceConsts" => gson::assign(&mut self.replace_consts, v),
			"escapeUnicode" => gson::assign(&mut self.escape_unicode, v),
			"respectBytecodeAccessModifiers" => gson::assign(&mut self.respect_bytecode_access_modifiers, v),
			"userRenamesMappingsPath" => match v {
				JValue::Null => self.user_renames_mappings_path = None,
				// JAVA: the reflective adapter for the interface `Path` constructs before reading.
				_ => throw(JavaThrowable::new(
					&JSON_IO_EXCEPTION,
					"Interfaces can't be instantiated! Register an InstanceCreator or a TypeAdapter for this type. Interface name: java.nio.file.Path",
				)),
			},
			"userRenamesMappingsMode" => self.user_renames_mappings_mode = gson_read_enum(v, enum_name_to_string),
			"deobfuscationOn" => gson::assign(&mut self.deobfuscation_on, v),
			"deobfuscationMinLength" => gson::assign(&mut self.deobfuscation_min_length, v),
			"deobfuscationMaxLength" => gson::assign(&mut self.deobfuscation_max_length, v),
			"deobfuscationWhitelistStr" => gson::assign(&mut self.deobfuscation_whitelist_str, v),
			"generatedRenamesMappingFile" => gson::assign(&mut self.generated_renames_mapping_file, v),
			"generatedRenamesMappingFileMode" => {
				self.generated_renames_mapping_file_mode = gson_read_enum(v, enum_name_to_string)
			}
			"deobfuscationUseSourceNameAsAlias" => gson::assign(&mut self.deobfuscation_use_source_name_as_alias, v),
			"resourceNameSource" => self.resource_name_source = gson_read_enum(v, enum_name_to_string),
			"useSourceNameAsClassNameAlias" => {
				self.use_source_name_as_class_name_alias = gson_read_enum(v, enum_name_to_string)
			}
			"sourceNameRepeatLimit" => gson::assign(&mut self.source_name_repeat_limit, v),
			"useKotlinMethodsForVarNames" => {
				self.use_kotlin_methods_for_var_names = gson_read_enum(v, enum_name_to_string)
			}
			"useHeadersForDetectResourceExtensions" => {
				gson::assign(&mut self.use_headers_for_detect_resource_extensions, v)
			}
			"renameFlags" => match <Vec<Option<JValue>> as gson::FromJValue>::from_jvalue_nullable(v) {
				// JAVA: a JSON null stores null into the field (later uses NPE)
				None => {
					self.rename_flags = EnumSet::none_of();
					self.rename_flags_null = RenameFlagsNull::Field;
				}
				Some(items) => {
					// CollectionTypeAdapterFactory: the declared type is `Set`, so
					// ConstructorConstructor builds a `LinkedHashSet` (accepts null) and add(..)s each;
					// an unknown/null entry becomes a null element (NPE later in
					// buildEnumSetForRenameFlags).
					let mut set = EnumSet::none_of();
					let mut has_null = false;
					for i in items {
						match i.and_then(|i| gson_read_enum::<RenameEnum>(i, enum_name_to_string)) {
							Some(e) => {
								set.add(e);
							}
							None => has_null = true,
						}
					}
					self.rename_flags = set;
					self.rename_flags_null = if has_null { RenameFlagsNull::Element } else { RenameFlagsNull::No };
				}
			},
			"integerFormat" => self.integer_format = gson_read_enum(v, enum_name_to_string),
			"typeUpdatesLimitCount" => gson::assign(&mut self.type_updates_limit_count, v),
			"fsCaseSensitive" => gson::assign(&mut self.fs_case_sensitive, v),
			"cfgOutput" => gson::assign(&mut self.cfg_output, v),
			"rawCfgOutput" => gson::assign(&mut self.raw_cfg_output, v),
			"callGraphSaveMode" => self.call_graph_save_mode = gson_read_enum(v, enum_name_to_string),
			"fallbackMode" => gson::assign(&mut self.fallback_mode, v),
			"useDx" => gson::assign(&mut self.use_dx, v),
			"commentsLevel" => self.comments_level = gson_read_enum(v, enum_name_to_string),
			"logLevel" => self.log_level = gson_read_enum(v, enum_name_to_string),
			"verbose" => gson::assign(&mut self.verbose, v),
			"quiet" => gson::assign(&mut self.quiet, v),
			"disablePlugins" => gson::assign(&mut self.disable_plugins, v),
			"config" => gson::assign(&mut self.config, v),
			"saveConfig" => gson::assign(&mut self.save_config, v),
			"printFiles" => gson::assign(&mut self.print_files, v),
			"printVersion" => gson::assign(&mut self.print_version, v),
			"printHelp" => gson::assign(&mut self.print_help, v),
			// JAVA: Gson builds a `LinkedTreeMap` for the declared `Map<String, String>` (insertion
			// order); the Rust field is the ported `HashMap` (Java `HashMap` order).
			"pluginOptions" => gson::assign(&mut self.plugin_options, v),
			_ => unreachable!("JadxCLIArgs has no field {}", name),
		}
	}
}
