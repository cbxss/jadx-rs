// Ported from jadx-plugins/jadx-xapk-input/src/main/java/jadx/plugins/input/xapk/XApkLoader.java

// JAVA: `java.nio.file.Path` is `std::path::PathBuf` (as in jadx-dex-input's dex_file_loader.rs).
use std::path::{Path, PathBuf};

use jadx_core::api::plugins::data::i_jadx_files::IJadxFiles;
use jadx_core::api::plugins::jadx_plugin_context::JadxPluginContext;
use jadx_core::core::utils::files::file_utils;
use jadx_core::core::utils::gson_utils::build_gson;
use jadx_java::java::exceptions::{java_try, throw, JResult, EXCEPTION};
use jadx_java::java::file::files;
use jadx_java::java::file::path::JPath;
use jadx_java::java::io::{new_string, Charset, File, InputStream};
use jadx_java::java::util::{HashMap, HashSet};
use jadx_java::java::JStr;
use jadx_java::shared::Shared;
use jadx_zip::zip::i_zip_entry::IZipEntry;
use jadx_zip::zip::zip_content::ZipContent;
use jadx_zip::zip::zip_reader::ZipReader;

use super::data::split_apk::SplitApk;
use super::data::x_apk_data::XApkData;
use super::data::x_apk_manifest::XApkManifest;

// JAVA: `private static final Logger LOG = LoggerFactory.getLogger(XApkLoader.class);` ->
// `tracing` with target = this module (PORTING.md "External libraries": slf4j).

/// Java `public class XApkLoader`.
// JAVA: field `JadxPluginContext context` (OWNERSHIP.tsv: final, borrowed). Plugins only see the
// context as `&mut dyn JadxPluginContext` for the duration of `JadxPlugin::init`, so it cannot be
// stored. This class reads exactly two things from it: `context.getZipReader()` (the decompiler's
// zip reader: the same `Shared<ZipReader>` handle on every call) and `context.files()`
// (`new JadxFilesData(pluginInfo, appContext.getFilesGetter())`: same directories on every call;
// `appContext` is set before `init`, JadxPluginManager.initResolved). Both handles are taken once
// in the constructor and used where Java calls the getters.
pub struct XApkLoader {
	context_zip_reader: Shared<ZipReader>,
	context_files: Shared<dyn IJadxFiles>,
	loaded: HashMap<JStr, XApkData>,
}

impl XApkLoader {
	pub fn new(context: &dyn JadxPluginContext) -> XApkLoader {
		XApkLoader {
			context_zip_reader: context.get_zip_reader(),
			context_files: context.files(),
			loaded: HashMap::new(),
		}
	}

