// Ported from jadx-core/src/main/java/jadx/core/plugins/JadxPluginManager.java

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use jadx_input_api::api::plugins::input::jadx_code_input::JadxCodeInput;

use crate::api::jadx_decompiler::{DecompilerRefs, JadxDecompiler};
use crate::api::plugins::data::jadx_plugin_runtime_data::JadxPluginRuntimeData;
use crate::api::plugins::jadx_plugin::JadxPlugin;
use crate::api::plugins::loader::jadx_plugin_loader::JadxPluginLoader;
use crate::api::plugins::options::jadx_plugin_options::JadxPluginOptions;
use crate::api::plugins::options::option_description::OptionDescription;
use crate::core::plugins::app_context::AppContext;
use crate::core::plugins::jadx_plugins_data::JadxPluginsData;
use crate::core::plugins::plugin_context::PluginContext;
use crate::core::plugins::versions::verify_required_version::VerifyRequiredVersion;
use crate::ir::shared::{SharedRef, WeakShared};
use crate::ir::Shared;
use crate::java::exceptions::{java_try, EXCEPTION, ILLEGAL_ARGUMENT_EXCEPTION};
use crate::java::object::{class_to_string, JavaObject};
use crate::java::util::HashSet;
use crate::java::{JList, JStr, JStrBuilder};
use crate::jthrow;

/// Key wrapper for `SortedSet<PluginContext>` (`TreeSet`, natural order).
///
/// `PluginContext.compareTo` is `getPluginId().compareTo(other.getPluginId())`, so the key holds a
/// copy of the plugin id (from the `final` `pluginInfo`, never changes while keyed) and orders by
/// `JStr::java_cmp` (OWNERSHIP.tsv flag `SORTED_NEEDS_JAVA_CMP`). The same `PluginContext` object
/// sits in both `allPlugins` and `resolvedPlugins` and is mutated (`setAppContext`, `init`), so the
/// element is a `Shared<PluginContext>` handle; caching the id also avoids locking two handles (or
/// the same one twice) inside `cmp`. `getPluginInfo().getProvides()` and the plugin instance (both
/// `final`) are cached as well, so `JadxPluginsData` can read them without borrowing the context
/// while a plugin's `init` holds it exclusively. Ordering and equality use `plugin_id` only.
#[derive(Clone)]
pub struct PluginContextKey {
	plugin_id: JStr,
	/// Cached `getPluginInfo().getProvides()` (final pluginInfo).
	provides: JStr,
	/// Cached `getPluginInstance()` (final plugin field).
	plugin_instance: Shared<dyn JadxPlugin>,
	context: Shared<PluginContext>,
}

impl PluginContextKey {
	pub fn of(context: Shared<PluginContext>) -> PluginContextKey {
		// All three are final in Java (set when PluginContext is built), so caching them is unobservable.
		let (plugin_id, provides, plugin_instance) = {
			let c = context.get_ref();
			(c.get_plugin_id(), c.get_plugin_info().get_provides().clone(), c.get_plugin_instance())
		};
		PluginContextKey { plugin_id, provides, plugin_instance, context }
	}

	/// The keyed `PluginContext` (same object, Java aliasing).
	pub fn context(&self) -> &Shared<PluginContext> {
		&self.context
	}

	/// Cached `PluginContext.getPluginId()`.
	pub fn plugin_id(&self) -> &JStr {
		&self.plugin_id
	}

	/// Cached `PluginContext.getPluginInfo().getProvides()`.
	pub fn provides(&self) -> &JStr {
		&self.provides
	}

	/// Cached `PluginContext.getPluginInstance()`.
	pub fn plugin_instance(&self) -> &Shared<dyn JadxPlugin> {
		&self.plugin_instance
	}
}

impl PartialEq for PluginContextKey {
	fn eq(&self, other: &Self) -> bool {
		self.cmp(other) == Ordering::Equal
	}
}

impl Eq for PluginContextKey {}

impl PartialOrd for PluginContextKey {
	fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
		Some(self.cmp(other))
	}
}

impl Ord for PluginContextKey {
	fn cmp(&self, other: &Self) -> Ordering {
		self.plugin_id.java_cmp(&other.plugin_id)
	}
}

/// Key wrapper for the `TreeMap<String, String>` `provideSuggestions`: `String.compareTo` order.
#[derive(Clone)]
struct JStrCmpKey(JStr);

