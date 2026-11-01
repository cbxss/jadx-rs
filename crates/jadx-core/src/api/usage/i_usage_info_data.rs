// Ported from jadx-core/src/main/java/jadx/api/usage/IUsageInfoData.java

use crate::api::usage::i_usage_info_visitor::IUsageInfoVisitor;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::{ClassId, Shared};

/// Java `public interface IUsageInfoData`.
///
/// Interface with open implementors (`UsageInfo`), so it is a `trait` (PORTING.md: interface with
/// open impls -> `trait`). TYPES.tsv: scope `value`, equality `identity`, implementors `UsageInfo`.
///
/// `UsageInfo` holds its `RootNode` as a borrowed field (`root` in OWNERSHIP.tsv, rust column
/// `/*&RootNode param*/`), so the root is passed to each member instead of being stored in the
/// trait. `apply` and `applyForClass` write the usage results into the root's class, method and
/// field nodes (`setDependencies`, `setUseIn`, ...), so they take `root: &mut RootNode`.
/// `visitUsageData` only reads the usage data and calls the visitor, so it takes `&RootNode`.
///
/// The `visitor` parameter is an interface with identity equality and an empty Rust column in
/// TYPES.tsv, so it is `Shared<dyn IUsageInfoVisitor>` (PORTING.md resolved question 9).
///
/// `applyForClass(ClassNode cls)` takes the class by its arena ID (`ClassId`).
///
/// The usage sets are read-only inside these members (`visit`, `getOrDefault`, `forEach`), so
/// they take `&self`.
pub trait IUsageInfoData {
	/// Java `void apply()`.
	fn apply(&self, root: &mut RootNode);

	/// Java `void applyForClass(ClassNode cls)`.
	fn apply_for_class(&self, root: &mut RootNode, cls: ClassId);

	/// Java `void visitUsageData(IUsageInfoVisitor visitor)`.
	fn visit_usage_data(&self, root: &RootNode, visitor: Shared<dyn IUsageInfoVisitor>);
}
