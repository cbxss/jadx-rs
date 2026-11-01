// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/IfRegionVisitor.java

//! Java `public class IfRegionVisitor extends AbstractVisitor`.
//!
//! Value class (TYPES.tsv scope `value`, identity equality): no fields. The nested
//! `ProcessIfRegionVisitor` (extends `AbstractRegionVisitor`) and `RemoveRedundantElseVisitor`
//! (implements `IRegionIterativeVisitor`) stay in this file. Java statics are free functions.
//!
//! `IfRegion.thenRegion` / `elseRegion` are `Option<Container>` (OWNERSHIP.tsv, "null check").
//! `IContainer` is the `Container` ref-enum (TYPES.tsv); `IRegion` / `IfRegion` / `Region` are
//! `RegionId` with the subclass named by `AbstractRegionKind` (PORTING.md resolved question 2).

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::i_region;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::regions::conditions::condition_region::ConditionRegion;
use crate::core::dex::regions::conditions::if_condition::{IfCondition, Mode};
use crate::core::dex::regions::conditions::if_region::IfRegion;
use crate::core::dex::regions::region::Region;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::regions::abstract_region_visitor::AbstractRegionVisitor;
use crate::core::dex::visitors::regions::depth_region_traversal;
use crate::core::dex::visitors::regions::i_region_iterative_visitor::IRegionIterativeVisitor;
use crate::core::dex::visitors::regions::i_region_visitor::IRegionVisitor;
use crate::core::dex::visitors::regions::ternary_mod;
use crate::core::utils::insn_utils;
use crate::core::utils::region_utils;
use crate::core::utils::region_utils::insns_count;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, CondId, InsnId, MethodId, RegionId};
use crate::java::exceptions::java_try;
use crate::java::{JList, JResult, JStr};

/// Java `public class IfRegionVisitor extends AbstractVisitor`.
pub struct IfRegionVisitor;

// Java `private static final ProcessIfRegionVisitor PROCESS_IF_REGION_VISITOR = new
// ProcessIfRegionVisitor();` and `private static final RemoveRedundantElseVisitor
// REMOVE_REDUNDANT_ELSE_VISITOR = new RemoveRedundantElseVisitor();`: both visitors are stateless
// unit structs and the traversal API takes `&mut dyn ..`, so `process` uses a fresh instance per
// call (observably identical to sharing the singleton).

impl IfRegionVisitor {
	/// Implicit default constructor.
	pub fn new() -> IfRegionVisitor {
		IfRegionVisitor
	}

	/// Java `@Override public void visit(MethodNode mth)` (OVERLOADS.tsv: `visit_method_node`).
	/// The Java override declares no checked exception; the trait impl wraps it in `Ok`.
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		if MethodNode::is_no_code(cx.root, mth) {
			return;
		}
		process(cx, mth);
	}

	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from("IfRegionVisitor")
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for IfRegionVisitor {
	fn default() -> Self {
		IfRegionVisitor::new()
	}
}

crate::java_object!(IfRegionVisitor, "jadx.core.dex.visitors.regions.IfRegionVisitor");

impl IDexTreeVisitor for IfRegionVisitor {
	fn get_name(&self) -> JStr {
		IfRegionVisitor::get_name(self)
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
		IfRegionVisitor::visit_method_node(self, cx, mth);
		Ok(())
	}

	/// Stateless pass (no fields): re-entry gets a fresh instance (rule 13e).
	fn reentrant_instance(&self) -> Option<Box<dyn IDexTreeVisitor>> {
		Some(Box::new(IfRegionVisitor::new()))
	}
}

/// Java `public static void processIfRequested(MethodNode mth)`.
pub fn process_if_requested(cx: &mut Ctx<'_>, mth: MethodId) {
	if cx.root.arenas.methods[mth].contains_a_flag(AFlag::REQUEST_IF_REGION_OPTIMIZE) {
		// Java `try { process(mth); } finally { mth.remove(AFlag.REQUEST_IF_REGION_OPTIMIZE); }`
		let result: JResult<()> = java_try(|| {
			process(cx, mth);
			Ok(())
		});
		cx.root.arenas.methods[mth].remove_a_flag(AFlag::REQUEST_IF_REGION_OPTIMIZE);
		if let Err(e) = result {
			// `process` declares no checked exception, so `rethrow` always unwinds here.
			let _ = e.rethrow::<()>();
		}
	}
}

