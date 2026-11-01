//! Port of jadx jadx-kotlin-metadata (Kotlin; see PORTING.md, section 19 for Kotlin sources).
#![allow(dead_code, unused_imports, unused_variables)]

pub mod ext;
pub mod plugins;

/// Stands in for `META-INF/services/jadx.api.plugins.JadxPlugin` of jadx-kotlin-metadata
/// (PORTING.md "External libraries": `ServiceLoader`).
pub fn register_services() {
	use jadx_core::api::plugins::jadx_plugin::JadxPlugin;
	use jadx_java::java::util::ServiceLoader;
	ServiceLoader::<dyn JadxPlugin>::register(|| {
		plugins::kotlin::metadata::kotlin_metadata_plugin::KotlinMetadataPlugin::new().upcast(|a| a as _)
	});
}
