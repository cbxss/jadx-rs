// Ported from jadx-core/src/main/java/jadx/core/utils/files/FileUtils.java

// JDK operations go through the shared core (`crate::java::io`, `crate::java::nio::{file, files}`,
// `crate::java::security`). Each JDK operation stays isolated in one private function at the end of
// this file (section "JDK operations"), so the ported control flow, catch arms and messages stay in
// place. Signatures keep the Java shapes: `java.io.File` -> `crate::java::io::File`, streams ->
// `&mut dyn InputStream` / `&mut dyn OutputStream`, `java.nio.file.Path` -> `PathBuf` / `&Path`
// (as in `IJadxFiles`), `byte[]` -> `[i8]`.
// The shared core has no `java.util.jar` (JarOutputStream / JarEntry), so `addFileToJar` stays a
// `todo!`.
// JAVA: try-with-resources attaches a close() failure after a body failure via `addSuppressed`;
// `JavaThrowable` has no suppressed list (guide gap).

use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use crate::core::utils::exceptions::jadx_runtime_exception::{self, JADX_RUNTIME_EXCEPTION};
use crate::core::utils::list_utils;
use crate::java::exceptions::{java_try, throw, JResult, EXCEPTION, IO_EXCEPTION};
use crate::java::io::{
	get_bytes, new_string, ByteArrayOutputStream, Charset, Closeable, DataOutputStream, File, FileInputStream,
	InputStream, OutputStream,
};
use crate::java::nio::file::{FileVisitResult, FileVisitor, JPath, FILE_ALREADY_EXISTS_EXCEPTION, NO_SUCH_FILE_EXCEPTION};
use crate::java::nio::files;
use crate::java::security::MessageDigest;
use crate::java::{JList, JStr, JavaThrowable};

// JAVA: `private static final Logger LOG = LoggerFactory.getLogger(FileUtils.class);`
// -> `tracing` macros.

/// Java `public static final int READ_BUFFER_SIZE = 8 * 1024;`
pub const READ_BUFFER_SIZE: i32 = 8 * 1024;
/// Java `private static final int MAX_FILENAME_LENGTH = 128;`
const MAX_FILENAME_LENGTH: i32 = 128;
/// Java `private static final int MAX_UNIQUE_ID_LENGTH = 3;`
const MAX_UNIQUE_ID_LENGTH: i32 = 3;

/// Java `public static final String JADX_TMP_INSTANCE_PREFIX = "jadx-instance-";`
pub static JADX_TMP_INSTANCE_PREFIX: LazyLock<JStr> = LazyLock::new(|| JStr::from("jadx-instance-"));
/// Java `public static final String JADX_TMP_PREFIX = "jadx-tmp-";`
pub static JADX_TMP_PREFIX: LazyLock<JStr> = LazyLock::new(|| JStr::from("jadx-tmp-"));

/// Java `private static Path tempRootDir = createTempRootDir();`
///
/// JAVA: process-wide static mutable state. Its callers (`JadxDecompiler`, the deprecated temp-file
/// helpers) have no `RootNode` at hand, so it stays a process static (guide gap: the rule "static
/// mutable state -> field on RootNode" does not fit here). Java runs `createTempRootDir()` at class
/// init (first use of any FileUtils member, a failure being ExceptionInInitializerError and later
/// NoClassDefFoundError); here it runs at the first access of this static and a failure panics with
/// the JadxRuntimeException and poisons the LazyLock (guide gap / DIVERGENCES.md candidate).
static TEMP_ROOT_DIR: LazyLock<Mutex<PathBuf>> = LazyLock::new(|| Mutex::new(create_temp_root_dir()));

