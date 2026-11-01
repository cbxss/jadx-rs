// Ported from jadx-core/src/main/java/jadx/api/gui/tree/ITreeNode.java

use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::java::ext::gui::{Icon, TreeNode};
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
/// `extends javax.swing.tree.TreeNode` (ITreeNode.java:10) maps to the shared-core empty marker
/// trait `java::ext::gui::TreeNode` (PORTING.md "GUI types"); its inherited members are not
/// declared because nothing in scope calls them.
pub trait ITreeNode: TreeNode {
	/// Java `String getID()`: locale independent node identifier.
	fn get_id(&self) -> JStr;

	/// Java `String getName()`: node title.
	fn get_name(&self) -> JStr;

	/// Java `Icon getIcon()`: node icon (ITreeNode.java:25). `javax.swing.Icon` is the uninhabited
	/// shared-core stand-in `java::ext::gui::Icon` (PORTING.md "GUI types"); abstract in Java, so
	/// no default body.
	fn get_icon(&self) -> Icon;

	/// Java `@Nullable ICodeNodeRef getCodeNodeRef()`: related code node reference.
	/// `ICodeNodeRef` is the closed enum `CodeNodeRef` (TYPES.tsv `ref-enum`); `null` is `None`.
	fn get_code_node_ref(&self) -> Option<CodeNodeRef>;
}
