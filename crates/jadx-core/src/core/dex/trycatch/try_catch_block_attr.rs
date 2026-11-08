// Ported from jadx-core/src/main/java/jadx/core/dex/trycatch/TryCatchBlockAttr.java

//! Java `public class TryCatchBlockAttr implements IJadxAttribute`.
//!
//! TYPES.tsv: scope `body`, Rust type `TryBlockId`, equality `java`. The object lives in the
//! method body arena (`cx.body().rare().try_blocks`); instance methods are associated functions taking
//! `(cx, this: TryBlockId)`. Fields per OWNERSHIP.tsv.
//!
//! As an attribute (`AType.TRY_BLOCK`) it is stored on blocks as the `TryBlockId` handle, read by
//! callers as `block.get::<TryBlockId>(&a_type::TRY_BLOCK).map(|a| *a.get_ref())`; the
//! `IJadxAttribute`/`Attr` impls for `TryBlockId` at the bottom of this file make that possible.

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::nodes::loop_info::LoopInfo;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::{BlockKey, BlockNode};
use crate::core::dex::nodes::edge::Edge;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::trycatch::try_edge::TryEdge;
use crate::core::dex::trycatch::try_edge_scope_group_map::{TryEdgeKey, TryEdgeScopeGroupMap};
use crate::core::dex::trycatch::try_edge_type::TryEdgeType;
use crate::core::utils::block_utils;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::list_utils;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx, JavaToString};
use crate::ir::ids::{BlockId, HandlerId, InsnId, LoopId, MethodId, TryBlockId};
use crate::java::hash::JavaHash;
use crate::java::util as java_util;
use crate::java::{JList, JStr, JStrBuilder};
use crate::jthrow;

/// Java `public static boolean isImplicitOrMerged(TryCatchBlockAttr tryBlock)`.
pub fn is_implicit_or_merged(cx: &Ctx<'_>, try_block: TryBlockId) -> bool {
	TryCatchBlockAttr::is_merged(cx, try_block) || TryCatchBlockAttr::get_handlers(cx, try_block).is_empty()
}

/// Java `public class TryCatchBlockAttr implements IJadxAttribute`.
pub struct TryCatchBlockAttr {
	/// Java `private final int id;`.
	id: i32,
	/// Java `private final List<ExceptionHandler> handlers;`.
	handlers: JList<HandlerId>,
	/// Java `private List<BlockNode> blocks;`.
	blocks: JList<BlockId>,

	/// Java `private TryCatchBlockAttr outerTryBlock;`.
	outer_try_block: Option<TryBlockId>,
	/// Java `private List<TryCatchBlockAttr> innerTryBlocks = Collections.emptyList();`.
	inner_try_blocks: JList<TryBlockId>,
	/// Java `private boolean merged = false;`.
	merged: bool,

	/// Java `private BlockNode topSplitter;`.
	top_splitter: Option<BlockId>,
}

/// `HashSet<TryCatchBlockAttr>` ordering key: elements are de-duplicated by `java_equals` before
/// insertion, so distinct entries compare by `index`; `hash` is the Java `hashCode()` and so the
/// set's iteration order is Java's.
#[derive(Clone, Copy)]
struct HashOrderKey {
	hash: i32,
	index: usize,
}

impl PartialEq for HashOrderKey {
	fn eq(&self, other: &HashOrderKey) -> bool {
		self.index == other.index
	}
}

impl Eq for HashOrderKey {}

impl JavaHash for HashOrderKey {
	fn java_hash(&self) -> i32 {
		self.hash
	}
}

/// Java `List<BlockNode>.contains(o)` (`BlockNode.equals`).
fn list_contains_block(cx: &Ctx<'_>, list: &[BlockId], o: BlockId) -> bool {
	list.iter().any(|&e| BlockNode::java_equals(cx, o, e))
}

/// Java `List<TryCatchBlockAttr>.contains(o)` (`TryCatchBlockAttr.equals`).
fn list_contains_try(cx: &Ctx<'_>, list: &[TryBlockId], o: TryBlockId) -> bool {
	list.iter().any(|&e| TryCatchBlockAttr::java_equals(cx, o, e))
}

/// Not Java (PORTING.md 29 H3): scratch of one `exploreTryPath` run, the recursion started by one
/// `getFallthroughTryEdges(edges, exploredBlocks, exploredTrys)` call. Its `searchBlocks` and
/// `getBlocks()` are fixed for the whole run, and the run only reads `cx` (`&Ctx`), so the CFG is
/// too; the borrow (`'a`) makes the compiler check that. Built eagerly before the run, never filled
/// by a query, dropped when the call returns (21c scratch, not a cache).
struct ExploreScratch<'a> {
	/// `isPathToAnySearchBlock` for every `successor`.
	to_search: block_utils::CleanPathToAny<'a>,
	/// One `AnyReach` per `getBlocks()` entry, in list order: the `from`s of every
	/// `getBottomBlock(allBlocksWithCurrent)` of the run, which starts with `getBlocks()`.
	block_reaches: Vec<block_utils::AnyReach<'a>>,
}

