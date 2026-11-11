// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/BlockNode.java

//! Java `public final class BlockNode extends AttrNode implements IBlock, Comparable<BlockNode>`.
//!
//! Body-scope arena object addressed by `BlockId` (TYPES.tsv, equality `java`: `equals`/`hashCode`
//! use `cid`). Instance methods are associated functions taking `cx` and the block's ID. `IBlock`
//! is the ref-enum `BlockRef` (`i_block.rs`), which dispatches to `get_instructions` here; the
//! `IContainer` member `baseString()` is `base_string`.
//!
//! Lists: OWNERSHIP.tsv gives `Vec<..>`, but `lock()` replaces them with `Utils.lockList` results
//! (unmodifiable lists whose mutators throw UOE), and PORTING.md maps `ArrayList` fields to
//! `JList`, so the list fields are `JList<..>`.
//!
//! `cleanSuccessors` aliasing: Java's `cleanSuccessors(this)` may return the `successors` list
//! object itself, so later changes to `successors` are seen through `cleanSuccessors` and `lock()`
//! tests `successorsList == cleanSuccessors`. That alias is kept as the
//! `CleanSuccessors::SameAsSuccessors` state.
//! JAVA: OWNERSHIP.tsv gives `cleanSuccessors` as `Option<Vec<BlockId>>`, which cannot express the
//! alias (BlockNode.java:126,143,158); needs an overrides.tsv row (Rust type `CleanSuccessors`).
//!
//! `doms`: real null (BlockProcessor.java:851 `setDoms(null)`), so the field is `Option<BitSet>`
//! (OWNERSHIP.tsv, resolved question 14b): the setter takes `Option`, `get_doms`/`is_dominator`
//! unwrap with "NPE: BlockNode.doms". DominatorTree.java:120 null-checks `getDoms()`, so
//! `get_doms_nullable` gives the raw nullable value for that site.

use std::cmp::Ordering;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::attr_node::{forward_attribute_node, AttrNode};
use crate::core::dex::attributes::nodes::loop_info::LoopInfo;
use crate::core::utils::block_utils;
use crate::core::utils::empty_bit_set;
use crate::core::utils::exceptions::jadx_runtime_exception::{self, JADX_RUNTIME_EXCEPTION};
use crate::core::utils::insn_utils;
use crate::core::utils::utils::lock_list;
use crate::ir::context::{Ctx, JavaToString, MethodBody};
use crate::ir::{BlockId, InsnId, LoopId};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
// JAVA: needs crate::java::util::BitSet (not yet in shared core; same path as empty_bit_set.rs).
use crate::java::util::BitSet;
use crate::java::thin_vec::ThinVec;
use crate::java::hash::JavaHash;
use crate::java::{JList, JStr, JStrBuilder};
use crate::jthrow;

/// Java field `private List<BlockNode> cleanSuccessors;` with its possible aliasing of
/// `successors` made explicit. The value `cleanSuccessors(this)` computes; `BlockNode` stores it
/// as `clean_set` + `clean_own` (PORTING.md 25 L5: 8 B instead of 16).
enum CleanSuccessors {
	/// Java `null` (default; `updateCleanSuccessors()` not called yet).
	Unset,
	/// Java `cleanSuccessors == successors` (same list object).
	SameAsSuccessors,
	/// A distinct list object (boxed: rare, keeps the enum at 8 B; PORTING.md 23 M2).
	Own(Box<JList<BlockId>>),
}

/// Java `public final class BlockNode extends AttrNode implements IBlock, Comparable<BlockNode>`.
pub struct BlockNode {
	/// Java `extends AttrNode` (embedded base; `IAttributeNode` is forwarded through it).
	pub(crate) attr_node: AttrNode,

	/// Const ID
	cid: i32,

	/// Position in blocks list (easier to use BitSet)
	pos: i32,

	/// Offset in methods bytecode
	start_offset: i32,

	/// Java `private final List<InsnNode> instructions = new ArrayList<>(2);`
	instructions: JList<InsnId>,