fn temp_root_dir() -> PathBuf {
	TEMP_ROOT_DIR.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

// JAVA: `private FileUtils() {}` — utility class, no instances.

/// Java `public static synchronized Path updateTempRootDir(Path newTempRootDir)`
pub fn update_temp_root_dir(new_temp_root_dir: &Path) -> PathBuf {
	// JAVA: synchronized(FileUtils.class)
	// JAVA: class init (tempRootDir = createTempRootDir()) runs before the method body, outside the
	// try below, so an init failure is not wrapped as "Failed to update temp root directory".
	LazyLock::force(&TEMP_ROOT_DIR);
	match java_try(|| {
		make_dirs_path(Some(new_temp_root_dir));
		let dir = files_create_temp_directory_in(new_temp_root_dir, &JADX_TMP_INSTANCE_PREFIX)?;
		*TEMP_ROOT_DIR.lock().unwrap_or_else(|e| e.into_inner()) = dir.clone();
		delete_on_exit(&dir);
		Ok(dir)
	}) {
		Ok(dir) => dir,
		Err(e) if e.is_instance_of(&EXCEPTION) => throw(jadx_runtime_exception::new_string_throwable(
			Some(JStr::from("Failed to update temp root directory")),
			Some(e),
		)),
		Err(e) => e.rethrow::<PathBuf>().unwrap_or_else(|e| throw(e)),
	}
}

/// Java `private static Path createTempRootDir()`
fn create_temp_root_dir() -> PathBuf {
	match java_try(|| {
		let dir = files_create_temp_directory(&JADX_TMP_INSTANCE_PREFIX)?;
		delete_on_exit(&dir);
		Ok(dir)
	}) {
		Ok(dir) => dir,
		Err(e) if e.is_instance_of(&EXCEPTION) => throw(jadx_runtime_exception::new_string_throwable(
			Some(JStr::from("Failed to create temp root directory")),
			Some(e),
		)),
		Err(e) => e.rethrow::<PathBuf>().unwrap_or_else(|e| throw(e)),
	}
}

/// Java `public static List<Path> listFiles(Path dir)`
pub fn list_files_path(dir: &Path) -> JList<PathBuf> {
	// try (Stream<Path> files = Files.list(dir)) { .. } catch (IOException e) { .. }
	// An error while iterating is an unchecked UncheckedIOException (not an IOException): it skips
	// the IOException arm and keeps unwinding, as in Java.
	match java_try(|| {
		let files = files_list(dir)?;
		let mut list: JList<PathBuf> = JList::new();
		for p in files {
			list.add(p?);
		}
		Ok(list)
	}) {
		Ok(list) => list,
		Err(e) if e.is_instance_of(&IO_EXCEPTION) => throw(jadx_runtime_exception::new_string_throwable(
			Some(JStr::from("Failed to list files in directory: ").concat(&path_to_jstr(dir))),
			Some(e),
		)),
		Err(e) => e.rethrow::<JList<PathBuf>>().unwrap_or_else(|e| throw(e)),
	}
}

/// Java `public static List<Path> listFiles(Path dir, Predicate<? super Path> filter)`
pub fn list_files_path_predicate(dir: &Path, mut filter: impl FnMut(&Path) -> bool) -> JList<PathBuf> {
	// try (Stream<Path> files = Files.list(dir)) { .. } catch (IOException e) { .. }
	match java_try(|| {
		let files = files_list(dir)?;
		let mut list: JList<PathBuf> = JList::new();
		for p in files {
			let p = p?;
			if filter(&p) {
				list.add(p);
			}
		}
		Ok(list)
	}) {
		Ok(list) => list,
		Err(e) if e.is_instance_of(&IO_EXCEPTION) => throw(jadx_runtime_exception::new_string_throwable(
			Some(JStr::from("Failed to list files in directory: ").concat(&path_to_jstr(dir))),
			Some(e),
		)),
		Err(e) => e.rethrow::<JList<PathBuf>>().unwrap_or_else(|e| throw(e)),
	}
}

/// Java `public static List<Path> expandDirs(List<Path> paths)`
pub fn expand_dirs(paths: &[PathBuf]) -> JList<PathBuf> {
	let mut files: JList<PathBuf> = JList::with_capacity(paths.len());
	for path in paths {
		if files_is_directory(path) {
			expand_dir(path, &mut files);
		} else {
			files.add(path.clone());
		}
	}
	files
}

/// Java `private static void expandDir(Path dir, List<Path> files)`
fn expand_dir(dir: &Path, files: &mut JList<PathBuf>) {
	// try (Stream<Path> walk = Files.walk(dir, FileVisitOption.FOLLOW_LINKS)) { .. }
	// catch (Exception e) { .. } — a mid-walk error stops the walk; files added before it stay.
	let r = java_try(|| {
		let walk = files_walk_follow_links(dir)?;
		for p in walk {
			let p = p?;
			if files_is_regular_file(&p) {
				files.add(p);
			}
		}
		Ok(())
	});
	match r {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			tracing::error!(error = %e, "Failed to list files in directory: {}", path_to_jstr(dir));
		}
		Err(e) => e.rethrow::<()>().unwrap_or_else(|e| throw(e)),
	}
}

/// Java `public static void addFileToJar(JarOutputStream jar, File source, String entryName) throws IOException`
///
/// JAVA: the shared core has no `java.util.jar.JarOutputStream` (nor `ZipOutputStream`), so `jar`
/// is typed by its `OutputStream` supertype until `crate::java::util::jar::JarOutputStream` exists
/// (needed for `putNextEntry`/`closeEntry`).
pub fn add_file_to_jar(jar: &mut dyn OutputStream, source: &File, entry_name: &JStr) -> JResult<()> {
	todo!(
		"FileUtils.java:119: needs crate::java::io::{{BufferedInputStream, FileInputStream}} and \
		 crate::java::util::jar::{{JarEntry, JarOutputStream}}: try (in = new BufferedInputStream(new \
		 FileInputStream(source))) {{ entry = new JarEntry(entryName); entry.setTime(source.lastModified()); \
		 jar.putNextEntry(entry); copyStream(in, jar); jar.closeEntry(); }} (in closed always)"
	)
}

