// Ported from jadx-core/src/main/java/jadx/api/plugins/JadxPluginInfoBuilder.java

use crate::api::plugins::jadx_plugin_info::JadxPluginInfo;
use crate::core::plugins::versions::verify_required_version::verify;
use crate::java::exceptions::NULL_POINTER_EXCEPTION;
use crate::java::JStr;

/// Value class; Java equality is identity (TYPES.tsv), so no `PartialEq` is derived.
/// Fluent setters return `&mut Self` (Java returns `this`).
#[derive(Debug, Clone)]
pub struct JadxPluginInfoBuilder {
	plugin_id: Option<JStr>,
	name: Option<JStr>,
	description: Option<JStr>,
	homepage: JStr,
	required_jadx_version: Option<JStr>,
	provides: Option<JStr>,
}

impl JadxPluginInfoBuilder {
	/// Start building method
	pub fn plugin_id(plugin_id: JStr) -> JadxPluginInfoBuilder {
		let mut builder = JadxPluginInfoBuilder::new();
		// JAVA: Objects.requireNonNull(pluginId) unreachable — JStr parameter is non-null
		builder.plugin_id = Some(plugin_id);
		builder
	}

	fn new() -> JadxPluginInfoBuilder {
		JadxPluginInfoBuilder {
			plugin_id: None,
			name: None,
			description: None,
			homepage: JStr::from(""),
			required_jadx_version: None,
			provides: None,
		}
	}

	pub fn name(&mut self, name: JStr) -> &mut JadxPluginInfoBuilder {
		// JAVA: Objects.requireNonNull(name) unreachable — JStr parameter is non-null
		self.name = Some(name);
		self
	}

	pub fn description(&mut self, description: JStr) -> &mut JadxPluginInfoBuilder {
		// JAVA: Objects.requireNonNull(description) unreachable — JStr parameter is non-null
		self.description = Some(description);
		self
	}

	pub fn homepage(&mut self, homepage: JStr) -> &mut JadxPluginInfoBuilder {
		self.homepage = homepage;
		self
	}

	pub fn provides(&mut self, provides: JStr) -> &mut JadxPluginInfoBuilder {
		self.provides = Some(provides);
		self
	}

	pub fn required_jadx_version(&mut self, versions: JStr) -> &mut JadxPluginInfoBuilder {
		self.required_jadx_version = Some(versions);
		self
	}

	pub fn build(&mut self) -> JadxPluginInfo {
		// Objects.requireNonNull(pluginId, "PluginId is required")
		let plugin_id = match &self.plugin_id {
			Some(v) => v.clone(),
			None => crate::jthrow!(NULL_POINTER_EXCEPTION, "PluginId is required"),
		};
		// Objects.requireNonNull(name, "Name is required")
		let name = match &self.name {
			Some(v) => v.clone(),
			None => crate::jthrow!(NULL_POINTER_EXCEPTION, "Name is required"),
		};
		// Objects.requireNonNull(description, "Description is required")
		let description = match &self.description {
			Some(v) => v.clone(),
			None => crate::jthrow!(NULL_POINTER_EXCEPTION, "Description is required"),
		};
		if self.provides.is_none() {
			self.provides = Some(plugin_id.clone());
		}
		// JAVA: provides is non-null after the assignment above
		let provides = self
			.provides
			.clone()
			.expect("NullPointerException: provides set above");
		if let Some(required_jadx_version) = &self.required_jadx_version {
			verify(required_jadx_version);
		}
		let mut plugin_info = JadxPluginInfo::new_string_string_string_string_string(
			plugin_id,
			name,
			description,
			self.homepage.clone(),
			provides,
		);
		plugin_info.set_required_jadx_version(self.required_jadx_version.clone());
		plugin_info
	}
}