	/// Java `private List<BlockNode> predecessors = new ArrayList<>(1);`
	pub(crate) predecessors: JList<BlockId>,
	/// Java `private List<BlockNode> successors = new ArrayList<>(1);`
	successors: JList<BlockId>,
	/// Java `private List<BlockNode> cleanSuccessors;`: the distinct list object of
	/// `CleanSuccessors::Own` (rare, boxed). `None` with `clean_set` is
	/// `CleanSuccessors::SameAsSuccessors`, `None` without it `CleanSuccessors::Unset`.
	clean_own: Option<Box<JList<BlockId>>>,

	/// `cleanSuccessors != null` (see `clean_own`).
	clean_set: bool,
	// The dominance fields (`doms`, `domFrontier`, `postDoms`, `idom`, `iPostDom`, `dominatesOn`)
	// are in `MethodBody.block_dom` (`BlockDom`, PORTING.md §35 R3).
}

// Layout check (PORTING.md 23 M2, 25 L5, 26 B7, §35 R3): boxed rare `cleanSuccessors` list, 24 B
// `JList`s (26 B6), dominance fields in `BlockDom` (184 -> 112 B).
const _: () = assert!(std::mem::size_of::<BlockNode>() == 112);

/// Not Java (PORTING.md §35 R3): the dominance fields of one `BlockNode`, stored beside the block
/// in `MethodBody.block_dom` (same index as the `BlockId`). Only passes read them; when a class is
/// parked after all of its passes (`Unit::release_parked_analysis`), the table is freed and marked
/// released, and a later read panics with "released dominance: " (`java_try` re-raises it).
pub struct BlockDom {
	/// All dominators, excluding self
	doms: Option<BitSet>,

	/// Dominance frontier
	dom_frontier: Option<BitSet>,

	/// Post dominators, excluding self. `None` is a value of the `EmptyBitSet` kind (the initial
	/// `EmptyBitSet.EMPTY`, and what `PostDominatorTree` stores for most blocks); boxed because
	/// most blocks keep it (PORTING.md 25 L5).
	post_doms: Option<Box<BitSet>>,

	/// Immediate dominator (`NO_BLOCK` = null).
	idom: u32,

	/// Immediate post dominator (`NO_BLOCK` = null).
	i_post_dom: u32,

	/// Blocks on which dominates this block
	dominates_on: JList<BlockId>,
}

const _: () = assert!(std::mem::size_of::<BlockDom>() == 72);

/// Not Java (PORTING.md §35 R3): `MethodBody.block_dom`, one `BlockDom` per block. A `ThinVec`
/// (8 B in `MethodBody`); `ThinVec::released()` marks a released table.
#[derive(Default)]
pub struct BlockDoms(ThinVec<BlockDom>);

impl BlockDoms {
	#[inline]
	fn get(&self, b: BlockId) -> &BlockDom {
		if self.0.is_released() {
			released_dom_read();
		}
		&self.0[b.0 as usize]
	}

	#[inline]
	fn get_mut(&mut self, b: BlockId) -> &mut BlockDom {
		if self.0.is_released() {
			released_dom_read();
		}
		&mut self.0[b.0 as usize]
	}

	/// Free the table of a parked body and mark it released.
	pub fn release(&mut self) {
		self.0 = ThinVec::released();
	}

	/// Give back the doubling slack (PORTING.md 23 M1); contents unchanged.
	pub fn shrink_exact(&mut self) {
		self.0.shrink_exact();
	}

	/// The block IDs the table holds (sweep tracing; blocks are never swept).
	pub fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		for d in self.0.iter() {
			d.trace(m);
		}
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (blocks are never swept).
impl crate::ir::sweep::Trace for BlockDom {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		opt_block(self.idom).trace(m);
		opt_block(self.i_post_dom).trace(m);
		self.dominates_on.trace(m);
	}
}

/// A read or write of a released `BlockDoms` (PORTING.md §35 R3).
#[cold]
#[inline(never)]
fn released_dom_read() -> ! {
	panic!("released dominance: dominance data of a parked body was used after its class was parked (PORTING.md §35 R3)");
}

