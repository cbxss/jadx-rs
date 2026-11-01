// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/ConstructorVisitor.java

use crate::core::codegen::type_gen;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info::{self, ClassInfo};
use crate::core::dex::info::method_info::{self, MethodInfo};
use crate::core::dex::instructions::index_insn_node::IndexInsnNode;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::phi_insn::PhiInsn;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::literal_arg::LiteralArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::mods::constructor_insn::ConstructorInsn;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::dex::visitors::move_inline_visitor;
use crate::core::dex::visitors::ssa::ssa_transform;
use crate::core::utils::block_utils;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::insn_remover::InsnRemover;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, ClassId, ClassInfoId, InsnId, MethodId, MethodInfoId};
use crate::java::{ArrayListItr, JList, JResult, JStr, JStrBuilder};
use crate::jthrow;

/// Java annotation on the class:
/// `@JadxVisitor(name = "ConstructorVisitor", desc = "Replace invoke with constructor call",
/// runAfter = { SSATransform.class, MoveInlineVisitor.class }, runBefore = TypeInferenceVisitor.class)`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { SSATransform.class, MoveInlineVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.ssa.SSATransform"),
		crate::java::JClass::of("jadx.core.dex.visitors.MoveInlineVisitor"),
	];
	// JAVA: runBefore = { TypeInferenceVisitor.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor"),
	];
	JadxVisitor::new(JStr::from("ConstructorVisitor"), JStr::from("Replace invoke with constructor call"))
		.with_run_after(RUN_AFTER)
		.with_run_before(RUN_BEFORE)
}

/// Java `public class ConstructorVisitor extends AbstractVisitor` (stateless).
pub struct ConstructorVisitor;

impl ConstructorVisitor {
	pub fn new() -> ConstructorVisitor {
		ConstructorVisitor
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for ConstructorVisitor {
	fn default() -> Self {
		Self::new()
	}
}

/// Java `Object.getClass()` for `ConstructorVisitor`.
impl crate::java::JavaObject for ConstructorVisitor {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.ConstructorVisitor"
	}
}

impl IDexTreeVisitor for ConstructorVisitor {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("ConstructorVisitor")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		Ok(true)
	}

	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if MethodNode::is_no_code(&*cx.root, mth) {
			return Ok(());
		}
		if replace_invoke(cx, mth) {
			jadx_java::jframe!("jadx.core.dex.visitors.ConstructorVisitor", "visit", "ConstructorVisitor.java", 43; "moveInline");
			move_inline_visitor::move_inline(cx, mth);
		}
		Ok(())
	}
}

fn replace_invoke(cx: &mut Ctx<'_>, mth: MethodId) -> bool {
	let mut replaced = false;
	let mut remover = InsnRemover::new_method_node(mth);
	// JAVA: for-each over mth.getBasicBlocks(); the body never changes the block list.
	let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
	for block in blocks {
		remover.set_block(block);
		let size = BlockNode::get_instructions(cx, block).len();
		for i in 0..size {
			// JAVA: re-read block.getInstructions().get(i) each step (replaceInsn sets by index).
			let insn: InsnId = BlockNode::get_instructions(cx, block)[i];
			if InsnNode::get_type(cx, insn) == InsnType::INVOKE {
				replaced |= process_invoke(cx, mth, block, i as i32, &mut remover);
			}
		}
		remover.perform(cx);
	}
	replaced
}

