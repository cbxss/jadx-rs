// Ported from jadx-plugins/jadx-java-input/src/main/java/jadx/plugins/input/java/JavaInputLoader.java
//
// `LOG` (slf4j) is `tracing` (PORTING.md "External libraries"). `java.nio.file.Path` is
// `std::path::PathBuf`, `java.io.File` is `jadx_java::java::io::File` (as in dex_file_loader.rs).

use std::cell::Cell;
use std::path::PathBuf;

use jadx_core::api::plugins::utils::common_file_utils::{
	is_zip_file_ext, load_bytes_byte_arr_input_stream, safe_delete_file, save_to_temp_file_byte_arr_input_stream_string,
};
use jadx_core::core::plugins::files::i_jadx_files_getter::IJadxFilesGetter;
use jadx_core::core::plugins::files::temp_files_getter::TempFilesGetter;
use jadx_core::core::utils::files::file_utils::write_file_path_byte_arr;
use jadx_java::java::exceptions::{java_try, JResult, EXCEPTION};
use jadx_java::java::file::files;
use jadx_java::java::io::{BufferedInputStream, File, FileInputStream, InputStream};
use jadx_java::java::{JList, JStr, JStrBuilder};
use jadx_java::shared::Shared;
use jadx_zip::zip::zip_reader::ZipReader;

use crate::plugins::input::java::java_class_reader::JavaClassReader;

/// Java `private static final int MAX_MAGIC_SIZE = 4;`
const MAX_MAGIC_SIZE: i32 = 4;
/// Java `private static final byte[] JAVA_CLASS_FILE_MAGIC = { (byte) 0xCA, (byte) 0xFE, (byte) 0xBA, (byte) 0xBE };`
const JAVA_CLASS_FILE_MAGIC: [i8; 4] = [0xCAu8 as i8, 0xFEu8 as i8, 0xBAu8 as i8, 0xBEu8 as i8];
/// Java `private static final byte[] ZIP_FILE_MAGIC = { 0x50, 0x4B, 0x03, 0x04 };`
const ZIP_FILE_MAGIC: [i8; 4] = [0x50, 0x4B, 0x03, 0x04];

/// Java `public class JavaInputLoader`.
///
/// Fields (OWNERSHIP.tsv):
/// - `zipReader: ZipReader` (final). `JavaInputPlugin` passes `context.getZipReader()`, which the
///   plugin context hands out as a `Shared<ZipReader>` handle (same as `DexFileLoader.zip_reader`),
///   so the loader stores that handle.
/// - `tempPath: Path` (final).
/// - `classUniqId: int` (mutable, initialized to 1). JAVA: incremented from inside the read paths
///   (`getNextUniqId()` in the zip loops); a `Cell` keeps every method `&self` like Java.
pub struct JavaInputLoader {
	zip_reader: Shared<ZipReader>,
	temp_path: PathBuf,
	class_uniq_id: Cell<i32>,
}

impl JavaInputLoader {
	/// Java `public JavaInputLoader(ZipReader zipReader, Path tempPath)` (OVERLOADS.tsv: `new_zip_reader_path`).
	pub fn new_zip_reader_path(zip_reader: Shared<ZipReader>, temp_path: PathBuf) -> JavaInputLoader {
		JavaInputLoader { zip_reader, temp_path, class_uniq_id: Cell::new(1) }
	}

	/// This will use zip reader with default options and ignore provided in jadx args
	///
	/// Java `@Deprecated public JavaInputLoader()` (OVERLOADS.tsv: `new`).
	#[deprecated]
	pub fn new() -> JavaInputLoader {
		Self::new_zip_reader_path(Shared::new(ZipReader::new()), TempFilesGetter::instance().get_temp_dir())
	}

	/// Java `public List<JavaClassReader> collectFiles(List<Path> inputFiles)`.
	pub fn collect_files(&self, input_files: &[PathBuf]) -> JList<JavaClassReader> {
		// JAVA: inputFiles.stream().map(Path::toFile).map(this::loadFromFile)
		//   .filter(list -> !list.isEmpty()).flatMap(Collection::stream).collect(Collectors.toList());
		// Streams are lazy: each path goes through the whole pipeline before the next one.
		let mut result: Vec<JavaClassReader> = Vec::new();
		for path in input_files {
			let file = File::from_path(path);
			let list = self.load_from_file(&file);
			if list.is_empty() {
				continue;
			}
			for reader in list.into_iter() {
				result.push(reader);
			}
		}
		JList::from(result)
	}

