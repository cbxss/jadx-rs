// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/GenericTypesVisitor.java

use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::generic_info_attr::GenericInfoAttr;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::mods::constructor_insn::ConstructorInsn;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{ArgId, AttrRef, BlockId, ClassId, ClassInfoId, InsnId, MethodId};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::{JResult, JStr};

/// Java:
/// ```java
/// @JadxVisitor(
/// 		name = "GenericTypesVisitor",
/// 		desc = "Fix and apply generic type info",
/// 		runAfter = TypeInferenceVisitor.class,
/// 		runBefore = { CodeShrinkVisitor.class, MethodInvokeVisitor.class }
/// )
/// public class GenericTypesVisitor extends AbstractVisitor
/// ```
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { TypeInferenceVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor"),
	];
	// JAVA: runBefore = { CodeShrinkVisitor.class, MethodInvokeVisitor.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.shrink.CodeShrinkVisitor"),
		crate::java::JClass::of("jadx.core.dex.visitors.MethodInvokeVisitor"),
	];
	JadxVisitor::new(JStr::from("GenericTypesVisitor"), JStr::from("Fix and apply generic type info"))
		.with_run_after(RUN_AFTER)
		.with_run_before(RUN_BEFORE)
}

/// Java `public class GenericTypesVisitor extends AbstractVisitor` (stateless).
/// Java `private static final Logger LOG` → `tracing` at the use site.
pub struct GenericTypesVisitor;

impl GenericTypesVisitor {
	/// Implicit default constructor.
	pub fn new() -> GenericTypesVisitor {
		GenericTypesVisitor
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for GenericTypesVisitor {
	fn default() -> Self {
		Self::new()
	}
}

/// Java `Object.getClass()` for `GenericTypesVisitor`.
impl crate::java::JavaObject for GenericTypesVisitor {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.GenericTypesVisitor"
	}
}

impl IDexTreeVisitor for GenericTypesVisitor {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("GenericTypesVisitor")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// no op implementation
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&mut self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`
	/// (OVERLOADS.tsv: `visit_method_node`).
	fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if MethodNode::is_no_code(&*cx.root, mth) {
			return Ok(());
		}
		// JAVA: for-each over mth.getBasicBlocks(); attaching an attribute never changes the
		// block list or the instruction lists, so snapshots are equivalent to Java's for-each.
		let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
		for block in blocks {
			let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
			for insn in insns {
				if InsnNode::get_type(cx, insn) == InsnType::CONSTRUCTOR {
					// JAVA: (ConstructorInsn) insn -- type CONSTRUCTOR is the only ConstructorInsn kind
					attach_generic_types_info(cx, insn);
				}
			}
		}
		Ok(())
	}
}

/// Java `private void attachGenericTypesInfo(MethodNode mth, ConstructorInsn insn)`.
/// Java has no `throws`; `catch (Exception e)` → `LOG.error(...)`, other throwables propagate.
fn attach_generic_types_info(cx: &mut Ctx<'_>, insn: InsnId) {
	// JAVA: try { ... } catch (Exception e) { LOG.error("Failed to attach constructor generic info", e); }
	let r: JResult<()> = java_try(|| {
		let result_arg: Option<ArgId> = InsnNode::get_result(cx, insn);
		let result_arg = match result_arg {
			Some(a) => a,
			None => return Ok(()),
		};
		// JAVA: resultArg.getSVar().getCodeVar().getType()
		let s_var = RegisterArg::get_s_var(cx, result_arg).expect("NPE: resultArg.getSVar()");
		let code_var = SSAVar::get_code_var(cx, s_var);
		let arg_type: Option<ArgType> = CodeVar::get_type(cx, code_var);
		let arg_type = match arg_type {
			Some(t) => t,
			None => return Ok(()),
		};
		let generic_types: Vec<ArgType> = match arg_type.get_generic_types() {
			Some(g) => g.to_vec(),
			None => return Ok(()),
		};
		// JAVA: mth.root().resolveClass(insn.getClassType())
		let cls_info: ClassInfoId = ConstructorInsn::get_class_type(cx, insn);
		let cls: Option<ClassId> = cx.root.resolve_class_class_info(cls_info);
		if let Some(cls) = cls {
			if ClassNode::get_generic_type_parameters(&*cx.root, cls).is_empty() {
				return Ok(());
			}
		}
		let attr: AttrRef<dyn Attr> = AttrRef::new(GenericInfoAttr::new(generic_types)).upcast(|a| a as _);
		cx.body_mut().insns[insn].add_attr_i_jadx_attribute(attr);
		Ok(())
	});
	match r {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			tracing::error!(error = %e, "Failed to attach constructor generic info");
		}
		// not an Exception (an Error): unchecked, propagate
		Err(e) => throw(e),
	}
}
