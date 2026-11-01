// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/utils/KmExt.kt

use jadx_java::java::JStr;

use crate::ext::kotlin_metadata::km::{KmFunction, KmProperty};

// JAVA: inline val KmFunction.shortId: String? get() = signature?.toString()
// (extension property -> free fn with receiver first, PORTING.md 19m)
pub fn short_id(f: &KmFunction) -> Option<JStr> {
	f.get_signature().map(|s| s.to_jstring())
}

// JAVA: inline val KmProperty.shortId: String? get() = fieldSignature?.toString()
// Kotlin overload by receiver type; named with OwnershipGen's suffix rule (PORTING.md 19m).
pub fn short_id_km_property(p: &KmProperty) -> Option<JStr> {
	p.get_field_signature().map(|s| s.to_jstring())
}
