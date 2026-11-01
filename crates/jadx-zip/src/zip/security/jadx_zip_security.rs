// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/security/JadxZipSecurity.java

use std::path::PathBuf;
use std::sync::LazyLock;

use jadx_java::java::exceptions::{java_try, throw, EXCEPTION, IO_EXCEPTION};
use jadx_java::java::io::File;
use jadx_java::java::nio::file::{paths_get, JPath};
use jadx_java::java::{JResult, JStr};

use crate::zip::i_zip_entry::IZipEntry;
use crate::zip::security::i_jadx_zip_security::IJadxZipSecurity;

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(JadxZipSecurity.class);
// -> `tracing::error!` with the same text.

/// Java `private static final Path CWD = Paths.get(".").toAbsolutePath().normalize();`
static CWD: LazyLock<PathBuf> = LazyLock::new(|| paths_get(&JStr::from(".")).to_absolute_path().normalize());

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
		// JAVA: try { ... } catch (Exception e) { ... }
		let result: JResult<Option<bool>> = java_try(|| {
			let entry_path_part: PathBuf = paths_get(entry_name).normalize();
			if entry_path_part.java_starts_with(&CWD) || entry_path_part.is_absolute() {
				// reject entry name if it is already a full path to CWD, otherwise next check will always pass
				// reject absolute path as well
				tracing::error!("Path traversal attack detected (absolute path) in entry: {}", entry_name);
				return Ok(Some(false));
			}
			let entry_path: PathBuf = CWD.resolve_path(&entry_path_part).normalize();
			if entry_path.java_starts_with(&CWD) {
				return Ok(Some(true));
			}
			Ok(None)
		});
		match result {
			Ok(Some(r)) => return r,
			Ok(None) => {}
			Err(e) => {
				if !e.is_instance_of(&EXCEPTION) {
					// JAVA: non-Exception throwables (Error) propagate
					throw(e);
				}
				// check failed
				tracing::error!(
					"Invalid file name or path traversal attack detected: {} - error: {}",
					entry_name,
					e.get_message().map_or_else(|| JStr::from("null"), |m| m.clone())
				);
				return false;
			}
		}
		tracing::error!("Invalid file name or path traversal attack detected: {}", entry_name);
		false
	}

	/// Java `public boolean isInSubDirectory(File baseDir, File file)`.
	fn is_in_sub_directory(&self, base_dir: &File, file: &File) -> bool {
		// JAVA: try { return isInSubDirectoryInternal(baseDir.getCanonicalFile(), file.getCanonicalFile()); }
		// catch (IOException e) { return false; }
		let canonical = (|| -> JResult<(File, File)> {
			Ok((base_dir.get_canonical_file()?, file.get_canonical_file()?))
		})();
		match canonical {
			Ok((canonical_base_dir, canonical_file)) => {
				JadxZipSecurity::is_in_sub_directory_internal(&canonical_base_dir, &canonical_file)
			}
			Err(e) if e.is_instance_of(&IO_EXCEPTION) => false,
			Err(e) => throw(e),
		}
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
		let mut current: Option<File> = Some(file.clone());
		loop {
			let Some(cur) = current else {
				return false;
			};
			if cur == *base_dir {
				return true;
			}
			current = cur.get_parent_file();
		}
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
