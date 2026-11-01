// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/ICodeNode.java

use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::access_info::AccessInfo;
use crate::core::dex::nodes::i_dex_node::IDexNode;
use crate::core::dex::nodes::i_usage_info_node::IUsageInfoNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::ClassId;

/// Java `public interface ICodeNode extends IDexNode, IAttributeNode, IUsageInfoNode, ICodeNodeRef`
/// (open implementors -> Rust trait).
///
/// Implementors: `ClassNode`, `MethodNode`, `FieldNode` (the abstract `NotificationAttrNode` gets
/// its implementation through those subclasses).
///
/// Supertraits: `IDexNode`, `IAttributeNode`, `IUsageInfoNode` are declared as trait bounds.
/// `ICodeNodeRef` is not: in this port it is the closed-sum enum `CodeNodeRef`
/// (`api/metadata/i_code_node_ref.rs`), not a trait, so a trait bound cannot name it. Callers that
/// need `ICodeNodeRef` behavior go through `CodeNodeRef`; see guide_gaps in the port report.
///
/// Three supertraits each declare an associated `type Id` (`IRenameNode` via `IDexNode`,
/// `IDexNode`, `IUsageInfoNode`), so an unqualified `Self::Id` would be ambiguous. Every member
/// names the identity type as `<Self as IDexNode>::Id`; all three declare the same implementor
/// identity type, so the choice does not change the meaning.
///
/// TYPES.tsv scope `value`. The implementors are root-scope arena nodes addressed by ID, so the
/// members follow the `IDexNode` / `IUsageInfoNode` convention: each member is an associated
/// function taking `root` plus `this`. A `&self` method could not reach the `RootNode` that owns
/// the node's fields.
pub trait ICodeNode: IDexNode + IAttributeNode + IUsageInfoNode {
	/// Java `ClassNode getDeclaringClass()`.
	///
	/// Returns `None` where Java returns `null`. `ClassNode.getDeclaringClass()` is
	/// `isInner() ? parentClass : null`, so a top-level class yields `None`. `MethodNode` and
	/// `FieldNode` return `parentClass` unconditionally, so they yield `Some`.
	fn get_declaring_class(root: &RootNode, this: <Self as IDexNode>::Id) -> Option<ClassId>;

	/// Java `AccessInfo getAccessFlags()`.
	///
	/// Returns `None` where Java returns `null`. OWNERSHIP.tsv `ClassNode.accessFlags` is
	/// `Option<AccessInfo>` ("default null (not set in every constructor)"), so `ClassNode` yields
	/// `None` when the field was never set. `FieldNode` and `MethodNode` always yield `Some`.
	/// Java callers that dereference the result without a null check map to `.expect("NPE…")` at
	/// the call site.
	fn get_access_flags(root: &RootNode, this: <Self as IDexNode>::Id) -> Option<AccessInfo>;

	/// Java `void setAccessFlags(AccessInfo newAccessFlags)`.
	///
	/// The parameter is `AccessInfo`, not `Option`: none of the 12 `setAccessFlags(..)` call sites in
	/// jadx-core passes a `null` literal, and every computed argument is built from `AccessInfo`. Implementors
	/// store `Some(new_access_flags)` into their `Option` field (`ClassNode`) or assign it directly
	/// (`FieldNode`, `MethodNode`).
	fn set_access_flags(root: &mut RootNode, this: <Self as IDexNode>::Id, new_access_flags: AccessInfo);
}
