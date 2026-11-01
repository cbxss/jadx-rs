// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/PostProcessRegions.java

use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::attr_list::AttrList;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::edge_insn_attr::EdgeInsnAttr;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::insn_container::InsnContainer;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::regions::loops::loop_region::LoopRegion;
use crate::core::dex::regions::region::Region;
use crate::core::dex::visitors::regions::abstract_region_visitor::AbstractRegionVisitor;
use crate::core::dex::visitors::regions::depth_region_traversal;
use crate::core::dex::visitors::regions::i_region_visitor::IRegionVisitor;
use crate::core::dex::visitors::regions::maker::switch_region_maker;
use crate::ir::context::Ctx;
use crate::ir::{MethodId, RegionId};

/// Java `public final class PostProcessRegions extends AbstractRegionVisitor`.
///
/// No fields (the Java class has only the static `INSTANCE` and a private constructor), so it is a
/// unit value (TYPES.tsv scope `value`, equality `identity`). Only `leaveRegion` is overridden;
/// `enterRegion` and `processBlock` are inherited from `AbstractRegionVisitor`.
pub struct PostProcessRegions;

impl PostProcessRegions {
	/// Java `private PostProcessRegions()` (the `INSTANCE` constructor). Private in Java, so
	/// crate-private here.
	fn new() -> PostProcessRegions {
		PostProcessRegions
	}
}

/// Java `static void process(MethodNode mth)` (package-private).
pub fn process(cx: &mut Ctx<'_>, mth: MethodId) {
	// JAVA: private static final IRegionVisitor INSTANCE = new PostProcessRegions();
	// Stateless; a fresh unit value per traversal is observably the same (see CleanRegions).
	let mut visitor = PostProcessRegions::new();
	jadx_java::jframe!("jadx.core.dex.visitors.regions.PostProcessRegions", "process", "PostProcessRegions.java", 21; "traverse");
	depth_region_traversal::traverse_method_node_i_region_visitor(cx, mth, &mut visitor);
}

impl IRegionVisitor for PostProcessRegions {
	/// Inherited `AbstractRegionVisitor.processBlock`: no-op.
	fn process_block(&mut self, cx: &mut Ctx<'_>, mth: MethodId, container: BlockRef) {
		AbstractRegionVisitor::process_block(cx, mth, container);
	}

	/// Inherited `AbstractRegionVisitor.enterRegion`: `return true;`.
	fn enter_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool {
		AbstractRegionVisitor::enter_region(cx, mth, region)
	}

	/// Java `@Override public void leaveRegion(MethodNode mth, IRegion region)`.
	fn leave_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) {
		// Java: region instanceof LoopRegion
		if matches!(cx.body().regions[region].kind, AbstractRegionKind::LoopRegion(..)) {
			// merge conditions in loops
			// Java: LoopRegion loop = (LoopRegion) region; loop.mergePreCondition();
			LoopRegion::merge_pre_condition(cx, region);
		} else if matches!(cx.body().regions[region].kind, AbstractRegionKind::SwitchRegion(..)) {
			// Java: SwitchRegionMaker.insertBreaks(mth, (SwitchRegion) region);
			jadx_java::jframe!("jadx.core.dex.visitors.regions.PostProcessRegions", "leaveRegion", "PostProcessRegions.java", 31; "insertBreaks");
			switch_region_maker::insert_breaks(cx, mth, region);
		} else if matches!(cx.body().regions[region].kind, AbstractRegionKind::Region(..)) {
			// Java: insertEdgeInsn((Region) region);
			insert_edge_insn(cx, region);
		}
	}
}

/// Insert insn block from edge insn attribute.
///
/// Java `private static void insertEdgeInsn(Region region)`.
fn insert_edge_insn(cx: &mut Ctx<'_>, region: RegionId) {
	// Java: List<IContainer> subBlocks = region.getSubBlocks();
	let sub_blocks = Region::get_sub_blocks(cx, region);
	if sub_blocks.is_empty() {
		return;
	}
	// Java: IContainer last = subBlocks.get(subBlocks.size() - 1);
	let last: Container = sub_blocks[sub_blocks.len() - 1];
	// Java: List<EdgeInsnAttr> edgeInsnAttrs = last.getAll(AType.EDGE_INSN);
	// IContainer.getAll is the IAttributeNode member of the implementor; dispatch on the variant.
	let edge_insn_attrs = match last {
		Container::BlockNode(block) => cx.body().blocks[block].get_all::<EdgeInsnAttr>(&a_type::EDGE_INSN),
		Container::InsnContainer(insn_container) => {
			cx.body().insn_containers[insn_container].get_all::<EdgeInsnAttr>(&a_type::EDGE_INSN)
		}
		Container::AbstractRegion(sub_region) => {
			cx.body().regions[sub_region].get_all::<EdgeInsnAttr>(&a_type::EDGE_INSN)
		}
	};
	// Java: if (edgeInsnAttrs.isEmpty()) return;  EdgeInsnAttr insnAttr = edgeInsnAttrs.get(0);
	let edge_insn_attrs: Option<crate::ir::AttrRef<AttrList<EdgeInsnAttr>>> = edge_insn_attrs;
	let first: Option<EdgeInsnAttr> = match edge_insn_attrs {
		Some(list) => {
			let guard = list.get_ref();
			guard.get_list().first().cloned()
		}
		None => None,
	};
	let insn_attr: EdgeInsnAttr = match first {
		Some(attr) => attr,
		None => return,
	};
	// Java: if (!insnAttr.getStart().equals(last)) return;
	// BlockNode.equals(obj) is `obj instanceof BlockNode` with the same cid.
	if Container::BlockNode(insn_attr.get_start()) != last {
		return;
	}
	// Java: if (last instanceof BlockNode) { ... }
	if let Container::BlockNode(block) = last {
		// Java: BlockNode block = (BlockNode) last;
		// Java: if (block.getInstructions().isEmpty()) { block.getInstructions().add(insn); return; }
		if BlockNode::get_instructions(cx, block).is_empty() {
			BlockNode::get_instructions_mut(cx, block).add(insn_attr.get_insn());
			return;
		}
	}
	// Java: region.add(new InsnContainer(insnAttr.getInsn()));
	let insn_container = InsnContainer::new_insn_node(cx, insn_attr.get_insn());
	Region::add_i_container(cx, region, Container::InsnContainer(insn_container));
}