/// Java `public static void makeDirsForFile(Path path)`
pub fn make_dirs_for_file_path(path: &Path) {
	// JAVA: `path != null` always true — no Java caller passes null (PORTING.md resolved question 3)
	// JAVA: `getParent()` returns null for a root path -> NPE in `toFile()`.
	let parent = path_get_parent(&path_to_absolute_path(path)).expect("NPE: Path.getParent() returned null");
	make_dirs_file(Some(&path_to_file(&parent)));
}

/// Java `public static void makeDirsForFile(File file)`
pub fn make_dirs_for_file_file(file: &File) {
	// JAVA: `file != null` always true — no Java caller passes null (PORTING.md resolved question 3)
	make_dirs_file(file_get_parent_file(file).as_ref());
}

// JAVA: `private static final Object MKDIR_SYNC = new Object();` — lock object, single-threaded port.

/// Java `public static void makeDirs(@Nullable File dir)`
pub fn make_dirs_file(dir: Option<&File>) {
	if let Some(dir) = dir {
		// JAVA: synchronized(MKDIR_SYNC)
		if !file_mkdirs(dir) && !file_is_directory(dir) {
			crate::jthrow!(JADX_RUNTIME_EXCEPTION, "Can't create directory {}", file_to_jstring(dir));
		}
	}
}

/// Java `public static void makeDirs(@Nullable Path dir)`
pub fn make_dirs_path(dir: Option<&Path>) {
	if let Some(dir) = dir {
		make_dirs_file(Some(&path_to_file(dir)));
	}
}

/// Java `public static void deleteFileIfExists(Path filePath) throws IOException`
pub fn delete_file_if_exists(file_path: &Path) -> JResult<()> {
	files_delete_if_exists(file_path)?;
	Ok(())
}

/// Java `public static boolean deleteDir(File dir)`
pub fn delete_dir_file(dir: &File) -> bool {
	delete_dir_path(&file_to_path(dir));
	true
}

/// Java `public static void deleteDir(Path dir)`
pub fn delete_dir_path(dir: &Path) {
	delete_dir_path_boolean(dir, false);
}

/// Java `public static void deleteDirIfExists(Path dir)`
pub fn delete_dir_if_exists(dir: &Path) {
	if files_exists(dir) {
		match java_try(|| {
			delete_dir_path(dir);
			Ok(())
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				tracing::error!(error = %e, "Failed to delete dir: {}", path_to_jstr(&path_to_absolute_path(dir)));
			}
			Err(e) => e.rethrow::<()>().unwrap_or_else(|e| throw(e)),
		}
	}
}

/// Anonymous `SimpleFileVisitor<Path>` in `deleteDir(Path, boolean)`.
///
/// Overrides `visitFile` and `postVisitDirectory`; the inherited `SimpleFileVisitor` defaults are
/// `preVisitDirectory` -> CONTINUE and `visitFileFailed` -> rethrow the IOException.
struct DeleteDirVisitor<'a> {
	files: &'a mut JList<PathBuf>,
	directories: &'a mut JList<PathBuf>,
}

impl FileVisitor for DeleteDirVisitor<'_> {
	/// Java `public FileVisitResult visitFile(Path file, BasicFileAttributes attrs)` -> CONTINUE.
	fn visit_file(&mut self, file: &Path) -> JResult<FileVisitResult> {
		self.files.add(file.to_path_buf());
		Ok(FileVisitResult::CONTINUE)
	}

	/// Java `public FileVisitResult postVisitDirectory(Path directory, IOException exc)` -> CONTINUE.
	fn post_visit_directory(&mut self, directory: &Path, _exc: Option<JavaThrowable>) -> JResult<FileVisitResult> {
		self.directories.add(directory.to_path_buf());
		Ok(FileVisitResult::CONTINUE)
	}

	// `SimpleFileVisitor` defaults kept from the trait: `preVisitDirectory` -> CONTINUE,
	// `visitFileFailed` -> `throw exc`.
}

/// Java `private static void deleteDir(Path dir, boolean keepRootDir)`
fn delete_dir_path_boolean(dir: &Path, keep_root_dir: bool) {
	let r = java_try(|| {
		let mut files: JList<PathBuf> = JList::new();
		let mut directories: JList<PathBuf> = JList::new();
		files_walk_file_tree(dir, &mut DeleteDirVisitor { files: &mut files, directories: &mut directories })?;
		// delete files in parallel
		// JAVA: `files.parallelStream().forEach(..)` — run sequentially (single-threaded port)
		if !files.is_empty() {
			for path in files.iter() {
				match java_try(|| files_delete(path)) {
					Ok(()) => {}
					Err(e) if e.is_instance_of(&EXCEPTION) => {
						tracing::warn!(error = %e, "Failed to delete file {}", path_to_jstr(&path_to_absolute_path(path)));
					}
					Err(e) => e.rethrow::<()>().unwrap_or_else(|e| throw(e)),
				}
			}
		}
		// after all files are deleted, remove empty directories
		if keep_root_dir {
			// root dir always last
			list_utils::remove_last(&mut directories);
		}
		for directory in directories.iter() {
			match java_try(|| files_delete(directory)) {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&IO_EXCEPTION) => {
					tracing::warn!(
						error = %e,
						"Failed to delete directory {}",
						path_to_jstr(&path_to_absolute_path(directory))
					);
				}
				Err(e) => e.rethrow::<()>()?,
			}
		}
		Ok(())
	});
	match r {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => throw(jadx_runtime_exception::new_string_throwable(
			Some(JStr::from("Failed to delete directory ").concat(&path_to_jstr(dir))),
			Some(e),
		)),
		Err(e) => e.rethrow::<()>().unwrap_or_else(|e| throw(e)),
	}
}

