// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/KotlinMetadataPlugin.kt

use crate::api::plugins::jadx_plugin::JadxPlugin;
use crate::api::plugins::jadx_plugin_context::JadxPluginContext;
use crate::api::plugins::jadx_plugin_info::JadxPluginInfo;
use crate::ir::Shared;
use crate::java::JStr;
use crate::plugins::kotlin::metadata::kotlin_metadata_options::KotlinMetadataOptions;
use crate::plugins::kotlin::metadata::pass::kotlin_metadata_decompile_pass::KotlinMetadataDecompilePass;
use crate::plugins::kotlin::metadata::pass::kotlin_metadata_prepare_pass::KotlinMetadataPreparePass;

/// Kotlin `companion object { const val PLUGIN_ID = "kotlin-metadata" }`.
pub const PLUGIN_ID: &str = "kotlin-metadata";

/// Kotlin `class KotlinMetadataPlugin : JadxPlugin`.
///
/// `options` is shared with the passes it creates (`KotlinMetadataPreparePass(options)`) and with
/// the plugin context (`registerOptions`), so it is a `Shared` handle.
pub struct KotlinMetadataPlugin {
	options: Shared<KotlinMetadataOptions>,
}

crate::java_object!(KotlinMetadataPlugin, "jadx.plugins.kotlin.metadata.KotlinMetadataPlugin");

impl KotlinMetadataPlugin {
	pub fn new() -> KotlinMetadataPlugin {
		KotlinMetadataPlugin { options: Shared::new(KotlinMetadataOptions::new()) }
	}
}

impl Default for KotlinMetadataPlugin {
	fn default() -> Self {
		Self::new()
	}
}

impl JadxPlugin for KotlinMetadataPlugin {
	/// Kotlin `override fun getPluginInfo()`.
	fn get_plugin_info(&self) -> JadxPluginInfo {
		JadxPluginInfo::new_string_string_string(
			JStr::from(PLUGIN_ID),
			JStr::from("Kotlin Metadata"),
			JStr::from("Use kotlin.Metadata annotation for code generation"),
		)
	}

	/// Kotlin `override fun init(context: JadxPluginContext)`.
	fn init(&mut self, context: &mut dyn JadxPluginContext) {
		context.register_options(self.options.clone().upcast(|a| a as _));
		if self.options.get_ref().is_prepare_pass_needed() {
			let pass = Shared::new(KotlinMetadataPreparePass::new(self.options.clone()));
			context.add_pass(pass.upcast(|a| a as _));
		}
		if self.options.get_ref().is_decompile_pass_needed() {
			let pass = Shared::new(KotlinMetadataDecompilePass::new(self.options.clone()));
			context.add_pass(pass.upcast(|a| a as _));
		}
	}
}
