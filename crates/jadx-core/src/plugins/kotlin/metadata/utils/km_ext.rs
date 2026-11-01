// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/utils/KmExt.kt

use crate::ext::kotlin_metadata_jvm::{KmFunction, KmProperty};
use crate::java::JStr;

/// Kotlin `inline val KmFunction.shortId: String? get() = signature?.toString()`.
pub fn km_function_short_id(f: &KmFunction) -> Option<JStr> {
	f.signature.as_ref().map(|s| s.to_jstring())
}

/// Kotlin `inline val KmProperty.shortId: String? get() = fieldSignature?.toString()`.
pub fn km_property_short_id(p: &KmProperty) -> Option<JStr> {
	p.field_signature.as_ref().map(|s| s.to_jstring())
}
