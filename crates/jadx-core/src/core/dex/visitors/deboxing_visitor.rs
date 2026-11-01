// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/DeboxingVisitor.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info;
use crate::core::dex::info::method_info::{self, MethodInfo};
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::invoke_type::InvokeType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::const_inline_visitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::utils::block_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, BodyRef, ClassId, InsnId, MethodId, MethodInfoId, SsaVarId};
use crate::java::util::HashSet;
use crate::java::{JList, JResult, JStr};

/// Java annotation on the class:
/// `@JadxVisitor(name = "DeboxingVisitor", desc = "Remove primitives boxing",
/// runBefore = { CodeShrinkVisitor.class, ProcessVariables.class })`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runBefore = { CodeShrinkVisitor.class, ProcessVariables.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.shrink.CodeShrinkVisitor"),
		crate::java::JClass::of("jadx.core.dex.visitors.regions.variables.ProcessVariables"),
	];
	JadxVisitor::new(JStr::from("DeboxingVisitor"), JStr::from("Remove primitives boxing"))
		.with_run_before(RUN_BEFORE)
}

/// Remove primitives boxing
/// i.e convert 'Integer.valueOf(1)' to '1'
///
/// Java `public class DeboxingVisitor extends AbstractVisitor` (TYPES.tsv scope `value`, identity
/// equality: no `PartialEq`).
pub struct DeboxingVisitor {
	/// Java `private Set<MethodInfo> valueOfMths;` (a `HashSet`, set in `init`): lookup only, never
	/// iterated. OWNERSHIP.tsv: `Option<java_util::HashSet<MethodInfoId>>`. MethodInfo objects are
	/// interned by `InfoStorage.putMethod` (keyed by Java `equals`), so ID equality is Java `equals`.
	/// Lookup only (never iterated), so iteration order cannot leak: a plain std set is used, since
	/// arena IDs do not implement `JavaHash`.
	value_of_mths: Option<std::collections::HashSet<MethodInfoId>>,
}

impl DeboxingVisitor {
	/// Java implicit default constructor.
	pub fn new() -> DeboxingVisitor {
		DeboxingVisitor { value_of_mths: None }
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for DeboxingVisitor {
	fn default() -> Self {
		Self::new()
	}
}

/// Java `Object.getClass()` for `DeboxingVisitor`.
impl crate::java::JavaObject for DeboxingVisitor {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.DeboxingVisitor"
	}
}

impl IDexTreeVisitor for DeboxingVisitor {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("DeboxingVisitor")
	}

	/// Java `@Override public void init(RootNode root)`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		let mut value_of_mths: std::collections::HashSet<MethodInfoId> = std::collections::HashSet::new();
		value_of_mths.insert(value_of_mth(root, &arg_type::INT, "java.lang.Integer"));
		value_of_mths.insert(value_of_mth(root, &arg_type::BOOLEAN, "java.lang.Boolean"));
		value_of_mths.insert(value_of_mth(root, &arg_type::BYTE, "java.lang.Byte"));
		value_of_mths.insert(value_of_mth(root, &arg_type::SHORT, "java.lang.Short"));
		value_of_mths.insert(value_of_mth(root, &arg_type::CHAR, "java.lang.Character"));
		value_of_mths.insert(value_of_mth(root, &arg_type::LONG, "java.lang.Long"));
		self.value_of_mths = Some(value_of_mths);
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
		let mut replaced = false;
		// JAVA: for (BlockNode blockNode : mth.getBasicBlocks()) — the block list itself is not
		// modified by the loop body (only instructions inside a block are replaced), so a snapshot
		// of the block IDs is equivalent.
		let blocks: Vec<BlockId> =
			MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
		for block_node in blocks {
			// JAVA: List<InsnNode> insnList = blockNode.getInstructions(); the live list is
			// re-read from the block on each step (BlockUtils.replaceInsn sets slot i).
			let count = BlockNode::get_instructions(cx, block_node).len() as i32;
			let mut i: i32 = 0;
			while i < count {
				let insn_node: InsnId = BlockNode::get_instructions(cx, block_node)[i as usize];
				if InsnNode::get_type(cx, insn_node) == InsnType::INVOKE {
					// JAVA: (InvokeNode) insnNode — same InsnId; type INVOKE is only produced by
					// InvokeNode and its subclasses.
					let replace_insn: Option<InsnId> = self.check_for_replace(cx, insn_node);
					if let Some(replace_insn) = replace_insn {
						block_utils::replace_insn_method_node_block_node_int_insn_node(
							cx,
							mth,
							block_node,
							i,
							replace_insn,
						);
						replaced = true;
					}
				}
				i += 1;
			}
		}
		if replaced {
			const_inline_visitor::process(cx, mth);
		}
		Ok(())
	}
}

