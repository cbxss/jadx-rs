// Ported from jadx-core/src/main/java/jadx/api/JadxDecompiler.java

use std::path::PathBuf;

use jadx_input_api::api::plugins::input::i_code_loader::ICodeLoader;
use jadx_input_api::api::plugins::input::jadx_code_input::JadxCodeInput;
use jadx_zip::zip::i_zip_entry::IZipEntry;
use jadx_zip::zip::zip_reader::ZipReader;

use crate::api::i_code_info::ICodeInfo;
use crate::api::i_decompile_scheduler::IDecompileScheduler;
use crate::api::jadx_args::JadxArgs;
use crate::api::jadx_args_validator;
use crate::api::java_class::JavaClass;
use crate::api::java_field::JavaField;
use crate::api::java_method::JavaMethod;
use crate::api::java_node::JavaNode;
use crate::api::java_package::JavaPackage;
use crate::api::java_variable::JavaVariable;
use crate::api::metadata::annotations::node_declare_ref::NodeDeclareRef;
use crate::api::metadata::annotations::var_node::{VarNodeData, VarNodeRef};
use crate::api::metadata::annotations::var_ref::VarRef;
use crate::api::metadata::i_code_annotation::{AnnType, ICodeAnnotation};
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::api::plugins::custom_resources_loader::CustomResourcesLoader;
use crate::api::plugins::data::jadx_plugin_runtime_data::JadxPluginRuntimeData;
use crate::api::plugins::events::i_jadx_events::IJadxEvents;
use crate::api::plugins::jadx_plugin::JadxPlugin;
use crate::api::plugins::jadx_plugin_context::JadxPluginContext;
use crate::api::plugins::resources::i_resources_loader::IResourcesLoader;
use crate::api::plugins::pass::jadx_pass::JadxPass;
use crate::api::plugins::pass::types::jadx_after_load_pass;
use crate::api::plugins::pass::types::jadx_pass_type::JadxPassType;
use crate::api::resource_file::ResourceFile;
use crate::api::resource_type::ResourceType;
use crate::api::resources_loader::{ResourcesLoadCx, ResourcesLoader};
use crate::api::utils::tasks::i_task_executor::{ExecutorService, ITaskExecutor};
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::package_node::PackageNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::save_code;
use crate::core::export::export_gradle::ExportGradle;
use crate::core::export::out_dirs::OutDirs;
use crate::core::jadx;
use crate::core::plugins::events::jadx_events_impl::JadxEventsImpl;
use crate::core::plugins::jadx_plugin_manager::JadxPluginManager;
use crate::core::utils::decompiler_scheduler::DecompilerScheduler;
use crate::core::utils::exceptions::jadx_runtime_exception::{self, JADX_RUNTIME_EXCEPTION};
use crate::core::utils::files::file_utils;
use crate::core::utils::tasks::task_executor::TaskExecutor;
use crate::core::utils::utils;
use crate::core::xmlgen::resources_saver::ResourcesSaver;
use crate::ir::context::Ctx;
use crate::ir::shared::{SharedMut, SharedRef, WeakShared};
use crate::ir::{ClassId, FieldId, MethodId, PackageId, Shared};
use crate::java::exceptions::{java_try, throw, EXCEPTION, ILLEGAL_ARGUMENT_EXCEPTION, INTERRUPTED_EXCEPTION};
use crate::java::fmt::collection_to_string;
use crate::java::io::{Closeable, File};
use crate::java::lang::System;
use crate::java::object::class_to_string;
use crate::java::util::{HashMap, HashSet};
use crate::java::{JList, JResult, JStr};
use crate::jthrow;

/// Java `public interface JadxDecompiler.ProgressListener` (nested interface).
pub trait ProgressListener {
	fn progress(&self, done: i64, total: i64);
}

/// Java `public final class JadxDecompiler implements Closeable`.
///
/// Jadx API usage example:
///
/// ```text
/// JadxArgs args = new JadxArgs();
/// args.getInputFiles().add(new File("test.apk"));
/// args.setOutDir(new File("jadx-test-output"));
/// try (JadxDecompiler jadx = new JadxDecompiler(args)) {
///    jadx.load();
///    jadx.save();
/// }
/// ```
///
/// Instead of 'save()' you can iterate over decompiled classes:
///
/// ```text
///  for(JavaClass cls : jadx.getClasses()) {
///      System.out.println(cls.getCode());
///  }
/// ```
///
/// Back-references: `JadxPluginManager`, `ResourcesLoader`, `JavaClass`, `ResourceFile` and
/// `RootNode` hold the decompiler as a handle (their ports). The decompiler is built with
/// `Shared::new_cyclic` (resolved question 13a/13b); Java's `this` is `this_handle()`.
///
/// `root` is owned here (`Option<RootNode>`, Java's nullable field). The node conversions
/// (`convert_*`, `get_java_node_*`, `convert_nodes`) are associated functions taking the handle and
/// `root` explicitly: callers that already hold the decompiler's guard pass `get_root_mut()` next to
/// the handle, and the conversion never locks the decompiler again (resolved question 13e).
/// Members that Java writes against `this.root` / `getRoot()` read `self.root`.
pub struct JadxDecompiler {
	/// JAVA: this
	this_ref: WeakShared<JadxDecompiler>,
	/// Java hands this same object out through `getArgs()` (RootNode, PluginContext keep it), so it
	/// is aliased: `Shared` (rule 13h).
	args: Shared<JadxArgs>,
	plugin_manager: Shared<JadxPluginManager>,
	loaded_inputs: JList<Shared<dyn ICodeLoader>>,
	/// Aliased through `getZipReader()` (PluginContext): `Shared` (rule 13h).
zip_reader: Shared<ZipReader>,

	root: Option<RootNode>,
	classes: Option<JList<JavaClass>>,
	/// Java `List<ResourceFile>` (the `ArrayList` from `ResourcesLoader.load`); a `Vec` because
	/// `RootNode.loadResources` takes it as `&mut [ResourceFile]`.
	resources: Option<Vec<ResourceFile>>,

	decompile_scheduler: Box<dyn IDecompileScheduler>,
	/// Aliased through `getResourcesLoader()` (PluginContext, as `IResourcesLoader`): `Shared` (rule 13h).
	resources_loader: Shared<ResourcesLoader>,

	custom_code_loaders: JList<Shared<dyn ICodeLoader>>,
	/// Written by plugins during `load()` (`PluginContext` → `addCustomResourcesLoader`) while the
	/// decompiler is borrowed by its caller: a `Shared` cell reachable through `DecompilerRefs`.
	custom_resources_loaders: Shared<JList<Shared<dyn CustomResourcesLoader>>>,
	/// Java `Map<JadxPassType, List<JadxPass>>`; list type matches `RootNode.mergePasses`.
	/// Written by plugins during `load()` (`PluginContext.addPass` → `addCustomPass`) while the
	/// decompiler is borrowed by its caller: a `Shared` cell reachable through `DecompilerRefs`.
	custom_passes: Shared<HashMap<JadxPassType, Vec<Shared<dyn JadxPass>>>>,
	closeable_list: JList<Box<dyn Closeable>>,

	/// Cell holding the current events impl (`setEventsImpl` replaces it); readable through
	/// `DecompilerRefs` without the decompiler's guard.
	events: Shared<Shared<dyn IJadxEvents>>,
}

