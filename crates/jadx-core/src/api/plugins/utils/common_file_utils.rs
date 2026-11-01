// Ported from jadx-core/src/main/java/jadx/api/plugins/utils/CommonFileUtils.java

// NOTE (guide gap): `crate::java` has no `io` / `nio` modules yet. This file uses the shapes the
// rest of the port already assumes: `crate::java::io::{File, InputStream}` (`File` as an owned
// value, `InputStream` as `Box<dyn InputStream>` / `&mut dyn InputStream`), plus
// `crate::java::io::{OutputStream, ByteArrayOutputStream}` and
// `crate::java::nio::files::{create_temp_file, new_output_stream}` mirroring the JDK. Java
// `java.nio.file.Path` is `std::path::PathBuf` (as in `IJadxFiles`, `file_utils.rs`; note
// `jadx-zip/.../jadx_zip_security.rs` uses `java::nio::file::Path` instead -- guide gap, one
// representation must be picked in phase 4); Java `byte[]` is `[i8]`.
// JAVA: try-with-resources below drops a close() exception thrown after a body exception (Java
// attaches it via `addSuppressed`); `JavaThrowable` has no suppressed list -- guide gap.

use std::path::PathBuf;
use std::sync::LazyLock;

use crate::api::plugins::utils::utils;
use crate::java::exceptions::{java_try, throw, JResult, JavaThrowable, IO_EXCEPTION, RUNTIME_EXCEPTION};
use crate::java::io::{ByteArrayOutputStream, File, InputStream, OutputStream};
use crate::java::nio::files;
use crate::java::util::HashSet;
use crate::java::JStr;

// JAVA: `private static final Logger LOG = LoggerFactory.getLogger(CommonFileUtils.class);`
// -> `tracing` macros.

/// Java `public static final File CWD = getCWD();`
// JAVA: Java runs getCWD() at class init (first use of any CommonFileUtils static) and wraps a
// failure in ExceptionInInitializerError (later uses: NoClassDefFoundError); here it runs at the
// first read of CWD / CWD_PATH and a failure panics and poisons the LazyLock. Not reproduced.
pub static CWD: LazyLock<File> = LazyLock::new(get_cwd);

/// Java `public static final Path CWD_PATH = CWD.toPath();`
pub static CWD_PATH: LazyLock<PathBuf> = LazyLock::new(|| CWD.to_path());

fn get_cwd() -> File {
	match File::new(&JStr::from(".")).get_canonical_file() {
		Ok(f) => f,
		Err(e) if e.is_instance_of(&IO_EXCEPTION) => throw(
			JavaThrowable::new(&RUNTIME_EXCEPTION, "Failed to init current working dir constant").with_cause(e),
		),
		// JAVA: no catch arm -- getCanonicalFile declares only IOException, so only unchecked
		// throwables reach here; they keep unwinding (function returns File, not JResult).
		Err(e) => throw(e),
	}
}

/// Java `public static Path saveToTempFile(InputStream in, String suffix) throws IOException`
pub fn save_to_temp_file_input_stream_string(in_: &mut dyn InputStream, suffix: &JStr) -> JResult<PathBuf> {
	save_to_temp_file_byte_arr_input_stream_string(None, in_, suffix)
}

/// Java `public static Path saveToTempFile(byte[] dataPrefix, InputStream in, String suffix) throws IOException`
pub fn save_to_temp_file_byte_arr_input_stream_string(
	data_prefix: Option<&[i8]>,
	in_: &mut dyn InputStream,
	suffix: &JStr,
) -> JResult<PathBuf> {
	let temp_file: PathBuf = files::create_temp_file(&JStr::from("jadx-temp-"), suffix)?;
	// try (OutputStream out = Files.newOutputStream(tempFile)) { .. } catch (Exception e) { .. }
	let r = java_try(|| {
		// JAVA: `Files.newOutputStream(tempFile)`
		let _ = &temp_file;
		let mut out: Box<dyn OutputStream> = todo!(
			"needs java::nio::files::new_output_stream(&Path) -> JResult<Box<dyn OutputStream>> (Files.newOutputStream: create/truncate)"
		);
		let body = java_try(|| {
			if let Some(data_prefix) = data_prefix {
				out.write_byte_arr(data_prefix)?;
			}
			copy_stream(in_, out.as_mut())
		});
		// try-with-resources: close always runs; a close failure after a body failure is suppressed
		let closed = java_try(|| out.close());
		match body {
			Ok(()) => closed,
			Err(e) => Err(e),
		}
	});
	match r {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&crate::java::exceptions::EXCEPTION) => {
			return Err(JavaThrowable::new(&IO_EXCEPTION, "Failed to save temp file").with_cause(e));
		}
		Err(e) => return e.rethrow(),
	}
	Ok(temp_file)
}

