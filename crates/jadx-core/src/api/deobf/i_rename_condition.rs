// Ported from jadx-core/src/main/java/jadx/api/deobf/IRenameCondition.java

use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::ids::{ClassId, FieldId, MethodId, PackageId};

/// Java `public interface IRenameCondition`.
///
/// Interface with open implementors (`AlwaysRename`, `AnyRenameCondition`,
/// `CombineDeobfConditions` in `jadx.api.deobf.impl`), so it is a `trait` (PORTING.md "interface
/// with open impls -> trait"). TYPES.tsv: scope `value`, equality `identity`.
///
/// The Java `shouldRename(PackageNode | ClassNode | FieldNode | MethodNode)` overloads are named by
/// OVERLOADS.tsv (`should_rename_package_node`, `should_rename_class_node`,
/// `should_rename_field_node`, `should_rename_method_node`). The node parameters are arena IDs
/// (`PackageId`, `ClassId`, `FieldId`, `MethodId`), so each method takes `root` to read the node
/// (PORTING.md "value classes take cx or root only if they read IR"; same as `IDecompileScheduler`).
/// The package/field/method conditions only read node data, so the root is taken by shared
/// borrow. `shouldRename(ClassNode)` takes `&mut RootNode`: through `CombineDeobfConditions` it
/// reaches `IDeobfCondition.check(ClassNode)`, and `ExcludeAndroidRClass.isR` mutates the class
/// (`cls.add(AFlag.ANDROID_R_CLASS)`).
///
/// `init(RootNode root)` lets implementors cache state from the root (`CombineDeobfConditions`
/// forwards it to its children), so it takes `&mut self` and `&mut RootNode`.
pub trait IRenameCondition {
	/// Java `void init(RootNode root)`.
	fn init(&mut self, root: &mut RootNode);

	/// Java `boolean shouldRename(PackageNode pkg)`.
	fn should_rename_package_node(&self, root: &RootNode, pkg: PackageId) -> bool;

	/// Java `boolean shouldRename(ClassNode cls)`.
	fn should_rename_class_node(&self, root: &mut RootNode, cls: ClassId) -> bool;

	/// Java `boolean shouldRename(FieldNode fld)`.
	fn should_rename_field_node(&self, root: &RootNode, fld: FieldId) -> bool;

	/// Java `boolean shouldRename(MethodNode mth)`.
	fn should_rename_method_node(&self, root: &RootNode, mth: MethodId) -> bool;
}
