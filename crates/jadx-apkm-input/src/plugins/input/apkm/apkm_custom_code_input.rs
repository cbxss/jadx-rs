// Ported from jadx-plugins/jadx-apkm-input/src/main/java/jadx/plugins/input/apkm/ApkmCustomCodeInput.kt

use std::path::PathBuf;

use jadx_core::api::plugins::utils::common_file_utils;
use jadx_dex_input::plugins::input::dex::dex_input_plugin::DexInputPlugin;
use jadx_input_api::api::plugins::input::i_code_loader::ICodeLoader;
use jadx_input_api::api::plugins::input::jadx_code_input::JadxCodeInput;
use jadx_java::java::exceptions::{java_try, throw};
use jadx_java::java::io::{File, InputStream};
use jadx_java::java::{JList, JStr};
use jadx_java::shared::Shared;
use jadx_zip::zip::i_zip_entry::IZipEntry;
use jadx_zip::zip::zip_reader::ZipReader;

use super::apkm_utils;

/// Kotlin `class ApkmCustomCodeInput(private val dexInputPlugin: DexInputPlugin, private val
/// zipReader: ZipReader) : JadxCodeInput`.
// JAVA: both constructor properties are handles to objects owned elsewhere (the plugin instance
// from `context.plugins().getInstance(..)`, the decompiler's `context.zipReader`), so they are
// `Shared` handles, as `IJadxPlugins::get_instance` / `JadxPluginContext::get_zip_reader` return.
pub struct ApkmCustomCodeInput {
	dex_input_plugin: Shared<DexInputPlugin>,
	zip_reader: Shared<ZipReader>,
}

impl ApkmCustomCodeInput {
	pub fn new(dex_input_plugin: Shared<DexInputPlugin>, zip_reader: Shared<ZipReader>) -> ApkmCustomCodeInput {
		ApkmCustomCodeInput { dex_input_plugin, zip_reader }
	}
}

impl JadxCodeInput for ApkmCustomCodeInput {
	fn load_files(&self, input: JList<PathBuf>) -> Shared<dyn ICodeLoader> {
		// JAVA: `mutableListOf<File>()` local that never escapes (PORTING.md 19k)
		let mut apk_files: Vec<File> = Vec::new();
		// JAVA: `input.map { it.toFile() }` is eager: the whole list is mapped before the loop
		let files: Vec<File> = input.iter().map(|it| File::from_path(it)).collect();
		for file in files {
			if !file.get_name().ends_with(&JStr::from(".apkm")) {
				continue;
			}

			// Check if this is a valid APKM file
			// JAVA: `ApkmUtils.getManifest(file, zipReader) ?: continue` (`object ApkmUtils` ->
			// module-level fns, PORTING.md 19c)
			let Some(manifest) = apkm_utils::get_manifest(&file, &self.zip_reader.get_ref()) else {
				continue;
			};
			if !apkm_utils::is_supported(&manifest) {
				continue;
			}

			// Load all files ending with .apk
			// JAVA: `zipReader.visitEntries<Any>(file) { entry -> ...; null }`: the visitor always
			// returns null, so every entry is visited; the result is ignored.
			self.zip_reader.get_ref().visit_entries::<()>(&file, |entry| {
				let entry = entry.get_ref();
				if entry.get_name().ends_with(&JStr::from(".apk")) {
					// JAVA: `entry.inputStream.use { CommonFileUtils.saveToTempFile(it, ".apk").toFile() }`
					// Kotlin `use`: close always runs; a close failure after a body failure is
					// suppressed (the body's throwable wins), otherwise it propagates. Checked
					// exceptions of the Java callees propagate as unwinds (PORTING.md 19j).
					let mut stream: Box<dyn InputStream> = entry.get_input_stream();
					let body = java_try(|| {
						common_file_utils::save_to_temp_file_input_stream_string(stream.as_mut(), &JStr::from(".apk"))
					});
					let tmp_file = match body {
						Ok(path) => {
							if let Err(e) = stream.close() {
								throw(e);
							}
							File::from_path(&path)
						}
						Err(e) => {
							let _ = java_try(|| stream.close());
							throw(e)
						}
					};
					apk_files.push(tmp_file);
				}
				None
			});
		}

		// JAVA: `dexInputPlugin.loadFiles(apkFiles.map { it.toPath() })` (the `List<Path>` overload)
		let apk_paths: Vec<PathBuf> = apk_files.iter().map(|it| it.to_path()).collect();
		let code_loader = self.dex_input_plugin.get_ref().load_files_list(&apk_paths);

		// JAVA: `apkFiles.forEach { CommonFileUtils.safeDeleteFile(it) }` (result ignored)
		for it in &apk_files {
			common_file_utils::safe_delete_file(it);
		}

		code_loader
	}
}
