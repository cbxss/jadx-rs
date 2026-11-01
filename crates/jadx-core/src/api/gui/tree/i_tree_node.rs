// Ported from jadx-core/src/main/java/jadx/api/gui/tree/ITreeNode.java

use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::java::JStr;

/// Java `public interface ITreeNode extends javax.swing.tree.TreeNode`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`). Its
/// TYPES.tsv row has scope `value`, equality `identity` and an empty Rust column, so a stored or
/// returned reference to an `ITreeNode` is `Shared<dyn ITreeNode>` (PORTING.md rule 9). The
/// implementors live in jadx-gui, which is out of scope, and TYPES.tsv lists none.
///
/// No fields and no overloads (OVERLOADS.tsv has no row for this interface), so every member
/// keeps its plain snake_case name. Members are in Java order.
///
/// todo!("ITreeNode.java:10: extends javax.swing.tree.TreeNode, which has no TYPES.tsv row and no
/// shared-core type; the inherited members getChildAt, getChildCount, getParent, getChildIndex,
/// getAllowsChildren, isLeaf and children are not declared, and no supertrait is written"). A
/// Rust supertrait cannot be a `todo!`, so this marker is a comment. Tracked in guide_gaps.
pub trait ITreeNode {
	/// Java `String getID()`: locale independent node identifier.
	fn get_id(&self) -> JStr;

	/// Java `String getName()`: node title.
	fn get_name(&self) -> JStr;

	/// Java `Icon getIcon()`: node icon (ITreeNode.java:25).
	///
	/// todo!("ITreeNode.java:25: javax.swing.Icon has no TYPES.tsv row and no shared-core type;
	/// the return type `Icon` is unresolved and will not compile until a shared type is declared").
	/// Tracked in guide_gaps. No placeholder type is invented here.
	fn get_icon(&self) -> Icon;

	/// Java `@Nullable ICodeNodeRef getCodeNodeRef()`: related code node reference.
	/// `ICodeNodeRef` is the closed enum `CodeNodeRef` (TYPES.tsv `ref-enum`); `null` is `None`.
	fn get_code_node_ref(&self) -> Option<CodeNodeRef>;
}
