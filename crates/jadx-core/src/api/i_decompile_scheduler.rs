// Ported from jadx-core/src/main/java/jadx/api/IDecompileScheduler.java

use crate::api::java_class::JavaClass;
use crate::core::dex::nodes::root_node::RootNode;
use crate::java::JList;

/// Java `public interface IDecompileScheduler`.
///
/// Interface with open implementors (`DecompilerScheduler` in `jadx.core.utils`), so it is a
/// `trait` (PORTING.md "interface with open impls -> trait"). TYPES.tsv: scope `value`, equality
/// `identity`, implementors `DecompilerScheduler`.
///
/// The only member is `List<List<JavaClass>> buildBatches(List<JavaClass> classes)`. Its result is
/// a new list the caller owns, so it is a `JList` (resolved question 6).
///
/// The implementors read IR: `JavaClass` methods (`getTotalDepsCount`, `getDependencies`,
/// `getTopParentClass`) read the `ClassNode` behind `ClassId` through the root, so the method takes
/// `root` (PORTING.md "value classes take cx or root only if they read IR"; same as `IDexNode`).
/// `getDependencies` also converts class nodes, which stores each `JavaClass` into its
/// `ClassNode.javaNode`, so the root is `&mut`.
///
/// The `classes` parameter is read-only in Java: it is not stored, not mutated, and the result is
/// built from new lists. It is therefore taken by shared borrow, the convention for read-only list
/// parameters (`&JList<T>`, e.g. `try_to_resolve_class_alias_root_node_list` in `arg_type.rs`).
/// Ownership moves only for lists stored by reference (PORTING.md "take ownership"), which does not
/// apply here. Callers that pass a live list (for example `getClasses()`) hold the borrow for the
/// call only; the implementor never mutates the list.
pub trait IDecompileScheduler {
	/// Java `List<List<JavaClass>> buildBatches(List<JavaClass> classes)`.
	fn build_batches(&self, root: &mut RootNode, classes: &JList<JavaClass>) -> JList<JList<JavaClass>>;
}