	/// Java `public @Nullable XApkData checkAndLoad(Path inputPath)`.
	// JAVA: mutates `loaded` (saveLoaded) -> `&mut self`; returns the stored `XApkData` object
	// itself (Java reference) -> borrowed from `loaded`.
	pub fn check_and_load(&mut self, input_path: &Path) -> Option<&XApkData> {
		// JAVA: `getFileName()` is null only for a root path -> NPE.
		let file_name: JStr =
			input_path.get_file_name().expect("NullPointerException: Path.getFileName() returned null").to_jstring();
		if !file_name.to_lower_case_root().ends_with(&JStr::from(".xapk")) {
			return None;
		}
		// JAVA: the try body yields the key of the entry in `loaded` (or null); the reference is
		// looked up after the try so the borrow of `self` does not cross `java_try`.
		let r = java_try(|| -> JResult<Option<JStr>> {
			let loaded_data_key = self.get_loaded(input_path)?;
			if loaded_data_key.is_some() {
				return Ok(loaded_data_key);
			}
			let xapk_file: File = input_path.to_file();
			if !file_utils::is_zip_file(&xapk_file) {
				return Ok(None);
			}
			// try (ZipContent content = context.getZipReader().open(xapkFile)) { .. }
			let mut content: ZipContent = self.context_zip_reader.get_ref().open(&xapk_file)?;
			let body = java_try(|| -> JResult<Option<JStr>> {
				let Some(manifest_entry) = content.search_entry(&JStr::from("manifest.json")) else {
					return Ok(None);
				};
				let manifest_str: JStr = new_string(&manifest_entry.get_ref().get_bytes(), Charset::UTF_8);
				// JAVA: Gson returns null for an empty document -> NPE on `getVersion()` below
				// (caught by `catch (Exception e)`).
				let x_apk_manifest: XApkManifest = build_gson()
					.from_json::<XApkManifest>(&manifest_str)
					.expect("NullPointerException: XApkManifest is null");
				// JAVA: `getSplitApks()` is null when `split_apks` is missing -> NPE on `isEmpty()`.
				if x_apk_manifest.get_version() != 2
					|| x_apk_manifest
						.get_split_apks()
						.expect("NullPointerException: XApkManifest.getSplitApks() is null")
						.is_empty()
				{
					return Ok(None);
				}
				// checks complete
				// unpack all files into temp directory
				let x_apk_data = self.unpack_x_apk(&xapk_file, x_apk_manifest, &content);
				let key = self.save_loaded(input_path, x_apk_data)?;
				Ok(Some(key))
			});
			// JAVA: try-with-resources closes after the body; a close failure after a body
			// failure is suppressed.
			let closed = java_try(|| content.close());
			let v = body?;
			closed?;
			Ok(v)
		});
		match r {
			Ok(Some(key)) => self.loaded.get(&key),
			Ok(None) => None,
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				tracing::warn!(error = %e, "Failed to load XApk file: {}", input_path.to_absolute_path().to_jstring());
				None
			}
			Err(e) => throw(e),
		}
	}

	/// Java `private XApkData unpackXApk(File xapkFile, XApkManifest xApkManifest, ZipContent content)`.
	fn unpack_x_apk(&self, xapk_file: &File, x_apk_manifest: XApkManifest, content: &ZipContent) -> XApkData {
		// JAVA: `.stream().map(SplitApk::getFile).collect(Collectors.toSet())` -> a HashSet that
		// may hold null; lookup-only (`contains`), never iterated.
		let declared_apks: HashSet<Option<JStr>> = {
			let mut set = HashSet::new();
			for split_apk in x_apk_manifest
				.get_split_apks()
				.expect("NullPointerException: XApkManifest.getSplitApks() is null")
				.iter()
			{
				let split_apk: &SplitApk = split_apk.as_ref().expect("NullPointerException: SplitApk is null");
				set.add(split_apk.get_file().cloned());
			}
			set
		};
		let mut apks: Vec<PathBuf> = Vec::with_capacity(declared_apks.len());
		let mut files: Vec<PathBuf> = Vec::with_capacity(content.get_entries().len());
		let dir_name: JStr = file_utils::md5_sum_string(&xapk_file.get_absolute_path());
		let tmp_dir: PathBuf = self.context_files.get_ref().get_plugin_temp_dir().resolve(&dir_name);
		file_utils::make_dirs_path(Some(&tmp_dir));
		for entry in content.get_entries() {
			let entry = entry.get_ref();
			if entry.is_directory() {
				continue;
			}
			let r = java_try(|| -> JResult<()> {
				let file_name: JStr = entry.get_name();
				let file: PathBuf = tmp_dir.resolve(&file_name);
				file_utils::make_dirs_for_file_path(&file);
				// try (InputStream inputStream = entry.getInputStream()) {
				// 	Files.copy(inputStream, file, StandardCopyOption.REPLACE_EXISTING);
				// }
				let mut input_stream: Box<dyn InputStream> = entry.get_input_stream();
				let body = java_try(|| {
					files::copy(&mut |buf: &mut [i8]| input_stream.read_byte_arr(buf), &file, true)?;
					Ok(())
				});
				// JAVA: closed after the body; a close failure after a body failure is suppressed.
				let closed = java_try(|| input_stream.close());
				body?;
				closed?;
				if declared_apks.contains(&Some(file_name)) {
					apks.push(file);
				} else {
					files.push(file);
				}
				Ok(())
			});
			match r {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					tracing::error!(error = %e, "Failed to unpack XApk entry: {}", entry.get_name());
				}
				Err(e) => throw(e),
			}
		}
		XApkData::new(x_apk_manifest, tmp_dir, apks, files)
	}

	/// Java `private XApkData getLoaded(Path inputPath) throws IOException`.
	// JAVA: returns the map value (a reference); here the key it is stored under, or `None` for
	// Java's null, so the caller can borrow it from `loaded` outside `java_try`.
	fn get_loaded(&self, input_path: &Path) -> JResult<Option<JStr>> {
		let key = path_to_key(input_path)?;
		Ok(if self.loaded.contains_key(&key) { Some(key) } else { None })
	}

	/// Java `private void saveLoaded(Path inputPath, XApkData xApkData) throws IOException`.
	// JAVA: void; returns the key used so `checkAndLoad` can hand out the stored object.
	fn save_loaded(&mut self, input_path: &Path, x_apk_data: XApkData) -> JResult<JStr> {
		let key = path_to_key(input_path)?;
		self.loaded.insert(key.clone(), x_apk_data);
		Ok(key)
	}

	/// Java `public synchronized void unload()`.
	pub fn unload(&mut self) {
		// JAVA: synchronized(this)
		for data in self.loaded.values() {
			file_utils::delete_dir_if_exists(data.get_tmp_dir());
		}
		self.loaded.clear();
	}
}

/// Java `private static String pathToKey(Path path) throws IOException`.
fn path_to_key(path: &Path) -> JResult<JStr> {
	// JAVA: return path.toRealPath(LinkOption.NOFOLLOW_LINKS).toString();
	Ok(path.to_real_path(false)?.to_jstring())
}