/// Java `private static void process(MethodNode mth)`.
fn process(cx: &mut Ctx<'_>, mth: MethodId) {
	ternary_mod::process(cx, mth);
	depth_region_traversal::traverse_method_node_i_region_visitor(cx, mth, &mut ProcessIfRegionVisitor);
	depth_region_traversal::traverse_iterative(cx, mth, &mut RemoveRedundantElseVisitor);
}

/// Java `private static class ProcessIfRegionVisitor extends AbstractRegionVisitor`.
struct ProcessIfRegionVisitor;

impl IRegionVisitor for ProcessIfRegionVisitor {
	/// Inherited `AbstractRegionVisitor.processBlock`.
	fn process_block(&mut self, cx: &mut Ctx<'_>, mth: MethodId, block: BlockRef) {
		AbstractRegionVisitor::process_block(cx, mth, block);
	}

	/// Java `@Override public boolean enterRegion(MethodNode mth, IRegion region)`.
	fn enter_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool {
		if matches!(cx.body().regions[region].kind, AbstractRegionKind::IfRegion(..)) {
			let if_region: RegionId = region;
			order_branches(cx, mth, if_region);
			mark_else_if_chains(cx, mth, if_region);
		}
		true
	}

	/// Inherited `AbstractRegionVisitor.leaveRegion`.
	fn leave_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) {
		AbstractRegionVisitor::leave_region(cx, mth, region);
	}
}

/// Java `@SuppressWarnings({ "UnnecessaryReturnStatement" }) private static void
/// orderBranches(MethodNode mth, IfRegion ifRegion)`.
///
/// After the two `isEmpty` checks both branches are non-null (`notEmpty(null)` is false), and
/// `invertIfRegion` only swaps them, so later reads unwrap them (`expect` is unreachable).
///
/// Java passes a possibly-null branch to `RegionUtils.isEmpty` (`isEmpty(null)` is true), so the
/// `Option<Container>` is forwarded as is; region_utils::is_empty must take `Option<Container>`
/// (guide gap: its current `Container` parameter is wrong). Never unwrap here.
fn order_branches(cx: &mut Ctx<'_>, mth: MethodId, if_region: RegionId) {
	if region_utils::is_empty(cx, IfRegion::get_else_region(cx, if_region)) {
		return;
	}
	if region_utils::is_empty(cx, IfRegion::get_then_region(cx, if_region)) {
		invert_if_region(cx, if_region);
		return;
	}
	if cx.root.arenas.methods[mth].contains_a_flag(AFlag::USE_LINES_HINTS) {
		let then_line: i32 = region_utils::get_first_source_line_i_container(cx, IfRegion::get_then_region(cx, if_region));
		let else_line: i32 = region_utils::get_first_source_line_i_container(cx, IfRegion::get_else_region(cx, if_region));
		if then_line != 0 && else_line != 0 {
			if then_line > else_line {
				invert_if_region(cx, if_region);
			}
			return;
		}
	}
	if ConditionRegion::simplify_condition(cx, if_region) {
		let condition: Option<CondId> = ConditionRegion::get_condition(cx, if_region);
		if let Some(condition) = condition {
			if IfCondition::get_mode(cx, condition) == Mode::NOT {
				invert_if_region(cx, if_region);
			}
		}
	}
	let then_size: i32 = insns_count(cx, then_region(cx, if_region));
	let else_size: i32 = insns_count(cx, else_region(cx, if_region));
	if is_simple_exit_block(cx, mth, IfRegion::get_else_region(cx, if_region)) {
		if is_simple_exit_block(cx, mth, IfRegion::get_then_region(cx, if_region)) {
			if else_size < then_size {
				invert_if_region(cx, if_region);
				return;
			}
		}
		if else_size == 1 {
			let last_region: bool = region_utils::has_exit_edge(cx, Container::AbstractRegion(if_region));
			if last_region && MethodNode::is_void_return(cx.root, mth) {
				let last_else_insn: Option<InsnId> = region_utils::get_last_insn(cx, else_region(cx, if_region));
				if insn_utils::is_insn_type(cx, last_else_insn, InsnType::THROW) {
					// move `throw` into `then` block
					invert_if_region(cx, if_region);
				} else {
					// single return at method end will be removed later
				}
				return;
			}
			if then_size > 2 && !(last_region && then_size < 4/* keep small code block inside else */) {
				invert_if_region(cx, if_region);
				return;
			}
		}
	}
	let then_exit: bool = region_utils::has_exit_block_i_container(cx, IfRegion::get_then_region(cx, if_region));
	let else_exit: bool = region_utils::has_exit_block_i_container(cx, IfRegion::get_else_region(cx, if_region));
	if else_exit && (!then_exit || else_size < then_size) {
		invert_if_region(cx, if_region);
		return;
	}
	// move 'if' from 'then' branch to make 'else if' chain
	if is_if_region(cx, IfRegion::get_then_region(cx, if_region))
		&& !is_if_region(cx, IfRegion::get_else_region(cx, if_region))
		&& !then_exit
	{
		invert_if_region(cx, if_region);
		return;
	}
	// move 'break' into 'then' branch
	if region_utils::has_break_insn(cx, else_region(cx, if_region)) {
		invert_if_region(cx, if_region);
		#[allow(clippy::needless_return)]
		return;
	}
}

