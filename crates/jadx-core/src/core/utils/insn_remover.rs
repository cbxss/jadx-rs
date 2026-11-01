// Ported from jadx-core/src/main/java/jadx/core/utils/InsnRemover.java

use crate::core::consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::phi_list_attr::PhiListAttr;
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::phi_insn::PhiInsn;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::insn_utils::{self, is_insn_type};
use crate::core::utils::list_utils::all_match;
use crate::core::utils::region_utils;
use crate::core::utils::block_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, InsnId, MethodId, SsaVarId};
use crate::java::exceptions::{throw, JavaThrowable};
use crate::java::{JList, JStrBuilder};

/// Helper class for correct instructions removing,
/// can be used while iterating over instructions list
pub struct InsnRemover {
	mth: MethodId,
	to_remove: JList<InsnId>,
	/// Java `@Nullable private List<InsnNode> instrList` — always `block.getInstructions()` of some
	/// block (a `final` list owned by `BlockNode`), so the alias is held as the owning block's ID
	/// and the live list is re-read from the body on use.
	instr_list: Option<BlockId>,
}

impl InsnRemover {
	/// Java `InsnRemover(MethodNode mth)`.
	pub fn new_method_node(mth: MethodId) -> InsnRemover {
		InsnRemover::new_method_node_block_node(mth, None)
	}

	/// Java `InsnRemover(MethodNode mth, BlockNode block)`.
	pub fn new_method_node_block_node(mth: MethodId, block: Option<BlockId>) -> InsnRemover {
		let mut this = InsnRemover { mth, to_remove: JList::new(), instr_list: None };
		if let Some(block) = block {
			this.instr_list = Some(block);
		}
		this
	}

	pub fn set_block(&mut self, block: BlockId) {
		self.instr_list = Some(block);
	}

	pub fn add_and_unbind(&mut self, cx: &mut Ctx<'_>, insn: InsnId) {
		let cx: &mut Ctx<'_> = &mut cx.for_mth(self.mth);
		self.to_remove.add(insn);
		unbind_insn(cx, Some(self.mth), insn);
	}

	pub fn add_without_unbind(&mut self, insn: InsnId) {
		self.to_remove.add(insn);
	}

	pub fn perform(&mut self, cx: &mut Ctx<'_>) {
		let cx: &mut Ctx<'_> = &mut cx.for_mth(self.mth);
		if self.to_remove.is_empty() {
			return;
		}
		match self.instr_list {
			None => {
				let to_remove: Vec<InsnId> = self.to_remove.to_vec();
				for rem_insn in to_remove {
					remove_method_node_insn_node(cx, self.mth, Some(rem_insn));
				}
			}
			Some(instr_list) => {
				unbind_insns(cx, Some(self.mth), &self.to_remove);
				remove_all(cx, BlockRef::BlockNode(instr_list), &self.to_remove);
			}
		}
		self.to_remove.clear();
	}

	pub fn perform_for_block(&mut self, cx: &mut Ctx<'_>, block: BlockId) {
		let cx: &mut Ctx<'_> = &mut cx.for_mth(self.mth);
		if self.to_remove.is_empty() {
			return;
		}
		// Java: Objects.requireNonNull(block.getInstructions()) — BlockNode.instructions is final non-null
		self.instr_list = Some(block);
		unbind_insns(cx, Some(self.mth), &self.to_remove);
		remove_all(cx, BlockRef::BlockNode(block), &self.to_remove);
		self.to_remove.clear();
	}
}

/// Context for a Java `@Nullable MethodNode mth` parameter: when non-null, `mth` owns the
/// instruction, so its body is used; otherwise the caller's current method is kept.
fn cx_for_opt_mth<'b>(cx: &'b mut Ctx<'_>, mth: Option<MethodId>) -> Ctx<'b> {
	let mth = mth.or(cx.mth);
	cx.reborrow_with_mth(mth)
}