impl<'a> ExploreScratch<'a> {
	fn new(cx: &'a Ctx<'_>, this: TryBlockId, search_blocks: &java_util::HashSet<BlockKey>) -> ExploreScratch<'a> {
		let to_search = block_utils::CleanPathToAny::new(cx, search_blocks.iter().map(|k| k.block));
		let block_reaches = TryCatchBlockAttr::get_blocks(cx, this).iter().map(|&b| block_utils::AnyReach::new(cx, b)).collect();
		ExploreScratch { to_search, block_reaches }
	}
}

impl TryCatchBlockAttr {
	/// Java `public TryCatchBlockAttr(int id, List<ExceptionHandler> handlers, List<BlockNode> blocks)`.
	///
	/// Java stores the caller's lists by reference. BlockExceptionHandler.java:280 passes
	/// `outerTryBlock.getBlocks()`, so in Java the new and the discarded outer try block share one
	/// blocks list; no Java reader of the discarded block's blocks exists, so the aliasing is not
	/// observed and the lists are taken by value.
	pub fn new(cx: &mut Ctx<'_>, id: i32, handlers: JList<HandlerId>, blocks: JList<BlockId>) -> TryBlockId {
		let handlers_copy: Vec<HandlerId> = handlers.to_vec();
		let this = cx.body_mut().rare_mut().try_blocks.alloc(TryCatchBlockAttr {
			id,
			handlers,
			blocks,
			outer_try_block: None,
			inner_try_blocks: JList::empty_list(),
			merged: false,
			top_splitter: None,
		});

		for h in handlers_copy {
			ExceptionHandler::set_try_block(cx, h, this);
		}
		this
	}

	/// Java `public boolean isAllHandler()`.
	pub fn is_all_handler(cx: &Ctx<'_>, this: TryBlockId) -> bool {
		let handlers = &cx.body().rare().try_blocks[this].handlers;
		handlers.len() == 1 && ExceptionHandler::is_catch_all(cx, handlers[0])
	}

	/// Java `public boolean isThrowOnly()`.
	pub fn is_throw_only(cx: &Ctx<'_>, this: TryBlockId) -> bool {
		let mut throw_found = false;
		for &block in cx.body().rare().try_blocks[this].blocks.iter() {
			let insns: &[InsnId] = BlockNode::get_instructions(cx, block);
			if insns.len() != 1 {
				return false;
			}
			let insn = insns[0];
			match InsnNode::get_type(cx, insn) {
				InsnType::MOVE_EXCEPTION | InsnType::MONITOR_EXIT => {
					// allowed instructions
				}

				InsnType::THROW => {
					throw_found = true;
				}

				_ => {
					return false;
				}
			}
		}
		throw_found
	}

	/// Java `public int getId()`.
	pub fn get_id(cx: &Ctx<'_>, this: TryBlockId) -> i32 {
		cx.body().rare().try_blocks[this].id
	}

	/// Java `public List<ExceptionHandler> getHandlers()`.
	pub fn get_handlers<'a>(cx: &'a Ctx<'_>, this: TryBlockId) -> &'a [HandlerId] {
		&cx.body().rare().try_blocks[this].handlers
	}

	/// Mutable twin of `getHandlers()` (callers mutate the returned live list).
	pub fn get_handlers_mut<'a>(cx: &'a mut Ctx<'_>, this: TryBlockId) -> &'a mut JList<HandlerId> {
		&mut cx.body_mut().rare_mut().try_blocks[this].handlers
	}

	/// Java `public int getHandlersCount()`.
	pub fn get_handlers_count(cx: &Ctx<'_>, this: TryBlockId) -> i32 {
		cx.body().rare().try_blocks[this].handlers.len() as i32
	}

	/// Java `public List<BlockNode> getBlocks()`.
	pub fn get_blocks<'a>(cx: &'a Ctx<'_>, this: TryBlockId) -> &'a [BlockId] {
		&cx.body().rare().try_blocks[this].blocks
	}

	/// Mutable twin of `getBlocks()` (callers mutate the returned live list).
	pub fn get_blocks_mut<'a>(cx: &'a mut Ctx<'_>, this: TryBlockId) -> &'a mut JList<BlockId> {
		&mut cx.body_mut().rare_mut().try_blocks[this].blocks
	}

