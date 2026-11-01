//! Port of `jadx-plugins/jadx-kotlin-metadata` (package `jadx.plugins.kotlin.metadata`).
//!
//! The kotlin-metadata-jvm library it reads `kotlin.Metadata` with is the hand-written stand-in
//! `crate::ext::kotlin_metadata_jvm`.

pub mod kotlin_metadata_options;
pub mod kotlin_metadata_plugin;
pub mod model;
pub mod pass;
pub mod utils;

/// Stands in for `META-INF/services/jadx.api.plugins.JadxPlugin` of jadx-kotlin-metadata
/// (PORTING.md "External libraries": `ServiceLoader`).
pub fn register_services() {
	use crate::api::plugins::jadx_plugin::JadxPlugin;
	use crate::java::util::ServiceLoader;
	ServiceLoader::<dyn JadxPlugin>::register(|| {
		crate::ir::Shared::new(kotlin_metadata_plugin::KotlinMetadataPlugin::new()).upcast(|a| a as _)
	});
}
