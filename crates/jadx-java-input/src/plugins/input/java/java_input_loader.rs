// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/JavaInputLoader.java

use std::path::{Path, PathBuf};
use std::sync::Arc;

use jadx_core::api::plugins::utils::common_file_utils;
use jadx_core::core::plugins::files::i_jadx_files_getter::IJadxFilesGetter;
use jadx_core::core::plugins::files::temp_files_getter::TempFilesGetter;
use jadx_core::core::utils::files::file_utils;
use jadx_java::java::exceptions::{java_try, JResult, EXCEPTION};
use jadx_java::java::io::{BufferedInputStream, File, FileInputStream, InputStream};
use jadx_java::java::nio::files;
use jadx_java::java::{JList, JStr, JStrBuilder};
use jadx_java::shared::Shared;
use jadx_zip::zip::zip_reader::ZipReader;

use crate::plugins::input::java::java_class_reader::JavaClassReader;

const MAX_MAGIC_SIZE: usize = 4;
const JAVA_CLASS_FILE_MAGIC: [i8; 4] = [0xCAu8 as i8, 0xFEu8 as i8, 0xBAu8 as i8, 0xBEu8 as i8];
const ZIP_FILE_MAGIC: [i8; 4] = [0x50, 0x4B, 0x03, 0x04];

/// Java `public class JavaInputLoader`.
pub struct JavaInputLoader {
	zip_reader: Shared<ZipReader>,
	temp_path: PathBuf,

	class_uniq_id: i32,
}

impl JavaInputLoader {
	/// Java `public JavaInputLoader(ZipReader zipReader, Path tempPath)`.
	pub fn new(zip_reader: Shared<ZipReader>, temp_path: PathBuf) -> JavaInputLoader {
		JavaInputLoader { zip_reader, temp_path, class_uniq_id: 1 }
	}

	/// This will use zip reader with default options and ignore provided in jadx args
	///
	/// Java `@Deprecated public JavaInputLoader()`.
	#[deprecated]
	pub fn new_default() -> JavaInputLoader {
		JavaInputLoader::new(Shared::new(ZipReader::new()), TempFilesGetter::instance().get_temp_dir())
	}

	/// Java `public List<JavaClassReader> collectFiles(List<Path> inputFiles)`.
	pub fn collect_files(&mut self, input_files: &[PathBuf]) -> Vec<Arc<JavaClassReader>> {
		// JAVA: inputFiles.stream().map(Path::toFile).map(this::loadFromFile)
		//   .filter(list -> !list.isEmpty()).flatMap(Collection::stream).collect(toList())
		let mut result: Vec<Arc<JavaClassReader>> = Vec::new();
		for path in input_files {
			let file = File::from_path(path);
			let list = self.load_from_file(&file);
			if list.is_empty() {
				continue;
			}
			result.extend(list);
		}
		result
	}

	/// Java `public List<JavaClassReader> loadInputStream(InputStream in, String name) throws IOException`.
	pub fn load_input_stream(&mut self, in_: &mut dyn InputStream, name: &JStr) -> JResult<Vec<Arc<JavaClassReader>>> {
		self.load_reader(in_, name, None, None)
	}

	/// Java `public JavaClassReader loadClass(byte[] content, String fileName)`.
	pub fn load_class(&mut self, content: Vec<i8>, file_name: &JStr) -> Arc<JavaClassReader> {
		let id = self.get_next_uniq_id();
		JavaClassReader::new(id, file_name.clone(), content)
	}

