// Ported from jadx-plugins/jadx-apkm-input/src/main/java/jadx/plugins/input/apkm/ApkmUtils.kt

//! `object ApkmUtils` → module-level free functions (PORTING.md resolved question 19c).

use jadx_core::core::utils::files::file_utils;
use jadx_core::core::utils::gson_utils::build_gson;
use jadx_java::java::exceptions::{java_try, throw, JResult, EXCEPTION};
use jadx_java::java::io::{new_string, Charset, Closeable, File, InputStream};
use jadx_java::java::JStr;
use jadx_zip::zip::zip_reader::ZipReader;

use super::apkm_manifest::ApkmManifest;

/// `fun getManifest(file: File, zipReader: ZipReader): ApkmManifest?`
pub fn get_manifest(file: &File, zip_reader: &ZipReader) -> Option<ApkmManifest> {
	if !file_utils::is_zip_file(file) {
		return None;
	}
	// try { .. } catch (e: Exception) { return null }
	let r = java_try(|| -> JResult<Option<ApkmManifest>> {
		// zipReader.open(file).use { zip -> .. }
		let mut zip = zip_reader.open(file)?;
		let body = java_try(|| -> JResult<Option<ApkmManifest>> {
			// JAVA: val manifestEntry = zip.searchEntry("info.json") ?: return null
			// (non-local return from the inline `use` block: `zip` is still closed)
			let Some(manifest_entry) = zip.search_entry(&JStr::from("info.json")) else {
				return Ok(None);
			};
			// return InputStreamReader(manifestEntry.inputStream).use { buildGson().fromJson(it, ApkmManifest::class.java) }
			let mut input_stream: Box<dyn InputStream> = manifest_entry.get_ref().get_input_stream();
			let reader_body = java_try(|| -> JResult<Option<ApkmManifest>> {
				// JAVA: InputStreamReader with the default charset (UTF-8, JDK 18+; malformed input →
				// U+FFFD). Gson.fromJson(Reader, Class) = newJsonReader(reader) + fromJson +
				// assertFullConsumption over the whole text, i.e. `Gson::from_json` on the decoded
				// string (Gson reads lazily; the stream is decoded up front here).
				let bytes = input_stream.read_all_bytes()?;
				let json = new_string(&bytes, Charset::UTF_8);
				Ok(build_gson().from_json::<ApkmManifest>(&json))
			});
			// JAVA: Kotlin `use` closes after the block; a close failure after a block failure is
			// suppressed.
			let closed = java_try(|| input_stream.close());
			let v = reader_body?;
			closed?;
			Ok(v)
		});
		// JAVA: `use` on the ZipContent, same close semantics as above.
		let closed = java_try(|| Closeable::close(&mut zip));
		let v = body?;
		closed?;
		Ok(v)
	});
	match r {
		Ok(v) => v,
		Err(e) if e.is_instance_of(&EXCEPTION) => None,
		Err(e) => throw(e),
	}
}

/// `fun isSupported(manifest: ApkmManifest): Boolean = manifest.apkmVersion != -1`
pub fn is_supported(manifest: &ApkmManifest) -> bool {
	manifest.get_apkm_version() != -1
}