/// Null `idom` / `iPostDom` (block IDs are arena indices, far below `u32::MAX`).
const NO_BLOCK: u32 = u32::MAX;

#[inline]
fn opt_block(raw: u32) -> Option<BlockId> {
	if raw == NO_BLOCK {
		None
	} else {
		Some(BlockId(raw))
	}
}

#[inline]
fn raw_block(block: Option<BlockId>) -> u32 {
	match block {
		Some(b) => {
			debug_assert!(b.0 != NO_BLOCK);
			b.0
		}
		None => NO_BLOCK,
	}
}

/// The `EmptyBitSet`-kind value `get_post_doms` returns for `post_doms == None` (Java's shared
/// `EmptyBitSet.EMPTY`; read-only through `&BitSet`).
static EMPTY_POST_DOMS: std::sync::LazyLock<BitSet> = std::sync::LazyLock::new(empty_bit_set::empty);

impl BlockNode {
	/// Java `public BlockNode(int cid, int pos, int offset)` (field initializers first, as Java's
	/// implicit `super()` + initializers run before the constructor body).
	pub fn new(cx: &mut Ctx<'_>, cid: i32, pos: i32, offset: i32) -> BlockId {
		let id = cx.body_mut().blocks.alloc(BlockNode {
			attr_node: AttrNode::new(),
			cid,
			pos,
			start_offset: offset,
			instructions: JList::with_capacity(2),
			predecessors: JList::with_capacity(1),
			successors: JList::with_capacity(1),
			clean_own: None,
			clean_set: false,
		});
		{
			let dom = &mut cx.body_mut().block_dom.0;
			if dom.is_released() {
				released_dom_read();
			}
			debug_assert_eq!(dom.len(), id.0 as usize, "BlockDom index != BlockId");
			dom.push(BlockDom {
				doms: Some(empty_bit_set::empty()),
				dom_frontier: None,
				post_doms: None,
				idom: NO_BLOCK,
				i_post_dom: NO_BLOCK,
				// Java `new ArrayList<>(3)`; capacity is not observable, so it starts inline
				// and moves to the heap at a third element (§35 R1).
				dominates_on: JList::new(),
			});
		}
		// JAVA: `impl JavaHash for BlockId` hashes by arena index, which must equal `cid`
		// (`mth.getNextBlockCId()`, counted in creation order and reset with the body arena).
		// Only DotGraphUtils' debug-only `new BlockNode(0, 0, 0)` breaks this.
		debug_assert!(id.0 as i32 == cid || cid == 0, "BlockNode cid {} != arena index {}", cid, id.0);
		id
	}

	/// Node-level reads for loops that borrow the block arena once (`&cx.body().blocks`) instead
	/// of looking the body up per access (PORTING.md 24g C7). Same values as `get_pos`,
	/// `get_successors`, `get_clean_successors` and `is_dominator`.
	#[inline]
	pub(crate) fn pos_of(&self) -> i32 {
		self.pos
	}

	#[inline]
	pub(crate) fn successors_of(&self) -> &[BlockId] {
		&self.successors
	}

	#[inline]
	pub(crate) fn clean_successors_of(&self) -> &[BlockId] {
		match &self.clean_own {
			Some(list) => &list[..],
			None if self.clean_set => &self.successors,
			None => panic!("NPE: BlockNode.java:108: cleanSuccessors"),
		}
	}

	/// `cleanSuccessors`, or `None` while it is null (where `clean_successors_of` throws the
	/// NPE). For `block_utils::CleanReach` (PORTING.md 29 H1), which must not throw where the
	/// Java DFS it stands in for would not.
	#[inline]
	pub(crate) fn try_clean_successors_of(&self) -> Option<&[BlockId]> {
		match &self.clean_own {
			Some(list) => Some(&list[..]),
			None if self.clean_set => Some(&self.successors),
			None => None,
		}
	}

