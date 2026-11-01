// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/DebugRegionCounter.java

use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::regions::depth_region_traversal;
use crate::core::dex::visitors::regions::i_region_visitor::IRegionVisitor;
use crate::core::utils::utils::list_to_string_iterable_function;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, ClassId, InsnId, MethodId, RegionId};
use crate::java::{JResult, JStr, JStrBuilder};

/// Java `public class DebugRegionCounter extends AbstractVisitor`.
///
/// No fields and only the implicit constructor, so it is a unit value (TYPES.tsv scope `value`,
/// equality `identity`). `AbstractVisitor`'s no-op `init` and `visit(ClassNode)` are written out in
/// the `IDexTreeVisitor` impl below.
pub struct DebugRegionCounter;

crate::java_object!(DebugRegionCounter, "jadx.core.dex.visitors.regions.DebugRegionCounter");

impl DebugRegionCounter {
	/// Java implicit public no-arg constructor.
	pub fn new() -> DebugRegionCounter {
		DebugRegionCounter
	}

	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from("DebugRegionCounter")
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	pub fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		let mut visitor = RegionCounterVisitor::new();
		depth_region_traversal::traverse_method_node_i_region_visitor(cx, mth, &mut visitor);
		let cx: &Ctx<'_> = &*cx;
		let sorted_blocks = visitor.get_sorted_entries();
		for x in sorted_blocks {
			// Java: x.depth + " : " + x.block.toString() + " // " + x.block.getInstructions().toString()
			let mut line = JStrBuilder::new();
			line.append_str(&x.depth.to_string());
			line.append_str(" : ");
			line.append(&BlockNode::to_jstring(cx, x.block));
			line.append_str(" // ");
			// Java: List.toString() (AbstractCollection) is "[" + elements joined by ", " + "]".
			line.append_str("[");
			line.append(&list_to_string_iterable_function(BlockNode::get_instructions(cx, x.block), |i: &InsnId| {
				InsnNode::to_jstring(cx, *i)
			}));
			line.append_str("]");
			println!("{}", line.build());
		}

		println!("nregions :: {}", visitor.get_n_regions());
		Ok(())
	}
}

impl Default for DebugRegionCounter {
	fn default() -> Self {
		DebugRegionCounter::new()
	}
}

impl IDexTreeVisitor for DebugRegionCounter {
	fn get_name(&self) -> JStr {
		DebugRegionCounter::get_name(self)
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// no op implementation
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&mut self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Java `visit(MethodNode)`: delegates to the inherent override above.
	fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		DebugRegionCounter::visit_method_node(self, cx, mth)
	}
}

/// Java `private static class RegionCounterVisitor extends AbstractRegionVisitor`.
///
/// All three `IRegionVisitor` methods are overridden in Java, so no inherited
/// `AbstractRegionVisitor` body is needed.
struct RegionCounterVisitor {
	depth: i32,
	nregions: i32,
	block_depths: Vec<BlockDepthEntry>,
}

impl RegionCounterVisitor {
	/// Java field initializers: `depth = 0; nregions = 0; blockDepths = new ArrayList<>();`.
	fn new() -> RegionCounterVisitor {
		RegionCounterVisitor { depth: 0, nregions: 0, block_depths: Vec::new() }
	}

	/// Java `public List<BlockDepthEntry> getSortedEntries()`.
	/// The internal list is sorted in place and returned as a live view.
	pub fn get_sorted_entries(&mut self) -> &[BlockDepthEntry] {
		// Java: blockDepths.sort(Comparator.comparingInt(x -> x.depth)); stable sort.
		self.block_depths.sort_by(|a, b| a.depth.cmp(&b.depth));
		&self.block_depths
	}

	/// Java `public int getNRegions()`.
	pub fn get_n_regions(&self) -> i32 {
		self.nregions
	}
}

impl IRegionVisitor for RegionCounterVisitor {
	/// Java `@Override public boolean enterRegion(MethodNode mth, IRegion region)`.
	fn enter_region(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId, _region: RegionId) -> bool {
		self.depth = self.depth.wrapping_add(1);
		self.nregions = self.nregions.wrapping_add(1);
		true
	}

	/// Java `@Override public void processBlock(MethodNode mth, IBlock container)`.
	fn process_block(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId, container: BlockRef) {
		if let BlockRef::BlockNode(b) = container {
			self.block_depths.push(BlockDepthEntry::new(self.depth, b));
		}
	}

	/// Java `@Override public void leaveRegion(MethodNode mth, IRegion region)`.
	fn leave_region(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId, _region: RegionId) {
		self.depth = self.depth.wrapping_sub(1);
	}
}

/// Java `private static class BlockDepthEntry`.
struct BlockDepthEntry {
	pub depth: i32,
	pub block: BlockId,
}

impl BlockDepthEntry {
	/// Java `public BlockDepthEntry(int depth, BlockNode block)`.
	pub fn new(depth: i32, block: BlockId) -> BlockDepthEntry {
		BlockDepthEntry { depth, block }
	}
}
