// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/ssa/SSATransform.java

use std::collections::VecDeque;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::phi_list_attr::PhiListAttr;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::phi_insn::PhiInsn;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::trycatch::exc_handler_attr::ExcHandlerAttr;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::dex::visitors::ssa::live_var_analysis::LiveVarAnalysis;
use crate::core::dex::visitors::ssa::rename_state::RenameState;
use crate::core::utils::block_utils;
use crate::core::utils::block_utils::LiveWalk;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::insn_list;
use crate::core::utils::insn_remover;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, AttrRef, BlockId, ClassId, InsnId, MethodId, SsaVarId};
use crate::java::exceptions::{throw, JavaThrowable};
use crate::java::util::BitSet;
use crate::java::{ArrayListItr, JResult, JStr, JStrBuilder, JavaObject};

/// Java:
/// ```java
/// @JadxVisitor(
/// 		name = "SSATransform",
/// 		desc = "Calculate Single Side Assign (SSA) variables",
/// 		runAfter = BlockProcessor.class
/// )
/// public class SSATransform extends AbstractVisitor
/// ```
///
/// Value class (TYPES.tsv scope `value`, identity equality): no fields, no `PartialEq`.
/// The `AbstractVisitor` defaults (`init`, `visit(ClassNode)`, `getName`, `toString`) are spelled
/// out below with AbstractVisitor's exact bodies.
pub struct SSATransform;

crate::java_object!(SSATransform, "jadx.core.dex.visitors.ssa.SSATransform");

/// `@JadxVisitor(name = "SSATransform", desc = "Calculate Single Side Assign (SSA) variables",
/// runAfter = BlockProcessor.class)`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { BlockProcessor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.blocks.BlockProcessor"),
	];
	JadxVisitor::new(JStr::from("SSATransform"), JStr::from("Calculate Single Side Assign (SSA) variables"))
		.with_run_after(RUN_AFTER)
}

