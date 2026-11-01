// Ported from jadx-plugins/jadx-kotlin-source-debug-extension/src/main/kotlin/jadx/plugins/kotlin/smap/model/SourceInfo.kt

use jadx_java::java::JStr;

/// `data class SourceInfo(val sourceFileName: String?, val pathOrCleanFQN: String, val linesInFile: Int)`
///
/// JAVA: Kotlin's generated `equals` follows the primary-constructor properties in order, which
/// the derived `PartialEq` / `Eq` match. `hashCode` / `toString` / `copy` / `componentN` are
/// never reached (only `FileMapping.toSourceInfo()` builds one), so they are not ported
/// (PORTING.md 19d, "by need").
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SourceInfo {
	source_file_name: Option<JStr>,
	path_or_clean_fqn: JStr,
	lines_in_file: i32,
}

impl SourceInfo {
	/// Primary constructor.
	pub fn new(source_file_name: Option<JStr>, path_or_clean_fqn: JStr, lines_in_file: i32) -> SourceInfo {
		SourceInfo { source_file_name, path_or_clean_fqn, lines_in_file }
	}

	pub fn get_source_file_name(&self) -> Option<&JStr> {
		self.source_file_name.as_ref()
	}

	pub fn get_path_or_clean_fqn(&self) -> &JStr {
		&self.path_or_clean_fqn
	}

	pub fn get_lines_in_file(&self) -> i32 {
		self.lines_in_file
	}
}
