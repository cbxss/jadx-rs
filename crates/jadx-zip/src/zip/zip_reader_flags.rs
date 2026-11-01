// Ported from jadx-commons/jadx-zip/src/main/java/jadx/zip/ZipReaderFlags.java

use jadx_java::java::hash::{identity_hash_stand_in, JavaHash};
use jadx_java::java::util::{HashSet, JavaEnum};
use jadx_java::java::JStr;

/// Java `public enum ZipReaderFlags`. Equality is Java enum identity (`==`), i.e. variant
/// equality. Java `hashCode` is identity-based (TYPES.tsv `enum(identity-hash)`); `JavaHash` is
/// implemented with `identity_hash_stand_in(ordinal)` because `OWNERSHIP.tsv` types the
/// `flags` fields as `HashSet<ZipReaderFlags>`, which requires a `JavaHash` key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
pub enum ZipReaderFlags {
	/// Search all local file headers by signature without reading
	/// 'central directory' and 'end of central directory' entries
	IGNORE_CENTRAL_DIR_ENTRIES,

	/// Enable additional checks to verify zip data and report possible tampering
	REPORT_TAMPERING,

	/// Use fallback (java built-in implementation) parser as default.
	/// Custom implementation will be used for '*.apk' files only.
	FALLBACK_AS_DEFAULT,

	/// Use only jadx custom parser and do not switch to fallback on errors.
	DONT_USE_FALLBACK,
}

impl JavaEnum for ZipReaderFlags {
	const VALUES: &'static [Self] = &[
		ZipReaderFlags::IGNORE_CENTRAL_DIR_ENTRIES,
		ZipReaderFlags::REPORT_TAMPERING,
		ZipReaderFlags::FALLBACK_AS_DEFAULT,
		ZipReaderFlags::DONT_USE_FALLBACK,
	];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl JavaHash for ZipReaderFlags {
	// JAVA-NONDET: Java `Enum.hashCode()` is identity-based and varies per JVM run; this is the
	// ordinal stand-in. Only iteration order of a HashSet of these depends on it, and the
	// `flags` sets are only queried with `contains()`.
	fn java_hash(&self) -> i32 {
		identity_hash_stand_in(self.ordinal())
	}
}

impl ZipReaderFlags {
	/// Java `public static Set<ZipReaderFlags> none()`: `EnumSet.noneOf(ZipReaderFlags.class)`.
	/// Returns an empty set typed as `HashSet`, the Rust type OWNERSHIP.tsv gives every
	/// `Set<ZipReaderFlags>` field and parameter (`ZipReaderOptions.flags`,
	/// `JadxZipParser.flags`, `ZipReader(Set)`). The runtime `EnumSet` is not reproduced: the set
	/// is empty here, so no iteration order is observable at this point.
	pub fn none() -> HashSet<ZipReaderFlags> {
		HashSet::new()
	}

	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			ZipReaderFlags::IGNORE_CENTRAL_DIR_ENTRIES => "IGNORE_CENTRAL_DIR_ENTRIES",
			ZipReaderFlags::REPORT_TAMPERING => "REPORT_TAMPERING",
			ZipReaderFlags::FALLBACK_AS_DEFAULT => "FALLBACK_AS_DEFAULT",
			ZipReaderFlags::DONT_USE_FALLBACK => "DONT_USE_FALLBACK",
		}
	}

	/// Java `Enum.toString()` (not overridden in ZipReaderFlags, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}
