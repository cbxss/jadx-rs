// Ported from jadx-core/src/main/java/jadx/core/plugins/PluginContext.java

use std::cmp::Ordering;
use std::path::PathBuf;

use jadx_input_api::api::plugins::input::data::impl_::merge_code_loader::MergeCodeLoader;
use jadx_input_api::api::plugins::input::i_code_loader::ICodeLoader;
use jadx_input_api::api::plugins::input::jadx_code_input::JadxCodeInput;
use jadx_zip::zip::zip_reader::ZipReader;

use crate::api::jadx_args::JadxArgs;
use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::plugins::data::i_jadx_files::IJadxFiles;
use crate::api::plugins::data::i_jadx_plugins::IJadxPlugins;
use crate::api::plugins::data::jadx_plugin_runtime_data::JadxPluginRuntimeData;
use crate::api::plugins::events::i_jadx_events::IJadxEvents;
use crate::api::plugins::gui::jadx_gui_context::JadxGuiContext;
use crate::api::plugins::jadx_plugin::JadxPlugin;
use crate::api::plugins::jadx_plugin_context::JadxPluginContext;
use crate::api::plugins::jadx_plugin_info::JadxPluginInfo;
use crate::api::plugins::options::jadx_plugin_options::JadxPluginOptions;
use crate::api::plugins::options::option_description::OptionDescription;
use crate::api::plugins::options::option_flag::OptionFlag;
use crate::api::plugins::pass::jadx_pass::JadxPass;
use crate::api::plugins::resources::i_resources_loader::IResourcesLoader;
use crate::core::plugins::app_context::AppContext;
use crate::core::plugins::files::jadx_files_data::JadxFilesData;
use crate::core::plugins::jadx_plugins_data::JadxPluginsData;
use crate::core::utils::exceptions::jadx_runtime_exception;
use crate::core::utils::files::file_utils;
use crate::core::utils::utils;
use crate::ir::Shared;
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::io::Closeable;
use crate::java::{JList, JStr, JStrBuilder, JavaHash};

/// Java `public class PluginContext implements JadxPluginContext, JadxPluginRuntimeData,
/// Comparable<PluginContext>`.
///
/// TYPES.tsv: scope `value`, equality `java` (`equals`/`hashCode`/`compareTo` on the plugin id),
/// so `PartialEq`/`Eq`/`JavaHash`/`Ord` below. Held as `Shared<PluginContext>` by
/// `JadxPluginManager` (the same object sits in `allPlugins` and `resolvedPlugins`).
///
/// Field types (OWNERSHIP.tsv, adjusted for aliasing):
/// - `decompiler`: the table says `JadxDecompiler` by value, but the decompiler owns the plugin
///   manager which owns this context (back-reference), so a `Shared<JadxDecompiler>` handle, as in
///   `JadxPluginManager.decompiler`.
/// - `pluginsData`: one `JadxPluginsData` is handed to every context (aliased) -> `Shared`.
/// - `plugin`: open interface with identity equality -> `Shared<dyn JadxPlugin>`.
/// - `pluginClassLoader`: Java `ClassLoader` has no Rust equivalent (plugins are linked in), so the
///   field is not ported; `class_loader_wrap` keeps its shape and only runs the task.
/// - `appContext`: the table says `Option<AppContext>` value, but `JadxPluginManager.init` hands one
///   default `AppContext` to every context (aliased, identity class) -> `Option<Shared<AppContext>>`.
///   Default `null` (never set in the constructor).
///
/// Guide gap: these handle types are not yet backed by `tools/ownership/overrides.tsv` rows for
/// `PluginContext.decompiler`, `pluginsData`, `plugin`, `appContext`, `codeInputs`, `options`.
pub struct PluginContext {
	decompiler: Shared<JadxDecompiler>,
	plugins_data: Shared<JadxPluginsData>,
	plugin: Shared<dyn JadxPlugin>,
	plugin_info: JadxPluginInfo,
	// JAVA: private final ClassLoader pluginClassLoader; -- no Rust equivalent, see type docs

	app_context: Option<Shared<AppContext>>,

	code_inputs: JList<Shared<dyn JadxCodeInput>>,
	options: Option<Shared<dyn JadxPluginOptions>>,
	inputs_hash_supplier: Option<Box<dyn Fn() -> JStr>>,

	initialized: bool,
}