/// Java `public static void clearTempRootDir()`
pub fn clear_temp_root_dir() {
	let temp_root_dir = temp_root_dir();
	if files_is_directory(&temp_root_dir) {
		clear_dir(&temp_root_dir);
	}
}

/// Java `public static void clearDir(Path clearDir)`
pub fn clear_dir(clear_dir: &Path) {
	match java_try(|| {
		delete_dir_path_boolean(clear_dir, true);
		Ok(())
	}) {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => throw(jadx_runtime_exception::new_string_throwable(
			Some(JStr::from("Failed to clear directory ").concat(&path_to_jstr(clear_dir))),
			Some(e),
		)),
		Err(e) => e.rethrow::<()>().unwrap_or_else(|e| throw(e)),
	}
}

/// Java `@Deprecated public static Path createTempDir(String prefix)`
///
/// Deprecated.
/// Migrate to `IJadxFilesGetter` from jadx args to get temp dir
#[deprecated]
pub fn create_temp_dir(prefix: &JStr) -> PathBuf {
	match java_try(|| {
		let dir = files_create_temp_directory_in(&temp_root_dir(), prefix)?;
		delete_on_exit(&dir);
		Ok(dir)
	}) {
		Ok(dir) => dir,
		Err(e) if e.is_instance_of(&EXCEPTION) => throw(jadx_runtime_exception::new_string_throwable(
			Some(JStr::from("Failed to create temp directory with suffix: ").concat(prefix)),
			Some(e),
		)),
		Err(e) => e.rethrow::<PathBuf>().unwrap_or_else(|e| throw(e)),
	}
}

/// Java `@Deprecated public static Path createTempFile(String suffix)`
///
/// Deprecated.
/// Migrate to `IJadxFilesGetter` from jadx args to get temp dir
#[deprecated]
pub fn create_temp_file(suffix: &JStr) -> PathBuf {
	match java_try(|| {
		let path = files_create_temp_file_in(&temp_root_dir(), &JADX_TMP_PREFIX, suffix)?;
		delete_on_exit(&path);
		Ok(path)
	}) {
		Ok(path) => path,
		Err(e) if e.is_instance_of(&EXCEPTION) => throw(jadx_runtime_exception::new_string_throwable(
			Some(JStr::from("Failed to create temp file with suffix: ").concat(suffix)),
			Some(e),
		)),
		Err(e) => e.rethrow::<PathBuf>().unwrap_or_else(|e| throw(e)),
	}
}

/// Java `@Deprecated public static Path createTempFileNoDelete(String suffix)`
///
/// Deprecated.
/// Prefer `IJadxFilesGetter` from jadx args to get temp dir
#[deprecated]
pub fn create_temp_file_no_delete(suffix: &JStr) -> PathBuf {
	match java_try(|| {
		let dir = files_create_temp_directory(&JStr::from("jadx-persist"))?;
		files_create_temp_file_in(&dir, &JStr::from("jadx-"), suffix)
	}) {
		Ok(path) => path,
		Err(e) if e.is_instance_of(&EXCEPTION) => throw(jadx_runtime_exception::new_string_throwable(
			Some(JStr::from("Failed to create temp file with suffix: ").concat(suffix)),
			Some(e),
		)),
		Err(e) => e.rethrow::<PathBuf>().unwrap_or_else(|e| throw(e)),
	}
}

/// Java `@Deprecated public static Path createTempFileNonPrefixed(String fileName)`
///
/// Deprecated.
/// Migrate to `IJadxFilesGetter` from jadx args to get temp dir
#[deprecated]
pub fn create_temp_file_non_prefixed(file_name: &JStr) -> PathBuf {
	match java_try(|| {
		let path = files_create_file(&path_resolve(&temp_root_dir(), file_name))?;
		delete_on_exit(&path);
		Ok(path)
	}) {
		Ok(path) => path,
		Err(e) if e.is_instance_of(&EXCEPTION) => throw(jadx_runtime_exception::new_string_throwable(
			Some(JStr::from("Failed to create non-prefixed temp file: ").concat(file_name)),
			Some(e),
		)),
		Err(e) => e.rethrow::<PathBuf>().unwrap_or_else(|e| throw(e)),
	}
}

/// Java `public static void copyStream(InputStream input, OutputStream output) throws IOException`
pub fn copy_stream(input: &mut dyn InputStream, output: &mut dyn OutputStream) -> JResult<()> {
	let mut buffer: Vec<i8> = vec![0i8; READ_BUFFER_SIZE as usize];
	loop {
		let count = input.read_byte_arr(&mut buffer)?;
		if count == -1 {
			break;
		}
		output.write_byte_arr_int_int(&buffer, 0, count)?;
	}
	Ok(())
}

