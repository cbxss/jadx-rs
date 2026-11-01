// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/MoveInlineVisitor.java

use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::attributes::nodes::reg_debug_info_attr::RegDebugInfoAttr;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::utils::insn_remover::{self, InsnRemover};
use crate::ir::context::Ctx;
use crate::ir::{ArgId, AttrRef, BlockId, ClassId, InsnId, MethodId};
use crate::java::{JList, JResult, JStr, JStrBuilder};

/// Java annotation on the class:
/// `@JadxVisitor(name = "MoveInlineVisitor", desc = "Inline redundant move instructions",
/// runAfter = SSATransform.class, runBefore = CodeShrinkVisitor.class)`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { SSATransform.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.ssa.SSATransform"),
	];
	// JAVA: runBefore = { CodeShrinkVisitor.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.shrink.CodeShrinkVisitor"),
	];
	JadxVisitor::new(JStr::from("MoveInlineVisitor"), JStr::from("Inline redundant move instructions"))
		.with_run_after(RUN_AFTER)
		.with_run_before(RUN_BEFORE)
}

/// Java `public class MoveInlineVisitor extends AbstractVisitor` (stateless).
pub struct MoveInlineVisitor;

impl MoveInlineVisitor {
	pub fn new() -> MoveInlineVisitor {
		MoveInlineVisitor
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for MoveInlineVisitor {
	fn default() -> Self {
		Self::new()
	}
}

impl crate::java::JavaObject for MoveInlineVisitor {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.MoveInlineVisitor"
	}
}

impl IDexTreeVisitor for MoveInlineVisitor {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("MoveInlineVisitor")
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
		jadx_java::jframe!("jadx.core.dex.visitors.MoveInlineVisitor", "visit", "MoveInlineVisitor.java", 30; "moveInline");
		move_inline(cx, mth);
		Ok(())
	}
}

pub fn move_inline(cx: &mut Ctx<'_>, mth: MethodId) {
	let mut remover = InsnRemover::new_method_node(mth);
	// JAVA: for-each over mth.getBasicBlocks(); the body does not modify the block list.
	let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
	for block in blocks {
		remover.set_block(block);
		// JAVA: for-each over block.getInstructions(); removal is deferred to remover.perform(),
		// so the body does not modify the instruction list.
		let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
		for insn in insns {
			if InsnNode::get_type(cx, insn) != InsnType::MOVE {
				continue;
			}
			if {
				jadx_java::jframe!("jadx.core.dex.visitors.MoveInlineVisitor", "moveInline", "MoveInlineVisitor.java", 41; "processMove");
				process_move(cx, mth, insn)
			} {
				remover.add_and_unbind(cx, insn);
			}
		}
		remover.perform(cx);
	}
}