/// Java `private static MethodInfo valueOfMth(RootNode root, ArgType argType, String clsName)`.
fn value_of_mth(root: &mut RootNode, arg_type: &ArgType, cls_name: &str) -> MethodInfoId {
	let box_type: ArgType = arg_type::object(&JStr::from(cls_name));
	let box_cls = class_info::from_type(root, &box_type);
	method_info::from_details(
		root,
		box_cls,
		JStr::from("valueOf"),
		JList::singleton_list(arg_type.clone()),
		box_type,
	)
}

impl DeboxingVisitor {
	/// Java `private InsnNode checkForReplace(InvokeNode insnNode)`.
	fn check_for_replace(&self, cx: &mut Ctx<'_>, insn_node: InsnId) -> Option<InsnId> {
		if InvokeNode::get_invoke_type(cx, insn_node) != InvokeType::STATIC
			|| InsnNode::get_result(cx, insn_node).is_none()
		{
			return None;
		}
		let call_mth: MethodInfoId = InvokeNode::get_call_mth(cx, insn_node);
		if self.value_of_mths.as_ref().expect("NPE: valueOfMths").contains(&call_mth) {
			let res_arg: ArgId = InsnNode::get_result(cx, insn_node).expect("NPE: insnNode.getResult()");
			let arg: ArgId = InsnNode::get_arg(cx, insn_node, 0);
			if InsnArg::is_literal(cx, arg) {
				let primitive_type: ArgType = MethodInfo::get_arguments_types(&*cx.root, call_mth)[0].clone();
				let box_type: ArgType = MethodInfo::get_return_type(&*cx.root, call_mth);
				if self.is_need_explicit_cast(cx, res_arg, &primitive_type, &box_type) {
					cx.body_mut().args[arg].add_a_flag(AFlag::EXPLICIT_PRIMITIVE_TYPE);
				}
				InsnArg::set_type(cx, arg, Some(primitive_type.clone()));
				let forbid_inline: bool;
				if self.can_change_type_to_primitive(cx, res_arg, &box_type) {
					RegisterArg::set_type(cx, res_arg, primitive_type);
					forbid_inline = false;
				} else {
					forbid_inline = true;
				}

				let const_insn: InsnId = InsnNode::new_insn_type_int(cx, InsnType::CONST, 1);
				InsnNode::add_arg(cx, const_insn, arg);
				InsnNode::set_result(cx, const_insn, Some(res_arg));
				if forbid_inline {
					cx.body_mut().insns[const_insn].add_a_flag(AFlag::DONT_INLINE);
				}
				return Some(const_insn);
			}
		}
		None
	}

	/// Java `private boolean isNeedExplicitCast(RegisterArg resArg, ArgType primitiveType, ArgType
	/// boxType)`. `==` / `!=` on `ArgType` is reference identity (`ArgType::same`).
	fn is_need_explicit_cast(
		&self,
		cx: &Ctx<'_>,
		res_arg: ArgId,
		primitive_type: &ArgType,
		box_type: &ArgType,
	) -> bool {
		if primitive_type.same(&arg_type::LONG) {
			return true;
		}
		if !primitive_type.same(&arg_type::INT) {
			let mut use_types: HashSet<Option<ArgType>> = self.collect_use_types(cx, res_arg);
			use_types.add(Some(RegisterArg::get_type(cx, res_arg)));
			use_types.remove(&Some(box_type.clone()));
			use_types.remove(&Some(primitive_type.clone()));
			return !use_types.is_empty();
		}
		false
	}

