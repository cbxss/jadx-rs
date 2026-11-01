// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/KotlinMetadataPlugin.kt

use std::sync::LazyLock;

use jadx_core::api::plugins::jadx_plugin::JadxPlugin;
use jadx_core::api::plugins::jadx_plugin_context::JadxPluginContext;
use jadx_core::api::plugins::jadx_plugin_info::JadxPluginInfo;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::kotlin::metadata::kotlin_metadata_options::KotlinMetadataOptions;
use crate::plugins::kotlin::metadata::pass::kotlin_metadata_decompile_pass::KotlinMetadataDecompilePass;
use crate::plugins::kotlin::metadata::pass::kotlin_metadata_prepare_pass::KotlinMetadataPreparePass;

// JAVA: `companion object { const val PLUGIN_ID = "kotlin-metadata" }`. PORTING.md 19c: a String
// `const val` follows the `static final String` pattern (jadx-dex-input `PLUGIN_ID`); Rust has no
// associated statics, so it is a module-level static of this file
// (`KotlinMetadataPlugin.PLUGIN_ID` -> `kotlin_metadata_plugin::PLUGIN_ID`, as
// `kotlin_metadata_options.rs` already imports it).
/// Kotlin `const val PLUGIN_ID = "kotlin-metadata"`.
pub static PLUGIN_ID: LazyLock<JStr> = LazyLock::new(|| JStr::from("kotlin-metadata"));

/// Kotlin `class KotlinMetadataPlugin : JadxPlugin`.
///
/// `options` is `Shared<KotlinMetadataOptions>`: Kotlin aliases the one object in the plugin, the
/// plugin context (`registerOptions`) and both passes (PORTING.md: caller-supplied object stored by
/// reference).
pub struct KotlinMetadataPlugin {
	/// Kotlin `private val options = KotlinMetadataOptions()`.
	options: Shared<KotlinMetadataOptions>,
}

jadx_java::java_object!(KotlinMetadataPlugin, "jadx.plugins.kotlin.metadata.KotlinMetadataPlugin");

impl KotlinMetadataPlugin {
	/// Kotlin implicit primary constructor `KotlinMetadataPlugin()`: property initializers in
	/// textual order. Returns a handle because plugins are held as `Shared<dyn JadxPlugin>`
	/// (`ServiceLoader` registration in `lib.rs`).
	pub fn new() -> Shared<KotlinMetadataPlugin> {
		Shared::new(KotlinMetadataPlugin { options: Shared::new(KotlinMetadataOptions::new()) })
	}
}

impl JadxPlugin for KotlinMetadataPlugin {
	/// Kotlin `override fun getPluginInfo(): JadxPluginInfo`.
	fn get_plugin_info(&self) -> JadxPluginInfo {
		JadxPluginInfo::new_string_string_string(
			PLUGIN_ID.clone(),
			JStr::from("Kotlin Metadata"),
			JStr::from("Use kotlin.Metadata annotation for code generation"),
		)
	}

	/// Kotlin `override fun init(context: JadxPluginContext)`.
	fn init(&mut self, context: &mut dyn JadxPluginContext) {
		context.register_options(self.options.clone().upcast(|a| a as _));
		// JAVA: `if (options.isPreparePassNeeded())` — the guard is dropped before `addPass`, which
		// may read the options back through the context.
		let prepare_pass_needed = self.options.get().is_prepare_pass_needed();
		if prepare_pass_needed {
			context.add_pass(Shared::new(KotlinMetadataPreparePass::new(self.options.clone())).upcast(|a| a as _));
		}
		let decompile_pass_needed = self.options.get().is_decompile_pass_needed();
		if decompile_pass_needed {
			context.add_pass(Shared::new(KotlinMetadataDecompilePass::new(self.options.clone())).upcast(|a| a as _));
		}
	}
}