/// Not a Java type. Handles to the decompiler's reference-valued fields, cloned at construction
/// for objects that reach them while the decompiler is borrowed (`PluginContext` during
/// `load()` → plugin `init`). Java's `args`, `zipReader`, `resourcesLoader`, `customResourcesLoaders`
/// and `customPasses` are `final`; `events` is a cell, so `setEventsImpl` stays visible. Reading through these handles is
/// Java's `decompiler.getX()`.
#[derive(Clone)]
pub(crate) struct DecompilerRefs {
	pub(crate) args: Shared<JadxArgs>,
	pub(crate) zip_reader: Shared<ZipReader>,
	pub(crate) resources_loader: Shared<ResourcesLoader>,
	pub(crate) custom_resources_loaders: Shared<JList<Shared<dyn CustomResourcesLoader>>>,
	pub(crate) custom_passes: Shared<HashMap<JadxPassType, Vec<Shared<dyn JadxPass>>>>,
	pub(crate) events: Shared<Shared<dyn IJadxEvents>>,
}

impl DecompilerRefs {
	/// Java `decompiler.events()`.
	pub(crate) fn events(&self) -> Shared<dyn IJadxEvents> {
		self.events.get_ref().clone()
	}
}

/// Java `JadxDecompiler.addCustomPass(JadxPass pass)` body, on the shared map.
pub(crate) fn add_custom_pass_to(custom_passes: &Shared<HashMap<JadxPassType, Vec<Shared<dyn JadxPass>>>>, pass: Shared<dyn JadxPass>) {
	let pass_type: JadxPassType = pass.get_ref().get_pass_type();
	custom_passes.get().compute_if_absent(pass_type, |_l| Vec::new()).push(pass);
}

/// Java `JadxDecompiler.addCustomResourcesLoader(CustomResourcesLoader loader)` body, on the shared list.
pub(crate) fn add_custom_resources_loader_to(
	custom_resources_loaders: &Shared<JList<Shared<dyn CustomResourcesLoader>>>,
	loader: Shared<dyn CustomResourcesLoader>,
) {
	let mut list = custom_resources_loaders.get();
	// JAVA: customResourcesLoaders.contains(loader) — CustomResourcesLoader has identity equality
	if list.iter().any(|l| l.ptr_eq(&loader)) {
		return;
	}
	list.add(loader);
}

impl JadxDecompiler {
	/// Java `public JadxDecompiler()`.
	pub fn new() -> Shared<JadxDecompiler> {
		JadxDecompiler::new_jadx_args(JadxArgs::new())
	}

	/// Java `public JadxDecompiler(JadxArgs args)`.
	///
	/// `this` escapes into `JadxPluginManager` / `ResourcesLoader` during construction: they get the
	/// weak self handle, stored but never upgraded inside the closure (resolved question 13b).
	pub fn new_jadx_args(args: JadxArgs) -> Shared<JadxDecompiler> {
		Shared::new_cyclic(|this| {
			// JAVA: Objects.requireNonNull(args) unreachable — JadxArgs passed by value
			let disabled_plugins = args.get_disabled_plugins().clone();
			let zip_reader = Shared::new(ZipReader::new_i_jadx_zip_security(args.get_security().upcast(|a| a as _)));
			let args = Shared::new(args);
			let resources_loader = Shared::new(ResourcesLoader::new(this.clone()));
			let custom_resources_loaders = Shared::new(JList::new());
			let custom_passes = Shared::new(HashMap::new());
			let events: Shared<Shared<dyn IJadxEvents>> = Shared::new(Shared::new(JadxEventsImpl::new()).upcast(|a| a as _));
			let refs = DecompilerRefs {
				args: args.clone(),
				zip_reader: zip_reader.clone(),
				resources_loader: resources_loader.clone(),
				custom_resources_loaders: custom_resources_loaders.clone(),
				custom_passes: custom_passes.clone(),
				events: events.clone(),
			};
			// JAVA: new JadxPluginManager(this) reads decompiler.getArgs().getDisabledPlugins();
			// the decompiler is not constructed yet, so the set comes from `args` (JadxPluginManager::new).
			let plugin_manager = JadxPluginManager::new(this.clone(), disabled_plugins, refs);
			JadxDecompiler {
				this_ref: this.clone(),
				args,
				plugin_manager,
				loaded_inputs: JList::new(),
				zip_reader,
				root: None,
				classes: None,
				resources: None,
				decompile_scheduler: Box::new(DecompilerScheduler::new()),
				resources_loader,
				custom_code_loaders: JList::new(),
				custom_resources_loaders,
				custom_passes,
				closeable_list: JList::new(),
				events,
			}
		})
	}

	/// Java `this` as the handle other objects store (`Shared<JadxDecompiler>`).
	fn this_handle(&self) -> Shared<JadxDecompiler> {
		self.this_ref.upgrade()
	}

	/// Java `public void load()`.
	pub fn load(&mut self) {
		self.reset();
		jadx_args_validator::validate(self);
		tracing::info!("loading ...");
		let files_getter = self.args.get_ref().get_files_getter();
let temp_dir: PathBuf = files_getter.get().get_temp_dir();
		file_utils::update_temp_root_dir(&temp_dir);
		self.load_plugins();
		self.load_input_files();

		self.root = Some(RootNode::new_jadx_decompiler(self.this_handle(), self));
		self.root.as_mut().expect("NPE: root").init();
		// load classes and resources
		self.root.as_mut().expect("NPE: root").load_classes(&self.loaded_inputs);
		self.get_resources();
		{
			let root = self.root.as_mut().expect("NPE: root");
			let resources: &mut [ResourceFile] = self.resources.as_deref_mut().unwrap_or(&mut []);
			root.load_resources(&self.resources_loader.get_ref(), resources);
		}
		let root = self.root.as_mut().expect("NPE: root");
		root.finish_class_load();
		root.init_class_path();
		// init passes
		root.merge_passes(&self.custom_passes.get_ref());
		root.run_pre_decompile_stage();
		root.init_passes();
		self.load_finished();
	}

	/// Reload passes and plugins without processing classes and inputs
	/// Java `public void reloadPasses()`.
	pub fn reload_passes(&mut self) {
		tracing::info!("reloading (passes only) ...");
		self.custom_passes.get().clear();
		self.root.as_mut().expect("NPE: root").reset_passes();
		self.events().get().reset();
		self.unload_plugins();

		self.load_plugins();
		let root = self.root.as_mut().expect("NPE: root");
		root.merge_passes(&self.custom_passes.get_ref());
		root.restart_visitors();
		root.init_passes();
		self.load_finished();
	}

	/// Java `private void loadInputFiles()`.
	fn load_input_files(&mut self) {
		self.loaded_inputs.clear();
		let input_paths: JList<PathBuf> =
	utils::collection_map(self.args.get_ref().get_input_files(), |f: &File| f.to_path());
		let input_files: JList<PathBuf> = file_utils::expand_dirs(&input_paths);
		let start: i64 = System::current_time_millis();
		let plugin_manager: Shared<JadxPluginManager> = self.plugin_manager.clone();
		let plugin_manager = plugin_manager.get_ref();
		for plugin in plugin_manager.get_resolved_plugin_contexts().iter() {
			let plugin = plugin.context();
			let code_inputs: Vec<Shared<dyn JadxCodeInput>> = plugin.get_ref().get_code_inputs().to_vec();
			for code_loader in code_inputs.iter() {
				match java_try(|| Ok(code_loader.get().load_files(input_files.clone()))) {
					Ok(loader) => {
						// JAVA: loader != null unreachable — JadxCodeInput.loadFiles returns non-null
						if !loader.get().is_empty() {
							self.loaded_inputs.add(loader);
						}
					}
					Err(e) if e.is_instance_of(&EXCEPTION) => {
						tracing::warn!(error = %e, "Failed to load code for plugin: {}", plugin.get_ref().to_jstring());
					}
					Err(e) => throw(e),
				}
			}
		}
		drop(plugin_manager);
		self.loaded_inputs.add_all(self.custom_code_loaders.iter().cloned());
		if tracing::enabled!(tracing::Level::DEBUG) {
			let now: i64 = System::current_time_millis();
			tracing::debug!("Loaded using {} inputs plugin in {} ms", self.loaded_inputs.len(), now.wrapping_sub(start));
		}
	}