	/// Store `cleanSuccessors`.
	fn set_clean_successors(&mut self, clean: CleanSuccessors) {
		let (set, own) = match clean {
			CleanSuccessors::Unset => (false, None),
			CleanSuccessors::SameAsSuccessors => (true, None),
			CleanSuccessors::Own(list) => (true, Some(list)),
		};
		self.clean_set = set;
		self.clean_own = own;
	}

	/// Take `cleanSuccessors` out, leaving it null.
	fn take_clean_successors(&mut self) -> CleanSuccessors {
		let set = std::mem::replace(&mut self.clean_set, false);
		match self.clean_own.take() {
			Some(list) => CleanSuccessors::Own(list),
			None if set => CleanSuccessors::SameAsSuccessors,
			None => CleanSuccessors::Unset,
		}
	}


	/// Java `public int getCId()`.
	pub fn get_c_id(cx: &Ctx<'_>, this: BlockId) -> i32 {
		cx.body().blocks[this].cid
	}

	/// PORTING.md 31 b) C3: `getCId()` read from a body the caller borrowed once for its loop
	/// (`cx.body()`), instead of resolving the body again per call.
	#[inline]
	pub fn c_id_in(body: &MethodBody, this: BlockId) -> i32 {
		body.blocks[this].cid
	}

	/// PORTING.md 31 b) C3: `getCleanSuccessors()` (`clean`) or `getSuccessors()` read from a body
	/// the caller borrowed once (`cx.body()`).
	#[inline]
	pub fn successors_in(body: &MethodBody, this: BlockId, clean: bool) -> &[BlockId] {
		let b = &body.blocks[this];
		if clean { b.clean_successors_of() } else { &b.successors }
	}

	/// Java package-private `void setPos(int id)`.
	pub(crate) fn set_pos(cx: &mut Ctx<'_>, this: BlockId, id: i32) {
		cx.body_mut().blocks[this].pos = id;
	}

	/// Deprecated. Use `get_pos`.
	// JAVA: @Deprecated
	#[inline]
	pub fn get_id(cx: &Ctx<'_>, this: BlockId) -> i32 {
		cx.body().blocks[this].pos
	}

	/// Java `public int getPos()`.
	#[inline]
	pub fn get_pos(cx: &Ctx<'_>, this: BlockId) -> i32 {
		cx.body().blocks[this].pos
	}

	/// Java `public List<BlockNode> getPredecessors()` (live list).
	#[inline]
	pub fn get_predecessors<'a>(cx: &'a Ctx<'_>, this: BlockId) -> &'a [BlockId] {
		&cx.body().blocks[this].predecessors
	}

	/// `_mut` twin of `getPredecessors()`: Java callers mutate the returned list.
	pub fn get_predecessors_mut<'a>(cx: &'a mut Ctx<'_>, this: BlockId) -> &'a mut JList<BlockId> {
		&mut cx.body_mut().blocks[this].predecessors
	}

	/// Java `public List<BlockNode> getSuccessors()` (live list).
	#[inline]
	pub fn get_successors<'a>(cx: &'a Ctx<'_>, this: BlockId) -> &'a [BlockId] {
		&cx.body().blocks[this].successors
	}

	/// `_mut` twin of `getSuccessors()`: Java callers mutate the returned list. When
	/// `cleanSuccessors` aliases `successors`, the change is seen through both (as in Java).
	pub fn get_successors_mut<'a>(cx: &'a mut Ctx<'_>, this: BlockId) -> &'a mut JList<BlockId> {
		&mut cx.body_mut().blocks[this].successors
	}

	/// Java `public List<BlockNode> getCleanSuccessors()`. Java returns `null` before
	/// `updateCleanSuccessors()`; every Java caller dereferences the result, so the unset state
	/// is a NullPointerException here.
	#[inline]
	pub fn get_clean_successors<'a>(cx: &'a Ctx<'_>, this: BlockId) -> &'a [BlockId] {
		cx.body().blocks[this].clean_successors_of()
	}

