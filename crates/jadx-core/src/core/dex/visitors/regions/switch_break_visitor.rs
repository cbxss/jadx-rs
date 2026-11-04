// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/SwitchBreakVisitor.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::code_features_attr;
use crate::core::dex::attributes::nodes::code_features_attr::CodeFeature::SWITCH;
use crate::core::dex::attributes::nodes::region_ref_attr::RegionRefAttr;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_branch_region;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::i_region;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::visitors::abstract_visitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::regions::abstract_region_visitor::AbstractRegionVisitor;
use crate::core::dex::visitors::regions::depth_region_traversal;
use crate::core::dex::visitors::regions::i_region_visitor::IRegionVisitor;
use crate::core::dex::visitors::regions::if_region_visitor;
use crate::core::dex::visitors::regions::maker::switch_region_maker;
use crate::core::utils::block_insn_pair::BlockInsnPair;
use crate::core::utils::block_parent_container::BlockParentContainer;
use crate::core::utils::block_utils;
use crate::core::utils::list_utils;
use crate::core::utils::region_utils;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, ClassId, InsnContainerId, InsnId, MethodId, RegionId};
// JAVA: both sets are identity-keyed and lookup-only (never iterated), so a plain std set
// (PORTING.md: lookup-only identity/enum hash -> plain set).
use std::collections::HashSet;
use crate::java::{JList, JResult, JStr};

/// Java `@JadxVisitor(name = "SwitchBreakVisitor", desc = "Optimize 'break' instruction: common code
/// extract, remove unreachable", runAfter = LoopRegionVisitor.class)`
/// `public class SwitchBreakVisitor extends AbstractVisitor`.
///
/// No fields, only the implicit constructor (TYPES.tsv scope `value`, equality `identity`).
pub struct SwitchBreakVisitor;

impl SwitchBreakVisitor {
	/// Java implicit public no-arg constructor.
	pub fn new() -> SwitchBreakVisitor {
		SwitchBreakVisitor
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if code_features_attr::contains(&*cx.root, mth, SWITCH) {
			run_switch_traverse(cx, mth, Box::new(ExtractCommonBreak::new));
			run_switch_traverse(cx, mth, Box::new(RemoveUnreachableBreak::new));
			if_region_visitor::process_if_requested(cx, mth);
		}
		Ok(())
	}

	/// Java `@Override public String getName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from("SwitchBreakVisitor")
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for SwitchBreakVisitor {
	fn default() -> Self {
		SwitchBreakVisitor::new()
	}
}

impl crate::java::JavaObject for SwitchBreakVisitor {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.regions.SwitchBreakVisitor"
	}
}

impl IDexTreeVisitor for SwitchBreakVisitor {
	fn get_name(&self) -> JStr {
		SwitchBreakVisitor::get_name(self)
	}

	/// Java `AbstractVisitor.init(RootNode)`: no-op (inherited).
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		abstract_visitor::init(root)
	}

	/// Java `AbstractVisitor.visit(ClassNode)`: `return true` (inherited).
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		abstract_visitor::visit_class_node(cx, cls)
	}

	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		SwitchBreakVisitor::visit_method_node(self, cx, mth)
	}
}

/// Java `private static void runSwitchTraverse(MethodNode mth, Supplier<BaseSwitchRegionVisitor> builder)`.
fn run_switch_traverse(cx: &mut Ctx<'_>, mth: MethodId, builder: Box<dyn Fn() -> BaseSwitchRegionVisitor>) {
	let mut visitor = IterativeSwitchRegionVisitor::new(builder);
	depth_region_traversal::traverse_method_node_i_region_visitor(cx, mth, &mut visitor);
}

/// Java `private static final class ExtractCommonBreak extends BaseSwitchRegionVisitor`.
///
/// Add common 'break' if 'break' or exit insn ('return', 'throw', 'continue') found in all branches.
/// Remove exist common break if all branches contain exit insn.
///
/// PORTING.md rule 5: the subclass is the kind `BaseSwitchRegionVisitorKind::ExtractCommonBreak` of
/// `BaseSwitchRegionVisitor`; its constructor and override bodies live here.
struct ExtractCommonBreak;

