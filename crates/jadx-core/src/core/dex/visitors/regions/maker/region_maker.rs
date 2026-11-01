// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/maker/RegionMaker.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::edge_insn_attr::EdgeInsnAttr;
use crate::core::dex::attributes::nodes::loop_info::LoopInfo;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::insn_container::InsnContainer;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::regions::region::Region;
use crate::core::dex::visitors::regions::maker::if_region_maker::IfRegionMaker;
use crate::core::dex::visitors::regions::maker::loop_region_maker::LoopRegionMaker;
use crate::core::dex::visitors::regions::maker::region_stack::RegionStack;
use crate::core::dex::visitors::regions::maker::switch_region_maker::SwitchRegionMaker;
use crate::core::dex::visitors::regions::maker::synchronized_region_maker::SynchronizedRegionMaker;
use crate::core::utils::block_utils;
use crate::core::utils::block_utils::get_next_block;
use crate::core::utils::blocks::block_set::BlockSet;
use crate::core::utils::exceptions::jadx_overflow_exception;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, InsnId, LoopId, MethodId, RegionId};
use crate::java::exceptions::throw;
use crate::java::{JStr, JStrBuilder};

/// Java `public class RegionMaker`.
///
/// OWNERSHIP.tsv: `mth: MethodId` (root), `stack: RegionStack` (owned value),
/// `ifMaker: IfRegionMaker` / `loopMaker: LoopRegionMaker` (owned values),
/// `processedBlocks: BlockSet`, `regionsLimit: i32`, `regionsCount: i32`.
///
/// JAVA: `ifMaker` and `loopMaker` hold a back-reference to this `RegionMaker` (`new
/// IfRegionMaker(mth, this)`, `new LoopRegionMaker(mth, this, ifMaker)`), a cycle Rust can't store.
/// Both makers carry no state of their own besides `mth`, `regionMaker` (and `ifMaker` for the loop
/// maker), so — like `SwitchRegionMaker` / `SynchronizedRegionMaker`, which Java already creates
/// per call — they are created at each use with a `&mut RegionMaker` borrow of this object. The
/// observable behavior is the same: every call sees the same `RegionMaker` state.
pub struct RegionMaker {
	mth: MethodId,
	stack: RegionStack,

	processed_blocks: BlockSet,
	regions_limit: i32,

	regions_count: i32,
}

