// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/model/KotlinRenameResults.kt

// JAVA: one .kt file with several top-level `data class`es -> one Rust module (PORTING.md 19.a).
// `data class` -> plain struct with pub fields in primary-constructor order (19.b/19.d).
// Generated members by need (19.d): nothing in the plugin compares, hashes or prints these
// values (no `==`, `contains`, set/map key or string template on them), so `equals`,
// `hashCode` and `toString` are not generated. If `equals` is ever needed, write it by hand:
// Java's is not identity (`RegisterArg.equals` compares regNum + sVar, the root nodes compare
// their info), so a derive over `BodyRef<ArgId>` (method, epoch, arena slot) would not match.
// `componentN` destructuring (`list.forEach { (rArg, alias) -> }`) -> struct patterns.

use jadx_core::ir::{ArgId, BodyRef, ClassId, FieldId, MethodId};
use jadx_java::java::JStr;

#[derive(Clone, Debug)]
pub struct ClassAliasRename {
	pub pkg: JStr,
	pub name: JStr,
}

#[derive(Clone, Debug)]
pub struct MethodArgRename {
	// JAVA: `val rArg: RegisterArg` -> body-scoped `ArgId` held outside its body:
	// `KotlinMetadataUtils.mapMethodArgs` collects `argRegs` of every method of the class and the
	// decompile pass renames them later from the class visitor, so the ref names its method
	// (`BodyRef`, epoch checked on use).
	pub r_arg: BodyRef<ArgId>,
	pub alias: JStr,
}

#[derive(Clone, Debug)]
pub struct FieldRename {
	pub field: FieldId,
	pub alias: JStr,
}

#[derive(Clone, Debug)]
pub struct CompanionRename {
	pub field: FieldId,
	pub cls: ClassId,
	pub hide: bool,
}

#[derive(Clone, Debug)]
pub struct ToStringRename {
	pub cls: ClassId,
	// JAVA: `val clsAlias: String?` -> `Option<JStr>` (19.e).
	pub cls_alias: Option<JStr>,
	// JAVA: `val fields: List<FieldRename>` (read-only Kotlin list built by `map` in
	// ToStringParser.parse, never mutated or shared) -> owned `Vec`.
	pub fields: Vec<FieldRename>,
}

#[derive(Clone, Debug)]
pub struct MethodRename {
	pub mth: MethodId,
	pub alias: JStr,
}