/// Java `public static byte[] streamToByteArray(InputStream input) throws IOException`
pub fn stream_to_byte_array(input: &mut dyn InputStream) -> JResult<Vec<i8>> {
	input.read_all_bytes()
}

/// Java `public static String streamToString(InputStream input) throws IOException`
pub fn stream_to_string(input: &mut dyn InputStream) -> JResult<JStr> {
	let bytes = stream_to_byte_array(input)?;
	Ok(new_string(&bytes, Charset::UTF_8))
}

/// Java `public static void close(Closeable c)`
pub fn close(c: Option<&mut dyn Closeable>) {
	let c = match c {
		None => return,
		Some(c) => c,
	};
	match c.close() {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&IO_EXCEPTION) => {
			// JAVA: `c` logs Object.toString (class@identityHash for most streams: nondeterministic,
			// DIVERGENCES.md "identity hash")
			tracing::error!(error = %e, "Close exception for {}", c.to_jstring());
		}
		Err(e) => e.rethrow::<()>().unwrap_or_else(|e| throw(e)),
	}
}

/// Java `public static void writeFile(Path file, String data) throws IOException`
pub fn write_file_path_string(file: &Path, data: &JStr) -> JResult<()> {
	make_dirs_for_file_path(file);
	// JAVA: Files.writeString(file, data, UTF_8, WRITE, CREATE, TRUNCATE_EXISTING)
	files::write_string(file, data)
}

/// Java `public static void writeFile(Path file, byte[] data) throws IOException`
pub fn write_file_path_byte_arr(file: &Path, data: &[i8]) -> JResult<()> {
	make_dirs_for_file_path(file);
	// JAVA: Files.write(file, data, WRITE, CREATE, TRUNCATE_EXISTING)
	files::write(file, data)
}

/// Java `public static void writeFile(Path file, InputStream is) throws IOException`
pub fn write_file_path_input_stream(file: &Path, is: &mut dyn InputStream) -> JResult<()> {
	make_dirs_for_file_path(file);
	// JAVA: Files.copy(is, file, StandardCopyOption.REPLACE_EXISTING)
	files::copy(&mut |b: &mut [i8]| is.read_byte_arr(b), file, true)?;
	Ok(())
}

/// Java `public static String readFile(Path textFile) throws IOException`
pub fn read_file(text_file: &Path) -> JResult<JStr> {
	files::read_string(text_file)
}

/// Java `public static boolean renameFile(Path sourcePath, Path targetPath)`
pub fn rename_file(source_path: &Path, target_path: &Path) -> bool {
	match java_try(|| files::move_(source_path, target_path, true)) {
		Ok(_) => return true,
		Err(e) if e.is_instance_of(&NO_SUCH_FILE_EXCEPTION) => {
			tracing::error!(error = %e, "File to rename not found {}", path_to_jstr(source_path));
		}
		Err(e) if e.is_instance_of(&FILE_ALREADY_EXISTS_EXCEPTION) => {
			tracing::error!(error = %e, "File with that name already exists {}", path_to_jstr(target_path));
		}
		Err(e) if e.is_instance_of(&IO_EXCEPTION) => {
			let msg = e.get_message().map(|m| m.to_string()).unwrap_or_else(|| "null".to_string());
			tracing::error!(error = %e, "Error renaming file {}", msg);
		}
		Err(e) => e.rethrow::<()>().unwrap_or_else(|e| throw(e)),
	}
	false
}

/// Java `@NotNull public static File prepareFile(File file)`
pub fn prepare_file(file: &File) -> File {
	let save_file = cut_file_name(file);
	make_dirs_for_file_file(&save_file);
	save_file
}

/// Java `public static File cutFileName(File file)`
pub fn cut_file_name(file: &File) -> File {
	let mut name: JStr = file_get_name(file);
	if name.len_utf16() as i32 <= MAX_FILENAME_LENGTH {
		// JAVA: returns the same (immutable) File object
		return file.clone();
	}

	let mut unique_id = JStr::from(name.java_hash().to_string());
	if unique_id.len_utf16() as i32 > MAX_UNIQUE_ID_LENGTH {
		unique_id = unique_id.substring(0, MAX_UNIQUE_ID_LENGTH);
	}
	let dot_index = name.index_of_char(b'.' as u16);
	let length_of_suffix = (name.len_utf16() as i32).wrapping_sub(dot_index);
	let cut_at = MAX_FILENAME_LENGTH
		.wrapping_sub(length_of_suffix)
		.wrapping_sub(unique_id.len_utf16() as i32)
		.wrapping_sub(1);
	if cut_at <= 0 {
		name = name.substring(0, MAX_FILENAME_LENGTH - 1);
	} else {
		name = name.substring(0, cut_at).concat(&unique_id).concat(&name.substring_from(dot_index));
	}
	file_new_file_string(file_get_parent_file(file).as_ref(), &name)
}

