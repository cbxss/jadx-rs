// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/CheckRegions.java

use crate::api::i_code_writer::ICodeWriter;
use crate::api::impl_::simple_code_writer::SimpleCodeWriter;
use crate::core::codegen::insn_gen::InsnGen;
use crate::core::codegen::method_gen;
use crate::core::consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::regions::loops::loop_region::LoopRegion;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::abstract_visitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::regions::depth_region_traversal;
use crate::core::dex::visitors::regions::i_region_visitor::IRegionVisitor;
use crate::core::utils::exceptions::codegen_exception::CODEGEN_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, ClassId, MethodId, RegionId, Shared};
use crate::java::exceptions::{java_try, throw, JResult};
use crate::java::util::HashSet;
use crate::java::{JStr, JStrBuilder};

// Java: private static final Logger LOG = LoggerFactory.getLogger(CheckRegions.class);
// -> `tracing` macros (PORTING.md: log.warn/debug -> tracing::warn!/debug!).

/// Java `public class CheckRegions extends AbstractVisitor`.
///
/// No fields and only the implicit constructor, so it is a unit value (TYPES.tsv scope `value`,
/// equality `identity`). `AbstractVisitor`'s no-op `init` and `visit(ClassNode)` are inherited
/// (delegated to `abstract_visitor` in the `IDexTreeVisitor` impl), not overridden here.
pub struct CheckRegions;

impl CheckRegions {
	/// Java implicit public no-arg constructor.
	pub fn new() -> CheckRegions {
		CheckRegions
	}

	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from("CheckRegions")
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if MethodNode::is_no_code(&*cx.root, mth)
			|| MethodNode::get_region(cx, mth).is_none()
			|| MethodNode::get_basic_blocks(cx, mth).expect("NPE: MethodNode.getBasicBlocks() is null").is_empty()
			|| cx.root.arenas.methods[mth].contains_i_jadx_attr_type(&a_type::JADX_ERROR)
		{
			return Ok(());
		}

		// check if all blocks included in regions
		// Java: Set<BlockNode> blocksInRegions = new HashSet<>(); BlockNode.equals/hashCode use `cid`,
		// unique per method, so the key is the BlockId. Only add/contains/size: never iterated.
		let mut blocks_in_regions: HashSet<BlockId> = HashSet::new();
		{
			let mut visitor = BlocksInRegionsVisitor { blocks_in_regions: &mut blocks_in_regions };
			depth_region_traversal::traverse_method_node_i_region_visitor(cx, mth, &mut visitor);
		}
		let basic_blocks_len =
			MethodNode::get_basic_blocks(cx, mth).expect("NPE: MethodNode.getBasicBlocks() is null").len();
		if basic_blocks_len != blocks_in_regions.len() {
			// JAVA: for-each over mth.getBasicBlocks(); the body (addWarn) does not modify the block list.
			let blocks: Vec<BlockId> =
				MethodNode::get_basic_blocks(cx, mth).expect("NPE: MethodNode.getBasicBlocks() is null").to_vec();
			for block in blocks {
				if !blocks_in_regions.contains(&block)
					&& !BlockNode::get_instructions(cx, block).is_empty()
					&& !cx.body().blocks[block].contains_a_flag(AFlag::ADDED_TO_REGION)
					&& !cx.body().blocks[block].contains_a_flag(AFlag::DONT_GENERATE)
					&& !cx.body().blocks[block].contains_a_flag(AFlag::REMOVE)
				{
					let block_code: JStr = get_block_insn_str(cx, mth, BlockRef::BlockNode(block))
						.replace(&JStr::from("*/"), &JStr::from("*\\/"));
					let mut msg = JStrBuilder::new();
					msg.append_str("Code restructure failed: missing block: ");
					msg.append(&BlockNode::to_jstring(cx, block));
					msg.append_str(", code lost:");
					msg.append(&block_code);
					MethodNode::add_warn(&mut *cx.root, mth, msg.build());
				}
			}
		}

		let mut loop_visitor = LoopConditionsVisitor;
		depth_region_traversal::traverse_method_node_i_region_visitor(cx, mth, &mut loop_visitor);
		Ok(())
	}
}

impl Default for CheckRegions {
	fn default() -> Self {
		CheckRegions::new()
	}
}

/// Java `Object.getClass()` for `CheckRegions`.
impl crate::java::JavaObject for CheckRegions {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.regions.CheckRegions"
	}
}

impl IDexTreeVisitor for CheckRegions {
	fn get_name(&self) -> JStr {
		CheckRegions::get_name(self)
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no-op.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		abstract_visitor::init(root)
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no-op, `return true`.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		abstract_visitor::visit_class_node(cx, cls)
	}