impl PartialEq for JStrCmpKey {
	fn eq(&self, other: &Self) -> bool {
		self.cmp(other) == Ordering::Equal
	}
}

impl Eq for JStrCmpKey {}

impl PartialOrd for JStrCmpKey {
	fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
		Some(self.cmp(other))
	}
}

impl Ord for JStrCmpKey {
	fn cmp(&self, other: &Self) -> Ordering {
		self.0.java_cmp(&other.0)
	}
}

/// Java `String.valueOf(@Nullable String)` for log/exception text.
fn str_or_null(s: Option<&JStr>) -> JStr {
	match s {
		Some(s) => s.clone(),
		None => JStr::from("null"),
	}
}

/// Java `public class JadxPluginManager`. TYPES.tsv: scope `value`, equality `identity`.
///
/// Built with `Shared::new_cyclic` (resolved question 13b: the constructor hands `this` to
/// `JadxPluginsData`), so every holder (`JadxDecompiler.pluginManager`, `JadxPluginsData`) reaches
/// the same object through a handle (`overrides.tsv`: `JadxDecompiler.pluginManager` ->
/// `Shared<JadxPluginManager>`, `JadxPluginsData.pluginManager` -> `WeakShared<JadxPluginManager>`).
///
/// Re-entry (resolved question 13e): plugins call back into the manager while `init`/`unload` run
/// (`JavaConvertPlugin.init` -> `context.plugins().getById(..)` -> `getResolvedPluginContexts()`).
/// The read-only methods (`init*`, `unload*`, `get_*`) take `&self` and are meant to be called through
/// `get_ref()`, so those nested reads (also `get_ref()`) are allowed; writers (`load`, `register`,
/// `unload_string`, `provides_suggestion`, `register_add_plugin_listener`) go through `get()`.
pub struct JadxPluginManager {
	/// Java `private final JadxDecompiler decompiler`.
	/// `JadxDecompiler` creates this manager in its constructor with `this` (resolved question 13b),
	/// so the field is a weak back-reference, upgraded on each use (never inside the constructor).
	decompiler: WeakShared<JadxDecompiler>,
	/// Not a Java field: the decompiler's reference-valued fields, handed to each `PluginContext`
	/// (`DecompilerRefs`), so plugin callbacks during `load()` never lock the decompiler.
	decompiler_refs: DecompilerRefs,
	/// Java `private final JadxPluginsData pluginsData`: every `PluginContext` stores it (aliased),
	/// so a `Shared` handle (resolved question 13h).
	plugins_data: Shared<JadxPluginsData>,
	/// Java `private final Set<String> disabledPlugins` (`decompiler.getArgs().getDisabledPlugins()`).
	/// The decompiler cannot be read while it is being constructed (weak handle, 13b), so the caller
	/// passes the set in. Java aliases the args' set object; no Java code mutates it in place after
	/// construction (only `JadxArgs.setDisabledPlugins`, which replaces it and is not seen by Java's
	/// alias either), so a copy behaves the same.
	disabled_plugins: HashSet<JStr>,
	/// Java `private final SortedSet<PluginContext> allPlugins = new TreeSet<>()`.
	all_plugins: BTreeSet<PluginContextKey>,
	/// Java `private final SortedSet<PluginContext> resolvedPlugins = new TreeSet<>()`.
	resolved_plugins: BTreeSet<PluginContextKey>,
	/// Java `private final Map<String, String> provideSuggestions = new TreeMap<>()`.
	provide_suggestions: BTreeMap<JStrCmpKey, JStr>,

	/// Java `private final List<Consumer<PluginContext>> addPluginListeners = new ArrayList<>()`.
	/// Listeners run while the manager's exclusive guard is held (`add_plugin`,
	/// `register_add_plugin_listener`), so a listener must not call back into the manager.
	add_plugin_listeners: Vec<Box<dyn Fn(&Shared<PluginContext>)>>,
}

