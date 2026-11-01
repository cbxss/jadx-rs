// Ported from jadx-plugins/jadx-xapk-input/src/main/java/jadx/plugins/input/xapk/XApkInputPlugin.java

use jadx_core::api::plugins::jadx_plugin::JadxPlugin;
use jadx_core::api::plugins::jadx_plugin_context::JadxPluginContext;
use jadx_core::api::plugins::jadx_plugin_info::JadxPluginInfo;
use jadx_core::api::plugins::jadx_plugin_info_builder::JadxPluginInfoBuilder;
use jadx_java::java::JStr;
use jadx_java::shared::Shared;

use crate::plugins::input::xapk::x_apk_custom_input::XApkCustomInput;
use crate::plugins::input::xapk::x_apk_loader::XApkLoader;

/// Java `public class XApkInputPlugin implements JadxPlugin`.
///
/// Fields (OWNERSHIP.tsv):
/// - `loader`: `XApkLoader`, null until `init` (null check in `unload`) -> `Option`. The table
///   says owned value, but `init` hands the same object to `XApkCustomInput` (PORTING.md:
///   caller-supplied object stored by reference), so the handle is `Shared<XApkLoader>`.
pub struct XApkInputPlugin {
	loader: Option<Shared<XApkLoader>>,
}

jadx_java::java_object!(XApkInputPlugin, "jadx.plugins.input.xapk.XApkInputPlugin");

impl XApkInputPlugin {
	/// Java implicit `public XApkInputPlugin()`. Returns a handle because plugins are held as
	/// `Shared<dyn JadxPlugin>` (`ServiceLoader` registration in `lib.rs`).
	pub fn new() -> Shared<XApkInputPlugin> {
		Shared::new(XApkInputPlugin { loader: None })
	}
}

impl JadxPlugin for XApkInputPlugin {
	/// Java `@Override public JadxPluginInfo getPluginInfo()`.
	fn get_plugin_info(&self) -> JadxPluginInfo {
		JadxPluginInfoBuilder::plugin_id(JStr::from("xapk-input"))
			.name(JStr::from("XApk Input"))
			.description(JStr::from("Load .xapk files"))
			.build()
	}

	/// Java `@Override public void init(JadxPluginContext context)`.
	fn init(&mut self, context: &mut dyn JadxPluginContext) {
		let loader = Shared::new(XApkLoader::new(&*context));
		self.loader = Some(loader.clone());
		// JAVA: one `XApkCustomInput` object is registered both as code input and as custom
		// resources loader, so it is a shared handle upcast to each interface.
		let custom_input: Shared<XApkCustomInput> = Shared::new(XApkCustomInput::new(&*context, loader));
		context.add_code_input(custom_input.clone().upcast(|a| a as _));
		context.add_custom_resources_loader(custom_input.upcast(|a| a as _));
	}

	/// Java `@Override public void unload()`.
	fn unload(&mut self) {
		if let Some(loader) = &self.loader {
			loader.get().unload();
		}
	}
}
