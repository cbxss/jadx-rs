// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/IDexTreeVisitor.java

use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId};
use crate::java::exceptions::JResult;
use crate::java::object::JavaObject;
use crate::java::JStr;

/// Java `public interface IDexTreeVisitor` — visitor interface for traversing the dex tree.
///
/// Java `throws JadxException` on every method → `JResult<..>`. The interface has no default
/// methods; the no-op `init` / `visit(ClassNode)` defaults are inherited by visitors from
/// `AbstractVisitor` (not part of this interface).
///
/// `JavaObject` supertrait (PORTING.md 'Erased values'): Java reads `pass.getClass().getSimpleName()`
/// on visitor values; every implementor writes its own `java_object!` line.
pub trait IDexTreeVisitor: JavaObject {
	/// Java `String getName()`: visitor short id.
	fn get_name(&self) -> JStr;

	/// Java `void init(RootNode root) throws JadxException`: called after loading the dex tree,
	/// but before visitor traversal.
	fn init(&mut self, root: &mut RootNode) -> JResult<()>;

	/// Java `boolean visit(ClassNode cls) throws JadxException`: visit class. Returns `false` to
	/// disable child methods and inner classes traversal.
	///
	/// `&self` (rule 13e): Java re-enters the same visitor object when a pass is run again while an
	/// outer visit of it is still on the stack, so a visit must not need exclusive access.
	/// Implementors keep state written during a visit in `Cell`/`RefCell` fields.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool>;

	/// Java `void visit(MethodNode mth) throws JadxException`: visit method.
	///
	/// `&self` for the same re-entry reason as `visit_class_node` (rule 13e).
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()>;

	/// Pass re-entry (no Java counterpart): a stateless pass returns a fresh instance, used when
	/// this pass is visited again while an outer frame still holds its exclusive `Shared` guard
	/// (Java re-enters the same object). Passes with state return None, which keeps the re-entrant
	/// panic.
	fn reentrant_instance(&self) -> Option<Box<dyn IDexTreeVisitor>> {
		None
	}
}