impl JadxPluginManager {
	/// Java `public JadxPluginManager(JadxDecompiler decompiler)`.
	///
	/// `decompiler` is the decompiler's weak self handle (it calls this from inside its own
	/// `new_cyclic`); `disabled_plugins` is Java's `decompiler.getArgs().getDisabledPlugins()`, read by
	/// the caller from the args it is being built with.
	pub(crate) fn new(
		decompiler: WeakShared<JadxDecompiler>,
		disabled_plugins: HashSet<JStr>,
		decompiler_refs: DecompilerRefs,
	) -> Shared<JadxPluginManager> {
		Shared::new_cyclic(|this| {
			// JAVA: this.pluginsData = new JadxPluginsData(decompiler, this);
			let plugins_data = Shared::new(JadxPluginsData::new(decompiler.clone(), this.clone()));
			JadxPluginManager {
				decompiler,
				decompiler_refs,
				plugins_data,
				disabled_plugins,
				all_plugins: BTreeSet::new(),
				resolved_plugins: BTreeSet::new(),
				provide_suggestions: BTreeMap::new(),
				add_plugin_listeners: Vec::new(),
			}
		})
	}

	/// Add suggestion how to resolve conflicting plugins
	pub fn provides_suggestion(&mut self, provides: JStr, plugin_id: JStr) {
		self.provide_suggestions.insert(JStrCmpKey(provides), plugin_id);
	}

	/// Java `public void load(JadxPluginLoader pluginLoader)`.
	pub fn load(&mut self, plugin_loader: &mut dyn JadxPluginLoader) {
		self.all_plugins.clear();
		let verify_required_version = VerifyRequiredVersion::new();
		for plugin in plugin_loader.load().into_items() {
			self.add_plugin(plugin, &verify_required_version);
		}
		self.resolve();
	}

	/// Java `public void register(JadxPlugin plugin)`.
	/// `Objects.requireNonNull(plugin)`: the handle is never null in Rust.
	pub fn register(&mut self, plugin: Shared<dyn JadxPlugin>) {
		let plugin_for_log = plugin.clone();
		let added_plugin = self.add_plugin(plugin, &VerifyRequiredVersion::new());
		let added_plugin = match added_plugin {
			None => {
				tracing::debug!(
					"Can't register plugin, it was disabled: {}",
					plugin_for_log.get_ref().get_plugin_info().get_plugin_id()
				);
				return;
			}
			Some(p) => p,
		};
		tracing::debug!("Register plugin: {}", added_plugin.get_ref().get_plugin_id());
		self.resolve();
	}

	/// Java `private @Nullable PluginContext addPlugin(JadxPlugin plugin, VerifyRequiredVersion verifyRequiredVersion)`.
	fn add_plugin(
		&mut self,
		plugin: Shared<dyn JadxPlugin>,
		verify_required_version: &VerifyRequiredVersion,
	) -> Option<Shared<PluginContext>> {
		// JAVA: plugin.getClass() -- read before the handle moves into the context
		let plugin_class_name: &'static str = plugin.get_ref().java_class_name();
		let plugin_context = Shared::new(PluginContext::new(
			self.decompiler.upgrade(),
			self.decompiler_refs.clone(),
			self.plugins_data.clone(),
			plugin,
		));
		let plugin_id = plugin_context.get_ref().get_plugin_id();
		if self.disabled_plugins.contains(&plugin_id) {
			return None;
		}
		let required_jadx_version: Option<JStr> = plugin_context
			.get_ref()
			.get_plugin_info()
			.get_required_jadx_version()
			.cloned();
		if !verify_required_version.is_compatible(required_jadx_version.as_ref()) {
			tracing::warn!(
				"Plugin '{}' not loaded: requires '{}' jadx version which it is not compatible with current: {}",
				plugin_id,
				str_or_null(required_jadx_version.as_ref()),
				verify_required_version.get_jadx_version()
			);
			return None;
		}
		tracing::debug!("Loading plugin: {}", plugin_id);
		if !self.all_plugins.insert(PluginContextKey::of(plugin_context.clone())) {
			// JAVA: "..., class " + plugin.getClass() -- Class.toString() is "class <fqcn>"
			jthrow!(
				ILLEGAL_ARGUMENT_EXCEPTION,
				"Duplicate plugin id: {}, class {}",
				plugin_id,
				class_to_string(plugin_class_name)
			);
		}
		for l in &self.add_plugin_listeners {
			l(&plugin_context);
		}
		Some(plugin_context)
	}

	/// Java `public boolean unload(String pluginId)`.
	pub fn unload_string(&mut self, plugin_id: &JStr) -> bool {
		let mut result = false;
		self.all_plugins.retain(|context| {
			if context.plugin_id() == plugin_id {
				tracing::debug!("Unload plugin: {}", plugin_id);
				result = true;
				return false;
			}
			true
		});
		self.resolve();
		result
	}