	/// Java `private void reset()`.
	fn reset(&mut self) {
		self.unload_plugins();
		self.root = None;
		self.classes = None;
		self.resources = None;
		self.events().get().reset();
	}

	/// Java `public void close()` (`Closeable`).
	pub fn close(&mut self) {
		self.reset();
		self.close_rest();
	}

	/// `close()` for a process that exits right after it (the CLI's `runSave`): identical, except
	/// the loaded `RootNode`, class wrappers and resources are leaked (`mem::forget`) instead of
	/// dropped. Java's `close()` only nulls `root` and the JVM exits without collecting it; the
	/// Rust drop walks every retained body, arena and attribute (≈2.4% of a decompile). Nothing
	/// reachable from them has a side-effecting `Drop` (PORTING.md 24 C3). Library users keep
	/// `close()`.
	pub fn close_for_exit(&mut self) {
		self.unload_plugins();
		std::mem::forget(self.root.take());
		std::mem::forget(self.classes.take());
		std::mem::forget(self.resources.take());
		self.events().get().reset();
		self.close_rest();
	}

	/// The part of `close()` after `reset()`.
	fn close_rest(&mut self) {
		close_all(&mut self.loaded_inputs, |c| c.get().close(), |c| c.get_ref().to_jstring());
		close_all(&mut self.custom_code_loaders, |c| c.get().close(), |c| c.get_ref().to_jstring());
		close_all(&mut *self.custom_resources_loaders.get(), |c| c.get().close(), |c| c.get_ref().to_jstring());
		close_all(&mut self.closeable_list, |c| c.close(), |c| c.to_jstring());
		let files_getter = self.args.get_ref().get_files_getter();
		file_utils::delete_dir_if_exists(&files_getter.get().get_temp_dir());
		self.args.get().close();
		file_utils::clear_temp_root_dir();
	}

	/// Java `private void loadPlugins()`.
	fn load_plugins(&mut self) {
		let plugin_manager: Shared<JadxPluginManager> = self.plugin_manager.clone();
		plugin_manager.get().provides_suggestion(
			JStr::from("java-input"),
			JStr::from(if self.args.get_ref().is_use_dx_input() { "java-convert" } else { "java-input" }),
		);
		let plugin_loader = self.args.get_ref().get_plugin_loader();
		plugin_manager.get().load(&mut *plugin_loader.get());
		if tracing::enabled!(tracing::Level::DEBUG) {
			let resolved: JStr = collection_to_string(plugin_manager.get_ref().get_resolved_plugin_contexts().iter(), |ctx| {
				ctx.context().get_ref().to_jstring()
			});
			tracing::debug!("Resolved plugins: {}", resolved);
		}
		// JAVA: pluginManager.initResolved() — the manager reads its decompiler; `self` is passed
		// next to the handle (resolved question 13e).
		plugin_manager.get_ref().init_resolved(self);
		if tracing::enabled!(tracing::Level::DEBUG) {
			let passes: Vec<JStr> = self
				.custom_passes
				.get_ref()
				.values()
				.flat_map(|l| l.iter())
				.map(|p| p.get_ref().get_info().get_ref().get_name())
				.collect();
			tracing::debug!("Loaded custom passes: {} {}", passes.len(), collection_to_string(passes.iter(), |p| p.clone()));
		}
	}

	/// Java `private void unloadPlugins()`.
	fn unload_plugins(&mut self) {
		self.plugin_manager.get_ref().unload_resolved();
	}

	/// Java `private void loadFinished()`.
	fn load_finished(&mut self) {
		tracing::debug!("Load finished");
		let list: Option<Vec<Shared<dyn JadxPass>>> =
			self.custom_passes.get_ref().get(&*jadx_after_load_pass::TYPE).map(|l| l.iter().cloned().collect());
		if let Some(list) = list {
			for pass in list.iter() {
				// JAVA: ((JadxAfterLoadPass) pass).init(this);
				let pass_ref = pass.get_ref();
				let after_load = pass_ref
					.as_after_load_pass()
					.unwrap_or_else(|| panic!("ClassCastException: pass is not a JadxAfterLoadPass"));
				after_load.init(self);
			}
		}
	}

	/// Java `public void registerPlugin(JadxPlugin plugin)`.
	pub fn register_plugin(&mut self, plugin: Shared<dyn JadxPlugin>) {
		self.plugin_manager.get().register(plugin);
	}

	/// Java `public void save()`.
	///
	/// Save entry points are associated functions on the handle: the save tasks lock the
	/// decompiler while they run (they reach `root`), so they run with no guard held by the caller.
	pub fn save(this: &Shared<JadxDecompiler>) {
		let (save_sources, save_resources) = {
			let d = this.get_ref();
			let args = d.args.get_ref();
			(!args.is_skip_sources(), !args.is_skip_resources())
		};
		JadxDecompiler::save_boolean_boolean(this, save_sources, save_resources);
	}