/// `ifRegion.getThenRegion()` where Java has already established it is non-null.
fn then_region(cx: &Ctx<'_>, if_region: RegionId) -> Container {
	IfRegion::get_then_region(cx, if_region).expect("NPE: IfRegion.thenRegion")
}

/// `ifRegion.getElseRegion()` where Java has already established it is non-null.
fn else_region(cx: &Ctx<'_>, if_region: RegionId) -> Container {
	IfRegion::get_else_region(cx, if_region).expect("NPE: IfRegion.elseRegion")
}

/// Java `private static boolean isIfRegion(IContainer container)`.
/// `instanceof` on a null container is false, so the parameter is `Option<Container>`.
fn is_if_region(cx: &Ctx<'_>, container: Option<Container>) -> bool {
	if let Some(Container::AbstractRegion(r)) = container {
		if matches!(cx.body().regions[r].kind, AbstractRegionKind::IfRegion(..)) {
			return true;
		}
	}
	if let Some(Container::AbstractRegion(r)) = container {
		let sub_blocks: JList<Container> = i_region::get_sub_blocks(cx, r);
		return sub_blocks.len() == 1 && is_if_region_instance(cx, &sub_blocks[0]);
	}
	false
}

/// `x instanceof IfRegion` on a non-null `IContainer`.
fn is_if_region_instance(cx: &Ctx<'_>, container: &Container) -> bool {
	match container {
		Container::AbstractRegion(r) => matches!(cx.body().regions[*r].kind, AbstractRegionKind::IfRegion(..)),
		_ => false,
	}
}

/// Java `private static void markElseIfChains(MethodNode mth, IfRegion ifRegion)`.
///
/// Mark if-else-if chains
fn mark_else_if_chains(cx: &mut Ctx<'_>, mth: MethodId, if_region: RegionId) {
	if is_simple_exit_block(cx, mth, IfRegion::get_then_region(cx, if_region)) {
		return;
	}
	let els_region: Option<Container> = IfRegion::get_else_region(cx, if_region);
	if let Some(Container::AbstractRegion(els_region)) = els_region {
		if matches!(cx.body().regions[els_region].kind, AbstractRegionKind::Region(..)) {
			let sub_blocks: JList<Container> = i_region::get_sub_blocks(cx, els_region);
			if sub_blocks.len() == 1 && is_if_region_instance(cx, &sub_blocks[0]) {
				let Container::AbstractRegion(sub) = sub_blocks[0].clone() else {
					unreachable!("checked instanceof IfRegion above");
				};
				cx.body_mut().regions[sub].add_a_flag(AFlag::ELSE_IF_CHAIN);
				cx.body_mut().regions[els_region].add_a_flag(AFlag::ELSE_IF_CHAIN);
			}
		}
	}
}

/// Java `private static class RemoveRedundantElseVisitor implements IRegionIterativeVisitor`.
struct RemoveRedundantElseVisitor;

impl IRegionIterativeVisitor for RemoveRedundantElseVisitor {
	/// Java `@Override public boolean visitRegion(MethodNode mth, IRegion region)`.
	fn visit_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool {
		if matches!(cx.body().regions[region].kind, AbstractRegionKind::IfRegion(..)) {
			return remove_redundant_else_block(cx, mth, region);
		}
		false
	}
}

