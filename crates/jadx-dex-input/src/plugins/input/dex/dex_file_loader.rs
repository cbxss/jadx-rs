// Ported from jadx-plugins/jadx-dex-input/src/main/java/jadx/plugins/input/dex/DexFileLoader.java

// NOTE (shared-core gap, reported): `jadx_java::java` has no `io` module yet. Like the rest of the
// port (zip_reader.rs, parser_stream.rs, common_file_utils.rs) this file uses
// `jadx_java::java::io::{File, InputStream, FileInputStream, BufferedInputStream,
// ByteArrayOutputStream, Charset, new_string}` with the JDK's shape:
// - `trait InputStream { mark_supported(&self) -> bool; mark(&mut self, i32);
//   reset(&mut self) -> JResult<()>; read_byte_arr(&mut self, &mut [i8]) -> JResult<i32>;
//   close(&mut self) -> JResult<()> }`, held as `Box<dyn InputStream>`;
// - `FileInputStream::new(&File) -> JResult<FileInputStream>` (an `InputStream`);
// - `BufferedInputStream::new(Box<dyn InputStream>) -> BufferedInputStream` (`close` closes the
//   wrapped stream);
// - `ByteArrayOutputStream::new()`, `write_byte_arr_int_int(&[i8], i32, i32)`,
//   `to_byte_array() -> Vec<i8>`;
// - `File::from_path(&Path) -> File` (`Path.toFile()`), `File::get_absolute_path() -> JStr`;
// - `new_string(&[i8], Charset) -> JStr`, `Charset::US_ASCII`.
// `java.nio.file.Path` is `std::path::PathBuf` (as in file_utils.rs).
//
// `LOG` (slf4j) is `tracing`, per PORTING.md (`log.warn` -> `tracing::warn!`).

use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};

use jadx_core::api::plugins::utils::common_file_utils::is_zip_file_ext;
use jadx_core::core::utils::files::file_utils::bytes_to_hex;
use jadx_java::java::exceptions::{java_try, JResult, EXCEPTION};
use jadx_java::java::io::{
	new_string, BufferedInputStream, ByteArrayOutputStream, Charset, File, FileInputStream, InputStream,
};
use jadx_java::java::{JList, JStr};
use jadx_java::java::nio::ByteBuffer;
use jadx_java::shared::Shared;
use jadx_zip::zip::zip_reader::ZipReader;

use crate::plugins::input::dex::dex_input_options::DexInputOptions;
use crate::plugins::input::dex::dex_reader::DexReader;
use crate::plugins::input::dex::sections::dex_consts;
use crate::plugins::input::dex::sections::dex_header_v41::DexHeaderV41;
use crate::plugins::input::dex::utils::dex_check_sum;

/// Java `private static int dexUniqId = 1;`
/// "sharing between all instances (can be used in other plugins) // TODO:"
///
/// GUIDE GAP: PORTING.md maps static mutable state to a `RootNode` field, but this crate's
/// `DexFileLoader` never sees a `RootNode` (it is created by `DexInputPlugin` before any root
/// exists, and Java shares the counter across all loaders/plugins). Kept as a process-wide static.
static DEX_UNIQ_ID: AtomicI32 = AtomicI32::new(1);

/// Java `public class DexFileLoader`.
///
/// Fields (OWNERSHIP.tsv):
/// - `options: DexInputOptions` (final). `DexInputPlugin` passes its own `options` object, which
///   it also registers with the plugin context (`context.registerOptions(options)`), and option
///   values are applied to that object later; the loader relies on the aliasing, so it is a
///   `Shared<DexInputOptions>` handle (PORTING.md: caller-supplied object stored by reference).
/// - `zipReader: ZipReader` (non-final, initialized to `new ZipReader()`). `setZipReader` stores the
///   caller's reader by reference (`context.getZipReader()` is shared), so it is a `Shared<ZipReader>`.
pub struct DexFileLoader {
	options: Shared<DexInputOptions>,
	zip_reader: Shared<ZipReader>,
}