/// Java `public static boolean safeDeleteFile(File file)`
pub fn safe_delete_file(file: &File) -> bool {
	match java_try(|| Ok(file.delete())) {
		Ok(v) => v,
		Err(e) if e.is_instance_of(&crate::java::exceptions::EXCEPTION) => {
			// JAVA: slf4j prints `e` as an attached throwable with its stack trace; tracing logs
			// only its `<fqcn>: <message>` line.
			tracing::warn!(error = %e, "Failed to delete file: {}", file.to_jstring());
			false
		}
		// `Error`s are not caught by `catch (Exception e)`: keep unwinding
		Err(e) => throw(e),
	}
}

/// Java `public static byte[] loadBytes(InputStream input) throws IOException`
pub fn load_bytes_input_stream(input: &mut dyn InputStream) -> JResult<Vec<i8>> {
	load_bytes_byte_arr_input_stream(None, input)
}

/// Java `public static byte[] loadBytes(byte[] dataPrefix, InputStream in) throws IOException`
pub fn load_bytes_byte_arr_input_stream(data_prefix: Option<&[i8]>, in_: &mut dyn InputStream) -> JResult<Vec<i8>> {
	let estimate_size: i32 = match data_prefix {
		None => in_.available()?,
		Some(data_prefix) => (data_prefix.len() as i32).wrapping_add(in_.available()?),
	};
	// try (ByteArrayOutputStream out = new ByteArrayOutputStream(estimateSize)) { .. }
	// catch (Exception e) { .. }
	let r = java_try(|| {
		let mut out = ByteArrayOutputStream::new_int(estimate_size);
		let body = java_try(|| {
			if let Some(data_prefix) = data_prefix {
				out.write_byte_arr(data_prefix)?;
			}
			copy_stream(in_, &mut out)?;
			Ok(out.to_byte_array())
		});
		// try-with-resources: close always runs; a close failure after a body failure is suppressed
		let closed = java_try(|| out.close());
		match body {
			Ok(v) => closed.map(|()| v),
			Err(e) => Err(e),
		}
	});
	match r {
		Ok(v) => Ok(v),
		Err(e) if e.is_instance_of(&crate::java::exceptions::EXCEPTION) => {
			Err(JavaThrowable::new(&IO_EXCEPTION, "Failed to read input stream to bytes array").with_cause(e))
		}
		Err(e) => e.rethrow(),
	}
}

/// Java `public static void copyStream(InputStream input, OutputStream output) throws IOException`
pub fn copy_stream(input: &mut dyn InputStream, output: &mut dyn OutputStream) -> JResult<()> {
	let mut buffer: Vec<i8> = vec![0i8; 8192];
	loop {
		let count = input.read_byte_arr(&mut buffer)?;
		if count == -1 {
			break;
		}
		output.write_byte_arr_int_int(&buffer, 0, count)?;
	}
	Ok(())
}

/// Java `@Nullable public static String getFileExtension(String fileName)`
pub fn get_file_extension(file_name: &JStr) -> Option<JStr> {
	let dot_index = file_name.last_index_of_char(b'.' as u16);
	if dot_index == -1 {
		return None;
	}
	Some(file_name.substring_from(dot_index + 1))
}

/// Java `public static String removeFileExtension(String fileName)`
pub fn remove_file_extension(file_name: &JStr) -> JStr {
	let dot_index = file_name.last_index_of_char(b'.' as u16);
	if dot_index == -1 {
		return file_name.clone();
	}
	file_name.substring(0, dot_index)
}

/// Java `private static final Set<String> ZIP_FILE_EXTS = Utils.constSet("zip", "jar", "apk");`
/// Lookup-only.
static ZIP_FILE_EXTS: LazyLock<HashSet<JStr>> =
	LazyLock::new(|| utils::const_set(vec![JStr::from("zip"), JStr::from("jar"), JStr::from("apk")]));

/// Java `public static boolean isZipFileExt(String fileName)`
pub fn is_zip_file_ext(file_name: &JStr) -> bool {
	let ext = get_file_extension(file_name);
	let ext = match ext {
		None => return false,
		Some(ext) => ext,
	};
	ZIP_FILE_EXTS.contains(&ext)
}