	/// Java `public void updateCleanSuccessors()`.
	pub fn update_clean_successors(cx: &mut Ctx<'_>, this: BlockId) {
		let clean = Self::clean_successors(cx, this);
		cx.body_mut().blocks[this].set_clean_successors(clean);
	}
}

/// Java `public static void updateBlockPositions(List<BlockNode> blocks)`. Callers holding
/// `mth.getBasicBlocks()` from the same `cx` copy it first (`setPos` does not change the list).
pub fn update_block_positions(cx: &mut Ctx<'_>, blocks: &[BlockId]) {
	let count = blocks.len();
	for i in 0..count {
		BlockNode::set_pos(cx, blocks[i], i as i32);
	}
}

impl BlockNode {
	/// Java `public void lock()`.
	pub fn lock(cx: &mut Ctx<'_>, this: BlockId) {
		let result = java_try(|| {
			let node = &mut cx.body_mut().blocks[this];
			let successors_list = std::mem::take(&mut node.successors);
			node.successors = lock_list(successors_list);
			// Java: cleanSuccessors = successorsList == cleanSuccessors ? this.successors
			//         : lockList(cleanSuccessors);
			let clean = match node.take_clean_successors() {
				CleanSuccessors::SameAsSuccessors => CleanSuccessors::SameAsSuccessors,
				CleanSuccessors::Own(list) => CleanSuccessors::Own(Box::new(lock_list(*list))),
				// Java `lockList(null)`: NPE on `list.isEmpty()`; `cleanSuccessors` stays null.
				CleanSuccessors::Unset => panic!("NPE: Utils.lockList(null)"),
			};
			node.set_clean_successors(clean);
			let predecessors = std::mem::take(&mut node.predecessors);
			node.predecessors = lock_list(predecessors);
			let dom = cx.body_mut().block_dom.get_mut(this);
			let dominates_on = std::mem::take(&mut dom.dominates_on);
			dom.dominates_on = lock_list(dominates_on);
			if cx.body().block_dom.get(this).dom_frontier.is_none() {
				jthrow!(JADX_RUNTIME_EXCEPTION, "Dominance frontier not set for block: {}", Self::to_jstring(cx, this));
			}
			Ok(())
		});
		match result {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let msg = JStr::from("Failed to lock block: ").concat(&Self::to_jstring(cx, this));
				throw(jadx_runtime_exception::new_string_throwable(Some(msg), Some(e)));
			}
			// Not an `Exception`: propagates (lock() declares no checked exceptions).
			Err(e) => throw(e),
		}
	}

	/// Return all successor which are not exception handler or followed by loop back edge
	fn clean_successors(cx: &Ctx<'_>, block: BlockId) -> CleanSuccessors {
		let suc_list = Self::get_successors(cx, block);
		if suc_list.is_empty() {
			return CleanSuccessors::SameAsSuccessors;
		}
		let mut to_remove: JList<BlockId> = JList::with_capacity(suc_list.len());
		for &b in suc_list {
			if block_utils::is_exception_handler_path(cx, b) {
				to_remove.add(b);
			}
		}
		let attr_node = &cx.body().blocks[block].attr_node;
		if attr_node.contains_a_flag(AFlag::LOOP_END) {
			// Java `getAll` returns an empty list when the attribute is absent.
			let loops: Vec<LoopId> = match attr_node.get_all::<LoopId>(&a_type::LOOP) {
				Some(attr) => attr.get_ref().get_list().to_vec(),
				None => Vec::new(),
			};
			for loop_ in loops {
				to_remove.add(LoopInfo::get_start(cx, loop_));
			}
		}
		if to_remove.is_empty() {
			return CleanSuccessors::SameAsSuccessors;
		}
		let mut result: JList<BlockId> = JList::from_slice(Self::get_successors(cx, block));
		// Java `result.removeAll(toRemove)`: removes every element `e` with `toRemove.contains(e)`
		// (`BlockNode.equals`, by `cid`).
		let blocks = &cx.body().blocks;
		result.remove_if(|&e| to_remove.iter().any(|&r| e == r || blocks[e].cid == blocks[r].cid));
		CleanSuccessors::Own(Box::new(result))
	}

	/// Java `@Override public List<InsnNode> getInstructions()` (`IBlock`; live list).
	#[inline]
	pub fn get_instructions<'a>(cx: &'a Ctx<'_>, this: BlockId) -> &'a [InsnId] {
		&cx.body().blocks[this].instructions
	}

	/// `_mut` twin of `getInstructions()`: Java callers mutate the returned list.
	pub fn get_instructions_mut<'a>(cx: &'a mut Ctx<'_>, this: BlockId) -> &'a mut JList<InsnId> {
		&mut cx.body_mut().blocks[this].instructions
	}

	/// Java `public int getStartOffset()`.
	pub fn get_start_offset(cx: &Ctx<'_>, this: BlockId) -> i32 {
		cx.body().blocks[this].start_offset
	}

	/// Check if 'block' dominated on this node
	#[inline]
	pub fn is_dominator(cx: &Ctx<'_>, this: BlockId, block: BlockId) -> bool {
		let body = cx.body();
		let pos = body.blocks[block].pos;
		body.block_dom.get(this).doms.as_ref().expect("NPE: BlockNode.doms").get_int(pos)
	}

	/// `this.isDominator(block)` where `block.getPos() == block_pos`.
	#[inline]
	pub(crate) fn is_dominator_pos(cx: &Ctx<'_>, this: BlockId, block_pos: i32) -> bool {
		cx.body().block_dom.get(this).doms.as_ref().expect("NPE: BlockNode.doms").get_int(block_pos)
	}

	/// Dominators of this node (exclude itself)
	pub fn get_doms<'a>(cx: &'a Ctx<'_>, this: BlockId) -> &'a BitSet {
		cx.body().block_dom.get(this).doms.as_ref().expect("NPE: BlockNode.doms")
	}

	/// Java `getDoms()` for the caller that null-checks it (DominatorTree.java:120).
	pub fn get_doms_nullable<'a>(cx: &'a Ctx<'_>, this: BlockId) -> Option<&'a BitSet> {
		cx.body().block_dom.get(this).doms.as_ref()
	}

	/// Java `public void setDoms(BitSet doms)`.
	pub fn set_doms(cx: &mut Ctx<'_>, this: BlockId, doms: Option<BitSet>) {
		cx.body_mut().block_dom.get_mut(this).doms = doms;
	}

	/// Java `public BitSet getPostDoms()`.
	pub fn get_post_doms<'a>(cx: &'a Ctx<'_>, this: BlockId) -> &'a BitSet {
		match &cx.body().block_dom.get(this).post_doms {
			Some(bs) => bs,
			None => &EMPTY_POST_DOMS,
		}
	}

	/// Java `public void setPostDoms(BitSet postDoms)`. A value of the `EmptyBitSet` kind is
	/// stored as `None`: every such value is equal and no caller mutates `postDoms` in place
	/// (`get_post_doms` is read-only), so it reads back the same.
	pub fn set_post_doms(cx: &mut Ctx<'_>, this: BlockId, post_doms: BitSet) {
		cx.body_mut().block_dom.get_mut(this).post_doms = if post_doms.is_empty_kind() { None } else { Some(Box::new(post_doms)) };
	}

	/// Java `public BitSet getDomFrontier()` (`null` until set).
	pub fn get_dom_frontier<'a>(cx: &'a Ctx<'_>, this: BlockId) -> Option<&'a BitSet> {
		cx.body().block_dom.get(this).dom_frontier.as_ref()
	}

	/// `_mut` twin of `getDomFrontier()`: Java callers mutate the returned BitSet
	/// (DominatorTree.java:159-164 `addToDF`).
	pub fn get_dom_frontier_mut<'a>(cx: &'a mut Ctx<'_>, this: BlockId) -> Option<&'a mut BitSet> {
		cx.body_mut().block_dom.get_mut(this).dom_frontier.as_mut()
	}

	/// Java `public void setDomFrontier(BitSet domFrontier)`.
	pub fn set_dom_frontier(cx: &mut Ctx<'_>, this: BlockId, dom_frontier: Option<BitSet>) {
		cx.body_mut().block_dom.get_mut(this).dom_frontier = dom_frontier;
	}

	/// Immediate dominator
	pub fn get_i_dom(cx: &Ctx<'_>, this: BlockId) -> Option<BlockId> {
		opt_block(cx.body().block_dom.get(this).idom)
	}

	/// Java `public void setIDom(BlockNode idom)`.
	pub fn set_i_dom(cx: &mut Ctx<'_>, this: BlockId, idom: Option<BlockId>) {
		cx.body_mut().block_dom.get_mut(this).idom = raw_block(idom);
	}

	/// Java `public BlockNode getIPostDom()`.
	pub fn get_i_post_dom(cx: &Ctx<'_>, this: BlockId) -> Option<BlockId> {
		opt_block(cx.body().block_dom.get(this).i_post_dom)
	}

	/// Java `public void setIPostDom(BlockNode iPostDom)`.
	pub fn set_i_post_dom(cx: &mut Ctx<'_>, this: BlockId, i_post_dom: Option<BlockId>) {
		cx.body_mut().block_dom.get_mut(this).i_post_dom = raw_block(i_post_dom);
	}

	/// Java `public List<BlockNode> getDominatesOn()` (live list).
	pub fn get_dominates_on<'a>(cx: &'a Ctx<'_>, this: BlockId) -> &'a [BlockId] {
		&cx.body().block_dom.get(this).dominates_on
	}

	/// `_mut` twin of `getDominatesOn()`: Java callers mutate the returned list
	/// (BlockProcessor.java:854 `clear()`); after `lock()` the list is unmodifiable.
	pub fn get_dominates_on_mut<'a>(cx: &'a mut Ctx<'_>, this: BlockId) -> &'a mut JList<BlockId> {
		&mut cx.body_mut().block_dom.get_mut(this).dominates_on
	}

	/// Java `public void addDominatesOn(BlockNode block)`.
	pub fn add_dominates_on(cx: &mut Ctx<'_>, this: BlockId, block: BlockId) {
		cx.body_mut().block_dom.get_mut(this).dominates_on.add(block);
	}

	/// Java `public boolean isSynthetic()`.
	pub fn is_synthetic(cx: &Ctx<'_>, this: BlockId) -> bool {
		cx.body().blocks[this].attr_node.contains_a_flag(AFlag::SYNTHETIC)
	}

	/// Java `public boolean isReturnBlock()`.
	pub fn is_return_block(cx: &Ctx<'_>, this: BlockId) -> bool {
		cx.body().blocks[this].attr_node.contains_a_flag(AFlag::RETURN)
	}

	/// Java `public boolean isMthExitBlock()`.
	pub fn is_mth_exit_block(cx: &Ctx<'_>, this: BlockId) -> bool {
		cx.body().blocks[this].attr_node.contains_a_flag(AFlag::MTH_EXIT_BLOCK)
	}

	/// Java `public boolean isEmpty()`.
	pub fn is_empty(cx: &Ctx<'_>, this: BlockId) -> bool {
		cx.body().blocks[this].instructions.is_empty()
	}

	/// Java `@Override public int hashCode()`.
	pub fn hash_code(cx: &Ctx<'_>, this: BlockId) -> i32 {
		cx.body().blocks[this].cid
	}

	/// Java `@Override public boolean equals(Object obj)`. Callers pass another `BlockNode`
	/// (resolved question 4), so the `instanceof` check always holds.
	pub fn java_equals(cx: &Ctx<'_>, this: BlockId, obj: BlockId) -> bool {
		if this == obj {
			return true;
		}
		// JAVA: `!(obj instanceof BlockNode)` unreachable — parameter is a BlockId.
		let other = obj;
		let blocks = &cx.body().blocks;
		blocks[this].cid == blocks[other].cid
	}

	/// Java `@Override public int compareTo(@NotNull BlockNode o)` (`Integer.compare(cid, o.cid)`).
	pub fn compare_to(cx: &Ctx<'_>, this: BlockId, o: BlockId) -> Ordering {
		let blocks = &cx.body().blocks;
		blocks[this].cid.cmp(&blocks[o].cid)
	}

	/// Java `@Override public String baseString()` (`IContainer`).
	pub fn base_string(cx: &Ctx<'_>, this: BlockId) -> JStr {
		JStr::from(cx.body().blocks[this].cid.to_string())
	}

	/// Java `@Override public String toString()`: `"B:" + cid + ':' + formatOffset(startOffset)`.
	pub fn to_jstring(cx: &Ctx<'_>, this: BlockId) -> JStr {
		let node = &cx.body().blocks[this];
		let mut sb = JStrBuilder::new();
		sb.append_str("B:");
		sb.append_str(&node.cid.to_string());
		sb.append_char(u16::from(b':'));
		sb.append(&insn_utils::format_offset(node.start_offset));
		sb.build()
	}
}

