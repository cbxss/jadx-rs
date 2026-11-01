// Ported from jadx-core/src/main/java/jadx/api/plugins/JadxPluginContext.java

use jadx_input_api::api::plugins::input::jadx_code_input::JadxCodeInput;
use jadx_zip::zip::zip_reader::ZipReader;

use crate::api::jadx_args::JadxArgs;
use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::plugins::custom_resources_loader::CustomResourcesLoader;
use crate::api::plugins::data::i_jadx_files::IJadxFiles;
use crate::api::plugins::data::i_jadx_plugins::IJadxPlugins;
use crate::api::plugins::events::i_jadx_events::IJadxEvents;
use crate::api::plugins::gui::jadx_gui_context::JadxGuiContext;
use crate::api::plugins::options::jadx_plugin_options::JadxPluginOptions;
use crate::api::plugins::pass::jadx_pass::JadxPass;
use crate::api::plugins::resources::i_resources_loader::IResourcesLoader;
use crate::ir::Shared;
use crate::java::JStr;

/// Java `public interface JadxPluginContext`.
///
/// Interface with open implementors (`PluginContext`, `jadx.core.plugins.PluginContext`), so it is
/// a `trait` (PORTING.md: interface with open impls -> `trait`). TYPES.tsv: scope `value`, equality
/// `java`, empty Rust column. Plugins receive it as `&mut dyn JadxPluginContext`
/// (`JadxPlugin::init`), so the trait stays object-safe: no generic methods, no `Self` by value.
///
/// Receivers: the registration methods (`addPass`, `add_custom_resources_loader`, `addCodeInput`,
/// `registerOptions`, `registerInputsHashSupplier`) change the context and take `&mut self`; the getters take `&self`.
///
/// Handles (PORTING.md rule 9 and resolved question 1):
/// - `JadxPass`, `JadxCodeInput`, `JadxPluginOptions`, `IResourcesLoader`, `JadxGuiContext`,
///   `IJadxEvents`, `IJadxFiles`, `IJadxPlugins` are identity-equality interfaces with empty Rust
///   columns, so each handle is `Shared<dyn I>`.
/// - `JadxDecompiler` is a shared object (`PluginContext.decompiler`, `JadxPluginsData::new`), so
///   `getDecompiler()` returns the handle.
/// - `JadxArgs` and `ZipReader` are aliased through `getArgs()` / `getZipReader()`, so
///   `JadxDecompiler.args` and `JadxDecompiler.zipReader` are `Shared<_>` (rule 13h) and both
///   getters return the handle of the same object (`get_args_handle()` / `get_zip_reader_handle()`).
/// - `Supplier<String>` -> `Box<dyn Fn() -> JStr>` (OWNERSHIP.tsv `PluginContext.inputsHashSupplier`).
///
/// No overloads in OVERLOADS.tsv for this interface, so every member keeps its plain snake_case
/// name. Members are in Java order.
pub trait JadxPluginContext {
    /// Java `JadxArgs getArgs()`: `JadxDecompiler.args` is a `Shared<JadxArgs>`, so the same
    /// object's handle is returned.
    fn get_args(&self) -> Shared<JadxArgs>;

    /// Java `JadxDecompiler getDecompiler()`.
    fn get_decompiler(&self) -> Shared<JadxDecompiler>;

    /// Java `void addPass(JadxPass pass)`.
    fn add_pass(&mut self, pass: Shared<dyn JadxPass>);

    /// Not a Java member. DEVIATION: Java plugins call
    /// `context.getDecompiler().addCustomResourcesLoader(loader)`, but during `load()` (plugin
    /// `init`) the decompiler is borrowed by its caller, so `get_decompiler()` cannot be locked
    /// there. This method is that call, reached through the context: the implementation runs the
    /// body of Java `JadxDecompiler.addCustomResourcesLoader(CustomResourcesLoader loader)` on the
    /// decompiler's shared loader list (skip if already present by identity, else append).
    /// Used from plugin `init` by `ApksInputPlugin`, `ApkmInputPlugin`, `XapkInputPlugin`.
    fn add_custom_resources_loader(&mut self, loader: Shared<dyn CustomResourcesLoader>);

    /// Java `void addCodeInput(JadxCodeInput codeInput)`.
    fn add_code_input(&mut self, code_input: Shared<dyn JadxCodeInput>);

    /// Java `void registerOptions(JadxPluginOptions options)`.
    fn register_options(&mut self, options: Shared<dyn JadxPluginOptions>);

    /// Function to calculate hash of all options which can change output code.
    /// Hash for input files ({@link JadxArgs#getInputFiles()}) and registered options
    /// calculated by default implementations.
    ///
    /// Java `void registerInputsHashSupplier(Supplier<String> supplier)`.
    fn register_inputs_hash_supplier(&mut self, supplier: Box<dyn Fn() -> JStr>);

    /// Customize resource loading.
    ///
    /// Java `IResourcesLoader getResourcesLoader()`.
    fn get_resources_loader(&self) -> Shared<dyn IResourcesLoader>;

    /// Access to jadx-gui specific methods.
    ///
    /// Java `@Nullable JadxGuiContext getGuiContext()`: `None` = Java `null`.
    fn get_gui_context(&self) -> Option<Shared<dyn JadxGuiContext>>;

    /// Subscribe and send events.
    ///
    /// Java `IJadxEvents events()`.
    fn events(&self) -> Shared<dyn IJadxEvents>;

    /// Access to registered plugins and runtime data.
    ///
    /// Java `IJadxPlugins plugins()`. `IJadxPlugins` has the generic member `get_instance`, so
    /// `dyn IJadxPlugins` is only valid once that member is `where Self: Sized` (see guide_gaps).
    fn plugins(&self) -> Shared<dyn IJadxPlugins>;

    /// Access to plugin specific files and directories.
    ///
    /// Java `IJadxFiles files()`.
    fn files(&self) -> Shared<dyn IJadxFiles>;

    /// Custom jadx zip reader to fight tampering and provide additional security checks.
    ///
    /// Java `ZipReader getZipReader()`: `JadxDecompiler.zipReader` is a `Shared<ZipReader>`
    /// (aliased through this getter, rule 13h), so the same object's handle is returned.
    fn get_zip_reader(&self) -> Shared<ZipReader>;
}