fn process_invoke(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId, index_in_block: i32, remover: &mut InsnRemover) -> bool {
	// JAVA: (InvokeNode) cast; type INVOKE is checked by the caller, InvokeNode is the only INVOKE insn class.
	let inv: InsnId = BlockNode::get_instructions(cx, block)[index_in_block as usize];
	let mut call_mth: MethodInfoId = InvokeNode::get_call_mth(cx, inv);
	if !MethodInfo::is_constructor(&*cx.root, call_mth) {
		return false;
	}
	let inst_type: Option<ArgType> = search_instance_type(cx, inv);
	if let Some(inst_type) = &inst_type {
		let decl_class: ClassInfoId = MethodInfo::get_decl_class(&*cx.root, call_mth);
		let decl_type: ArgType = ClassInfo::get_type(&*cx.root, decl_class);
		if !inst_type.java_equals(Some(&decl_type)) {
			let inst_cls: ClassInfoId = class_info::from_type(&mut *cx.root, inst_type);
			let name: JStr = MethodInfo::get_name(&*cx.root, call_mth);
			let args: JList<ArgType> = JList::from(MethodInfo::get_arguments_types(&*cx.root, call_mth).to_vec());
			let ret_type: ArgType = MethodInfo::get_return_type(&*cx.root, call_mth);
			call_mth = method_info::from_details(&mut *cx.root, inst_cls, name, args, ret_type);
		}
	}
	let co: InsnId = ConstructorInsn::new_method_node_invoke_node_method_info(cx, mth, inv, call_mth);
	if can_remove_constructor(cx, mth, co) {
		remover.add_and_unbind(cx, inv);
		return false;
	}
	InsnNode::inherit_metadata(cx, co, inv);

	let mut instance_arg: ArgId = InsnNode::get_arg(cx, inv, 0);
	if !InsnArg::is_register(cx, instance_arg) {
		panic!("ClassCastException: InsnArg cannot be cast to RegisterArg");
	}
	let instance_s_var = RegisterArg::get_s_var(cx, instance_arg).expect("NPE: instanceArg.getSVar()");
	SSAVar::remove_use(cx, instance_s_var, instance_arg);
	if ConstructorInsn::is_new_instance(cx, co) {
		let assign_insn: Option<InsnId> = RegisterArg::get_assign_insn(cx, instance_arg);
		if let Some(assign_insn) = assign_insn {
			if InsnNode::get_type(cx, assign_insn) == InsnType::CONSTRUCTOR {
				// arg already used in another constructor instruction
				// insert new PHI insn to merge these branched constructors results
				instance_arg = insert_phi_insn(cx, mth, block, instance_arg, assign_insn);
			} else {
				let new_inst_insn: Option<InsnId> =
					remove_assign_chain(cx, mth, Some(assign_insn), remover, InsnType::NEW_INSTANCE);
				if let Some(new_inst_insn) = new_inst_insn {
					InsnNode::inherit_metadata(cx, co, new_inst_insn);
					cx.body_mut().insns[new_inst_insn].add_a_flag(AFlag::REMOVE);
					remover.add_without_unbind(new_inst_insn);
				}
			}
		}
		// convert instance arg from 'use' to 'assign'
		let dup: ArgId = RegisterArg::duplicate(cx, instance_arg);
		InsnNode::set_result(cx, co, Some(dup));
	}
	InsnNode::rebind_args(cx, co);
	let replace: Option<InsnId> = process_constructor(cx, mth, co);
	if let Some(replace) = replace {
		remover.add_and_unbind(cx, co);
		block_utils::replace_insn_method_node_block_node_int_insn_node(cx, mth, block, index_in_block, replace);
	} else {
		block_utils::replace_insn_method_node_block_node_int_insn_node(cx, mth, block, index_in_block, co);
	}
	true
}

fn search_instance_type(cx: &Ctx<'_>, inv: InsnId) -> Option<ArgType> {
	let instance_arg: Option<ArgId> = InvokeNode::get_instance_arg(cx, inv);
	let instance_arg = match instance_arg {
		Some(a) if InsnArg::is_register(cx, a) => a,
		_ => return None,
	};
	let s_var = RegisterArg::get_s_var(cx, instance_arg).expect("NPE: instanceArg.getSVar()");
	let assign_insn: Option<InsnId> = SSAVar::get_assign_insn(cx, s_var);
	let assign_insn = match assign_insn {
		Some(i) if InsnNode::get_type(cx, i) == InsnType::NEW_INSTANCE => i,
		_ => return None,
	};
	Some(IndexInsnNode::get_index_as_type(cx, assign_insn))
}

