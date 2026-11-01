// Ported from jadx-plugins/jadx-apkm-input/src/main/java/jadx/plugins/input/apkm/ApkmManifest.kt

use jadx_java::java::ext::gson;
use jadx_java::java::reflect::{Annotation, JField, JValue, Reflect, ToJValue};

/// `data class ApkmManifest(var apkmVersion: Int = -1)`: the `info.json` DTO of an APKM bundle,
/// read by Gson in `ApkmUtils.getManifest` (PORTING.md resolved question 19d).
///
/// Kotlin's generated `equals` / `hashCode` / `toString` / `copy` / `component1` are never
/// reached, so they are not ported ("by need").
#[derive(Clone, Debug)]
pub struct ApkmManifest {
	/// `@SerializedName("apkm_version") var apkmVersion: Int = -1`
	apkm_version: i32,
}

impl ApkmManifest {
	/// Primary constructor `ApkmManifest(apkmVersion: Int = -1)`.
	pub fn new(apkm_version: i32) -> ApkmManifest {
		ApkmManifest { apkm_version }
	}

	pub fn get_apkm_version(&self) -> i32 {
		self.apkm_version
	}

	pub fn set_apkm_version(&mut self, apkm_version: i32) {
		self.apkm_version = apkm_version;
	}
}

/// JAVA: every constructor parameter has a default, so Kotlin emits a no-arg constructor that
/// Gson uses; a missing `apkm_version` key leaves the Kotlin default `-1`.
impl Default for ApkmManifest {
	fn default() -> ApkmManifest {
		ApkmManifest::new(-1)
	}
}

/// Gson's reflective view of `ApkmManifest` (the single backing field `apkmVersion`).
impl Reflect for ApkmManifest {
	fn get_fields(&self) -> Vec<JField> {
		vec![JField {
			name: "apkmVersion",
			annotations: &[Annotation::SerializedName("apkm_version")],
			value: self.apkm_version.to_jvalue(),
		}]
	}

	fn set_field(&mut self, name: &str, v: JValue) {
		match name {
			"apkmVersion" => gson::assign(&mut self.apkm_version, v),
			_ => unreachable!("ApkmManifest has no field {name}"),
		}
	}
}