	/// Java `public SortedSet<PluginContext> getAllPluginContexts()` (live set). Element type is
	/// [`PluginContextKey`] (TreeSet key wrapper); `.context()` is the `PluginContext` itself.
	pub fn get_all_plugin_contexts(&self) -> &BTreeSet<PluginContextKey> {
		&self.all_plugins
	}

	/// Java `public SortedSet<PluginContext> getResolvedPluginContexts()` (live set). Element type is
	/// [`PluginContextKey`] (TreeSet key wrapper); `.context()` is the `PluginContext` itself.
	pub fn get_resolved_plugin_contexts(&self) -> &BTreeSet<PluginContextKey> {
		&self.resolved_plugins
	}

	/// Java `private synchronized void resolve()`.
	// JAVA: synchronized(this)
	fn resolve(&mut self) {
		// Collectors.groupingBy -> java.util.HashMap (iteration order = Java's), lists are ArrayLists
		let mut provides: crate::java::util::HashMap<JStr, JList<Shared<PluginContext>>> =
			crate::java::util::HashMap::new();
		for p in &self.all_plugins {
			let provide = p.context().get_ref().get_plugin_info().get_provides().clone();
			provides
				.compute_if_absent(provide, |_| JList::new())
				.add(p.context().clone());
		}
		let mut resolved: JList<Shared<PluginContext>> = JList::with_capacity(provides.len());
		for (provide, list) in provides.iter() {
			if list.len() == 1 {
				resolved.add(list[0].clone());
			} else {
				let suggestion = self.provide_suggestions.get(&JStrCmpKey(provide.clone()));
				if let Some(suggestion) = suggestion {
					if let Some(found) = list.iter().find(|p| &p.get_ref().get_plugin_id() == suggestion) {
						resolved.add(found.clone());
					}
				} else {
					let selected = list[0].clone();
					resolved.add(selected.clone());
					tracing::debug!(
						"Select providing '{}' plugin '{}', candidates: {}",
						provide,
						selected.get_ref().get_plugin_id(),
						list_to_jstring(list)
					);
				}
			}
		}
		self.resolved_plugins.clear();
		for p in resolved.into_items() {
			self.resolved_plugins.insert(PluginContextKey::of(p));
		}
	}

	/// Java `public void initAll()`.
	///
	/// `decompiler_now`: the decompiler this manager belongs to, borrowed by the caller
	/// (resolved question 13e: `JadxDecompiler.load` runs this under the decompiler's own guard, so
	/// `buildDefaultAppContext`'s `decompiler.getArgs()` must not lock the handle again).
	pub fn init_all(&self, decompiler_now: &JadxDecompiler) {
		self.init(decompiler_now, &self.all_plugins);
	}

	/// Java `public void initResolved()`. `decompiler_now` as in `init_all`.
	pub fn init_resolved(&self, decompiler_now: &JadxDecompiler) {
		self.init(decompiler_now, &self.resolved_plugins);
	}