	/// Java `private boolean canChangeTypeToPrimitive(RegisterArg arg, ArgType boxType)`.
	/// The code var's SSA vars are `BodyRef`s (OWNERSHIP.tsv `CodeVar.ssaVars`); each is read
	/// through a `Ctx` for its own method.
	fn can_change_type_to_primitive(&self, cx: &mut Ctx<'_>, arg: ArgId, box_type: &ArgType) -> bool {
		let s_var: SsaVarId = RegisterArg::get_s_var(cx, arg).expect("NPE: arg.getSVar()");
		let code_var = SSAVar::get_code_var(cx, s_var);
		let ssa_vars: Vec<BodyRef<SsaVarId>> = CodeVar::get_ssa_vars(cx, code_var).to_vec();
		for ssa_var_ref in ssa_vars {
			let scx = cx.for_mth(ssa_var_ref.mth);
			assert_eq!(scx.body().epoch, ssa_var_ref.epoch, "stale SSA variable body reference");
			let ssa_var: SsaVarId = ssa_var_ref.id;
			if SSAVar::is_type_immutable(&scx, ssa_var) {
				return false;
			}
			let assign_insn: Option<InsnId> = SSAVar::get_assign_insn(&scx, ssa_var);
			let Some(assign_insn) = assign_insn else {
				// method arg
				return false;
			};
			let assign_insn_type: InsnType = InsnNode::get_type(&scx, assign_insn);
			if assign_insn_type == InsnType::CONST || assign_insn_type == InsnType::MOVE {
				let arg0 = InsnNode::get_arg(&scx, assign_insn, 0);
				if InsnArg::get_type(&scx, arg0).expect("NPE: assignInsn.getArg(0).getType()").is_object() {
					return false;
				}
			}
			let assign_result: ArgId = InsnNode::get_result(&scx, assign_insn).expect("NPE: assignInsn.getResult()");
			let init_type: ArgType =
				RegisterArg::get_init_type(&scx, assign_result).expect("NPE: assignInsn.getResult().getInitType()");
			if init_type.is_object() && !init_type.java_equals(Some(box_type)) {
				// some of related vars have another object type
				return false;
			}

			// JAVA: for (RegisterArg useArg : ssaVar.getUseList()) — not modified by the body.
			let use_list: Vec<ArgId> = SSAVar::get_use_list(&scx, ssa_var).to_vec();
			for use_arg in use_list {
				let parent_insn: Option<InsnId> = InsnArg::get_parent_insn(&scx, use_arg);
				let Some(parent_insn) = parent_insn else {
					return false;
				};
				if InsnNode::get_type(&scx, parent_insn) == InsnType::INVOKE {
					// JAVA: InvokeNode invokeNode = (InvokeNode) parentInsn — same InsnId.
					let invoke_node: InsnId = parent_insn;
					// JAVA: useArg.equals(invokeNode.getInstanceArg()) — equals(null) is false.
					let instance_arg: Option<ArgId> = InvokeNode::get_instance_arg(&scx, invoke_node);
					let equal = match instance_arg {
						Some(instance_arg) => RegisterArg::java_equals(&scx, use_arg, instance_arg),
						None => false,
					};
					if equal {
						return false;
					}
				}
			}
		}
		true
	}

	/// Java `private Set<ArgType> collectUseTypes(RegisterArg arg)`. A Java `HashSet` accepts the
	/// null `getInitType()` (OWNERSHIP.tsv `Typed.type` nullable), hence `Option<ArgType>` elements.
	fn collect_use_types(&self, cx: &Ctx<'_>, arg: ArgId) -> HashSet<Option<ArgType>> {
		let mut types: HashSet<Option<ArgType>> = HashSet::new();
		let s_var: SsaVarId = RegisterArg::get_s_var(cx, arg).expect("NPE: arg.getSVar()");
		for &use_arg in SSAVar::get_use_list(cx, s_var).iter() {
			types.add(Some(RegisterArg::get_type(cx, use_arg)));
			types.add(RegisterArg::get_init_type(cx, use_arg));
		}
		types
	}
}