fn process_move(cx: &mut Ctx<'_>, mth: MethodId, move_: InsnId) -> bool {
	let result_arg: Option<ArgId> = InsnNode::get_result(cx, move_);
	let move_arg: ArgId = InsnNode::get_arg(cx, move_, 0);
	let result_arg: ArgId = {
		jadx_java::jframe!("jadx.core.dex.visitors.MoveInlineVisitor", "processMove", "MoveInlineVisitor.java", 52; "sameRegAndSVar", throws);
		result_arg.expect(
			"NullPointerException: Cannot invoke \"jadx.core.dex.instructions.args.RegisterArg.sameRegAndSVar(jadx.core.dex.instructions.args.InsnArg)\" because \"resultArg\" is null",
		)
	};
	if RegisterArg::same_reg_and_s_var(cx, result_arg, move_arg) {
		return true;
	}
	if InsnArg::is_register(cx, move_arg) {
		let move_reg = move_arg;
		let move_s_var = RegisterArg::get_s_var(cx, move_reg).expect("NPE: moveReg.getSVar()");
		if SSAVar::is_assign_in_phi(cx, move_s_var) {
			// don't mix already merged variables
			return false;
		}
	}
	let ssa_var = RegisterArg::get_s_var(cx, result_arg).expect("NPE: resultArg.getSVar()");
	if SSAVar::get_use_list(cx, ssa_var).is_empty() {
		// unused result
		return true;
	}

	if SSAVar::is_used_in_phi(cx, ssa_var) {
		return false;
		// TODO: review conditions of 'up' move inline (test TestMoveInline)
		// return deleteMove(mth, move);
	}
	let mut debug_info: Option<AttrRef<RegDebugInfoAttr>> =
		cx.body().args[move_arg].typed.attr_node.get::<RegDebugInfoAttr>(&a_type::REG_DEBUG_INFO);
	// JAVA: for-each over ssaVar.getUseList(); the body does not modify the list.
	let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, ssa_var).to_vec();
	for use_arg in use_list {
		let use_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, use_arg);
		if use_insn.is_none() {
			return false;
		}
		if debug_info.is_none() {
			let debug_info_attr: Option<AttrRef<RegDebugInfoAttr>> =
				cx.body().args[use_arg].typed.attr_node.get::<RegDebugInfoAttr>(&a_type::REG_DEBUG_INFO);
			if debug_info_attr.is_some() {
				debug_info = debug_info_attr;
			}
		}
	}

	// all checks passed, execute inline
	// JAVA: new ArrayList<>(ssaVar.getUseList()) — a snapshot copy.
	let use_list_copy: JList<ArgId> = {
		let mut l = JList::new();
		l.add_all(SSAVar::get_use_list(cx, ssa_var).iter().copied());
		l
	};
	for use_arg in use_list_copy.into_iter() {
		let use_insn = match InsnArg::get_parent_insn(cx, use_arg) {
			Some(use_insn) => use_insn,
			None => continue,
		};
		let replace_arg: ArgId;
		if InsnArg::is_register(cx, move_arg) {
			let init_type = RegisterArg::get_init_type(cx, use_arg);
			replace_arg = RegisterArg::duplicate_arg_type(cx, move_arg, init_type);
		} else {
			replace_arg = InsnArg::duplicate(cx, move_arg);
		}
		InsnNode::inherit_metadata(cx, use_insn, move_);
		{
			// JAVA: replaceArg is a fresh duplicate, never the same object as useArg.
			let (replace_data, use_data) = cx.body_mut().args.get2_mut(replace_arg, use_arg);
			replace_data.typed.attr_node.copy_attributes_from_attr_node(&use_data.typed.attr_node);
		}
		if let Some(debug_info) = &debug_info {
			cx.body_mut().args[replace_arg]
				.typed
				.attr_node
				.add_attr_i_jadx_attribute(debug_info.clone().upcast(|a| a as _));
		}
		if !InsnNode::replace_arg(cx, use_insn, use_arg, replace_arg) {
			let mut msg = JStrBuilder::new();
			msg.append_str("Failed to replace arg in insn: ");
			msg.append(&InsnNode::to_jstring(cx, use_insn));
			MethodNode::add_warn_comment_string(&mut *cx.root, mth, msg.build());
		}
	}
	true
}

#[allow(dead_code)]
fn delete_move(cx: &mut Ctx<'_>, mth: MethodId, move_: InsnId) -> bool {
	let move_arg: ArgId = InsnNode::get_arg(cx, move_, 0);
	if !InsnArg::is_register(cx, move_arg) {
		return false;
	}
	let move_reg = move_arg;
	let ssa_var = RegisterArg::get_s_var(cx, move_reg).expect("NPE: moveReg.getSVar()");
	if SSAVar::get_use_count(cx, ssa_var) != 1 || SSAVar::is_used_in_phi(cx, ssa_var) {
		return false;
	}
	let assign_arg: ArgId = SSAVar::get_assign(cx, ssa_var);
	let parent_insn = match InsnArg::get_parent_insn(cx, assign_arg) {
		Some(parent_insn) => parent_insn,
		None => return false,
	};
	if cx.body().insns[parent_insn].line_attr_node.get_source_line()
		!= cx.body().insns[move_].line_attr_node.get_source_line()
		|| cx.body().args[move_arg].typed.attr_node.contains_i_jadx_attr_type(&a_type::REG_DEBUG_INFO)
	{
		// preserve debug info
		return false;
	}
	// set move result into parent insn result
	insn_remover::unbind_all_args(cx, Some(mth), move_);
	insn_remover::unbind_result(cx, Some(mth), parent_insn);

	let res_arg: ArgId = InsnNode::get_result(cx, parent_insn).expect("NPE: parentInsn.getResult()");
	let move_result: ArgId = InsnNode::get_result(cx, move_).expect("NPE: move.getResult()");
	let init_type = RegisterArg::get_init_type(cx, res_arg);
	let new_res_arg: ArgId = RegisterArg::duplicate_arg_type(cx, move_result, init_type);
	{
		// JAVA: newResArg is a fresh duplicate, never the same object as resArg.
		let (new_data, res_data) = cx.body_mut().args.get2_mut(new_res_arg, res_arg);
		new_data.typed.attr_node.copy_attributes_from_attr_node(&res_data.typed.attr_node);
	}
	InsnNode::set_result(cx, parent_insn, Some(new_res_arg));
	true
}
