// Ported from jadx-core/src/main/java/jadx/api/deobf/impl/AnyRenameCondition.java

use crate::api::deobf::i_rename_condition::IRenameCondition;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::ids::{ClassId, FieldId, MethodId, PackageId};
use crate::java::jstr::JStr;

/// Java `IDexNode` passed as a *value* to the predicate (`BiPredicate<String, IDexNode>`).
///
/// `IDexNode` has an associated `Id` and no `self` receiver, so it is not dyn-compatible (see the
/// open point in `i_dex_node.rs`). Every value Java passes here is one of the four root arena
/// implementors (`NotificationAttrNode` is abstract), so this is a closed enum over their IDs, the
/// same shape as `ErrorNodeRef` in `errors_counter.rs`. Java identity on the node -> ID equality.
/// A predicate that needs node data (Java `node.root()`, `node.typeName()`, ...) dispatches on the
/// variant with `<XNode as IDexNode>::..(root, id)` using the `&RootNode` passed as the predicate's
/// first argument (the arena equivalent of Java's `node.root()`).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum DexNodeValue {
	Pkg(PackageId),
	Class(ClassId),
	Field(FieldId),
	Method(MethodId),
}

impl From<PackageId> for DexNodeValue {
	fn from(id: PackageId) -> Self {
		DexNodeValue::Pkg(id)
	}
}

impl From<ClassId> for DexNodeValue {
	fn from(id: ClassId) -> Self {
		DexNodeValue::Class(id)
	}
}

impl From<FieldId> for DexNodeValue {
	fn from(id: FieldId) -> Self {
		DexNodeValue::Field(id)
	}
}

impl From<MethodId> for DexNodeValue {
	fn from(id: MethodId) -> Self {
		DexNodeValue::Method(id)
	}
}

/// Java `BiPredicate<String, IDexNode>` held by `AnyRenameCondition.predicate`
/// (OWNERSHIP.tsv: `Box<dyn Fn/*BiPredicate<JStr, IDexNode>*/>`).
/// The extra leading `&RootNode` argument stands in for the root that Java's `IDexNode` carries
/// implicitly (`node.root()`), so a predicate can read node data from the arenas.
pub type RenamePredicate = Box<dyn Fn(&RootNode, JStr, DexNodeValue) -> bool>;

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
		(self.predicate)(root, name, DexNodeValue::Pkg(pkg))
	}

	/// Java `public boolean shouldRename(ClassNode cls)`.
	/// Takes `&mut RootNode` to match the trait: `CombineDeobfConditions` forwards to
	/// `IDeobfCondition::check_class_node`, which mutates the root.
	fn should_rename_class_node(&self, root: &mut RootNode, cls: ClassId) -> bool {
		// JAVA: predicate.test(cls.getAlias(), cls)
		let name: JStr = crate::core::dex::nodes::class_node::ClassNode::get_alias(root, cls);
		(self.predicate)(&*root, name, DexNodeValue::Class(cls))
	}

	/// Java `public boolean shouldRename(FieldNode fld)`.
	fn should_rename_field_node(&self, root: &RootNode, fld: FieldId) -> bool {
		// JAVA: predicate.test(fld.getAlias(), fld)
		let name: JStr = crate::core::dex::nodes::field_node::FieldNode::get_alias(root, fld);
		(self.predicate)(root, name, DexNodeValue::Field(fld))
	}

	/// Java `public boolean shouldRename(MethodNode mth)`.
	fn should_rename_method_node(&self, root: &RootNode, mth: MethodId) -> bool {
		// JAVA: predicate.test(mth.getAlias(), mth)
		let name: JStr = crate::core::dex::nodes::method_node::MethodNode::get_alias(root, mth);
		(self.predicate)(root, name, DexNodeValue::Method(mth))
	}
}