	/// Java `public void init(SortedSet<PluginContext> pluginContexts)`. `decompiler_now` as in
	/// `init_all`. Call through `get_ref()`: plugins read the manager back during `plugin.init`.
	pub fn init(&self, decompiler_now: &JadxDecompiler, plugin_contexts: &BTreeSet<PluginContextKey>) {
		let def_app_context = Shared::new(self.build_default_app_context(decompiler_now));
		for key in plugin_contexts {
			let context = key.context().clone();
			let r = java_try(|| {
				if context.get_ref().get_app_context().is_none() {
					context.get().set_app_context(def_app_context.clone());
				}
				PluginContext::init(&context);
				Ok(())
			});
			match r {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					tracing::error!(error = %e, "Failed to init plugin: {}", key.plugin_id());
				}
				Err(e) => {
					// not an Exception (Error): Java does not catch it, keep unwinding
					crate::java::exceptions::throw(e);
				}
			}
		}
		for key in plugin_contexts {
			let options: Option<Shared<dyn JadxPluginOptions>> = key.context().get_ref().get_options();
			if let Some(options) = options {
				self.verify_options(key.context(), &options);
			}
		}
	}

	/// Java `public void unloadAll()`.
	pub fn unload_all(&self) {
		self.unload_sorted_set(&self.all_plugins);
	}

	/// Java `public void unloadResolved()`.
	pub fn unload_resolved(&self) {
		self.unload_sorted_set(&self.resolved_plugins);
	}

	/// Java `public void unload(SortedSet<PluginContext> pluginContexts)`.
	/// Call through `get_ref()` (plugins may read the manager back from `unload`).
	pub fn unload_sorted_set(&self, plugin_contexts: &BTreeSet<PluginContextKey>) {
		for key in plugin_contexts {
			let context = key.context().clone();
			let r = java_try(|| {
				PluginContext::unload(&context);
				Ok(())
			});
			match r {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					tracing::warn!(error = %e, "Failed to unload plugin: {}", key.plugin_id());
				}
				Err(e) => {
					crate::java::exceptions::throw(e);
				}
			}
		}
	}

	/// Java `private AppContext buildDefaultAppContext()`.
	/// `decompiler_now` is `this.decompiler`, borrowed by the caller (resolved question 13e).
	fn build_default_app_context(&self, decompiler_now: &JadxDecompiler) -> AppContext {
		let mut app_context = AppContext::new();
		app_context.set_gui_context(None);
		// JAVA: decompiler.getArgs().getFilesGetter()
		app_context.set_files_getter(decompiler_now.get_args().get_files_getter());
		app_context
	}

	/// Java `private void verifyOptions(PluginContext pluginContext, JadxPluginOptions options)`.
	fn verify_options(&self, plugin_context: &Shared<PluginContext>, options: &Shared<dyn JadxPluginOptions>) {
		let plugin_id = plugin_context.get_ref().get_plugin_id();
		let options = options.get_ref();
		let descriptions: &JList<Shared<dyn OptionDescription>> = match options.get_options_descriptions() {
			None => {
				jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Null option descriptions in plugin id: {}", plugin_id);
			}
			Some(d) => d,
		};
		let prefix = plugin_id.concat(&JStr::from("."));
		for desc_obj in descriptions.iter() {
			let desc_obj: SharedRef<'_, dyn OptionDescription> = desc_obj.get_ref();
			let opt_name: Option<JStr> = desc_obj.name().cloned();
			if opt_name.is_none() || !opt_name.as_ref().unwrap().starts_with(&prefix) {
				jthrow!(
					ILLEGAL_ARGUMENT_EXCEPTION,
					"Plugin option name should start with plugin id: '{}', option: {}",
					prefix,
					str_or_null(opt_name.as_ref())
				);
			}
			let desc = desc_obj.description();
			if desc.is_none() || desc.unwrap().is_empty() {
				jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Plugin option description not set, plugin: {}", plugin_id);
			}
			let values = desc_obj.values();
			if values.is_none() {
				jthrow!(
					ILLEGAL_ARGUMENT_EXCEPTION,
					"Plugin option values is null, option: {}, plugin: {}",
					str_or_null(opt_name.as_ref()),
					plugin_id
				);
			}
		}
	}

	/// Java `public List<JadxCodeInput> getCodeInputs()`.
	pub fn get_code_inputs(&self) -> JList<Shared<dyn JadxCodeInput>> {
		let mut result = JList::new();
		for p in self.get_resolved_plugin_contexts() {
			let ctx = p.context().get_ref();
			for code_input in ctx.get_code_inputs().iter() {
				result.add(code_input.clone());
			}
		}
		result
	}

	/// Java `public void registerAddPluginListener(Consumer<PluginContext> listener)`.
	pub fn register_add_plugin_listener(&mut self, listener: Box<dyn Fn(&Shared<PluginContext>)>) {
		self.add_plugin_listeners.push(listener);
		// run for already added plugins
		let listener = self.add_plugin_listeners.last().expect("just added");
		for p in &self.all_plugins {
			listener(p.context());
		}
	}
}

/// Java `AbstractCollection.toString()` of a `List<PluginContext>`: `[id1, id2]`
/// (`PluginContext.toString()` is `getPluginId()`).
fn list_to_jstring(list: &JList<Shared<PluginContext>>) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_str("[");
	for (i, p) in list.iter().enumerate() {
		if i != 0 {
			sb.append_str(", ");
		}
		sb.append(&p.get_ref().get_plugin_id());
	}
	sb.append_str("]");
	sb.build()
}