impl ExtractCommonBreak {
	/// Java implicit no-arg constructor (`ExtractCommonBreak::new` as a `Supplier`).
	fn new() -> BaseSwitchRegionVisitor {
		BaseSwitchRegionVisitor::new_kind(BaseSwitchRegionVisitorKind::ExtractCommonBreak)
	}

	/// Java `@Override public void processRegion(MethodNode mth, IRegion region)`.
	fn process_region(this: &mut BaseSwitchRegionVisitor, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) {
		// Java: region instanceof IBranchRegion && !(region instanceof SwitchRegion)
		let is_branch_region = matches!(
			cx.body().regions[region].kind,
			AbstractRegionKind::SwitchRegion(..) | AbstractRegionKind::TryCatchRegion(..) | AbstractRegionKind::IfRegion(..)
		);
		let is_switch_region = matches!(cx.body().regions[region].kind, AbstractRegionKind::SwitchRegion(..));
		if is_branch_region && !is_switch_region {
			// if break in all branches extract to parent region
			ExtractCommonBreak::process_branch_region(this, cx, mth, region);
		}
	}

	/// Java `private void processBranchRegion(MethodNode mth, IRegion region)`.
	fn process_branch_region(this: &mut BaseSwitchRegionVisitor, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) {
		let parent_region: RegionId =
			i_region::get_parent(cx, region).expect("NPE: SwitchBreakVisitor: region.getParent() is null");
		if cx.body().regions[parent_region].contains_a_flag(AFlag::FALL_THROUGH) {
			// fallthrough case, can't extract break
			return;
		}
		let mut dont_add_common_break: bool = false;
		let last_parent_block: Option<BlockRef> =
			region_utils::get_last_block(cx, Container::AbstractRegion(parent_region));
		// JAVA: BlockUtils.containsExitInsn(null) returns false (BlockUtils.getLastInsn(null) is null),
		// so a null lastParentBlock takes the `false` path without calling it.
		let contains_exit_insn: bool = match last_parent_block.clone() {
			Some(block) => block_utils::contains_exit_insn(cx, block),
			None => false,
		};
		if contains_exit_insn {
			if this.is_break_block(cx, last_parent_block.clone()) {
				// parent block already contains 'break'
				dont_add_common_break = true;
			} else {
				// can't add 'break' after 'return', 'throw' or 'continue'
				return;
			}
		}
		let branches: JList<Option<Container>> = i_branch_region::get_branches(cx, region);
		let mut remove_common_break: bool = true; // all branches contain exit insns, common break is unreachable
		let mut for_break_remove: JList<BlockParentContainer> = JList::new();
		for branch in branches.iter() {
			let Some(branch) = *branch else {
				remove_common_break = false;
				continue;
			};
			let last: Option<BlockInsnPair> = region_utils::get_last_insn_with_block(cx, branch);
			let Some(last) = last else {
				return;
			};
			let last_insn: InsnId = last.get_insn();
			if InsnNode::get_type(cx, last_insn) == InsnType::BREAK {
				let block: BlockRef = last.get_block();
				// JAVA: getBlockContainer finds the block: it was taken from this branch's last insn
				// (OWNERSHIP.tsv BlockParentContainer.parent non-null).
				let parent: Container = region_utils::get_block_container(cx, branch, block.clone())
					.expect("NPE: SwitchBreakVisitor: RegionUtils.getBlockContainer() returned null");
				for_break_remove.add(BlockParentContainer::new(parent, block));
				remove_common_break = false;
			} else if !InsnNode::is_exit_edge_insn(cx, last_insn) {
				remove_common_break = false;
			}
		}
		if !for_break_remove.is_empty() {
			// common 'break' confirmed
			for break_data in for_break_remove.iter() {
				this.remove_break(cx, break_data.get_block(), break_data.get_parent());
			}
			if !dont_add_common_break {
				this.add_break_region.insert(parent_region);
				// new 'break' might become 'common' for upper branch region, request to run checks again
				this.request_re_run();
			}
			// removed 'break' may allow to use 'else-if' chain
			cx.root.arenas.methods[mth].add_a_flag(AFlag::REQUEST_IF_REGION_OPTIMIZE);
		}
		if remove_common_break {
			if let Some(last_parent_block) = last_parent_block {
				this.remove_break(cx, last_parent_block, Container::AbstractRegion(parent_region));
			}
		}
	}
}

