// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/FallbackModeVisitor.java

use crate::core::codegen::json::json_mapping_gen;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::trycatch::catch_attr::CatchAttr;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, ClassId, InsnId, MethodId};
use crate::java::{JResult, JStr};

/// Java `public class FallbackModeVisitor extends AbstractVisitor` (stateless, implicit
/// default constructor).
pub struct FallbackModeVisitor;

impl FallbackModeVisitor {
	pub fn new() -> FallbackModeVisitor {
		FallbackModeVisitor
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for FallbackModeVisitor {
	fn default() -> Self {
		Self::new()
	}
}

impl crate::java::JavaObject for FallbackModeVisitor {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.FallbackModeVisitor"
	}
}

impl IDexTreeVisitor for FallbackModeVisitor {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("FallbackModeVisitor")
	}

	/// Java `@Override public void init(RootNode root)`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		if root.get_args().is_json_output() {
			json_mapping_gen::dump(root);
		}
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&mut self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		Ok(true)
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if MethodNode::is_no_code(&*cx.root, mth) {
			return Ok(());
		}
		// JAVA: for (InsnNode insn : mth.getInstructions()) — the loop body only changes attributes
		// of the instructions, never the array itself, so a snapshot of the slots is equivalent.
		let insns: Vec<Option<InsnId>> = MethodNode::get_instructions(cx, mth)
			.expect("NPE: mth.getInstructions()")
			.to_vec();
		for insn in insns {
			let Some(insn) = insn else {
				continue;
			};
			// remove 'exception catch' for instruction which don't throw any exceptions
			let catch_attr: Option<AttrRef<CatchAttr>> =
				cx.body().insns[insn].get::<CatchAttr>(&a_type::EXC_CATCH);
			if catch_attr.is_some() {
				match InsnNode::get_type(cx, insn) {
					InsnType::RETURN
					| InsnType::IF
					| InsnType::GOTO
					| InsnType::JAVA_JSR
					| InsnType::MOVE
					| InsnType::MOVE_EXCEPTION
					| InsnType::ARITH // ??
					| InsnType::NEG
					| InsnType::CONST
					| InsnType::CONST_STR
					| InsnType::CONST_CLASS
					| InsnType::CMP_L
					| InsnType::CMP_G => {
						cx.body_mut().insns[insn].remove_i_jadx_attr_type(&a_type::EXC_CATCH);
					}
					_ => {}
				}
			}
		}
		Ok(())
	}
}
