// Ported from jadx-core/src/main/java/jadx/api/deobf/impl/AnyRenameCondition.java

use crate::api::deobf::i_rename_condition::IRenameCondition;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::ids::{ClassId, FieldId, MethodId, PackageId};
use crate::java::jstr::JStr;

/// Placeholder for Java `IDexNode` passed as a *value* to the predicate (`BiPredicate<String,
/// IDexNode>`). Uninhabited on purpose: the value type is an open point in `i_dex_node.rs`
/// (`IDexNode` has an associated `Id` and no `self`, so it is not dyn-compatible). Every
/// construction site is a `todo!` until the guide decides the representation (guide gap).
pub enum DexNodeValue {}

/// Java `BiPredicate<String, IDexNode>` held by `AnyRenameCondition.predicate`
/// (OWNERSHIP.tsv: `Box<dyn Fn/*BiPredicate<JStr, IDexNode>*/>`).
pub type RenamePredicate = Box<dyn Fn(JStr, DexNodeValue) -> bool>;

/// Java `public class AnyRenameCondition implements IRenameCondition`.
///
/// TYPES.tsv: scope `value`, equality `identity`. Single constructor, so `new`.
pub struct AnyRenameCondition {
	/// Java `private final BiPredicate<String, IDexNode> predicate;`
	predicate: RenamePredicate,
}

impl AnyRenameCondition {
	/// Java `public AnyRenameCondition(BiPredicate<String, IDexNode> predicate)`.
	pub fn new(predicate: RenamePredicate) -> AnyRenameCondition {
		AnyRenameCondition { predicate }
	}
}

impl IRenameCondition for AnyRenameCondition {
	/// Java `public void init(RootNode root) {}`.
	fn init(&mut self, _root: &mut RootNode) {}

	/// Java `public boolean shouldRename(PackageNode pkg)`.
	fn should_rename_package_node(&self, root: &RootNode, pkg: PackageId) -> bool {
		// JAVA: predicate.test(pkg.getAliasPkgInfo().getName(), pkg)
		let name: JStr = root.arenas.packages[pkg].get_alias_pkg_info().get_name();
		(self.predicate)(
			name,
			todo!("AnyRenameCondition.java:27: IDexNode value for PackageNode (open point in i_dex_node.rs)"),
		)
	}

	/// Java `public boolean shouldRename(ClassNode cls)`.
	fn should_rename_class_node(&self, root: &RootNode, cls: ClassId) -> bool {
		// JAVA: predicate.test(cls.getAlias(), cls)
		let name: JStr = crate::core::dex::nodes::class_node::ClassNode::get_alias(root, cls);
		(self.predicate)(
			name,
			todo!("AnyRenameCondition.java:32: IDexNode value for ClassNode (open point in i_dex_node.rs)"),
		)
	}

	/// Java `public boolean shouldRename(FieldNode fld)`.
	fn should_rename_field_node(&self, root: &RootNode, fld: FieldId) -> bool {
		// JAVA: predicate.test(fld.getAlias(), fld)
		let name: JStr = crate::core::dex::nodes::field_node::FieldNode::get_alias(root, fld);
		(self.predicate)(
			name,
			todo!("AnyRenameCondition.java:37: IDexNode value for FieldNode (open point in i_dex_node.rs)"),
		)
	}

	/// Java `public boolean shouldRename(MethodNode mth)`.
	fn should_rename_method_node(&self, root: &RootNode, mth: MethodId) -> bool {
		// JAVA: predicate.test(mth.getAlias(), mth)
		let name: JStr = crate::core::dex::nodes::method_node::MethodNode::get_alias(root, mth);
		(self.predicate)(
			name,
			todo!("AnyRenameCondition.java:42: IDexNode value for MethodNode (open point in i_dex_node.rs)"),
		)
	}
}