/// Java `private static final class RemoveUnreachableBreak extends BaseSwitchRegionVisitor`.
///
/// PORTING.md rule 5: kind `BaseSwitchRegionVisitorKind::RemoveUnreachableBreak`.
struct RemoveUnreachableBreak;

impl RemoveUnreachableBreak {
	/// Java implicit no-arg constructor (`RemoveUnreachableBreak::new` as a `Supplier`).
	fn new() -> BaseSwitchRegionVisitor {
		BaseSwitchRegionVisitor::new_kind(BaseSwitchRegionVisitorKind::RemoveUnreachableBreak)
	}

	/// Java `@Override public void processRegion(MethodNode mth, IRegion region)`.
	fn process_region(this: &mut BaseSwitchRegionVisitor, cx: &mut Ctx<'_>, _mth: MethodId, region: RegionId) {
		let sub_blocks: JList<Container> = i_region::get_sub_blocks(cx, region);
		let last_container: Option<Container> = list_utils::last(&sub_blocks);
		// Java: lastContainer instanceof IBlock
		let block: Option<BlockRef> = match last_container {
			Some(Container::BlockNode(b)) => Some(BlockRef::BlockNode(b)),
			Some(Container::InsnContainer(c)) => Some(BlockRef::InsnContainer(c)),
			Some(Container::AbstractRegion(_)) | None => None,
		};
		if let Some(block) = block {
			if this.is_break_block(cx, Some(block.clone()))
				&& RemoveUnreachableBreak::is_prev_insn_is_exit(this, cx, block.clone(), &sub_blocks)
			{
				this.remove_break(cx, block, Container::AbstractRegion(region));
			}
		}
	}

	/// Java `private boolean isPrevInsnIsExit(IBlock breakBlock, List<IContainer> subBlocks)`.
	fn is_prev_insn_is_exit(
		_this: &BaseSwitchRegionVisitor,
		cx: &Ctx<'_>,
		break_block: BlockRef,
		sub_blocks: &[Container],
	) -> bool {
		let mut prev_insn: Option<InsnId> = None;
		if BlockRef::get_instructions(cx, break_block.clone()).len() > 1 {
			// check prev insn in same block
			let insns: &[InsnId] = BlockRef::get_instructions(cx, break_block);
			prev_insn = Some(insns[insns.len() - 2]);
		} else if sub_blocks.len() > 1 {
			let prev: Container = sub_blocks[sub_blocks.len() - 2];
			// Java: prev instanceof IBlock
			let prev_block: Option<BlockRef> = match prev {
				Container::BlockNode(b) => Some(BlockRef::BlockNode(b)),
				Container::InsnContainer(c) => Some(BlockRef::InsnContainer(c)),
				Container::AbstractRegion(_) => None,
			};
			if let Some(prev_block) = prev_block {
				let insns: &[InsnId] = BlockRef::get_instructions(cx, prev_block);
				prev_insn = list_utils::last(insns);
			}
		}
		match prev_insn {
			Some(prev_insn) => InsnNode::is_exit_edge_insn(cx, prev_insn),
			None => false,
		}
	}
}

/// Java `private static final class IterativeSwitchRegionVisitor extends AbstractRegionVisitor`.
///
/// For every 'switch' region run new instance of provided 'switch' visitor.
/// If rerun requested, run traverse for that visitor again.
struct IterativeSwitchRegionVisitor {
	/// Java `private final Supplier<BaseSwitchRegionVisitor> builder`.
	builder: Box<dyn Fn() -> BaseSwitchRegionVisitor>,
}

