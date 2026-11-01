// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/MethodVisitor.java

use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::abstract_visitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId};
use crate::java::{JResult, JStr};

/// Java:
/// ```java
/// public class MethodVisitor extends AbstractVisitor
/// ```
///
/// Fields (OWNERSHIP.tsv):
/// - `name: String` → `JStr`.
/// - `visitor: Consumer<MethodNode>` → `Box<dyn Fn(&mut Ctx<'_>, MethodId)>`. The consumer
///   receives `cx` because it reads and mutates method bodies (`MethodNode` → `MethodId`), the same
///   convention as `visit_insns_consumer` and `DFSIteration::nextFunc`.
///
/// `init` and `visit(ClassNode)` are inherited from `AbstractVisitor` and delegate to its free
/// functions. `toString()` is inherited and delegates to `getName()`.
pub struct MethodVisitor {
	name: JStr,
	visitor: Box<dyn Fn(&mut Ctx<'_>, MethodId)>,
}

impl MethodVisitor {
	/// Java `public MethodVisitor(String name, Consumer<MethodNode> visitor)`. Single constructor.
	pub fn new(name: JStr, visitor: Box<dyn Fn(&mut Ctx<'_>, MethodId)>) -> MethodVisitor {
		MethodVisitor { name, visitor }
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`
	/// (OVERLOADS.tsv: `visit_method_node`). `visitor.accept(mth)` declares no checked exception,
	/// so the inherent method returns `()`; the trait impl wraps it in `Ok`.
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		(self.visitor)(cx, mth);
	}

	/// Java `@Override public String getName()`: `return name;`.
	pub fn get_name(&self) -> JStr {
		self.name.clone()
	}

	/// Inherited `AbstractVisitor.toString()`: `return getName();`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

crate::java_object!(MethodVisitor, "jadx.core.dex.visitors.MethodVisitor");

impl IDexTreeVisitor for MethodVisitor {
	fn get_name(&self) -> JStr {
		MethodVisitor::get_name(self)
	}

	/// Inherited `AbstractVisitor.init(RootNode)`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		abstract_visitor::init(root)
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`.
	fn visit_class_node(&mut self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		abstract_visitor::visit_class_node(cx, cls)
	}

	/// Java `visit(MethodNode)`: delegates to the inherent override above.
	fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		MethodVisitor::visit_method_node(self, cx, mth);
		Ok(())
	}
}
