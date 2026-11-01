// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/IPackageUpdate.java

use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::PackageId;

/// Java `public interface IPackageUpdate` (`void onParentPackageUpdate(PackageNode updatedPkg)`).
///
/// TYPES.tsv: scope `value`, equality `java`, implementors `ClassNode,PackageNode`. Both
/// implementors are root-scope arena nodes addressed by ID (`ClassId`, `PackageId`), and the
/// implementations change root data (`ClassInfo.changePkg`, `PackageNode.aliasPkgInfo`), so the
/// member takes `root: &mut RootNode` plus the implementor's ID, not `&mut self`: a `&mut self`
/// borrow of the arena element would overlap the `&mut RootNode` the body needs. This is the
/// arena calling convention (`SsaVar::use_(cx, this: SsaVarId, ..)`), with the ID type supplied
/// by each implementor through `type Id`. Each implementor's body lives in its own file
/// (`class_node.rs`, `package_node.rs`); `PackageNode::update_packages` calls it through
/// `<ClassNode as IPackageUpdate>::on_parent_package_update` / `<PackageNode as ...>`.
pub trait IPackageUpdate {
	/// Identity type of the implementing arena node (`ClassId` for `ClassNode`, `PackageId` for
	/// `PackageNode`).
	type Id: Copy;

	/// Java `void onParentPackageUpdate(PackageNode updatedPkg)`.
	fn on_parent_package_update(root: &mut RootNode, this: Self::Id, updated_pkg: PackageId);
}