impl IterativeSwitchRegionVisitor {
	/// Java `public IterativeSwitchRegionVisitor(Supplier<BaseSwitchRegionVisitor> builder)`.
	fn new(builder: Box<dyn Fn() -> BaseSwitchRegionVisitor>) -> IterativeSwitchRegionVisitor {
		IterativeSwitchRegionVisitor { builder }
	}
}

impl IRegionVisitor for IterativeSwitchRegionVisitor {
	/// Inherited `AbstractRegionVisitor.processBlock`: no-op.
	fn process_block(&mut self, cx: &mut Ctx<'_>, mth: MethodId, container: BlockRef) {
		AbstractRegionVisitor::process_block(cx, mth, container);
	}

	/// Inherited `AbstractRegionVisitor.enterRegion`: `return true`.
	fn enter_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool {
		AbstractRegionVisitor::enter_region(cx, mth, region)
	}

	/// Java `@Override public void leaveRegion(MethodNode mth, IRegion region)`.
	fn leave_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) {
		// Java: region instanceof SwitchRegion
		if matches!(cx.body().regions[region].kind, AbstractRegionKind::SwitchRegion(..)) {
			let switch_region: RegionId = region;
			let mut switch_visitor: BaseSwitchRegionVisitor = (self.builder)();
			switch_visitor.set_current_switch(switch_region);
			let mut run_again: bool;
			let mut k: i32 = 0;
			loop {
				run_again = false;
				depth_region_traversal::traverse_method_node_i_container_i_region_visitor(
					cx,
					mth,
					Container::AbstractRegion(switch_region),
					&mut switch_visitor,
				);
				if switch_visitor.is_re_run_requested() {
					switch_visitor.reset();
					run_again = true;
				}
				let cur = k;
				k = k.wrapping_add(1);
				if cur > 20 {
					// 20 nested 'if' are not expected
					MethodNode::add_warn_comment_string(
						&mut *cx.root,
						mth,
						JStr::from("Unexpected iteration count in SwitchBreakVisitor. Please report as an issue"),
					);
					break;
				}
				if !run_again {
					break;
				}
			}
		}
	}
}

/// Subclass kinds of the abstract `BaseSwitchRegionVisitor` (PORTING.md rules 2 and 5).
enum BaseSwitchRegionVisitorKind {
	ExtractCommonBreak,
	RemoveUnreachableBreak,
}

/// Java `private abstract static class BaseSwitchRegionVisitor extends AbstractRegionVisitor`.
struct BaseSwitchRegionVisitor {
	kind: BaseSwitchRegionVisitorKind,
	/// Java `protected final Set<IRegion> addBreakRegion = new HashSet<>()` (identity, lookup only).
	add_break_region: HashSet<RegionId>,
	/// Java `protected final Set<IContainer> cleanupSet = new HashSet<>()` (lookup only).
	cleanup_set: HashSet<Container>,
	/// Java `protected SwitchRegion currentSwitch` (null until `setCurrentSwitch`).
	current_switch: Option<RegionId>,
	/// Java `private boolean reRunRequested = false`.
	re_run_requested: bool,
}

impl BaseSwitchRegionVisitor {
	/// Java's implicit `super()` with field initializers (PORTING.md rule 5 `new_kind`).
	fn new_kind(kind: BaseSwitchRegionVisitorKind) -> BaseSwitchRegionVisitor {
		BaseSwitchRegionVisitor {
			kind,
			add_break_region: HashSet::new(),
			cleanup_set: HashSet::new(),
			current_switch: None,
			re_run_requested: false,
		}
	}

