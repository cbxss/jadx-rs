// Ported from jadx-core/src/main/java/jadx/api/plugins/JadxPlugin.java

use crate::api::plugins::jadx_plugin_context::JadxPluginContext;
use crate::api::plugins::jadx_plugin_info::JadxPluginInfo;

/// Java `public interface JadxPlugin`: base interface for all jadx plugins.
///
/// Open interface (every plugin implements it: `DexInputPlugin`, `JavaInputPlugin`, ...), so it is
/// a `trait` (PORTING.md: interface with open impls). Plugins are held as `Shared<dyn JadxPlugin>`
/// handles (`JadxPluginLoader::load`, `PluginContext.plugin`).
///
/// The Java javadoc `{@link JadxPreparePass}` / `{@link JadxAfterLoadPass}` references are links
/// only and need no import here.
///
/// `JavaObject` supertrait (PORTING.md "Erased values"): `JadxPluginManager.addPlugin` reads
/// `plugin.getClass()` in its exception text.
pub trait JadxPlugin: crate::java::object::JavaObject {
	/// Java `JadxPluginInfo getPluginInfo()`: plugin information, like name and description.
	/// Can be invoked several times, so it takes `&self`.
	fn get_plugin_info(&self) -> JadxPluginInfo;

	/// Java `void init(JadxPluginContext context)`: init plugin. Use the context to register passes,
	/// code inputs and options. Takes `&mut self` because a Java plugin stores state set up here.
	/// No checked exceptions are declared, so no `JResult`.
	fn init(&mut self, context: &mut dyn JadxPluginContext);

	/// Java `default void unload()`: plugin unload handler, used to clean up resources on plugin
	/// unloading. Optional: the default body is empty, matching Java's `// optional method`.
	fn unload(&mut self) {
		// optional method
	}
}
