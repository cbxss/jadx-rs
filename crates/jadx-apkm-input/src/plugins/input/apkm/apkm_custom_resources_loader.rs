// Ported from jadx-plugins/jadx-apkm-input/src/main/java/jadx/plugins/input/apkm/ApkmCustomResourcesLoader.kt

use jadx_core::api::plugins::custom_resources_loader::CustomResourcesLoader;
use jadx_core::api::plugins::utils::common_file_utils;
use jadx_core::api::resource_file::ResourceFile;
use jadx_core::api::resources_loader::{ResourcesLoadCx, ResourcesLoader};
use jadx_java::java::exceptions::{java_try, throw};
use jadx_java::java::io::{Closeable, File, InputStream};
use jadx_java::java::nio::file::JPath;
use jadx_java::java::{JList, JResult, JStr};
use jadx_java::shared::Shared;
use jadx_zip::zip::i_zip_entry::IZipEntry;
use jadx_zip::zip::zip_reader::ZipReader;

use super::apkm_manifest::ApkmManifest;
use super::apkm_utils;

/// Kotlin `class ApkmCustomResourcesLoader(private val zipReader: ZipReader) : CustomResourcesLoader`.
pub struct ApkmCustomResourcesLoader {
	/// Kotlin `private val zipReader: ZipReader`.
	// JAVA: `context.zipReader` is the decompiler's shared reader (`JadxPluginContext::get_zip_reader`
	// returns `Shared<ZipReader>`), held by reference like `DexFileLoader.zipReader`.
	zip_reader: Shared<ZipReader>,
	/// Kotlin `private val tmpFiles = mutableListOf<File>()`.
	tmp_files: JList<File>,
}

impl ApkmCustomResourcesLoader {
	pub fn new(zip_reader: Shared<ZipReader>) -> ApkmCustomResourcesLoader {
		ApkmCustomResourcesLoader { zip_reader, tmp_files: JList::new() }
	}
}

impl CustomResourcesLoader for ApkmCustomResourcesLoader {
	fn load(&mut self, loader: &ResourcesLoader, cx: &mut ResourcesLoadCx<'_>, list: &mut JList<ResourceFile>, file: &File) -> bool {
		if !file.get_name().ends_with(&JStr::from(".apkm")) {
			return false;
		}

		// JAVA: read guard; the decompiler also holds only a read guard on the same reader while
		// loading resources (`ResourcesLoadCx.zip_reader`).
		let zip_reader = self.zip_reader.get_ref();

		// Check if this is a valid APKM file
		// JAVA: `ApkmUtils.getManifest(file, zipReader) ?: return false` (object -> free fns, 19c)
		let Some(manifest): Option<ApkmManifest> = apkm_utils::get_manifest(file, &zip_reader) else {
			return false;
		};
		if !apkm_utils::is_supported(&manifest) {
			return false;
		}

		// Load all files ending with .apk
		let tmp_files = &mut self.tmp_files;
		// JAVA: visitEntries<Any> with a visitor that always returns null -> `Option<()>`, `None`.
		zip_reader.visit_entries(file, |entry: &Shared<dyn IZipEntry>| -> Option<()> {
			// Guard dropped at end of statement: `default_load_file` below may reach the same entry.
			let entry_name: JStr = entry.get().get_name();
			if entry_name.ends_with(&JStr::from(".apk")) {
				// JAVA: entry.inputStream.use { CommonFileUtils.saveToTempFile(it, ".apk").toFile() }
				// Kotlin `use`: close always runs; a close failure after a body failure is
				// suppressed, so the body's exception wins. saveToTempFile's IOException propagates
				// unchecked (Kotlin, resolved question 19j) -> unwind, caught by visitEntries.
				let mut in_: Box<dyn InputStream> = entry.get().get_input_stream();
				let body = java_try(|| common_file_utils::save_to_temp_file_input_stream_string(&mut *in_, &JStr::from(".apk")));
				let close_result: JResult<()> = in_.close();
				let tmp_file: File = match body {
					Ok(path) => {
						close_result.unwrap_or_else(|e| throw(e));
						path.to_file()
					}
					Err(e) => throw(e),
				};
				loader.default_load_file(cx, list, &tmp_file, &entry_name.concat(&JStr::from("/")));
				tmp_files.add(tmp_file);
			}
			None
		});
		true
	}
}

impl Closeable for ApkmCustomResourcesLoader {
	fn close(&mut self) -> JResult<()> {
		// JAVA: tmpFiles.forEach(CommonFileUtils::safeDeleteFile) — boolean result ignored
		for tmp_file in self.tmp_files.iter() {
			common_file_utils::safe_delete_file(tmp_file);
		}
		self.tmp_files.clear();
		Ok(())
	}
}
