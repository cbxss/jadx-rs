//! Port of jadx jadx-plugins/jadx-java-input (see PORTING.md).
#![allow(dead_code, unused_imports, unused_variables)]

pub mod plugins;

/// Stands in for `META-INF/services/jadx.api.plugins.JadxPlugin` of jadx-java-input
/// (PORTING.md "External libraries": `ServiceLoader`).
pub fn register_services() {
	use jadx_core::api::plugins::jadx_plugin::JadxPlugin;
	use jadx_java::java::util::ServiceLoader;
	ServiceLoader::<dyn JadxPlugin>::register(|| {
		plugins::input::java::java_input_plugin::JavaInputPlugin::new().upcast(|a| a as _)
	});
}
