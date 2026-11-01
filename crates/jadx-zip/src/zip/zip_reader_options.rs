// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/ZipReaderOptions.java

use jadx_java::java::util::HashSet;
use jadx_java::shared::Shared;

use crate::zip::security::i_jadx_zip_security::IJadxZipSecurity;
use crate::zip::security::jadx_zip_security::JadxZipSecurity;
use crate::zip::zip_reader_flags::ZipReaderFlags;

/// Java `public class ZipReaderOptions`.
///
/// TYPES.tsv: scope `value`, equality `identity`. Field types from OWNERSHIP.tsv.
/// `zipSecurity` is an `IJadxZipSecurity` interface with identity equality (empty Rust column in
/// TYPES.tsv), so it is a `Shared<dyn IJadxZipSecurity>` handle; `getZipSecurity()` returns a
/// clone of that handle, so the same object is returned as in Java.
pub struct ZipReaderOptions {
	zip_security: Shared<dyn IJadxZipSecurity>,
	flags: HashSet<ZipReaderFlags>,
}

impl ZipReaderOptions {
	/// Java `public static ZipReaderOptions getDefault()`.
	pub fn get_default() -> ZipReaderOptions {
		// JAVA: new ZipReaderOptions(new JadxZipSecurity(), ZipReaderFlags.none())
		let zip_security: Shared<dyn IJadxZipSecurity> =
			Shared::new(JadxZipSecurity::new()).upcast(|a| a as _);
		// `ZipReaderFlags::none()` already returns the `HashSet<ZipReaderFlags>` typed by
		// OWNERSHIP.tsv, so it is stored directly, as Java stores the set it gets.
		ZipReaderOptions::new(zip_security, ZipReaderFlags::none())
	}

	/// Java `public ZipReaderOptions(IJadxZipSecurity zipSecurity, Set<ZipReaderFlags> flags)`.
	/// Single constructor, not overloaded in OVERLOADS.tsv, so `new`.
	// DIVERGENCE: Java stores the caller's `Set` by reference (`this.flags = flags`), so later
	// caller mutations show through `getFlags()`. This takes the set by value. No in-repo Java
	// caller was found that mutates the set after passing it in (the `ZipReader(Set)` callers pass
	// fresh or `none()` sets), so output is unchanged.
	pub fn new(zip_security: Shared<dyn IJadxZipSecurity>, flags: HashSet<ZipReaderFlags>) -> ZipReaderOptions {
		ZipReaderOptions { zip_security, flags }
	}

	/// Java `public IJadxZipSecurity getZipSecurity()`: returns the same object (handle clone).
	pub fn get_zip_security(&self) -> Shared<dyn IJadxZipSecurity> {
		self.zip_security.clone()
	}

	/// Java `public Set<ZipReaderFlags> getFlags()`: live view of the final field.
	// DIVERGENCE: Java's runtime set is an `EnumSet` (ordinal iteration order), which the
	// OWNERSHIP.tsv `HashSet<ZipReaderFlags>` row does not reproduce. Callers only use
	// `contains()`, so no output depends on the iteration order.
	pub fn get_flags(&self) -> &HashSet<ZipReaderFlags> {
		&self.flags
	}
}
