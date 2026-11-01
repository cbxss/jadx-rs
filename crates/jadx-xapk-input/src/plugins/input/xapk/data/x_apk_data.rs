// Ported from jadx-plugins/jadx-xapk-input/src/main/java/jadx/plugins/input/xapk/data/XApkData.java

// JAVA: `java.nio.file.Path` is `std::path::PathBuf` (as in jadx-dex-input's dex_file_loader.rs).
use std::path::{Path, PathBuf};

use super::x_apk_manifest::XApkManifest;

/// An unpacked XAPK: its parsed manifest, the temp dir it was extracted to, the extracted `.apk`
/// files and all other extracted files.
// JAVA: all fields final and owned by value (OWNERSHIP.tsv); `List<Path>` -> `Vec<PathBuf>`.
pub struct XApkData {
	manifest: XApkManifest,
	tmp_dir: PathBuf,
	files: Vec<PathBuf>,
	apks: Vec<PathBuf>,
}

impl XApkData {
	// JAVA: parameter order (manifest, tmpDir, apks, files) differs from field order; kept.
	pub fn new(manifest: XApkManifest, tmp_dir: PathBuf, apks: Vec<PathBuf>, files: Vec<PathBuf>) -> XApkData {
		XApkData { manifest, tmp_dir, apks, files }
	}

	// JAVA: getters return the stored list itself (no copy) -> borrowed slice.
	pub fn get_apks(&self) -> &[PathBuf] {
		&self.apks
	}

	pub fn get_files(&self) -> &[PathBuf] {
		&self.files
	}

	pub fn get_manifest(&self) -> &XApkManifest {
		&self.manifest
	}

	pub fn get_tmp_dir(&self) -> &Path {
		&self.tmp_dir
	}
}
