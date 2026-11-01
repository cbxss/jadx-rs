// Ported from jadx-plugins/jadx-apkm-input/src/main/java/jadx/plugins/input/apkm/ApkmInputPlugin.kt

use std::marker::PhantomData;

use jadx_core::api::plugins::data::i_jadx_plugins;
use jadx_core::api::plugins::jadx_plugin::JadxPlugin;
use jadx_core::api::plugins::jadx_plugin_context::JadxPluginContext;
use jadx_core::api::plugins::jadx_plugin_info::JadxPluginInfo;
use jadx_dex_input::plugins::input::dex::dex_input_plugin::DexInputPlugin;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use super::apkm_custom_code_input::ApkmCustomCodeInput;
use super::apkm_custom_resources_loader::ApkmCustomResourcesLoader;

/// Kotlin `class ApkmInputPlugin : JadxPlugin` (no state; implicit no-arg constructor).
pub struct ApkmInputPlugin;

jadx_java::java_object!(ApkmInputPlugin, "jadx.plugins.input.apkm.ApkmInputPlugin");

impl ApkmInputPlugin {
	/// Kotlin implicit `ApkmInputPlugin()`. Returns a handle: plugins are always held as
	/// `Shared<dyn JadxPlugin>` (same shape as `DexInputPlugin::new`, used by `register_services`).
	pub fn new() -> Shared<ApkmInputPlugin> {
		Shared::new(ApkmInputPlugin)
	}
}

impl JadxPlugin for ApkmInputPlugin {
	/// Kotlin `override fun getPluginInfo() = JadxPluginInfo("apkm-input", "APKM Input", "Load .apkm files")`.
	fn get_plugin_info(&self) -> JadxPluginInfo {
		JadxPluginInfo::new_string_string_string(
			JStr::from("apkm-input"),
			JStr::from("APKM Input"),
			JStr::from("Load .apkm files"),
		)
	}

	/// Kotlin `override fun init(context: JadxPluginContext)`.
	fn init(&mut self, context: &mut dyn JadxPluginContext) {
		// JAVA: context.plugins().getInstance(DexInputPlugin::class.java)
		// `context.plugins()` is a `Shared<dyn IJadxPlugins>` handle; the free helper
		// `i_jadx_plugins::get_instance` is the dyn-callable form of the generic `getInstance`.
		let dex_input_plugin: Shared<DexInputPlugin> =
			i_jadx_plugins::get_instance(&context.plugins(), PhantomData::<DexInputPlugin>);

		// JAVA: context.addCodeInput(ApkmCustomCodeInput(dexInputPlugin, context.zipReader))
		let code_input = ApkmCustomCodeInput::new(dex_input_plugin, context.get_zip_reader());
		context.add_code_input(Shared::new(code_input).upcast(|a| a as _));

		// JAVA: context.decompiler.addCustomResourcesLoader(ApkmCustomResourcesLoader(context.zipReader))
		// Plugin `init` runs inside `JadxDecompiler::load(&mut self)`, so the decompiler cell is
		// already exclusively guarded; the context method adds through `DecompilerRefs` (same
		// identity `contains` check as `JadxDecompiler.addCustomResourcesLoader`).
		let resources_loader = ApkmCustomResourcesLoader::new(context.get_zip_reader());
		context.add_custom_resources_loader(Shared::new(resources_loader).upcast(|a| a as _));
	}
}