pub fn unbind_insn(cx: &mut Ctx<'_>, mth: Option<MethodId>, insn: InsnId) {
	// Java `mth` (when non-null) owns `insn`: read its body, not whatever `cx.mth` is.
	let cx: &mut Ctx<'_> = &mut cx_for_opt_mth(cx, mth);
	unbind_all_args(cx, mth, insn);
	{
		jadx_java::jframe!("jadx.core.utils.InsnRemover", "unbindInsn", "InsnRemover.java", 93; "unbindResult");
		unbind_result(cx, mth, insn);
	}
	cx.body_mut().insns[insn].add_a_flag(AFlag::DONT_GENERATE);
}

pub fn unbind_insns(cx: &mut Ctx<'_>, mth: Option<MethodId>, insns: &[InsnId]) {
	// Java `mth` (when non-null) owns `insn`: read its body, not whatever `cx.mth` is.
	let cx: &mut Ctx<'_> = &mut cx_for_opt_mth(cx, mth);
	// remove all usage first so on result unbind we can remove unused ssa vars
	for &insn in insns {
		jadx_java::jframe!("jadx.core.utils.InsnRemover", "unbindInsns", "InsnRemover.java", 99; "forEach");
		jadx_java::jframe!(module "java.base", "java.util.ArrayList", "forEach", "ArrayList.java", 1604; "lambda$unbindInsns$0");
		jadx_java::jframe!("jadx.core.utils.InsnRemover", "lambda$unbindInsns$0", "InsnRemover.java", 99; "unbindAllArgs");
		unbind_all_args(cx, mth, insn);
	}
	for &insn in insns {
		jadx_java::jframe!("jadx.core.utils.InsnRemover", "unbindInsns", "InsnRemover.java", 100; "forEach");
		jadx_java::jframe!(module "java.base", "java.util.ArrayList", "forEach", "ArrayList.java", 1604; "lambda$unbindInsns$1");
		jadx_java::jframe!("jadx.core.utils.InsnRemover", "lambda$unbindInsns$1", "InsnRemover.java", 101; "unbindResult");
		unbind_result(cx, mth, insn);
		cx.body_mut().insns[insn].add_a_flag(AFlag::DONT_GENERATE);
	}
}

pub fn unbind_all_args(cx: &mut Ctx<'_>, mth: Option<MethodId>, insn: InsnId) {
	// Java `mth` (when non-null) owns `insn`: read its body, not whatever `cx.mth` is.
	let cx: &mut Ctx<'_> = &mut cx_for_opt_mth(cx, mth);
	let args: Vec<ArgId> = InsnNode::get_arguments(cx, insn).to_vec();
	for arg in args {
		unbind_arg_usage(cx, mth, arg);
	}
	if InsnNode::get_type(cx, insn) == InsnType::PHI {
		let args: Vec<ArgId> = InsnNode::get_arguments(cx, insn).to_vec();
		for arg in args {
			if matches!(cx.body().args[arg].kind, InsnArgKind::RegisterArg(..)) {
				let s_var = RegisterArg::get_s_var(cx, arg).expect("NPE: ((RegisterArg) arg).getSVar()");
				SSAVar::update_used_in_phi_list(cx, s_var);
			}
		}
	}
	cx.body_mut().insns[insn].add_a_flag(AFlag::REMOVE);
	cx.body_mut().insns[insn].add_a_flag(AFlag::DONT_GENERATE);
}

pub fn unbind_result(cx: &mut Ctx<'_>, mth: Option<MethodId>, insn: InsnId) {
	// Java `mth` (when non-null) owns `insn`: read its body, not whatever `cx.mth` is.
	let cx: &mut Ctx<'_> = &mut cx_for_opt_mth(cx, mth);
	let r = match InsnNode::get_result(cx, insn) {
		None => return,
		Some(r) => r,
	};
	if let Some(mth) = mth {
		let ssa_var = RegisterArg::get_s_var(cx, r);
		if let Some(ssa_var) = ssa_var {
			if SSAVar::get_assign_insn(cx, ssa_var) == Some(insn) /* can be already reassigned */ {
				jadx_java::jframe!("jadx.core.utils.InsnRemover", "unbindResult", "InsnRemover.java", 129; "removeSsaVar");
				remove_ssa_var(cx, mth, ssa_var);
			}
		}
	}
	InsnNode::set_result(cx, insn, None);
}