	/// Java `public abstract void processRegion(MethodNode mth, IRegion region)`: dispatch to the
	/// subclass override.
	fn process_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) {
		match self.kind {
			BaseSwitchRegionVisitorKind::ExtractCommonBreak => ExtractCommonBreak::process_region(self, cx, mth, region),
			BaseSwitchRegionVisitorKind::RemoveUnreachableBreak => {
				RemoveUnreachableBreak::process_region(self, cx, mth, region)
			}
		}
	}

	/// Method called before visitor rerun
	fn reset(&mut self) {
		self.re_run_requested = false;
		self.add_break_region.clear();
		self.cleanup_set.clear();
	}

	/// Java `public void requestReRun()`.
	fn request_re_run(&mut self) {
		self.re_run_requested = true;
	}

	/// Java `public boolean isReRunRequested()`.
	fn is_re_run_requested(&self) -> bool {
		self.re_run_requested
	}

	/// Java `public void setCurrentSwitch(SwitchRegion currentSwitch)`.
	fn set_current_switch(&mut self, current_switch: RegionId) {
		self.current_switch = Some(current_switch);
	}

	/// Java `protected boolean isBreakBlock(@Nullable IBlock block)`.
	fn is_break_block(&self, cx: &Ctx<'_>, block: Option<BlockRef>) -> bool {
		if let Some(block) = block {
			let last_insn: Option<InsnId> = list_utils::last(BlockRef::get_instructions(cx, block));
			if let Some(last_insn) = last_insn {
				if InsnNode::get_type(cx, last_insn) == InsnType::BREAK {
					let region_ref_attr: Option<AttrRef<RegionRefAttr>> =
						cx.body().insns[last_insn].get::<RegionRefAttr>(&a_type::REGION_REF);
					// Java: regionRefAttr.getRegion() == currentSwitch (identity; null currentSwitch never equal)
					return match region_ref_attr {
						Some(region_ref_attr) => Some(region_ref_attr.get_ref().get_region()) == self.current_switch,
						None => false,
					};
				}
			}
		}
		false
	}

	/// Java `protected void removeBreak(IBlock breakBlock, IContainer parentContainer)`.
	fn remove_break(&mut self, cx: &mut Ctx<'_>, break_block: BlockRef, parent_container: Container) {
		let last: Option<InsnId> = list_utils::last(BlockRef::get_instructions(cx, break_block.clone()));
		if let Some(last) = last {
			if InsnNode::get_type(cx, last) == InsnType::BREAK {
				// Java: ListUtils.removeLast(instructions) on the block's live instruction list
				// (non-empty here, so it is `list.remove(size - 1)`).
				let instructions: &mut JList<InsnId> = BlockRef::get_instructions_mut(cx, break_block.clone());
				let n = instructions.len();
				instructions.remove_at(n - 1);
				if instructions.is_empty() {
					add_a_flag_block(cx, break_block, AFlag::REMOVE);
					self.cleanup_set.insert(parent_container);
				}
			}
		}
	}
}

impl IRegionVisitor for BaseSwitchRegionVisitor {
	/// Inherited `AbstractRegionVisitor.processBlock`: no-op.
	fn process_block(&mut self, cx: &mut Ctx<'_>, mth: MethodId, container: BlockRef) {
		AbstractRegionVisitor::process_block(cx, mth, container);
	}

	/// Java `@Override public boolean enterRegion(MethodNode mth, IRegion region)`.
	fn enter_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool {
		self.process_region(cx, mth, region);
		true
	}

	/// Java `@Override public void leaveRegion(MethodNode mth, IRegion region)`.
	fn leave_region(&mut self, cx: &mut Ctx<'_>, _mth: MethodId, region: RegionId) {
		if self.add_break_region.contains(&region) {
			self.add_break_region.remove(&region);
			// JAVA: currentSwitch is set by IterativeSwitchRegionVisitor before every traversal.
			let current_switch: RegionId =
				self.current_switch.expect("NPE: SwitchBreakVisitor: currentSwitch is null");
			// Java: region.getSubBlocks().add(SwitchRegionMaker.buildBreakContainer(currentSwitch))
			sub_blocks_add(cx, region, current_switch);
		}
		let region_container = Container::AbstractRegion(region);
		if self.cleanup_set.contains(&region_container) {
			self.cleanup_set.remove(&region_container);
			// Java: region.getSubBlocks().removeIf(r -> r.contains(AFlag.REMOVE))
			sub_blocks_remove_if_flag(cx, region, AFlag::REMOVE);
		}
	}
}

