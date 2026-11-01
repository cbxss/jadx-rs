// Ported from jadx-core/src/main/java/jadx/api/plugins/data/JadxPluginRuntimeData.java

use std::path::PathBuf;

use jadx_input_api::api::plugins::input::i_code_loader::ICodeLoader;
use jadx_input_api::api::plugins::input::jadx_code_input::JadxCodeInput;

use crate::api::plugins::jadx_plugin::JadxPlugin;
use crate::api::plugins::jadx_plugin_info::JadxPluginInfo;
use crate::api::plugins::options::jadx_plugin_options::JadxPluginOptions;
use crate::ir::Shared;
use crate::java::io::Closeable;
use crate::java::{JList, JStr};

/// Java `public interface JadxPluginRuntimeData`.
///
/// Runtime plugin data. Interface with open implementors (PORTING.md: interface with open impls
/// -> `trait`). TYPES.tsv: scope `value`, equality `java`, empty Rust column, implementor
/// `PluginContext` (`jadx.core.plugins.PluginContext`, which also implements `JadxPluginContext`
/// and `Comparable<PluginContext>`). Holders of this interface are `Shared<dyn JadxPluginRuntimeData>`
/// when they need identity (`JadxPluginsData.getById` / `getProviding` return the same object).
///
/// No fields and no constants. Overloads: OVERLOADS.tsv has no row for this interface, so every
/// member keeps its plain snake_case name. Members are in Java order.
///
/// Mapping of the Java types (PORTING.md rules 6 and 9):
/// - `String` -> `JStr`; `boolean` -> `bool`.
/// - `JadxPlugin`, `JadxPluginOptions`, `JadxCodeInput`, `ICodeLoader` are identity-equality
///   interfaces with empty Rust columns, so each handle is `Shared<dyn I>`.
/// - `JadxPluginInfo` is a value class (`PluginContext.pluginInfo` is held by value), so the getter
///   returns a borrow of the owner's value.
/// - `List<JadxCodeInput>` is an internal list of the implementor (`PluginContext.codeInputs`),
///   so the getter returns `&[Shared<dyn JadxCodeInput>]` (live view, rule 6).
/// - `List<Path>` -> `JList<PathBuf>`; `Closeable` -> owned `Box<dyn Closeable>` (nullable, so `Option`).
pub trait JadxPluginRuntimeData {
	/// Java `boolean isInitialized()`.
	fn is_initialized(&self) -> bool;

	/// Java `String getPluginId()`.
	fn get_plugin_id(&self) -> JStr;

	/// Java `JadxPlugin getPluginInstance()`.
	fn get_plugin_instance(&self) -> Shared<dyn JadxPlugin>;

	/// Java `JadxPluginInfo getPluginInfo()`.
	fn get_plugin_info(&self) -> &JadxPluginInfo;

	/// Java `List<JadxCodeInput> getCodeInputs()`.
	fn get_code_inputs(&self) -> &[Shared<dyn JadxCodeInput>];

	/// Java `@Nullable JadxPluginOptions getOptions()`.
	fn get_options(&self) -> Option<Shared<dyn JadxPluginOptions>>;

	/// Java `String getInputsHash()`.
	fn get_inputs_hash(&self) -> JStr;

	/// Java `ICodeLoader loadCodeFiles(List<Path> files, @Nullable Closeable closeable)`.
	///
	/// Convenient method to simplify code loading from custom files. Not overloaded in
	/// OVERLOADS.tsv. The `List<Path>` is passed by value: each code input receives its own
	/// owned copy (see `JadxCodeInput::load_files`), as in Java's shared list.
	fn load_code_files(&self, files: JList<PathBuf>, closeable: Option<Box<dyn Closeable>>) -> Shared<dyn ICodeLoader>;
}
