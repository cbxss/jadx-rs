// Ported from jadx-core/src/main/java/jadx/core/utils/DebugChecks.java

//! Check invariants and information consistency for blocks, instructions, registers, SSA variables.
//! These checks are very expensive and executed only in tests.
//!
//! Java `public class DebugChecks` has only static members → free functions in this module.

use std::sync::LazyLock;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
use crate::core::dex::attributes::nodes::phi_list_attr::PhiListAttr;
use crate::core::dex::attributes::nodes::tmp_edge_attr::TmpEdgeAttr;
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::if_node::IfNode;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::mods::ternary_insn::TernaryInsn;
use crate::core::dex::instructions::phi_insn::PhiInsn;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::regions::conditions::if_condition::IfCondition;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::utils::block_utils;
use crate::core::utils::debug_checks_pass::DebugChecksPass;
use crate::core::utils::debug_utils;
use crate::core::utils::exceptions::jadx_runtime_exception;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, InsnId, MethodId, Shared};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::util::HashSet;
use crate::java::{JStr, JStrBuilder};

/// Java `private static final Set<String> IGNORE_CHECKS = new HashSet<>(List.of(...))`.
/// Lookup only (never iterated).
static IGNORE_CHECKS: LazyLock<HashSet<JStr>> = LazyLock::new(|| {
	let mut set = HashSet::new();
	set.add(JStr::from("PrepareForCodeGen"));
	set.add(JStr::from("RenameVisitor"));
	set.add(JStr::from("DotGraphVisitor"));
	set
});

/// Java `throw new JadxRuntimeException(msg)`.
fn throw_jadx(msg: JStrBuilder) -> ! {
	throw(jadx_runtime_exception::new_string(Some(msg.build())))
}

/// Java `public static List<IDexTreeVisitor> insertPasses(List<IDexTreeVisitor> passes)`.
///
/// `IDexTreeVisitor` has identity equality and no Rust type in `TYPES.tsv` → `Shared<dyn ..>`
/// (resolved question 9). The result is stored into `Vec<IDexTreeVisitor>` fields
/// (`RootNode.preDecompilePasses`, `ProcessClass.passes`, OWNERSHIP.tsv) → `Vec`.
pub fn insert_passes(passes: &[Shared<dyn IDexTreeVisitor>]) -> Vec<Shared<dyn IDexTreeVisitor>> {
	let size = passes.len();
	let mut list: Vec<Shared<dyn IDexTreeVisitor>> = Vec::with_capacity(size.wrapping_mul(2));
	for pass in passes {
		list.push(pass.clone());
		let name = pass.get_ref().get_name();
		if !IGNORE_CHECKS.contains(&name) {
			list.push(Shared::new(DebugChecksPass::new(name)).upcast(|a| a as _));
		}
	}
	list
}

/// Java `public static void runChecksAfterVisitor(MethodNode mth, String visitor)`.
pub fn run_checks_after_visitor(cx: &mut Ctx<'_>, mth: MethodId, visitor: &JStr) {
	match java_try(|| {
		check_method(cx, mth);
		Ok(())
	}) {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			let mut msg = JStrBuilder::new();
			msg.append_str("Debug check failed after visitor: ");
			msg.append(visitor);
			// Java `mth.addError(..)`: inherited from NotificationAttrNode
			NotificationAttrNode::add_error(cx.root, mth, msg.build(), e);
		}
		// Not an Exception (an Error): not caught in Java. The body only returns Ok, so `e` came from
		// an unwind and is unchecked; `rethrow()` would unwind too, but this fn returns `()`.
		Err(e) => throw(e),
	}
}

/// Java `public static void checkMethod(MethodNode mth)`.
pub fn check_method(cx: &mut Ctx<'_>, mth: MethodId) {
	let basic_blocks: Option<Vec<BlockId>> = MethodNode::get_basic_blocks(cx, mth).map(|b| b.to_vec());
	if utils::is_empty_collection(basic_blocks.as_deref()) {
		return;
	}
	for block in basic_blocks.expect("NPE: mth.getBasicBlocks()") {
		let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
		for insn in insns {
			check_insn(cx, mth, block, insn);
		}
	}
	check_ssa_vars(cx, mth);
	quick_check_phi_insn(cx, mth);
	// checkPHI(mth);
}

