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
	///
	/// Exclusive (`pass.get()`): runs only while no guard on this pass is held and never from
	/// inside one of its visits; it may run more than once (PORTING.md 18a).
	fn init(&mut self, root: &mut RootNode) -> JResult<()>;

	/// Java `boolean visit(ClassNode cls) throws JadxException`: visit class. Returns `false` to
	/// disable child methods and inner classes traversal.
	///
	/// `&self` (PORTING.md 18a): Java re-enters the same visitor object when a pass is run again
	/// while an outer visit of it is still on the stack (`forceProcess`,
	/// `processMethodUntilVisitor`), so a visit never needs exclusive access. Callers visit through
	/// `pass.get_ref()` (18b). State written during a visit lives in `Sync`-capable interior cells
	/// (`AtomicBool`/`AtomicI32`/... or `Shared<T>`; no `Cell`/`RefCell`), 18c.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool>;

	/// Java `void visit(MethodNode mth) throws JadxException`: visit method.
	///
	/// `&self` for the same re-entry reason as `visit_class_node` (PORTING.md 18a).
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()>;
}
