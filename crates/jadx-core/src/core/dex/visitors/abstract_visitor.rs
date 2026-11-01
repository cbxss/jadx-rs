// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/AbstractVisitor.java

use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId};
use crate::java::{JResult, JStr};

/// Java:
/// ```java
/// public abstract class AbstractVisitor implements IDexTreeVisitor
/// ```
///
/// Abstract base class with no fields (TYPES.tsv: scope `value`, identity equality). It is never
/// instantiated; concrete visitors inherit its members. Rust has no implementation inheritance,
/// so each concrete visitor's `IDexTreeVisitor` impl spells out the inherited bodies with the same
/// text (see `AdjustForIfMergeVisitor`), or delegates to the free functions below, which carry
/// Java's exact bodies. `toString()` is `to_jstring`, which dispatches `getName()` through the
/// trait.
///
/// Member mapping (OVERLOADS.tsv: `visit(ClassNode)` → `visit_class_node`, `visit(MethodNode)` →
/// `visit_method_node`).

/// Java `@Override public void init(RootNode root) throws JadxException`.
/// `// no op implementation`.
pub fn init(_root: &mut RootNode) -> JResult<()> {
	// no op implementation
	Ok(())
}

/// Java `@Override public boolean visit(ClassNode cls) throws JadxException`.
/// `// no op implementation`, `return true`.
pub fn visit_class_node(_cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
	// no op implementation
	Ok(true)
}

/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
/// `// no op implementation`.
pub fn visit_method_node(_cx: &mut Ctx<'_>, _mth: MethodId) -> JResult<()> {
	// no op implementation
	Ok(())
}

/// Java `@Override public String getName()`: `return this.getClass().getSimpleName();`.
/// `getClass()` is only defined on a concrete visitor, so there is no inherited body in Rust.
/// Each concrete visitor returns its literal Java simple name from `IDexTreeVisitor::get_name`.
pub fn get_name() -> JStr {
	todo!(
		"AbstractVisitor.java:27: this.getClass().getSimpleName() has no inherited Rust equivalent; \
		 each concrete visitor returns its literal simple name from IDexTreeVisitor::get_name"
	)
}

/// Java `@Override public String toString() { return getName(); }`.
/// Virtual dispatch of `getName()` on the concrete visitor, so it takes the implementing value.
pub fn to_jstring<V: IDexTreeVisitor>(visitor: &V) -> JStr {
	visitor.get_name()
}