/// Java `private static void checkInsn(MethodNode mth, BlockNode block, InsnNode insn)`.
fn check_insn(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId, insn: InsnId) {
	if let Some(result) = InsnNode::get_result(cx, insn) {
		check_var(cx, mth, insn, result);
	}
	let args: Vec<ArgId> = InsnNode::get_arguments(cx, insn).to_vec();
	for arg in args {
		let is_register = matches!(cx.body().args[arg].kind, InsnArgKind::RegisterArg(..));
		let is_insn_wrap = matches!(cx.body().args[arg].kind, InsnArgKind::InsnWrapArg(..));
		if is_register {
			check_var(cx, mth, insn, arg);
		} else if is_insn_wrap {
			let wrap_insn = InsnWrapArg::get_wrap_insn(cx, arg);
			if cx.body().insns[wrap_insn].contains_a_flag(AFlag::DONT_GENERATE)
				&& !cx.body().insns[insn].contains_a_flag(AFlag::DONT_GENERATE)
				&& !cx.root.arenas.methods[mth].contains_a_flag(AFlag::DONT_GENERATE)
			{
				let mut msg = JStrBuilder::new();
				msg.append_str("Not generated wrapped insn: \n ");
				msg.append(&InsnNode::to_jstring(cx, wrap_insn));
				msg.append_str(",\nouter insn:\n ");
				msg.append(&InsnNode::to_jstring(cx, insn));
				throw_jadx(msg);
			}
			if InsnNode::get_result(cx, wrap_insn).is_some()
				&& !cx.body().insns[wrap_insn].contains_a_flag(AFlag::FORCE_ASSIGN_INLINE)
			{
				let mut msg = JStrBuilder::new();
				msg.append_str("Wrapped insn result should be removed: \n ");
				msg.append(&InsnNode::to_jstring(cx, wrap_insn));
				msg.append_str(",\nouter insn:\n ");
				msg.append(&InsnNode::to_jstring(cx, insn));
				throw_jadx(msg);
			}
			check_insn(cx, mth, block, wrap_insn);
		}
	}
	match InsnNode::get_type(cx, insn) {
		InsnType::TERNARY => {
			// Java `(TernaryInsn) insn`
			if !matches!(cx.body().insns[insn].kind, InsnNodeKind::TernaryInsn(..)) {
				panic!("ClassCastException: insn is not a TernaryInsn");
			}
			let condition = TernaryInsn::get_condition(cx, insn);
			let reg_args = IfCondition::get_register_args(cx, condition);
			for arg in reg_args.into_iter() {
				check_var(cx, mth, insn, arg);
			}
		}

		InsnType::IF => {
			// Java `(IfNode) insn`
			if !matches!(cx.body().insns[insn].kind, InsnNodeKind::IfNode(..)) {
				panic!("ClassCastException: insn is not an IfNode");
			}
			let then_block = IfNode::get_then_block(cx, insn);
			let else_block = IfNode::get_else_block(cx, insn);
			// Java `ifNode.getThenBlock().equals(ifNode.getElseBlock())`: NPE on null receiver,
			// `equals(null)` is false.
			let then_equals_else = match else_block {
				Some(else_block) => BlockNode::java_equals(cx, then_block.expect("NPE: ifNode.getThenBlock()"), else_block),
				None => {
					then_block.expect("NPE: ifNode.getThenBlock()");
					false
				}
			};
			if !then_equals_else {
				// exclude temp edges
				let successors: Vec<BlockId> = BlockNode::get_successors(cx, block).to_vec();
				let branches = successors.iter().filter(|&&b| !has_tmp_edge(cx, block, b)).count() as i32;
				if branches != 2 {
					debug_utils::dump_raw_method_node_string(cx, mth, &JStr::from("error"));
					let mut msg = JStrBuilder::new();
					msg.append_str("Incorrect if block successors count: ");
					msg.append_str(&branches.to_string());
					msg.append_str(" (expect 2), block: ");
					msg.append(&BlockNode::to_jstring(cx, block));
					throw_jadx(msg);
				}
			}
			let cx_ref: &Ctx<'_> = cx;
			check_block(cx_ref, mth, then_block, &|| {
				let mut sb = JStrBuilder::new();
				sb.append_str("then block in if insn: ");
				sb.append(&InsnNode::to_jstring(cx_ref, insn));
				sb.build()
			});
			check_block(cx_ref, mth, else_block, &|| {
				let mut sb = JStrBuilder::new();
				sb.append_str("else block in if insn: ");
				sb.append(&InsnNode::to_jstring(cx_ref, insn));
				sb.build()
			});
		}

		_ => {}
	}
}

