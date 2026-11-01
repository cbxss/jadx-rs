// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/IUsageInfoNode.java

use crate::core::dex::nodes::root_node::RootNode;
use crate::java::JList;

/// Java `public interface IUsageInfoNode` (open implementors -> Rust trait).
///
/// Implementors: `ClassNode`, `MethodNode`, `FieldNode`. TYPES.tsv also lists `NotificationAttrNode`:
/// that abstract base declares no `getUseIn` of its own (Java gets the implementation through its
/// concrete subclasses), so the TYPES.tsv row maps to no separate Rust impl.
///
/// Java `List<? extends ICodeNode> getUseIn()` names a wildcard element type. Rust has no wildcard,
/// so the element is the associated type `UseIn`, chosen by each implementor: `ClassNode` ->
/// `ClassId`, `MethodNode` / `FieldNode` -> `MethodId` (OWNERSHIP.tsv `useIn` / `useInMth`). The
/// `ICodeNode` bound on the element is not written yet: `TYPES.tsv` has no Rust column for
/// `ICodeNode` (see guide_gaps in the port report). When `ICodeNode` is ported, `IUsageInfoNode`
/// becomes its supertrait and `UseIn` takes that bound.
///
/// The `useIn` / `useInMth` fields are root-scope (OWNERSHIP.tsv), so the members follow the
/// root-scope convention (PORTING.md "Calling convention"), the same as `IDexNode`: `type Id` is
/// the implementor's identity type, and each member is an associated function taking `root` plus
/// `this: Self::Id`. A `&self` method could not reach the `RootNode` that owns these fields.
///
/// The getter returns the node's internal list as a live view (PORTING.md "Lists returned by
/// getters"), so it is `&[UseIn]`. Java callers mutate that list in place (`ListUtils.safeRemove` /
/// `ListUtils.safeAdd` in `ProcessAnonymous`, `FieldNode.addUseIn`), so the trait also declares the
/// `_mut` twin (PORTING.md "Resolved questions" 1), returning `JList` because the Java fields start as
/// `Collections.emptyList()` (immutable until `setUseIn`; PORTING.md rule 17e). Callers that mutate use `get_use_in_mut`; the
/// `&[UseIn]` getter is for read-only callers.
pub trait IUsageInfoNode {
	/// Identity type of the implementing arena node.
	type Id: Copy;

	/// Element type of the Java wildcard `List<? extends ICodeNode>`.
	type UseIn;

	/// Java `List<? extends ICodeNode> getUseIn()`.
	fn get_use_in<'a>(root: &'a RootNode, this: Self::Id) -> &'a [Self::UseIn];

	/// Mutable twin of `get_use_in`, for Java callers that mutate the returned list in place.
	fn get_use_in_mut<'a>(root: &'a mut RootNode, this: Self::Id) -> &'a mut JList<Self::UseIn>;
}
