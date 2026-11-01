// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/ReturnVisitor.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::i_region;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::visitors::abstract_visitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::regions::depth_region_traversal;
use crate::core::dex::visitors::regions::traced_region_visitor::{TracedRegionVisitor, TracedRegionVisitorKind};
use crate::ir::context::Ctx;
use crate::ir::{BlockId, ClassId, MethodId, RegionId};
use crate::java::{JList, JResult, JStr};

/// Remove unnecessary return instructions for void methods
///
/// Java `public class ReturnVisitor extends AbstractVisitor`. No fields, only the implicit
/// constructor (TYPES.tsv scope `value`, equality `identity`).
pub struct ReturnVisitor;

impl ReturnVisitor {
	/// Java implicit public no-arg constructor.
	pub fn new() -> ReturnVisitor {
		ReturnVisitor
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	pub fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if MethodNode::is_void_return(&*cx.root, mth) {
			let mut visitor = ReturnRemoverVisitor::new();
			depth_region_traversal::traverse_method_node_i_region_visitor(cx, mth, &mut visitor);
		}
		Ok(())
	}

	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from("ReturnVisitor")
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for ReturnVisitor {
	fn default() -> Self {
		ReturnVisitor::new()
	}
}

/// Java `Object.getClass()` for `ReturnVisitor`.
impl crate::java::JavaObject for ReturnVisitor {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.regions.ReturnVisitor"
	}
}

impl IDexTreeVisitor for ReturnVisitor {
	fn get_name(&self) -> JStr {
		ReturnVisitor::get_name(self)
	}

	/// Java `AbstractVisitor.init(RootNode)`: no-op (inherited).
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		abstract_visitor::init(root)
	}

	/// Java `AbstractVisitor.visit(ClassNode)`: `return true` (inherited).
	fn visit_class_node(&mut self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		abstract_visitor::visit_class_node(cx, cls)
	}

	fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		ReturnVisitor::visit_method_node(self, cx, mth)
	}
}

/// Java `private static final class ReturnRemoverVisitor extends TracedRegionVisitor`.
///
/// PORTING.md resolved question 5: the subclass is the kind
/// `TracedRegionVisitorKind::ReturnRemoverVisitor` of `TracedRegionVisitor`; it has no fields of
/// its own. Its constructor and override bodies live here; `traced_region_visitor.rs` dispatches to
/// them.
pub struct ReturnRemoverVisitor;

impl ReturnRemoverVisitor {
	/// Java implicit no-arg constructor (`super()` = `TracedRegionVisitor()`).
	pub(crate) fn new() -> TracedRegionVisitor {
		TracedRegionVisitor::new_kind(TracedRegionVisitorKind::ReturnRemoverVisitor(ReturnRemoverVisitor))
	}

	/// Java `@Override public boolean enterRegion(MethodNode mth, IRegion region)`.
	pub fn enter_region(cx: &mut Ctx<'_>, this: &mut TracedRegionVisitor, mth: MethodId, region: RegionId) -> bool {
		this.enter_region_super(cx, mth, region);
		// Java: !(region instanceof SwitchRegion)
		!matches!(cx.body().regions[region].kind, AbstractRegionKind::SwitchRegion(..))
	}

	/// Java `@Override public void processBlockTraced(MethodNode mth, IBlock container, IRegion currentRegion)`.
	pub fn process_block_traced(
		cx: &mut Ctx<'_>,
		this: &mut TracedRegionVisitor,
		mth: MethodId,
		container: BlockRef,
		_current_region: RegionId,
	) {
		// Java: container.getClass() != BlockNode.class
		let block = match container {
			BlockRef::BlockNode(block) => block,
			BlockRef::InsnContainer(_) => return,
		};
		if cx.body().blocks[block].attr_node.contains_a_flag(AFlag::RETURN) {
			// Java: List<InsnNode> insns = block.getInstructions(); (live list, re-read below)
			if BlockNode::get_instructions(cx, block).len() == 1
				&& Self::block_not_in_loop(cx, this, mth, block)
				&& Self::no_trail_instructions(cx, this, block)
			{
				BlockNode::get_instructions_mut(cx, block).remove_at(0);
				cx.body_mut().blocks[block].attr_node.remove_a_flag(AFlag::RETURN);
			}
		}
	}

	/// Java `private boolean blockNotInLoop(MethodNode mth, BlockNode block)`.
	fn block_not_in_loop(cx: &Ctx<'_>, this: &TracedRegionVisitor, mth: MethodId, block: BlockId) -> bool {
		if MethodNode::get_loops_count(cx, mth) == 0 {
			return true;
		}
		if MethodNode::get_loop_for_block(cx, mth, block).is_some() {
			return false;
		}
		for &region in this.get_region_stack().iter() {
			// Java: region.getClass() == LoopRegion.class
			if matches!(cx.body().regions[region].kind, AbstractRegionKind::LoopRegion(..)) {
				return false;
			}
		}
		true
	}

	/// Check that there are no code after this block in regions structure
	///
	/// Java `private boolean noTrailInstructions(BlockNode block)`.
	fn no_trail_instructions(cx: &Ctx<'_>, this: &TracedRegionVisitor, block: BlockId) -> bool {
		let mut cur_container: Container = Container::BlockNode(block);
		for &region in this.get_region_stack().iter() {
			// ignore paths on other branches
			// Java: region instanceof IBranchRegion (implementors: SwitchRegion, TryCatchRegion, IfRegion)
			if matches!(
				cx.body().regions[region].kind,
				AbstractRegionKind::SwitchRegion(..) | AbstractRegionKind::TryCatchRegion(..) | AbstractRegionKind::IfRegion(..)
			) {
				cur_container = Container::AbstractRegion(region);
				continue;
			}
			let sub_blocks: JList<Container> = i_region::get_sub_blocks(cx, region);
			if !sub_blocks.is_empty() {
				// Java: ListIterator from the end, walking backwards with previous()
				let mut idx = sub_blocks.len();
				while idx > 0 {
					idx -= 1;
					let sub_block: Container = sub_blocks[idx];
					// Java `==`: identity of the container objects
					if sub_block == cur_container {
						break;
					} else if !Self::is_empty(cx, sub_block) {
						return false;
					}
				}
			}
			cur_container = Container::AbstractRegion(region);
		}
		true
	}

	/// Check if container not contains instructions,
	/// don't count one 'return' instruction (it will be removed later).
	///
	/// Java `private static boolean isEmpty(IContainer container)`.
	fn is_empty(cx: &Ctx<'_>, container: Container) -> bool {
		match container {
			// Java: container instanceof IBlock
			Container::BlockNode(b) => {
				BlockRef::get_instructions(cx, BlockRef::BlockNode(b)).is_empty()
					|| cx.body().blocks[b].attr_node.contains_a_flag(AFlag::RETURN)
			}
			Container::InsnContainer(c) => {
				BlockRef::get_instructions(cx, BlockRef::InsnContainer(c)).is_empty()
					|| cx.body().insn_containers[c].attr_node.contains_a_flag(AFlag::RETURN)
			}
			// Java: container instanceof IRegion
			Container::AbstractRegion(region) => {
				let sub_blocks: JList<Container> = i_region::get_sub_blocks(cx, region);
				for &block in sub_blocks.iter() {
					if !Self::is_empty(cx, block) {
						return false;
					}
				}
				true
			}
			// JAVA: else { throw new JadxRuntimeException("Unknown container type: " + container.getClass()); }
			// unreachable — the closed `Container` enum has only IBlock and IRegion implementors.
		}
	}
}