	/// Java `public void setBlocks(List<BlockNode> blocks)`.
	pub fn set_blocks(cx: &mut Ctx<'_>, this: TryBlockId, blocks: JList<BlockId>) {
		cx.body_mut().rare_mut().try_blocks[this].blocks = blocks;
	}

	/// Java `public void clear()`.
	pub fn clear(cx: &mut Ctx<'_>, this: TryBlockId) {
		cx.body_mut().rare_mut().try_blocks[this].blocks.clear();
		let handlers: Vec<HandlerId> = cx.body().rare().try_blocks[this].handlers.to_vec();
		for h in handlers {
			ExceptionHandler::mark_for_remove(cx, h);
		}
		cx.body_mut().rare_mut().try_blocks[this].handlers.clear();
	}

	/// Java `public void removeBlock(BlockNode block)`: `blocks.remove(block)` (first `equals` match).
	pub fn remove_block(cx: &mut Ctx<'_>, this: TryBlockId, block: BlockId) {
		let pos = {
			let rcx: &Ctx<'_> = cx;
			rcx.body().rare().try_blocks[this].blocks.iter().position(|&b| BlockNode::java_equals(rcx, block, b))
		};
		if let Some(i) = pos {
			cx.body_mut().rare_mut().try_blocks[this].blocks.remove_at(i);
		}
	}

	/// Java `public void removeHandler(ExceptionHandler handler)`.
	pub fn remove_handler(cx: &mut Ctx<'_>, this: TryBlockId, handler: HandlerId) {
		// `handlers.remove(handler)`: first element with `handler.equals(e)`
		let pos = {
			let rcx: &Ctx<'_> = cx;
			rcx.body().rare().try_blocks[this].handlers.iter().position(|&h| ExceptionHandler::java_equals(rcx, handler, h))
		};
		if let Some(i) = pos {
			cx.body_mut().rare_mut().try_blocks[this].handlers.remove_at(i);
		}
		ExceptionHandler::mark_for_remove(cx, handler);
	}

	/// Java `public List<TryCatchBlockAttr> getInnerTryBlocks()`.
	pub fn get_inner_try_blocks<'a>(cx: &'a Ctx<'_>, this: TryBlockId) -> &'a [TryBlockId] {
		&cx.body().rare().try_blocks[this].inner_try_blocks
	}

	/// Mutable twin of `getInnerTryBlocks()`: MarkFinallyVisitor.java:347 calls `innerTryBlocks.clear()`
	/// on the live list (a no-op while it is still `Collections.emptyList()`, as in the JDK).
	pub fn get_inner_try_blocks_mut<'a>(cx: &'a mut Ctx<'_>, this: TryBlockId) -> &'a mut JList<TryBlockId> {
		&mut cx.body_mut().rare_mut().try_blocks[this].inner_try_blocks
	}

	/// Java `public void addInnerTryBlock(TryCatchBlockAttr inner)`.
	pub fn add_inner_try_block(cx: &mut Ctx<'_>, this: TryBlockId, inner: TryBlockId) {
		let attr = &mut cx.body_mut().rare_mut().try_blocks[this];
		if attr.inner_try_blocks.is_empty() {
			attr.inner_try_blocks = JList::new();
		}
		attr.inner_try_blocks.add(inner);
	}

	/// Java `public TryCatchBlockAttr getOuterTryBlock()`.
	pub fn get_outer_try_block(cx: &Ctx<'_>, this: TryBlockId) -> Option<TryBlockId> {
		cx.body().rare().try_blocks[this].outer_try_block
	}

	/// Java `public void setOuterTryBlock(TryCatchBlockAttr outerTryBlock)`.
	/// The only caller (BlockExceptionHandler.java:298) passes a non-null value.
	pub fn set_outer_try_block(cx: &mut Ctx<'_>, this: TryBlockId, outer_try_block: TryBlockId) {
		cx.body_mut().rare_mut().try_blocks[this].outer_try_block = Some(outer_try_block);
	}

	/// Java `public BlockNode getTopSplitter()`.
	pub fn get_top_splitter(cx: &Ctx<'_>, this: TryBlockId) -> Option<BlockId> {
		cx.body().rare().try_blocks[this].top_splitter
	}

	/// Java `public void setTopSplitter(BlockNode topSplitter)`.
	pub fn set_top_splitter(cx: &mut Ctx<'_>, this: TryBlockId, top_splitter: Option<BlockId>) {
		cx.body_mut().rare_mut().try_blocks[this].top_splitter = top_splitter;
	}

	/// Java `public boolean isMerged()`.
	pub fn is_merged(cx: &Ctx<'_>, this: TryBlockId) -> bool {
		cx.body().rare().try_blocks[this].merged
	}

	/// Java `public void setMerged(boolean merged)`.
	pub fn set_merged(cx: &mut Ctx<'_>, this: TryBlockId, merged: bool) {
		cx.body_mut().rare_mut().try_blocks[this].merged = merged;
	}