/// Java `private static boolean hasTmpEdge(BlockNode start, BlockNode end)`.
fn has_tmp_edge(cx: &Ctx<'_>, start: BlockId, end: BlockId) -> bool {
	let tmp_edge_attr = cx.body().blocks[end].get::<TmpEdgeAttr>(&a_type::TMP_EDGE);
	let tmp_edge_attr = match tmp_edge_attr {
		None => return false,
		Some(a) => a,
	};
	let attr_block = tmp_edge_attr.get().get_block();
	BlockNode::java_equals(cx, attr_block, start)
}

/// Java `private static void checkBlock(MethodNode mth, BlockNode block, Supplier<String> source)`.
/// `block` is nullable here: callers pass `IfNode.getThenBlock()/getElseBlock()` (OWNERSHIP.tsv
/// `Option<BlockId>`); Java `List.contains(null)` is false for a block list.
fn check_block(cx: &Ctx<'_>, mth: MethodId, block: Option<BlockId>, source: &dyn Fn() -> JStr) {
	let basic_blocks = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()");
	// Java `List.contains` uses `BlockNode.equals`
	let contains = match block {
		Some(block) => basic_blocks.iter().any(|&b| BlockNode::java_equals(cx, block, b)),
		None => false,
	};
	if !contains {
		let mut msg = JStrBuilder::new();
		msg.append_str("Block not registered in method: ");
		// Java `"" + block`: nullable → "null"
		match block {
			Some(block) => msg.append(&BlockNode::to_jstring(cx, block)),
			None => msg.append_str("null"),
		};
		msg.append_str(" from ");
		msg.append(&source());
		throw_jadx(msg);
	}
}

/// Java `private static void checkVar(MethodNode mth, InsnNode insn, RegisterArg reg)`.
fn check_var(cx: &Ctx<'_>, mth: MethodId, insn: InsnId, reg: ArgId) {
	check_register_arg(cx, mth, reg);

	let s_var = RegisterArg::get_s_var(cx, reg);
	let s_var = match s_var {
		None => {
			if cx.body().args[reg].contains_a_flag(AFlag::DONT_GENERATE)
				|| cx.body().insns[insn].contains_a_flag(AFlag::DONT_GENERATE)
			{
				return;
			}
			if utils::not_empty_collection(Some(MethodNode::get_s_vars(cx, mth))) {
				let mut msg = JStrBuilder::new();
				msg.append_str("Null SSA var in ");
				msg.append(&InsnArg::to_jstring(cx, reg));
				msg.append_str(" at ");
				msg.append(&InsnNode::to_jstring(cx, insn));
				throw_jadx(msg);
			}
			return;
		}
		Some(s_var) => s_var,
	};
	if utils::index_in_list_by_ref(MethodNode::get_s_vars(cx, mth), &s_var) == -1 {
		let mut msg = JStrBuilder::new();
		msg.append_str("SSA var not present in method vars list, var: ");
		msg.append(&SSAVar::to_jstring(cx, s_var));
		msg.append_str(" from insn: ");
		msg.append(&InsnNode::to_jstring(cx, insn));
		throw_jadx(msg);
	}
	let res_arg = InsnNode::get_result(cx, insn);
	let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, s_var).to_vec();
	if res_arg == Some(reg) {
		if SSAVar::get_assign_insn(cx, s_var) != Some(insn) {
			let mut msg = JStrBuilder::new();
			msg.append_str("Incorrect assign in ssa var: ");
			msg.append(&SSAVar::to_jstring(cx, s_var));
			msg.append_str("\n expected: ");
			// Java `"" + sVar.getAssignInsn()`: nullable → "null"
			match SSAVar::get_assign_insn(cx, s_var) {
				Some(assign_insn) => msg.append(&InsnNode::to_jstring(cx, assign_insn)),
				None => msg.append_str("null"),
			};
			msg.append_str("\n got: ");
			msg.append(&InsnNode::to_jstring(cx, insn));
			throw_jadx(msg);
		}
	} else if !utils::contains_in_list_by_ref(&use_list, &reg) {
		let mut msg = JStrBuilder::new();
		msg.append_str("Incorrect use list in ssa var: ");
		msg.append(&SSAVar::to_jstring(cx, s_var));
		msg.append_str(", register not listed.");
		msg.append_str("\n insn: ");
		msg.append(&InsnNode::to_jstring(cx, insn));
		throw_jadx(msg);
	}
	for use_arg in use_list {
		check_register_arg(cx, mth, use_arg);
	}
}

