// Ported from jadx-core/src/main/java/jadx/api/impl/passes/IPassWrapperVisitor.java

use crate::api::plugins::pass::jadx_pass::JadxPass;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::ir::Shared;

/// Java `public interface IPassWrapperVisitor extends IDexTreeVisitor`.
///
/// Sub-interface with open implementors (`DecompilePassWrapper`, `PreparePassWrapper`), so it is
/// a `trait` with `IDexTreeVisitor` as its supertrait (PORTING.md: interface with open impls).
/// Its only own member is `getPass()`; the `IDexTreeVisitor` members are inherited.
pub trait IPassWrapperVisitor: IDexTreeVisitor {
	/// Java `JadxPass getPass()`: the wrapped pass. The implementors' `final` field is a
	/// `Shared<dyn JadxDecompilePass>` / `Shared<dyn JadxPreparePass>` handle, so the getter returns
	/// a clone of that handle upcast to the declared type (PORTING.md 356g:
	/// `fn get_pass(&self) -> Shared<dyn JadxPass>`); same object, `ptr_eq` holds.
	fn get_pass(&self) -> Shared<dyn JadxPass>;
}