/// Java `@SuppressWarnings("UnnecessaryParentheses") private static boolean
/// removeRedundantElseBlock(MethodNode mth, IfRegion ifRegion)`.
fn remove_redundant_else_block(cx: &mut Ctx<'_>, mth: MethodId, if_region: RegionId) -> bool {
	if IfRegion::get_else_region(cx, if_region).is_none() {
		return false;
	}
	if !region_utils::has_exit_block_i_container(cx, IfRegion::get_then_region(cx, if_region)) {
		return false;
	}
	// `hasExitBlock(null)` is false, so the then region is non-null from here.
	let last_than_insn: Option<InsnId> = region_utils::get_last_insn(cx, then_region(cx, if_region));
	if insn_utils::is_insn_type(cx, last_than_insn, InsnType::THROW) {
		// always omit else after 'throw'
	} else {
		// code style check:
		// will remove 'return;' from 'then' and 'else' with one instruction
		// see #jadx.tests.integration.conditions.TestConditions9
		if MethodNode::is_void_return(cx.root, mth) {
			let then_size: i32 = insns_count(cx, then_region(cx, if_region));
			// keep small blocks with same or 'similar' size unchanged
			if then_size < 5 {
				let else_size: i32 = insns_count(cx, else_region(cx, if_region));
				let range: i32 =
					if container_contains_a_flag(cx, &else_region(cx, if_region), AFlag::ELSE_IF_CHAIN) { 4 } else { 2 };
				if then_size == else_size
					|| (then_size.wrapping_mul(range) > else_size && then_size < else_size.wrapping_mul(range))
				{
					return false;
				}
			}
		}
	}
	// Java NPEs on `parent.replaceSubBlock` when the parent is null.
	let parent: RegionId = i_region::get_parent(cx, if_region).expect("NPE: IfRegion.getParent()");
	let new_region: RegionId = Region::new(cx, parent);
	if i_region::replace_sub_block(cx, parent, Container::AbstractRegion(if_region), Container::AbstractRegion(new_region)) {
		Region::add_i_container(cx, new_region, Container::AbstractRegion(if_region));
		let els: Container = else_region(cx, if_region);
		Region::add_i_container(cx, new_region, els);
		IfRegion::set_else_region(cx, if_region, None);
		return true;
	}
	false
}

/// Java `private static void invertIfRegion(IfRegion ifRegion)`.
fn invert_if_region(cx: &mut Ctx<'_>, if_region: RegionId) {
	let else_region: Option<Container> = IfRegion::get_else_region(cx, if_region);
	if else_region.is_some() {
		IfRegion::invert(cx, if_region);
	}
}

/// Java `private static boolean isSimpleExitBlock(MethodNode mth, IContainer container)`.
fn is_simple_exit_block(cx: &Ctx<'_>, mth: MethodId, container: Option<Container>) -> bool {
	let Some(container) = container else {
		return false;
	};
	if container_contains_a_flag(cx, &container, AFlag::RETURN)
		|| region_utils::is_exit_block(cx, mth, container.clone())
	{
		return true;
	}
	if let Container::AbstractRegion(r) = container {
		let sub_blocks: JList<Container> = i_region::get_sub_blocks(cx, r);
		return sub_blocks.len() == 1 && region_utils::is_exit_block(cx, mth, sub_blocks[0].clone());
	}
	false
}

/// `IContainer.contains(AFlag)` (inherited from `IAttributeNode`): resolves the container ID to
/// its arena struct, then calls the `IAttributeNode` member (i_attribute_node.rs contract).
/// Guide gap: this dispatch belongs in i_container.rs (one shared `contains_a_flag`); kept local
/// until that exists.
fn container_contains_a_flag(cx: &Ctx<'_>, container: &Container, flag: AFlag) -> bool {
	match container {
		Container::BlockNode(b) => cx.body().blocks[*b].contains_a_flag(flag),
		Container::InsnContainer(c) => cx.body().insn_containers[*c].contains_a_flag(flag),
		Container::AbstractRegion(r) => cx.body().regions[*r].contains_a_flag(flag),
	}
}
