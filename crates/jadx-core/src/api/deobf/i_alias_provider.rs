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
/// The four `forX` methods return a nullable `String` (e.g. the `DeobfPresets` anonymous provider
/// returns `pkgPresetMap.get(...)`, and callers check `alias != null`), so they return
/// `Option<JStr>` (UTF-16). Each takes the node as its arena ID (`PackageId`, `ClassId`,
/// `FieldId`, `MethodId`) and `root` to read it (PORTING.md "value classes take cx or root only
/// if they read IR"; same as `IRenameCondition`). `for_package`, `for_field` and `for_method` only
/// read node data, so they take `&RootNode`; `for_class` takes `&mut RootNode` because
/// `DeobfAliasProvider.forClass` -> `getBaseName` -> `RootNode.resolveClass(ArgType)` can intern a
/// `ClassInfo`.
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
	fn for_package(&mut self, root: &RootNode, pkg: PackageId) -> Option<JStr>;

	/// Java `String forClass(ClassNode cls)`.
	fn for_class(&mut self, root: &mut RootNode, cls: ClassId) -> Option<JStr>;

	/// Java `String forField(FieldNode fld)`.
	fn for_field(&mut self, root: &RootNode, fld: FieldId) -> Option<JStr>;

	/// Java `String forMethod(MethodNode mth)`.
	fn for_method(&mut self, root: &RootNode, mth: MethodId) -> Option<JStr>;

	/// Java `default void initIndexes(int pkg, int cls, int fld, int mth)`: optional method to set
	/// initial max indexes loaded from mapping. Empty by default.
	fn init_indexes(&mut self, pkg: i32, cls: i32, fld: i32, mth: i32) {
		// optional
	}
}