	/// Java `public int id()`.
	pub fn id(cx: &Ctx<'_>, this: TryBlockId) -> i32 {
		cx.body().rare().try_blocks[this].id
	}

	/// Java `public List<TryEdge> getHandlerTryEdges()`.
	pub fn get_handler_try_edges(cx: &Ctx<'_>, this: TryBlockId) -> JList<TryEdge> {
		let merged_handlers: JList<HandlerId> = Self::get_merged_handlers(cx, this);
		let mut edges: JList<TryEdge> = JList::with_capacity(merged_handlers.len());
		for &handler in merged_handlers.iter() {
			let handler_block: Option<BlockId> = ExceptionHandler::get_handler_block(cx, handler);
			let mut handler_splitter: Option<BlockId> = ExceptionHandler::get_bottom_splitter(cx, handler);
			if handler_splitter.is_none() {
				// If we cannot find a bottom splitter, there might be none. In this case, assume that the top
				// splitter of this try catch is the source of the exit.
				let all_children: JList<BlockId> = list_utils::filter(
					BlockNode::get_predecessors(
						cx,
						handler_block.expect("NPE: TryCatchBlockAttr.java:163: handlerBlock.getPredecessors()"),
					),
					|blk| list_contains_block(cx, Self::get_blocks(cx, this), *blk),
				);
				handler_splitter = block_utils::get_bottom_block_list(cx, &all_children);
				if handler_splitter.is_none() {
					handler_splitter = Self::get_top_splitter(cx, this);
				}
			}
			// Null only in the static type (resolved question 14a): BlockExceptionHandler sets every
			// handler's handlerBlock (BlockExceptionHandler.java:163/174) and every try block's top
			// splitter (BlockExceptionHandler.java:407) before try edges are computed (MarkFinallyVisitor).
			let edge = TryEdge::new_block_node_block_node_exception_handler(
				handler_splitter.expect("NPE: TryCatchBlockAttr.java:169: new TryEdge(handlerSplitter, ..)"),
				handler_block.expect("NPE: TryCatchBlockAttr.java:169: new TryEdge(.., handlerBlock, ..)"),
				handler,
			);
			edges.add(edge);
		}
		edges
	}

	/// Java `public List<TryEdge> getFallthroughTryEdges()`.
	pub fn get_fallthrough_try_edges(cx: &Ctx<'_>, this: TryBlockId) -> JList<TryEdge> {
		let mut edges: JList<TryEdge> = JList::new();
		let mut explored_blocks: JList<BlockId> = JList::new();
		let mut explored_trys: JList<TryBlockId> = JList::new();

		Self::get_fallthrough_try_edges_list_list_list(cx, this, &mut edges, &mut explored_blocks, &mut explored_trys);
		edges
	}

	/// Java `public void getFallthroughTryEdges(List<TryEdge> edges, List<BlockNode> exploredBlocks,
	/// List<TryCatchBlockAttr> exploredTrys)`.
	pub fn get_fallthrough_try_edges_list_list_list(
		cx: &Ctx<'_>,
		this: TryBlockId,
		edges: &mut JList<TryEdge>,
		explored_blocks: &mut JList<BlockId>,
		explored_trys: &mut JList<TryBlockId>,
	) {
		let merged_handlers: JList<HandlerId> = Self::get_merged_handlers(cx, this);
		// Java `new HashSet<>(getBlocks())` (JDK 25): `HashMap.newHashMap(Math.max(c.size(), 12))`,
		// i.e. `new HashMap<>((int) Math.ceil(max(n, 12) / 0.75))`
		let n = Self::get_blocks(cx, this).len();
		let mut search_blocks: java_util::HashSet<BlockKey> =
			java_util::HashSet::with_capacity(((std::cmp::max(n, 12) as f64) / 0.75f64).ceil() as usize);
		for &b in Self::get_blocks(cx, this).iter() {
			search_blocks.add(BlockKey::of(cx, b));
		}
		for &handler in merged_handlers.iter() {
			for &b in ExceptionHandler::get_blocks(cx, handler).iter() {
				search_blocks.remove(&BlockKey::of(cx, b));
			}
		}
		let search_list: Vec<BlockId> = search_blocks.iter().map(|k| k.block).collect();
		let source_block: Option<BlockId> = block_utils::get_top_block(cx, &search_list);
		if let Some(source_block) = source_block {
			explored_trys.add(this);
			let scratch = ExploreScratch::new(cx, this, &search_blocks);
			Self::explore_try_path(cx, this, edges, source_block, &search_blocks, &scratch, explored_blocks, explored_trys);
		}
	}

