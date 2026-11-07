// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/TernaryMod.java

//! Java `public class TernaryMod extends AbstractRegionVisitor implements IRegionIterativeVisitor`.
//!
//! Convert 'if' to ternary operation
//!
//! Value class (TYPES.tsv scope `value`, identity equality) with no fields and a private
//! constructor. Java statics are free functions of this module.
//!
//! `IContainer` is the `Container` ref-enum; `IRegion` / `IfRegion` / `Region` are `RegionId` with
//! the subclass named by `AbstractRegionKind` (PORTING.md resolved question 2). `PhiInsn` /
//! `TernaryInsn` are `InsnId` with the subclass in `InsnNodeKind`.

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::insn_arg::{self, InsnArg};
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::mods::ternary_insn::TernaryInsn;
use crate::core::dex::instructions::phi_insn::PhiInsn;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::i_region;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::regions::conditions::condition_region::ConditionRegion;
use crate::core::dex::regions::conditions::if_region::IfRegion;
use crate::core::dex::regions::region::Region;
use crate::core::dex::visitors::regions::abstract_region_visitor::AbstractRegionVisitor;
use crate::core::dex::visitors::regions::depth_region_traversal;
use crate::core::dex::visitors::regions::i_region_iterative_visitor::IRegionIterativeVisitor;
use crate::core::dex::visitors::regions::i_region_visitor::IRegionVisitor;
use crate::core::dex::visitors::shrink::code_shrink_visitor;
use crate::core::utils::insn_list;
use crate::core::utils::insn_remover;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, CondId, InsnId, MethodId, RegionId};
use crate::java::util::HashMap;

/// Java `public class TernaryMod extends AbstractRegionVisitor implements IRegionIterativeVisitor`.
pub struct TernaryMod;

// Java `private static final TernaryMod INSTANCE = new TernaryMod();`: the visitor is a stateless
// unit struct and the traversal API takes `&mut V`, so `process` uses a fresh instance per call
// (observably identical to sharing the singleton).

/// Java `public static void process(MethodNode mth)`.
pub fn process(cx: &mut Ctx<'_>, mth: MethodId) {
	let mut changed = false;
	// convert all found ternary nodes in one iteration
	depth_region_traversal::traverse_method_node_i_region_visitor(cx, mth, &mut TernaryMod::new());
	if cx.root.arenas.methods[mth].contains_a_flag(AFlag::REQUEST_CODE_SHRINK) {
		code_shrink_visitor::shrink_method(cx, mth);
		changed = true;
	}
	if changed && MethodNode::is_constructor(cx.root, mth) {
		// aggressive mode to help code inline before super call in constructor
		// iterative runs with shrink after each change
		depth_region_traversal::traverse_iterative(cx, mth, &mut TernaryMod::new());
	}
}

impl IRegionVisitor for TernaryMod {
	/// Inherited `AbstractRegionVisitor.processBlock`: empty.
	fn process_block(&mut self, cx: &mut Ctx<'_>, mth: MethodId, container: BlockRef) {
		AbstractRegionVisitor::process_block(cx, mth, container);
	}

	/// Java `@Override public boolean enterRegion(MethodNode mth, IRegion region)`.
	fn enter_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool {
		if process_region(cx, mth, region) {
			cx.root.arenas.methods[mth].add_a_flag(AFlag::REQUEST_CODE_SHRINK);
		}
		true
	}

	/// Inherited `AbstractRegionVisitor.leaveRegion`: empty.
	fn leave_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) {
		AbstractRegionVisitor::leave_region(cx, mth, region);
	}
}

crate::java_object!(TernaryMod, "jadx.core.dex.visitors.regions.TernaryMod");

impl IRegionIterativeVisitor for TernaryMod {
	/// Java `@Override public boolean visitRegion(MethodNode mth, IRegion region)`.
	fn visit_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool {
		if process_region(cx, mth, region) {
			code_shrink_visitor::shrink_method(cx, mth);
			return true;
		}
		false
	}
}

