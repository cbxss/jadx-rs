//! Port of jadx jadx-rename-mappings (Java; see PORTING.md, section 19 for plugins and their libraries).
#![allow(dead_code, unused_imports, unused_variables)]

pub mod ext;
pub mod plugins;

/// Stands in for `META-INF/services/jadx.api.plugins.JadxPlugin` of jadx-rename-mappings
/// (PORTING.md "External libraries": `ServiceLoader`).
pub fn register_services() {
	use jadx_core::api::plugins::jadx_plugin::JadxPlugin;
	use jadx_java::java::util::ServiceLoader;
	ServiceLoader::<dyn JadxPlugin>::register(|| {
		plugins::mappings::rename_mappings_plugin::RenameMappingsPlugin::new().upcast(|a| a as _)
	});
}