	/// Java `public void save(int intervalInMillis, ProgressListener listener)`.
	pub fn save_int_progress_listener(this: &Shared<JadxDecompiler>, interval_in_millis: i32, listener: &dyn ProgressListener) {
		match java_try(|| {
			let mut tasks: TaskExecutor<'static> = JadxDecompiler::get_save_task_executor(this);
			tasks.execute();
			let total: i64 = tasks.get_tasks_count() as i64;
			while tasks.is_running() {
				listener.progress(tasks.get_progress() as i64, total);
				// JAVA: Thread.sleep(intervalInMillis)
				if interval_in_millis < 0 {
					jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "timeout value is negative");
				}
				std::thread::sleep(std::time::Duration::from_millis(interval_in_millis as u64));
			}
			Ok(())
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&INTERRUPTED_EXCEPTION) => {
				// JAVA: unreachable — nothing in the port throws InterruptedException (std::thread::sleep
				// is not interruptible; there is no Thread.interrupt)
				tracing::error!(error = %e, "Save interrupted");
				// JAVA: Thread.currentThread().interrupt(); — the port has no thread interrupt flag
			}
			Err(e) => throw(e),
		}
	}

	/// Java `public void saveSources()`.
	pub fn save_sources(this: &Shared<JadxDecompiler>) {
		JadxDecompiler::save_boolean_boolean(this, true, false);
	}

	/// Java `public void saveResources()`.
	pub fn save_resources(this: &Shared<JadxDecompiler>) {
		JadxDecompiler::save_boolean_boolean(this, false, true);
	}

	/// Java `private void save(boolean saveSources, boolean saveResources)`.
	fn save_boolean_boolean(this: &Shared<JadxDecompiler>, save_sources: bool, save_resources: bool) {
		let mut executor: TaskExecutor<'static> = this.get().get_save_tasks_boolean_boolean(save_sources, save_resources);
		executor.execute();
		executor.await_termination();
	}

	/// Java `public ITaskExecutor getSaveTaskExecutor()`. The returned tasks lock the decompiler
	/// when run: run them with no guard on the decompiler held.
	pub fn get_save_task_executor(this: &Shared<JadxDecompiler>) -> TaskExecutor<'static> {
		let mut d = this.get();
		let save_sources: bool = !d.args.get_ref().is_skip_sources();
		let save_resources: bool = !d.args.get_ref().is_skip_resources();
		d.get_save_tasks_boolean_boolean(save_sources, save_resources)
	}

	/// Java `@Deprecated(forRemoval = true) public ExecutorService getSaveExecutor()`.
	/// Java's `@Nullable` `getInternalExecutor()` result → `Option`; `ExecutorService` is a reference
	/// type (clones share one pool), so the handle is cloned out of the local executor.
	pub fn get_save_executor(this: &Shared<JadxDecompiler>) -> Option<ExecutorService> {
		let mut executor: TaskExecutor<'static> = JadxDecompiler::get_save_task_executor(this);
		executor.execute();
		executor.get_internal_executor().cloned()
	}

	/// Java `@Deprecated(forRemoval = true) public List<Runnable> getSaveTasks()`.
	/// The `Runnable` locks the decompiler when run: run it with no guard on the decompiler held.
	pub fn get_save_tasks(&self) -> JList<Box<dyn Fn()>> {
		let this = self.this_handle();
		JList::singleton_list(Box::new(move || JadxDecompiler::save(&this)) as Box<dyn Fn()>)
	}

	/// Java `private TaskExecutor getSaveTasks(boolean saveSources, boolean saveResources)`.
	fn get_save_tasks_boolean_boolean(&mut self, save_sources: bool, save_resources: bool) -> TaskExecutor<'static> {
		if self.root.is_none() {
			jthrow!(JADX_RUNTIME_EXCEPTION, "No loaded files");
		}
		let out_dirs: OutDirs;
		let gradle_export: Option<ExportGradle>;
		if self.args.get_ref().get_export_gradle_type().is_some() {
			let out_dir: File = self.args.get_ref().get_out_dir().expect("NPE: JadxArgs.outDir").clone();
			let resources: Vec<ResourceFile> = self.get_resources().to_vec();
			let mut export = ExportGradle::new(out_dir, resources);
			{
				// JAVA: the generator reads `root` and loads resource content; it gets the decompiler
				// borrowed from this guard (rule 13e).
				let dirs = export.init(self);
				// JAVA: outDirs is the generator's own object; only its two dirs are read here
				out_dirs = OutDirs::new(dirs.get_src_out_dir().clone(), dirs.get_res_out_dir().clone());
			}
			gradle_export = Some(export);
		} else {
			gradle_export = None;
			out_dirs = OutDirs::new(
				self.args.get_ref().get_out_dir_src().expect("NPE: JadxArgs.outDirSrc").clone(),
				self.args.get_ref().get_out_dir_res().expect("NPE: JadxArgs.outDirRes").clone(),
			);
			out_dirs.make_dirs();
		}

		let mut executor: TaskExecutor<'static> = TaskExecutor::new();
		executor.set_threads_count(self.args.get_ref().get_threads_count());
		if save_resources {
			// save resources first because decompilation can stop or fail
			self.append_resources_save_tasks(&mut executor, out_dirs.get_res_out_dir());
		}
		if save_sources {
			self.append_sources_save(&mut executor, out_dirs.get_src_out_dir());
		}
		if let Some(mut gradle_export) = gradle_export {
			let this = self.this_handle();
			executor.add_sequential_task(Box::new(move || {
				// JAVA: gradleExport::generateGradleFiles (ExportGradle holds `root`); the task locks
				// the decompiler to reach it (save tasks run with no decompiler guard held).
				let d = this.get_ref();
				let root: &RootNode = d.root.as_ref().expect("NPE: root");
				gradle_export.generate_gradle_files(root);
			}));
		}
		executor
	}

	/// Java `private void appendResourcesSaveTasks(ITaskExecutor executor, File outDir)`.
	fn append_resources_save_tasks(&mut self, executor: &mut TaskExecutor<'static>, out_dir: &File) {
		if self.args.get_ref().is_skip_files_save() {
			return;
		}
		// process AndroidManifest.xml first to load complete resource ids table
		let resources: Vec<ResourceFile> = self.get_resources().to_vec();
		for resource_file in resources.iter() {
			if resource_file.get_type() == ResourceType::MANIFEST {
				// JAVA: new ResourcesSaver(this, outDir, resourceFile).run() — runs under this
				// decompiler's guard, so the content is loaded through `self` (rule 13e).
				ResourcesSaver::new(self, out_dir.clone(), resource_file.clone()).run_in(self);
				break;
			}
		}
		let mut input_file_names: HashSet<JStr> = HashSet::new();
		for f in self.args.get_ref().get_input_files().iter() {
			input_file_names.add(f.get_absolute_path());
		}
		let code_sources: HashSet<JStr> = self.collect_code_sources();

		let mut tasks: Vec<Box<dyn FnOnce() + 'static>> = Vec::new();
		for resource_file in self.get_resources().to_vec().into_iter() {
			let res_type: ResourceType = resource_file.get_type();
			if res_type == ResourceType::MANIFEST {
				// already processed
				continue;
			}
			let res_original_name: JStr = resource_file.get_original_name().clone();
			if res_type != ResourceType::ARSC && input_file_names.contains(&res_original_name) {
				// ignore resource made from an input file
				continue;
			}
			if code_sources.contains(&res_original_name) {
				// don't output code source resources (.dex, .class, etc)
				// do not trust file extensions, use only sources set as class inputs
				continue;
			}
			let saver = ResourcesSaver::new(self, out_dir.clone(), resource_file);
			tasks.push(Box::new(move || saver.run()));
		}
		executor.add_parallel_tasks(tasks);
	}

	/// Java `private Set<String> collectCodeSources()`.
	fn collect_code_sources(&self) -> HashSet<JStr> {
		let root = self.root.as_ref().expect("NPE: root");
		let mut set: HashSet<JStr> = HashSet::new();
		let classes: Vec<ClassId> = root.get_classes_boolean(true).iter().copied().collect();
		for cls in classes {
			if ClassNode::get_cls_data(root, cls).is_none() {
				// exclude synthetic classes
				continue;
			}
			let mut input_file_name: JStr =
				ClassNode::get_input_file_name(root, cls).expect("NPE: ClassNode.getInputFileName()");
			if input_file_name.ends_with(&JStr::from(".class")) {
				// cut .class name to get source .jar file
				// current template: "<optional input files>:<.jar>:<full class name>"
				// TODO: add property to set file name or reference to resource name
				let end_idx: i32 = input_file_name.last_index_of_char(b':' as u16);
				if end_idx != -1 {
					// JAVA: inputFileName.lastIndexOf(':', endIdx - 1) — last ':' at index <= endIdx - 1
					let start_idx: i32 = input_file_name.substring(0, end_idx).last_index_of_char(b':' as u16) + 1;
					input_file_name = input_file_name.substring(start_idx, end_idx);
				}
			}
			set.add(input_file_name);
		}
		set
	}

	/// Java `private void appendSourcesSave(ITaskExecutor executor, File outDir)`.
	fn append_sources_save(&mut self, executor: &mut TaskExecutor<'static>, out_dir: &File) {
		let classes: Vec<JavaClass> = self.get_classes().to_vec();
		let process_queue: JList<JavaClass> = {
			let args = self.args.get_ref();
			let root = self.root.as_mut().expect("NPE: root");
			filter_classes(&args, root, &classes)
		};
		let batches: JList<JList<JavaClass>>;
		{
			let scheduler = &self.decompile_scheduler;
			let root = self.root.as_mut().expect("NPE: root");
			match java_try(|| Ok(scheduler.build_batches(root, &process_queue))) {
				Ok(b) => batches = b,
				Err(e) if e.is_instance_of(&EXCEPTION) => throw(jadx_runtime_exception::new_string_throwable(
					Some(JStr::from("Decompilation batches build failed")),
					Some(e),
				)),
				Err(e) => throw(e),
			}
		}
		let mut decompile_tasks: Vec<Box<dyn FnOnce() + 'static>> = Vec::with_capacity(batches.len());
		// Not Java: the resources are saved by now (an earlier executor stage), so the bytes of the
		// input zips are not needed while classes are decompiled.
		let mut zip_entries: Vec<Shared<dyn IZipEntry>> =
			self.resources.iter().flatten().filter_map(|r| r.get_zip_entry().cloned()).collect();
		for decompile_batch in batches.into_items() {
			let out_dir: File = out_dir.clone();
			let release_entries = std::mem::take(&mut zip_entries);
			// Save tasks run with no decompiler guard held (see `get_save_task_executor`); each class
			// locks the decompiler to reach `root` (Java reads `cls.getClassNode()` directly).
			let this = self.this_handle();
			decompile_tasks.push(Box::new(move || {
				for entry in release_entries {
					entry.get_ref().release_zip_memory();
				}
				for cls in decompile_batch.iter() {
					match java_try(|| {
						let cls_node: ClassId = cls.get_class_node();
						let mut d = this.get();
						let root: &mut RootNode = d.root.as_mut().expect("NPE: root");
						let code: Shared<dyn ICodeInfo> = root.with_class_unit(cls_node, |cx| ClassNode::get_code(cx, cls_node));
						save_code::save_file_class_node_i_code_info(root, &out_dir, cls_node, Some(&code));
						Ok(())
					}) {
						Ok(()) => {}
						Err(e) if e.is_instance_of(&EXCEPTION) => {
							let d = this.get_ref();
							let root: &RootNode = d.root.as_ref().expect("NPE: root");
							tracing::error!(error = %e, "Error saving class: {}", cls.to_jstring(root));
						}
						Err(e) => throw(e),
					}
				}
			}));
		}
		executor.add_parallel_tasks(decompile_tasks);
	}

	/// Java `public synchronized List<JavaClass> getClasses()`.
	pub fn get_classes(&mut self) -> &[JavaClass] {
		// JAVA: synchronized(this)
		if self.root.is_none() {
			return &[];
		}
		if self.classes.is_none() {
			let this = self.this_handle();
			let root = self.root.as_mut().expect("NPE: root");
			let class_node_list: Vec<ClassId> = root.get_classes().iter().copied().collect();
			let mut cls_list: JList<JavaClass> = JList::with_capacity(class_node_list.len());
			for class_node in class_node_list {
				if !root.arenas.classes[class_node].contains_a_flag(AFlag::DONT_GENERATE)
					&& !ClassNode::is_inner(root, class_node)
				{
					cls_list.add(JadxDecompiler::convert_class_node(&this, root, class_node));
				}
			}
			self.classes = Some(JList::unmodifiable(cls_list.into_items()));
		}
		self.classes.as_ref().map(|c| &c[..]).unwrap_or(&[])
	}

	/// Java `public List<JavaClass> getClassesWithInners()`.
	pub fn get_classes_with_inners(&mut self) -> JList<JavaClass> {
		let this = self.this_handle();
		let root = self.root.as_mut().expect("NPE: root");
		let classes: Vec<ClassId> = root.get_classes().iter().copied().collect();
		utils::collection_map(&classes, |c: &ClassId| JadxDecompiler::convert_class_node(&this, root, *c))
	}

	/// Java `public synchronized List<ResourceFile> getResources()`.
	pub fn get_resources(&mut self) -> &[ResourceFile] {
		// JAVA: synchronized(this)
		if self.resources.is_none() {
			let root = match self.root.as_mut() {
				None => return &[],
				Some(root) => root,
			};
			// JAVA: resourcesLoader.load(root) — the loader reads decompiler state through `cx` (rule 13e)
			// `args` / `zipReader` are read through short shared guards held for the load only.
			let loaded: Vec<ResourceFile> = {
				let args = self.args.get_ref();
				let zip_reader = self.zip_reader.get_ref();
				let mut cx = ResourcesLoadCx {
					args: &args,
					zip_reader: &zip_reader,
					closeable_list: &mut self.closeable_list,
					custom_resources_loaders: &self.custom_resources_loaders,
				};
				let resources_loader = self.resources_loader.get_ref();
				resources_loader.load(&mut cx, root).into_items()
			};
			self.resources = Some(loaded);
		}
		self.resources.as_ref().map(|r| &r[..]).unwrap_or(&[])
	}

	/// Java `public List<JavaPackage> getPackages()`.
	pub fn get_packages(&mut self) -> JList<JavaPackage> {
		let this = self.this_handle();
		let root = self.root.as_mut().expect("NPE: root");
		let packages: Vec<PackageId> = root.get_packages().iter().copied().collect();
		utils::collection_map(&packages, |p: &PackageId| JadxDecompiler::convert_package_node(&this, root, *p))
	}

	/// Java `public int getErrorsCount()`.
	pub fn get_errors_count(&self) -> i32 {
		match &self.root {
			None => 0,
			Some(root) => root.get_errors_counter().get_error_count(),
		}
	}

	/// Java `public int getWarnsCount()`.
	pub fn get_warns_count(&self) -> i32 {
		match &self.root {
			None => 0,
			Some(root) => root.get_errors_counter().get_warns_count(),
		}
	}

	/// Java `public void printErrorsReport()`.
	pub fn print_errors_report(&self) {
		let root = match &self.root {
			None => return,
			Some(root) => root,
		};
		root.get_clsp().print_missing_classes();
		root.get_errors_counter().print_report(root);
	}

	/// Internal API. Not Stable!
	/// Java `@ApiStatus.Internal public RootNode getRoot()`.
	///
	/// Java returns the nullable field; every in-scope caller dereferences it after `load()`
	/// (PORTING.md resolved question 3), so a missing root is the NPE here.
	pub fn get_root(&self) -> &RootNode {
		self.root.as_ref().expect("NPE: JadxDecompiler.root")
	}

	/// `&mut` twin of `get_root` (Java callers mutate the returned RootNode).
	pub fn get_root_mut(&mut self) -> &mut RootNode {
		self.root.as_mut().expect("NPE: JadxDecompiler.root")
	}

	/// Get JavaClass by ClassNode without loading and decompilation
	/// Java `@ApiStatus.Internal synchronized JavaClass convertClassNode(ClassNode cls)`.
	///
	/// `this` is the decompiler handle (Java receiver); `root` is its root, passed by a caller that
	/// already holds the decompiler (no second lock is taken here).
	pub(crate) fn convert_class_node(this: &Shared<JadxDecompiler>, root: &mut RootNode, cls: ClassId) -> JavaClass {
		// JAVA: synchronized(this)
		let java_class: Option<JavaClass> = ClassNode::get_java_node(root, cls).cloned();
		match java_class {
			Some(java_class) => java_class,
			None => {
				let java_class: JavaClass = if ClassNode::is_inner(root, cls) {
					let parent_class: ClassId = ClassNode::get_parent_class(root, cls);
					let parent: JavaClass = JadxDecompiler::convert_class_node(this, root, parent_class);
					JavaClass::new_class_node_java_class(cls, parent)
				} else {
					JavaClass::new_class_node_jadx_decompiler(cls, this.clone())
				};
				ClassNode::set_java_node(root, cls, java_class.clone());
				java_class
			}
		}
	}

	/// Java `@ApiStatus.Internal synchronized JavaField convertFieldNode(FieldNode fld)`.
	pub(crate) fn convert_field_node(this: &Shared<JadxDecompiler>, root: &mut RootNode, fld: FieldId) -> JavaField {
		// JAVA: synchronized(this)
		let java_field: Option<JavaField> = FieldNode::get_java_node(root, fld).cloned();
		match java_field {
			Some(java_field) => java_field,
			None => {
				let parent: ClassId = FieldNode::get_parent_class(root, fld);
				let parent_cls: JavaClass = JadxDecompiler::convert_class_node(this, root, parent);
				let java_field = JavaField::new(parent_cls, fld);
				FieldNode::set_java_node(root, fld, java_field.clone());
				java_field
			}
		}
	}

	/// Java `@ApiStatus.Internal synchronized JavaMethod convertMethodNode(MethodNode mth)`.
	pub(crate) fn convert_method_node(this: &Shared<JadxDecompiler>, root: &mut RootNode, mth: MethodId) -> JavaMethod {
		// JAVA: synchronized(this)
		let java_method: Option<JavaMethod> = MethodNode::get_java_node(root, mth).cloned();
		match java_method {
			Some(java_method) => java_method,
			None => {
				let parent: ClassId = MethodNode::get_parent_class(root, mth);
				let java_method = JavaMethod::new(JadxDecompiler::convert_class_node(this, root, parent), mth);
				MethodNode::set_java_node(root, mth, java_method.clone());
				java_method
			}
		}
	}

	/// Java `@ApiStatus.Internal synchronized JavaPackage convertPackageNode(PackageNode pkg)`.
	pub fn convert_package_node(this: &Shared<JadxDecompiler>, root: &mut RootNode, pkg: PackageId) -> JavaPackage {
		// JAVA: synchronized(this)
		if let Some(found_pkg) = root.arenas.packages[pkg].get_java_node() {
			return found_pkg.clone();
		}
		let pkg_classes: Vec<ClassId> = root.arenas.packages[pkg].get_classes().iter().copied().collect();
		let cls_list: JList<JavaClass> =
			utils::collection_map(&pkg_classes, |c: &ClassId| JadxDecompiler::convert_class_node(this, root, *c));
		let classes_no_dup: JList<ClassId> = PackageNode::get_classes_no_dup(root, pkg);
		let cls_list_no_dup: JList<JavaClass> =
			utils::collection_map(&classes_no_dup, |c: &ClassId| JadxDecompiler::convert_class_node(this, root, *c));
		let sub_packages: Vec<PackageId> = root.arenas.packages[pkg].get_sub_packages().iter().copied().collect();
		let sub_pkgs_count: usize = sub_packages.len();
		let mut sub_pkgs: JList<JavaPackage> =
			if sub_pkgs_count == 0 { JList::empty_list() } else { JList::with_capacity(sub_pkgs_count) };
		// JAVA: Java constructs JavaPackage with the (still empty) subPkgs list and fills that same
		// list afterwards. JavaPackage holds its list by value here, so the subpackages are converted
		// first; the constructor has no side effects and pkg.setJavaNode still runs after the
		// recursion, so the observable order is unchanged.
		if sub_pkgs_count != 0 {
			// add subpackages after parent to avoid endless recursion
			for sub_package in sub_packages {
				sub_pkgs.add(JadxDecompiler::convert_package_node(this, root, sub_package));
			}
		}
		let java_pkg = JavaPackage::new_package_node_list_list_list(pkg, cls_list, cls_list_no_dup, sub_pkgs);
		root.arenas.packages[pkg].set_java_node(java_pkg.clone());
		java_pkg
	}

	/// Java `@Nullable public JavaClass searchJavaClassByOrigFullName(String fullName)`.
	pub fn search_java_class_by_orig_full_name(&mut self, full_name: &JStr) -> Option<JavaClass> {
		let this = self.this_handle();
		let root = self.root.as_mut().expect("NPE: getRoot()");
		let found: Option<ClassId> = {
			let r: &RootNode = root;
			r.get_classes().iter().copied().find(|&cls| ClassInfo::get_full_name(r, ClassNode::get_class_info(r, cls)) == *full_name)
		};
		found.map(|cls| JadxDecompiler::convert_class_node(&this, root, cls))
	}

	/// Java `@Nullable public ClassNode searchClassNodeByOrigFullName(String fullName)`.
	pub fn search_class_node_by_orig_full_name(&self, full_name: &JStr) -> Option<ClassId> {
		let root = self.root.as_ref().expect("NPE: getRoot()");
		root.get_classes()
			.iter()
			.copied()
			.find(|&cls| ClassInfo::get_full_name(root, ClassNode::get_class_info(root, cls)) == *full_name)
	}

	// returns parent if class contains DONT_GENERATE flag.
	/// Java `@Nullable public JavaClass searchJavaClassOrItsParentByOrigFullName(String fullName)`.
	pub fn search_java_class_or_its_parent_by_orig_full_name(&mut self, full_name: &JStr) -> Option<JavaClass> {
		let this = self.this_handle();
		let root = self.root.as_mut().expect("NPE: getRoot()");
		let node: Option<ClassId> = {
			let r: &RootNode = root;
			r.get_classes().iter().copied().find(|&cls| ClassInfo::get_full_name(r, ClassNode::get_class_info(r, cls)) == *full_name)
		};
		if let Some(node) = node {
			if root.arenas.classes[node].contains_a_flag(AFlag::DONT_GENERATE) {
				let top = ClassNode::get_top_parent_class(root, node);
				return Some(JadxDecompiler::convert_class_node(&this, root, top));
			} else {
				return Some(JadxDecompiler::convert_class_node(&this, root, node));
			}
		}
		None
	}

	/// Java `@Nullable public JavaClass searchJavaClassByAliasFullName(String fullName)`.
	pub fn search_java_class_by_alias_full_name(&mut self, full_name: &JStr) -> Option<JavaClass> {
		let this = self.this_handle();
		let root = self.root.as_mut().expect("NPE: getRoot()");
		let found: Option<ClassId> = {
			let r: &RootNode = root;
			r.get_classes().iter().copied().find(|&cls| ClassInfo::get_alias_full_name(r, ClassNode::get_class_info(r, cls)) == *full_name)
		};
		found.map(|cls| JadxDecompiler::convert_class_node(&this, root, cls))
	}

	/// Java `@Nullable public JavaNode getJavaNodeByRef(ICodeNodeRef ann)`.
	pub fn get_java_node_by_ref(this: &Shared<JadxDecompiler>, root: &mut RootNode, ann: &CodeNodeRef) -> Option<Box<dyn JavaNode>> {
		let ann: Shared<dyn ICodeAnnotation> = Shared::new(ann.clone()).upcast(|a| a as _);
		JadxDecompiler::get_java_node_by_code_annotation(this, root, None, Some(&ann))
	}

	/// Java `@Nullable public JavaNode getJavaNodeByCodeAnnotation(@Nullable ICodeInfo codeInfo,
	/// @Nullable ICodeAnnotation ann)`.
	pub fn get_java_node_by_code_annotation(
		this: &Shared<JadxDecompiler>,
		root: &mut RootNode,
		code_info: Option<&Shared<dyn ICodeInfo>>,
		ann: Option<&Shared<dyn ICodeAnnotation>>,
	) -> Option<Box<dyn JavaNode>> {
		let ann = ann?;
		let ann_type: AnnType = ann.get_ref().get_ann_type();
		match ann_type {
			AnnType::CLASS => match node_ref_of(ann) {
				CodeNodeRef::Class(cls) => Some(Box::new(JadxDecompiler::convert_class_node(this, root, cls))),
				_ => panic!("ClassCastException: annotation is not a ClassNode"),
			},
			AnnType::METHOD => match node_ref_of(ann) {
				CodeNodeRef::Method(mth) => Some(Box::new(JadxDecompiler::convert_method_node(this, root, mth))),
				_ => panic!("ClassCastException: annotation is not a MethodNode"),
			},
			AnnType::FIELD => match node_ref_of(ann) {
				CodeNodeRef::Field(fld) => Some(Box::new(JadxDecompiler::convert_field_node(this, root, fld))),
				_ => panic!("ClassCastException: annotation is not a FieldNode"),
			},
			AnnType::PKG => match node_ref_of(ann) {
				CodeNodeRef::Pkg(pkg) => Some(Box::new(JadxDecompiler::convert_package_node(this, root, pkg))),
				_ => panic!("ClassCastException: annotation is not a PackageNode"),
			},
			AnnType::DECLARATION => {
				let decl = ann
					.downcast::<NodeDeclareRef>(|a| a as &dyn std::any::Any)
					.expect("ClassCastException: annotation is not a NodeDeclareRef");
				let node: CodeNodeRef = decl.get_ref().get_node().clone();
				let node_ann: Shared<dyn ICodeAnnotation> = Shared::new(node).upcast(|a| a as _);
				JadxDecompiler::get_java_node_by_code_annotation(this, root, code_info, Some(&node_ann))
			}
			AnnType::VAR => match node_ref_of(ann) {
				CodeNodeRef::Var(var_node) => Some(Box::new(JadxDecompiler::resolve_var_node(this, root, &var_node))),
				_ => panic!("ClassCastException: annotation is not a VarNode"),
			},
			AnnType::VAR_REF => {
				let var_ref = ann
					.downcast::<VarRef>(|a| a as &dyn std::any::Any)
					.expect("ClassCastException: annotation is not a VarRef");
				let var_ref = var_ref.get_ref();
				JadxDecompiler::resolve_var_ref(this, root, code_info, &var_ref).map(|v| Box::new(v) as Box<dyn JavaNode>)
			}
			AnnType::OFFSET => {
				// offset annotation don't have java node object
				None
			}
			_ => {
				let class_name: &'static str = ann.get_ref().java_class_name();
				jthrow!(
					JADX_RUNTIME_EXCEPTION,
					"Unknown annotation type: {}, class: {}",
					ann_type.to_jstring(),
					class_to_string(class_name)
				)
			}
		}
	}

	/// Java `private JavaVariable resolveVarNode(VarNode varNode)`.
	fn resolve_var_node(this: &Shared<JadxDecompiler>, root: &mut RootNode, var_node: &VarNodeRef) -> JavaVariable {
		let java_node: JavaMethod = JadxDecompiler::convert_method_node(this, root, var_node.get_mth());
		JavaVariable::new(java_node, var_node.clone())
	}

	/// Java `@Nullable private JavaVariable resolveVarRef(ICodeInfo codeInfo, VarRef varRef)`.
	fn resolve_var_ref(
		this: &Shared<JadxDecompiler>,
		root: &mut RootNode,
		code_info: Option<&Shared<dyn ICodeInfo>>,
		var_ref: &VarRef,
	) -> Option<JavaVariable> {
		let code_info = match code_info {
			None => {
				jthrow!(JADX_RUNTIME_EXCEPTION, "Missing code info for resolve VarRef: {}", var_ref.to_jstring(root))
			}
			Some(code_info) => code_info,
		};
		let metadata = code_info.get().get_code_metadata();
		let var_node_ann: Option<Shared<dyn ICodeAnnotation>> = metadata.get().get_at(var_ref.get_ref_pos());
		if let Some(var_node_ann) = var_node_ann {
			if var_node_ann.get_ref().get_ann_type() == AnnType::DECLARATION {
				let decl = var_node_ann
					.downcast::<NodeDeclareRef>(|a| a as &dyn std::any::Any)
					.expect("ClassCastException: annotation is not a NodeDeclareRef");
				let node_ref: CodeNodeRef = decl.get_ref().get_node().clone();
				if node_ref.get_ann_type() == AnnType::VAR {
					return match node_ref {
						CodeNodeRef::Var(var_node) => Some(JadxDecompiler::resolve_var_node(this, root, &var_node)),
						_ => panic!("ClassCastException: node is not a VarNode"),
					};
				}
			}
		}
		None
	}

	/// Java `List<JavaNode> convertNodes(Collection<? extends ICodeNodeRef> nodesList)`.
	pub(crate) fn convert_nodes(this: &Shared<JadxDecompiler>, root: &mut RootNode, nodes_list: &[CodeNodeRef]) -> JList<Box<dyn JavaNode>> {
		let mut result: JList<Box<dyn JavaNode>> = JList::new();
		for node in nodes_list.iter() {
			if let Some(java_node) = JadxDecompiler::get_java_node_by_ref(this, root, node) {
				result.add(java_node);
			}
		}
		result
	}

	/// Java `@Nullable public JavaNode getJavaNodeAtPosition(ICodeInfo codeInfo, int pos)`.
	pub fn get_java_node_at_position(
		this: &Shared<JadxDecompiler>,
		root: &mut RootNode,
		code_info: &Shared<dyn ICodeInfo>,
		pos: i32,
	) -> Option<Box<dyn JavaNode>> {
		let ann: Option<Shared<dyn ICodeAnnotation>> = code_info.get().get_code_metadata().get().get_at(pos);
		JadxDecompiler::get_java_node_by_code_annotation(this, root, Some(code_info), ann.as_ref())
	}

	/// Java `@Nullable public JavaNode getClosestJavaNode(ICodeInfo codeInfo, int pos)`.
	pub fn get_closest_java_node(
		this: &Shared<JadxDecompiler>,
		root: &mut RootNode,
		code_info: &Shared<dyn ICodeInfo>,
		pos: i32,
	) -> Option<Box<dyn JavaNode>> {
		let ann: Option<Shared<dyn ICodeAnnotation>> = code_info.get().get_code_metadata().get().get_closest_up(pos);
		JadxDecompiler::get_java_node_by_code_annotation(this, root, Some(code_info), ann.as_ref())
	}

	/// Java `@Nullable public JavaNode getEnclosingNode(ICodeInfo codeInfo, int pos)`.
	pub fn get_enclosing_node(
		this: &Shared<JadxDecompiler>,
		root: &mut RootNode,
		code_info: &Shared<dyn ICodeInfo>,
		pos: i32,
	) -> Option<Box<dyn JavaNode>> {
		let obj: Option<CodeNodeRef> = code_info.get().get_code_metadata().get().get_node_at(pos);
		let obj = obj?;
		JadxDecompiler::get_java_node_by_ref(this, root, &obj)
	}

	/// Java `public void reloadCodeData()`.
	pub fn reload_code_data(&mut self) {
		self.root.as_mut().expect("NPE: root").notify_code_data_listeners();
	}

	/// Java `public JadxArgs getArgs()`: a short read guard on the shared args (hold it for one
	/// statement; use `get_args_handle` to keep the object).
	pub fn get_args(&self) -> SharedRef<'_, JadxArgs> {
		self.args.get_ref()
	}

	/// Write-guard twin of `get_args` (Java callers mutate the returned JadxArgs).
	pub fn get_args_mut(&self) -> SharedMut<'_, JadxArgs> {
		self.args.get()
	}

	/// Java `public JadxArgs getArgs()` as the handle (the same object, rule 13g).
	pub fn get_args_handle(&self) -> Shared<JadxArgs> {
		self.args.clone()
	}

	/// Java `public JadxPluginManager getPluginManager()` (handle clone, resolved question 13g).
	pub fn get_plugin_manager(&self) -> Shared<JadxPluginManager> {
		self.plugin_manager.clone()
	}

	/// Java `public IDecompileScheduler getDecompileScheduler()`.
	pub fn get_decompile_scheduler(&self) -> &dyn IDecompileScheduler {
		&*self.decompile_scheduler
	}

	/// Java `public IJadxEvents events()`.
	pub fn events(&self) -> Shared<dyn IJadxEvents> {
		self.events.get_ref().clone()
	}

	/// Java `public void setEventsImpl(IJadxEvents eventsImpl)`.
	pub fn set_events_impl(&mut self, events_impl: Shared<dyn IJadxEvents>) {
		*self.events.get() = events_impl;
	}

	/// Java `public void addCustomCodeLoader(ICodeLoader customCodeLoader)`.
	pub fn add_custom_code_loader(&mut self, custom_code_loader: Shared<dyn ICodeLoader>) {
		self.custom_code_loaders.add(custom_code_loader);
	}

	/// Java `public List<ICodeLoader> getCustomCodeLoaders()`.
	pub fn get_custom_code_loaders(&self) -> &JList<Shared<dyn ICodeLoader>> {
		&self.custom_code_loaders
	}

	/// Java `public void addCustomResourcesLoader(CustomResourcesLoader loader)`.
	pub fn add_custom_resources_loader(&mut self, loader: Shared<dyn CustomResourcesLoader>) {
		add_custom_resources_loader_to(&self.custom_resources_loaders, loader);
	}

	/// Java `public List<CustomResourcesLoader> getCustomResourcesLoaders()`.
	pub fn get_custom_resources_loaders(&self) -> SharedRef<'_, JList<Shared<dyn CustomResourcesLoader>>> {
		self.custom_resources_loaders.get_ref()
	}

	/// `&mut` twin of `get_custom_resources_loaders`.
	pub fn get_custom_resources_loaders_mut(&self) -> SharedMut<'_, JList<Shared<dyn CustomResourcesLoader>>> {
		self.custom_resources_loaders.get()
	}

	/// Java `public void addCustomPass(JadxPass pass)`.
	pub fn add_custom_pass(&mut self, pass: Shared<dyn JadxPass>) {
		add_custom_pass_to(&self.custom_passes, pass);
	}

	/// Java `public ResourcesLoader getResourcesLoader()`: a short read guard.
	pub fn get_resources_loader(&self) -> SharedRef<'_, ResourcesLoader> {
		self.resources_loader.get_ref()
	}

	/// Write-guard twin of `get_resources_loader`.
	pub fn get_resources_loader_mut(&self) -> SharedMut<'_, ResourcesLoader> {
		self.resources_loader.get()
	}

	/// Java `public ResourcesLoader getResourcesLoader()` as the handle, upcast to the interface
	/// view plugins see (`IResourcesLoader`, rule 13g).
	pub fn get_resources_loader_handle(&self) -> Shared<dyn IResourcesLoader> {
		self.resources_loader.clone().upcast(|a| a as _)
	}

	/// Split-borrow of `getResourcesLoader()` + `getRoot()` (rule 13e): a write guard on the loader
	/// next to the decompiler-owned root.
	pub(crate) fn get_resources_loader_and_root_mut(&mut self) -> (SharedMut<'_, ResourcesLoader>, &mut RootNode) {
		(self.resources_loader.get(), self.root.as_mut().expect("NPE: JadxDecompiler.root"))
	}

	/// Java `public ZipReader getZipReader()`: a short read guard.
	pub fn get_zip_reader(&self) -> SharedRef<'_, ZipReader> {
		self.zip_reader.get_ref()
	}

	/// Java `public ZipReader getZipReader()` as the handle (the same object, rule 13g).
	pub fn get_zip_reader_handle(&self) -> Shared<ZipReader> {
		self.zip_reader.clone()
	}

	/// Java `public void addCloseable(Closeable closeable)`.
	pub fn add_closeable(&mut self, closeable: Box<dyn Closeable>) {
		self.closeable_list.add(closeable);
	}

	/// Java `public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		JStr::from("jadx decompiler ").concat(&get_version())
	}
}

