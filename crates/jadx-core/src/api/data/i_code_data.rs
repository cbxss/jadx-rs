// Ported from jadx-core/src/main/java/jadx/api/data/ICodeData.java

use crate::api::data::i_code_comment::ICodeComment;
use crate::api::data::i_code_rename::ICodeRename;
use crate::ir::Shared;

/// Java `public interface ICodeData`. Open implementors (`JadxCodeData`, plugins) -> `trait`.
///
/// TYPES.tsv: scope `value`, equality `identity`, empty Rust column, so a value of this type is
/// held as `Shared<dyn ICodeData>` (PORTING.md resolved question 9). The implementor-side fields
/// (`JadxCodeData.comments` / `renames`) live in `impl_/jadx_code_data.rs`.
///
/// The interface declares no default bodies, so every method is required. The trait stays
/// object-safe (`dyn ICodeData`).
///
/// Nullability: where Java passes an `ICodeData` as `@Nullable` or as a possibly-null field value,
/// the Rust side is `Option<Shared<dyn ICodeData>>`. The Java null is produced by real code:
/// `JadxArgs.codeData` has no initializer (`null` unless a caller sets it), and
/// `RootNode.notifyCodeDataListeners()` passes that value to every `ICodeDataUpdateListener`, whose
/// implementations branch on `null` (`AttachCommentsVisitor`, `CodeRenameVisitor`, `UserRenames`).
///
/// No mutation hook is declared here: Java callers that mutate a code-data list do so through the
/// concrete `JadxCodeData` (the test harness), so the `_mut` twins belong on `JadxCodeData`. No
/// `as_any` hook is added either: the harness keeps its own typed `Shared<JadxCodeData>` handle and
/// stores it through `upcast`, which keeps `ptr_eq` identity.
pub trait ICodeData {
	/// Java `List<ICodeComment> getComments()`: a live view of the implementor's list, so it returns
	/// a slice of the list's elements (PORTING.md "Lists returned by getters"). Elements are
	/// `ICodeComment` objects with identity equality (TYPES.tsv), so they are `Shared` handles.
	fn get_comments(&self) -> &[Shared<dyn ICodeComment>];

	/// Java `List<ICodeRename> getRenames()`: a live view of the implementor's list, returned as a
	/// slice. Elements are `Shared` handles, like `ICodeComment`, so a visitor such as
	/// `CodeRenameVisitor` can keep per-class aliases of them across visits (Java's
	/// `clsRenamesMap` holds the same element objects as the code-data list). `ICodeRename` has
	/// Java `equals` equality (TYPES.tsv `java`), but that equality is not exposed on
	/// `dyn ICodeRename`; no jadx-core caller needs it.
	fn get_renames(&self) -> &[Shared<dyn ICodeRename>];

	/// Java `boolean isEmpty()`.
	fn is_empty(&self) -> bool;
}