impl PluginContext {
	/// Java package-private `PluginContext(JadxDecompiler decompiler, JadxPluginsData pluginsData,
	/// JadxPlugin plugin)`.
	pub(crate) fn new(
		decompiler: Shared<JadxDecompiler>,
		plugins_data: Shared<JadxPluginsData>,
		plugin: Shared<dyn JadxPlugin>,
	) -> PluginContext {
		let plugin_info = plugin.get_ref().get_plugin_info();
		// JAVA: this.pluginClassLoader = plugin.getClass().getClassLoader(); -- not ported
		PluginContext {
			decompiler,
			plugins_data,
			plugin,
			plugin_info,
			app_context: None,
			code_inputs: JList::new(),
			options: None,
			inputs_hash_supplier: None,
			initialized: false,
		}
	}

	/// Java `public void init()`.
	///
	/// Associated function on the handle: `plugin.init(this)` calls back into this context
	/// (`addPass`, `registerOptions`, ...), so the context is locked only for the duration of the
	/// plugin call, never across `class_loader_wrap`.
	///
	/// Guide gap: `JadxPlugin::init(&mut self, &mut dyn JadxPluginContext)` forces this context's
	/// exclusive guard to be held across the plugin callback. A plugin that reaches this same
	/// context again during init (Java: `context.plugins().getById(..)` / `getProviding(..)`,
	/// which lock every resolved context in `JadxPluginsData`) panics with `re-entrant Shared
	/// access` where Java runs. Fixing it needs rule 13e on the trait side (`&self` + cells, called
	/// through `get_ref()`) or `JadxPluginsData` comparing a cached plugin id without locking.
	pub fn init(this: &Shared<PluginContext>) {
		let plugin = this.get().plugin.clone();
		PluginContext::class_loader_wrap(this, || {
			let mut ctx = this.get();
			plugin.get().init(&mut *ctx);
			ctx.initialized = true;
		});
	}

	/// Java `public void unload()`.
	pub fn unload(this: &Shared<PluginContext>) {
		let (initialized, plugin) = {
			let ctx = this.get();
			(ctx.initialized, ctx.plugin.clone())
		};
		if initialized {
			PluginContext::class_loader_wrap(this, || plugin.get().unload());
		}
	}

	/// Java `public void classLoaderWrap(Runnable task)`.
	///
	/// Java swaps the thread context class loader to `pluginClassLoader` around the task and
	/// restores it in `finally`. There are no class loaders in Rust, so only the task runs; the
	/// `try/finally` has nothing left to restore.
	pub fn class_loader_wrap(_this: &Shared<PluginContext>, task: impl FnOnce()) {
		// JAVA: Thread thread = Thread.currentThread();
		// JAVA: ClassLoader prevClassLoader = thread.getContextClassLoader();
		// JAVA: thread.setContextClassLoader(pluginClassLoader);
		// JAVA: try { task.run(); } finally { thread.setContextClassLoader(prevClassLoader); }
		task();
	}

	/// Java `private String defaultOptionsHash()`.
	fn default_options_hash(&self) -> JStr {
		let options = match &self.options {
			None => return JStr::from(""),
			Some(options) => options.clone(),
		};
		// JAVA: Map<String, String> allOptions = getArgs().getPluginOptions();
		// getArgs() is decompiler.getArgs(); the trait's `get_args` cannot borrow through the
		// handle (todo! there), so it is read here through a shared decompiler guard.
		let decompiler = self.decompiler.get_ref();
		let all_options = decompiler.get_args().get_plugin_options();
		let mut sb = JStrBuilder::new();
		let options = options.get_ref();
		let descriptions: &JList<Shared<dyn OptionDescription>> = options
			.get_options_descriptions()
			.expect("NPE: JadxPluginOptions.getOptionsDescriptions() returned null");
		for opt_desc in descriptions.iter() {
			let opt_desc = opt_desc.get_ref();
			if !opt_desc.get_flags().contains(OptionFlag::NOT_CHANGING_CODE) {
				sb.append_char(':' as u16);
				// HashMap.get(null) finds nothing here; StringBuilder.append(null) appends "null"
				match opt_desc.name().and_then(|name| all_options.get(name)) {
					Some(value) => sb.append(value),
					None => sb.append_str("null"),
				};
			}
		}
		file_utils::md5_sum_string(&sb.build())
	}

	/// Java `public AppContext getAppContext()` (null until set).
	pub fn get_app_context(&self) -> Option<Shared<AppContext>> {
		self.app_context.clone()
	}

