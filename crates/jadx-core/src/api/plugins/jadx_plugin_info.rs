// Ported from jadx-core/src/main/java/jadx/api/plugins/JadxPluginInfo.java

use crate::java::{JStr, JStrBuilder};

/// Value class; Java equality is identity (TYPES.tsv), so no `PartialEq` is derived.
#[derive(Debug, Clone)]
pub struct JadxPluginInfo {
	plugin_id: JStr,
	name: JStr,
	description: JStr,
	homepage: JStr,

	/// Conflicting plugins should have the same 'provides' property; only one will be loaded
	provides: JStr,

	/// Minimum required jadx version to run this plugin.
	///
	/// Format: "<stable version>, r<revision number of unstable version>".
	/// Example: "1.5.1, r2305"
	///
	/// See <https://github.com/skylot/jadx/wiki/Jadx-plugins-guide#required-jadx-version>
	/// for details.
	required_jadx_version: Option<JStr>,
}

impl JadxPluginInfo {
	pub fn new_string_string_string(id: JStr, name: JStr, description: JStr) -> JadxPluginInfo {
		let provides = id.clone();
		Self::new_string_string_string_string_string(id, name, description, JStr::from(""), provides)
	}

	pub fn new_string_string_string_string(
		plugin_id: JStr,
		name: JStr,
		description: JStr,
		provides: JStr,
	) -> JadxPluginInfo {
		Self::new_string_string_string_string_string(plugin_id, name, description, JStr::from(""), provides)
	}

	pub fn new_string_string_string_string_string(
		plugin_id: JStr,
		name: JStr,
		description: JStr,
		homepage: JStr,
		provides: JStr,
	) -> JadxPluginInfo {
		JadxPluginInfo {
			plugin_id,
			name,
			description,
			homepage,
			provides,
			required_jadx_version: None,
		}
	}

	pub fn get_plugin_id(&self) -> &JStr {
		&self.plugin_id
	}

	pub fn get_name(&self) -> &JStr {
		&self.name
	}

	pub fn get_description(&self) -> &JStr {
		&self.description
	}

	pub fn get_homepage(&self) -> &JStr {
		&self.homepage
	}

	pub fn set_homepage(&mut self, homepage: JStr) {
		self.homepage = homepage;
	}

	pub fn get_provides(&self) -> &JStr {
		&self.provides
	}

	pub fn set_provides(&mut self, provides: JStr) {
		self.provides = provides;
	}

	pub fn get_required_jadx_version(&self) -> Option<&JStr> {
		self.required_jadx_version.as_ref()
	}

	pub fn set_required_jadx_version(&mut self, required_jadx_version: Option<JStr>) {
		self.required_jadx_version = required_jadx_version;
	}

	pub fn to_jstring(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&self.plugin_id);
		sb.append_str(": ");
		sb.append(&self.name);
		sb.append_str(" - '");
		sb.append(&self.description);
		sb.append_char('\'' as u16);
		sb.build()
	}
}

impl std::fmt::Display for JadxPluginInfo {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		std::fmt::Display::fmt(&self.to_jstring(), f)
	}
}

crate::java_to_string_no_cx!(JadxPluginInfo);
