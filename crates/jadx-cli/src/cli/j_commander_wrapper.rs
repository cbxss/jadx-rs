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
use jadx_core::core::utils::utils;
use jadx_java::java::reflect::JValue;
use jadx_java::java::util::HashMap;
use jadx_java::java::{JList, JStr, JStrBuilder};
use jadx_java::shared::Shared;

use crate::cli::jadx_cli_args::JadxCLIArgs;
use crate::cli::jadx_cli_commands;
use crate::cli::log_helper;
use crate::cli::log_helper::LogLevelEnum;
// JAVA: com.beust.jcommander.{JCommander, JCommander.Builder, ParameterDescription,
// ParameterException}: PORTING.md "External libraries" maps JCommander to
// `jadx_cli::ext::jcommander`. `JCommander.Builder` is `JCommanderBuilder`. Java reflection over
// the args class (`Field`, `getDeclaredFields`) is the `JCommanderObject` view of that module.
use crate::ext::jcommander::{
	FieldType, JCommander, JCommanderBuilder, JCommanderObject, ParameterDescription, ParameterField, PARAMETER_EXCEPTION,
};

/// Java `public class JCommanderWrapper`. TYPES.tsv: scope `value`, equality `identity`.
pub struct JCommanderWrapper {
	/// Java `private final JCommander jc`.
	jc: JCommander,
	/// Java `private final JadxCLIArgs argsObj`. The caller's object (`JadxCLIArgs.processArgs`
	/// keeps using the same object after `parse` filled it), so it is a `Shared` handle
	/// (PORTING.md: caller-supplied object stored by reference).
	pub(crate) args_obj: Shared<JadxCLIArgs>,
}

impl JCommanderWrapper {
	/// Java `public JCommanderWrapper(JadxCLIArgs argsObj)`.
	pub fn new(args_obj: Shared<JadxCLIArgs>) -> JCommanderWrapper {
		let mut builder: JCommanderBuilder = JCommander::new_builder();
		builder.add_object(args_obj.clone().upcast(|a| a as _));
		builder.accept_unknown_options(true); // workaround for "default" command
		jadx_cli_commands::append(&mut builder);
		let jc: JCommander = builder.build();
		JCommanderWrapper { jc, args_obj }
	}