/// `HashSet<BlockNode>` / `HashMap<BlockNode, _>` key: `BlockNode.equals`/`hashCode` read only the
/// final `cid`, so the key is stable while keyed.
#[derive(Clone, Copy)]
pub struct BlockKey {
	pub cid: i32,
	pub block: BlockId,
}

impl BlockKey {
	pub fn of(cx: &Ctx<'_>, block: BlockId) -> BlockKey {
		BlockKey {
			cid: BlockNode::hash_code(cx, block),
			block,
		}
	}
}

impl PartialEq for BlockKey {
	fn eq(&self, other: &BlockKey) -> bool {
		self.cid == other.cid
	}
}

impl Eq for BlockKey {}

impl JavaHash for BlockKey {
	fn java_hash(&self) -> i32 {
		self.cid
	}
}

/// Java `BlockNode.hashCode() { return cid; }`. `cid` comes from `MethodNode.getNextBlockCId()`
/// (`blocksMaxCId++`, starts at 0, reset in `unload`) and BlockSplitter is the only real creator,
/// so the body-arena index equals `cid` (checked in `BlockNode::new`; only DotGraphUtils'
/// debug-only `BlockNode(0, 0, 0)` differs). Lets `java::util::HashSet<BlockId>` (OWNERSHIP.tsv:
/// IfInfo.skipBlocks, LoopInfo.loopBlocks, RegionStack.State.exits, ...) iterate in Java order.
impl JavaHash for BlockId {
	fn java_hash(&self) -> i32 {
		self.0 as i32
	}
}