	/// Java `public List<TryEdge> getTryEdges()`.
	pub fn get_try_edges(cx: &Ctx<'_>, this: TryBlockId) -> JList<TryEdge> {
		let handler_edges: JList<TryEdge> = Self::get_handler_try_edges(cx, this);
		let fallthrough_edges: JList<TryEdge> = Self::get_fallthrough_try_edges(cx, this);
		let mut edges: Vec<TryEdge> = Vec::with_capacity(handler_edges.len() + fallthrough_edges.len());
		edges.extend(handler_edges.iter().copied());
		edges.extend(fallthrough_edges.iter().copied());
		JList::unmodifiable(edges)
	}

	/// Java `private void exploreTryPath(List<TryEdge> edges, BlockNode blk, Set<BlockNode> searchBlocks,
	/// List<BlockNode> exploredBlocks, List<TryCatchBlockAttr> exploredTrys)`.
	fn explore_try_path(
		cx: &Ctx<'_>,
		this: TryBlockId,
		edges: &mut JList<TryEdge>,
		blk: BlockId,
		search_blocks: &java_util::HashSet<BlockKey>,
		// Not Java (PORTING.md 29 H3): built for this run's `searchBlocks` and `getBlocks()`.
		scratch: &ExploreScratch<'_>,
		explored_blocks: &mut JList<BlockId>,
		explored_trys: &mut JList<TryBlockId>,
	) {
		let successors: Vec<BlockId> = BlockNode::get_successors(cx, blk).to_vec();
		for successor in successors {
			// If a separate branch has already explored this block, we don't need to recalculate its exits.
			if list_contains_block(cx, explored_blocks, successor) {
				continue;
			}

			// If this is a bottom splitter, ignore - we only care about non-handler edges.
			if cx.body().blocks[successor].attr_node.contains_a_flag(AFlag::EXC_BOTTOM_SPLITTER) {
				continue;
			}

			explored_blocks.add(successor);

			if cx.body().blocks[successor].attr_node.contains_a_flag(AFlag::LOOP_END) {
				let loops_attr_list = cx.body().blocks[successor]
					.attr_node
					.get_all::<LoopId>(&a_type::LOOP)
					.expect("NPE: successor.get(AType.LOOP) is null");
				let loops: Vec<LoopId> = loops_attr_list.get_ref().get_list().to_vec();
				let mut loop_start_blocks: JList<BlockId> = JList::new();
				for loop_ in loops {
					loop_start_blocks.add(LoopInfo::get_start(cx, loop_));
					let loop_edges: JList<Edge> = LoopInfo::get_exit_edges(cx, loop_);
					for loop_edge in loop_edges.iter() {
						if loop_edge.get_target() == successor {
							loop_start_blocks.add(loop_edge.get_source());
						}
					}
				}
				let includes_all_loop_start =
					list_utils::all_match(loop_start_blocks.iter(), |b| list_contains_block(cx, explored_blocks, *b));
				if !includes_all_loop_start {
					edges.add(TryEdge::new_block_node_block_node_try_edge_type(blk, successor, TryEdgeType::LOOP_EXIT));
					continue;
				}
			}

			// Not Java (PORTING.md 29 H3): one early-exit traversal answers the loop when none of its
			// calls can throw; otherwise Java's loop runs.
			let is_path_to_any_search_block = match scratch.to_search.any_path_exists(cx, successor) {
				Some(any) => any,
				None => {
					let mut is_path_to_any_search_block = false;
					for search_block in search_blocks.iter() {
						if block_utils::is_path_exists_block_node_block_node(cx, successor, search_block.block) {
							is_path_to_any_search_block = true;
							break;
						}
					}
					is_path_to_any_search_block
				}
			};
			if !search_blocks.contains(&BlockKey::of(cx, successor)) && !is_path_to_any_search_block {
				// This block is not contained within this try's block list. This can either be since it is an exit
				// to the try or it is a block which leads to an exit (for example, an exception handler).

				// If this block (successor) leads to an exit, then the "bottom block" of all try blocks and this
				// block will be
				// equal to the bottom block of all try blocks. If this block is an exit, then either:
				// - a path does not exist from all try blocks to this block, thus making the bottom block null.
				// - a path does exist from all try blocks to this block but no more try blocks follow, thus making
				// the bottom block this block.
				let mut all_blocks_with_current: Vec<BlockId> = Vec::with_capacity(Self::get_blocks(cx, this).len() + 1);
				all_blocks_with_current.extend(Self::get_blocks(cx, this).iter().copied());
				all_blocks_with_current.push(successor);
				// Not Java (PORTING.md 29 H3): `scratch.block_reaches[i]` is an `AnyReach` of `getBlocks().get(i)`.
				let bottom_block: Option<BlockId> =
					block_utils::get_bottom_block_list_with_reaches(cx, &all_blocks_with_current, &scratch.block_reaches);

				if !(bottom_block.is_none() || bottom_block == Some(successor)) {
					// This block leads to an exit.
					Self::explore_try_path(cx, this, edges, successor, search_blocks, scratch, explored_blocks, explored_trys);
					continue;
				}

				let empty_path_end_of_successor: BlockId =
					block_utils::follow_empty_path_block_node_boolean_boolean(cx, successor, false, false);

				if cx.body().blocks[empty_path_end_of_successor].attr_node.contains_a_flag(AFlag::EXC_TOP_SPLITTER) {
					// This block is an exit which enters another try catch. In this case, the next try catch is within
					// the same scope. Thus, we will take all of the edges out of that try and add them to the list of
					// edges of this try.
					// Java `Set<TryCatchBlockAttr> nestedTrys = new HashSet<>()`: distinct by `equals`, iterated in
					// Java HashSet order (see `HashOrderKey`).
					let mut nested_trys_items: Vec<TryBlockId> = Vec::new();
					let mut nested_trys: java_util::HashSet<HashOrderKey> = java_util::HashSet::new();
					let all_successors_on_try_body: JList<BlockId> =
						list_utils::filter(BlockNode::get_successors(cx, empty_path_end_of_successor), |potential_try_block| {
							cx.body().blocks[*potential_try_block].attr_node.contains_a_flag(AFlag::TRY_ENTER)
						});
					for &try_body_enter in all_successors_on_try_body.iter() {
						let nested_try: Option<TryBlockId> = cx.body().blocks[try_body_enter]
							.attr_node
							.get::<TryBlockId>(&a_type::TRY_BLOCK)
							.map(|a| *a.get_ref());
						let Some(nested_try) = nested_try else {
							continue;
						};

						// If we have already added a try's edges, skip over it to avoid infinite recursion.
						if list_contains_try(cx, explored_trys, nested_try) {
							continue;
						}

						// Unsure of why these top splitters have to be the same for them to be "nested" trys, but this
						// seems to work (?)
						if Self::get_top_splitter(cx, nested_try) != Self::get_top_splitter(cx, this) {
							continue;
						}

						if !list_contains_try(cx, &nested_trys_items, nested_try) {
							let index = nested_trys_items.len();
							nested_trys_items.push(nested_try);
							nested_trys.add(HashOrderKey {
								hash: Self::hash_code(cx, nested_try),
								index,
							});
						}
					}

					// Only will we attempt to add nested inners if there exists any. If none exist, perform normal
					// handling of the edge.
					if !nested_trys.is_empty() {
						let ordered: Vec<TryBlockId> = nested_trys.iter().map(|k| nested_trys_items[k.index]).collect();
						for nested_try in ordered {
							Self::get_fallthrough_try_edges_list_list_list(cx, nested_try, edges, explored_blocks, explored_trys);
						}
						continue;
					}
				}

				if bottom_block.is_none() {
					// This block is an exit which occurs before all try blocks are logically executed.
					edges.add(TryEdge::new_block_node_block_node_try_edge_type(blk, successor, TryEdgeType::PREMATURE_EXIT));
				} else if bottom_block == Some(successor) {
					// This block is an exit which occurs after all try blocks are logically executed.
					edges.add(TryEdge::new_block_node_block_node_try_edge_type(blk, successor, TryEdgeType::TRUE_FALLTHROUGH));
				} else {
					// All possible cases should have been caught by the above if / else and the preceeding if.
					// If this is hit, any changes made to this algorithm must aptly handle all possible code paths
					// before executing this.
					jthrow!(
						JADX_RUNTIME_EXCEPTION,
						"Unexpected code execution branch taken during try edge resolution: blk={},successor={}",
						BlockNode::to_jstring(cx, blk),
						BlockNode::to_jstring(cx, successor)
					);
				}
			} else {
				Self::explore_try_path(cx, this, edges, successor, search_blocks, scratch, explored_blocks, explored_trys);
			}
		}
	}