	/// Java `public void setAppContext(AppContext appContext)`.
	pub fn set_app_context(&mut self, app_context: Shared<AppContext>) {
		self.app_context = Some(app_context);
	}

	/// Java `public String toString()`: `getPluginId()`.
	pub fn to_jstring(&self) -> JStr {
		self.plugin_info.get_plugin_id().clone()
	}
}

impl JadxPluginContext for PluginContext {
	/// Java `public JadxArgs getArgs()`: `decompiler.getArgs()`.
	/// `registerOptions` / `defaultOptionsHash` read the args through the decompiler handle instead
	/// of this method until the trait returns a handle or guard.
	fn get_args(&self) -> &JadxArgs {
		todo!(
			"PluginContext.java:89: decompiler.getArgs() returns the decompiler-owned JadxArgs; it cannot be borrowed through the Shared<JadxDecompiler> lock guard"
		)
	}

	/// Java `public JadxDecompiler getDecompiler()`.
	fn get_decompiler(&self) -> Shared<JadxDecompiler> {
		self.decompiler.clone()
	}

	/// Java `public void addPass(JadxPass pass)`.
	///
	/// Guide gap: reached from `JadxDecompiler.load()` -> plugin init; if the decompiler's guard is
	/// held there, this exclusive `get()` panics (re-entrant Shared access). Needs a cross-file
	/// decision (custom-pass sink handle, or `init_resolved` run without the decompiler guard).
	fn add_pass(&mut self, pass: Shared<dyn JadxPass>) {
		self.decompiler.get().add_custom_pass(pass);
	}

	/// Java `public void addCodeInput(JadxCodeInput codeInput)`.
	fn add_code_input(&mut self, code_input: Shared<dyn JadxCodeInput>) {
		self.code_inputs.add(code_input);
	}

	/// Java `public void registerOptions(JadxPluginOptions options)`.
	fn register_options(&mut self, options: Shared<dyn JadxPluginOptions>) {
		let r = java_try(|| {
			// JAVA: Objects.requireNonNull(options) unreachable -- handle non-null
			self.options = Some(options.clone());
			// JAVA: options.setOptions(getArgs().getPluginOptions());
			// getArgs() is decompiler.getArgs(); the trait's `get_args` cannot borrow through the
			// handle (todo! there), so it is read here through a shared decompiler guard (nests with
			// other readers of the decompiler during the plugin callback).
			let decompiler = self.decompiler.get_ref();
			options.get().set_options(decompiler.get_args().get_plugin_options());
			Ok(())
		});
		match r {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let msg = JStr::from("Failed to apply options for plugin: ").concat(&self.get_plugin_id());
				throw(jadx_runtime_exception::new_string_throwable(Some(msg), Some(e)));
			}
			Err(e) => throw(e),
		}
	}

	/// Java `public void registerInputsHashSupplier(Supplier<String> supplier)`.
	fn register_inputs_hash_supplier(&mut self, supplier: Box<dyn Fn() -> JStr>) {
		self.inputs_hash_supplier = Some(supplier);
	}

	/// Java `public IJadxEvents events()`: `decompiler.events()`.
	fn events(&self) -> Shared<dyn IJadxEvents> {
		self.decompiler.get_ref().events()
	}

	/// Java `public IResourcesLoader getResourcesLoader()`: `decompiler.getResourcesLoader()`.
	fn get_resources_loader(&self) -> Shared<dyn IResourcesLoader> {
		todo!(
			"PluginContext.java:162: decompiler.getResourcesLoader() returns the same ResourcesLoader object JadxDecompiler holds by value; a Shared<dyn IResourcesLoader> needs JadxDecompiler.resourcesLoader held as Shared"
		)
	}

	/// Java `public @Nullable JadxGuiContext getGuiContext()`: `appContext.getGuiContext()`
	/// (NPE when `appContext` was never set).
	fn get_gui_context(&self) -> Option<Shared<dyn JadxGuiContext>> {
		self.app_context
			.as_ref()
			.expect("NPE: PluginContext.appContext is null")
			.get_ref()
			.get_gui_context()
	}

	/// Java `public IJadxPlugins plugins()`: `pluginsData`.
	/// Matches the trait (`Shared<dyn IJadxPlugins>`); needs `IJadxPlugins::get_instance` to be
	/// `where Self: Sized` so `dyn IJadxPlugins` is valid (requested from i_jadx_plugins.rs).
	fn plugins(&self) -> Shared<dyn IJadxPlugins> {
		self.plugins_data.clone().upcast(|a| a as _)
	}

	/// Java `public IJadxFiles files()`: `new JadxFilesData(pluginInfo, appContext.getFilesGetter())`.
	fn files(&self) -> Shared<dyn IJadxFiles> {
		let files_getter = self
			.app_context
			.as_ref()
			.expect("NPE: PluginContext.appContext is null")
			.get_ref()
			.get_files_getter();
		let files_data = JadxFilesData::new(self.plugin_info.clone(), files_getter);
		Shared::new(files_data).upcast(|a| a as _)
	}

	/// Java `public ZipReader getZipReader()`: `decompiler.getZipReader()`.
	fn get_zip_reader(&self) -> &ZipReader {
		todo!(
			"PluginContext.java:211: decompiler.getZipReader() returns the decompiler-owned ZipReader; it cannot be borrowed through the Shared<JadxDecompiler> lock guard"
		)
	}
}