impl SSATransform {
	/// Implicit default constructor.
	pub fn new() -> SSATransform {
		SSATransform
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`
	/// (OVERLOADS.tsv: `visit_method_node`).
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if MethodNode::is_no_code(cx.root, mth) {
			return Ok(());
		}
		let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
		process(cx, mth);
		Ok(())
	}

	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from(self.java_simple_name())
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl IDexTreeVisitor for SSATransform {
	fn get_name(&self) -> JStr {
		SSATransform::get_name(self)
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
		SSATransform::visit_method_node(self, cx, mth)
	}
}

/// Java `getBasicBlocks()`, live: the block list itself is not modified by this pass, so loops
/// walk it by index (`LiveWalk`) instead of copying it (24f C1).
fn live_blocks<'a>(cx: &'a Ctx<'_>, mth: MethodId) -> &'a [BlockId] {
	MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()")
}

/// Java `block.get(AType.PHI_LIST)`.
fn get_phi_list(cx: &Ctx<'_>, block: BlockId) -> Option<AttrRef<PhiListAttr>> {
	cx.body().blocks[block].get::<PhiListAttr>(&a_type::PHI_LIST)
}

/// Java `(RegisterArg) arg`.
fn cast_register_arg(cx: &Ctx<'_>, arg: ArgId) -> ArgId {
	if InsnArg::is_register(cx, arg) {
		arg
	} else {
		panic!("ClassCastException: InsnArg cannot be cast to RegisterArg")
	}
}

/// Java `(PhiInsn) insn`.
fn cast_phi_insn(cx: &Ctx<'_>, insn: InsnId) -> InsnId {
	match cx.body().insns[insn].kind {
		InsnNodeKind::PhiInsn(..) => insn,
		_ => panic!("ClassCastException: InsnNode cannot be cast to PhiInsn"),
	}
}

/// Java `private static void process(MethodNode mth)`.
fn process(cx: &mut Ctx<'_>, mth: MethodId) {
	if !MethodNode::get_s_vars(cx, mth).is_empty() {
		return;
	}
	let mut la = LiveVarAnalysis::new(mth);
	la.run_analysis(cx);
	let regs_count = MethodNode::get_regs_count(cx.root, mth);
	// placePhi's `hasPhi`/`processed`/`workList`, allocated once per method and cleared at the
	// start of each placePhi (24f C5); the block list does not change in between.
	let mut scratch = PlacePhiScratch::new(live_blocks(cx, mth).len() as i32);
	let mut i = 0;
	while i < regs_count {
		place_phi(cx, mth, i, &la, &mut scratch);
		i += 1;
	}
	rename_variables(cx, mth);
	fix_last_assign_in_try(cx, mth);
	remove_blocker_insns(cx, mth);
	try_to_fix_useless_phi(cx, mth);
	let this_arg = MethodNode::get_this_arg(cx, mth);
	mark_this_args(cx, this_arg);
	hide_phi_insns(cx, mth);
	remove_unused_invoke_results(cx, mth);
}

/// placePhi's per-call locals, reused across registers (24f C5): each call starts with all three
/// empty, as Java's fresh `new BitSet(blocksCount)` / `new ArrayDeque<>()` are.
struct PlacePhiScratch {
	has_phi: BitSet,
	processed: BitSet,
	// Java `ArrayDeque`: `add` = addLast, `pop` = removeFirst.
	work_list: VecDeque<BlockId>,
}

impl PlacePhiScratch {
	fn new(blocks_count: i32) -> PlacePhiScratch {
		PlacePhiScratch {
			has_phi: BitSet::new_int(blocks_count),
			processed: BitSet::new_int(blocks_count),
			work_list: VecDeque::new(),
		}
	}
}

/// Java `private static void placePhi(MethodNode mth, int regNum, LiveVarAnalysis la)`.
fn place_phi(cx: &mut Ctx<'_>, mth: MethodId, reg_num: i32, la: &LiveVarAnalysis, scratch: &mut PlacePhiScratch) {
	let PlacePhiScratch { has_phi, processed, work_list } = scratch;
	has_phi.clear();
	processed.clear();
	work_list.clear();

	let assign_blocks: &BitSet = la.get_assign_blocks(reg_num);
	let blocks = live_blocks(cx, mth);
	let mut id = assign_blocks.next_set_bit(0);
	while id >= 0 {
		processed.set_int(id);
		work_list.push_back(blocks[id as usize]);
		id = assign_blocks.next_set_bit(id.wrapping_add(1));
	}
	while let Some(block) = work_list.pop_front() {
		// Java iterates `block.getDomFrontier()` itself; addPhi never changes a dom frontier, so
		// each step re-reads the live set instead of cloning it (24f C5).
		let mut id = BlockNode::get_dom_frontier(cx, block).expect("NPE: block.getDomFrontier()").next_set_bit(0);
		while id >= 0 {
			if !has_phi.get_int(id) && la.is_live_int_int(id, reg_num) {
				// addPhi changes instruction lists only, never the block list
				let df = live_blocks(cx, mth)[id as usize];
				let phi_insn = add_phi(cx, mth, df, reg_num);
				BlockNode::get_instructions_mut(cx, df).insert(0, phi_insn);
				has_phi.set_int(id);
				if !processed.get_int(id) {
					processed.set_int(id);
					work_list.push_back(df);
				}
			}
			id = BlockNode::get_dom_frontier(cx, block)
				.expect("NPE: block.getDomFrontier()")
				.next_set_bit(id.wrapping_add(1));
		}
	}
}

/// Java `public static PhiInsn addPhi(MethodNode mth, BlockNode block, int regNum)`.
pub fn add_phi(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId, reg_num: i32) -> InsnId {
	let mut phi_list = get_phi_list(cx, block);
	if phi_list.is_none() {
		let new_list: AttrRef<PhiListAttr> = AttrRef::new(PhiListAttr::new());
		cx.body_mut().blocks[block].add_attr_i_jadx_attribute(new_list.clone().upcast(|a| a as _));
		phi_list = Some(new_list);
	}
	let phi_list = phi_list.expect("phiList set above");
	let mut size = BlockNode::get_predecessors(cx, block).len() as i32;
	if MethodNode::get_enter_block(cx, mth) == Some(block) {
		let this_arg = MethodNode::get_this_arg(cx, mth);
		if this_arg.is_some() && RegisterArg::get_reg_num(cx, this_arg.expect("checked")) == reg_num {
			size = size.wrapping_add(1);
		} else {
			for &arg in MethodNode::get_arg_regs(cx, mth) {
				if RegisterArg::get_reg_num(cx, arg) == reg_num {
					size = size.wrapping_add(1);
					break;
				}
			}
		}
	}
	let phi_insn = PhiInsn::new_int_int(cx, reg_num, size);
	phi_list.get().get_list_mut().push(phi_insn);
	let start_offset = BlockNode::get_start_offset(cx, block);
	InsnNode::set_offset(cx, phi_insn, start_offset);
	phi_insn
}

/// Java `private static void renameVariables(MethodNode mth)`.
fn rename_variables(cx: &mut Ctx<'_>, mth: MethodId) {
	let mut init_state = RenameState::init(cx, mth);
	init_phi_in_enter_block(cx, &mut init_state);

	// Java `ArrayDeque` used as a stack: `push` = addFirst, `pop` = removeFirst.
	let mut stack: VecDeque<RenameState> = VecDeque::new();
	stack.push_front(init_state);
	while !stack.is_empty() {
		let mut state = stack.pop_front().expect("NoSuchElementException");
		rename_vars_in_block(cx, mth, &mut state);
		// the loop body only pushes onto the local stack: borrow the live list (24f C1)
		for &dominated in BlockNode::get_dominates_on(cx, state.get_block()) {
			stack.push_front(RenameState::copy_from(&state, dominated));
		}
	}
}

/// Java `private static void initPhiInEnterBlock(RenameState initState)`.
fn init_phi_in_enter_block(cx: &mut Ctx<'_>, init_state: &mut RenameState) {
	let phi_list = get_phi_list(cx, init_state.get_block());
	if let Some(phi_list) = phi_list {
		// bindPhiArg does not modify the phi list: iterating a snapshot is equivalent.
		let list: Vec<InsnId> = phi_list.get().get_list().to_vec();
		for phi_insn in list {
			bind_phi_arg(cx, init_state, phi_insn);
		}
	}
}

/// Java `private static void renameVarsInBlock(MethodNode mth, RenameState state)`.
fn rename_vars_in_block(cx: &mut Ctx<'_>, mth: MethodId, state: &mut RenameState) {
	let block = state.get_block();
	// The loop body never modifies the block's instruction list or the args lists: walk the live
	// lists by index (24f C1).
	let mut iw = LiveWalk::new();
	while let Some(insn) = iw.next(BlockNode::get_instructions(cx, block)) {
		if InsnNode::get_type(cx, insn) != InsnType::PHI {
			let mut aw = LiveWalk::new();
			while let Some(arg) = aw.next(InsnNode::get_arguments(cx, insn)) {
				if !InsnArg::is_register(cx, arg) {
					continue;
				}
				let reg = cast_register_arg(cx, arg);
				let reg_num = RegisterArg::get_reg_num(cx, reg);
				let mut var = state.get_var(reg_num);
				if var.is_none() {
					// TODO: in most cases issue in incorrectly attached exception handlers
					let mut msg = JStrBuilder::new();
					msg.append_str("Not initialized variable reg: ");
					msg.append_str(&reg_num.to_string());
					msg.append_str(", insn: ");
					msg.append(&InsnNode::to_jstring(cx, insn));
					msg.append_str(", block:");
					msg.append(&BlockNode::to_jstring(cx, block));
					let warn = msg.build();
					cx.root.arenas.methods[mth].notification_attr_node.add_warn_comment_string(warn);
					var = Some(state.start_var(cx, reg));
				}
				SSAVar::use_(cx, var.expect("set above"), reg);
			}
		}
		let result = InsnNode::get_result(cx, insn);
		if let Some(result) = result {
			state.start_var(cx, result);
		}
	}
	// bindPhiArg changes phi args and SSA vars only, never the successors or phi lists: walk the
	// live lists by index (24f C1).
	let mut sw = LiveWalk::new();
	while let Some(s) = sw.next(BlockNode::get_successors(cx, block)) {
		let phi_list = get_phi_list(cx, s);
		let Some(phi_list) = phi_list else {
			continue;
		};
		let mut pw = LiveWalk::new();
		loop {
			// the guard is released before bindPhiArg runs
			let next = pw.next(phi_list.get().get_list());
			let Some(phi_insn) = next else {
				break;
			};
			bind_phi_arg(cx, state, phi_insn);
		}
	}
}

/// Java `private static void bindPhiArg(RenameState state, PhiInsn phiInsn)`.
fn bind_phi_arg(cx: &mut Ctx<'_>, state: &RenameState, phi_insn: InsnId) {
	let result = InsnNode::get_result(cx, phi_insn).expect("NPE: phiInsn.getResult()");
	let reg_num = RegisterArg::get_reg_num(cx, result);
	let var = state.get_var(reg_num);
	let Some(var) = var else {
		return;
	};
	let arg = PhiInsn::bind_arg_block_node(cx, phi_insn, state.get_block());
	SSAVar::use_(cx, var, arg);
	SSAVar::add_used_in_phi(cx, var, phi_insn);
}

/// Fix last try/catch assign instruction
fn fix_last_assign_in_try(cx: &mut Ctx<'_>, mth: MethodId) {
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		let phi_list = get_phi_list(cx, block);
		if let Some(phi_list) = phi_list {
			let handler_attr = cx.body().blocks[block].get::<ExcHandlerAttr>(&a_type::EXC_HANDLER);
			if let Some(handler_attr) = handler_attr {
				// fixPhiInTryCatch does not modify the phi list: iterating a snapshot is equivalent.
				let list: Vec<InsnId> = phi_list.get().get_list().to_vec();
				for phi in list {
					fix_phi_in_try_catch(cx, mth, phi, &handler_attr);
				}
			}
		}
	}
}

/// Java `private static void fixPhiInTryCatch(MethodNode mth, PhiInsn phi, ExcHandlerAttr handlerAttr)`.
fn fix_phi_in_try_catch(cx: &mut Ctx<'_>, mth: MethodId, phi: InsnId, handler_attr: &AttrRef<ExcHandlerAttr>) {
	let mut args_count = InsnNode::get_args_count(cx, phi);
	let mut k = 0;
	while k < args_count {
		let arg = PhiInsn::get_arg(cx, phi, k);
		let assign_insn = RegisterArg::get_assign_insn(cx, arg);
		if should_skip_insn_result(cx, mth, assign_insn, handler_attr) {
			PhiInsn::remove_arg_insn_arg(cx, phi, arg);
			args_count = args_count.wrapping_sub(1);
		} else {
			k += 1;
		}
	}
	if InsnNode::get_args_count(cx, phi) == 0 {
		throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, "PHI empty after try-catch fix!"));
	}
}

/// Java `private static boolean shouldSkipInsnResult(MethodNode mth, InsnNode insn, ExcHandlerAttr handlerAttr)`.
fn should_skip_insn_result(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	insn: Option<InsnId>,
	handler_attr: &AttrRef<ExcHandlerAttr>,
) -> bool {
	if let Some(insn) = insn {
		if InsnNode::get_result(cx, insn).is_some() && cx.body().insns[insn].contains_a_flag(AFlag::TRY_LEAVE) {
			let catch_attr = block_utils::get_catch_attr_for_insn(cx, mth, insn);
			return match catch_attr {
				None => false,
				Some(catch_attr) => {
					// Java `List.contains(o)`: `o.equals(e)` for each element.
					let handler = handler_attr.get().get_handler();
					let handlers = catch_attr.get().get_handlers().to_vec();
					handlers.iter().any(|&e| ExceptionHandler::java_equals(cx, handler, e))
				}
			};
		}
	}
	false
}

/// Java `private static boolean removeBlockerInsns(MethodNode mth)`.
fn remove_blocker_insns(cx: &mut Ctx<'_>, mth: MethodId) -> bool {
	let mut removed = false;
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		let phi_list = get_phi_list(cx, block);
		let Some(phi_list) = phi_list else {
			continue;
		};
		// check if args must be removed
		// The loop body never modifies phi lists (InsnRemover touches block instruction lists
		// only): iterating a snapshot is equivalent to Java's for-each.
		let list: Vec<InsnId> = phi_list.get().get_list().to_vec();
		for phi in list {
			let mut i = 0;
			while i < InsnNode::get_args_count(cx, phi) {
				let arg = PhiInsn::get_arg(cx, phi, i);
				let parent_insn = RegisterArg::get_assign_insn(cx, arg);
				if let Some(parent_insn) = parent_insn {
					if cx.body().insns[parent_insn].contains_a_flag(AFlag::REMOVE) {
						PhiInsn::remove_arg_insn_arg(cx, phi, arg);
						insn_remover::remove_method_node_block_node_insn_node(cx, mth, block, parent_insn);
						removed = true;
					}
				}
				i += 1;
			}
		}
	}
	removed
}

/// Java `private static void tryToFixUselessPhi(MethodNode mth)`.
fn try_to_fix_useless_phi(cx: &mut Ctx<'_>, mth: MethodId) {
	let mut k: i32 = 0;
	let max_tries = (MethodNode::get_s_vars(cx, mth).len() as i32).wrapping_mul(2);
	while fix_useless_phi(cx, mth) {
		let prev = k;
		k = k.wrapping_add(1);
		if prev > max_tries {
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, "Phi nodes fix limit reached!"));
		}
	}
}

/// Java `private static boolean fixUselessPhi(MethodNode mth)`.
fn fix_useless_phi(cx: &mut Ctx<'_>, mth: MethodId) -> bool {
	let mut changed = false;
	let mut insn_to_remove: Vec<InsnId> = Vec::new();
	// The loop body only reads: the live list is borrowed (24f C1).
	for &var in MethodNode::get_s_vars(cx, mth) {
		// phi result not used
		if SSAVar::get_use_count(cx, var) == 0 {
			let assign = SSAVar::get_assign(cx, var);
			let assign_insn = InsnArg::get_parent_insn(cx, assign);
			if let Some(assign_insn) = assign_insn {
				if InsnNode::get_type(cx, assign_insn) == InsnType::PHI {
					insn_to_remove.push(cast_phi_insn(cx, assign_insn));
					changed = true;
				}
			}
		}
	}
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		let phi_list = get_phi_list(cx, block);
		let Some(phi_list) = phi_list else {
			continue;
		};
		// Java `Iterator` with `it.remove()`: index cursor on the live list (fixPhiWithSameArgs
		// never touches phi lists, so only `it.remove()` changes it).
		let mut idx: usize = 0;
		loop {
			let phi = {
				let guard = phi_list.get();
				if idx >= guard.get_list().len() {
					break;
				}
				guard.get_list()[idx]
			};
			if fix_phi_with_same_args(cx, mth, block, phi) {
				phi_list.get().get_list_mut().remove(idx);
				changed = true;
			} else {
				idx += 1;
			}
		}
	}
	remove_phi_list(cx, mth, &mut insn_to_remove);
	changed
}

/// Java `private static boolean fixPhiWithSameArgs(MethodNode mth, BlockNode block, PhiInsn phi)`.
fn fix_phi_with_same_args(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId, phi: InsnId) -> bool {
	if InsnNode::get_args_count(cx, phi) == 0 {
		let result = InsnNode::get_result(cx, phi).expect("NPE: phi.getResult()");
		let res_var = RegisterArg::get_s_var(cx, result).expect("NPE: phi.getResult().getSVar()");
		// phi has no args, so removeArg never finds useArg and the use list is not modified:
		// iterating a snapshot is equivalent.
		let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, res_var).to_vec();
		for use_arg in use_list {
			let use_insn = InsnArg::get_parent_insn(cx, use_arg);
			if let Some(use_insn) = use_insn {
				if InsnNode::get_type(cx, use_insn) == InsnType::PHI {
					PhiInsn::remove_arg_insn_arg(cx, phi, use_arg);
				}
			}
		}
		insn_remover::remove_method_node_block_node_insn_node(cx, mth, block, phi);
		return true;
	}
	let all_same = InsnNode::get_args_count(cx, phi) == 1 || is_same_args(cx, phi);
	if all_same {
		let arg0 = PhiInsn::get_arg(cx, phi, 0);
		return replace_phi_with_move(cx, mth, block, phi, arg0);
	}
	let same_var = is_same_move(cx, phi);
	if let Some(same_var) = same_var {
		let assign = SSAVar::get_assign(cx, same_var);
		let same_arg = RegisterArg::duplicate(cx, assign);
		if inline_phi_insn(cx, mth, block, phi, same_arg) {
			// Java for-each over phi.getArguments(): ArrayList.Itr semantics on the live list.
			let mut it = ArrayListItr::new(InsnNode::get_arg_list(cx, phi));
			while it.has_next(InsnNode::get_arg_list(cx, phi)) {
				let arg = it.next(InsnNode::get_arg_list(cx, phi));
				let reg = cast_register_arg(cx, arg);
				let move_insn = RegisterArg::get_assign_insn(cx, reg);
				if let Some(move_insn) = move_insn {
					cx.body_mut().insns[move_insn].add_a_flag(AFlag::REMOVE);
					insn_remover::remove_method_node_insn_node(cx, mth, Some(move_insn));
				}
			}
			return true;
		}
	}
	false
}

/// Java `private static boolean isSameArgs(PhiInsn phi)`.
fn is_same_args(cx: &Ctx<'_>, phi: InsnId) -> bool {
	let mut all_same = true;
	let mut var: Option<SsaVarId> = None;
	let mut i = 0;
	while i < InsnNode::get_args_count(cx, phi) {
		let arg = PhiInsn::get_arg(cx, phi, i);
		if var.is_none() {
			var = RegisterArg::get_s_var(cx, arg);
		} else if var != RegisterArg::get_s_var(cx, arg) {
			all_same = false;
			break;
		}
		i += 1;
	}
	all_same
}

/// Java `private static SSAVar isSameMove(PhiInsn phi)`.
fn is_same_move(cx: &Ctx<'_>, phi: InsnId) -> Option<SsaVarId> {
	let mut var: Option<SsaVarId> = None;
	let args_count = InsnNode::get_args_count(cx, phi);
	let mut i = 0;
	while i < args_count {
		let arg = PhiInsn::get_arg(cx, phi, i);
		let arg_s_var = RegisterArg::get_s_var(cx, arg).expect("NPE: arg.getSVar()");
		if SSAVar::get_use_count(cx, arg_s_var) != 1 {
			return None;
		}
		let assign_insn = RegisterArg::get_assign_insn(cx, arg);
		let Some(assign_insn) = assign_insn else {
			return None;
		};
		if InsnNode::get_type(cx, assign_insn) != InsnType::MOVE {
			return None;
		}
		let move_arg = InsnNode::get_arg(cx, assign_insn, 0);
		if !InsnArg::is_register(cx, move_arg) {
			return None;
		}
		let move_var = RegisterArg::get_s_var(cx, cast_register_arg(cx, move_arg));
		if var.is_none() {
			var = move_var;
		} else if var != move_var {
			return None;
		}
		i += 1;
	}
	var
}

/// Java `private static boolean removePhiList(MethodNode mth, List<PhiInsn> insnToRemove)`.
fn remove_phi_list(cx: &mut Ctx<'_>, mth: MethodId, insn_to_remove: &mut Vec<InsnId>) -> bool {
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		let phi_list = get_phi_list(cx, block);
		let Some(phi_list) = phi_list else {
			continue;
		};
		for &phi_insn in insn_to_remove.iter() {
			// Java `list.remove(Object)`: first element with `phiInsn.equals(e)` (InsnNode
			// equals is identity).
			let removed = {
				let mut guard = phi_list.get();
				let list = guard.get_list_mut();
				match list.iter().position(|&e| e == phi_insn) {
					Some(pos) => {
						list.remove(pos);
						true
					}
					None => false,
				}
			};
			if removed {
				// The body never modifies the phi's argument list: walk the live list (24f C1).
				let mut aw = LiveWalk::new();
				while let Some(arg) = aw.next(InsnNode::get_arguments(cx, phi_insn)) {
					// JAVA: arg == null unreachable — InsnNode.arguments never holds null.
					let s_var = RegisterArg::get_s_var(cx, cast_register_arg(cx, arg));
					if let Some(s_var) = s_var {
						SSAVar::remove_used_in_phi(cx, s_var, phi_insn);
					}
				}
				insn_remover::remove_method_node_block_node_insn_node(cx, mth, block, phi_insn);
			}
		}
		let is_empty = phi_list.get().get_list().is_empty();
		if is_empty {
			cx.body_mut().blocks[block].remove_i_jadx_attr_type(&a_type::PHI_LIST);
		}
	}
	insn_to_remove.clear();
	true
}

/// Java `private static boolean replacePhiWithMove(MethodNode mth, BlockNode block, PhiInsn phi, RegisterArg arg)`.
fn replace_phi_with_move(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId, phi: InsnId, arg: ArgId) -> bool {
	let phi_index = insn_list::get_index_list_insn_node(BlockNode::get_instructions(cx, block), phi);
	if phi_index == -1 {
		return false;
	}
	let phi_result = InsnNode::get_result(cx, phi).expect("NPE: phi.getResult()");
	let assign = RegisterArg::get_s_var(cx, phi_result);
	let arg_var = RegisterArg::get_s_var(cx, arg);
	if let Some(arg_var) = arg_var {
		SSAVar::remove_use(cx, arg_var, arg);
		SSAVar::remove_used_in_phi(cx, arg_var, phi);
	}
	// try inline
	let arg0 = PhiInsn::get_arg(cx, phi, 0);
	if inline_phi_insn(cx, mth, block, phi, arg0) {
		BlockNode::get_instructions_mut(cx, block).remove_at(phi_index as usize);
	} else {
		SSAVar::remove_used_in_phi(cx, assign.expect("NPE: phi.getResult().getSVar()"), phi);

		let m = InsnNode::new_insn_type_int(cx, InsnType::MOVE, 1);
		cx.body_mut().insns[m].add_a_flag(AFlag::SYNTHETIC);
		let phi_result = InsnNode::get_result(cx, phi);
		InsnNode::set_result(cx, m, phi_result);
		InsnNode::add_arg(cx, m, arg);
		let arg_s_var = RegisterArg::get_s_var(cx, arg).expect("NPE: arg.getSVar()");
		SSAVar::use_(cx, arg_s_var, arg);
		BlockNode::get_instructions_mut(cx, block).set(phi_index as usize, m);
	}
	true
}

/// Java `private static boolean inlinePhiInsn(MethodNode mth, BlockNode block, PhiInsn phi, RegisterArg inlineArg)`.
fn inline_phi_insn(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId, phi: InsnId, inline_arg: ArgId) -> bool {
	let phi_result = InsnNode::get_result(cx, phi).expect("NPE: phi.getResult()");
	let res_var = RegisterArg::get_s_var(cx, phi_result);
	let Some(res_var) = res_var else {
		return false;
	};
	if RegisterArg::get_s_var(cx, inline_arg).is_none() {
		return false;
	}
	// Java `new ArrayList<>(useList)`.
	let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, res_var).to_vec();
	for use_arg in use_list {
		let use_insn = InsnArg::get_parent_insn(cx, use_arg);
		let Some(use_insn) = use_insn else {
			return false;
		};
		if use_insn == phi {
			return false;
		}
		if RegisterArg::get_reg_num(cx, use_arg) == RegisterArg::get_reg_num(cx, inline_arg) {
			// replace SSAVar in 'useArg' to SSAVar from 'arg'
			// no need to replace whole RegisterArg
			let use_s_var = RegisterArg::get_s_var(cx, use_arg).expect("NPE: useArg.getSVar()");
			SSAVar::remove_use(cx, use_s_var, use_arg);
			let inline_s_var = RegisterArg::get_s_var(cx, inline_arg).expect("NPE: inlineArg.getSVar()");
			SSAVar::use_(cx, inline_s_var, use_arg);
		} else if !InsnNode::replace_arg(cx, use_insn, use_arg, inline_arg) {
			return false;
		}
	}
	if cx.body().blocks[block].contains_i_jadx_attr_type(&a_type::EXC_HANDLER) {
		// don't inline into exception handler
		let assign_insn = RegisterArg::get_assign_insn(cx, inline_arg);
		if let Some(assign_insn) = assign_insn {
			if !InsnNode::is_const_insn(cx, assign_insn) {
				cx.body_mut().insns[assign_insn].add_a_flag(AFlag::DONT_INLINE);
			}
		}
	}
	insn_remover::unbind_insn(cx, Some(mth), phi);
	true
}

/// Java `private static void markThisArgs(RegisterArg thisArg)`.
fn mark_this_args(cx: &mut Ctx<'_>, this_arg: Option<ArgId>) {
	if let Some(this_arg) = this_arg {
		mark_one_arg_as_this(cx, this_arg);
		// Java `useList.forEach(..)`: the action never modifies this use list.
		// (it only adds flags, and recurses on other vars), so the live list is walked (24f C1).
		let s_var = RegisterArg::get_s_var(cx, this_arg).expect("NPE: thisArg.getSVar()");
		let mut uw = LiveWalk::new();
		while let Some(arg) = uw.next(SSAVar::get_use_list(cx, s_var)) {
			mark_one_arg_as_this(cx, arg);
		}
	}
}

/// Java `private static void markOneArgAsThis(RegisterArg arg)`.
fn mark_one_arg_as_this(cx: &mut Ctx<'_>, arg: ArgId) {
	// JAVA: arg == null unreachable — callers pass a non-null thisArg or SSAVar.useList elements
	// (PORTING.md resolved question 3).
	cx.body_mut().args[arg].typed.attr_node.add_a_flag(AFlag::THIS);
	cx.body_mut().args[arg].typed.attr_node.add_a_flag(AFlag::IMMUTABLE_TYPE);
	// mark all moved 'this'
	let parent_insn = InsnArg::get_parent_insn(cx, arg);
	if let Some(parent_insn) = parent_insn {
		if InsnNode::get_type(cx, parent_insn) == InsnType::MOVE && InsnNode::get_arg(cx, parent_insn, 0) == arg {
			let res_arg = InsnNode::get_result(cx, parent_insn).expect("NPE: parentInsn.getResult()");
			if RegisterArg::get_reg_num(cx, res_arg) != RegisterArg::get_reg_num(cx, arg)
				&& !SSAVar::is_used_in_phi(cx, RegisterArg::get_s_var(cx, res_arg).expect("NPE: resArg.getSVar()"))
			{
				mark_this_args(cx, Some(res_arg));
				cx.body_mut().insns[parent_insn].add_a_flag(AFlag::DONT_GENERATE);
			}
		}
	}
}

/// Java `private static void hidePhiInsns(MethodNode mth)`.
fn hide_phi_insns(cx: &mut Ctx<'_>, mth: MethodId) {
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(live_blocks(cx, mth)) {
		// Java `removeIf(insn -> insn.getType() == InsnType.PHI)`: evaluate the predicate per
		// element in order, then remove.
		let is_phi: Vec<bool> = BlockNode::get_instructions(cx, block)
			.iter()
			.map(|&insn| InsnNode::get_type(cx, insn) == InsnType::PHI)
			.collect();
		let mut idx: usize = 0;
		BlockNode::get_instructions_mut(cx, block).remove_if(|_| {
			let r = is_phi[idx];
			idx += 1;
			r
		});
	}
}

/// Java `private static void removeUnusedInvokeResults(MethodNode mth)`.
fn remove_unused_invoke_results(cx: &mut Ctx<'_>, mth: MethodId) {
	// Java `Iterator` with `it.remove()`: index cursor on the live list (setResult does not
	// touch mth.sVars).
	let mut idx: usize = 0;
	while idx < MethodNode::get_s_vars(cx, mth).len() {
		let ssa_var = MethodNode::get_s_vars(cx, mth)[idx];
		let mut removed = false;
		if SSAVar::get_use_count(cx, ssa_var) == 0 {
			let assign = SSAVar::get_assign(cx, ssa_var);
			let parent_insn = InsnArg::get_parent_insn(cx, assign);
			if let Some(parent_insn) = parent_insn {
				if InsnNode::get_type(cx, parent_insn) == InsnType::INVOKE {
					InsnNode::set_result(cx, parent_insn, None);
					cx.body_of_mut(mth).s_vars.remove_at(idx);
					removed = true;
				}
			}
		}
		if !removed {
			idx += 1;
		}
	}
}
