// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/model/KotlinMetadataConsts.kt

// JAVA: `object KotlinMetadataConsts { const val ... }` -> module-level statics (PORTING.md 19.c);
// String `const val` follows the `static final String` pattern (`LazyLock<JStr>`).

use std::sync::LazyLock;

use jadx_java::java::JStr;

pub static KOTLIN_METADATA_ANNOTATION: LazyLock<JStr> = LazyLock::new(|| JStr::from("Lkotlin/Metadata;"));
pub static KOTLIN_METADATA_K_PARAMETER: LazyLock<JStr> = LazyLock::new(|| JStr::from("k"));
pub static KOTLIN_METADATA_D1_PARAMETER: LazyLock<JStr> = LazyLock::new(|| JStr::from("d1"));
pub static KOTLIN_METADATA_D2_PARAMETER: LazyLock<JStr> = LazyLock::new(|| JStr::from("d2"));
pub static KOTLIN_METADATA_MV_PARAMETER: LazyLock<JStr> = LazyLock::new(|| JStr::from("mv"));
pub static KOTLIN_METADATA_XS_PARAMETER: LazyLock<JStr> = LazyLock::new(|| JStr::from("xs"));
pub static KOTLIN_METADATA_PN_PARAMETER: LazyLock<JStr> = LazyLock::new(|| JStr::from("pn"));
pub static KOTLIN_METADATA_XI_PARAMETER: LazyLock<JStr> = LazyLock::new(|| JStr::from("xi"));
