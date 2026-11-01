// Ported from jadx-plugins/jadx-kotlin-source-debug-extension/src/main/kotlin/jadx/plugins/kotlin/smap/model/ClassAliasRename.kt

use jadx_java::java::JStr;

// JAVA: Kotlin `data class ClassAliasRename(val pkg: String, val name: String)` (PORTING.md 19d).
// Generated `equals` over (pkg, name) -> `PartialEq`/`Eq`; `hashCode`/`toString`/`copy` are never
// reached by the plugin, so they are not generated.
#[derive(Clone, PartialEq, Eq)]
pub struct ClassAliasRename {
    pkg: JStr,
    name: JStr,
}

impl ClassAliasRename {
    pub fn new(pkg: JStr, name: JStr) -> Self {
        ClassAliasRename { pkg, name }
    }

    // JAVA: `val pkg` -> JVM accessor `getPkg()` (PORTING.md 19b).
    pub fn get_pkg(&self) -> &JStr {
        &self.pkg
    }

    // JAVA: `val name` -> JVM accessor `getName()`.
    pub fn get_name(&self) -> &JStr {
        &self.name
    }
}
