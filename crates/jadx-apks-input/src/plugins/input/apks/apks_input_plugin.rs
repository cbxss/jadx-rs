// Ported from jadx-plugins/jadx-apks-input/src/main/java/jadx/plugins/input/apks/ApksInputPlugin.kt

use std::marker::PhantomData;

use jadx_core::api::plugins::data::i_jadx_plugins;
use jadx_core::api::plugins::jadx_plugin::JadxPlugin;
use jadx_core::api::plugins::jadx_plugin_context::JadxPluginContext;
use jadx_core::api::plugins::jadx_plugin_info::JadxPluginInfo;
use jadx_dex_input::plugins::input::dex::dex_input_plugin::DexInputPlugin;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::input::apks::apks_custom_code_input::ApksCustomCodeInput;
use crate::plugins::input::apks::apks_custom_resources_loader::ApksCustomResourcesLoader;

/// Kotlin `class ApksInputPlugin : JadxPlugin` (no properties, implicit no-arg constructor).
pub struct ApksInputPlugin;

jadx_java::java_object!(ApksInputPlugin, "jadx.plugins.input.apks.ApksInputPlugin");

impl ApksInputPlugin {
	/// Kotlin implicit primary constructor `ApksInputPlugin()`. Returns the handle because plugins
	/// are always held as `Shared<dyn JadxPlugin>` (`ServiceLoader` registration, jadx-dex-input).
	pub fn new() -> Shared<ApksInputPlugin> {
		Shared::new(ApksInputPlugin)
	}
}

impl JadxPlugin for ApksInputPlugin {
	/// Kotlin `override fun getPluginInfo() = JadxPluginInfo("apks-input", "APKS Input", "Load .apks files")`
	/// (the three-`String` constructor).
	fn get_plugin_info(&self) -> JadxPluginInfo {
		JadxPluginInfo::new_string_string_string(
			JStr::from("apks-input"),
			JStr::from("APKS Input"),
			JStr::from("Load .apks files"),
		)
	}

	/// Kotlin `override fun init(context: JadxPluginContext)`.
	fn init(&mut self, context: &mut dyn JadxPluginContext) {
		// JAVA: val dexInputPlugin = context.plugins().getInstance(DexInputPlugin::class.java)
		let dex_input_plugin: Shared<DexInputPlugin> =
			i_jadx_plugins::get_instance(&context.plugins(), PhantomData::<DexInputPlugin>);

		// JAVA: context.addCodeInput(ApksCustomCodeInput(dexInputPlugin, context.zipReader))
		// Arguments are evaluated before the call (Kotlin order), so the zip reader is read first.
		let code_input = ApksCustomCodeInput::new(dex_input_plugin, context.get_zip_reader());
		context.add_code_input(Shared::new(code_input).upcast(|a| a as _));

		// JAVA: context.decompiler.addCustomResourcesLoader(ApksCustomResourcesLoader(context.zipReader))
		// Routed through the context (the decompiler is held during plugin `init`); same effect as
		// `JadxDecompiler.addCustomResourcesLoader`.
		let loader = ApksCustomResourcesLoader::new(context.get_zip_reader());
		context.add_custom_resources_loader(Shared::new(loader).upcast(|a| a as _));
	}
}
