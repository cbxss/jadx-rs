// Ported from jadx-cli/src/main/java/jadx/cli/JCommanderWrapper.java

#![allow(unreachable_code)]

use jadx_core::api::jadx_decompiler;
use jadx_core::api::jadx_decompiler::JadxDecompiler;
use jadx_core::api::plugins::data::jadx_plugin_runtime_data::JadxPluginRuntimeData;
use jadx_core::api::plugins::jadx_plugin_info::JadxPluginInfo;
use jadx_core::api::plugins::options::jadx_plugin_options::JadxPluginOptions;
use jadx_core::api::plugins::options::option_description::OptionDescription;
use jadx_java::java::exceptions;
use jadx_java::java::exceptions::java_try;
use jadx_java::java::lang::JClass;
use jadx_java::java::reflect::{JField, JValue, Reflect};
use jadx_java::java::{JList, JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::cli::jadx_cli_args::JadxCLIArgs;
use crate::cli::jadx_cli_commands;
use crate::cli::log_helper;
use crate::cli::log_helper::LogLevelEnum;
// JAVA: com.beust.jcommander.{JCommander, JCommander.Builder, ParameterDescription}: PORTING.md
// "External libraries" maps JCommander to `jadx_cli::ext::jcommander` (hand-written shared core,
// not written yet). `JCommander.Builder` uses the name `JCommanderBuilder`, as in
// `jadx_cli_commands.rs`. The library calls themselves stay `todo!` until that module exists
// (see guide_gaps). Java reflection (`Field`) is `jadx_java::java::reflect`.
use crate::ext::jcommander::{JCommander, JCommanderBuilder, ParameterDescription};

/// Java `public class JCommanderWrapper`. TYPES.tsv: scope `value`, equality `identity`.
pub struct JCommanderWrapper {
	/// Java `private final JCommander jc`.
	jc: JCommander,
	/// Java `private final JadxCLIArgs argsObj`. OWNERSHIP.tsv: `JadxCLIArgs` by value. The wrapper
	/// owns the object; `JadxCLIArgs.processArgs` (same package) keeps using it through this field
	/// after `parse` filled it, so it is `pub(crate)`.
	pub(crate) args_obj: JadxCLIArgs,
}

impl JCommanderWrapper {
	/// Java `public JCommanderWrapper(JadxCLIArgs argsObj)`.
	pub fn new(args_obj: JadxCLIArgs) -> JCommanderWrapper {
		let mut builder: JCommanderBuilder =
			todo!("JCommanderWrapper.java:34: JCommander.newBuilder().addObject(argsObj) (com.beust.jcommander not in TYPES.tsv)");
		todo!("JCommanderWrapper.java:35: builder.acceptUnknownOptions(true) (com.beust.jcommander not in TYPES.tsv)"); // workaround for "default" command
		jadx_cli_commands::append(&mut builder);
		let jc: JCommander = todo!("JCommanderWrapper.java:37: builder.build() (com.beust.jcommander not in TYPES.tsv)");
		JCommanderWrapper { jc, args_obj }
	}

	/// Java `public boolean parse(String[] args)`.
	pub fn parse(&mut self, args: &[JStr]) -> bool {
		let result = java_try(|| {
			let fixed_args = self.fix_args_for_empty_save_config(args);
			let _ = &fixed_args;
			todo!("JCommanderWrapper.java:44: jc.parse(fixedArgs) (com.beust.jcommander not in TYPES.tsv)");
			Self::apply_files(&self.jc, &mut self.args_obj);
			Ok(true)
		});
		match result {
			Ok(v) => v,
			Err(e) if todo!("JCommanderWrapper.java:47: catch (ParameterException e) needs a ThrowableClass for com.beust.jcommander.ParameterException (not in TYPES.tsv)") => {
				// JAVA: System.err.println("Arguments parse error: " + e.getMessage())
				let mut msg = JStrBuilder::new();
				msg.append_str("Arguments parse error: ");
				append_nullable(&mut msg, e.get_message());
				eprintln!("{}", msg.build());
				false
			}
			Err(e) => exceptions::throw(e),
		}
	}

	/// Java `public void overrideProvided(JadxCLIArgs obj)`.
	pub fn override_provided(&self, obj: &mut JadxCLIArgs) {
		Self::apply_files(&self.jc, obj);
		todo!(
			"JCommanderWrapper.java:55: for (ParameterDescription parameter : jc.getParameters()) {{ if (parameter.isAssigned()) overrideProperty(obj, parameter); }} (com.beust.jcommander not in TYPES.tsv)"
		);
	}

	/// Java `public boolean processCommands()`.
	pub fn process_commands(&self) -> bool {
		let parsed_command: Option<JStr> =
			todo!("JCommanderWrapper.java:63: jc.getParsedCommand() (com.beust.jcommander not in TYPES.tsv)");
		let parsed_command = match parsed_command {
			None => return false,
			Some(c) => c,
		};
		jadx_cli_commands::process(self, &self.jc, &parsed_command)
	}

	/// The main parameter parsing doesn't work if accepting unknown options
	///
	/// Java instance method `applyFiles(JadxCLIArgs argsObj)`; it only reads `this.jc`, so `jc` is
	/// passed explicitly: `parse` calls it with `self.args_obj`, a mutable borrow of `self`.
	fn apply_files(jc: &JCommander, args_obj: &mut JadxCLIArgs) {
		let _ = jc;
		let unknown_options: Vec<JStr> =
			todo!("JCommanderWrapper.java:74: jc.getUnknownOptions() (com.beust.jcommander not in TYPES.tsv)");
		args_obj.set_files(unknown_options);
	}

	/// Workaround to allow empty value (i.e. zero arity) for '--save-config' option
	/// Insert empty string arg if another option start right after this one, or it is a last one.
	fn fix_args_for_empty_save_config(&self, args: &[JStr]) -> Vec<JStr> {
		let len = args.len() as i32;
		let mut i: i32 = 0;
		while i < len {
			let arg = &args[i as usize];
			if *arg == JStr::from("--save-config") {
				let next = i + 1;
				if next == len {
					return insert_empty_arg(args, next, true);
				}
				if next < len {
					let next_arg = &args[next as usize];
					if next_arg.starts_with(&JStr::from("-")) {
						return insert_empty_arg(args, next, false);
					}
				}
				break;
			}
			i += 1;
		}
		args.to_vec()
	}

	/// Java `public void printUsage()`.
	pub fn print_usage(&self) {
		log_helper::set_log_level(LogLevelEnum::ERROR); // mute logger while printing help

		// print usage in not sorted fields order (by default sorted by description)
		// JAVA: PrintStream out = System.out;
		println!();
		{
			let mut line = JStrBuilder::new();
			line.append_str("jadx - dex to java decompiler, version: ");
			line.append(&jadx_decompiler::get_version());
			println!("{}", line.build());
		}
		println!();
		{
			let main_parameter_description: JStr =
				todo!("JCommanderWrapper.java:141: jc.getMainParameterDescription() (com.beust.jcommander not in TYPES.tsv)");
			let mut line = JStrBuilder::new();
			line.append_str("usage: jadx [command] [options] ");
			line.append(&main_parameter_description);
			println!("{}", line.build());
		}

		println!("commands (use '<command> --help' for command options):");
		todo!(
			"JCommanderWrapper.java:144: for (String command : jc.getCommands().keySet()) out.println(\"  \" + command + \"\\t  - \" + jc.getUsageFormatter().getCommandDescription(command)) (com.beust.jcommander not in TYPES.tsv)"
		);
		println!();

		let max_names_len = print_options(&self.jc, true);
		println!("{}", self.append_plugin_options(max_names_len));
		println!();
		println!("Environment variables:");
		println!("  JADX_DISABLE_XML_SECURITY - set to 'true' to disable all security checks for XML files");
		println!("  JADX_DISABLE_ZIP_SECURITY - set to 'true' to disable all security checks for zip files");
		println!("  JADX_ZIP_MAX_ENTRIES_COUNT - maximum allowed number of entries in zip files (default: 100 000)");
		println!("  JADX_CONFIG_DIR - custom config directory, using system by default");
		println!("  JADX_CACHE_DIR - custom cache directory, using system by default");
		println!("  JADX_TMP_DIR - custom temp directory, using system by default");
		println!();
		println!("Examples:");
		println!("  jadx -d out classes.dex");
		println!("  jadx --rename-flags \"none\" classes.dex");
		println!("  jadx --rename-flags \"valid, printable\" classes.dex");
		println!("  jadx --log-level ERROR app.apk");
		println!("  jadx -Pdex-input.verify-checksum=no app.apk");
	}

	/// Java `public void printUsage(JCommander subCommander)`.
	pub fn print_usage_j_commander(&self, sub_commander: &JCommander) {
		// JAVA: PrintStream out = System.out;
		let program_name: JStr =
			todo!("JCommanderWrapper.java:170: subCommander.getProgramName() (com.beust.jcommander not in TYPES.tsv)");
		let mut line = JStrBuilder::new();
		line.append_str("usage: ");
		line.append(&program_name);
		line.append_str(" [options]");
		println!("{}", line.build());
		print_options(sub_commander, false);
	}

	/// Java `private String appendPluginOptions(int maxNamesLen)`.
	fn append_plugin_options(&self, max_names_len: i32) -> JStr {
		let mut sb = JStrBuilder::new();
		// load and init all options plugins to print all options
		// JAVA: try (JadxDecompiler decompiler = new JadxDecompiler(argsObj.toJadxArgs())) { .. }
		let jadx_args = self.args_obj.to_jadx_args();
		let mut decompiler = JadxDecompiler::new_jadx_args(jadx_args);
		let body_result = java_try(|| {
			// JAVA: JadxPluginManager pluginManager = decompiler.getPluginManager();
			// pluginManager.load(decompiler.getArgs().getPluginLoader());
			// Both are reached through the decompiler: `get_plugin_manager_mut()` and
			// `get_args_mut().get_plugin_loader_mut()` are two `&mut` borrows of it at once.
			todo!("JCommanderWrapper.java:280: needs a split borrow of JadxDecompiler args/pluginManager (pluginManager.load(decompiler.getArgs().getPluginLoader()))");
			let plugin_manager = decompiler.get_plugin_manager();
			// JAVA: pluginManager.initAll() (ported `init_all` takes the owning decompiler)
			plugin_manager.init_all(&decompiler);
			let inner_result = java_try(|| {
				for context_key in plugin_manager.get_all_plugin_contexts().iter() {
					let context = context_key.context().get_ref();
					let options = context.get_options();
					if options.is_some() {
						// JAVA: passes context.getOptions() again (same field, non-null here)
						let options_again = context.get_options().expect("NPE: context.getOptions()");
						self.append_plugin(context.get_plugin_info(), &options_again, &mut sb, max_names_len);
					}
				}
				Ok(())
			});
			// JAVA: finally { pluginManager.unloadAll(); }
			plugin_manager.unload_all();
			if let Err(e) = inner_result {
				exceptions::throw(e);
			}
			Ok(())
		});
		// JAVA: try-with-resources close()
		decompiler.close();
		if let Err(e) = body_result {
			exceptions::throw(e);
		}
		if sb.len_utf16() == 0 {
			return JStr::from("");
		}
		let mut result = JStrBuilder::new();
		result.append_str("\nPlugin options (-P<name>=<value>):");
		result.append(&sb.build());
		result.build()
	}

	/// Java `private boolean appendPlugin(JadxPluginInfo pluginInfo, JadxPluginOptions options,
	/// StringBuilder out, int maxNamesLen)`.
	fn append_plugin(
		&self,
		plugin_info: &JadxPluginInfo,
		options: &Shared<dyn JadxPluginOptions>,
		out: &mut JStrBuilder,
		max_names_len: i32,
	) -> bool {
		let options_guard = options.get_ref();
		let descs = options_guard.get_options_descriptions().expect("NPE: options.getOptionsDescriptions()");
		if descs.is_empty() {
			return false;
		}
		out.append_str("\n  ");
		out.append(plugin_info.get_plugin_id()).append_str(": ").append(plugin_info.get_description());
		for desc_handle in descs.iter() {
			let desc = desc_handle.get_ref();
			let mut opt = JStrBuilder::new();
			opt.append_str("    - ");
			append_nullable(&mut opt, desc.name());
			let opt_len = opt.len_utf16() as i32;
			add_spaces(&mut opt, max_names_len.wrapping_sub(opt_len));
			opt.append_str("- ");
			append_nullable(&mut opt, desc.description());
			let values = desc.values().expect("NPE: desc.values()");
			if !values.is_empty() {
				opt.append_str(", values: ");
				append_list(&mut opt, &values);
			}
			if let Some(default_value) = desc.default_value() {
				opt.append_str(", default: ");
				opt.append(&default_value);
			}
			out.append_str("\n").append(&opt.build());
		}
		true
	}
}

/// Override assigned field value to obj
fn override_property(obj: &mut JadxCLIArgs, parameter: &ParameterDescription) {
	let _ = (obj, parameter);
	todo!(
		"JCommanderWrapper.java:81: Parameterized parameterized = parameter.getParameterized(); providedValue = parameterized.get(parameter.getObject()); newValue = mergeValues(parameterized.getType(), providedValue, () -> parameterized.get(obj)); parameterized.set(obj, newValue) (JCommander reflection, not in TYPES.tsv)"
	);
}

/// Java `private static Object mergeValues(Class<?> type, Object value, Supplier<Object>
/// prevValueProvider)`. `Object` is the reflective field value (`JValue`); `Class<?>` is
/// `JClass` (what `Parameterized.getType()` yields is up to `ext::jcommander`).
///
/// JAVA: `type.isAssignableFrom(Map.class)` — merge maps instead replacing whole map
/// (`Utils.mergeMaps(prevMap, (Map) value)`, value map overrides keys in prevMap); otherwise simple
/// override (`return value`).
fn merge_values(r#type: JClass, value: JValue, prev_value_provider: &dyn Fn() -> JValue) -> JValue {
	let _ = (r#type, value, prev_value_provider);
	todo!("JCommanderWrapper.java:89: needs Class.isAssignableFrom(Map.class) (JClass has no isAssignableFrom) and Utils.mergeMaps over JValue::Map")
}

/// Java `private static String[] insertEmptyArg(String[] args, int i, boolean add)`.
fn insert_empty_arg(args: &[JStr], i: i32, add: bool) -> Vec<JStr> {
	let mut strings: JList<JStr> = JList::new();
	strings.add_all(args.iter().cloned());
	if add {
		strings.add(JStr::from(""));
	} else {
		strings.insert(i as usize, JStr::from(""));
	}
	strings.into_items()
}

/// Java `private static int printOptions(JCommander jc, PrintStream out, boolean addDefaults)`.
fn print_options(jc: &JCommander, add_defaults: bool) -> i32 {
	println!("options:");

	let _ = (jc, add_defaults);
	todo!(
		"JCommanderWrapper.java:177: iterate jc.getParameters() (ParameterDescription: getParameterized().getName(), getNames(), getParameter().hidden(), getDescription()) and getFields(jc.getObjects().get(0)) (needs jadx_cli::ext::jcommander, not written yet)"
	)
}

/// Java `private static @Nullable String getValueDesc(ParameterDescription p)`.
fn get_value_desc(p: &ParameterDescription) -> Option<JStr> {
	let _ = p;
	todo!(
		"JCommanderWrapper.java:231: p.getParameterAnnotation() == null ? null : parameterAnnotation.defaultValueDescription() (needs jadx_cli::ext::jcommander, not written yet)"
	)
}

/// Get all declared fields of the specified class and all super classes
///
/// Java takes `args.getClass()`; `Reflect::get_fields` is called on the object itself (PORTING.md
/// "External libraries": `JCommanderWrapper` field loops -> `Reflect::get_fields`) and already
/// lists own declared fields first, then the superclass chain. The reflected object is the
/// commander's first added object: the `JadxCLIArgs` (any subclass) for the main commander, or the
/// `ICommand` (e.g. `CommandPlugins`) for a sub-commander.
fn get_fields(args: &dyn Reflect) -> Vec<JField> {
	args.get_fields()
}

/// Java `@Nullable private static String getDefaultValue(Object args, Field f)`.
///
/// JAVA: int field -> `Integer.toString`, String field -> value, Enum field -> non-null
/// `name().toLowerCase(Locale.ROOT)`; any exception ignored -> null.
fn get_default_value(args: &dyn Reflect, f: &JField) -> Option<JStr> {
	let _ = (args, f);
	todo!(
		"JCommanderWrapper.java:250: needs the declared field type (f.getType() == int.class / String.class / Enum): JField has only the boxed JValue (JValue::Int is int or Integer, JValue::Enum may be a @SerializedName); args is the commander's first object (JadxCLIArgs or the ICommand)"
	)
}

/// Java `private static void addSpaces(StringBuilder str, int count)`.
fn add_spaces(str: &mut JStrBuilder, count: i32) {
	let mut i: i32 = 0;
	while i < count {
		str.append_char(b' ' as u16);
		i += 1;
	}
}

/// `StringBuilder.append(String)` for a nullable string: appends `"null"` for null.
fn append_nullable(sb: &mut JStrBuilder, s: Option<&JStr>) {
	match s {
		Some(s) => {
			sb.append(s);
		}
		None => {
			sb.append_str("null");
		}
	}
}

/// `StringBuilder.append(Object)` for a `List<String>`: `AbstractCollection.toString` -> `[a, b]`.
/// JAVA: shared core has no `JList` `toString` (AbstractCollection.toString) yet (see guide_gaps).
fn append_list(sb: &mut JStrBuilder, list: &JList<JStr>) {
	sb.append_str("[");
	for (i, s) in list.iter().enumerate() {
		if i > 0 {
			sb.append_str(", ");
		}
		sb.append(s);
	}
	sb.append_str("]");
}