/// Java `private static void checkSSAVars(MethodNode mth)`.
fn check_ssa_vars(cx: &Ctx<'_>, mth: MethodId) {
	let s_vars: Vec<_> = MethodNode::get_s_vars(cx, mth).to_vec();
	for ssa_var in s_vars {
		let assign_arg = SSAVar::get_assign(cx, ssa_var);
		if cx.body().args[assign_arg].contains_a_flag(AFlag::REMOVE) {
			// ignore removed vars
			continue;
		}
		let assign_insn = InsnArg::get_parent_insn(cx, assign_arg);
		if let Some(assign_insn) = assign_insn {
			if insn_missing(cx, mth, assign_insn) {
				let mut msg = JStrBuilder::new();
				msg.append_str("Insn not found for assign arg in SSAVar: ");
				msg.append(&SSAVar::to_jstring(cx, ssa_var));
				msg.append_str(", insn: ");
				msg.append(&InsnNode::to_jstring(cx, assign_insn));
				throw_jadx(msg);
			}
			let res_arg = match InsnNode::get_result(cx, assign_insn) {
				None => {
					let mut msg = JStrBuilder::new();
					msg.append_str("SSA assign insn result missing. SSAVar: ");
					msg.append(&SSAVar::to_jstring(cx, ssa_var));
					msg.append_str(", insn: ");
					msg.append(&InsnNode::to_jstring(cx, assign_insn));
					throw_jadx(msg);
				}
				Some(r) => r,
			};
			let assign_var = RegisterArg::get_s_var(cx, res_arg);
			// Java `assignVar.equals(ssaVar)`: NPE on a null receiver.
			let assign_var_id = assign_var.expect("NPE: resArg.getSVar()");
			if !SSAVar::java_equals(cx, assign_var_id, ssa_var) {
				let mut msg = JStrBuilder::new();
				msg.append_str("Unexpected SSAVar in assign. ");
				msg.append_str("Expected: ");
				msg.append(&SSAVar::to_jstring(cx, ssa_var));
				msg.append_str(", got: ");
				msg.append(&SSAVar::to_jstring(cx, assign_var_id));
				msg.append_str(", insn: ");
				msg.append(&InsnNode::to_jstring(cx, assign_insn));
				throw_jadx(msg);
			}
		}
		let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, ssa_var).to_vec();
		for arg in use_list {
			let use_insn = match InsnArg::get_parent_insn(cx, arg) {
				None => {
					let mut msg = JStrBuilder::new();
					msg.append_str("Parent insn can't be null for arg in use list of SSAVar: ");
					msg.append(&SSAVar::to_jstring(cx, ssa_var));
					throw_jadx(msg);
				}
				Some(i) => i,
			};
			if insn_missing(cx, mth, use_insn) {
				let mut msg = JStrBuilder::new();
				msg.append_str("Insn not found for use arg for SSAVar: ");
				msg.append(&SSAVar::to_jstring(cx, ssa_var));
				msg.append_str(", insn: ");
				msg.append(&InsnNode::to_jstring(cx, use_insn));
				throw_jadx(msg);
			}
			let arg_index = InsnNode::get_arg_index(cx, use_insn, arg);
			if arg_index == -1 {
				let mut msg = JStrBuilder::new();
				msg.append_str("Use arg not found in insn for SSAVar: ");
				msg.append(&SSAVar::to_jstring(cx, ssa_var));
				msg.append_str(", insn: ");
				msg.append(&InsnNode::to_jstring(cx, use_insn));
				throw_jadx(msg);
			}
			let found_arg = InsnNode::get_arg(cx, use_insn, arg_index);
			if !InsnArg::java_equals(cx, found_arg, arg) {
				let mut msg = JStrBuilder::new();
				msg.append_str("Incorrect use arg in insn for SSAVar: ");
				msg.append(&SSAVar::to_jstring(cx, ssa_var));
				msg.append_str(", insn: ");
				msg.append(&InsnNode::to_jstring(cx, use_insn));
				msg.append_str(", arg: ");
				msg.append(&InsnArg::to_jstring(cx, found_arg));
				throw_jadx(msg);
			}
		}
	}
}

