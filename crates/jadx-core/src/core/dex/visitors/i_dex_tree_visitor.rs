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
	fn visit_class_node(&mut self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool>;

	/// Java `void visit(MethodNode mth) throws JadxException`: visit method.
	fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()>;
}