impl DexFileLoader {
	/// Java `public DexFileLoader(DexInputOptions options)`.
	pub fn new(options: Shared<DexInputOptions>) -> DexFileLoader {
		DexFileLoader { options, zip_reader: Shared::new(ZipReader::new()) }
	}

	/// Java `public void setZipReader(ZipReader zipReader)`.
	pub fn set_zip_reader(&mut self, zip_reader: Shared<ZipReader>) {
		self.zip_reader = zip_reader;
	}

	/// Java `public List<DexReader> collectDexFiles(List<Path> pathsList)`.
	pub fn collect_dex_files(&self, paths_list: &[PathBuf]) -> JList<DexReader> {
		// JAVA: pathsList.stream().map(Path::toFile).map(this::loadDexFromFile)
		//   .filter(list -> !list.isEmpty()).flatMap(Collection::stream)
		//   .peek(dr -> LOG.debug("Loading dex: {}", dr)).collect(Collectors.toList());
		// Streams are lazy: each element goes through the whole pipeline before the next path.
		let mut result: Vec<DexReader> = Vec::new();
		for path in paths_list {
			let file = File::from_path(path);
			let list = self.load_dex_from_file(&file);
			if list.is_empty() {
				continue;
			}
			for dr in list.into_iter() {
				tracing::debug!("Loading dex: {}", dr.to_jstring());
				result.push(dr);
			}
		}
		JList::from(result)
	}