/// Java `private static final byte[] HEX_ARRAY = "0123456789abcdef".getBytes(StandardCharsets.US_ASCII);`
const HEX_ARRAY: &[u8; 16] = b"0123456789abcdef";

/// Java `public static String bytesToHex(byte[] bytes)`
pub fn bytes_to_hex(bytes: &[i8]) -> JStr {
	// JAVA: `bytes == null` unreachable — no Java caller passes null (PORTING.md resolved question 3)
	if bytes.is_empty() {
		return JStr::from("");
	}
	let mut hex_chars: Vec<u16> = vec![0u16; bytes.len() * 2];
	for j in 0..bytes.len() {
		let v = (bytes[j] as i32) & 0xFF;
		hex_chars[j * 2] = HEX_ARRAY[(v as u32 >> 4) as usize] as u16;
		hex_chars[j * 2 + 1] = HEX_ARRAY[(v & 0x0F) as usize] as u16;
	}
	// JAVA: `new String(hexChars, UTF_8)` — all bytes are ASCII
	JStr::from_utf16(&hex_chars)
}

/// Java `public static String byteToHex(int value)`
///
/// Zero padded hex string for first byte
pub fn byte_to_hex(value: i32) -> JStr {
	let v = value & 0xFF;
	let hex_chars: [u16; 2] = [HEX_ARRAY[(v as u32 >> 4) as usize] as u16, HEX_ARRAY[(v & 0x0F) as usize] as u16];
	JStr::from_utf16(&hex_chars)
}

/// Java `public static String intToHex(int value)`
///
/// Zero padded hex string for int value
pub fn int_to_hex(value: i32) -> JStr {
	let mut hex_chars: [u16; 8] = [0u16; 8];
	let mut v = value;
	let mut i: i32 = 7;
	while i >= 0 {
		hex_chars[i as usize] = HEX_ARRAY[(v & 0x0F) as usize] as u16;
		v = ((v as u32) >> 4) as i32;
		i -= 1;
	}
	JStr::from_utf16(&hex_chars)
}

/// Java `private static final byte[] ZIP_FILE_MAGIC = { 0x50, 0x4B, 0x03, 0x04 };`
const ZIP_FILE_MAGIC: [i8; 4] = [0x50, 0x4B, 0x03, 0x04];

/// Java `public static boolean isZipFile(File file)`
pub fn is_zip_file(file: &File) -> bool {
	// try (InputStream is = new FileInputStream(file)) { .. } catch (Exception e) { .. }
	let r = java_try(|| {
		let mut is = FileInputStream::new(file)?;
		let body = java_try(|| {
			let len = ZIP_FILE_MAGIC.len();
			let mut headers: Vec<i8> = vec![0i8; len];
			let read = is.read_byte_arr(&mut headers)?;
			Ok(read == len as i32 && headers[..] == ZIP_FILE_MAGIC[..])
		});
		// JAVA: resource closed after the body (a close failure after a body failure is suppressed)
		let closed = java_try(|| Closeable::close(&mut is));
		let v = body?;
		closed?;
		Ok(v)
	});
	match r {
		Ok(v) => v,
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			tracing::error!(error = %e, "Failed to read zip file: {}", file.get_absolute_path());
			false
		}
		Err(e) => e.rethrow::<bool>().unwrap_or_else(|e| throw(e)),
	}
}

/// Java `public static String getPathBaseName(Path file)`
pub fn get_path_base_name(file: &Path) -> JStr {
	let file_name = path_get_file_name_string(file);
	let ext_end_index = file_name.last_index_of_char(b'.' as u16);
	if ext_end_index == -1 {
		return file_name;
	}
	file_name.substring(0, ext_end_index)
}

/// Java `public static boolean hasExtension(Path path, String extension)`
pub fn has_extension(path: &Path, extension: &JStr) -> bool {
	let file_name = path_get_file_name_string(path);
	jstr_to_lower_case(&file_name).ends_with(extension)
}

/// Java `public static File toFile(String path)`
pub fn to_file(path: Option<&JStr>) -> Option<File> {
	let path = path?;
	Some(file_new_string(path))
}

/// Java `public static List<Path> toPaths(List<File> files)`
pub fn to_paths_list(files: &[File]) -> JList<PathBuf> {
	JList::from(files.iter().map(file_to_path).collect::<Vec<PathBuf>>())
}

/// Java `public static List<Path> toPaths(File[] files)`
pub fn to_paths_file_arr(files: &[File]) -> JList<PathBuf> {
	JList::from(files.iter().map(file_to_path).collect::<Vec<PathBuf>>())
}

/// Java `public static List<Path> toPathsWithTrim(File[] files)`
pub fn to_paths_with_trim(files: &[File]) -> JList<PathBuf> {
	JList::from(files.iter().map(to_path_with_trim_file).collect::<Vec<PathBuf>>())
}

/// Java `public static Path toPathWithTrim(File file)`
pub fn to_path_with_trim_file(file: &File) -> PathBuf {
	to_path_with_trim_string(&file_get_path(file))
}