impl Closeable for JadxDecompiler {
	/// Java `close()` declares no checked exception.
	fn close(&mut self) -> JResult<()> {
		JadxDecompiler::close(self);
		Ok(())
	}

	/// Java `toString()` seen through a `Closeable` reference.
	fn to_jstring(&self) -> JStr {
		JadxDecompiler::to_jstring(self)
	}
}

crate::java_to_string_no_cx!(JadxDecompiler);

/// Java `public static String getVersion()`.
pub fn get_version() -> JStr {
	jadx::get_version()
}

/// Java `private void closeAll(List<? extends Closeable> list)`.
/// `close` is the element's `Closeable.close()` and `to_string` its `toString()` (the element types
/// are different handles).
fn close_all<T>(list: &mut JList<T>, mut close: impl FnMut(&mut T) -> JResult<()>, to_string: impl Fn(&T) -> JStr) {
	// JAVA: try { for (...) { try { close } catch (Exception e) { warn } } } finally { list.clear(); }
	let mut i = 0;
	while i < list.len() {
		let closeable: &mut T = list.get_mut(i);
		match java_try(|| close(closeable)) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				// JAVA-NONDET: '{}' is the closeable's toString(); un-overridden it is
				// Object.toString() (class@identityHash), Closeable::to_jstring's default stand-in.
				tracing::warn!(error = %e, "Fail to close '{}'", to_string(&list[i]));
			}
			Err(e) => {
				list.clear();
				throw(e);
			}
		}
		i += 1;
	}
	list.clear();
}

