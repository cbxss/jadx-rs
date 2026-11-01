// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/FinishTypeInference.java

use crate::core::dex::instructions::args::arg_type;
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId, SsaVarId};
use crate::java::{JResult, JStr, JStrBuilder};

/// Java annotation on the class:
/// `@JadxVisitor(name = "Finish Type Inference", desc = "Check used types",
/// runAfter = { TypeInferenceVisitor.class })`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { TypeInferenceVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor"),
	];
	JadxVisitor::new(JStr::from("Finish Type Inference"), JStr::from("Check used types"))
		.with_run_after(RUN_AFTER)
}

/// Java `public final class FinishTypeInference extends AbstractVisitor` (stateless; TYPES.tsv
/// scope `value`, identity equality: no `PartialEq`).
pub struct FinishTypeInference;

impl FinishTypeInference {
	/// Implicit default constructor.
	pub fn new() -> FinishTypeInference {
		FinishTypeInference
	}

	/// Java `public String getName()`: `"FinishTypeInference"`.
	pub fn get_name(&self) -> JStr {
		JStr::from("FinishTypeInference")
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}

	/// Java `@Override public void visit(MethodNode mth)` (OVERLOADS.tsv: `visit_method_node`).
	/// The Java override declares no checked exception; the trait impl wraps it in `Ok`.
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		if MethodNode::is_no_code(&*cx.root, mth) || MethodNode::get_s_vars(cx, mth).is_empty() {
			return;
		}
		// The forEach lambda only sets code var types and adds warn comments; it never changes
		// the sVars list, so iterating a snapshot is equivalent to Java's forEach.
		let s_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
		for var in s_vars {
			jadx_java::jframe!("jadx.core.dex.visitors.typeinference.FinishTypeInference", "visit", "FinishTypeInference.java", 22; "getSVars", "forEach");
			jadx_java::jframe!(module "java.base", "java.util.ArrayList", "forEach", "ArrayList.java", 1604; "lambda$visit$0");
			let type_known = SSAVar::get_type_info(cx, var).get_type().is_type_known();
			if !type_known {
				let mut msg = JStrBuilder::new();
				msg.append_str("Type inference failed for: ");
				msg.append(&SSAVar::get_detailed_var_info(cx, var, mth));
				MethodNode::add_warn_comment_string(&mut *cx.root, mth, msg.build());
			}
			let code_var = {
				jadx_java::jframe!("jadx.core.dex.visitors.typeinference.FinishTypeInference", "lambda$visit$0", "FinishTypeInference.java", 27; "getCodeVar", "getType");
				SSAVar::get_code_var(cx, var)
			};
			if CodeVar::get_type(cx, code_var).is_none() {
				CodeVar::set_type(cx, code_var, Some(arg_type::UNKNOWN.clone()));
			}
		}
	}
}

impl Default for FinishTypeInference {
	fn default() -> Self {
		FinishTypeInference::new()
	}
}

/// Java `Object.getClass()` for `FinishTypeInference`.
impl crate::java::JavaObject for FinishTypeInference {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.typeinference.FinishTypeInference"
	}
}

impl IDexTreeVisitor for FinishTypeInference {
	fn get_name(&self) -> JStr {
		FinishTypeInference::get_name(self)
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// no op implementation
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Java `visit(MethodNode)`: delegates to the inherent override above.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		FinishTypeInference::visit_method_node(self, cx, mth);
		Ok(())
	}
}