impl JadxPluginRuntimeData for PluginContext {
	/// Java `public boolean isInitialized()`.
	fn is_initialized(&self) -> bool {
		self.initialized
	}

	/// Java `public String getPluginId()`: `pluginInfo.getPluginId()`.
	fn get_plugin_id(&self) -> JStr {
		self.plugin_info.get_plugin_id().clone()
	}

	/// Java `public JadxPlugin getPluginInstance()`.
	fn get_plugin_instance(&self) -> Shared<dyn JadxPlugin> {
		self.plugin.clone()
	}

	/// Java `public JadxPluginInfo getPluginInfo()`.
	fn get_plugin_info(&self) -> &JadxPluginInfo {
		&self.plugin_info
	}

	/// Java `public List<JadxCodeInput> getCodeInputs()` (live internal list).
	fn get_code_inputs(&self) -> &[Shared<dyn JadxCodeInput>] {
		&self.code_inputs
	}

	/// Java `public @Nullable JadxPluginOptions getOptions()`.
	fn get_options(&self) -> Option<Shared<dyn JadxPluginOptions>> {
		self.options.clone()
	}

	/// Java `public String getInputsHash()`.
	fn get_inputs_hash(&self) -> JStr {
		let supplier = match &self.inputs_hash_supplier {
			None => return self.default_options_hash(),
			Some(supplier) => supplier,
		};
		let r = java_try(|| Ok(supplier()));
		match r {
			Ok(hash) => hash,
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let msg = JStr::from("Failed to get inputs hash for plugin: ").concat(&self.get_plugin_id());
				throw(jadx_runtime_exception::new_string_throwable(Some(msg), Some(e)));
			}
			Err(e) => throw(e),
		}
	}

	/// Java `public ICodeLoader loadCodeFiles(List<Path> files, @Nullable Closeable closeable)`.
	fn load_code_files(&self, files: JList<PathBuf>, closeable: Option<Box<dyn Closeable>>) -> Shared<dyn ICodeLoader> {
		let code_loaders: JList<Shared<dyn ICodeLoader>> =
			utils::collection_map(&self.code_inputs, |code_input: &Shared<dyn JadxCodeInput>| {
				code_input.get_ref().load_files(files.clone())
			});
		let loader = MergeCodeLoader::new_list_closeable(code_loaders, closeable);
		Shared::new(loader).upcast(|a| a as _)
	}
}

/// Java `equals(Object other)`: `this == other`, else `instanceof PluginContext` and equal plugin ids.
impl PartialEq for PluginContext {
	fn eq(&self, other: &PluginContext) -> bool {
		if std::ptr::eq(self, other) {
			return true;
		}
		self.get_plugin_id() == other.get_plugin_id()
	}
}

impl Eq for PluginContext {}

/// Java `hashCode()`: `getPluginId().hashCode()`.
impl JavaHash for PluginContext {
	fn java_hash(&self) -> i32 {
		self.get_plugin_id().java_hash()
	}
}

/// Java `compareTo(PluginContext other)`: `getPluginId().compareTo(other.getPluginId())`.
impl PartialOrd for PluginContext {
	fn partial_cmp(&self, other: &PluginContext) -> Option<Ordering> {
		Some(self.cmp(other))
	}
}

impl Ord for PluginContext {
	fn cmp(&self, other: &PluginContext) -> Ordering {
		self.get_plugin_id().java_cmp(&other.get_plugin_id())
	}
}

crate::java_to_string_no_cx!(PluginContext);
