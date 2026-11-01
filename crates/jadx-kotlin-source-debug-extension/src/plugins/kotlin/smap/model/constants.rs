// Ported from jadx-plugins/jadx-kotlin-source-debug-extension/src/main/kotlin/jadx/plugins/kotlin/smap/model/Constants.kt

use std::sync::LazyLock;

use jadx_java::java::JStr;

// JAVA: `object Constants { const val ... }` -> module-level static (PORTING.md 19c); a String
// `const val` follows the `static final String` pattern (`LazyLock<JStr>`).
/// Kotlin `const val KOTLIN_SOURCE_DEBUG_EXTENSION = "Lkotlin/jvm/internal/SourceDebugExtension;"`
pub static KOTLIN_SOURCE_DEBUG_EXTENSION: LazyLock<JStr> =
	LazyLock::new(|| JStr::from("Lkotlin/jvm/internal/SourceDebugExtension;"));