/// Java `private static boolean insnMissing(MethodNode mth, InsnNode insn)`.
fn insn_missing(cx: &Ctx<'_>, mth: MethodId, insn: InsnId) -> bool {
	if cx.body().insns[insn].contains_a_flag(AFlag::HIDDEN) {
		// skip search
		return false;
	}
	let block = block_utils::get_block_by_insn_method_node_insn_node(cx, mth, Some(insn));
	block.is_none()
}

/// Java `private static void checkRegisterArg(MethodNode mth, RegisterArg reg)`.
fn check_register_arg(cx: &Ctx<'_>, mth: MethodId, reg: ArgId) {
	let parent_insn = match InsnArg::get_parent_insn(cx, reg) {
		None => {
			if cx.body().args[reg].contains_a_flag(AFlag::METHOD_ARGUMENT) {
				return;
			}
			let mut msg = JStrBuilder::new();
			msg.append_str("Null parentInsn for reg: ");
			msg.append(&InsnArg::to_jstring(cx, reg));
			throw_jadx(msg);
		}
		Some(p) => p,
	};
	if !cx.body().insns[parent_insn].contains_a_flag(AFlag::HIDDEN) {
		if InsnNode::get_result(cx, parent_insn) != Some(reg) && !InsnNode::contains_arg(cx, parent_insn, reg) {
			let mut msg = JStrBuilder::new();
			msg.append_str("Incorrect parentInsn: ");
			msg.append(&InsnNode::to_jstring(cx, parent_insn));
			msg.append_str(", must contains arg: ");
			msg.append(&InsnArg::to_jstring(cx, reg));
			throw_jadx(msg);
		}
		let parent_insn_block = block_utils::get_block_by_insn_method_node_insn_node(cx, mth, Some(parent_insn));
		if parent_insn_block.is_none() {
			let mut msg = JStrBuilder::new();
			msg.append_str("Parent insn not found in blocks tree for: ");
			msg.append(&InsnArg::to_jstring(cx, reg));
			msg.append_str("\n insn: ");
			msg.append(&InsnNode::to_jstring(cx, parent_insn));
			throw_jadx(msg);
		}
	}
}

/// Java `public static void quickCheckPhiInsn(MethodNode mth)`.
pub fn quick_check_phi_insn(cx: &Ctx<'_>, mth: MethodId) {
	if MethodNode::get_s_vars(cx, mth).is_empty() {
		return;
	}
	let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
	for block in blocks {
		let phi_list_attr = cx.body().blocks[block].get::<PhiListAttr>(&a_type::PHI_LIST);
		if let Some(phi_list_attr) = phi_list_attr {
			let phi_list: Vec<InsnId> = phi_list_attr.get().get_list().to_vec();
			for phi_insn in phi_list {
				check_phi_arg(cx, mth, phi_insn, InsnNode::get_result(cx, phi_insn), &|| JStr::from("result"));
				let args_count = InsnNode::get_args_count(cx, phi_insn);
				for i in 0..args_count {
					let arg_num = i;
					check_phi_arg(cx, mth, phi_insn, Some(PhiInsn::get_arg(cx, phi_insn, arg_num)), &|| {
						let mut sb = JStrBuilder::new();
						sb.append_str("arg_");
						sb.append_str(&arg_num.to_string());
						sb.build()
					});
				}
			}
		}
	}
}