	/// Java `visit(MethodNode)`: delegates to the inherent override above.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		CheckRegions::visit_method_node(self, cx, mth)
	}

	/// Stateless pass (no fields): a fresh instance is equivalent to Java re-entering the same object.
	fn reentrant_instance(&self) -> Option<Box<dyn IDexTreeVisitor>> {
		Some(Box::new(CheckRegions::new()))
	}
}

/// Java first anonymous `new AbstractRegionVisitor() { processBlock(..) }` in `visit(MethodNode)`.
/// Captures the local `blocksInRegions` set. `enterRegion` / `leaveRegion` are the inherited
/// `AbstractRegionVisitor` defaults, written out here.
struct BlocksInRegionsVisitor<'s> {
	blocks_in_regions: &'s mut HashSet<BlockId>,
}

impl IRegionVisitor for BlocksInRegionsVisitor<'_> {
	/// Java `@Override public void processBlock(MethodNode mth, IBlock container)`.
	fn process_block(&mut self, cx: &mut Ctx<'_>, mth: MethodId, container: BlockRef) {
		let block: BlockId = match container {
			BlockRef::BlockNode(block) => block,
			_ => return,
		};
		if self.blocks_in_regions.add(block) {
			return;
		}
		if consts::DEBUG_RESTRUCTURE
			&& tracing::enabled!(tracing::Level::DEBUG)
			&& !cx.body().blocks[block].contains_a_flag(AFlag::RETURN)
			&& !cx.body().blocks[block].contains_a_flag(AFlag::REMOVE)
			&& !cx.body().blocks[block].contains_a_flag(AFlag::SYNTHETIC)
			&& !BlockNode::get_instructions(cx, block).is_empty()
		{
			tracing::debug!(
				"Duplicated block: {} - {}",
				MethodNode::to_jstring(&*cx.root, mth),
				BlockNode::to_jstring(cx, block)
			);
		}
	}

	/// Inherited `AbstractRegionVisitor.enterRegion`: `return true;`.
	fn enter_region(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId, _region: RegionId) -> bool {
		true
	}

	/// Inherited `AbstractRegionVisitor.leaveRegion`: no-op.
	fn leave_region(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId, _region: RegionId) {}
}

/// Java second anonymous `new AbstractRegionVisitor() { enterRegion(..) }` in `visit(MethodNode)`.
/// `processBlock` / `leaveRegion` are the inherited `AbstractRegionVisitor` defaults, written out here.
struct LoopConditionsVisitor;

impl IRegionVisitor for LoopConditionsVisitor {
	/// Inherited `AbstractRegionVisitor.processBlock`: no-op.
	fn process_block(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId, _container: BlockRef) {}

	/// Java `@Override public boolean enterRegion(MethodNode mth, IRegion region)`.
	fn enter_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool {
		if matches!(cx.body().regions[region].kind, AbstractRegionKind::LoopRegion(..)) {
			// check loop conditions
			let loop_header: Option<BlockId> = LoopRegion::get_header(cx, region);
			if let Some(loop_header) = loop_header {
				if !cx.body().blocks[loop_header].contains_a_flag(AFlag::ALLOW_MULTIPLE_INSNS_LOOP_COND)
					&& BlockNode::get_instructions(cx, loop_header).len() != 1
				{
					let mut msg = JStrBuilder::new();
					msg.append_str("Incorrect condition in loop: ");
					msg.append(&BlockNode::to_jstring(cx, loop_header));
					MethodNode::add_warn(&mut *cx.root, mth, msg.build());
				}
			}
		}
		true
	}

	/// Inherited `AbstractRegionVisitor.leaveRegion`: no-op.
	fn leave_region(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId, _region: RegionId) {}
}

/// Java `private static String getBlockInsnStr(MethodNode mth, IBlock block)`.
fn get_block_insn_str(cx: &mut Ctx<'_>, mth: MethodId, block: BlockRef) -> JStr {
	// Java: ICodeWriter code = new SimpleCodeWriter();
	#[allow(deprecated)]
	let code: Shared<dyn ICodeWriter> = Shared::new(SimpleCodeWriter::new()).upcast(|a| a as _);
	code.get().inc_indent();
	code.get().new_line();
	let mg = method_gen::get_fallback_method_gen(&*cx.root, mth);
	let ig = InsnGen::new(&mg, true);
	// JAVA: for-each over block.getInstructions(); makeInsn does not modify the block's list.
	let insns: Vec<_> = BlockRef::get_instructions(cx, block).to_vec();
	for insn in insns {
		match java_try(|| ig.make_insn_insn_node_i_code_writer(cx, insn, &code)) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&CODEGEN_EXCEPTION) => {
				// ignore
			}
			Err(e) => throw(e),
		}
	}
	code.get().new_line();
	let code_str = code.get_ref().get_code_str();
	code_str
}
