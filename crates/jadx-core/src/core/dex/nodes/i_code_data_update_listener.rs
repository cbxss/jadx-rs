// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/ICodeDataUpdateListener.java

use crate::ir::Shared;

use crate::api::data::i_code_data::ICodeData;

/// Java `public interface ICodeDataUpdateListener`. Open implementors (GUI lambdas) -> `trait`.
///
/// TYPES.tsv: scope `value`, equality `identity`, empty Rust column, so the `ICodeData` argument is
/// a `Shared<dyn ICodeData>` handle (PORTING.md resolved question 9). `RootNode` stores listeners as
/// `Vec<Box<dyn ICodeDataUpdateListener>>`. OWNERSHIP.tsv `RootNode.codeDataUpdateListeners` still
/// generates the bare `Vec<ICodeDataUpdateListener>` and needs an `overrides.tsv` row to match this.
///
/// The method takes `&mut self` because a Java implementation (a lambda) may mutate its captured
/// state on each callback.
///
/// The argument is `Option` because Java passes null: `JadxArgs.codeData` defaults to null and
/// `JadxDecompiler.reloadCodeData()` (JadxDecompiler.java:690) forwards `args.getCodeData()` through
/// `RootNode.notifyCodeDataListeners()` (RootNode.java:713-714) without a null check. The Java
/// implementors `AttachCommentsVisitor.updateCommentsData` and `CodeRenameVisitor.updateRenamesMap`
/// branch on `data == null`.
///
/// GUESS / OPEN (guide_gap): Java lambdas capture `root` (RenameVisitor.java:40 calls
/// `process(root)`; ApplyMappingsPass.java:39; RenameMappingsGui.java:96; CodeMappingsPass.java:41).
/// This signature gives the implementor no `RootNode`, and the listener is stored inside that same
/// `RootNode`, so `&mut self` cannot reach it while `notify` iterates the Vec. Passing
/// `root: &mut RootNode` into `updated` would fix this but changes the Java-visible signature. That
/// is a decision for the guide before the batch proceeds, so it is not applied here.
pub trait ICodeDataUpdateListener {
	/// Java `void updated(ICodeData codeData)`.
	fn updated(&mut self, code_data: Option<Shared<dyn ICodeData>>);
}
