// Ported from jadx-plugins/jadx-input-api/src/main/java/jadx/api/plugins/input/data/IDebugInfo.java

use jadx_java::java::util::HashMap;

use crate::api::plugins::input::data::i_local_var::ILocalVar;

/// Java `public interface IDebugInfo`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`).
/// TYPES.tsv: scope `value`, equality `identity`; Rust implementor `DebugInfo`
/// (`jadx.api.plugins.input.data.impl.DebugInfo`).
///
/// No fields and no constants. Both Java members are getters returning the implementor's internal
/// collections, so they are live views (PORTING.md "Lists returned by getters") -> references.
/// `into_local_vars` is the one Rust-only member; see its doc for why it exists.
/// `Map<Integer, Integer>` is `java_util::HashMap<i32, i32>` (OWNERSHIP.tsv
/// `DebugInfo.sourceLineMap`). `List<ILocalVar>` is `Vec<ILocalVar>` in OWNERSHIP.tsv, with
/// `ILocalVar` a trait, so its elements are boxed trait objects.
/// None of the members is overloaded in OVERLOADS.tsv, so each keeps its plain snake_case name.
pub trait IDebugInfo {
	/// Java `Map<Integer, Integer> getSourceLineMapping()`: map instruction offset to source line
	/// number.
	fn get_source_line_mapping(&self) -> &HashMap<i32, i32>;

	/// Java `List<ILocalVar> getLocalVars()`.
	fn get_local_vars(&self) -> &[Box<dyn ILocalVar>];

	/// Not a Java member. Java's `DebugInfoAttachVisitor.processDebugInfo` passes the live
	/// `getLocalVars()` list to `new LocalVarsDebugInfoAttr(localVars)`, which stores it by
	/// reference for the method's lifetime. A `&[Box<dyn ILocalVar>]` cannot be moved into an owned
	/// `Vec<Box<dyn ILocalVar>>` (boxed trait objects are not `Clone`), so the storing caller takes
	/// the list by value here. Java is safe because `DexCodeReader.getDebugInfo()` builds a fresh
	/// `DebugInfo` per call and nothing else keeps it, so the caller owns the list. The caller must
	/// read `get_source_line_mapping()` before consuming (Java order: source lines, then local vars).
	/// Read-only callers keep using `get_local_vars()`.
	fn into_local_vars(self: Box<Self>) -> Vec<Box<dyn ILocalVar>>;
}
