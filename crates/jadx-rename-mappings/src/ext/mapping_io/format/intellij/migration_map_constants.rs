// Ported from mapping-io 0.8.0 net/fabricmc/mappingio/format/intellij/MigrationMapConstants.java
//! `MigrationMapConstants` (final class, private constructor) → module statics, in the style of
//! `mapping_util` (`static final String` → `LazyLock<JStr>`). Values checked with
//! `javap -constants` against the 0.8.0 jar.

use std::sync::LazyLock;

use jadx_java::java::JStr;

/// `ORDER_KEY = "migrationmap:order"`.
pub static ORDER_KEY: LazyLock<JStr> = LazyLock::new(|| JStr::from("migrationmap:order"));
/// `MISSING_NAME = "Unnamed migration map"`.
pub static MISSING_NAME: LazyLock<JStr> = LazyLock::new(|| JStr::from("Unnamed migration map"));
/// `DEFAULT_ORDER = "0"`.
pub static DEFAULT_ORDER: LazyLock<JStr> = LazyLock::new(|| JStr::from("0"));

#[cfg(test)]
mod tests {
	use super::*;

	/// Expected values from `javap -constants net.fabricmc.mappingio.format.intellij.MigrationMapConstants`
	/// on mapping-io-0.8.0.jar.
	#[test]
	fn constants_match_jar() {
		assert_eq!(*ORDER_KEY, JStr::from("migrationmap:order"));
		assert_eq!(*MISSING_NAME, JStr::from("Unnamed migration map"));
		assert_eq!(*DEFAULT_ORDER, JStr::from("0"));
	}
}
