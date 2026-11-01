//! Port of jadx jadx-xapk-input (Java; see PORTING.md, section 19 for Kotlin sources).
#![allow(dead_code, unused_imports, unused_variables)]

pub mod plugins;

/// Stands in for `META-INF/services/jadx.api.plugins.JadxPlugin` of jadx-xapk-input
/// (PORTING.md "External libraries": `ServiceLoader`).
pub fn register_services() {
	use jadx_core::api::plugins::jadx_plugin::JadxPlugin;
	use jadx_java::java::util::ServiceLoader;
	ServiceLoader::<dyn JadxPlugin>::register(|| {
		plugins::input::xapk::x_apk_input_plugin::XApkInputPlugin::new().upcast(|a| a as _)
	});
}