	/// Java `public List<ExceptionHandler> getMergedHandlers()`.
	pub fn get_merged_handlers(cx: &Ctx<'_>, this: TryBlockId) -> JList<HandlerId> {
		let has_inner_blocks = !Self::get_inner_try_blocks(cx, this).is_empty();
		let merged_handlers: Vec<HandlerId>;
		if has_inner_blocks {
			// collect handlers from this and all inner blocks
			// (intentionally not using recursive collect for now)
			let mut list: Vec<HandlerId> = Self::get_handlers(cx, this).to_vec();
			for &inner_try_block in Self::get_inner_try_blocks(cx, this).iter() {
				list.extend(Self::get_handlers(cx, inner_try_block).iter().copied());
			}
			merged_handlers = list;
		} else {
			// JAVA: unmodifiable view of the live `handlers` list; callers read it immediately
			merged_handlers = Self::get_handlers(cx, this).to_vec();
		}
		JList::unmodifiable(merged_handlers)
	}

	/// Java `public Map<TryEdge, BlockNode> getEdgeBlockMap()`.
	///
	/// `TryEdge`'s Java `hashCode`/`equals` read `BlockNode.cid` / `ExceptionHandler` through `cx`, so
	/// the map is keyed by `TryEdgeKey` (try_edge_scope_group_map.rs), the PORTING "XKey" for TryEdge.
	// JAVA-NONDET: TryEdge.hashCode includes `TryEdgeType.hashCode()` (enum identity hash), so this
	// map's iteration order (read by TryEdgeScopeGroupMap.populateFromEdges) varies per JVM run.
	pub fn get_edge_block_map(cx: &Ctx<'_>, this: TryBlockId) -> java_util::HashMap<TryEdgeKey, BlockId> {
		let edges: JList<TryEdge> = Self::get_try_edges(cx, this);
		let mut block_map: java_util::HashMap<TryEdgeKey, BlockId> = java_util::HashMap::new();
		for edge in edges.iter() {
			// JAVA: `put` de-duplicates by TryEdge.equals; TryEdgeKey::resolve reuses an equal key.
			let k = TryEdgeKey::resolve(cx, &block_map, edge);
			block_map.insert(k, edge.get_target());
		}
		block_map
	}