impl RegionMaker {
	/// Java `public RegionMaker(MethodNode mth)`.
	pub fn new(cx: &Ctx<'_>, mth: MethodId) -> RegionMaker {
		let stack = RegionStack::new(mth);
		// JAVA: this.ifMaker = new IfRegionMaker(mth, this); — created per use (see struct doc).
		// JAVA: this.loopMaker = new LoopRegionMaker(mth, this, ifMaker); — created per use.
		let processed_blocks = BlockSet::empty(cx, mth);
		let regions_limit: i32 = (MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").len() as i32)
			.wrapping_mul(400);
		RegionMaker { mth, stack, processed_blocks, regions_limit, regions_count: 0 }
	}

	/// Java `public Region makeMthRegion()`.
	pub fn make_mth_region(&mut self, cx: &mut Ctx<'_>) -> RegionId {
		// `Objects.requireNonNull(startBlock)` in `makeRegion` throws NPE for a null enter block.
		let enter_block: BlockId = MethodNode::get_enter_block(cx, self.mth).expect("NPE: Objects.requireNonNull(startBlock)");
		jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.RegionMaker", "makeMthRegion", "RegionMaker.java", 49; "makeRegion", "getEnterBlock");
		self.make_region(cx, enter_block)
	}

	/// Java `Region makeRegion(BlockNode startBlock)` (package-private).
	pub(crate) fn make_region(&mut self, cx: &mut Ctx<'_>, start_block: BlockId) -> RegionId {
		// JAVA: Objects.requireNonNull(startBlock); — `start_block` is a non-null `BlockId`.
		// JAVA: `new Region(stack.peekRegion())` — the parent is null for the method region (initial
		// stack state), so it is passed as `Option<RegionId>`.
		let region: RegionId = Region::new_opt(cx, self.stack.peek_region());
		if self.stack.contains_exit(start_block) {
			self.insert_edge_insns(cx, region, start_block);
			return region;
		}
		if self.processed_blocks.add_checked(cx, start_block) {
			// Add block to multiple regions (duplicate the instructions in decompiled code)
			// and allow processing to continue
			if !cx.body().blocks[start_block].contains_a_flag(AFlag::DUPLICATED) {
				let mut msg = JStrBuilder::new();
				msg.append_str("Code duplicated, block: ");
				msg.append(&BlockNode::to_jstring(cx, start_block));
				msg.append_char(' ' as u16);
				msg.append(&cx.body().blocks[start_block].get_attributes_string(cx));
				let msg: JStr = msg.build();
				MethodNode::add_warn_comment_string(&mut *cx.root, self.mth, msg);
				cx.body_mut().blocks[start_block].add_a_flag(AFlag::DUPLICATED);
			}
		}
		let mut next: Option<BlockId> = Some(start_block);
		while let Some(n) = next {
			next = {
				jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.RegionMaker", "makeRegion", "RegionMaker.java", 69; "traverse");
				self.traverse(cx, region, n)
			};
			self.regions_count = self.regions_count.wrapping_add(1);
			if self.regions_count > self.regions_limit {
				let mut msg = JStrBuilder::new();
				msg.append_str("Regions count limit reached at block ");
				msg.append(&BlockNode::to_jstring(cx, start_block));
				throw(jadx_overflow_exception::new(Some(msg.build())));
			}
		}
		region
	}

	/// Recursively traverse all blocks from 'block' until block from 'exits'
	///
	/// Java `private @Nullable BlockNode traverse(Region r, BlockNode block)`.
	fn traverse(&mut self, cx: &mut Ctx<'_>, r: RegionId, block: BlockId) -> Option<BlockId> {
		if cx.body().blocks[block].contains_a_flag(AFlag::MTH_EXIT_BLOCK) {
			return None;
		}
		let mut next: Option<BlockId> = None;
		let mut processed: bool = false;

		// Java `block.getAll(AType.LOOP)` returns the live attribute list (or an empty list); it is not
		// modified while iterated here (the loop exits right after `loopMaker.process`), so a copy of
		// the IDs is read.
		let loops: Vec<LoopId> = match cx.body().blocks[block].get_all::<LoopId>(&a_type::LOOP) {
			Some(list) => list.get().get_list().to_vec(),
			None => Vec::new(),
		};
		let loop_count: i32 = loops.len() as i32;
		if loop_count != 0 && cx.body().blocks[block].contains_a_flag(AFlag::LOOP_START) {
			if loop_count == 1 {
				jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.RegionMaker", "traverse", "RegionMaker.java", 92; "process", "get");
				next = LoopRegionMaker::new(self.mth, self).process(cx, r, loops[0]);
				processed = true;
			} else {
				for &loop_ in loops.iter() {
					if LoopInfo::get_start(cx, loop_) == block {
						jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.RegionMaker", "traverse", "RegionMaker.java", 97; "process");
						next = LoopRegionMaker::new(self.mth, self).process(cx, r, loop_);
						processed = true;
						break;
					}
				}
			}
		}

		let insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(block)));
		if !processed {
			if let Some(insn) = insn {
				match InsnNode::get_type(cx, insn) {
					InsnType::IF => {
						// JAVA: (IfNode) insn — an IF insn is always an `IfNode`; same `InsnId`.
						jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.RegionMaker", "traverse", "RegionMaker.java", 109; "process");
						next = IfRegionMaker::new(self.mth, self).process(cx, r, block, insn);
						processed = true;
					}

					InsnType::SWITCH => {
						// JAVA: (SwitchInsn) insn — same `InsnId`.
						let mut switch_maker = SwitchRegionMaker::new(self.mth, self);
						jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.RegionMaker", "traverse", "RegionMaker.java", 115; "process");
						next = switch_maker.process(cx, r, block, insn);
						processed = true;
					}

					InsnType::MONITOR_ENTER => {
						let mut sync_maker = SynchronizedRegionMaker::new(self.mth, self);
						jadx_java::jframe!("jadx.core.dex.visitors.regions.maker.RegionMaker", "traverse", "RegionMaker.java", 121; "process");
						next = sync_maker.process(cx, r, block, insn);
						processed = true;
					}

					_ => {}
				}
			}
		}
		if !processed {
			Region::add_i_container(cx, r, Container::BlockNode(block));
			next = get_next_block(cx, block);
		}
		if let Some(n) = next {
			if !self.stack.contains_exit(block) && !self.stack.contains_exit(n) {
				return Some(n);
			}
		}
		None
	}

	/// Java `private void insertEdgeInsns(Region region, BlockNode exitBlock)`.
	fn insert_edge_insns(&mut self, cx: &mut Ctx<'_>, region: RegionId, exit_block: BlockId) {
		let edge_insns: Vec<EdgeInsnAttr> = match cx.body().blocks[exit_block].get_all::<EdgeInsnAttr>(&a_type::EDGE_INSN) {
			Some(list) => list.get().get_list().to_vec(),
			None => Vec::new(),
		};
		if edge_insns.is_empty() {
			return;
		}
		let mut insns: Vec<InsnId> = Vec::with_capacity(edge_insns.len());
		self.add_one_insn_of_type(cx, &mut insns, &edge_insns, InsnType::BREAK);
		self.add_one_insn_of_type(cx, &mut insns, &edge_insns, InsnType::CONTINUE);
		let container = InsnContainer::new_list(cx, insns);
		Region::add_i_container(cx, region, Container::InsnContainer(container));
	}

	/// Java `private void addOneInsnOfType(List<InsnNode> insns, List<EdgeInsnAttr> edgeInsns,
	/// InsnType insnType)`.
	fn add_one_insn_of_type(&self, cx: &Ctx<'_>, insns: &mut Vec<InsnId>, edge_insns: &[EdgeInsnAttr], insn_type: InsnType) {
		for edge_insn in edge_insns.iter() {
			let insn: InsnId = edge_insn.get_insn();
			if InsnNode::get_type(cx, insn) == insn_type {
				insns.push(insn);
				return;
			}
		}
	}

	/// Java `RegionStack getStack()` (package-private).
	pub(crate) fn get_stack(&self) -> &RegionStack {
		&self.stack
	}

	/// Mutating twin of `getStack()`: Java callers push/pop/add exits on the returned stack.
	pub(crate) fn get_stack_mut(&mut self) -> &mut RegionStack {
		&mut self.stack
	}

	/// Java `boolean isProcessed(BlockNode block)` (package-private).
	pub(crate) fn is_processed(&self, cx: &Ctx<'_>, block: BlockId) -> bool {
		self.processed_blocks.contains(cx, block)
	}

	/// Java `void clearBlockProcessedState(BlockNode block)` (package-private).
	pub(crate) fn clear_block_processed_state(&mut self, cx: &Ctx<'_>, block: BlockId) {
		self.processed_blocks.remove_block_node(cx, block);
	}
}