fn insert_phi_insn(cx: &mut Ctx<'_>, mth: MethodId, cur_block: BlockId, inst_arg: ArgId, other_ctr: InsnId) -> ArgId {
	let other_block: Option<BlockId> = block_utils::get_block_by_insn_method_node_insn_node(cx, mth, Some(other_ctr));
	let other_block = match other_block {
		Some(b) => b,
		None => {
			let mut msg = JStrBuilder::new();
			msg.append_str("Block not found by insn: ");
			msg.append(&InsnNode::to_jstring(cx, other_ctr));
			jthrow!(JADX_RUNTIME_EXCEPTION, "{}", msg.build());
		}
	};
	let cross_block: Option<BlockId> =
		block_utils::get_path_cross_method_node_block_node_block_node(cx, mth, Some(cur_block), Some(other_block));
	let cross_block = match cross_block {
		Some(b) => b,
		None => {
			// no path cross => PHI insn not needed
			// use new SSA var on usage from current path
			let new_res_arg: ArgId = RegisterArg::duplicate_with_new_ssa_var(cx, inst_arg, mth);
			let path_blocks: JList<BlockId> = block_utils::collect_all_successors(cx, mth, cur_block, true);
			// JAVA: for-each over instArg.getSVar().getUseList(); replaceArg unbinds useReg from
			// that list, so iterate like Java's ArrayList iterator (skip / CME behavior).
			let s_var = RegisterArg::get_s_var(cx, inst_arg).expect("NPE: instArg.getSVar()");
			let mut it = ArrayListItr::new(SSAVar::get_use_list(cx, s_var));
			while it.has_next(SSAVar::get_use_list(cx, s_var)) {
				let use_reg: ArgId = it.next(SSAVar::get_use_list(cx, s_var));
				let parent_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, use_reg);
				if let Some(parent_insn) = parent_insn {
					let use_block: Option<BlockId> =
						block_utils::get_block_by_insn_method_node_insn_node_list(cx, mth, Some(parent_insn), &path_blocks);
					if use_block.is_some() {
						let dup: ArgId = RegisterArg::duplicate(cx, new_res_arg);
						InsnNode::replace_arg(cx, parent_insn, use_reg, dup);
					}
				}
			}
			return new_res_arg;
		}
	};
	let new_res_arg: ArgId = RegisterArg::duplicate_with_new_ssa_var(cx, inst_arg, mth);
	let use_arg: ArgId = InsnNode::get_result(cx, other_ctr).expect("NPE: otherCtr.getResult()");
	let other_res_arg: ArgId = RegisterArg::duplicate_with_new_ssa_var(cx, use_arg, mth);

	let reg_num = RegisterArg::get_reg_num(cx, use_arg);
	let phi_insn: InsnId = ssa_transform::add_phi(cx, mth, cross_block, reg_num);
	let use_dup: ArgId = RegisterArg::duplicate(cx, use_arg);
	InsnNode::set_result(cx, phi_insn, Some(use_dup));
	let new_res_dup: ArgId = RegisterArg::duplicate(cx, new_res_arg);
	let pred1: BlockId = match block_utils::get_prev_block_on_path(cx, mth, cross_block, cur_block) {
		Some(b) => b,
		None => {
			// JAVA: getPrevBlockOnPath is @Nullable; null flows into PhiInsn.bindArg, where
			// blockBinds.contains(null) is false and the `pred == null` branch throws.
			let mut msg = JStrBuilder::new();
			msg.append_str("Null bind block in PHI insn: ");
			msg.append(&PhiInsn::to_jstring(cx, phi_insn));
			jthrow!(JADX_RUNTIME_EXCEPTION, "{}", msg.build());
		}
	};
	PhiInsn::bind_arg_register_arg_block_node(cx, phi_insn, new_res_dup, pred1);
	let other_res_dup: ArgId = RegisterArg::duplicate(cx, other_res_arg);
	let pred2: BlockId = match block_utils::get_prev_block_on_path(cx, mth, cross_block, other_block) {
		Some(b) => b,
		None => {
			// JAVA: getPrevBlockOnPath is @Nullable; null flows into PhiInsn.bindArg, where
			// blockBinds.contains(null) is false and the `pred == null` branch throws.
			let mut msg = JStrBuilder::new();
			msg.append_str("Null bind block in PHI insn: ");
			msg.append(&PhiInsn::to_jstring(cx, phi_insn));
			jthrow!(JADX_RUNTIME_EXCEPTION, "{}", msg.build());
		}
	};
	PhiInsn::bind_arg_register_arg_block_node(cx, phi_insn, other_res_dup, pred2);
	InsnNode::rebind_args(cx, phi_insn);

	let other_res_dup2: ArgId = RegisterArg::duplicate(cx, other_res_arg);
	InsnNode::set_result(cx, other_ctr, Some(other_res_dup2));
	InsnNode::rebind_args(cx, other_ctr);
	new_res_arg
}

fn can_remove_constructor(cx: &mut Ctx<'_>, mth: MethodId, co: InsnId) -> bool {
	let parent_class: ClassId = MethodNode::get_parent_class(&*cx.root, mth);
	if ConstructorInsn::is_super(cx, co) && InsnNode::get_args_count(cx, co) == 0 {
		return true;
	}
	if ConstructorInsn::is_this(cx, co) && InsnNode::get_args_count(cx, co) == 0 {
		let co_call_mth: MethodInfoId = ConstructorInsn::get_call_mth(cx, co);
		let short_id: JStr = MethodInfo::get_short_id(&*cx.root, co_call_mth);
		let def_co: Option<MethodId> = ClassNode::search_method_by_short_id(&*cx.root, parent_class, &short_id);
		if def_co.is_none() || MethodNode::is_no_code(&*cx.root, def_co.expect("checked above")) {
			// default constructor not implemented
			return true;
		}
	}
	// remove super() call in instance initializer
	ClassNode::is_anonymous(&*cx.root, parent_class)
		&& MethodNode::is_default_constructor(cx, mth)
		&& ConstructorInsn::is_super(cx, co)
}