	/// Java `private List<DexReader> loadDexFromFile(File file)`.
	fn load_dex_from_file(&self, file: &File) -> JList<DexReader> {
		// JAVA: try (InputStream inputStream = new FileInputStream(file)) {
		//   return load(file, inputStream, file.getAbsolutePath());
		// } catch (Exception e) { ... }
		// `load` takes ownership of the stream and always closes it (its own try-with-resources
		// closes the same stream or the BufferedInputStream wrapping it); Java's second close of a
		// FileInputStream is a no-op, so the outer close is not repeated here.
		match java_try(|| {
			let input_stream: Box<dyn InputStream> = Box::new(FileInputStream::new(file)?);
			self.load(Some(file), input_stream, &file.get_absolute_path())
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

	/// Java `private List<DexReader> load(@Nullable File file, InputStream inputStream, String fileName)
	/// throws IOException`.
	fn load(&self, file: Option<&File>, input_stream: Box<dyn InputStream>, file_name: &JStr) -> JResult<JList<DexReader>> {
		// JAVA: try (InputStream in = inputStream.markSupported() ? inputStream : new BufferedInputStream(inputStream))
		let mut in_: Box<dyn InputStream> = if input_stream.mark_supported() {
			input_stream
		} else {
			Box::new(BufferedInputStream::new(input_stream))
		};
		let body = java_try(|| {
			let mut magic: Vec<i8> = vec![0; dex_consts::MAX_MAGIC_SIZE as usize];
			in_.mark(magic.len() as i32);
			if in_.read_byte_arr(&mut magic)? != magic.len() as i32 {
				return Ok(JList::empty_list());
			}
			if is_start_with_bytes(&magic, &dex_consts::DEX_FILE_MAGIC) {
				in_.reset()?;
				let content = read_all_bytes(&mut *in_)?;
				return Ok(self.load_dex_readers(file_name, &content));
			}
			if file_name.ends_with(&JStr::from(".dex")) {
				// report invalid magic in '.dex' file
				let hex = bytes_to_hex(&magic);
				let str = new_string(&magic, Charset::US_ASCII);
				tracing::warn!("Invalid DEX magic: 0x{}(\"{}\") in file: {}", hex, str, file_name);
			}
			if let Some(file) = file {
				// allow only top level zip files
				if is_start_with_bytes(&magic, &dex_consts::ZIP_FILE_MAGIC) || is_zip_file_ext(file_name) {
					return Ok(self.collect_dex_from_zip(file));
				}
			}
			Ok(JList::empty_list())
		});
		// try-with-resources: close always runs; a close failure after a body failure is suppressed
		// (Java `addSuppressed`), so the body's exception wins.
		let close_result = java_try(|| in_.close());
		match body {
			Ok(v) => close_result.map(|()| v),
			Err(e) => Err(e),
		}
	}

	/// Java `private List<DexReader> loadFromZipEntry(byte[] content, String fileName)`.
	fn load_from_zip_entry(&self, content: &[i8], file_name: &JStr) -> JList<DexReader> {
		if is_dex(content, file_name) {
			return self.load_dex_readers(file_name, content);
		}
		JList::empty_list()
	}

	/// Not Java (PORTING.md §33 E1): `loadFromZipEntry` over a buffer view of the entry
	/// (`content` = the view's bytes); every reader shares the view.
	fn load_from_zip_entry_view(&self, view: ByteBuffer, file_name: &JStr) -> JList<DexReader> {
		let content = view.window();
		if !is_dex(content, file_name) {
			return JList::empty_list();
		}
		// Same steps as `load_dex_readers` / `load_single_dex`, reading `content` from the view.
		let load_one = |offset: i32| -> DexReader {
			let verify_checksum = self.options.get().is_verify_checksum();
			if verify_checksum {
				dex_check_sum::verify(file_name, content, offset);
			}
			let uniq_id = get_next_uniq_id();
			DexReader::new_from_buffer(uniq_id, file_name.clone(), view.duplicate(), offset)
		};
		if let Some(dex_header_v41) = DexHeaderV41::read_if_present(content) {
			let offsets = DexHeaderV41::read_sub_dex_offsets(content, &dex_header_v41);
			let readers: Vec<DexReader> = offsets.iter().map(|&offset| load_one(offset)).collect();
			return JList::from(readers);
		}
		JList::singleton_list(load_one(0))
	}

	/// Java `public List<DexReader> loadDexReaders(String fileName, byte[] content)`.
	pub fn load_dex_readers(&self, file_name: &JStr, content: &[i8]) -> JList<DexReader> {
		let dex_header_v41 = DexHeaderV41::read_if_present(content);
		if let Some(dex_header_v41) = dex_header_v41 {
			let offsets = DexHeaderV41::read_sub_dex_offsets(content, &dex_header_v41);
			let readers: Vec<DexReader> =
				offsets.iter().map(|&offset| self.load_single_dex(file_name, content, offset)).collect();
			return JList::from(readers);
		}
		let dex_reader = self.load_single_dex(file_name, content, 0);
		JList::singleton_list(dex_reader)
	}

	/// Java `private DexReader loadSingleDex(String fileName, byte[] content, int offset)`.
	fn load_single_dex(&self, file_name: &JStr, content: &[i8], offset: i32) -> DexReader {
		// Guard dropped at end of statement.
		let verify_checksum = self.options.get().is_verify_checksum();
		if verify_checksum {
			dex_check_sum::verify(file_name, content, offset);
		}
		// JAVA: new DexReader(getNextUniqId(), fileName, content, offset)
		// Java shares one `content` array between all sub-DEX readers; each Rust `DexReader` owns
		// its buffer, so it gets a copy (contents are never mutated). `DexReader::new` (already
		// ported) takes `Vec<u8>`; the bytes are reinterpreted, not converted.
		let uniq_id = get_next_uniq_id();
		let bytes: Vec<u8> = content.iter().map(|&b| b as u8).collect();
		DexReader::new(uniq_id, file_name.clone(), bytes, offset)
	}

	/// Since DEX v41, several sub DEX structures can be stored inside container of a single DEX file
	/// Use [`DexFileLoader::load_dex_readers`] instead.
	///
	/// Java `@Deprecated public DexReader loadDexReader(String fileName, byte[] content)`.
	#[deprecated]
	pub fn load_dex_reader(&self, file_name: &JStr, content: &[i8]) -> DexReader {
		self.load_single_dex(file_name, content, 0)
	}

	/// Java `private List<DexReader> collectDexFromZip(File file)`.
	fn collect_dex_from_zip(&self, file: &File) -> JList<DexReader> {
		let mut result: JList<DexReader> = JList::new();
		match java_try(|| {
			// JAVA: try (ZipContent zip = zipReader.open(file)) { ... }
			let mut zip = self.zip_reader.get_ref().open(file)?;
			let body = java_try(|| {
				for entry in zip.get_entries() {
					// Guard dropped at end of statement.
					let is_directory = entry.get().is_directory();
					if is_directory {
						continue;
					}
					match java_try(|| {
						let readers: JList<DexReader>;
						let prefer_bytes = entry.get().prefer_bytes();
						// PORTING.md §33 E1: an uncompressed entry of a mapped APK is read in place
						// (same bytes as `getBytes`, without the heap copy).
						let view = if prefer_bytes { entry.get().get_stored_view() } else { None };
						// Not Java: most entries are not dex files, which their first bytes and name tell
						// without unpacking them.
						let first_bytes =
							if prefer_bytes && view.is_none() { entry.get().get_first_bytes(dex_consts::DEX_FILE_MAGIC.len()) } else { None };
						if let Some(first_bytes) = first_bytes {
							if !is_dex(&first_bytes, &entry.get().get_name()) {
								return Ok(JList::empty_list());
							}
						}
						if let Some(view) = view {
							let name = entry.get().get_name();
							readers = self.load_from_zip_entry_view(view, &name);
						} else if prefer_bytes {
							let bytes = entry.get().get_bytes();
							let name = entry.get().get_name();
							readers = self.load_from_zip_entry(&bytes, &name);
						} else {
							let stream = entry.get().get_input_stream();
							let name = entry.get().get_name();
							readers = self.load(None, stream, &name)?;
						}
						Ok(readers)
					}) {
						Ok(readers) => {
							if !readers.is_empty() {
								// JAVA: result.addAll(readers);
								for r in readers.into_iter() {
									result.add(r);
								}
							}
						}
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
				tracing::error!(error = %e, "Failed to process zip file: {}", file.get_absolute_path());
			}
			Err(e) => {
				let _: JResult<()> = e.rethrow();
				unreachable!("non-Exception throwable is unchecked and unwinds in rethrow")
			}
		}
		result
	}
}

/// Java `private static boolean isStartWithBytes(byte[] fileMagic, byte[] expectedBytes)`.
fn is_start_with_bytes(file_magic: &[i8], expected_bytes: &[i8]) -> bool {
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

/// Java `private static byte[] readAllBytes(InputStream in) throws IOException`.
fn read_all_bytes(in_: &mut dyn InputStream) -> JResult<Vec<i8>> {
	let mut buf = ByteArrayOutputStream::new();
	let mut data: Vec<i8> = vec![0; 8192];
	loop {
		let read = in_.read_byte_arr(&mut data)?;
		if read == -1 {
			break;
		}
		buf.write_byte_arr_int_int(&data, 0, read);
	}
	Ok(buf.to_byte_array())
}

/// Not Java: the check of `loadFromZipEntry`. `content`: at least the first bytes of the entry.
fn is_dex(content: &[i8], file_name: &JStr) -> bool {
	is_start_with_bytes(content, &dex_consts::DEX_FILE_MAGIC) || file_name.ends_with(&JStr::from(".dex"))
}

/// Java `private static synchronized int getNextUniqId()`.
fn get_next_uniq_id() -> i32 {
	// JAVA: synchronized(DexFileLoader.class)
	let mut id = DEX_UNIQ_ID.load(Ordering::Relaxed);
	id = id.wrapping_add(1);
	if id >= 0xFFFF {
		id = 1;
	}
	DEX_UNIQ_ID.store(id, Ordering::Relaxed);
	id
}

/// Java `private static synchronized void resetDexUniqId()` (unused in Java too).
#[allow(dead_code)]
fn reset_dex_uniq_id() {
	// JAVA: synchronized(DexFileLoader.class)
	DEX_UNIQ_ID.store(1, Ordering::Relaxed);
}
