// Ported from jadx-plugins/jadx-kotlin-source-debug-extension/src/main/kotlin/jadx/plugins/kotlin/smap/KotlinSmapPlugin.kt

use std::sync::LazyLock;

use jadx_core::api::plugins::jadx_plugin::JadxPlugin;
use jadx_core::api::plugins::jadx_plugin_context::JadxPluginContext;
use jadx_core::api::plugins::jadx_plugin_info::JadxPluginInfo;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::kotlin::smap::kotlin_smap_options::KotlinSmapOptions;
use crate::plugins::kotlin::smap::pass::kotlin_source_debug_extension_pass::KotlinSourceDebugExtensionPass;

// JAVA: `companion object { const val PLUGIN_ID = "kotlin-smap" }`. PORTING.md 19c: a String
// `const val` follows the `static final String` pattern (jadx-dex-input `PLUGIN_ID`); Rust has no
// associated statics, so it is a module-level static of this file
// (`KotlinSmapPlugin.PLUGIN_ID` -> `kotlin_smap_plugin::PLUGIN_ID`, as `KotlinSmapOptions.kt`
// imports it).
/// Kotlin `const val PLUGIN_ID = "kotlin-smap"`.
pub static PLUGIN_ID: LazyLock<JStr> = LazyLock::new(|| JStr::from("kotlin-smap"));

/// Kotlin `class KotlinSmapPlugin : JadxPlugin`.
///
/// `options` is `Shared<KotlinSmapOptions>`: Kotlin aliases the one object in the plugin, the
/// plugin context (`registerOptions`) and the pass (PORTING.md: caller-supplied object stored by
/// reference).
pub struct KotlinSmapPlugin {
	/// Kotlin `private val options = KotlinSmapOptions()`.
	options: Shared<KotlinSmapOptions>,
}

jadx_java::java_object!(KotlinSmapPlugin, "jadx.plugins.kotlin.smap.KotlinSmapPlugin");

impl KotlinSmapPlugin {
	/// Kotlin implicit primary constructor `KotlinSmapPlugin()`: property initializers in textual
	/// order. Returns a handle because plugins are held as `Shared<dyn JadxPlugin>`
	/// (`ServiceLoader` registration in `lib.rs`).
	pub fn new() -> Shared<KotlinSmapPlugin> {
		Shared::new(KotlinSmapPlugin { options: Shared::new(KotlinSmapOptions::new()) })
	}
}

impl JadxPlugin for KotlinSmapPlugin {
	/// Kotlin `override fun getPluginInfo(): JadxPluginInfo`.
	fn get_plugin_info(&self) -> JadxPluginInfo {
		JadxPluginInfo::new_string_string_string(
			PLUGIN_ID.clone(),
			JStr::from("Kotlin SMAP"),
			JStr::from("Use kotlin.SourceDebugExtension annotation for rename class alias"),
		)
	}

	/// Kotlin `override fun init(context: JadxPluginContext)`.
	fn init(&mut self, context: &mut dyn JadxPluginContext) {
		context.register_options(self.options.clone().upcast(|a| a as _));

		// JAVA: `if (options.isClassSourceDbg())` — the guard is dropped before `addPass`, which
		// may read the options back through the context.
		let class_source_dbg = self.options.get().is_class_source_dbg();
		if class_source_dbg {
			context.add_pass(Shared::new(KotlinSourceDebugExtensionPass::new(self.options.clone())).upcast(|a| a as _));
		}
	}
}
