// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/maker/ExcHandlersRegionMaker.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::nodes::block_node::{BlockKey, BlockNode};
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::regions::region::Region;
use crate::core::dex::trycatch::exc_handler_attr::ExcHandlerAttr;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::trycatch::try_catch_block_attr::TryCatchBlockAttr;
use crate::core::dex::visitors::regions::maker::region_maker::RegionMaker;
use crate::core::utils::block_utils;
use crate::core::utils::region_utils;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, BlockId, HandlerId, MethodId, RegionId, TryBlockId};
use crate::java::util::{BitSet, HashSet};
use crate::java::JStrBuilder;

/// Java `public class ExcHandlersRegionMaker`.
///
/// OWNERSHIP.tsv: `mth: MethodId` (root), `regionMaker: RegionMaker` (value, borrowed). The
/// `RegionMaker` is owned by the caller (`RegionMakerVisitor`) and shared with this object, so it is
/// held as a mutable borrow for the lifetime of this object.
pub struct ExcHandlersRegionMaker<'a> {
	mth: MethodId,
	region_maker: &'a mut RegionMaker,
}

impl<'a> ExcHandlersRegionMaker<'a> {
	/// Java `public ExcHandlersRegionMaker(MethodNode mth, RegionMaker regionMaker)`.
	pub fn new(mth: MethodId, region_maker: &'a mut RegionMaker) -> ExcHandlersRegionMaker<'a> {
		ExcHandlersRegionMaker { mth, region_maker }
	}

	/// Java `public void process()`.
	pub fn process(&mut self, cx: &mut Ctx<'_>) {
		if MethodNode::is_no_exception_handlers(cx, self.mth) {
			return;
		}
		let exc_out_block: Option<RegionId> = self.collect_handler_regions(cx);
		if let Some(exc_out_block) = exc_out_block {
			let mth_region = MethodNode::get_region(cx, self.mth).expect("NPE: mth.getRegion()");
			Region::add_i_container(cx, mth_region, Container::AbstractRegion(exc_out_block));
		}
	}

	/// Java `private @Nullable IRegion collectHandlerRegions()`.
	fn collect_handler_regions(&mut self, cx: &mut Ctx<'_>) -> Option<RegionId> {
		// Java `mth.getAll(AType.TRY_BLOCKS_LIST)`: absent attribute -> `Collections.emptyList()`.
		// Snapshot of the list's elements (the attribute guard is not held across calls; nothing below
		// mutates TRY_BLOCKS_LIST).
		let tcs: Vec<TryBlockId> = match cx.root.arenas.methods[self.mth].get_all::<TryBlockId>(&a_type::TRY_BLOCKS_LIST) {
			Some(list) => list.get().get_list().iter().copied().collect(),
			None => Vec::new(),
		};
		for &tc in tcs.iter() {
			let mut blocks: Vec<BlockId> = Vec::with_capacity(TryCatchBlockAttr::get_handlers_count(cx, tc) as usize);
			// Java `Set<BlockNode>`: keyed by `BlockNode.equals`/`hashCode` (final `cid`) -> `BlockKey`.
			let mut splitters: HashSet<BlockKey> = HashSet::new();
			let handlers: Vec<HandlerId> = TryCatchBlockAttr::get_handlers(cx, tc).to_vec();
			for &handler in handlers.iter() {
				let handler_block: Option<BlockId> = ExceptionHandler::get_handler_block(cx, handler);
				if let Some(handler_block) = handler_block {
					blocks.push(handler_block);
					let splitter: BlockId = block_utils::get_top_splitter_for_handler(cx, handler_block);
					splitters.add(BlockKey::of(cx, splitter));
				} else {
					let mut msg = JStrBuilder::new();
					msg.append_str("No exception handler block: ");
					msg.append(&ExceptionHandler::to_jstring(cx, handler));
					MethodNode::add_debug_comment(&mut *cx.root, self.mth, msg.build());
				}
			}
			let mut exits: HashSet<BlockKey> = HashSet::new();
			let splitters_list: Vec<BlockId> = splitters.iter().map(|k| k.block).collect();
			for &splitter in splitters_list.iter() {
				for &handler in blocks.iter() {
					if cx.body().blocks[handler].contains_a_flag(AFlag::REMOVE) {
						continue;
					}
					let s: Vec<BlockId> = BlockNode::get_successors(cx, splitter).to_vec();
					if s.is_empty() {
						let mut msg = JStrBuilder::new();
						msg.append_str("No successors for splitter: ");
						msg.append(&BlockNode::to_jstring(cx, splitter));
						MethodNode::add_debug_comment(&mut *cx.root, self.mth, msg.build());
						continue;
					}
					let ss: BlockId = s[0];
					let cross: Option<BlockId> =
						block_utils::get_path_cross_method_node_block_node_block_node(cx, self.mth, Some(ss), Some(handler));
					if let Some(cross) = cross {
						if cross != ss && cross != handler {
							exits.add(BlockKey::of(cx, cross));
						}
					}
				}
			}
			let handlers: Vec<HandlerId> = TryCatchBlockAttr::get_handlers(cx, tc).to_vec();
			for &handler in handlers.iter() {
				self.process_exc_handler(cx, handler, &exits);
			}
		}
		self.process_handlers_out_blocks(cx, &tcs)
	}

	/// Search handlers successor blocks aren't included in any region.
	///
	/// Java `private @Nullable IRegion processHandlersOutBlocks(List<TryCatchBlockAttr> tcs)`.
	fn process_handlers_out_blocks(&mut self, cx: &mut Ctx<'_>, tcs: &[TryBlockId]) -> Option<RegionId> {
		// Lookup-only set (never iterated): `region_utils::get_all_region_blocks` fills a std set.
		let mut all_region_blocks: std::collections::HashSet<BlockRef> = std::collections::HashSet::new();
		let mth_region = MethodNode::get_region(cx, self.mth).expect("NPE: mth.getRegion()");
		region_utils::get_all_region_blocks(cx, Container::AbstractRegion(mth_region), &mut all_region_blocks);

		// Java `Set<IBlock> successorBlocks`: only `BlockNode`s are ever added (`getSuccessors()`), so
		// its Java hash/equals is `BlockNode`'s (`cid`) -> keyed by `BlockKey`, iterated in Java order.
		let mut successor_blocks: HashSet<BlockKey> = HashSet::new();
		for &tc in tcs.iter() {
			let handlers: Vec<HandlerId> = TryCatchBlockAttr::get_handlers(cx, tc).to_vec();
			for &handler in handlers.iter() {
				let region: Option<Container> = ExceptionHandler::get_handler_region(cx, handler).map(Container::AbstractRegion);
				if let Some(region) = region {
					let last_block: Option<BlockRef> = region_utils::get_last_block(cx, region.clone());
					if let Some(BlockRef::BlockNode(last_block)) = last_block {
						for &succ in BlockNode::get_successors(cx, last_block).iter() {
							let key = BlockKey::of(cx, succ);
							successor_blocks.add(key);
						}
					}
					region_utils::get_all_region_blocks(cx, region, &mut all_region_blocks);
				}
			}
		}
		// Java `successorBlocks.removeAll(allRegionBlocks)`: removal does not reorder the remaining
		// entries, so the result (and its iteration order) equals a filtered retain.
		successor_blocks.retain(|k| !all_region_blocks.contains(&BlockRef::BlockNode(k.block)));
		if successor_blocks.is_empty() {
			return None;
		}
		let mth_region = MethodNode::get_region(cx, self.mth).expect("NPE: mth.getRegion()");
		let exc_out_region: RegionId = Region::new(cx, mth_region);
		let successor_list: Vec<BlockRef> = successor_blocks.iter().map(|k| BlockRef::BlockNode(k.block)).collect();
		for block in successor_list.into_iter() {
			if let BlockRef::BlockNode(block) = block {
				{
					let stack = self.region_maker.get_stack_mut();
					stack.clear();
					stack.push(exc_out_region);
				}
				let made: RegionId = self.region_maker.make_region(cx, block);
				Region::add_i_container(cx, exc_out_region, Container::AbstractRegion(made));
			}
		}
		Some(exc_out_region)
	}

	/// Java `private void processExcHandler(ExceptionHandler handler, Set<BlockNode> exits)`.
	fn process_exc_handler(&mut self, cx: &mut Ctx<'_>, handler: HandlerId, exits: &HashSet<BlockKey>) {
		let start: BlockId = match ExceptionHandler::get_handler_block(cx, handler) {
			Some(start) => start,
			None => return,
		};
		// Java `RegionStack stack = regionMaker.getStack().clear();` -- the stack is re-fetched from the
		// region maker at each use below (it is the same object).
		self.region_maker.get_stack_mut().clear();
		let dom: BlockId;
		if ExceptionHandler::is_finally(cx, handler) {
			dom = block_utils::get_top_splitter_for_handler(cx, start);
		} else {
			dom = start;
			self.region_maker.get_stack_mut().add_exits(exits.iter().map(|k| k.block));
		}
		if cx.body().blocks[dom].contains_a_flag(AFlag::REMOVE) {
			return;
		}
		let mut handler_exits: Vec<BlockId> = Vec::new();

		let handler_out_block: Option<BlockId> = block_utils::get_try_and_handler_cross_block(cx, self.mth, handler);
		if let Some(handler_out_block) = handler_out_block {
			// ensure frontier's other predecessors comes from try end
			handler_exits.push(handler_out_block);
		} else {
			// fallback to simple frontier
			let dom_frontier: Option<BitSet> = BlockNode::get_dom_frontier(cx, dom).cloned();
			handler_exits.extend(block_utils::bit_set_to_blocks(cx, self.mth, dom_frontier.as_ref()).iter().copied());
		}

		let in_loop: bool = MethodNode::get_loop_for_block(cx, self.mth, start).is_some();
		for &exit in handler_exits.iter() {
			if (!in_loop || block_utils::is_path_exists_block_node_block_node(cx, start, exit))
				&& region_utils::is_region_contains_block(
					cx,
					Container::AbstractRegion(MethodNode::get_region(cx, self.mth).expect("NPE: mth.getRegion()")),
					exit,
				) {
				self.region_maker.get_stack_mut().add_exit(Some(exit));
			}
		}
		let handler_region: RegionId = self.region_maker.make_region(cx, start);
		ExceptionHandler::set_handler_region(cx, handler, handler_region);

		let exc_handler_attr: Option<AttrRef<ExcHandlerAttr>> =
			cx.body().blocks[start].get::<ExcHandlerAttr>(&a_type::EXC_HANDLER);
		match exc_handler_attr {
			None => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Missing exception handler attribute for start block: ");
				msg.append(&BlockNode::to_jstring(cx, start));
				MethodNode::add_warn(&mut *cx.root, self.mth, msg.build());
			}
			Some(exc_handler_attr) => {
				let region = ExceptionHandler::get_handler_region(cx, handler).expect("NPE: handler.getHandlerRegion()");
				cx.body_mut().regions[region].add_attr_i_jadx_attribute(exc_handler_attr.upcast(|a| a as _));
			}
		}
	}
}