fn remove_ssa_var(cx: &mut Ctx<'_>, mth: MethodId, ssa_var: SsaVarId) {
	let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
	let use_count = SSAVar::get_use_count(cx, ssa_var);
	if use_count == 0 {
		MethodNode::remove_s_var(cx, mth, ssa_var);
		return;
	}
	// check if all usage only in PHI insns
	let all_phi = {
		let cx_ro: &Ctx<'_> = cx;
		all_match(SSAVar::get_use_list(cx_ro, ssa_var).iter(), |arg: &ArgId| {
			is_insn_type(cx_ro, InsnArg::get_parent_insn(cx_ro, *arg), InsnType::PHI)
		})
	};
	if all_phi {
		let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, ssa_var).to_vec();
		for arg in use_list {
			let parent_insn = InsnArg::get_parent_insn(cx, arg);
			if let Some(parent_insn) = parent_insn {
				match cx.body().insns[parent_insn].kind {
					InsnNodeKind::PhiInsn(..) => {}
					_ => panic!("ClassCastException: InsnNode cannot be cast to PhiInsn"),
				}
				PhiInsn::remove_arg_insn_arg(cx, parent_insn, arg);
			}
		}
		MethodNode::remove_s_var(cx, mth, ssa_var);
		return;
	}
	// check if all usage only in not generated instructions
	let all_not_generated = {
		let cx_ro: &Ctx<'_> = cx;
		all_match(SSAVar::get_use_list(cx_ro, ssa_var).iter(), |arg: &ArgId| {
			cx_ro.body().args[*arg].typed.attr_node.contains_a_flag(AFlag::DONT_GENERATE)
				|| insn_utils::contains(cx_ro, InsnArg::get_parent_insn(cx_ro, *arg), AFlag::DONT_GENERATE)
		})
	};
	if all_not_generated {
		// Java iterates ssaVar.getUseList() directly; resetSSAVar only clears the arg's sVar field
		// and does not modify the use list.
		let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, ssa_var).to_vec();
		for arg in use_list {
			RegisterArg::reset_ssa_var(cx, arg);
		}
		MethodNode::remove_s_var(cx, mth, ssa_var);
		return;
	}
	let mut msg = JStrBuilder::new();
	msg.append_str("Can't remove SSA var: ");
	msg.append(&SSAVar::to_jstring(cx, ssa_var));
	msg.append_str(", still in use, count: ");
	msg.append_str(&use_count.to_string());
	msg.append_str(", list:\n  ");
	let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, ssa_var).to_vec();
	let mut first = true;
	for arg in use_list {
		if !first {
			msg.append_str("\n  ");
		}
		first = false;
		msg.append(&RegisterArg::to_jstring(cx, arg));
		msg.append_str(" from ");
		match InsnArg::get_parent_insn(cx, arg) {
			Some(parent_insn) => {
				msg.append(&InsnNode::to_jstring(cx, parent_insn));
			}
			None => {
				msg.append_str("null");
			}
		}
	}
	// JAVA: the multi-line `throw new ...` statement is attributed to its last line (164).
	jadx_java::jframe!("jadx.core.utils.InsnRemover", "removeSsaVar", "InsnRemover.java", 164; "collect", "joining", throws);
	throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
}