/// Java `private static boolean processRegion(MethodNode mth, IRegion region)`.
fn process_region(cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool {
	if matches!(cx.body().regions[region].kind, AbstractRegionKind::IfRegion(..)) {
		return make_ternary_insn(cx, mth, region);
	}
	false
}

/// Java `private static boolean makeTernaryInsn(MethodNode mth, IfRegion ifRegion)`.
fn make_ternary_insn(cx: &mut Ctx<'_>, mth: MethodId, if_region: RegionId) -> bool {
	if cx.body().regions[if_region].contains_a_flag(AFlag::ELSE_IF_CHAIN) {
		return false;
	}
	let then_region: Option<Container> = IfRegion::get_then_region(cx, if_region);
	let else_region: Option<Container> = IfRegion::get_else_region(cx, if_region);
	if then_region.is_none() {
		return false;
	}
	if else_region.is_none() {
		return process_one_branch_ternary(cx, mth, if_region);
	}
	let tb: Option<BlockId> = get_ternary_insn_block(cx, then_region);
	let eb: Option<BlockId> = get_ternary_insn_block(cx, else_region);
	let (tb, eb) = match (tb, eb) {
		(Some(tb), Some(eb)) => (tb, eb),
		_ => return false,
	};
	if cx.body().blocks[tb].contains_a_flag(AFlag::DUPLICATED) || cx.body().blocks[eb].contains_a_flag(AFlag::DUPLICATED) {
		return false;
	}
	// Snapshot: the IfRegion's condition block list is not modified below.
	let condition_blocks: Vec<BlockId> = ConditionRegion::get_condition_blocks(cx, if_region).to_vec();
	if condition_blocks.is_empty() {
		return false;
	}

	let header: BlockId = condition_blocks[0];
	let then_insn: InsnId = BlockNode::get_instructions(cx, tb)[0];
	let else_insn: InsnId = BlockNode::get_instructions(cx, eb)[0];

	if !verify_line_hints(cx, mth, then_insn, else_insn) {
		return false;
	}

	let then_res_arg: Option<ArgId> = InsnNode::get_result(cx, then_insn);
	let else_res_arg: Option<ArgId> = InsnNode::get_result(cx, else_insn);
	if let (Some(then_res_arg), Some(else_res_arg)) = (then_res_arg, else_res_arg) {
		let then_s_var = RegisterArg::get_s_var(cx, then_res_arg).expect("NPE: RegisterArg.getSVar() is null");
		let then_phi: Option<InsnId> = SSAVar::get_only_one_use_in_phi(cx, then_s_var);
		let else_s_var = RegisterArg::get_s_var(cx, else_res_arg).expect("NPE: RegisterArg.getSVar() is null");
		let else_phi: Option<InsnId> = SSAVar::get_only_one_use_in_phi(cx, else_s_var);
		if then_phi.is_none() || then_phi != else_phi {
			return false;
		}
		let then_phi: InsnId = then_phi.expect("checked non-null above");
		if !i_region::replace_sub_block(
			cx,
			i_region::get_parent(cx, if_region).expect("NPE: TernaryMod.java:113: ifRegion.getParent()"),
			Container::AbstractRegion(if_region),
			Container::BlockNode(header),
		) {
			return false;
		}
		insn_list::remove_block_node_insn_node(cx, tb, then_insn);
		insn_list::remove_block_node_insn_node(cx, eb, else_insn);

		let res_arg: Option<ArgId>;
		if InsnNode::get_args_count(cx, then_phi) == 2 {
			res_arg = InsnNode::get_result(cx, then_phi);
		} else {
			res_arg = Some(then_res_arg);
			PhiInsn::remove_arg_insn_arg(cx, then_phi, else_res_arg);
		}
		let then_copy = InsnNode::copy_without_result(cx, then_insn);
		let then_arg: ArgId = insn_arg::wrap_insn_into_arg(cx, then_copy);
		let else_copy = InsnNode::copy_without_result(cx, else_insn);
		let else_arg: ArgId = insn_arg::wrap_insn_into_arg(cx, else_copy);
		// JAVA: @Nullable getCondition() is non-null here: IfRegionMaker.java:99 sets it via updateCondition(IfInfo)
		let condition: CondId =
			ConditionRegion::get_condition(cx, if_region).expect("NPE: TernaryMod.java:128: ifRegion.getCondition()");
		let res_dup = RegisterArg::duplicate(cx, res_arg.expect("NPE: TernaryMod.java:128: resArg.duplicate()"));
		let tern_insn: InsnId =
			TernaryInsn::new_if_condition_register_arg_insn_arg_insn_arg(cx, condition, Some(res_dup), then_arg, else_arg);
		let branch_line: i32 =
			cx.body().insns[then_insn].get_source_line().max(cx.body().insns[else_insn].get_source_line());
		let if_line: i32 = IfRegion::get_source_line(cx, if_region);
		cx.body_mut().insns[tern_insn].set_source_line(if_line.max(branch_line));

		insn_remover::unbind_insn(cx, Some(mth), then_insn);
		insn_remover::unbind_insn(cx, Some(mth), else_insn);
		InsnNode::rebind_args(cx, tern_insn);
		if InsnNode::get_args_count(cx, then_phi) == 0 {
			insn_remover::unbind_result(cx, Some(mth), then_phi);
			insn_remover::delist_phi(cx, mth, then_phi);
		}

		// remove 'if' instruction
		BlockNode::get_instructions_mut(cx, header).clear();
		BlockNode::get_instructions_mut(cx, header).add(tern_insn);

		clear_condition_blocks(cx, &condition_blocks, header);
		return true;
	}

	if !MethodNode::is_void_return(cx.root, mth)
		&& InsnNode::get_type(cx, then_insn) == InsnType::RETURN
		&& InsnNode::get_type(cx, else_insn) == InsnType::RETURN
	{
		let then_arg: ArgId = InsnNode::get_arg(cx, then_insn, 0);
		let else_arg: ArgId = InsnNode::get_arg(cx, else_insn, 0);
		if InsnArg::is_literal(cx, then_arg) != InsnArg::is_literal(cx, else_arg) {
			// one arg is literal
			return false;
		}

		if !i_region::replace_sub_block(
			cx,
			i_region::get_parent(cx, if_region).expect("NPE: TernaryMod.java:158: ifRegion.getParent()"),
			Container::AbstractRegion(if_region),
			Container::BlockNode(header),
		) {
			return false;
		}
		insn_list::remove_block_node_insn_node(cx, tb, then_insn);
		insn_list::remove_block_node_insn_node(cx, eb, else_insn);
		cx.body_mut().blocks[tb].remove_a_flag(AFlag::RETURN);
		cx.body_mut().blocks[eb].remove_a_flag(AFlag::RETURN);

		// JAVA: @Nullable getCondition() is non-null here: IfRegionMaker.java:99 sets it via updateCondition(IfInfo)
		let condition: CondId =
			ConditionRegion::get_condition(cx, if_region).expect("NPE: TernaryMod.java:166: ifRegion.getCondition()");
		let tern_insn: InsnId = TernaryInsn::new_if_condition_register_arg_insn_arg_insn_arg(cx, condition, None, then_arg, else_arg);
		let ret_insn: InsnId = InsnNode::new_insn_type_int(cx, InsnType::RETURN, 1);
		let arg: ArgId = insn_arg::wrap_insn_into_arg(cx, tern_insn);
		let then_arg_type = InsnArg::get_type(cx, then_arg);
		InsnArg::set_type(cx, arg, then_arg_type);
		InsnNode::add_arg(cx, ret_insn, arg);

		BlockNode::get_instructions_mut(cx, header).clear();
		InsnNode::rebind_args(cx, ret_insn);
		BlockNode::get_instructions_mut(cx, header).add(ret_insn);
		cx.body_mut().blocks[header].add_a_flag(AFlag::RETURN);

		clear_condition_blocks(cx, &condition_blocks, header);
		return true;
	}
	false
}

/// Java `private static boolean verifyLineHints(MethodNode mth, InsnNode thenInsn, InsnNode elseInsn)`.
fn verify_line_hints(cx: &Ctx<'_>, mth: MethodId, then_insn: InsnId, else_insn: InsnId) -> bool {
	if cx.root.arenas.methods[mth].contains_a_flag(AFlag::USE_LINES_HINTS)
		&& cx.body().insns[then_insn].get_source_line() != cx.body().insns[else_insn].get_source_line()
	{
		if cx.body().insns[then_insn].get_source_line() != 0 && cx.body().insns[else_insn].get_source_line() != 0 {
			// sometimes source lines incorrect
			return check_line_stats(cx, then_insn, else_insn);
		}
		// don't make nested ternary by default
		// TODO: add addition checks
		return !contains_ternary(cx, then_insn) && !contains_ternary(cx, else_insn);
	}
	true
}

/// Java `private static void clearConditionBlocks(List<BlockNode> conditionBlocks, BlockNode header)`.
fn clear_condition_blocks(cx: &mut Ctx<'_>, condition_blocks: &[BlockId], header: BlockId) {
	for &block in condition_blocks {
		if block != header {
			BlockNode::get_instructions_mut(cx, block).clear();
			cx.body_mut().blocks[block].add_a_flag(AFlag::REMOVE);
		}
	}
}

/// Java `private static BlockNode getTernaryInsnBlock(IContainer thenRegion)`.
///
/// `None` input stands for a Java null (`null instanceof Region` is false → returns null).
fn get_ternary_insn_block(cx: &Ctx<'_>, then_region: Option<Container>) -> Option<BlockId> {
	if let Some(Container::AbstractRegion(r)) = then_region {
		if matches!(cx.body().regions[r].kind, AbstractRegionKind::Region(..)) {
			let sub_blocks = Region::get_sub_blocks(cx, r);
			if sub_blocks.len() == 1 {
				let container: Container = sub_blocks[0].clone();
				if let Container::BlockNode(block) = container {
					if BlockNode::get_instructions(cx, block).len() == 1 {
						return Some(block);
					}
				}
			}
		}
	}
	None
}

/// Java `private static boolean containsTernary(InsnNode insn)`.
fn contains_ternary(cx: &Ctx<'_>, insn: InsnId) -> bool {
	if InsnNode::get_type(cx, insn) == InsnType::TERNARY {
		return true;
	}
	let mut i: i32 = 0;
	while i < InsnNode::get_args_count(cx, insn) {
		let arg: ArgId = InsnNode::get_arg(cx, insn, i);
		if InsnArg::is_insn_wrap(cx, arg) {
			let wrap_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, arg);
			if contains_ternary(cx, wrap_insn) {
				return true;
			}
		}
		i += 1;
	}
	false
}

