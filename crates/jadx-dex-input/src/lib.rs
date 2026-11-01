//! Port of jadx jadx-dex-input (see PORTING.md).
#![allow(dead_code, unused_imports, unused_variables)]

pub mod plugins;

/// Stands in for `META-INF/services/jadx.api.plugins.JadxPlugin` of jadx-dex-input
/// (PORTING.md "External libraries": `ServiceLoader`).
pub fn register_services() {
	use jadx_core::api::plugins::jadx_plugin::JadxPlugin;
	use jadx_java::java::util::ServiceLoader;
	ServiceLoader::<dyn JadxPlugin>::register(|| {
		plugins::input::dex::dex_input_plugin::DexInputPlugin::new().upcast(|a| a as _)
	});
}