/// Java `private static void checkPhiArg(MethodNode mth, PhiInsn phiInsn, RegisterArg arg,
/// Supplier<String> argName)`. `arg` is nullable (`phiInsn.getResult()`).
fn check_phi_arg(cx: &Ctx<'_>, _mth: MethodId, phi_insn: InsnId, arg: Option<ArgId>, arg_name: &dyn Fn() -> JStr) {
	let arg = match arg {
		None => {
			let mut msg = JStrBuilder::new();
			msg.append_str("Null ");
			msg.append(&arg_name());
			msg.append_str(" in PHI insn: ");
			msg.append(&InsnNode::to_jstring(cx, phi_insn));
			throw_jadx(msg);
		}
		Some(a) => a,
	};
	if RegisterArg::get_s_var(cx, arg).is_none() {
		let mut msg = JStrBuilder::new();
		msg.append_str("Null SSA variable in ");
		msg.append(&arg_name());
		msg.append_str(" in PHI insn: ");
		msg.append(&InsnNode::to_jstring(cx, phi_insn));
		throw_jadx(msg);
	}
}

/// Java `private static void checkPHI(MethodNode mth)` (unused in Java: its call is commented out).
#[allow(dead_code)]
fn check_phi(cx: &Ctx<'_>, mth: MethodId) {
	let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
	for block in blocks {
		let mut phis: Vec<InsnId> = Vec::new();
		let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
		for insn in insns {
			if InsnNode::get_type(cx, insn) == InsnType::PHI {
				// Java `(PhiInsn) insn`
				if !matches!(cx.body().insns[insn].kind, InsnNodeKind::PhiInsn(..)) {
					panic!("ClassCastException: insn is not a PhiInsn");
				}
				let phi = insn;
				phis.push(phi);
				if InsnNode::get_args_count(cx, phi) == 0 {
					throw_jadx({
						let mut msg = JStrBuilder::new();
						msg.append_str("No args and binds in PHI");
						msg
					});
				}
				let args: Vec<ArgId> = InsnNode::get_arguments(cx, insn).to_vec();
				for arg in args {
					if matches!(cx.body().args[arg].kind, InsnArgKind::RegisterArg(..)) {
						let b = PhiInsn::get_block_by_arg(cx, phi, arg);
						if b.is_none() {
							throw_jadx({
								let mut msg = JStrBuilder::new();
								msg.append_str("Predecessor block not found");
								msg
							});
						}
					} else {
						throw_jadx({
							let mut msg = JStrBuilder::new();
							msg.append_str("Not register in phi insn");
							msg
						});
					}
				}
			}
		}
		let phi_list_attr = cx.body().blocks[block].get::<PhiListAttr>(&a_type::PHI_LIST);
		match phi_list_attr {
			None => {
				if !phis.is_empty() {
					throw_jadx({
						let mut msg = JStrBuilder::new();
						msg.append_str("Missing PHI list attribute");
						msg
					});
				}
			}
			Some(phi_list_attr) => {
				let phi_list: Vec<InsnId> = phi_list_attr.get().get_list().to_vec();
				if phi_list.is_empty() {
					throw_jadx({
						let mut msg = JStrBuilder::new();
						msg.append_str("Empty PHI list attribute");
						msg
					});
				}
				// Java `containsAll` uses `InsnNode.equals` (identity, TYPES.tsv) → ID equality.
				if !phi_list.iter().all(|p| phis.contains(p)) || !phis.iter().all(|p| phi_list.contains(p)) {
					throw_jadx({
						let mut msg = JStrBuilder::new();
						msg.append_str("Instructions not match");
						msg
					});
				}
			}
		}
	}
	let s_vars: Vec<_> = MethodNode::get_s_vars(cx, mth).to_vec();
	for ssa_var in s_vars {
		let used_in_phi_list: Vec<InsnId> = SSAVar::get_used_in_phi(cx, ssa_var).to_vec();
		for used_in_phi in used_in_phi_list {
			let mut found = false;
			let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, ssa_var).to_vec();
			for use_arg in use_list {
				let parent_insn = InsnArg::get_parent_insn(cx, use_arg);
				if parent_insn.is_some() && parent_insn == Some(used_in_phi) {
					found = true;
					break;
				}
			}
			if !found {
				throw_jadx({
					let mut msg = JStrBuilder::new();
					msg.append_str("Used in phi incorrect");
					msg
				});
			}
		}
	}
}
