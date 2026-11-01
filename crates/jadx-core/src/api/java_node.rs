// Ported from jadx-core/src/main/java/jadx/api/JavaNode.java

use crate::api::java_class::JavaClass;
use crate::api::metadata::i_code_annotation::ICodeAnnotation;
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::Shared;
use crate::java::{JList, JStr};

/// Java `public interface JavaNode`.
///
/// Interface with open implementors (`JavaClass`, `JavaField`, `JavaMethod`, `JavaPackage`,
/// `JavaVariable`), so it is a `trait` (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv gives it `value` scope and `java` equality with an empty Rust column. The
/// implementors declare their own `equals` / `hashCode` / `toString`, so the interface declares
/// none of them.
///
/// Calling convention: every implementor is a value type (`&self`). A method takes `root` only
/// when its Java body reads or writes root-scope data (`ClassNode`, `FieldNode`, `MethodNode`,
/// `PackageNode`, their infos, the decompiler). `get_code_node_ref` and `get_declaring_class` read
/// no IR and take no `root`.
///
/// Java `List<JavaNode>` results are fresh lists built by `JadxDecompiler::convert_nodes`, which
/// takes `&mut RootNode` (it may convert and cache nodes) and returns owned handles, so they are
/// `JList<Box<dyn JavaNode>>`. Java `@Nullable` results (JavaPackage
/// returns null for `getDeclaringClass` / `getTopParentClass`, JavaVariable returns null from
/// `getName` after `removeAlias`) are `Option`.
pub trait JavaNode {
	/// Java `ICodeNodeRef getCodeNodeRef()`. Returns the closed sum `CodeNodeRef`
	/// (TYPES.tsv `ref-enum`); each implementor returns its own variant (`JavaClass` ->
	/// `Class`, `JavaField` -> `Field`, `JavaMethod` -> `Method`, `JavaPackage` -> `Pkg`,
	/// `JavaVariable` -> `Var`).
	fn get_code_node_ref(&self) -> CodeNodeRef;

	/// Java `String getName()`. `JavaVariable.getName()` is `@Nullable`, so `Option`.
	fn get_name(&self, root: &RootNode) -> Option<JStr>;

	/// Java `String getFullName()`.
	fn get_full_name(&self, root: &RootNode) -> JStr;

	/// Java `JavaClass getDeclaringClass()`. `JavaPackage` returns null, so `Option`.
	fn get_declaring_class(&self) -> Option<&JavaClass>;

	/// Java `JavaClass getTopParentClass()`. `JavaPackage` returns null, so `Option`. The result
	/// is `this` or an ancestor reached through `getCodeParent()`, which may convert (and cache) a
	/// class node in the decompiler, so it takes `&mut RootNode` and returns a `JavaClass` handle
	/// clone (same Java object: its state is shared), matching `JavaClass::get_top_parent_class`.
	fn get_top_parent_class(&self, root: &mut RootNode) -> Option<JavaClass>;

	/// Java `int getDefPos()`.
	fn get_def_pos(&self, root: &RootNode) -> i32;

	/// Java `List<JavaNode> getUseIn()`. Returns a fresh list (`convertNodes(..)`, a singleton
	/// list, or an empty `ArrayList`) of owned node handles. Matches
	/// `JadxDecompiler::convert_nodes(.., root: &mut RootNode, ..) -> JList<Box<dyn JavaNode>>`.
	fn get_use_in(&self, root: &mut RootNode) -> JList<Box<dyn JavaNode>>;

	/// Java `void removeAlias()`. Mutates root-scope info (`ClassInfo`, `FieldInfo`, `MethodInfo`,
	/// `PackageInfo`) or `VarNode`, so it takes `&mut RootNode` and `&self`.
	fn remove_alias(&self, root: &mut RootNode);

	/// Java `boolean isOwnCodeAnnotation(ICodeAnnotation ann)`. `ann` is not stored, so it is
	/// borrowed. The implementors compare it with `ann.equals(cls)` / `ann.equals(field)` /
	/// `ann.equals(mth)`, which reads root-scope info, so `root` is taken.
	fn is_own_code_annotation(&self, root: &RootNode, ann: &Shared<dyn ICodeAnnotation>) -> bool;
}
