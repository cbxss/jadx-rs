// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/CleanRegions.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::i_region;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::regions::loops::loop_region::LoopRegion;
use crate::core::dex::visitors::abstract_visitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::regions::abstract_region_visitor::AbstractRegionVisitor;
use crate::core::dex::visitors::regions::depth_region_traversal;
use crate::core::dex::visitors::regions::i_region_visitor::IRegionVisitor;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId, RegionId};
use crate::java::{JResult, JStr};

/// Java `public class CleanRegions extends AbstractVisitor`.
///
/// No fields and only the implicit constructor, so it is a unit value (TYPES.tsv scope `value`,
/// equality `identity`). Its `REMOVE_REGION_VISITOR` static is stateless and is created per
/// `process` call (no Java identity of the visitor is observable).
pub struct CleanRegions;

crate::java_object!(CleanRegions, "jadx.core.dex.visitors.regions.CleanRegions");

impl CleanRegions {
	/// Java implicit public no-arg constructor.
	pub fn new() -> CleanRegions {
		CleanRegions
	}

	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from("CleanRegions")
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}

	/// Java `@Override public void visit(MethodNode mth)`: `process(mth);`.
	/// Java declares no `throws`, so the inherent method returns `()`; the trait impl wraps it.
	pub fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) {
		process(cx, mth);
	}
}

impl Default for CleanRegions {
	fn default() -> Self {
		CleanRegions::new()
	}
}

impl IDexTreeVisitor for CleanRegions {
	/// Java `AbstractVisitor.init(RootNode)`: no-op (inherited).
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		abstract_visitor::init(root)
	}

	/// Java `AbstractVisitor.visit(ClassNode)`: no-op, `return true` (inherited).
	fn visit_class_node(&mut self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		abstract_visitor::visit_class_node(cx, cls)
	}

	fn get_name(&self) -> JStr {
		CleanRegions::get_name(self)
	}

	/// Java `@Override public void visit(MethodNode mth)`: delegates to the inherent override above.
	fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		CleanRegions::visit_method_node(self, cx, mth);
		Ok(())
	}
}

/// Java `public static void process(MethodNode mth)`.
pub fn process(cx: &mut Ctx<'_>, mth: MethodId) {
	if MethodNode::is_no_code(&*cx.root, mth)
		|| MethodNode::get_basic_blocks(cx, mth).expect("NPE: MethodNode.getBasicBlocks() is null").is_empty()
	{
		return;
	}
	// JAVA: private static final IRegionVisitor REMOVE_REGION_VISITOR = new RemoveRegionVisitor();
	// Stateless; a fresh unit value per traversal is observably the same.
	let mut visitor = RemoveRegionVisitor;
	depth_region_traversal::traverse_method_node_i_region_visitor(cx, mth, &mut visitor);
}

/// Java `private static class RemoveRegionVisitor extends AbstractRegionVisitor`.
///
/// Stateless value class. `processBlock` and `leaveRegion` are inherited from
/// `AbstractRegionVisitor` and are forwarded to its functions.
struct RemoveRegionVisitor;

impl RemoveRegionVisitor {
	/// Java `private static boolean canRemoveRegion(IContainer container)`.
	fn can_remove_region(cx: &Ctx<'_>, container: Container) -> bool {
		if contains_a_flag(cx, container, AFlag::DONT_GENERATE) {
			return true;
		}
		if let Container::BlockNode(block) = container {
			return BlockNode::get_instructions(cx, block).is_empty();
		}
		if let Container::AbstractRegion(region) = container {
			if matches!(cx.body().regions[region].kind, AbstractRegionKind::LoopRegion(..)) {
				if LoopRegion::is_endless(cx, region) {
					// keep empty endless loops
					return false;
				}
			}
		}
		// Java: container instanceof IRegion
		if let Container::AbstractRegion(region) = container {
			let sub_blocks = i_region::get_sub_blocks(cx, region);
			for sub_block in sub_blocks.iter() {
				if !RemoveRegionVisitor::can_remove_region(cx, *sub_block) {
					return false;
				}
			}
			return true;
		}
		false
	}
}

impl IRegionVisitor for RemoveRegionVisitor {
	/// Inherited `AbstractRegionVisitor.processBlock`: no-op.
	fn process_block(&mut self, cx: &mut Ctx<'_>, mth: MethodId, container: BlockRef) {
		AbstractRegionVisitor::process_block(cx, mth, container);
	}

	/// Java `@Override public boolean enterRegion(MethodNode mth, IRegion region)`.
	fn enter_region(&mut self, cx: &mut Ctx<'_>, _mth: MethodId, region: RegionId) -> bool {
		// Java: region instanceof Region
		if matches!(cx.body().regions[region].kind, AbstractRegionKind::Region(..)) {
			// Java: region.getSubBlocks().removeIf(RemoveRegionVisitor::canRemoveRegion);
			// ArrayList.removeIf tests every element first and removes afterwards. The predicate only
			// reads the container tree and never touches this list, so the flags are computed up front
			// (the live list cannot be borrowed while `cx` is read).
			let sub_blocks = i_region::get_sub_blocks(cx, region);
			let mut remove_flags: Vec<bool> = Vec::with_capacity(sub_blocks.len());
			for sub_block in sub_blocks.iter() {
				remove_flags.push(RemoveRegionVisitor::can_remove_region(cx, *sub_block));
			}
			let mut index: usize = 0;
			i_region::get_sub_blocks_mut(cx, region).remove_if(|_| {
				let remove = remove_flags[index];
				index += 1;
				remove
			});
		}
		true
	}

	/// Inherited `AbstractRegionVisitor.leaveRegion`: no-op.
	fn leave_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) {
		AbstractRegionVisitor::leave_region(cx, mth, region);
	}
}

/// Java `private static boolean` helper for `container.contains(AFlag)`: `IAttributeNode.contains`
/// on the resolved implementor (`BlockNode`, `InsnContainer` or a region kind).
fn contains_a_flag(cx: &Ctx<'_>, container: Container, flag: AFlag) -> bool {
	match container {
		Container::BlockNode(block) => cx.body().blocks[block].contains_a_flag(flag),
		Container::InsnContainer(insn_container) => cx.body().insn_containers[insn_container].contains_a_flag(flag),
		Container::AbstractRegion(region) => cx.body().regions[region].contains_a_flag(flag),
	}
}