/// Java `public static Path toPathWithTrim(String file)`
pub fn to_path_with_trim_string(file: &JStr) -> PathBuf {
	path_of(&jstr_trim(file))
}

/// Java `public static List<Path> fileNamesToPaths(List<String> fileNames)`
pub fn file_names_to_paths(file_names: &[JStr]) -> JList<PathBuf> {
	JList::from(file_names.iter().map(path_of).collect::<Vec<PathBuf>>())
}

/// Java `public static List<File> toFiles(List<Path> paths)`
pub fn to_files(paths: &[PathBuf]) -> JList<File> {
	JList::from(paths.iter().map(|p| path_to_file(p)).collect::<Vec<File>>())
}

/// Java `public static String md5Sum(String str)`
pub fn md5_sum_string(str: &JStr) -> JStr {
	md5_sum_byte_arr(&jstr_get_bytes_utf8(str))
}

/// Java `public static String md5Sum(byte[] data)`
pub fn md5_sum_byte_arr(data: &[i8]) -> JStr {
	match java_try(|| {
		let mut md = MessageDigest::get_instance(&JStr::from("MD5"))?;
		md.update(data);
		let digest: Vec<i8> = md.digest();
		Ok(bytes_to_hex(&digest))
	}) {
		Ok(s) => s,
		Err(e) if e.is_instance_of(&EXCEPTION) => throw(jadx_runtime_exception::new_string_throwable(
			Some(JStr::from("Failed to build hash")),
			Some(e),
		)),
		Err(e) => e.rethrow::<JStr>().unwrap_or_else(|e| throw(e)),
	}
}

/// Java `public static String buildInputsHash(List<Path> inputPaths)`
///
/// Hash timestamps of input files
pub fn build_inputs_hash(input_paths: &[PathBuf]) -> JStr {
	// try (ByteArrayOutputStream bout = ..; DataOutputStream data = new DataOutputStream(bout)) { .. }
	// catch (Exception e) { .. }
	match java_try(|| {
		let mut data = DataOutputStream::new(ByteArrayOutputStream::new());
		let body = java_try(|| {
			let mut input_files = expand_dirs(input_paths);
			// JAVA: Collections.sort(inputFiles) — Path.compareTo, stable sort
			input_files.sort_by(|a, b| JPath::compare_to(a.as_path(), b.as_path()));
			data.write(input_paths.len() as i32)?;
			data.write(input_files.len() as i32)?;
			for input_file in input_files.iter() {
				let modified_time = files::get_last_modified_time(input_file)?;
				data.write_long(modified_time.to_millis())?;
			}
			// JAVA: computed before `data` and `bout` are closed
			Ok(md5_sum_byte_arr(&data.get_ref().to_byte_array()))
		});
		// JAVA: `data.close()` (flush + bout.close()) then `bout.close()` (no-op), after the body
		let closed = java_try(|| data.close());
		let v = body?;
		closed?;
		Ok(v)
	}) {
		Ok(s) => s,
		Err(e) if e.is_instance_of(&EXCEPTION) => throw(jadx_runtime_exception::new_string_throwable(
			Some(JStr::from("Failed to build hash for inputs")),
			Some(e),
		)),
		Err(e) => e.rethrow::<JStr>().unwrap_or_else(|e| throw(e)),
	}
}

// ---------------------------------------------------------------------------------------------
// JDK operations. One function per JDK operation this file calls, each delegating to the shared
// core (`crate::java::{io, nio, security}`).
// ---------------------------------------------------------------------------------------------

/// `Files.isDirectory(path)` (follows links; false on any error).
fn files_is_directory(path: &Path) -> bool {
	files::is_directory(path)
}

/// `Files.isRegularFile(path)` (follows links; false on any error).
fn files_is_regular_file(path: &Path) -> bool {
	files::is_regular_file(path)
}

/// `Files.exists(path)`.
fn files_exists(path: &Path) -> bool {
	files::exists(path)
}

/// `Files.list(dir)`: opening fails with an IOException (`Err`); each item that fails while
/// iterating is an `Err` holding an UncheckedIOException (unchecked, not an IOException subclass).
fn files_list(dir: &Path) -> JResult<Box<dyn Iterator<Item = JResult<PathBuf>>>> {
	files::list(dir)
}

/// `Files.walk(dir, FileVisitOption.FOLLOW_LINKS)`: lazy, depth-first, `dir` first; an error while
/// walking (AccessDenied, FileSystemLoopException) is an `Err` item holding an UncheckedIOException.
fn files_walk_follow_links(dir: &Path) -> JResult<Box<dyn Iterator<Item = JResult<PathBuf>>>> {
	files::walk_follow_links(dir)
}

