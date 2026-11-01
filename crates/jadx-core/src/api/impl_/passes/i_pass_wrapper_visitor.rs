// Ported from jadx-core/src/main/java/jadx/api/impl/passes/IPassWrapperVisitor.java

use crate::api::plugins::pass::jadx_pass::JadxPass;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;

/// Java `public interface IPassWrapperVisitor extends IDexTreeVisitor`.
///
/// Sub-interface with open implementors (`DecompilePassWrapper`, `PreparePassWrapper`), so it is
/// a `trait` with `IDexTreeVisitor` as its supertrait (PORTING.md: interface with open impls).
/// Its only own member is `getPass()`; the `IDexTreeVisitor` members are inherited.
pub trait IPassWrapperVisitor: IDexTreeVisitor {
	/// Java `JadxPass getPass()`: the wrapped pass. Getter returning an implementor's internal
	/// object (`final` field in `DecompilePassWrapper` / `PreparePassWrapper`), so `&dyn` keeps the
	/// same object (identity), as `JadxPass::get_info` does.
	fn get_pass(&self) -> &dyn JadxPass;
}
