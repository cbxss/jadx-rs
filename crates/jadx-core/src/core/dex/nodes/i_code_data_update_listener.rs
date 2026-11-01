// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/ICodeDataUpdateListener.java

use crate::ir::Shared;

use crate::api::data::i_code_data::ICodeData;
use crate::core::dex::nodes::root_node::RootNode;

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
/// Extra `root` parameter (Rust-only, not in the Java signature): Java lambdas capture `root`
/// (RenameVisitor.java:40 calls `process(root)`; ApplyMappingsPass.java:39; RenameMappingsGui.java:96;
/// CodeMappingsPass.java:41). The listeners are stored inside that same `RootNode`, so a captured
/// handle cannot be used while `RootNode.notifyCodeDataListeners()` iterates them. `RootNode`
/// takes the listener Vec out of itself while notifying and passes `&mut RootNode` here instead.
pub trait ICodeDataUpdateListener {
	/// Java `void updated(ICodeData codeData)`; `root` replaces the lambda's captured `root`.
	fn updated(&mut self, root: &mut RootNode, code_data: Option<Shared<dyn ICodeData>>);
}
