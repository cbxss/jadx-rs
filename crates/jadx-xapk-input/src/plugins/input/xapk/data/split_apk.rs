// Ported from jadx-plugins/jadx-xapk-input/src/main/java/jadx/plugins/input/xapk/data/SplitApk.java

use jadx_java::java::ext::gson;
use jadx_java::java::jstr::JStr;
use jadx_java::java::reflect::{JField, JValue, Reflect, ToJValue};

/// An entry of `split_apks` in an XAPK `manifest.json`, read by Gson as part of `XApkManifest`.
// JAVA: plain bean with an implicit no-arg constructor; both fields default to null (Gson leaves a
// missing key null) -> `Option<JStr>` (OWNERSHIP.tsv), `Default` = the no-arg constructor.
#[derive(Clone, Debug, Default)]
pub struct SplitApk {
	file: Option<JStr>,
	id: Option<JStr>,
}

impl SplitApk {
	pub fn new() -> SplitApk {
		SplitApk::default()
	}

	pub fn get_file(&self) -> Option<&JStr> {
		self.file.as_ref()
	}

	pub fn set_file(&mut self, file: Option<JStr>) {
		self.file = file;
	}

	pub fn get_id(&self) -> Option<&JStr> {
		self.id.as_ref()
	}

	pub fn set_id(&mut self, id: Option<JStr>) {
		self.id = id;
	}
}

/// Gson's reflective view of `SplitApk` (`getDeclaredFields` order: `file`, `id`; no
/// `@SerializedName`).
impl Reflect for SplitApk {
	fn get_fields(&self) -> Vec<JField> {
		vec![
			JField { name: "file", annotations: &[], value: self.file.to_jvalue() },
			JField { name: "id", annotations: &[], value: self.id.to_jvalue() },
		]
	}

	fn set_field(&mut self, name: &str, v: JValue) {
		match name {
			"file" => gson::assign(&mut self.file, v),
			"id" => gson::assign(&mut self.id, v),
			_ => unreachable!("SplitApk has no field {name}"),
		}
	}
}