	/// Java `public boolean parse(String[] args)`. `&mut self`: `jc.parse` fills the commander's
	/// parse state (parsed command, unknown options, assigned flags).
	pub fn parse(&mut self, args: &[JStr]) -> bool {
		let result = java_try(|| {
			let fixed_args = self.fix_args_for_empty_save_config(args);
			self.jc.parse(&fixed_args);
			Self::apply_files(&self.jc, &mut self.args_obj.get());
			Ok(true)
		});
		match result {
			Ok(v) => v,
			Err(e) if e.is_instance_of(&PARAMETER_EXCEPTION) => {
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
		for parameter in self.jc.get_parameters() {
			if parameter.is_assigned() {
				override_property(obj, parameter);
			}
		}
	}

	/// Java `public boolean processCommands()`.
	pub fn process_commands(&self) -> bool {
		let parsed_command: Option<JStr> = self.jc.get_parsed_command();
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
		let unknown_options: Vec<JStr> = jc.get_unknown_options();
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

	/// Java `public void printUsage()`. `&mut self`: `jc.getMainParameterDescription()` may create
	/// the descriptions.
	pub fn print_usage(&mut self) {
		log_helper::set_log_level(LogLevelEnum::ERROR); // mute logger while printing help

		// print usage in not sorted fields order (by default sorted by description)
		// JAVA: PrintStream out = System.out;
		println!();
		{
			let mut line = JStrBuilder::new();
			line.append_str("jadx - dex to java decompiler, version: ");
			// JAVA: JadxDecompiler.getVersion()
			line.append(&crate::cli::jadx_cli::get_version());
			println!("{}", line.build());
		}
		println!();
		{
			let main_parameter_description: Option<JStr> = self.jc.get_main_parameter_description();
			let mut line = JStrBuilder::new();
			line.append_str("usage: jadx [command] [options] ");
			append_nullable(&mut line, main_parameter_description.as_ref());
			println!("{}", line.build());
		}

		println!("commands (use '<command> --help' for command options):");
		for (command, _) in self.jc.get_commands() {
			let mut line = JStrBuilder::new();
			line.append_str("  ");
			line.append(command);
			line.append_str("\t  - ");
			append_nullable(&mut line, self.jc.get_usage_formatter().get_command_description(command).as_ref());
			println!("{}", line.build());
		}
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
		let program_name: Option<JStr> = sub_commander.get_program_name();
		let mut line = JStrBuilder::new();
		line.append_str("usage: ");
		append_nullable(&mut line, program_name.as_ref());
		line.append_str(" [options]");
		println!("{}", line.build());
		print_options(sub_commander, false);
	}

	/// Java `private String appendPluginOptions(int maxNamesLen)`.
	fn append_plugin_options(&self, max_names_len: i32) -> JStr {
		let mut sb = JStrBuilder::new();
		// load and init all options plugins to print all options
		// JAVA: try (JadxDecompiler decompiler = new JadxDecompiler(argsObj.toJadxArgs())) { .. }
		let jadx_args = self.args_obj.get_ref().to_jadx_args();
		let decompiler = JadxDecompiler::new_jadx_args(jadx_args);
		let body_result = java_try(|| {
			// JAVA: JadxPluginManager pluginManager = decompiler.getPluginManager();
			let plugin_manager = decompiler.get_ref().get_plugin_manager();
			// JAVA: pluginManager.load(decompiler.getArgs().getPluginLoader());
			let plugin_loader = decompiler.get_ref().get_args().get_plugin_loader();
			plugin_manager.get().load(&mut *plugin_loader.get());
			// JAVA: pluginManager.initAll() (ported `init_all` takes the owning decompiler)
			plugin_manager.get_ref().init_all(&decompiler.get_ref());
			let inner_result = java_try(|| {
				for context_key in plugin_manager.get_ref().get_all_plugin_contexts().iter() {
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
			plugin_manager.get_ref().unload_all();
			if let Err(e) = inner_result {
				exceptions::throw(e);
			}
			Ok(())
		});
		// JAVA: try-with-resources close()
		decompiler.get().close();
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
	let parameterized = parameter.get_parameterized();
	let provided_value: JValue = parameterized.get(&*parameter.get_object().get_ref());
	let new_value: JValue = {
		let obj_ref: &JadxCLIArgs = obj;
		merge_values(parameterized.get_type(), provided_value, &|| parameterized.get(obj_ref))
	};
	parameterized.set(obj, new_value);
}

/// Java `private static Object mergeValues(Class<?> type, Object value, Supplier<Object>
/// prevValueProvider)`. `Object` is the reflective field value (`JValue`); `Class<?>` is the
/// declared field type as `ext::jcommander` records it (`Parameterized.getType()`).
fn merge_values(r#type: FieldType, value: JValue, prev_value_provider: &dyn Fn() -> JValue) -> JValue {
	// JAVA: type.isAssignableFrom(Map.class)
	if r#type.is_map() {
		// merge maps instead replacing whole map
		let prev_map = jvalue_to_map(prev_value_provider());
		let merged = utils::merge_maps(prev_map, jvalue_to_map(value)); // value map will override keys in prevMap
		return JValue::Map(merged.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
	}
	// simple override
	value
}

/// `(Map) value` in the boxed view (a `Map` field is never null in jadx: `new HashMap<>()`).
fn jvalue_to_map(v: JValue) -> HashMap<JStr, JValue> {
	let mut map = HashMap::new();
	match v {
		JValue::Map(entries) => {
			for (k, v) in entries {
				map.insert(k, v);
			}
		}
		JValue::Null => exceptions::throw(jadx_java::java::JavaThrowable::new(
			&exceptions::NULL_POINTER_EXCEPTION,
			"Utils.mergeMaps: map is null",
		)),
		other => unreachable!("map field holds {:?}", other),
	}
	map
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

	let params: Vec<&ParameterDescription> = jc.get_parameters();
	// JAVA: HashMap<String, ParameterDescription> keyed by field name (lookup only)
	let mut params_map: HashMap<JStr, &ParameterDescription> = HashMap::with_capacity(params.len());
	let mut max_names_len: i32 = 0;
	for p in &params {
		params_map.insert(JStr::from(p.get_parameterized().get_name()), *p);
		let mut len = p.get_names().len_utf16() as i32;
		let value_desc = get_value_desc(p);
		if let Some(value_desc) = value_desc {
			len += 1 + value_desc.len_utf16() as i32;
		}
		max_names_len = max_names_len.max(len);
	}
	max_names_len += 3;

	let args = &jc.get_objects()[0];
	let args_ref = args.get_ref();
	for f in get_fields(&*args_ref) {
		let name = JStr::from(f.name);
		let Some(p) = params_map.get(&name).copied() else {
			continue;
		};
		if p.get_parameter().hidden() {
			continue;
		}
		let mut opt = JStrBuilder::new();
		opt.append_str("  ").append(&p.get_names());
		let value_desc = get_value_desc(p);
		if let Some(value_desc) = &value_desc {
			opt.append_char(b' ' as u16).append(value_desc);
		}
		let opt_len = opt.len_utf16() as i32;
		add_spaces(&mut opt, max_names_len - opt_len);
		let description: &JStr = p.get_description();
		let newline = JStr::from("\n");
		if description.contains(&newline) {
			let lines: Vec<JStr> = description.split(&newline);
			opt.append_str("- ").append(&lines[0]);
			for line in lines.iter().skip(1) {
				opt.append_char(b'\n' as u16);
				add_spaces(&mut opt, max_names_len + 2);
				opt.append(line);
			}
		} else {
			opt.append_str("- ").append(description);
		}
		if add_defaults {
			let default_value = get_default_value(&*args_ref, f);
			if let Some(default_value) = default_value {
				if !default_value.is_empty() && !description.contains(&JStr::from("(default)")) {
					opt.append_str(", default: ").append(&default_value);
				}
			}
		}
		println!("{}", opt.build());
	}
	max_names_len
}

/// Java `private static @Nullable String getValueDesc(ParameterDescription p)`.
fn get_value_desc(p: &ParameterDescription) -> Option<JStr> {
	let parameter_annotation = p.get_parameter_annotation();
	parameter_annotation.map(|a| JStr::from(a.default_value_description))
}

/// Get all declared fields of the specified class and all super classes
///
/// Java takes `args.getClass()` and walks `getDeclaredFields()` up the superclass chain. The
/// `JCommanderObject` view lists the annotated fields in that order (own declared fields first,
/// then the superclass's); fields without `@Parameter` / `@DynamicParameter` are not listed, and
/// the only caller skips them anyway (they are not in `paramsMap`). The object is the commander's
/// first added object: the `JadxCLIArgs` for the main commander, or the `ICommand` (e.g.
/// `CommandPlugins`) for a sub-commander.
fn get_fields(args: &dyn JCommanderObject) -> &'static [ParameterField] {
	args.parameter_fields()
}

/// Java `@Nullable private static String getDefaultValue(Object args, Field f)`.
fn get_default_value(args: &dyn JCommanderObject, f: &ParameterField) -> Option<JStr> {
	// JAVA: try { .. } catch (Exception e) { /* ignore */ } -- nothing below throws.
	let field_type = f.field_type;
	if matches!(field_type, FieldType::Int) {
		if let JValue::Int(v) = args.jc_get(f.name) {
			return Some(JStr::from(v.to_string()));
		}
	}
	if matches!(field_type, FieldType::String) {
		return match args.jc_get(f.name) {
			JValue::Str(s) => Some(s),
			_ => None,
		};
	}
	if field_type.is_enum() {
		if let JValue::Enum(val) = args.jc_get(f.name) {
			return Some(JStr::from(val).to_lower_case_root());
		}
	}
	None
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
