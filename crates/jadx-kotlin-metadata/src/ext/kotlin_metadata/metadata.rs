// Hand-written shared code for jadx-kotlin-metadata: kotlin.Metadata annotation value (kind, metadataVersion, data1, data2, extraString, packageName, extraInt)
//
// `kotlin.Metadata` as built by kotlin.metadata.jvm `Metadata(kind, metadataVersion, data1, data2,
// extraString, packageName, extraInt)` (`JvmMetadataUtil.kt`): a missing argument takes the
// annotation default (`bytecodeVersion` is always `[1, 0, 3]`).

use jadx_java::java::JStr;

/// `kotlin.Metadata`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Metadata {
	pub kind: i32,
	pub metadata_version: Vec<i32>,
	pub data1: Vec<JStr>,
	pub data2: Vec<JStr>,
	pub extra_string: JStr,
	pub package_name: JStr,
	pub extra_int: i32,
}

impl Metadata {
	/// `Metadata(kind=, metadataVersion=, data1=, data2=, extraString=, packageName=, extraInt=)`;
	/// `None` → the annotation default (k 1, mv [], d1 [], d2 [], xs "", pn "", xi 0).
	pub fn new(
		kind: Option<i32>,
		metadata_version: Option<Vec<i32>>,
		data1: Option<Vec<JStr>>,
		data2: Option<Vec<JStr>>,
		extra_string: Option<JStr>,
		package_name: Option<JStr>,
		extra_int: Option<i32>,
	) -> Metadata {
		Metadata {
			kind: kind.unwrap_or(1),
			metadata_version: metadata_version.unwrap_or_default(),
			data1: data1.unwrap_or_default(),
			data2: data2.unwrap_or_default(),
			extra_string: extra_string.unwrap_or_default(),
			package_name: package_name.unwrap_or_default(),
			extra_int: extra_int.unwrap_or(0),
		}
	}

	/// `k`.
	pub fn get_kind(&self) -> i32 {
		self.kind
	}

	/// `mv`.
	pub fn get_metadata_version(&self) -> &[i32] {
		&self.metadata_version
	}

	/// `bv` (`Metadata(..)` always passes `[1, 0, 3]`).
	pub fn get_bytecode_version(&self) -> [i32; 3] {
		[1, 0, 3]
	}

	/// `d1`.
	pub fn get_data1(&self) -> &[JStr] {
		&self.data1
	}

	/// `d2`.
	pub fn get_data2(&self) -> &[JStr] {
		&self.data2
	}

	/// `xs`.
	pub fn get_extra_string(&self) -> &JStr {
		&self.extra_string
	}

	/// `pn`.
	pub fn get_package_name(&self) -> &JStr {
		&self.package_name
	}

	/// `xi`.
	pub fn get_extra_int(&self) -> i32 {
		self.extra_int
	}
}