/// `Files.walkFileTree(dir, Collections.emptySet(), Integer.MAX_VALUE, visitor)` with the
/// anonymous `SimpleFileVisitor` of `deleteDir(Path, boolean)`: `visit_file` per file,
/// `post_visit_directory` after each directory's entries, `visit_file_failed` on a failure (its
/// `Err` aborts the walk and is returned).
fn files_walk_file_tree(dir: &Path, visitor: &mut DeleteDirVisitor<'_>) -> JResult<()> {
	// JAVA: walkFileTree(dir, Collections.emptySet(), Integer.MAX_VALUE, visitor) = walkFileTree(dir, visitor)
	files::walk_file_tree(dir, visitor)?;
	Ok(())
}

/// `Files.delete(path)` (throws IOException, e.g. NoSuchFileException, DirectoryNotEmptyException).
fn files_delete(path: &Path) -> JResult<()> {
	files::delete(path)
}

/// `Files.deleteIfExists(path)` (throws IOException).
fn files_delete_if_exists(path: &Path) -> JResult<bool> {
	files::delete_if_exists(path)
}

/// `Files.createTempDirectory(prefix)` (throws IOException).
fn files_create_temp_directory(prefix: &JStr) -> JResult<PathBuf> {
	files::create_temp_directory(prefix)
}

/// `Files.createTempDirectory(dir, prefix)` (throws IOException).
fn files_create_temp_directory_in(dir: &Path, prefix: &JStr) -> JResult<PathBuf> {
	files::create_temp_directory_in(dir, prefix)
}

/// `Files.createTempFile(dir, prefix, suffix)` (throws IOException).
fn files_create_temp_file_in(dir: &Path, prefix: &JStr, suffix: &JStr) -> JResult<PathBuf> {
	files::create_temp_file_in(dir, prefix, suffix)
}

/// `Files.createFile(path)` (throws IOException, FileAlreadyExistsException if present).
fn files_create_file(path: &Path) -> JResult<PathBuf> {
	files::create_file(path)
}

/// `path.toFile().deleteOnExit()`.
fn delete_on_exit(path: &Path) {
	JPath::to_file(path).delete_on_exit();
}

/// `path.toAbsolutePath()` (unchecked IOError when the cwd can't be resolved).
fn path_to_absolute_path(path: &Path) -> PathBuf {
	JPath::to_absolute_path(path)
}

/// `path.getParent()` (null for a root / single-name path), computed on the path text as UnixPath
/// does (a trailing `.` name is kept: `/x/a/.` -> `/x/a`).
fn path_get_parent(path: &Path) -> Option<PathBuf> {
	JPath::get_parent(path)
}

/// `path.toFile()`.
fn path_to_file(path: &Path) -> File {
	JPath::to_file(path)
}

/// `path.toString()` (as in `"..." + dir`).
fn path_to_jstr(path: &Path) -> JStr {
	JPath::to_jstring(path)
}

/// `path.getFileName().toString()` (NPE when `getFileName()` is null).
fn path_get_file_name_string(path: &Path) -> JStr {
	let name = JPath::get_file_name(path).expect("NPE: Path.getFileName() returned null");
	JPath::to_jstring(name.as_path())
}

/// `dir.resolve(other)`.
fn path_resolve(dir: &Path, other: &JStr) -> PathBuf {
	JPath::resolve(dir, other)
}

/// `Path.of(s)` / `Paths.get(s)` (unchecked InvalidPathException on NUL).
fn path_of(s: &JStr) -> PathBuf {
	crate::java::nio::file::path_of(s)
}

/// `dir.mkdirs()`.
fn file_mkdirs(dir: &File) -> bool {
	dir.mkdirs()
}

/// `dir.isDirectory()`.
fn file_is_directory(dir: &File) -> bool {
	dir.is_directory()
}

/// `File.toString()` (its path).
fn file_to_jstring(file: &File) -> JStr {
	file.to_jstring()
}

/// `file.getParentFile()`.
fn file_get_parent_file(file: &File) -> Option<File> {
	file.get_parent_file()
}

/// `file.getName()`.
fn file_get_name(file: &File) -> JStr {
	file.get_name()
}

/// `new File(parent, child)` (parent may be null).
fn file_new_file_string(parent: Option<&File>, child: &JStr) -> File {
	match parent {
		Some(parent) => File::new_file_string(parent, child),
		// JAVA: `new File((File) null, child)` = `new File(child)`
		None => File::new(child),
	}
}

/// `new File(path)`.
fn file_new_string(path: &JStr) -> File {
	File::new(path)
}

/// `file.toPath()` (unchecked InvalidPathException).
fn file_to_path(file: &File) -> PathBuf {
	file.to_path()
}

/// `file.getPath()`.
fn file_get_path(file: &File) -> JStr {
	file.get_path()
}

/// `s.toLowerCase()` (default locale, on UTF-16 text; lone surrogates kept).
fn jstr_to_lower_case(s: &JStr) -> JStr {
	s.to_lower_case()
}

/// `s.trim()` (strips leading/trailing chars <= ' ').
fn jstr_trim(s: &JStr) -> JStr {
	s.trim()
}

/// `s.getBytes(StandardCharsets.UTF_8)` (lone surrogate -> '?').
fn jstr_get_bytes_utf8(s: &JStr) -> Vec<i8> {
	get_bytes(s, Charset::UTF_8)
}