	/// Java `public List<JavaClassReader> loadInputStream(InputStream in, String name) throws IOException`.
	pub fn load_input_stream(&self, in_: &mut dyn InputStream, name: &JStr) -> JResult<JList<JavaClassReader>> {
		self.load_reader(in_, name, None, None)
	}

	/// Java `public JavaClassReader loadClass(byte[] content, String fileName)`.
	pub fn load_class(&self, content: Box<[i8]>, file_name: &JStr) -> JavaClassReader {
		JavaClassReader::new(self.get_next_uniq_id(), file_name.clone(), content)
	}

	/// Java `private List<JavaClassReader> loadFromFile(File file)`.
	fn load_from_file(&self, file: &File) -> JList<JavaClassReader> {
		// JAVA: try (InputStream inputStream = new BufferedInputStream(new FileInputStream(file))) {
		//   return loadReader(inputStream, file.getName(), file, null);
		// } catch (Exception e) { LOG.error(...); return Collections.emptyList(); }
		match java_try(|| {
			let mut input_stream = BufferedInputStream::new(Box::new(FileInputStream::new(file)?));
			let body = java_try(|| self.load_reader(&mut input_stream, &file.get_name(), Some(file), None));
			// try-with-resources: close always runs; a close failure after a body failure is
			// suppressed (Java `addSuppressed`), so the body's exception wins.
			let close_result = java_try(|| input_stream.close());
			match body {
				Ok(v) => close_result.map(|()| v),
				Err(e) => Err(e),
			}
		}) {
			Ok(v) => v,
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				tracing::error!(error = %e, "File open error: {}", file.get_absolute_path());
				JList::empty_list()
			}
			Err(e) => {
				let _: JResult<()> = e.rethrow();
				unreachable!("non-Exception throwable is unchecked and unwinds in rethrow")
			}
		}
	}

	/// Java `private List<JavaClassReader> loadReader(InputStream in, String name,
	/// @Nullable File file, @Nullable String parentFileName) throws IOException`.
	fn load_reader(
		&self,
		in_: &mut dyn InputStream,
		name: &JStr,
		file: Option<&File>,
		parent_file_name: Option<&JStr>,
	) -> JResult<JList<JavaClassReader>> {
		let mut magic: Vec<i8> = vec![0; MAX_MAGIC_SIZE as usize];
		if in_.read_byte_arr(&mut magic)? != magic.len() as i32 {
			return Ok(JList::empty_list());
		}
		if is_start_with_bytes(&magic, &JAVA_CLASS_FILE_MAGIC) || name.ends_with(&JStr::from(".class")) {
			let data = load_bytes_byte_arr_input_stream(Some(&magic), in_)?;
			let source = concat_source(parent_file_name, name);
			let reader = JavaClassReader::new(self.get_next_uniq_id(), source, data.into_boxed_slice());
			return Ok(JList::singleton_list(reader));
		}
		if is_start_with_bytes(&magic, &ZIP_FILE_MAGIC) || is_zip_file_ext(name) {
			if let Some(file) = file {
				return Ok(self.collect_from_zip(file, name));
			}
			// JAVA: CommonFileUtils.saveToTempFile(magic, in, ".zip").toFile()
			let temp_path = save_to_temp_file_byte_arr_input_stream_string(Some(&magic), in_, &JStr::from(".zip"))?;
			let zip_file = File::from_path(&temp_path);
			let readers = self.collect_from_zip(&zip_file, &concat_source(parent_file_name, name));
			safe_delete_file(&zip_file);
			return Ok(readers);
		}
		Ok(JList::empty_list())
	}

	/// Java `private List<JavaClassReader> loadReaderFromZipEntry(byte[] content, String name,
	/// String parentFileName) throws IOException`.
	fn load_reader_from_zip_entry(
		&self,
		content: Box<[i8]>,
		name: &JStr,
		parent_file_name: &JStr,
	) -> JResult<JList<JavaClassReader>> {
		if is_start_with_bytes(&content, &JAVA_CLASS_FILE_MAGIC) || name.ends_with(&JStr::from(".class")) {
			let source = concat_source(Some(parent_file_name), name);
			let reader = JavaClassReader::new(self.get_next_uniq_id(), source, content);
			return Ok(JList::singleton_list(reader));
		}
		if is_start_with_bytes(&content, &ZIP_FILE_MAGIC) || is_zip_file_ext(name) {
			// JAVA: Files.createTempFile(tempPath, "temp", ".zip")
			let temp_zip: PathBuf =
				files::create_temp_file_in(&self.temp_path, &JStr::from("temp"), &JStr::from(".zip"))?;
			write_file_path_byte_arr(&temp_zip, &content)?;
			let zip_file = File::from_path(&temp_zip);
			let readers = self.collect_from_zip(&zip_file, &concat_source(Some(parent_file_name), name));
			safe_delete_file(&zip_file);
			return Ok(readers);
		}
		Ok(JList::empty_list())
	}

	/// Java `private List<JavaClassReader> collectFromZip(File file, String name)`.
	fn collect_from_zip(&self, file: &File, name: &JStr) -> JList<JavaClassReader> {
		let mut result: JList<JavaClassReader> = JList::new();
		match java_try(|| {
			// JAVA: try (ZipContent zip = zipReader.open(file)) { ... }
			let mut zip = self.zip_reader.get_ref().open(file)?;
			let body = java_try(|| {
				for entry in zip.get_entries() {
					// Guard dropped at end of statement.
					let is_directory = entry.get_ref().is_directory();
					if is_directory {
						continue;
					}
					let entry_name = entry.get_ref().get_name();
					if entry_name.starts_with(&JStr::from("META-INF/versions/")) {
						// skip classes for different java versions
						continue;
					}
					match java_try(|| {
						let readers: JList<JavaClassReader>;
						let prefer_bytes = entry.get_ref().prefer_bytes();
						// Not Java: most entries are neither classes nor zip files, which their first
						// bytes and name tell without unpacking them.
						let first_bytes = if prefer_bytes { entry.get_ref().get_first_bytes(MAX_MAGIC_SIZE as usize) } else { None };
						if first_bytes.is_some_and(|b| !is_class_or_zip(&b, &entry_name)) {
							return Ok(JList::empty_list());
						}
						if prefer_bytes {
							let bytes = entry.get_ref().get_bytes();
							readers = self.load_reader_from_zip_entry(bytes, &entry_name, name)?;
						} else {
							// JAVA: the entry stream is not closed by Java either; dropped here.
							let mut stream = entry.get_ref().get_input_stream();
							readers = self.load_reader(&mut *stream, &entry_name, None, Some(name))?;
						}
						Ok(readers)
					}) {
						Ok(readers) => {
							// JAVA: result.addAll(readers);
							for r in readers.into_iter() {
								result.add(r);
							}
						}
						Err(e) if e.is_instance_of(&EXCEPTION) => {
							let entry_str = entry.get_ref().to_jstring();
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

	/// Java `private int getNextUniqId()`: `return classUniqId++;`.
	fn get_next_uniq_id(&self) -> i32 {
		let id = self.class_uniq_id.get();
		self.class_uniq_id.set(id.wrapping_add(1));
		id
	}
}

/// Java `private static String concatSource(@Nullable String parentFileName, String name)`.
fn concat_source(parent_file_name: Option<&JStr>, name: &JStr) -> JStr {
	let Some(parent_file_name) = parent_file_name else {
		return name.clone();
	};
	// JAVA: parentFileName + ':' + name
	let mut sb = JStrBuilder::new();
	sb.append(parent_file_name);
	sb.append_char(b':' as u16);
	sb.append(name);
	sb.build()
}

/// Java `public static boolean isStartWithBytes(byte[] fileMagic, byte[] expectedBytes)`.
pub fn is_start_with_bytes(file_magic: &[i8], expected_bytes: &[i8]) -> bool {
	let len = expected_bytes.len() as i32;
	if (file_magic.len() as i32) < len {
		return false;
	}
	let mut i: i32 = 0;
	while i < len {
		if file_magic[i as usize] != expected_bytes[i as usize] {
			return false;
		}
		i += 1;
	}
	true
}

/// Not Java: `loadReaderFromZipEntry` finds nothing in an entry for which this is false.
/// `content`: at least the first `MAX_MAGIC_SIZE` bytes of the entry.
fn is_class_or_zip(content: &[i8], name: &JStr) -> bool {
	is_start_with_bytes(content, &JAVA_CLASS_FILE_MAGIC)
		|| name.ends_with(&JStr::from(".class"))
		|| is_start_with_bytes(content, &ZIP_FILE_MAGIC)
		|| is_zip_file_ext(name)
}