/// Replace call of synthetic constructor with all 'null' args
/// to a non-synthetic or default constructor if possible.
///
/// @return insn for replacement or null if replace not needed or not possible.
fn process_constructor(cx: &mut Ctx<'_>, _mth: MethodId, co: InsnId) -> Option<InsnId> {
	let co_call_mth: MethodInfoId = ConstructorInsn::get_call_mth(cx, co);
	let call_mth: Option<MethodId> = cx.root.resolve_method(co_call_mth);
	let call_mth = match call_mth {
		Some(m) if MethodNode::get_access_flags(&*cx.root, m).is_synthetic() && all_args_null(cx, co) => m,
		_ => return None,
	};
	let parent_cls: ClassId = MethodNode::get_parent_class(&*cx.root, call_mth);
	let parent_cls_info: ClassInfoId = ClassNode::get_class_info(&*cx.root, parent_cls);
	let class_node: Option<ClassId> = cx.root.resolve_class_class_info(parent_cls_info);
	let class_node = class_node?;
	let instance_arg: Option<ArgId> = InsnNode::get_result(cx, co);
	let instance_arg = instance_arg?;
	let pass_this: bool = InsnArg::is_this(cx, instance_arg);
	let mut ctr_id = JStrBuilder::new();
	ctr_id.append_str("<init>(");
	if pass_this {
		let init_type: ArgType = RegisterArg::get_init_type(cx, instance_arg).expect("NPE: instanceArg.getInitType()");
		ctr_id.append(&type_gen::signature(&init_type));
	} else {
		ctr_id.append_str("");
	}
	ctr_id.append_str(")V");
	let ctr_id: JStr = ctr_id.build();
	let def_ctr: Option<MethodId> = ClassNode::search_method_by_short_id(&*cx.root, class_node, &ctr_id);
	let def_ctr = match def_ctr {
		Some(d)
			if !MethodNode::java_equals(&*cx.root, d, call_mth)
				&& !MethodNode::get_access_flags(&*cx.root, d).is_synthetic() =>
		{
			d
		}
		_ => return None,
	};
	let def_ctr_info: MethodInfoId = MethodNode::get_method_info(&*cx.root, def_ctr);
	let call_type = ConstructorInsn::get_call_type(cx, co);
	let new_insn: InsnId = ConstructorInsn::new_method_info_call_type(cx, def_ctr_info, call_type);
	let co_result: ArgId = InsnNode::get_result(cx, co).expect("NPE: co.getResult()");
	let res_dup: ArgId = RegisterArg::duplicate(cx, co_result);
	InsnNode::set_result(cx, new_insn, Some(res_dup));
	InsnNode::inherit_metadata(cx, new_insn, co);
	Some(new_insn)
}

fn all_args_null(cx: &Ctx<'_>, insn: InsnId) -> bool {
	for &insn_arg in InsnNode::get_arguments(cx, insn) {
		if InsnArg::is_literal(cx, insn_arg) {
			let lit = insn_arg;
			if LiteralArg::get_literal(cx, lit) != 0 {
				return false;
			}
		} else {
			return false;
		}
	}
	true
}

/// Remove instructions on 'move' chain until instruction with type 'insnType'
fn remove_assign_chain(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	insn: Option<InsnId>,
	remover: &mut InsnRemover,
	insn_type: InsnType,
) -> Option<InsnId> {
	let insn = insn?;
	let type_: InsnType = InsnNode::get_type(cx, insn);
	if type_ == insn_type {
		return Some(insn);
	}
	if cx.body().insns[insn].is_attr_storage_empty() {
		remover.add_without_unbind(insn);
	} else {
		let nop: InsnId = InsnNode::new_insn_type_int(cx, InsnType::NOP, 0);
		block_utils::replace_insn_method_node_insn_node_insn_node(cx, mth, insn, nop);
	}
	if type_ == InsnType::MOVE {
		let arg: ArgId = InsnNode::get_arg(cx, insn, 0);
		if !InsnArg::is_register(cx, arg) {
			panic!("ClassCastException: InsnArg cannot be cast to RegisterArg");
		}
		let assign: Option<InsnId> = RegisterArg::get_assign_insn(cx, arg);
		return remove_assign_chain(cx, mth, assign, remover, insn_type);
	}
	None
}
