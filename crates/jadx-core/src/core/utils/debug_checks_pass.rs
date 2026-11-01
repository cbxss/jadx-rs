// Ported from jadx-core/src/main/java/jadx/core/utils/DebugChecksPass.java

use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::utils::debug_checks;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::{JResult, JStr, JStrBuilder};

/// Java:
/// ```java
/// public class DebugChecksPass extends AbstractVisitor
/// ```
///
/// Value class (TYPES.tsv scope `value`, identity equality). The Java field
/// `private final String visitorName` is a `JStr` (OWNERSHIP.tsv: borrowed value, `final`).
/// `AbstractVisitor` is inherited: its `init(RootNode)` and `visit(ClassNode)` no-op bodies are
/// spelled out in the `IDexTreeVisitor` impl below with Java's exact text.
pub struct DebugChecksPass {
	/// Java `private final String visitorName`.
	visitor_name: JStr,
}

crate::java_object!(DebugChecksPass, "jadx.core.utils.DebugChecksPass");

impl DebugChecksPass {
	/// Java `public DebugChecksPass(String visitorName)`: single constructor → `new`.
	pub fn new(visitor_name: JStr) -> DebugChecksPass {
		DebugChecksPass { visitor_name }
	}

	/// Java `@Override public String getName()`: `return "Checks-for-" + visitorName;`.
	pub fn get_name(&self) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("Checks-for-");
		sb.append(&self.visitor_name);
		sb.build()
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	pub fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if !cx.root.arenas.methods[mth].contains_i_jadx_attr_type(&a_type::JADX_ERROR) {
			match java_try(|| {
				debug_checks::run_checks_after_visitor(cx, mth, &self.visitor_name);
				Ok(())
			}) {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					// Java: mth.addError("Check error", e);
					let msg = JStr::from("Check error");
					MethodNode::add_error(cx.root, mth, msg, e);
				}
				// not an Exception (an Error): unchecked, propagate
				Err(e) => throw(e),
			}
		}
		Ok(())
	}
}

impl IDexTreeVisitor for DebugChecksPass {
	/// Java `@Override public String getName()`.
	fn get_name(&self) -> JStr {
		DebugChecksPass::get_name(self)
	}

	/// Inherited `AbstractVisitor.init(RootNode root)`: `// no op implementation`.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// no op implementation
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode cls)`: `// no op implementation`, `return true`.
	fn visit_class_node(&mut self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		DebugChecksPass::visit_method_node(self, cx, mth)
	}
}
