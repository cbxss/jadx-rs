// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/security/IJadxZipSecurity.java

// NOTE (guide gap): needs crate::java::io::File (`java.io.File`). `jadx_java::java` has no `io`
// module yet. Same gap as `i_zip_entry.rs` and `disabled_zip_security.rs`; the shared core adds it
// once for the batch. The signatures below are kept as in Java so the trait stays faithful.
use jadx_java::java::io::File;
use jadx_java::java::JStr;

use crate::zip::i_zip_entry::IZipEntry;

/// Java `public interface IJadxZipSecurity`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity`; implementors `DisabledZipSecurity`,
/// `JadxZipSecurity` (`jadx.zip.security`) and `JadxSecurity` (`jadx.api.security.impl`).
/// Holders of the interface: TYPES.tsv gives an empty Rust column with `identity` equality, so per
/// PORTING.md the holders store `Shared<dyn IJadxZipSecurity>` (a bare `dyn` cannot be held by
/// value): `ZipReaderOptions.zipSecurity`, `JadxZipParser.zipSecurity`, `JadxSecurity.zipSecurity`,
/// and `FallbackZipParser.zipSecurity` as `Option<Shared<dyn IJadxZipSecurity>>`.
///
/// No fields and no constants. None of the members throws a checked exception. None of the members
/// is overloaded in OVERLOADS.tsv, so each keeps its plain snake_case name. No `cx`/`root` is
/// needed: zip security objects are not arena nodes; all members are `&self`.
pub trait IJadxZipSecurity {
	/// Java `boolean isValidEntry(IZipEntry entry)`: check if zip entry is valid and safe to
	/// process.
	fn is_valid_entry(&self, entry: &dyn IZipEntry) -> bool;

	/// Java `boolean isValidEntryName(String entryName)`: check if the zip entry name is valid.
	/// This check should be part of `is_valid_entry`.
	fn is_valid_entry_name(&self, entry_name: &JStr) -> bool;

	/// Java `boolean useLimitedDataStream()`: use limited InputStream for entry uncompressed data.
	fn use_limited_data_stream(&self) -> bool;

	/// Java `int getMaxEntriesCount()`: max entries count expected in a zip file, fail zip open if
	/// the limit exceeds. Return -1 to disable entries count check.
	fn get_max_entries_count(&self) -> i32;

	/// Java `boolean isInSubDirectory(File baseDir, File file)`: check if a file will be inside
	/// baseDir after a system resolves its path.
	fn is_in_sub_directory(&self, base_dir: &File, file: &File) -> bool;
}