	/// Java `public TryEdgeScopeGroupMap getExecutionScopeGroups(MethodNode mth)`.
	pub fn get_execution_scope_groups(cx: &Ctx<'_>, this: TryBlockId, mth: MethodId) -> TryEdgeScopeGroupMap {
		let handler_blocks: java_util::HashMap<TryEdgeKey, BlockId> = Self::get_edge_block_map(cx, this);
		let mut scope_groups = TryEdgeScopeGroupMap::new(mth, this, handler_blocks.len() as i32);
		scope_groups.populate_from_edges(cx, &handler_blocks);

		scope_groups
	}

	/// Java `public Map<BlockNode, List<TryEdge>> getHandlerFallthroughGroups(MethodNode mth,
	/// TryEdgeScopeGroupMap scopeGroups)`.
	pub fn get_handler_fallthrough_groups(
		cx: &Ctx<'_>,
		_this: TryBlockId,
		mth: MethodId,
		scope_groups: &TryEdgeScopeGroupMap,
	) -> java_util::HashMap<Option<BlockId>, Vec<TryEdge>> {
		// JAVA: key is `BlockUtils.getTopBlock(scopeEnds)`, which may be null (PORTING rule 14c:
		// a collection with a Java null key holds `Option<K>`), matching `getScopeEnds` in
		// try_edge_scope_group_map.rs, which keys by `Option<BlockId>`.
		scope_groups.get_scope_ends(cx, mth)
	}

	/// Java `public List<BlockNode> getSearchBlocksFromFallthroughGroups(MethodNode mth,
	/// ExceptionHandler finallyHandler, Map<BlockNode, List<TryEdge>> fallthroughGroups)`.
	/// `mth` is unused in Java.
	pub fn get_search_blocks_from_fallthrough_groups(
		cx: &Ctx<'_>,
		_this: TryBlockId,
		_mth: MethodId,
		finally_handler: HandlerId,
		fallthrough_groups: &java_util::HashMap<Option<BlockId>, Vec<TryEdge>>,
	) -> JList<BlockId> {
		let mut search_blocks: JList<BlockId> = JList::new();
		for (scope_end_block, source_handlers) in fallthrough_groups.iter() {
			let scope_end_block: Option<BlockId> = *scope_end_block;
			let source_handlers: &Vec<TryEdge> = source_handlers;
			let scope_end_block: BlockId =
				scope_end_block.expect("NPE: TryCatchBlockAttr.java:373: scopeEndBlock.getPredecessors()");
			for &scope_end_predecessor in BlockNode::get_predecessors(cx, scope_end_block).iter() {
				// Add all predecessors to the scope end which are connected to some handler's scope start
				let matched_handler_paths: Vec<BlockId> = source_handlers
					.iter()
					.filter(|handler: &&TryEdge| {
						!(handler.is_handler_exit() && handler.get_exception_handler() == finally_handler)
					})
					.map(|handler: &TryEdge| handler.get_target())
					.filter(|&scope_start: &BlockId| {
						block_utils::is_path_exists_block_node_block_node(cx, scope_start, scope_end_predecessor)
					})
					.collect();
				if !matched_handler_paths.is_empty() {
					search_blocks.add(scope_end_predecessor);
				}
			}
		}
		search_blocks
	}