/// Java `Object.toString()` on a BlockNode held generically (`"" + obj`).
impl JavaToString for BlockId {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		BlockNode::to_jstring(cx, *self)
	}
}

// BlockNode extends AttrNode, so it inherits AttrNode's IAttributeNode implementation.
forward_attribute_node!(BlockNode, attr_node);

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for BlockNode {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.attr_node.trace(m);
		self.instructions.trace(m);
		// Block references: blocks are never swept.
		self.predecessors.trace(m);
		self.successors.trace(m);
	}
}

#[cfg(test)]
mod r3_tests {
	use super::{BlockDom, BlockDoms, NO_BLOCK};
	use crate::ir::ids::BlockId;
	use crate::java::JList;

	#[test]
	fn r3_released_dominance_fails_the_run() {
		let mut d = BlockDoms::default();
		d.0.push(BlockDom {
			doms: None,
			dom_frontier: None,
			post_doms: None,
			idom: NO_BLOCK,
			i_post_dom: 7,
			dominates_on: JList::new(),
		});
		assert_eq!(d.get(BlockId(0)).i_post_dom, 7);
		d.shrink_exact();
		d.release();
		let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
			let _ = crate::java::exceptions::java_try(|| {
				let _ = d.get(BlockId(0)).idom;
				Ok(())
			});
		}));
		let p = r.expect_err("read of released dominance must not be caught by java_try");
		let msg = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
		assert!(msg.starts_with("released dominance: "), "{msg}");
	}
}