pub fn unbind_arg_usage(cx: &mut Ctx<'_>, mth: Option<MethodId>, arg: ArgId) {
	// Java `mth` (when non-null) owns `insn`: read its body, not whatever `cx.mth` is.
	let cx: &mut Ctx<'_> = &mut cx_for_opt_mth(cx, mth);
	let is_register = matches!(cx.body().args[arg].kind, InsnArgKind::RegisterArg(..));
	let is_insn_wrap = matches!(cx.body().args[arg].kind, InsnArgKind::InsnWrapArg(..));
	if is_register {
		let reg = arg;
		let s_var = RegisterArg::get_s_var(cx, reg);
		if let Some(s_var) = s_var {
			SSAVar::remove_use(cx, s_var, reg);
		}
	} else if is_insn_wrap {
		let wrap = arg;
		let wrap_insn = InsnWrapArg::get_wrap_insn(cx, wrap);
		unbind_insn(cx, mth, wrap_insn);
	}
}

// Don't use 'instrList.removeAll(toRemove)' because it will remove instructions by content
// and here can be several instructions with same content
fn remove_all(cx: &mut Ctx<'_>, insns: BlockRef, to_remove: &[InsnId]) {
	// JAVA: toRemove == null unreachable — `&[InsnId]` param; all callers pass non-null List
	// (InsnRemover.toRemove is final non-null; static callers pass their own lists)
	if to_remove.is_empty() {
		return;
	}
	for &rem in to_remove {
		let insns_count = BlockRef::get_instructions(cx, insns.clone()).len();
		let mut found = false;
		for i in 0..insns_count {
			if BlockRef::get_instructions(cx, insns.clone())[i] == rem {
				BlockRef::get_instructions_mut(cx, insns.clone()).remove_at(i);
				found = true;
				break;
			}
		}
		if !found && consts::DEBUG_WITH_ERRORS {
			// JAVA: throw new JadxRuntimeException("Can't remove insn:" + "\n  " + rem
			// JAVA:         + "\n not found in list:" + "\n  " + Utils.listToString(insns, "\n  "));
			unreachable!("DEBUG-only (Consts.DEBUG_WITH_ERRORS = false): InsnRemover.java:197");
		}
	}
}

/// Java `remove(MethodNode mth, @Nullable InsnNode insn)`.
pub fn remove_method_node_insn_node(cx: &mut Ctx<'_>, mth: MethodId, insn: Option<InsnId>) {
	let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
	let insn = match insn {
		None => return,
		Some(insn) => insn,
	};
	if cx.body().insns[insn].contains_a_flag(AFlag::WRAPPED) {
		unbind_insn(cx, Some(mth), insn);
		return;
	}
	let block = block_utils::get_block_by_insn_method_node_insn_node(cx, mth, Some(insn));
	if let Some(block) = block {
		jadx_java::jframe!("jadx.core.utils.InsnRemover", "remove", "InsnRemover.java", 215; "remove");
		remove_method_node_block_node_insn_node(cx, mth, block, insn);
	} else {
		cx.body_mut().insns[insn].add_a_flag(AFlag::DONT_GENERATE);
		let mut msg = JStrBuilder::new();
		msg.append_str("Not found block with instruction: ");
		msg.append(&InsnNode::to_jstring(cx, insn));
		MethodNode::add_warn_comment_string(&mut *cx.root, mth, msg.build());
	}
}

/// Java `remove(MethodNode mth, BlockNode block, InsnNode insn)`.
pub fn remove_method_node_block_node_insn_node(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId, insn: InsnId) {
	let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
	if cx.body().blocks[block].contains_a_flag(AFlag::DUPLICATED) {
		let mut msg = JStrBuilder::new();
		msg.append_str("Instruction removed from duplicated block: ");
		msg.append(&BlockNode::to_jstring(cx, block));
		msg.append_str(", please report this as an issue");
		MethodNode::add_warn_comment_string(&mut *cx.root, mth, msg.build());
	}
	{
		jadx_java::jframe!("jadx.core.utils.InsnRemover", "remove", "InsnRemover.java", 226; "unbindInsn");
		unbind_insn(cx, Some(mth), insn);
	}
	remove_without_unbind(cx, mth, block, insn);
}

