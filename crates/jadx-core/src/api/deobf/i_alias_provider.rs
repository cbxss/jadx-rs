// Ported from jadx-core/src/main/java/jadx/api/deobf/IAliasProvider.java

use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::ids::{ClassId, FieldId, MethodId, PackageId};
use crate::java::JStr;

/// Java `public interface IAliasProvider`.
///
/// Interface with open implementors (`DeobfAliasProvider` in `jadx.core.deobf`), so it is a
/// `trait` (PORTING.md "interface with open impls -> trait"). TYPES.tsv: scope `value`, equality
/// `identity`, implementors `DeobfAliasProvider`.
///
/// The four `forX` methods return a new `String`, so they return `JStr` (UTF-16). Each takes the
/// node as its arena ID (`PackageId`, `ClassId`, `FieldId`, `MethodId`) and `root` to read it
/// (PORTING.md "value classes take cx or root only if they read IR"; same as `IRenameCondition`).
/// The implementor only reads node data from the root, so it is taken by shared borrow.
///
/// The `forX` methods take `&mut self`: `DeobfAliasProvider` advances its per-kind index counters
/// on every call. `init` and `initIndexes` also take `&mut self` because the implementor stores
/// the max length and indexes.
///
/// OVERLOADS.tsv has no overloads for this interface, so the Java names are snake_case.
pub trait IAliasProvider {
	/// Java `default void init(RootNode root)`: optional, empty by default.
	fn init(&mut self, root: &mut RootNode) {
		// optional
	}

	/// Java `String forPackage(PackageNode pkg)`.
	fn for_package(&mut self, root: &RootNode, pkg: PackageId) -> JStr;

	/// Java `String forClass(ClassNode cls)`.
	fn for_class(&mut self, root: &RootNode, cls: ClassId) -> JStr;

	/// Java `String forField(FieldNode fld)`.
	fn for_field(&mut self, root: &RootNode, fld: FieldId) -> JStr;

	/// Java `String forMethod(MethodNode mth)`.
	fn for_method(&mut self, root: &RootNode, mth: MethodId) -> JStr;

	/// Java `default void initIndexes(int pkg, int cls, int fld, int mth)`: optional method to set
	/// initial max indexes loaded from mapping. Empty by default.
	fn init_indexes(&mut self, pkg: i32, cls: i32, fld: i32, mth: i32) {
		// optional
	}
}
