// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/security/DisabledZipSecurity.java

// NOTE (guide gap): `jadx_java::java` has no `io` module yet (`java.io.File`), same as
// `i_zip_entry.rs` and `i_jadx_zip_security.rs`. This file uses `jadx_java::java::io::File` with
// the shape the siblings already assume: an owned value, borrowed by callers as `&File`.
use jadx_java::java::io::File;
use jadx_java::java::JStr;

use crate::zip::i_zip_entry::IZipEntry;
use crate::zip::security::i_jadx_zip_security::IJadxZipSecurity;

/// Java `public class DisabledZipSecurity implements IJadxZipSecurity`.
///
/// TYPES.tsv: scope `value`, equality `identity`. The class has no fields, so the value is a unit
/// struct. Java's implicit default constructor is `new`. `INSTANCE` is `instance()` (PORTING.md
/// rule 5: static singleton on a value type; the value is stateless, so a fresh one is equivalent).
#[derive(Clone, Copy, Debug)]
pub struct DisabledZipSecurity;

impl DisabledZipSecurity {
	/// Java `public static final DisabledZipSecurity INSTANCE = new DisabledZipSecurity();`
	pub fn instance() -> DisabledZipSecurity {
		DisabledZipSecurity::new()
	}

	/// Java implicit default constructor `public DisabledZipSecurity()`.
	pub fn new() -> DisabledZipSecurity {
		DisabledZipSecurity
	}
}

impl Default for DisabledZipSecurity {
	fn default() -> Self {
		Self::new()
	}
}

impl IJadxZipSecurity for DisabledZipSecurity {
	/// Java `public boolean isValidEntry(IZipEntry entry)`: always valid.
	fn is_valid_entry(&self, _entry: &dyn IZipEntry) -> bool {
		true
	}

	/// Java `public boolean isValidEntryName(String entryName)`: always valid.
	fn is_valid_entry_name(&self, _entry_name: &JStr) -> bool {
		true
	}

	/// Java `public boolean isInSubDirectory(File baseDir, File file)`: always true.
	fn is_in_sub_directory(&self, _base_dir: &File, _file: &File) -> bool {
		true
	}

	/// Java `public boolean useLimitedDataStream()`: never use the limited stream.
	fn use_limited_data_stream(&self) -> bool {
		false
	}

	/// Java `public int getMaxEntriesCount()`: -1 disables the entries count check.
	fn get_max_entries_count(&self) -> i32 {
		-1
	}
}
