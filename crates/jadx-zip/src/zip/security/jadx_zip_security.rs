// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/security/JadxZipSecurity.java

// NOTE (guide gap): `jadx_java::java` has no `io` module (`java.io.File`) and no `nio::file`
// module (`java.nio.file.Path` / `Paths`). `File` is imported only because the trait signature in
// `i_jadx_zip_security.rs` uses it; every body that needs File/Path semantics (component-wise
// `Path.startsWith`, `Paths.get` throwing `InvalidPathException`, `File.equals`,
// `getCanonicalFile`, `getParentFile`) is a `todo!("needs crate::java::...")`.
use jadx_java::java::io::File;
use jadx_java::java::JStr;

use crate::zip::i_zip_entry::IZipEntry;
use crate::zip::security::i_jadx_zip_security::IJadxZipSecurity;

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(JadxZipSecurity.class);
// -> `tracing::error!` with the same text.

// JAVA: private static final Path CWD = Paths.get(".").toAbsolutePath().normalize();
// -> needs crate::java::nio::file::{Path, Paths}; see `is_valid_entry_name`.

/// Java `public class JadxZipSecurity implements IJadxZipSecurity`.
///
/// TYPES.tsv: scope `value`, equality `identity` (no `Clone`: holders share one instance through
/// `Shared<dyn IJadxZipSecurity>`). Field types from OWNERSHIP.tsv.
#[derive(Debug)]
pub struct JadxZipSecurity {
	/// The size of uncompressed zip entry shouldn't be bigger of compressed in zipBombDetectionFactor
	/// times
	zip_bomb_detection_factor: i32,

	/// Zip entries that have an uncompressed size of less than zipBombMinUncompressedSize are
	/// considered safe
	zip_bomb_min_uncompressed_size: i32,

	max_entries_count: i32,

	use_limited_data_stream: bool,
}

impl JadxZipSecurity {
	/// Java implicit default constructor `public JadxZipSecurity()` with the field initializers.
	pub fn new() -> JadxZipSecurity {
		JadxZipSecurity {
			zip_bomb_detection_factor: 100,
			zip_bomb_min_uncompressed_size: 25 * 1024 * 1024,
			max_entries_count: 100_000,
			use_limited_data_stream: true,
		}
	}
}

impl IJadxZipSecurity for JadxZipSecurity {
	/// Java `public boolean isValidEntry(IZipEntry entry)`.
	fn is_valid_entry(&self, entry: &dyn IZipEntry) -> bool {
		self.is_valid_entry_name(&entry.get_name()) && !self.is_zip_bomb(entry)
	}

	/// Java `public boolean useLimitedDataStream()`.
	fn use_limited_data_stream(&self) -> bool {
		self.use_limited_data_stream
	}

	/// Java `public int getMaxEntriesCount()`.
	fn get_max_entries_count(&self) -> i32 {
		self.max_entries_count
	}

	/// Checks that entry name contains no any traversals and prevents cases like "../classes.dex",
	/// to limit output only to the specified directory
	///
	/// Java `public boolean isValidEntryName(String entryName)`.
	fn is_valid_entry_name(&self, entry_name: &JStr) -> bool {
		if entry_name.contains(&JStr::from("..")) {
			// quick pre-check
			if entry_name.contains(&JStr::from("../")) || entry_name.contains(&JStr::from("..\\")) {
				tracing::error!("Path traversal attack detected in entry: '{}'", entry_name);
				return false;
			}
		}
		// Path traversal check as presented on
		// https://www.heise.de/en/background/Secure-Coding-Best-practices-for-using-Java-NIO-against-path-traversal-9996787.html
		// JAVA: try { Path entryPathPart = Paths.get(entryName).normalize();
		//   if (entryPathPart.startsWith(CWD) || entryPathPart.isAbsolute()) { LOG.error(
		//     "Path traversal attack detected (absolute path) in entry: {}", entryName); return false; }
		//   Path entryPath = CWD.resolve(entryPathPart).normalize();
		//   if (entryPath.startsWith(CWD)) { return true; }
		// } catch (Exception e) { LOG.error("Invalid file name or path traversal attack detected: {} - error: {}",
		//   entryName, e.getMessage()); return false; }
		// LOG.error("Invalid file name or path traversal attack detected: {}", entryName); return false;
		todo!(
			"JadxZipSecurity.java:64: needs crate::java::nio::file::{{Path, Paths}}: Paths.get (throws \
			 InvalidPathException), toAbsolutePath, normalize, component-wise startsWith, isAbsolute, \
			 resolve"
		)
	}

	/// Java `public boolean isInSubDirectory(File baseDir, File file)`.
	fn is_in_sub_directory(&self, base_dir: &File, file: &File) -> bool {
		// JAVA: try { return isInSubDirectoryInternal(baseDir.getCanonicalFile(), file.getCanonicalFile()); }
		// catch (IOException e) { return false; }
		let _ = (base_dir, file);
		todo!("JadxZipSecurity.java:87: needs crate::java::io::File: getCanonicalFile() throws IOException")
	}
}

impl JadxZipSecurity {
	/// Java `public boolean isZipBomb(IZipEntry entry)`.
	pub fn is_zip_bomb(&self, entry: &dyn IZipEntry) -> bool {
		let compressed_size: i64 = entry.get_compressed_size();
		let uncompressed_size: i64 = entry.get_uncompressed_size();
		let invalid_size = compressed_size < 0 || uncompressed_size < 0;
		let possible_zip_bomb = uncompressed_size >= self.zip_bomb_min_uncompressed_size as i64
			&& compressed_size.wrapping_mul(self.zip_bomb_detection_factor as i64) < uncompressed_size;
		if invalid_size || possible_zip_bomb {
			tracing::error!(
				"Potential zip bomb attack detected, invalid sizes: compressed {}, uncompressed {}, name {}",
				compressed_size,
				uncompressed_size,
				entry.get_name()
			);
			return true;
		}
		false
	}

	/// Java `private static boolean isInSubDirectoryInternal(File baseDir, File file)`.
	fn is_in_sub_directory_internal(base_dir: &File, file: &File) -> bool {
		// JAVA: File current = file; while (true) { if (current == null) return false;
		//   if (current.equals(baseDir)) return true; current = current.getParentFile(); }
		let _ = (base_dir, file);
		todo!("JadxZipSecurity.java:111: needs crate::java::io::File: File.equals (abstract pathname), getParentFile")
	}

	/// Java `public void setMaxEntriesCount(int maxEntriesCount)`.
	pub fn set_max_entries_count(&mut self, max_entries_count: i32) {
		self.max_entries_count = max_entries_count;
	}

	/// Java `public void setZipBombDetectionFactor(int zipBombDetectionFactor)`.
	pub fn set_zip_bomb_detection_factor(&mut self, zip_bomb_detection_factor: i32) {
		self.zip_bomb_detection_factor = zip_bomb_detection_factor;
	}

	/// Java `public void setZipBombMinUncompressedSize(int zipBombMinUncompressedSize)`.
	pub fn set_zip_bomb_min_uncompressed_size(&mut self, zip_bomb_min_uncompressed_size: i32) {
		self.zip_bomb_min_uncompressed_size = zip_bomb_min_uncompressed_size;
	}

	/// Java `public void setUseLimitedDataStream(boolean useLimitedDataStream)`.
	pub fn set_use_limited_data_stream(&mut self, use_limited_data_stream: bool) {
		self.use_limited_data_stream = use_limited_data_stream;
	}
}