/// Java `region.getSubBlocks().add(SwitchRegionMaker.buildBreakContainer(currentSwitch))`.
///
/// PORTING.md resolved question 15: `i_region::get_sub_blocks_mut` returns a `ListMut`, so the
/// live-vs-copy choice per region kind comes from `i_region` (live list → appended to the region;
/// `Fresh` copy → discarded; `Unmodifiable` copy → `UnsupportedOperationException` like Java).
/// The break container is built before the list is fetched because the `ListMut` borrows `cx`;
/// Java's `getSubBlocks()` has no side effects, so the order is not observable.
fn sub_blocks_add(cx: &mut Ctx<'_>, region: RegionId, current_switch: RegionId) {
	let break_container: InsnContainerId = switch_region_maker::build_break_container(cx, current_switch);
	i_region::get_sub_blocks_mut(cx, region).add(Container::InsnContainer(break_container));
}

/// Java `region.getSubBlocks().removeIf(r -> r.contains(flag))`.
///
/// `removeIf` tests every element before removing, and the predicate only reads attributes, so the
/// results are computed first on a snapshot (same elements and order); the `ListMut` from
/// `i_region::get_sub_blocks_mut` then applies them (resolved question 15 decides live vs. copy).
fn sub_blocks_remove_if_flag(cx: &mut Ctx<'_>, region: RegionId, flag: AFlag) {
	let sub_blocks: JList<Container> = i_region::get_sub_blocks(cx, region);
	let mut remove_flags: Vec<bool> = Vec::with_capacity(sub_blocks.len());
	for r in sub_blocks.iter() {
		remove_flags.push(container_contains_a_flag(cx, *r, flag));
	}
	let mut index: usize = 0;
	// `remove_if` visits every element once in order.
	i_region::get_sub_blocks_mut(cx, region).remove_if(|_| {
		let remove = remove_flags[index];
		index += 1;
		remove
	});
}

/// `IContainer.contains(AFlag)` (`IAttributeNode.contains`) on the resolved implementor
/// (`i_container.rs` / `i_attribute_node.rs`: callers resolve the ID before attribute members).
fn container_contains_a_flag(cx: &Ctx<'_>, container: Container, flag: AFlag) -> bool {
	match container {
		Container::BlockNode(block) => cx.body().blocks[block].contains_a_flag(flag),
		Container::InsnContainer(insn_container) => cx.body().rare().insn_containers[insn_container].contains_a_flag(flag),
		Container::AbstractRegion(region) => cx.body().regions[region].contains_a_flag(flag),
	}
}

/// `IBlock.add(AFlag)` (`IAttributeNode.add`) on the resolved implementor (same convention).
fn add_a_flag_block(cx: &mut Ctx<'_>, block: BlockRef, flag: AFlag) {
	match block {
		BlockRef::BlockNode(b) => cx.body_mut().blocks[b].add_a_flag(flag),
		BlockRef::InsnContainer(c) => cx.body_mut().rare_mut().insn_containers[c].add_a_flag(flag),
	}
}

/// Java `@JadxVisitor` annotation on the class (elements as quoted in the class doc above);
/// read by `JadxVisitorsOrderTest` (see jadx_visitor.rs).
pub fn jadx_visitor() -> crate::core::dex::visitors::jadx_visitor::JadxVisitor {
	// JAVA: runAfter = { LoopRegionVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.regions.LoopRegionVisitor"),
	];
	crate::core::dex::visitors::jadx_visitor::JadxVisitor::new(JStr::from("SwitchBreakVisitor"), JStr::from("Optimize 'break' instruction: common code extract, remove unreachable"))
		.with_run_after(RUN_AFTER)
}
