// Ported from jadx-plugins/jadx-xapk-input/src/main/java/jadx/plugins/input/xapk/data/XApkManifest.java

use jadx_java::java::ext::gson;
use jadx_java::java::reflect::{Annotation, JField, JValue, Reflect, ToJValue};

use crate::plugins::input::xapk::data::split_apk::SplitApk;

/// An XAPK `manifest.json`, read by `XApkLoader` with `GsonUtils.buildGson().fromJson(..)`.
// JAVA: plain bean with an implicit no-arg constructor: `version` defaults to 0, `splitApks` to
// null (Gson leaves a missing key null) and a JSON null element is stored as a null `SplitApk`
// -> `Option<Vec<Option<SplitApk>>>`; `Default` = the no-arg constructor.
#[derive(Clone, Debug, Default)]
pub struct XApkManifest {
	version: i32,
	split_apks: Option<Vec<Option<SplitApk>>>,
}

impl XApkManifest {
	pub fn new() -> XApkManifest {
		XApkManifest::default()
	}

	pub fn get_split_apks(&self) -> Option<&Vec<Option<SplitApk>>> {
		self.split_apks.as_ref()
	}

	pub fn set_split_apks(&mut self, split_apks: Option<Vec<Option<SplitApk>>>) {
		self.split_apks = split_apks;
	}

	pub fn get_version(&self) -> i32 {
		self.version
	}

	pub fn set_version(&mut self, version: i32) {
		self.version = version;
	}
}

/// Gson's reflective view of `XApkManifest` (`getDeclaredFields` order: `version`, `splitApks`).
impl Reflect for XApkManifest {
	fn get_fields(&self) -> Vec<JField> {
		vec![
			JField {
				name: "version",
				annotations: &[Annotation::SerializedName("xapk_version")],
				value: self.version.to_jvalue(),
			},
			JField {
				name: "splitApks",
				annotations: &[Annotation::SerializedName("split_apks")],
				value: self.split_apks.to_jvalue(),
			},
		]
	}

	fn set_field(&mut self, name: &str, v: JValue) {
		match name {
			"version" => gson::assign(&mut self.version, v),
			// JAVA: List<SplitApk> via CollectionTypeAdapterFactory; elements bound by the reflective
			// adapter of the active Gson (GsonUtils.buildGson() in XApkLoader); a JSON null element
			// is stored as a null SplitApk (None).
			"splitApks" => gson::assign(&mut self.split_apks, v),
			_ => unreachable!("XApkManifest has no field {name}"),
		}
	}
}