/// Java `private static boolean checkLineStats(InsnNode t, InsnNode e)`.
///
/// Return 'true' if there are several args with same source lines
fn check_line_stats(cx: &Ctx<'_>, t: InsnId, e: InsnId) -> bool {
	let (t_res, e_res) = match (InsnNode::get_result(cx, t), InsnNode::get_result(cx, e)) {
		(Some(t_res), Some(e_res)) => (t_res, e_res),
		_ => return false,
	};
	let t_s_var = RegisterArg::get_s_var(cx, t_res).expect("NPE: RegisterArg.getSVar() is null");
	let t_phi: Option<InsnId> = SSAVar::get_only_one_use_in_phi(cx, t_s_var);
	let e_s_var = RegisterArg::get_s_var(cx, e_res).expect("NPE: RegisterArg.getSVar() is null");
	let e_phi: Option<InsnId> = SSAVar::get_only_one_use_in_phi(cx, e_s_var);
	if e_phi.is_none() || t_phi != e_phi {
		return false;
	}
	let t_phi: InsnId = t_phi.expect("checked non-null above");
	let mut map: HashMap<i32, i32> = HashMap::with_capacity(InsnNode::get_args_count(cx, t_phi) as usize);
	for &arg in InsnNode::get_arguments(cx, t_phi) {
		if !InsnArg::is_register(cx, arg) {
			continue;
		}
		let assign_insn: Option<InsnId> = RegisterArg::get_assign_insn(cx, arg);
		let Some(assign_insn) = assign_insn else {
			continue;
		};
		let source_line: i32 = cx.body().insns[assign_insn].get_source_line();
		if source_line != 0 {
			// Java `map.merge(sourceLine, 1, Integer::sum)`
			match map.get_mut(&source_line) {
				Some(v) => *v = v.wrapping_add(1),
				None => {
					map.insert(source_line, 1);
				}
			}
		}
	}
	for (_key, value) in map.iter() {
		if *value >= 2 {
			return true;
		}
	}
	false
}

