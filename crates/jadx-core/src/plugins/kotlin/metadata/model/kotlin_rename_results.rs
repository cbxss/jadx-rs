// Ported from jadx-plugins/jadx-kotlin-metadata/src/main/kotlin/jadx/plugins/kotlin/metadata/model/KotlinRenameResults.kt

use crate::ir::{ArgId, ClassId, FieldId, MethodId};
use crate::java::JStr;

/// Kotlin `data class ClassAliasRename(val pkg: String, val name: String)`.
#[derive(Clone, PartialEq, Eq)]
pub struct ClassAliasRename {
	pub pkg: JStr,
	pub name: JStr,
}

/// Kotlin `data class MethodArgRename(val rArg: RegisterArg, val alias: String)`.
/// `rArg` lives in the body of the method it was taken from.
#[derive(Clone)]
pub struct MethodArgRename {
	pub r_arg: ArgId,
	pub alias: JStr,
}

/// Kotlin `data class FieldRename(val field: FieldNode, val alias: String)`.
#[derive(Clone)]
pub struct FieldRename {
	pub field: FieldId,
	pub alias: JStr,
}

/// Kotlin `data class CompanionRename(val field: FieldNode, val cls: ClassNode, val hide: Boolean)`.
#[derive(Clone)]
pub struct CompanionRename {
	pub field: FieldId,
	pub cls: ClassId,
	pub hide: bool,
}

/// Kotlin `data class ToStringRename(val cls: ClassNode, val clsAlias: String?, val fields: List<FieldRename>)`.
#[derive(Clone)]
pub struct ToStringRename {
	pub cls: ClassId,
	pub cls_alias: Option<JStr>,
	pub fields: Vec<FieldRename>,
}

/// Kotlin `data class MethodRename(val mth: MethodNode, val alias: String)`.
#[derive(Clone)]
pub struct MethodRename {
	pub mth: MethodId,
	pub alias: JStr,
}
