// Ported from jadx-core/src/main/java/jadx/api/data/IRenameNode.java

use crate::core::dex::nodes::root_node::RootNode;
use crate::java::jstr::JStr;

/// Java `public interface IRenameNode`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity|java`; implementors `PackageNode`,
/// `NotificationAttrNode`, `ClassNode`, `FieldNode`, `MethodNode`.
///
/// The only member is `void rename(String newName)`, overloaded in OVERLOADS.tsv as
/// `rename_string`. Java `String` parameter by value -> `JStr` taken by value (immutable).
///
/// The implementors are root-scope arena nodes addressed by ID, and their Java `rename` reads and
/// writes root data (`ClassNode.rename` builds a `ClassInfo` through `root`, `MethodNode.rename` and
/// `FieldNode.rename` set aliases on `MethodInfo`/`FieldInfo` in the root arenas, `PackageNode.rename`
/// updates package state). A `&mut self` receiver cannot reach that data, so the members follow the
/// `IPackageUpdate` / `IDexNode` convention: `type Id` is the implementor's identity type
/// (`ClassId`, `MethodId`, `FieldId`, `PackageId`), and the member is an associated function taking
/// `root` plus `this: Self::Id`. Each implementor applies its own Java `rename()` logic. For
/// example, `PackageNode`'s `rename_string` delegates to `rename_string_boolean(root, this, new_name,
/// true)` (PackageNode.java:68-70).
pub trait IRenameNode {
	/// Identity type of the implementing arena node.
	type Id: Copy;

	/// Java `void rename(String newName)`.
	fn rename_string(root: &mut RootNode, this: Self::Id, new_name: JStr);
}