/// Java `private static boolean processOneBranchTernary(MethodNode mth, IfRegion ifRegion)`.
///
/// Convert one variable change with only 'then' branch:
/// 'if (c) {r = a;}' to 'r = c ? a : r'
/// Convert if 'r' used only once
fn process_one_branch_ternary(cx: &mut Ctx<'_>, mth: MethodId, if_region: RegionId) -> bool {
	let then_region: Option<Container> = IfRegion::get_then_region(cx, if_region);
	let block: Option<BlockId> = get_ternary_insn_block(cx, then_region);
	if let Some(block) = block {
		let insn: InsnId = BlockNode::get_instructions(cx, block)[0];
		let result: Option<ArgId> = InsnNode::get_result(cx, insn);
		if result.is_some() {
			replace_with_ternary(cx, mth, if_region, block, insn);
		}
	}
	false
}

/// Java `@SuppressWarnings("StatementWithEmptyBody") private static void replaceWithTernary(MethodNode
/// mth, IfRegion ifRegion, BlockNode block, InsnNode insn)`.
fn replace_with_ternary(cx: &mut Ctx<'_>, mth: MethodId, if_region: RegionId, block: BlockId, insn: InsnId) {
	let res_arg: ArgId = InsnNode::get_result(cx, insn).expect("NPE: InsnNode.getResult() is null");
	let res_s_var = RegisterArg::get_s_var(cx, res_arg).expect("NPE: RegisterArg.getSVar() is null");
	if SSAVar::get_use_list(cx, res_s_var).len() != 1 {
		return;
	}
	let phi_insn: Option<InsnId> = SSAVar::get_only_one_use_in_phi(cx, res_s_var);
	let phi_insn: InsnId = match phi_insn {
		Some(p) if InsnNode::get_args_count(cx, p) == 2 => p,
		_ => return,
	};
	let mut other_arg: Option<ArgId> = None;
	for &arg in InsnNode::get_arguments(cx, phi_insn) {
		if !RegisterArg::same_reg_and_s_var(cx, res_arg, arg) {
			if !InsnArg::is_register(cx, arg) {
				panic!("ClassCastException: InsnArg cannot be cast to RegisterArg");
			}
			other_arg = Some(arg);
			break;
		}
	}
	let Some(other_arg) = other_arg else {
		return;
	};
	let else_assign: Option<InsnId> = RegisterArg::get_assign_insn(cx, other_arg);
	let is_enum_cls_init = || {
		let cls = MethodNode::get_parent_class(cx.root, mth);
		ClassNode::is_enum(cx.root, cls) && MethodInfo::is_class_init(cx.root, MethodNode::get_method_info(cx.root, mth))
	};
	if MethodNode::is_constructor(cx.root, mth) || is_enum_cls_init() {
		// forcing ternary inline for constructors (will help in moving super call to the top) and enums
		// skip code style checks
	} else {
		if let Some(else_assign) = else_assign.filter(|&a| InsnNode::is_const_insn(cx, a)) {
			if !verify_line_hints(cx, mth, insn, else_assign) {
				return;
			}
		} else {
			let insn_result = InsnNode::get_result(cx, insn).expect("NPE: InsnNode.getResult() is null");
			if RegisterArg::same_code_var(cx, insn_result, other_arg) {
				// don't use same variable in else branch to prevent: l = (l == 0) ? 1 : l
				return;
			}
		}
	}

	// all checks passed
	let header: BlockId = ConditionRegion::get_condition_blocks(cx, if_region)[0];
	if !i_region::replace_sub_block(
		cx,
		i_region::get_parent(cx, if_region).expect("NPE: TernaryMod.java:329: ifRegion.getParent()"),
		Container::AbstractRegion(if_region),
		Container::BlockNode(header),
	) {
		return;
	}
	let else_arg: ArgId;
	if let Some(else_assign) = else_assign.filter(|&a| InsnNode::is_const_insn(cx, a)) {
		// inline constant
		let else_copy = InsnNode::copy_without_result(cx, else_assign);
		else_arg = insn_arg::wrap_insn_into_arg(cx, else_copy);
		let else_assign_res = InsnNode::get_result(cx, else_assign).expect("NPE: InsnNode.getResult() is null");
		let else_var = RegisterArg::get_s_var(cx, else_assign_res).expect("NPE: RegisterArg.getSVar() is null");
		if SSAVar::get_use_count(cx, else_var) == 1 && SSAVar::get_only_one_use_in_phi(cx, else_var) == Some(phi_insn) {
			insn_remover::remove_method_node_insn_node(cx, mth, Some(else_assign));
		}
	} else {
		else_arg = RegisterArg::duplicate(cx, other_arg);
	}
	let then_arg: ArgId = insn_arg::wrap_insn_into_arg(cx, insn);
	let phi_result = InsnNode::get_result(cx, phi_insn).expect("NPE: PhiInsn.getResult() is null");
	let result_arg: ArgId = RegisterArg::duplicate(cx, phi_result);
	// JAVA: @Nullable getCondition() is non-null here: IfRegionMaker.java:99 sets it via updateCondition(IfInfo)
	let condition: CondId =
		ConditionRegion::get_condition(cx, if_region).expect("NPE: TernaryMod.java:345: ifRegion.getCondition()");
	let tern_insn: InsnId =
		TernaryInsn::new_if_condition_register_arg_insn_arg_insn_arg(cx, condition, Some(result_arg), then_arg, else_arg);
	TernaryInsn::simplify_condition(cx, tern_insn);

	insn_remover::unbind_all_args(cx, Some(mth), phi_insn);
	insn_remover::delist_phi(cx, mth, phi_insn);
	insn_remover::unbind_result(cx, Some(mth), insn);
	insn_list::remove_block_node_insn_node(cx, block, insn);
	BlockNode::get_instructions_mut(cx, header).clear();
	InsnNode::rebind_args(cx, tern_insn);
	BlockNode::get_instructions_mut(cx, header).add(tern_insn);

	let condition_blocks: Vec<BlockId> = ConditionRegion::get_condition_blocks(cx, if_region).to_vec();
	clear_condition_blocks(cx, &condition_blocks, header);

	// shrink method again
	code_shrink_visitor::shrink_method(cx, mth);
}

impl TernaryMod {
	/// Java `private TernaryMod()`.
	fn new() -> TernaryMod {
		TernaryMod
	}
}