/// Java `private List<JavaClass> filterClasses(List<JavaClass> classes)`.
/// Reads `args` and mutates `root` (disjoint fields of the decompiler), so it takes both.
fn filter_classes(args: &JadxArgs, root: &mut RootNode, classes: &[JavaClass]) -> JList<JavaClass> {
	let class_filter: Option<&dyn Fn(&JStr) -> bool> = args.get_class_filter();
	let mut list: JList<JavaClass> = JList::with_capacity(classes.len());
	for cls in classes.iter() {
		let cls_node: ClassId = cls.get_class_node();
		if root.arenas.classes[cls_node].contains_a_flag(AFlag::DONT_GENERATE) {
			continue;
		}
		if let Some(class_filter) = class_filter {
			let full_name: JStr = ClassInfo::get_full_name(root, ClassNode::get_class_info(root, cls_node));
			if !class_filter(&full_name) {
				if !args.is_include_dependencies() {
					root.arenas.classes[cls_node].add_a_flag(AFlag::DONT_GENERATE);
				}
				continue;
			}
		}
		list.add(cls.clone());
	}
	list
}

/// `(ClassNode) ann` / `(MethodNode) ann` / ...: node annotations are stored as `CodeNodeRef`.
fn node_ref_of(ann: &Shared<dyn ICodeAnnotation>) -> CodeNodeRef {
	if ann.is::<VarNodeData>() {
		// JAVA: (VarNode) ann. A `VarNode` is born inside its `VarNodeRef` (`Arc`; the
		// constructors return the `Arc` and `VarNodeData` is not `Clone`), and codegen attaches it
		// only as `CodeNodeRef::Var` (definitions), so no `Shared<VarNodeData>` annotation exists.
		unreachable!("JadxDecompiler.java:648: VarNode annotation outside its VarNodeRef");
	}
	let node_ref = ann
		.downcast::<CodeNodeRef>(|a| a as &dyn std::any::Any)
		.expect("ClassCastException: annotation is not an ICodeNodeRef");
	let r = node_ref.get_ref().clone();
	r
}
