// Ported from jadx-core/src/main/java/jadx/api/data/ICodeComment.java

use crate::api::data::comment_style::CommentStyle;
use crate::api::data::i_java_code_ref::IJavaCodeRef;
use crate::api::data::i_java_node_ref::IJavaNodeRef;
use crate::java::jstr::JStr;

/// Java `public interface ICodeComment extends Comparable<ICodeComment>`.
///
/// Interface with open implementors (`JadxCodeComment`, plugins) -> `trait`.
/// TYPES.tsv: scope `value`, equality `identity`, empty Rust column, so a value of this type is
/// held as `Shared<dyn ICodeComment>` (PORTING.md resolved question 9). `OWNERSHIP.tsv`
/// `JadxCodeData.comments` gives `Vec<ICodeComment>` in its Rust column; that is shorthand for
/// `Vec<Shared<dyn ICodeComment>>`, the element type used in `impl_/jadx_code_data.rs` and
/// returned by `ICodeData::get_comments`. A bare `dyn ICodeComment` is unsized and cannot be a
/// `Vec` element, and dropping the `Shared` handle would lose the `ptr_eq` identity.
///
/// The `Comparable<ICodeComment>` superinterface is not declared by this interface itself, so it is
/// not a Rust supertrait: `compare_to` is a required method that every implementor provides
/// (Java's `compareTo(@NotNull ICodeComment other)`, parameter as `&dyn`). It has no default body
/// because Java's interface defines none. The trait stays object-safe (`dyn ICodeComment`).
pub trait ICodeComment {
	/// Java `IJavaNodeRef getNodeRef()`: not `@Nullable` in the interface, so not `Option`.
	/// The implementor's nullable field is unwrapped here (a null Java would throw NPE; Rust panics).
	fn get_node_ref(&self) -> &dyn IJavaNodeRef;

	/// Java `@Nullable IJavaCodeRef getCodeRef()`.
	fn get_code_ref(&self) -> Option<&dyn IJavaCodeRef>;

	/// Java `String getComment()`: not `@Nullable` in the interface, so owned `JStr`
	/// (same shape as `IJavaNodeRef::get_declaring_class`).
	fn get_comment(&self) -> JStr;

	/// Java `CommentStyle getStyle()`.
	fn get_style(&self) -> CommentStyle;

	/// Java `Comparable<ICodeComment>.compareTo(ICodeComment)`, inherited (not declared here).
	fn compare_to(&self, other: &dyn ICodeComment) -> i32;
}