pub fn remove_without_unbind(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId, insn: InsnId) -> bool {
	let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
	// remove by pointer (don't use equals)
	let mut i = 0;
	while i < BlockNode::get_instructions(cx, block).len() {
		let ir = BlockNode::get_instructions(cx, block)[i];
		if ir == insn {
			BlockNode::get_instructions_mut(cx, block).remove_at(i);
			return true;
		}
		i += 1;
	}
	if !cx.body().insns[insn].contains_a_flag(AFlag::WRAPPED) {
		let mut msg = JStrBuilder::new();
		msg.append_str("Failed to remove instruction: ");
		msg.append(&InsnNode::to_jstring(cx, insn));
		msg.append_str(" from block: ");
		msg.append(&BlockNode::to_jstring(cx, block));
		MethodNode::add_warn_comment_string(&mut *cx.root, mth, msg.build());
	}
	false
}

/// Java `removeAllAndUnbind(MethodNode mth, BlockNode block, List<InsnNode> insns)`.
pub fn remove_all_and_unbind_method_node_block_node_list(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId, insns: &[InsnId]) {
	let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
	{
		jadx_java::jframe!("jadx.core.utils.InsnRemover", "removeAllAndUnbind", "InsnRemover.java", 247; "unbindInsns");
		unbind_insns(cx, Some(mth), insns);
	}
	remove_all(cx, BlockRef::BlockNode(block), insns);
}

/// Java `removeAllAndUnbind(MethodNode mth, IContainer container, List<InsnNode> insns)`.
pub fn remove_all_and_unbind_method_node_i_container_list(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	container: Container,
	insns: &[InsnId],
) {
	let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
	{
		jadx_java::jframe!("jadx.core.utils.InsnRemover", "removeAllAndUnbind", "InsnRemover.java", 252; "unbindInsns");
		unbind_insns(cx, Some(mth), insns);
	}
	region_utils::visit_blocks(cx, mth, container, |cx: &mut Ctx<'_>, b: BlockRef| remove_all(cx, b, insns));
}

/// Java `removeAllAndUnbind(MethodNode mth, List<InsnNode> insns)`.
pub fn remove_all_and_unbind_method_node_list(cx: &mut Ctx<'_>, mth: MethodId, insns: &[InsnId]) {
	let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
	{
		jadx_java::jframe!("jadx.core.utils.InsnRemover", "removeAllAndUnbind", "InsnRemover.java", 257; "unbindInsns");
		unbind_insns(cx, Some(mth), insns);
	}
	let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
	for block in blocks {
		remove_all(cx, BlockRef::BlockNode(block), insns);
	}
}

pub fn remove_all_without_unbind(cx: &mut Ctx<'_>, block: BlockId, insns: &[InsnId]) {
	remove_all(cx, BlockRef::BlockNode(block), insns);
}

pub fn remove_all_marked(cx: &mut Ctx<'_>, mth: MethodId) {
	let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
	let mut insn_remover = InsnRemover::new_method_node(mth);
	let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
	for block_node in blocks {
		let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block_node).to_vec();
		for insn in insns {
			if cx.body().insns[insn].contains_a_flag(AFlag::REMOVE) {
				insn_remover.add_without_unbind(insn);
			}
		}
		insn_remover.set_block(block_node);
		insn_remover.perform(cx);
	}
}

/// Java `remove(MethodNode mth, BlockNode block, int index)`.
pub fn remove_method_node_block_node_int(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId, index: i32) {
	let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
	let insn = BlockNode::get_instructions(cx, block)[index as usize];
	unbind_insn(cx, Some(mth), insn);
	BlockNode::get_instructions_mut(cx, block).remove_at(index as usize);
}

pub fn delist_phi(cx: &mut Ctx<'_>, mth: MethodId, phi_insn: InsnId) {
	let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
	let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
	for block in blocks {
		let phi_list_attr = cx.body().blocks[block].get::<PhiListAttr>(&a_type::PHI_LIST);
		if let Some(phi_list_attr) = phi_list_attr {
			phi_list_attr.get().get_list_mut().retain(|i| *i != phi_insn);
		}
	}
}