	/// Java `private List<JavaClassReader> loadFromFile(File file)`.
	fn load_from_file(&mut self, file: &File) -> Vec<Arc<JavaClassReader>> {
		// JAVA: try (InputStream inputStream = new BufferedInputStream(new FileInputStream(file))) {
		//   return loadReader(inputStream, file.getName(), file, null);
		// } catch (Exception e) { LOG.error(..); return Collections.emptyList(); }
		match java_try(|| {
			let mut input_stream = BufferedInputStream::new(Box::new(FileInputStream::new(file)?));
			let body = java_try(|| self.load_reader(&mut input_stream, &file.get_name(), Some(file), None));
			let close_result = java_try(|| input_stream.close());
			match body {
				Ok(v) => close_result.map(|()| v),
				Err(e) => Err(e),
			}
		}) {
			Ok(v) => v,
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				tracing::error!(error = %e, "File open error: {}", file.get_absolute_path());
				Vec::new()
			}
			Err(e) => {
				let _: JResult<()> = e.rethrow();
				unreachable!("non-Exception throwable is unchecked and unwinds in rethrow")
			}
		}
	}

	/// Java `private List<JavaClassReader> loadReader(InputStream in, String name, @Nullable File
	/// file, @Nullable String parentFileName) throws IOException`.
	fn load_reader(
		&mut self,
		in_: &mut dyn InputStream,
		name: &JStr,
		file: Option<&File>,
		parent_file_name: Option<&JStr>,
	) -> JResult<Vec<Arc<JavaClassReader>>> {
		let mut magic: Vec<i8> = vec![0; MAX_MAGIC_SIZE];
		if in_.read_byte_arr(&mut magic)? != magic.len() as i32 {
			return Ok(Vec::new());
		}
		if is_start_with_bytes(&magic, &JAVA_CLASS_FILE_MAGIC) || name.ends_with(&JStr::from(".class")) {
			let data = common_file_utils::load_bytes_byte_arr_input_stream(Some(&magic), in_)?;
			let source = concat_source(parent_file_name, name);
			let id = self.get_next_uniq_id();
			let reader = JavaClassReader::new(id, source, data);
			return Ok(vec![reader]);
		}
		if is_start_with_bytes(&magic, &ZIP_FILE_MAGIC) || common_file_utils::is_zip_file_ext(name) {
			if let Some(file) = file {
				return Ok(self.collect_from_zip(file, name));
			}
			let zip_path = common_file_utils::save_to_temp_file_byte_arr_input_stream_string(
				Some(&magic),
				in_,
				&JStr::from(".zip"),
			)?;
			let zip_file = File::from_path(&zip_path);
			let readers = self.collect_from_zip(&zip_file, &concat_source(parent_file_name, name));
			common_file_utils::safe_delete_file(&zip_file);
			return Ok(readers);
		}
		Ok(Vec::new())
	}

	/// Java `private List<JavaClassReader> loadReaderFromZipEntry(byte[] content, String name,
	/// String parentFileName) throws IOException`.
	fn load_reader_from_zip_entry(
		&mut self,
		content: Vec<i8>,
		name: &JStr,
		parent_file_name: &JStr,
	) -> JResult<Vec<Arc<JavaClassReader>>> {
		if is_start_with_bytes(&content, &JAVA_CLASS_FILE_MAGIC) || name.ends_with(&JStr::from(".class")) {
			let source = concat_source(Some(parent_file_name), name);
			let id = self.get_next_uniq_id();
			let reader = JavaClassReader::new(id, source, content);
			return Ok(vec![reader]);
		}
		if is_start_with_bytes(&content, &ZIP_FILE_MAGIC) || common_file_utils::is_zip_file_ext(name) {
			let temp_zip = files::create_temp_file_in(&self.temp_path, &JStr::from("temp"), &JStr::from(".zip"))?;
			file_utils::write_file_path_byte_arr(&temp_zip, &content)?;
			let zip_file = File::from_path(&temp_zip);
			let readers = self.collect_from_zip(&zip_file, &concat_source(Some(parent_file_name), name));
			common_file_utils::safe_delete_file(&zip_file);
			return Ok(readers);
		}
		Ok(Vec::new())
	}

	/// Java `private List<JavaClassReader> collectFromZip(File file, String name)`.
	fn collect_from_zip(&mut self, file: &File, name: &JStr) -> Vec<Arc<JavaClassReader>> {
		let mut result: Vec<Arc<JavaClassReader>> = Vec::new();
		let zip_reader = self.zip_reader.clone();
		match java_try(|| {
			// JAVA: try (ZipContent zip = zipReader.open(file)) { ... }
			let mut zip = zip_reader.get_ref().open(file)?;
			let body = java_try(|| {
				for entry in zip.get_entries() {
					let is_directory = entry.get().is_directory();
					if is_directory {
						continue;
					}
					let entry_name = entry.get().get_name();
					if entry_name.starts_with(&JStr::from("META-INF/versions/")) {
						// skip classes for different java versions
						continue;
					}
					match java_try(|| {
						let readers: Vec<Arc<JavaClassReader>>;
						let prefer_bytes = entry.get().prefer_bytes();
						if prefer_bytes {
							let bytes = entry.get().get_bytes();
							readers = self.load_reader_from_zip_entry(bytes.into_vec(), &entry_name, name)?;
						} else {
							let mut stream = entry.get().get_input_stream();
							readers = self.load_reader(&mut *stream, &entry_name, None, Some(name))?;
						}
						Ok(readers)
					}) {
						Ok(readers) => result.extend(readers),
						Err(e) if e.is_instance_of(&EXCEPTION) => {
							let entry_str = entry.get().to_jstring();
							tracing::error!(error = %e, "Failed to read zip entry: {}", entry_str);
						}
						Err(e) => return e.rethrow(),
					}
				}
				Ok(())
			});
			// try-with-resources: close always runs; the body's exception wins over a close failure.
			let close_result = java_try(|| zip.close());
			match body {
				Ok(()) => close_result,
				Err(e) => Err(e),
			}
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				tracing::error!(error = %e, "Failed to process zip file: {}", name);
			}
			Err(e) => {
				let _: JResult<()> = e.rethrow();
				unreachable!("non-Exception throwable is unchecked and unwinds in rethrow")
			}
		}
		result
	}

	/// Java `private int getNextUniqId()`.
	fn get_next_uniq_id(&mut self) -> i32 {
		let id = self.class_uniq_id;
		self.class_uniq_id += 1;
		id
	}
}

/// Java `private static String concatSource(@Nullable String parentFileName, String name)`.
fn concat_source(parent_file_name: Option<&JStr>, name: &JStr) -> JStr {
	match parent_file_name {
		None => name.clone(),
		Some(parent_file_name) => {
			let mut sb = JStrBuilder::new();
			sb.append(parent_file_name).append_char(':' as u16).append(name);
			sb.build()
		}
	}
}

/// Java `public static boolean isStartWithBytes(byte[] fileMagic, byte[] expectedBytes)`.
pub fn is_start_with_bytes(file_magic: &[i8], expected_bytes: &[i8]) -> bool {
	let len = expected_bytes.len();
	if file_magic.len() < len {
		return false;
	}
	for i in 0..len {
		if file_magic[i] != expected_bytes[i] {
			return false;
		}
	}
	true
}
