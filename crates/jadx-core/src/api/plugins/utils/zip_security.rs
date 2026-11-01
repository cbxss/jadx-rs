// Ported from jadx-core/src/main/java/jadx/api/plugins/utils/ZipSecurity.java

// Shapes: `File` borrowed as `&File`, `InputStream` as `Box<dyn InputStream>`, `ZipFile` /
// `ZipEntry` from `java::util::zip`.
#![allow(deprecated)]

use std::sync::LazyLock;

use crate::java::exceptions::JResult;
use crate::java::io::{BufferedInputStream, File, InputStream};
use crate::java::util::zip::{ZipEntry, ZipFile};
use crate::java::JStr;
use crate::ir::Shared;

use crate::core::utils::utils;
use jadx_zip::zip::i_zip_entry::IZipEntry;
use jadx_zip::zip::io::limited_input_stream::LimitedInputStream;
use jadx_zip::zip::security::disabled_zip_security::DisabledZipSecurity;
use jadx_zip::zip::security::i_jadx_zip_security::IJadxZipSecurity;
use jadx_zip::zip::security::jadx_zip_security::JadxZipSecurity;
use jadx_zip::zip::zip_reader::ZipReader;

// Deprecated, migrate to `ZipReader`.
// Prefer already configured instance from `JadxDecompiler#getZipReader()` or
// `JadxPluginContext#getZipReader()`.
//
// Java `@Deprecated public class ZipSecurity`: only static members and a private constructor, so
// the class has no Rust type; statics are module items, static methods are free functions.

/// Java `private static final boolean DISABLE_CHECKS`.
static DISABLE_CHECKS: LazyLock<bool> =
	LazyLock::new(|| utils::get_env_var_bool(&JStr::from("JADX_DISABLE_ZIP_SECURITY"), false));

/// Java `private static final int MAX_ENTRIES_COUNT`.
static MAX_ENTRIES_COUNT: LazyLock<i32> =
	LazyLock::new(|| utils::get_env_var_int(&JStr::from("JADX_ZIP_MAX_ENTRIES_COUNT"), 100_000));

// JAVA: private static final IJadxZipSecurity ZIP_SECURITY = buildZipSecurity();
// JAVA: private static final ZipReader ZIP_READER = new ZipReader(ZIP_SECURITY);
// `Shared<dyn IJadxZipSecurity>` is not `Sync` (the trait has no `Send` bound), so these statics
// are per-thread lazies (Decision 1: single-threaded).
thread_local! {
	static ZIP_SECURITY: Shared<dyn IJadxZipSecurity> = build_zip_security();
	static ZIP_READER: ZipReader =
		ZipReader::new_i_jadx_zip_security(ZIP_SECURITY.with(|s| s.clone()));
}

/// Java `private static IJadxZipSecurity buildZipSecurity()`.
fn build_zip_security() -> Shared<dyn IJadxZipSecurity> {
	if *DISABLE_CHECKS {
		return Shared::new(DisabledZipSecurity::instance()).upcast(|a| a as _);
	}
	let mut jadx_zip_security = JadxZipSecurity::new();
	jadx_zip_security.set_max_entries_count(*MAX_ENTRIES_COUNT);
	Shared::new(jadx_zip_security).upcast(|a| a as _)
}

// JAVA: private ZipSecurity() {} — no instances.

/// Java `public static boolean isInSubDirectory(File baseDir, File file)`.
pub fn is_in_sub_directory(base_dir: &File, file: &File) -> bool {
	ZIP_SECURITY.with(|s| s.get().is_in_sub_directory(base_dir, file))
}

/// Checks that entry name contains no any traversals and prevents cases like "../classes.dex",
/// to limit output only to the specified directory
pub fn is_valid_zip_entry_name(entry_name: &JStr) -> bool {
	ZIP_SECURITY.with(|s| s.get().is_valid_entry_name(entry_name))
}

/// Java `public static boolean isZipBomb(IZipEntry entry)`.
pub fn is_zip_bomb(entry: &dyn IZipEntry) -> bool {
	!ZIP_SECURITY.with(|s| s.get().is_valid_entry(entry))
}

/// Java `public static boolean isValidZipEntry(IZipEntry entry)`.
pub fn is_valid_zip_entry(entry: &dyn IZipEntry) -> bool {
	ZIP_SECURITY.with(|s| s.get().is_valid_entry(entry))
}

/// Java `public static InputStream getInputStreamForEntry(ZipFile zipFile, ZipEntry entry) throws
/// IOException`.
pub fn get_input_stream_for_entry(zip_file: &ZipFile, entry: &ZipEntry) -> JResult<Box<dyn InputStream>> {
	if *DISABLE_CHECKS {
		// JAVA: return new BufferedInputStream(zipFile.getInputStream(entry));
		return Ok(Box::new(BufferedInputStream::new(zip_file.get_input_stream(entry)?)));
	}
	// JAVA: InputStream in = zipFile.getInputStream(entry);
	let in_: Box<dyn InputStream> = zip_file.get_input_stream(entry)?;
	// JAVA: LimitedInputStream limited = new LimitedInputStream(in, entry.getSize());
	let limited = LimitedInputStream::new(in_, entry.get_size());
	// JAVA: return new BufferedInputStream(limited);
	Ok(Box::new(BufferedInputStream::new(Box::new(limited))))
}

/// Visit valid entries in a zip file.
/// Return not null value from visitor to stop iteration.
pub fn visit_zip_entries<R>(file: &File, visitor: impl FnMut(&Shared<dyn IZipEntry>) -> Option<R>) -> Option<R> {
	ZIP_READER.with(|r| r.visit_entries(file, visitor))
}

/// Java `public static void readZipEntries(File file, BiConsumer<IZipEntry, InputStream> visitor)`.
pub fn read_zip_entries(file: &File, visitor: impl FnMut(&Shared<dyn IZipEntry>, &mut dyn InputStream)) {
	ZIP_READER.with(|r| r.read_entries(file, visitor))
}