	/// Java `@Override public IJadxAttrType<? extends IJadxAttribute> getAttrType()`.
	pub fn get_attr_type() -> AttrTypeKey {
		*a_type::TRY_BLOCK
	}

	/// Java `@Override public int hashCode()`: `handlers.hashCode() + 31 * blocks.hashCode()`.
	pub fn hash_code(cx: &Ctx<'_>, this: TryBlockId) -> i32 {
		let attr = &cx.body().rare().try_blocks[this];
		let handlers_hash = attr
			.handlers
			.iter()
			.fold(1i32, |h, &e| h.wrapping_mul(31).wrapping_add(ExceptionHandler::hash_code(cx, e)));
		let blocks_hash = attr
			.blocks
			.iter()
			.fold(1i32, |h, &e| h.wrapping_mul(31).wrapping_add(BlockNode::hash_code(cx, e)));
		handlers_hash.wrapping_add(31i32.wrapping_mul(blocks_hash))
	}

	/// Java `@Override public boolean equals(Object obj)`. Callers pass another `TryCatchBlockAttr`.
	pub fn java_equals(cx: &Ctx<'_>, this: TryBlockId, obj: TryBlockId) -> bool {
		if this == obj {
			return true;
		}
		// JAVA: `obj == null || getClass() != obj.getClass()` unreachable — parameter is a TryBlockId
		let a = &cx.body().rare().try_blocks[this];
		let other = &cx.body().rare().try_blocks[obj];
		a.id == other.id
			&& a.handlers.len() == other.handlers.len()
			&& a.handlers.iter().zip(other.handlers.iter()).all(|(&x, &y)| ExceptionHandler::java_equals(cx, x, y))
			&& a.blocks.len() == other.blocks.len()
			&& a.blocks.iter().zip(other.blocks.iter()).all(|(&x, &y)| BlockNode::java_equals(cx, x, y))
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: TryBlockId) -> JStr {
		let attr = &cx.body().rare().try_blocks[this];
		if attr.merged {
			let mut sb = JStrBuilder::new();
			sb.append_str("Merged into ");
			match attr.outer_try_block {
				None => {
					sb.append_str("null");
				}
				Some(outer) => {
					sb.append(&Self::to_jstring(cx, outer));
				}
			}
			return sb.build();
		}
		let mut sb = JStrBuilder::new();
		sb.append_str("TryCatch #");
		sb.append_str(&attr.id.to_string());
		sb.append_str(" {");
		sb.append(&utils::list_to_string_iterable(cx, attr.handlers.iter()));
		sb.append_str(", blocks: (");
		sb.append(&utils::list_to_string_iterable(cx, attr.blocks.iter()));
		sb.append_char(u16::from(b')'));
		if let Some(top_splitter) = attr.top_splitter {
			sb.append_str(", top: ");
			sb.append(&BlockNode::to_jstring(cx, top_splitter));
		}
		if let Some(outer) = attr.outer_try_block {
			sb.append_str(", outer: #");
			sb.append_str(&cx.body().rare().try_blocks[outer].id.to_string());
		}
		if !attr.inner_try_blocks.is_empty() {
			sb.append_str(", inners: ");
			sb.append(&utils::list_to_string_iterable_function(attr.inner_try_blocks.iter(), |inner| {
				let mut s = JStrBuilder::new();
				s.append_char(u16::from(b'#'));
				s.append_str(&cx.body().rare().try_blocks[*inner].id.to_string());
				s.build()
			}));
		}
		sb.append_str(" }");
		sb.build()
	}
}

/// The attribute handle stored under `AType.TRY_BLOCK` is the `TryBlockId`.
impl IJadxAttribute for TryBlockId {
	/// Java `@Override public IJadxAttrType<? extends IJadxAttribute> getAttrType()`.
	fn get_attr_type(&self) -> AttrTypeKey {
		TryCatchBlockAttr::get_attr_type()
	}
}

crate::java_object!(TryBlockId, "jadx.core.dex.trycatch.TryCatchBlockAttr");

impl Attr for TryBlockId {

	fn trace(&self, m: &mut crate::ir::sweep::Marker) {

		#[allow(unused_imports)]

		use crate::ir::sweep::Trace;

		Trace::trace(self, m);

	}
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> JStr {
		TryCatchBlockAttr::to_jstring(cx, *self)
	}
}

/// Java `Object.toString()` on a TryCatchBlockAttr held generically (`"" + obj`, `AttrList`).
impl JavaToString for TryBlockId {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		TryCatchBlockAttr::to_jstring(cx, *self)
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for TryCatchBlockAttr {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.handlers.trace(m);
		self.blocks.trace(m);
		self.outer_try_block.trace(m);
		self.inner_try_blocks.trace(m);
		self.top_splitter.trace(m);
	}
}
