// Ported from jadx-core/src/main/java/jadx/core/utils/BlockUtils.java

//! Java `public class BlockUtils` (static helpers only; private constructor not ported).
//!
//! Conventions used in this file (PORTING.md v2.2):
//! - `BlockNode` / `InsnNode` / `InsnArg` / `IfCondition` / `Compare` are body-scope arena objects
//!   (`BlockId`, `InsnId`, `ArgId`, `CondId`, `CompareId`); `IBlock` is the `BlockRef` ref-enum.
//!   Every function takes `cx` first; `MethodNode mth` parameters stay as `mth: MethodId`.
//! - Java `==` on blocks/insns is ID equality. Java `List<BlockNode>.contains(b)` uses
//!   `BlockNode.equals` (cid) → `list_contains_block` (`BlockNode::java_equals`).
//! - `Set<BlockNode>` in public signatures is `java_util::HashSet<BlockId>` (OWNERSHIP.tsv
//!   convention, e.g. `LoopInfo.loopBlocks`). Its iteration order matches Java's only if
//!   `JavaHash for BlockId` returns `cid` (`BlockNode.hashCode()`); implemented in block_node.rs.
//!   Local sets whose order picks a result (`getBottomCommonPredecessor`, `getTopCommonSuccessor`)
//!   are keyed by `block_node::BlockKey` (hash = cid) instead.
//!
//! guide_gaps:
//! - `java.util.BitSet` is missing from `crate::java` (same gap as `empty_bit_set.rs`); the
//!   `BitSet` method names used here (`new_int`, `set_int`, `set_int_int`, `clear_int`, `get_int`,
//!   `next_set_bit`, `or`, `and`, `and_not`, `cardinality`, `clear`, ...) follow OVERLOADS-style
//!   snake_case of the JDK API and must be reconciled in phase 4.
//! - `HashSet<BlockId>` (`getAllPathsBlocks`, `followEmptyUpPathWithinSet`'s `traversedBlocks`,
//!   `Set<BlockNode>` params) relies on `JavaHash for BlockId` = `cid` (block_node.rs) for Java
//!   iteration order (`LoopRegionMaker.java:167` iterates `getAllPathsBlocks` into the region body).
//! - `Consumer<BlockNode>` / `Predicate<BlockNode>` callbacks receive `&Ctx` (read-only callers);
//!   `visitPredecessorsUntil` receives `&mut Ctx` because `ResolveJavaJSR.resolveForRetBlock`
//!   mutates the body inside its predicate.

use std::collections::VecDeque;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::attributes::nodes::loop_info::LoopInfo;
use crate::core::dex::attributes::nodes::phi_list_attr::PhiListAttr;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::mods::ternary_insn::TernaryInsn;
use crate::core::dex::nodes::block_node::{BlockKey, BlockNode};
use crate::core::dex::nodes::edge::Edge;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::regions::conditions::compare::Compare;
use crate::core::dex::regions::conditions::if_condition::IfCondition;
use crate::core::dex::trycatch::catch_attr::CatchAttr;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::trycatch::try_catch_block_attr::TryCatchBlockAttr;
use crate::core::utils::blocks::block_set::BlockSet;
use crate::core::utils::blocks::dfs_iteration::DFSIteration;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::insn_remover;
use crate::core::utils::insn_utils;
use crate::core::utils::list_utils;
use crate::core::utils::utils;
use crate::ir::context::{Ctx, MethodBody};
use crate::ir::{AttrRef, ArgId, BlockId, CondId, HandlerId, InsnId, LoopId, MethodId};
use crate::java::exceptions::{throw, ILLEGAL_ARGUMENT_EXCEPTION};
use crate::java::util::{BitSet, HashSet, LinkedHashSet};
use crate::java::{JList, JStr, JStrBuilder, JavaThrowable};

/// `Function<BlockNode, List<BlockNode>>` as `DFSIteration` takes it (borrowed live list).
use crate::core::utils::blocks::dfs_iteration::NextFunc;

// ---- private helpers (no Java counterpart; shared spellings of JDK behavior) ----

/// Index walk over a live arena list for a loop whose body takes `&mut Ctx` but never changes
/// the list (PORTING.md 24f C1, replacing a `to_vec()` snapshot taken only to release the
/// borrow). The caller passes the live slice on every step (`while let Some(x) =
/// w.next(list(cx))`), so the element is re-read each time; because the list is not modified,
/// this visits exactly what the snapshot (and Java's for-each) visits. Debug builds assert the
/// length never changes during the walk (a change would be a Java
/// `ConcurrentModificationException` path, which must keep its snapshot instead). A loop that
/// changes the list only right before `break`/`return` may use it too: it never reads again.
pub struct LiveWalk {
	i: usize,
	len: usize,
}

impl LiveWalk {
	#[inline]
	pub fn new() -> LiveWalk {
		LiveWalk { i: 0, len: 0 }
	}

	#[inline]
	pub fn next<T: Copy>(&mut self, live: &[T]) -> Option<T> {
		if self.i == 0 {
			self.len = live.len();
		} else {
			debug_assert_eq!(live.len(), self.len, "list changed during a read-only walk");
		}
		let r = live.get(self.i).copied();
		self.i += 1;
		r
	}
}

impl Default for LiveWalk {
	fn default() -> LiveWalk {
		LiveWalk::new()
	}
}

/// `mth.getBasicBlocks()` (null → NPE, as Java would on unloaded methods).
fn basic_blocks<'a>(cx: &'a Ctx<'_>, mth: MethodId) -> &'a [BlockId] {
	MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()")
}

/// `mth.getExitBlock()` dereferenced (null → NPE).
fn exit_block(cx: &Ctx<'_>, mth: MethodId) -> BlockId {
	MethodNode::get_exit_block(cx, mth).expect("NPE: mth.getExitBlock()")
}

/// `mth.getEnterBlock()` dereferenced (null → NPE).
fn enter_block(cx: &Ctx<'_>, mth: MethodId) -> BlockId {
	MethodNode::get_enter_block(cx, mth).expect("NPE: mth.getEnterBlock()")
}

/// `List<BlockNode>.contains(o)` → `o.equals(e)` for each element (`ArrayList.indexOf`).
fn list_contains_block(cx: &Ctx<'_>, list: &[BlockId], o: BlockId) -> bool {
	list.iter().any(|&e| BlockNode::java_equals(cx, o, e))
}

/// PORTING.md 31 b) C4: per-call scratch set of block `cid`s. `BlockNode.equals` is `cid`
/// equality, so `list.contains(b)` over a list of blocks equals membership of `b`'s cid in the set
/// of the list's cids, when the set is kept in step with the list. A local of one call (dropped
/// when it returns), not stored anywhere.
pub(crate) struct BlockCidSet {
	bits: Vec<u64>,
	/// cids below zero (not produced by `getNextBlockCId`, kept exact anyway)
	negative: Vec<i32>,
}

impl BlockCidSet {
	pub(crate) fn new() -> BlockCidSet {
		BlockCidSet { bits: Vec::new(), negative: Vec::new() }
	}

	pub(crate) fn of(body: &MethodBody, blocks: &[BlockId]) -> BlockCidSet {
		let mut set = BlockCidSet::new();
		for &b in blocks {
			set.insert(BlockNode::c_id_in(body, b));
		}
		set
	}

	#[inline]
	pub(crate) fn contains(&self, cid: i32) -> bool {
		if cid < 0 {
			return self.negative.contains(&cid);
		}
		let c = cid as usize;
		self.bits.get(c >> 6).is_some_and(|w| w & (1u64 << (c & 63)) != 0)
	}

	#[inline]
	pub(crate) fn insert(&mut self, cid: i32) {
		if cid < 0 {
			if !self.negative.contains(&cid) {
				self.negative.push(cid);
			}
			return;
		}
		let c = cid as usize;
		if c >> 6 >= self.bits.len() {
			self.bits.resize((c >> 6) + 1, 0);
		}
		self.bits[c >> 6] |= 1u64 << (c & 63);
	}

	pub(crate) fn clear(&mut self) {
		self.bits.clear();
		self.negative.clear();
	}
}

/// `AbstractCollection.toString()` of a block collection: `"[" + e1 + ", " + e2 + "]"`.
fn blocks_to_jstring(cx: &Ctx<'_>, blocks: &[BlockId]) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_char(b'[' as u16);
	for (i, &b) in blocks.iter().enumerate() {
		if i != 0 {
			sb.append_str(", ");
		}
		sb.append(&BlockNode::to_jstring(cx, b));
	}
	sb.append_char(b']' as u16);
	sb.build()
}

/// `new HashSet<>(Collection c)`: JDK 25 sizes it as `HashMap.newHashMap(Math.max(c.size(), 12))`
/// (initial capacity `ceil(max(n, 12) / 0.75)`), then `addAll` in collection order (capacity
/// affects Java's iteration order). Keyed by `BlockKey` (`BlockNode.hashCode()` == `cid`), so
/// `retainAll` and iteration follow Java's hash order.
fn hash_set_from(cx: &Ctx<'_>, blocks: &[BlockId]) -> HashSet<BlockKey> {
	let cap = ((std::cmp::max(blocks.len(), 12) as f64) / 0.75f64).ceil() as usize;
	let mut set = HashSet::with_capacity(cap);
	for &b in blocks {
		set.add(BlockKey::of(cx, b));
	}
	set
}

/// `new ArrayList<>(Set)`: elements in the set's (cid-hash) iteration order.
fn set_to_list(set: &HashSet<BlockKey>) -> JList<BlockId> {
	let mut list = JList::with_capacity(set.len());
	for k in set.iter() {
		list.add(k.block);
	}
	list
}

fn successors_func() -> NextFunc {
	BlockNode::get_successors
}

fn clean_successors_func() -> NextFunc {
	BlockNode::get_clean_successors
}

fn predecessors_func() -> NextFunc {
	BlockNode::get_predecessors
}

// ---- ported members, in Java order ----

pub fn get_block_by_offset(cx: &Ctx<'_>, offset: i32, cases_blocks: &[BlockId]) -> BlockId {
	for &block in cases_blocks {
		if BlockNode::get_start_offset(cx, block) == offset {
			return block;
		}
	}
	let mut sb = JStrBuilder::new();
	sb.append_str("Can't find block by offset: ");
	sb.append(&insn_utils::format_offset(offset));
	sb.append_str(" in list ");
	sb.append(&blocks_to_jstring(cx, cases_blocks));
	throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
}

pub fn select_other(cx: &Ctx<'_>, node: BlockId, blocks: &[BlockId]) -> BlockId {
	let cleaned: JList<BlockId>;
	let mut list: &[BlockId] = blocks;
	if list.len() > 2 {
		cleaned = clean_block_list(cx, list);
		list = &cleaned;
	}
	if list.len() != 2 {
		let mut sb = JStrBuilder::new();
		sb.append_str("Incorrect nodes count for selectOther: ");
		sb.append(&BlockNode::to_jstring(cx, node));
		sb.append_str(" in ");
		sb.append(&blocks_to_jstring(cx, list));
		throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
	}
	let first = list[0];
	if first != node {
		first
	} else {
		list[1]
	}
}

pub fn select_other_safe(_cx: &Ctx<'_>, node: BlockId, blocks: &[BlockId]) -> Option<BlockId> {
	let size = blocks.len();
	if size == 1 {
		let first = blocks[0];
		return if first != node { Some(first) } else { None };
	}
	if size == 2 {
		let first = blocks[0];
		return if first != node { Some(first) } else { Some(blocks[1]) };
	}
	None
}

pub fn is_exception_handler_path(cx: &Ctx<'_>, b: BlockId) -> bool {
	{
		let node = &cx.body().blocks[b];
		if node.contains_i_jadx_attr_type(&a_type::EXC_HANDLER)
			|| node.contains_a_flag(AFlag::EXC_BOTTOM_SPLITTER)
			|| node.contains_a_flag(AFlag::REMOVE)
		{
			return true;
		}
	}
	if cx.body().blocks[b].contains_a_flag(AFlag::SYNTHETIC) {
		let s = BlockNode::get_successors(cx, b);
		return s.len() == 1 && cx.body().blocks[s[0]].contains_i_jadx_attr_type(&a_type::EXC_HANDLER);
	}
	false
}

/// Remove exception handlers from block nodes list
fn clean_block_list(cx: &Ctx<'_>, list: &[BlockId]) -> JList<BlockId> {
	let mut ret = JList::with_capacity(list.len());
	for &block in list {
		if !is_exception_handler_path(cx, block) {
			ret.add(block);
		}
	}
	ret
}

/// Remove exception handlers from block nodes bitset
pub fn clean_bit_set(cx: &Ctx<'_>, mth: MethodId, bs: &mut BitSet) {
	let mut i = bs.next_set_bit(0);
	while i >= 0 {
		let block = basic_blocks(cx, mth)[i as usize];
		if is_exception_handler_path(cx, block) {
			bs.clear_int(i);
		}
		i = bs.next_set_bit(i.wrapping_add(1));
	}
}

pub fn is_back_edge(cx: &Ctx<'_>, from: BlockId, to: Option<BlockId>) -> bool {
	let Some(to) = to else {
		return false;
	};
	if list_contains_block(cx, BlockNode::get_clean_successors(cx, from), to) {
		return false; // already checked
	}
	list_contains_block(cx, BlockNode::get_successors(cx, from), to)
}

pub fn is_follow_back_edge(cx: &Ctx<'_>, block: Option<BlockId>) -> bool {
	let Some(block) = block else {
		return false;
	};
	if cx.body().blocks[block].contains_a_flag(AFlag::LOOP_START) {
		let predecessors = BlockNode::get_predecessors(cx, block);
		if predecessors.len() == 1 {
			let loop_end_block = predecessors[0];
			if cx.body().blocks[loop_end_block].contains_a_flag(AFlag::LOOP_END) {
				// Java `getAll(AType.LOOP)`: empty list when the attribute is absent.
				let loops: Vec<LoopId> = match cx.body().blocks[loop_end_block].get_all::<LoopId>(&a_type::LOOP) {
					Some(attr) => attr.get().get_list().to_vec(),
					None => Vec::new(),
				};
				for lp in loops {
					if BlockNode::java_equals(cx, LoopInfo::get_start(cx, lp), block)
						&& BlockNode::java_equals(cx, LoopInfo::get_end(cx, lp), loop_end_block)
					{
						return true;
					}
				}
			}
		}
	}
	false
}

/// Check if instruction contains in block (use == for comparison, not equals)
pub fn block_contains(cx: &Ctx<'_>, block: BlockId, insn: InsnId) -> bool {
	for &bi in BlockNode::get_instructions(cx, block) {
		if bi == insn {
			return true;
		}
	}
	false
}

pub fn check_first_insn(cx: &Ctx<'_>, block: BlockRef, mut predicate: impl FnMut(&Ctx<'_>, InsnId) -> bool) -> bool {
	let insn = get_first_insn(cx, Some(block));
	match insn {
		Some(insn) => predicate(cx, insn),
		None => false,
	}
}

pub fn check_last_insn_type(cx: &Ctx<'_>, block: BlockRef, expected_type: InsnType) -> bool {
	let insn = get_last_insn(cx, Some(block));
	match insn {
		Some(insn) => InsnNode::get_type(cx, insn) == expected_type,
		None => false,
	}
}

pub fn get_last_insn_with_type(cx: &Ctx<'_>, block: BlockRef, expected_type: InsnType) -> Option<InsnId> {
	let insn = get_last_insn(cx, Some(block));
	if let Some(insn) = insn {
		if InsnNode::get_type(cx, insn) == expected_type {
			return Some(insn);
		}
	}
	None
}

pub fn get_first_source_line(cx: &Ctx<'_>, block: BlockRef) -> i32 {
	for &insn in BlockRef::get_instructions(cx, block) {
		let line = cx.body().insns[insn].get_source_line();
		if line != 0 {
			return line;
		}
	}
	0
}

pub fn get_first_insn(cx: &Ctx<'_>, block: Option<BlockRef>) -> Option<InsnId> {
	let Some(block) = block else {
		return None;
	};
	let insns = BlockRef::get_instructions(cx, block);
	if insns.is_empty() {
		return None;
	}
	Some(insns[0])
}

pub fn get_last_insn(cx: &Ctx<'_>, block: Option<BlockRef>) -> Option<InsnId> {
	let Some(block) = block else {
		return None;
	};
	let insns = BlockRef::get_instructions(cx, block);
	if insns.is_empty() {
		return None;
	}
	Some(insns[insns.len() - 1])
}

pub fn is_exit_block_method_node_block_node(cx: &Ctx<'_>, mth: MethodId, block: BlockId) -> bool {
	if Some(block) == MethodNode::get_exit_block(cx, mth) {
		return true;
	}
	is_exit_block_block_node(cx, block)
}

pub fn is_exit_block_block_node(cx: &Ctx<'_>, block: BlockId) -> bool {
	let successors = BlockNode::get_successors(cx, block);
	if successors.is_empty() {
		return true;
	}
	if successors.len() == 1 {
		let next = successors[0];
		return BlockNode::get_successors(cx, next).is_empty();
	}
	false
}

pub fn contains_exit_insn(cx: &Ctx<'_>, block: BlockRef) -> bool {
	let last_insn = get_last_insn(cx, Some(block));
	let Some(last_insn) = last_insn else {
		return false;
	};
	let type_ = InsnNode::get_type(cx, last_insn);
	type_ == InsnType::RETURN || type_ == InsnType::THROW || type_ == InsnType::BREAK || type_ == InsnType::CONTINUE
}

pub fn get_block_by_insn_method_node_insn_node(cx: &Ctx<'_>, mth: MethodId, insn: Option<InsnId>) -> Option<BlockId> {
	get_block_by_insn_method_node_insn_node_list(cx, mth, insn, basic_blocks(cx, mth))
}

pub fn get_block_by_insn_method_node_insn_node_list(
	cx: &Ctx<'_>,
	mth: MethodId,
	insn: Option<InsnId>,
	blocks: &[BlockId],
) -> Option<BlockId> {
	let Some(insn) = insn else {
		return None;
	};
	if matches!(cx.body().insns[insn].kind, InsnNodeKind::PhiInsn(..)) {
		return search_block_with_phi(cx, mth, insn);
	}
	if cx.body().insns[insn].contains_a_flag(AFlag::WRAPPED) {
		return get_block_by_wrapped_insn(cx, mth, insn);
	}
	for &bn in blocks {
		if block_contains(cx, bn, insn) {
			return Some(bn);
		}
	}
	None
}

/// `insn` is a `PhiInsn` (`InsnId` of the `PhiInsn` kind).
pub fn search_block_with_phi(cx: &Ctx<'_>, mth: MethodId, insn: InsnId) -> Option<BlockId> {
	for &block in basic_blocks(cx, mth) {
		let phi_list_attr: Option<AttrRef<PhiListAttr>> = cx.body().blocks[block].get::<PhiListAttr>(&a_type::PHI_LIST);
		if let Some(phi_list_attr) = phi_list_attr {
			let list: Vec<InsnId> = phi_list_attr.get().get_list().to_vec();
			for phi_insn in list {
				if phi_insn == insn {
					return Some(block);
				}
			}
		}
	}
	None
}

fn get_block_by_wrapped_insn(cx: &Ctx<'_>, mth: MethodId, insn: InsnId) -> Option<BlockId> {
	for &bn in basic_blocks(cx, mth) {
		for &bi in BlockNode::get_instructions(cx, bn) {
			if bi == insn || found_wrapped_insn(cx, bi, insn).is_some() {
				return Some(bn);
			}
		}
	}
	None
}

pub fn search_insn_parent(cx: &Ctx<'_>, mth: MethodId, insn: InsnId) -> Option<InsnId> {
	let insn_arg = search_wrapped_insn_parent(cx, mth, insn);
	let Some(insn_arg) = insn_arg else {
		return None;
	};
	InsnArg::get_parent_insn(cx, insn_arg)
}

pub fn search_wrapped_insn_parent(cx: &Ctx<'_>, mth: MethodId, insn: InsnId) -> Option<ArgId> {
	if !cx.body().insns[insn].contains_a_flag(AFlag::WRAPPED) {
		return None;
	}
	for &bn in basic_blocks(cx, mth) {
		for &bi in BlockNode::get_instructions(cx, bn) {
			let res = found_wrapped_insn(cx, bi, insn);
			if res.is_some() {
				return res;
			}
		}
	}
	None
}

fn found_wrapped_insn(cx: &Ctx<'_>, container: InsnId, insn: InsnId) -> Option<ArgId> {
	for &arg in InsnNode::get_arguments(cx, container) {
		if InsnArg::is_insn_wrap(cx, arg) {
			let wrap_insn = InsnWrapArg::get_wrap_insn(cx, arg);
			if wrap_insn == insn {
				return Some(arg);
			}
			let res = found_wrapped_insn(cx, wrap_insn, insn);
			if res.is_some() {
				return res;
			}
		}
	}
	if matches!(cx.body().insns[container].kind, InsnNodeKind::TernaryInsn(..)) {
		return found_wrapped_insn_in_condition(cx, TernaryInsn::get_condition(cx, container), insn);
	}
	None
}

fn found_wrapped_insn_in_condition(cx: &Ctx<'_>, cond: CondId, insn: InsnId) -> Option<ArgId> {
	if IfCondition::is_compare(cx, cond) {
		let compare = IfCondition::get_compare(cx, cond).expect("NPE: cond.getCompare()");
		let cmp_insn = Compare::get_insn(cx, compare);
		return found_wrapped_insn(cx, cmp_insn, insn);
	}
	for &nested_cond in IfCondition::get_args(cx, cond) {
		let res = found_wrapped_insn_in_condition(cx, nested_cond, insn);
		if res.is_some() {
			return res;
		}
	}
	None
}

pub fn new_blocks_bit_set(cx: &Ctx<'_>, mth: MethodId) -> BitSet {
	BitSet::new_int(basic_blocks(cx, mth).len() as i32)
}

pub fn copy_blocks_bit_set(cx: &Ctx<'_>, mth: MethodId, bit_set: &BitSet) -> BitSet {
	let mut copy = BitSet::new_int(basic_blocks(cx, mth).len() as i32);
	if !bit_set.is_empty() {
		copy.or(bit_set);
	}
	copy
}

pub fn blocks_to_bit_set(cx: &Ctx<'_>, mth: MethodId, blocks: &[BlockId]) -> BitSet {
	let mut bs = new_blocks_bit_set(cx, mth);
	for &block in blocks {
		bs.set_int(BlockNode::get_id(cx, block));
	}
	bs
}

pub fn bit_set_to_one_block(cx: &Ctx<'_>, mth: MethodId, bs: Option<&BitSet>) -> Option<BlockId> {
	let bs = match bs {
		Some(bs) if bs.cardinality() == 1 => bs,
		_ => return None,
	};
	Some(basic_blocks(cx, mth)[bs.next_set_bit(0) as usize])
}

pub fn bit_set_to_blocks(cx: &Ctx<'_>, mth: MethodId, bs: Option<&BitSet>) -> JList<BlockId> {
	// JAVA: `bs == EmptyBitSet.EMPTY` — the EmptyBitSet kind check needs the core
	// `crate::java::util::BitSet` kind (see empty_bit_set.rs); an EMPTY set has cardinality 0,
	// so the `size == 0` branch below returns the same empty list for it.
	let Some(bs) = bs else {
		return JList::empty_list();
	};
	let size = bs.cardinality();
	if size == 0 {
		return JList::empty_list();
	}
	let mut blocks = JList::with_capacity(size as usize);
	let mut i = bs.next_set_bit(0);
	while i >= 0 {
		let block = basic_blocks(cx, mth)[i as usize];
		blocks.add(block);
		i = bs.next_set_bit(i.wrapping_add(1));
	}
	blocks
}

pub fn for_each_block_from_bit_set(
	cx: &Ctx<'_>,
	mth: MethodId,
	bs: Option<&BitSet>,
	mut consumer: impl FnMut(&Ctx<'_>, BlockId),
) {
	// JAVA: `bs == EmptyBitSet.EMPTY` — covered by `bs.isEmpty()` (see bit_set_to_blocks).
	let bs = match bs {
		Some(bs) if !bs.is_empty() => bs,
		_ => return,
	};
	let blocks = basic_blocks(cx, mth);
	let mut i = bs.next_set_bit(0);
	while i >= 0 {
		consumer(cx, blocks[i as usize]);
		i = bs.next_set_bit(i.wrapping_add(1));
	}
}

/// Return first successor which not exception handler and not follow loop back edge
pub fn get_next_block(cx: &Ctx<'_>, block: BlockId) -> Option<BlockId> {
	let s = BlockNode::get_clean_successors(cx, block);
	if s.is_empty() {
		None
	} else {
		Some(s[0])
	}
}

pub fn get_prev_block(cx: &Ctx<'_>, block: BlockId) -> Option<BlockId> {
	let preds = BlockNode::get_predecessors(cx, block);
	if preds.len() == 1 {
		Some(preds[0])
	} else {
		None
	}
}

/// Return successor on path to 'pathEnd' block
pub fn get_next_block_to_path(cx: &Ctx<'_>, block: BlockId, path_end: BlockId) -> Option<BlockId> {
	let successors = BlockNode::get_clean_successors(cx, block);
	if list_contains_block(cx, successors, path_end) {
		return Some(path_end);
	}
	let path = get_all_paths_blocks(cx, block, path_end);
	for &s in successors {
		if path.contains(&s) {
			return Some(s);
		}
	}
	None
}

/// Return predecessor on path from 'pathStart' block
pub fn get_prev_block_on_path(cx: &Ctx<'_>, mth: MethodId, block: BlockId, path_start: BlockId) -> Option<BlockId> {
	let preds = BlockSet::from(cx, mth, BlockNode::get_predecessors(cx, block).iter().copied());
	if preds.contains(cx, path_start) {
		return Some(path_start);
	}
	let mut dfs = DFSIteration::new(cx, mth, path_start, clean_successors_func());
	loop {
		let next = dfs.next(cx);
		let Some(next) = next else {
			return None;
		};
		if preds.contains(cx, next) {
			return Some(next);
		}
	}
}

/// Visit blocks on any path from start to end.
/// Only one path will be visited!
pub fn visit_blocks_on_path(
	cx: &Ctx<'_>,
	mth: MethodId,
	start: BlockId,
	end: BlockId,
	mut visitor: impl FnMut(&Ctx<'_>, BlockId),
) -> bool {
	visitor(cx, start);
	if start == end {
		return true;
	}
	if list_contains_block(cx, BlockNode::get_clean_successors(cx, start), end) {
		visitor(cx, end);
		return true;
	}
	// DFS on clean successors
	let mut visited = new_blocks_bit_set(cx, mth);
	let mut queue: VecDeque<BlockId> = VecDeque::new();
	queue.push_back(start);
	loop {
		let current = queue.back().copied();
		let Some(current) = current else {
			return false;
		};
		let mut added = false;
		for &next in BlockNode::get_clean_successors(cx, current) {
			if next == end {
				queue.pop_front().expect("NoSuchElementException"); // start already visited
				queue.push_back(next);
				for &b in queue.iter() {
					visitor(cx, b);
				}
				return true;
			}
			let id = BlockNode::get_id(cx, next);
			if !visited.get_int(id) {
				visited.set_int(id);
				queue.push_back(next);
				added = true;
				break;
			}
		}
		if !added {
			queue.pop_back();
			if queue.is_empty() {
				return false;
			}
		}
	}
}

pub fn collect_all_predecessors(cx: &Ctx<'_>, mth: MethodId, start_block: BlockId) -> JList<BlockId> {
	let mut list = JList::with_capacity(basic_blocks(cx, mth).len());
	let next_func = predecessors_func();
	visit_dfs_method_node_block_node_function_consumer(cx, mth, start_block, next_func, &mut |_cx, b| list.add(b));
	list
}

pub fn collect_all_successors(cx: &Ctx<'_>, mth: MethodId, start_block: BlockId, clean: bool) -> JList<BlockId> {
	let mut list = JList::with_capacity(basic_blocks(cx, mth).len());
	let next_func = if clean { clean_successors_func() } else { successors_func() };
	visit_dfs_method_node_block_node_function_consumer(cx, mth, start_block, next_func, &mut |_cx, b| list.add(b));
	list
}

pub fn collect_all_successors_until_method_node_block_node_boolean_predicate(
	cx: &Ctx<'_>,
	mth: MethodId,
	start_block: BlockId,
	clean: bool,
	mut stop_condition: impl FnMut(&Ctx<'_>, BlockId) -> bool,
) -> JList<BlockId> {
	let mut blocks = JList::new();
	// PORTING.md 31 b) C4: the cids of `blocks`, kept in step with it (`blocks` starts empty and
	// is only appended to below), so `blocks.contains(currentBlock)` is a set lookup instead of a
	// scan of the list (quadratic over large finally regions).
	let mut seen = BlockCidSet::new();
	// PORTING.md 31 b) C3: the body is borrowed once for the walk (cid and successor reads); the
	// stop condition gets `cx` as before.
	let body: &MethodBody = cx.body();
	collect_all_successors_until_method_node_list_block_node_boolean_predicate(
		cx,
		body,
		mth,
		&mut blocks,
		&mut seen,
		start_block,
		clean,
		&mut stop_condition,
	);
	blocks
}

fn collect_all_successors_until_method_node_list_block_node_boolean_predicate(
	cx: &Ctx<'_>,
	body: &MethodBody,
	mth: MethodId,
	blocks: &mut JList<BlockId>,
	seen: &mut BlockCidSet,
	current_block: BlockId,
	clean: bool,
	stop_condition: &mut dyn FnMut(&Ctx<'_>, BlockId) -> bool,
) {
	// JAVA: blocks.contains(currentBlock) — BlockNode.equals is cid equality
	let cid = BlockNode::c_id_in(body, current_block);
	if seen.contains(cid) {
		return;
	}

	blocks.add(current_block);
	seen.insert(cid);

	if stop_condition(cx, current_block) {
		return;
	}

	let successors = BlockNode::successors_in(body, current_block, clean);
	for &successor in successors {
		collect_all_successors_until_method_node_list_block_node_boolean_predicate(
			cx,
			body,
			mth,
			blocks,
			seen,
			successor,
			clean,
			stop_condition,
		);
	}
}

pub fn get_bottom_common_predecessor_method_node_list_set(
	cx: &Ctx<'_>,
	mth: MethodId,
	blocks: &[BlockId],
	contained_blocks: &HashSet<BlockId>,
) -> Option<BlockId> {
	get_bottom_common_predecessor_method_node_list_set_boolean(cx, mth, blocks, contained_blocks, false)
}

pub fn get_bottom_common_predecessor_method_node_list_set_boolean(
	cx: &Ctx<'_>,
	mth: MethodId,
	blocks: &[BlockId],
	_contained_blocks: &HashSet<BlockId>,
	add_top_block: bool,
) -> Option<BlockId> {
	if blocks.is_empty() {
		return None;
	}

	let mut visited_predecessors_by_all = hash_set_from(cx, &collect_all_predecessors(cx, mth, blocks[0]));

	if add_top_block {
		let top_block = get_bottom_block_list(cx, blocks);
		match top_block {
			None => {
				// TODO: These nodes are not connected so there will be no common successor ????
				// return null;
			}
			Some(top_block) => {
				visited_predecessors_by_all.add(BlockKey::of(cx, top_block));
			}
		}
	}

	for i in 1..blocks.len() {
		let next_block = blocks[i];
		let predecessors = collect_all_predecessors(cx, mth, next_block);
		visited_predecessors_by_all.retain(|k| list_contains_block(cx, &predecessors, k.block));
	}

	get_bottom_block_list(cx, &set_to_list(&visited_predecessors_by_all))
}

pub fn get_top_common_successor_method_node_list_boolean(
	cx: &Ctx<'_>,
	mth: MethodId,
	blocks: &[BlockId],
	clean_only: bool,
) -> Option<BlockId> {
	get_top_common_successor_method_node_list_boolean_boolean(cx, mth, blocks, clean_only, false)
}

pub fn get_top_common_successor_method_node_list_boolean_boolean(
	cx: &Ctx<'_>,
	mth: MethodId,
	blocks: &[BlockId],
	clean_only: bool,
	add_top_block: bool,
) -> Option<BlockId> {
	if blocks.is_empty() {
		return None;
	}

	let mut visited_successors_by_all = hash_set_from(cx, &collect_all_successors(cx, mth, blocks[0], clean_only));

	if add_top_block {
		let top_block = get_top_block(cx, blocks);
		match top_block {
			None => {
				// TODO: These nodes are not connected so there will be no common successor ????
				// return null;
			}
			Some(top_block) => {
				visited_successors_by_all.add(BlockKey::of(cx, top_block));
			}
		}
	}

	for i in 1..blocks.len() {
		let next_block = blocks[i];
		let successors = collect_all_successors(cx, mth, next_block, clean_only);
		visited_successors_by_all.retain(|k| list_contains_block(cx, &successors, k.block));
	}

	get_top_block(cx, &set_to_list(&visited_successors_by_all))
}

pub fn visit_dfs_method_node_consumer(cx: &Ctx<'_>, mth: MethodId, mut visitor: impl FnMut(&Ctx<'_>, BlockId)) {
	visit_dfs_method_node_block_node_function_consumer(cx, mth, enter_block(cx, mth), successors_func(), &mut visitor);
}

pub fn visit_reverse_dfs(cx: &Ctx<'_>, mth: MethodId, mut visitor: impl FnMut(&Ctx<'_>, BlockId)) {
	visit_dfs_method_node_block_node_function_consumer(cx, mth, exit_block(cx, mth), predecessors_func(), &mut visitor);
}

fn visit_dfs_method_node_block_node_function_consumer(
	cx: &Ctx<'_>,
	mth: MethodId,
	start_block: BlockId,
	next_func: NextFunc,
	visitor: &mut dyn FnMut(&Ctx<'_>, BlockId),
) {
	let mut dfs_iteration = DFSIteration::new(cx, mth, start_block, next_func);
	loop {
		let next = dfs_iteration.next(cx);
		let Some(next) = next else {
			return;
		};
		visitor(cx, next);
	}
}

/// Read-only, but takes `&mut Ctx` because it shares the private traversal with
/// `visit_predecessors_until` (whose predicate may mutate the body).
pub fn collect_predecessors(cx: &mut Ctx<'_>, mth: MethodId, start: BlockId, stop_blocks: &[BlockId]) -> JList<BlockId> {
	let mut bs = new_blocks_bit_set(cx, mth);
	if !stop_blocks.is_empty() {
		bs.or(&blocks_to_bit_set(cx, mth, stop_blocks));
	}
	let mut list = JList::new();
	traverse_predecessors(cx, start, &mut bs, &mut |_cx, block| {
		list.add(block);
		false
	});
	list
}

pub fn visit_predecessors_until(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	start: BlockId,
	mut visitor: impl FnMut(&mut Ctx<'_>, BlockId) -> bool,
) {
	let mut visited = new_blocks_bit_set(cx, mth);
	traverse_predecessors(cx, start, &mut visited, &mut visitor);
}

/// Up BFS.
/// To stop return true from predicate
fn traverse_predecessors(
	cx: &mut Ctx<'_>,
	start: BlockId,
	visited: &mut BitSet,
	visitor: &mut dyn FnMut(&mut Ctx<'_>, BlockId) -> bool,
) {
	let mut queue: VecDeque<BlockId> = VecDeque::new();
	queue.push_back(start);
	loop {
		let current = queue.pop_front();
		let Some(current) = current else {
			return;
		};
		if visitor(cx, current) {
			return;
		}
		// re-read after the visitor (it may change the graph); the loop below only reads, so the
		// live list is borrowed (24f C1)
		for &next in BlockNode::get_predecessors(cx, current) {
			let id = BlockNode::get_id(cx, next);
			if !visited.get_int(id) {
				visited.set_int(id);
				queue.push_back(next);
			}
		}
	}
}

/// Collect blocks from all possible execution paths from 'start' to 'end'
///
/// Iteration order of the returned set is Java's only if `JavaHash for BlockId` == `cid` (see
/// module guide_gaps); the return type follows the OWNERSHIP.tsv `Set<BlockNode>` convention.
pub fn get_all_paths_blocks(cx: &Ctx<'_>, start: BlockId, end: BlockId) -> HashSet<BlockId> {
	let mut set = HashSet::new();
	set.add(start);
	if start != end {
		add_predecessors(cx, &mut set, end, start);
	}
	set
}

/// Collect blocks from one possible execution path from 'start' to 'end' containing no instructions
pub fn get_one_empty_path(cx: &Ctx<'_>, start: BlockId, end: BlockId) -> Option<JList<BlockId>> {
	collect_path_until(cx, start, end, false, |cx, b| {
		BlockNode::get_instructions(cx, b).is_empty() || BlockNode::java_equals(cx, b, end)
	})
}

/// Collect blocks from one possible execution path from 'start' to 'end'
pub fn get_one_path(cx: &Ctx<'_>, start: BlockId, end: BlockId) -> Option<JList<BlockId>> {
	collect_path_until(cx, start, end, false, |_cx, _b| true)
}

fn add_predecessors(cx: &Ctx<'_>, set: &mut HashSet<BlockId>, from: BlockId, until: BlockId) {
	set.add(from);
	for &pred in BlockNode::get_predecessors(cx, from) {
		if pred != until && !set.contains(&pred) {
			add_predecessors(cx, set, pred, until);
		}
	}
}

fn traverse_successors_until_block_node_block_node_bit_set_boolean(
	cx: &Ctx<'_>,
	from: BlockId,
	until: BlockId,
	visited: &mut BitSet,
	clean: bool,
) -> bool {
	traverse_successors_until_block_node_block_node_bit_set_boolean_predicate(cx, from, until, visited, clean, &mut |_cx, _b| {
		true
	})
}

///
/// Traverse succcessors until a node is found
///
/// @param from    the source node to begin traversing
/// @param until   the destination node to halt traversing
/// @param visited the set of visited blocks so far
/// @param clean   use only clean successors
/// @param pred    a predicate that must be true to traverse a block (until or a reachable dominator
///                of until must satisfy pred)
/// @return true if there is a path from `from` to `until` or a dominator of `until` through blocks
///         that satisfy `pred`, false otherwise
fn traverse_successors_until_block_node_block_node_bit_set_boolean_predicate(
	cx: &Ctx<'_>,
	from: BlockId,
	until: BlockId,
	visited: &mut BitSet,
	clean: bool,
	pred: &mut dyn FnMut(&Ctx<'_>, BlockId) -> bool,
) -> bool {
	// the block arena is borrowed once per call (`pred` only reads `cx`; 24g C7)
	let blocks = &cx.body().blocks;
	let from_node = &blocks[from];
	let nodes = if clean { from_node.clean_successors_of() } else { from_node.successors_of() };
	for &s in nodes {
		if !pred(cx, s) {
			// Only explore blocks such that the predicate holds
			continue;
		}
		if s == until {
			return true;
		}
		if s == from {
			// ignore possible block self loop
			continue;
		}
		let id = blocks[s].pos_of();
		if !visited.get_int(id) {
			visited.set_int(id);
			if BlockNode::is_dominator_pos(cx, until, id) {
				return true;
			}
			if traverse_successors_until_block_node_block_node_bit_set_boolean_predicate(cx, s, until, visited, clean, pred) {
				return true;
			}
		}
	}
	false
}

///
/// Traverse succcessors until a node is found, collecting the path to the node
///
/// @param from  the source node to begin traversing
/// @param until the destination node to halt traversing
/// @param clean use only clean successors
/// @param pred  a predicate that must be true to traverse a block (until must satisfy pred)
/// @return the list of blocks satisfying pred on a path between from and until (inclusive), or null
///         if no such path exists
pub fn collect_path_until(
	cx: &Ctx<'_>,
	from: BlockId,
	until: BlockId,
	clean: bool,
	mut pred: impl FnMut(&Ctx<'_>, BlockId) -> bool,
) -> Option<JList<BlockId>> {
	let path = internal_collect_path_until(cx, from, until, &mut BitSet::new(), clean, &mut pred);
	let Some(mut path) = path else {
		return None;
	};
	path.add(from);
	// Java `Collections.reverse(path)`
	let mut items = path.into_items();
	items.reverse();
	Some(JList::from(items))
}

///
/// Traverse succcessors until a node is found, collecting the path to the node
///
/// @param from    the source node to begin traversing
/// @param until   the destination node to halt traversing
/// @param visited the set of visited blocks so far
/// @param clean   use only clean successors
/// @param pred    a predicate that must be true to traverse a block (until must satisfy pred)
/// @return the list of blocks satisfying pred on a path between from (exclusive) and until
///         (inclusive) in reverse order, or null if no such path exists
fn internal_collect_path_until(
	cx: &Ctx<'_>,
	from: BlockId,
	until: BlockId,
	visited: &mut BitSet,
	clean: bool,
	pred: &mut dyn FnMut(&Ctx<'_>, BlockId) -> bool,
) -> Option<JList<BlockId>> {
	let nodes = if clean { BlockNode::get_clean_successors(cx, from) } else { BlockNode::get_successors(cx, from) };
	for &s in nodes {
		if !pred(cx, s) {
			// Only explore blocks such that the predicate holds
			continue;
		}
		if s == until {
			let mut path = JList::new();
			path.add(s);
			return Some(path);
		}
		let id = BlockNode::get_pos(cx, s);
		if !visited.get_int(id) {
			visited.set_int(id);
			let path = internal_collect_path_until(cx, s, until, visited, clean, pred);
			if let Some(mut path) = path {
				path.add(s);
				return Some(path);
			}
		}
	}
	None
}

/// Search at least one path from startBlocks to end
pub fn at_least_one_path_exists(cx: &Ctx<'_>, start_blocks: &[BlockId], end: BlockId) -> bool {
	for &start_block in start_blocks {
		if is_path_exists_block_node_block_node(cx, start_block, end) {
			return true;
		}
	}
	false
}

/// Check if exist path from every startBlocks to end
pub fn is_all_path_exists(cx: &Ctx<'_>, start_blocks: &[BlockId], end: BlockId) -> bool {
	for &start_block in start_blocks {
		if !is_path_exists_block_node_block_node(cx, start_block, end) {
			return false;
		}
	}
	true
}

pub fn is_path_exists_block_node_block_node(cx: &Ctx<'_>, start: BlockId, end: BlockId) -> bool {
	if start == end || list_contains_block(cx, BlockNode::get_clean_successors(cx, start), end) {
		return true;
	}
	traverse_successors_until_block_node_block_node_bit_set_boolean(cx, start, end, &mut BitSet::new(), true)
}

/// Not Java (PORTING.md 29 H1): answers `isPathExists(start, end)` for many `end` with one
/// fixed `start`, from the clean-successor reachability of `start`, built once up front.
///
/// Scratch of one algorithm run (21c, not a cache): built eagerly by its caller, never filled by
/// a query, dropped with the caller's frame. It borrows `cx` (`'a`) for its whole life, so the
/// borrow checker rejects any `&mut Ctx` use, and hence any CFG change, while it is alive.
///
/// `traverseSuccessorsUntil(start, end, new BitSet(), true)` with the always-true predicate
/// returns true iff some block `s` of `R` (the blocks reachable from `start` over one or more
/// clean edges that are not self-loops; `start` is in `R` only through a longer cycle) has
/// `s == end` or `end.isDominator(s)`: its `visited` pruning only skips repeats, and it has no
/// other effect. `reach_id` holds `R` by identity, `reach_pos` holds `{pos(s) : s in R}`, so
/// the DFS answer is `reach_id[end] || reach_pos.intersects(doms(end))`.
///
/// When the build meets a block whose `cleanSuccessors` is null, a negative pos, or two blocks of
/// `R` with the same pos (where the DFS's pos-keyed `visited` would alias them), `sets` is `None`
/// and every query runs the original DFS, so its exceptions and answers stay those of Java. A
/// query whose `end` has null or `EmptyBitSet` doms does the same (Java throws the NPE inside the
/// DFS, after earlier `s == end` hits).
pub(crate) struct CleanReach<'a> {
	start: BlockId,
	sets: Option<(BitSet, BitSet)>,
	_cx: std::marker::PhantomData<&'a ()>,
}

/// `R` of `start` (see `CleanReach`) over clean (`clean`) or all successors, by identity and by
/// pos; `None` when a block of the traversal has null `cleanSuccessors`, a negative pos, or a pos
/// shared with another block of `R`. One iterative traversal; never throws.
fn build_reach(cx: &Ctx<'_>, start: BlockId, clean: bool) -> Option<(BitSet, BitSet)> {
	let blocks = &cx.body().blocks;
	let mut reach_id = BitSet::new();
	let mut reach_pos = BitSet::new();
	let mut stack: Vec<BlockId> = vec![start];
	while let Some(from) = stack.pop() {
		let nodes = if clean { blocks[from].try_clean_successors_of()? } else { blocks[from].successors_of() };
		for &s in nodes {
			if s == from {
				// self loop: the DFS skips it
				continue;
			}
			let id = s.0 as i32;
			if reach_id.get_int(id) {
				continue;
			}
			let pos = blocks[s].pos_of();
			if pos < 0 || reach_pos.get_int(pos) {
				return None;
			}
			reach_id.set_int(id);
			reach_pos.set_int(pos);
			stack.push(s);
		}
	}
	Some((reach_id, reach_pos))
}

/// The DFS answer from a valid `build_reach` result (see `CleanReach`), or `None` when `end`'s
/// doms are null or `EmptyBitSet` (the caller then runs the DFS).
#[inline]
fn reach_answer(cx: &Ctx<'_>, sets: &Option<(BitSet, BitSet)>, end: BlockId) -> Option<bool> {
	let (reach_id, reach_pos) = sets.as_ref()?;
	let doms = BlockNode::get_doms_nullable(cx, end)?;
	if doms.is_empty_kind() {
		return None;
	}
	Some(reach_id.get_int(end.0 as i32) || reach_pos.intersects(doms))
}

impl<'a> CleanReach<'a> {
	/// One iterative traversal over the clean successors of `start`.
	pub(crate) fn new(cx: &'a Ctx<'_>, start: BlockId) -> CleanReach<'a> {
		CleanReach { start, sets: build_reach(cx, start, true), _cx: std::marker::PhantomData }
	}

	/// Same value, exceptions and (no) side effects as
	/// `is_path_exists_block_node_block_node(cx, self.start, end)`.
	pub(crate) fn is_path_exists(&self, cx: &Ctx<'_>, end: BlockId) -> bool {
		let start = self.start;
		if start == end || list_contains_block(cx, BlockNode::get_clean_successors(cx, start), end) {
			return true;
		}
		if let Some(answer) = reach_answer(cx, &self.sets, end) {
			return answer;
		}
		traverse_successors_until_block_node_block_node_bit_set_boolean(cx, start, end, &mut BitSet::new(), true)
	}

	/// The fixed source.
	pub(crate) fn start(&self) -> BlockId {
		self.start
	}
}

/// Not Java (PORTING.md 29 H3): `CleanReach` over all successors, for `isAnyPathExists(start,
/// end)` with one fixed `start` and many `end`. Same scratch rules, build and fallbacks as
/// `CleanReach`; Java's three pre-checks run unchanged before the reach answer.
pub(crate) struct AnyReach<'a> {
	start: BlockId,
	sets: Option<(BitSet, BitSet)>,
	_cx: std::marker::PhantomData<&'a ()>,
}

impl<'a> AnyReach<'a> {
	/// One iterative traversal over the successors of `start`.
	pub(crate) fn new(cx: &'a Ctx<'_>, start: BlockId) -> AnyReach<'a> {
		AnyReach { start, sets: build_reach(cx, start, false), _cx: std::marker::PhantomData }
	}

	/// Same value, exceptions and (no) side effects as `is_any_path_exists(cx, self.start, end)`.
	pub(crate) fn is_any_path_exists(&self, cx: &Ctx<'_>, end: BlockId) -> bool {
		let start = self.start;
		if start == end
			|| BlockNode::is_dominator(cx, end, start)
			|| list_contains_block(cx, BlockNode::get_successors(cx, start), end)
		{
			return true;
		}
		if let Some(answer) = reach_answer(cx, &self.sets, end) {
			return answer;
		}
		traverse_successors_until_block_node_block_node_bit_set_boolean(cx, start, end, &mut BitSet::new(), false)
	}

	/// The fixed source.
	pub(crate) fn start(&self) -> BlockId {
		self.start
	}
}

/// Not Java (PORTING.md 29 H3): answers Java's
/// `for (t : targets) if (isPathExists(start, t)) return true; return false;` for one fixed
/// target set and many `start`, with one early-exit traversal per `start` instead of one DFS per
/// target. Scratch of one algorithm run (same rules as `CleanReach`).
///
/// It answers only when no query of that Java loop can throw, so the "any" value is all that is
/// observable: `basic_blocks` is set; every listed block has `cid` equal to its arena index (so
/// `BlockNode.equals` is identity), non-null `cleanSuccessors` that are all listed, and a
/// non-negative pos that no other listed block has; every target has non-null doms and `cid`
/// equal to its arena index; `start` is listed. Then `R(start)` (as in `CleanReach`) is inside
/// the listed blocks, and each `isPathExists(start, t)` is `start == t || reach(t)` (the
/// `cleanSuccessors.contains(t)` pre-check adds only `t == start` or `t in R`). So the loop's
/// value is `start in T || exists s in R: s in T || pos(s) in U`, `U` being the union of the
/// targets' doms (`EmptyBitSet` doms dominate nothing). Otherwise `any_path_exists` returns
/// `None` and the caller runs the Java loop.
pub(crate) struct CleanPathToAny<'a> {
	/// (listed blocks by id, targets by id, union of the targets' doms by pos)
	sets: Option<(BitSet, BitSet, BitSet)>,
	_cx: std::marker::PhantomData<&'a ()>,
}

impl<'a> CleanPathToAny<'a> {
	pub(crate) fn new(cx: &'a Ctx<'_>, targets: impl IntoIterator<Item = BlockId>) -> CleanPathToAny<'a> {
		CleanPathToAny { sets: Self::build(cx, targets), _cx: std::marker::PhantomData }
	}

	fn build(cx: &Ctx<'_>, targets: impl IntoIterator<Item = BlockId>) -> Option<(BitSet, BitSet, BitSet)> {
		let body = cx.body();
		let blocks = &body.blocks;
		let list = body.basic_blocks.as_ref()?;
		let mut listed = BitSet::new();
		let mut listed_pos = BitSet::new();
		for &b in list.iter() {
			let id = b.0 as i32;
			if listed.get_int(id) {
				continue;
			}
			let pos = blocks[b].pos_of();
			if BlockNode::get_c_id(cx, b) != id || pos < 0 || listed_pos.get_int(pos) {
				return None;
			}
			listed.set_int(id);
			listed_pos.set_int(pos);
		}
		for &b in list.iter() {
			for &s in blocks[b].try_clean_successors_of()? {
				if !listed.get_int(s.0 as i32) {
					return None;
				}
			}
		}
		let mut targets_id = BitSet::new();
		let mut doms_union = BitSet::new();
		for t in targets {
			let doms = BlockNode::get_doms_nullable(cx, t)?;
			if BlockNode::get_c_id(cx, t) != t.0 as i32 {
				return None;
			}
			targets_id.set_int(t.0 as i32);
			if !doms.is_empty_kind() {
				doms_union.or(doms);
			}
		}
		Some((listed, targets_id, doms_union))
	}

	/// `Some(any t: isPathExists(start, t))` when no such call can throw (see the type doc),
	/// else `None`. One traversal from `start` that stops at the first block in `T` or in `U`.
	pub(crate) fn any_path_exists(&self, cx: &Ctx<'_>, start: BlockId) -> Option<bool> {
		let (listed, targets_id, doms_union) = self.sets.as_ref()?;
		if !listed.get_int(start.0 as i32) {
			return None;
		}
		if targets_id.get_int(start.0 as i32) {
			return Some(true);
		}
		let blocks = &cx.body().blocks;
		let mut visited = BitSet::new();
		let mut stack: Vec<BlockId> = vec![start];
		while let Some(from) = stack.pop() {
			// listed, so non-null (checked by `build`)
			for &s in blocks[from].clean_successors_of() {
				if s == from {
					continue;
				}
				let id = s.0 as i32;
				if targets_id.get_int(id) {
					return Some(true);
				}
				if visited.get_int(id) {
					continue;
				}
				visited.set_int(id);
				if doms_union.get_int(blocks[s].pos_of()) {
					return Some(true);
				}
				stack.push(s);
			}
		}
		Some(false)
	}
}

pub fn is_any_path_exists(cx: &Ctx<'_>, start: BlockId, end: BlockId) -> bool {
	if start == end
		|| BlockNode::is_dominator(cx, end, start)
		|| list_contains_block(cx, BlockNode::get_successors(cx, start), end)
	{
		return true;
	}
	traverse_successors_until_block_node_block_node_bit_set_boolean(cx, start, end, &mut BitSet::new(), false)
}

pub fn is_path_exists_block_node_block_node_predicate(
	cx: &Ctx<'_>,
	start: BlockId,
	end: BlockId,
	mut pred: impl FnMut(&Ctx<'_>, BlockId) -> bool,
) -> bool {
	if start == end {
		return true;
	}
	traverse_successors_until_block_node_block_node_bit_set_boolean_predicate(cx, start, end, &mut BitSet::new(), false, &mut pred)
}

pub fn get_top_block(cx: &Ctx<'_>, blocks: &[BlockId]) -> Option<BlockId> {
	if blocks.len() == 1 {
		return Some(blocks[0]);
	}
	for &from in blocks {
		let mut top = true;
		for &to in blocks {
			if from != to && !is_any_path_exists(cx, from, to) {
				top = false;
				break;
			}
		}
		if top {
			return Some(from);
		}
	}
	None
}

/// Search last block in control flow graph from input set.
pub fn get_bottom_block_list(cx: &Ctx<'_>, blocks: &[BlockId]) -> Option<BlockId> {
	get_bottom_block_list_boolean(cx, blocks, false)
}

pub fn get_bottom_block_list_boolean(cx: &Ctx<'_>, blocks: &[BlockId], clean: bool) -> Option<BlockId> {
	if blocks.len() == 1 {
		return Some(blocks[0]);
	}
	// attempt 1: look for a block dominated by every other block
	// don't do this if clean, since dominators always consider all successors
	if !clean {
		for &bottom_candidate in blocks {
			let mut bottom = true;
			for &from in blocks {
				if bottom_candidate != from && !BlockNode::is_dominator(cx, bottom_candidate, from) {
					bottom = false;
					break;
				}
			}
			if bottom {
				return Some(bottom_candidate);
			}
		}
	}

	// attempt 2: look for a block with a path from every other block
	// Not Java: a `from` that is asked again gets an `AnyReach`, which has the value and exceptions
	// of `isAnyPathExists` (the first query for each stays one early-exit search).
	let mut reaches: Vec<PathQueries<'_>> = Vec::new();
	reaches.resize_with(if clean { 0 } else { blocks.len() }, PathQueries::default);
	for &bottom_candidate in blocks {
		let mut bottom = true;
		for (i, &from) in blocks.iter().enumerate() {
			if clean {
				if bottom_candidate != from && !is_path_exists_block_node_block_node(cx, from, bottom_candidate) {
					bottom = false;
					break;
				}
			} else {
				if bottom_candidate != from && !reaches[i].is_any_path_exists(cx, from, bottom_candidate) {
					bottom = false;
					break;
				}
			}
		}
		if bottom {
			return Some(bottom_candidate);
		}
	}
	None
}

/// Not Java: `isAnyPathExists(from, end)` queries for one `from`.
#[derive(Default)]
enum PathQueries<'a> {
	#[default]
	None,
	One,
	Many(AnyReach<'a>),
}

impl<'a> PathQueries<'a> {
	fn is_any_path_exists(&mut self, cx: &'a Ctx<'_>, from: BlockId, end: BlockId) -> bool {
		match self {
			PathQueries::None => {
				*self = PathQueries::One;
				return is_any_path_exists(cx, from, end);
			}
			PathQueries::One => *self = PathQueries::Many(AnyReach::new(cx, from)),
			PathQueries::Many(_) => {}
		}
		match self {
			PathQueries::Many(reach) => reach.is_any_path_exists(cx, end),
			_ => unreachable!(),
		}
	}
}

/// Not Java (PORTING.md 29 H3): `get_bottom_block_list(cx, blocks)` (`getBottomBlock(blocks,
/// false)`), where `reaches[i]` (when present) is an `AnyReach` of `blocks[i]` and answers that
/// `from`'s `isAnyPathExists` queries of attempt 2. `AnyReach::is_any_path_exists` has the value,
/// exceptions and (no) effects of the call it replaces, so the loops below are Java's, query for
/// query.
pub(crate) fn get_bottom_block_list_with_reaches(cx: &Ctx<'_>, blocks: &[BlockId], reaches: &[AnyReach<'_>]) -> Option<BlockId> {
	if blocks.len() == 1 {
		return Some(blocks[0]);
	}
	// attempt 1: look for a block dominated by every other block
	for &bottom_candidate in blocks {
		let mut bottom = true;
		for &from in blocks {
			if bottom_candidate != from && !BlockNode::is_dominator(cx, bottom_candidate, from) {
				bottom = false;
				break;
			}
		}
		if bottom {
			return Some(bottom_candidate);
		}
	}

	// attempt 2: look for a block with a path from every other block
	for &bottom_candidate in blocks {
		let mut bottom = true;
		for (i, &from) in blocks.iter().enumerate() {
			if bottom_candidate != from {
				let path = match reaches.get(i) {
					Some(reach) => {
						debug_assert!(reach.start() == from);
						reach.is_any_path_exists(cx, bottom_candidate)
					}
					None => is_any_path_exists(cx, from, bottom_candidate),
				};
				if !path {
					bottom = false;
					break;
				}
			}
		}
		if bottom {
			return Some(bottom_candidate);
		}
	}
	None
}

pub fn is_only_one_path_exists(cx: &Ctx<'_>, start: BlockId, end: BlockId) -> bool {
	if start == end {
		return true;
	}
	if !BlockNode::is_dominator(cx, end, start) {
		return false;
	}
	let mut current_node = start;
	while BlockNode::get_clean_successors(cx, current_node).len() == 1 {
		current_node = BlockNode::get_clean_successors(cx, current_node)[0];
		if current_node == end {
			return true;
		}
	}
	false
}

/// Search for first node which not dominated by dom, starting from start
pub fn traverse_while_dominates(cx: &Ctx<'_>, dom: BlockId, start: BlockId) -> Option<BlockId> {
	for &node in BlockNode::get_clean_successors(cx, start) {
		if !BlockNode::is_dominator(cx, node, dom) {
			return Some(node);
		} else {
			let out = traverse_while_dominates(cx, dom, node);
			if out.is_some() {
				return out;
			}
		}
	}
	None
}

/// Search the lowest common ancestor in dominator tree for input set.
pub fn get_common_dominator(cx: &Ctx<'_>, mth: MethodId, blocks: &[BlockId]) -> Option<BlockId> {
	let mut doms = new_blocks_bit_set(cx, mth);
	// collect all dominators from input set
	doms.set_int_int(0, basic_blocks(cx, mth).len() as i32);
	for &b in blocks {
		doms.and(BlockNode::get_doms(cx, b));
	}
	// exclude all dominators of immediate dominator (including self)
	let mut combine = new_blocks_bit_set(cx, mth);
	combine.or(&doms);
	for_each_block_from_bit_set(cx, mth, Some(&doms), |cx, block| {
		let idom = BlockNode::get_i_dom(cx, block);
		if let Some(idom) = idom {
			combine.and_not(BlockNode::get_doms(cx, idom));
			combine.clear_int(BlockNode::get_id(cx, idom));
		}
	});
	bit_set_to_one_block(cx, mth, Some(&combine))
}

/// Return the dominace frontier of an edge - the blocks for which any path to the block must pass
/// through this edge
///
/// Java returns `target.getDomFrontier()` itself (aliased); both Java callers
/// (LoopRegionMaker.java:323,551) only read it via `bitSetToBlocks`, so a copy is returned.
pub fn get_dom_frontier_through_edge(cx: &Ctx<'_>, edge: &Edge) -> Option<BitSet> {
	let target = edge.get_target();

	if BlockNode::get_predecessors(cx, target).len() > 1 {
		// If the target node has other incoming edges, the dominance frontier is a single block
		let mut dominance_frontier = BitSet::new();
		dominance_frontier.set_int(BlockNode::get_pos(cx, target));
		Some(dominance_frontier)
	} else {
		// Otherwise the dominance frontier is equivalent to the domiance frontier of the target
		BlockNode::get_dom_frontier(cx, target).cloned()
	}
}

/// Return common cross block for input set.
///
/// @return could be one of the giving blocks. null if cross is a method exit block.
pub fn get_path_cross_method_node_collection(cx: &mut Ctx<'_>, mth: MethodId, blocks: &[BlockId]) -> Option<BlockId> {
	let mut dom_front_bs = new_blocks_bit_set(cx, mth);
	let mut tmp_bs = new_blocks_bit_set(cx, mth); // store block itself and its domFrontier
	let mut first = true;
	for &b in blocks {
		tmp_bs.clear();
		tmp_bs.set_int(BlockNode::get_id(cx, b));
		tmp_bs.or(BlockNode::get_dom_frontier(cx, b).expect("NPE: b.getDomFrontier()"));
		if first {
			dom_front_bs.or(&tmp_bs);
			first = false;
		} else {
			dom_front_bs.and(&tmp_bs);
		}
	}
	dom_front_bs.clear_int(BlockNode::get_id(cx, exit_block(cx, mth)));
	if dom_front_bs.is_empty() {
		return None;
	}
	let one_block = bit_set_to_one_block(cx, mth, Some(&dom_front_bs));
	if one_block.is_some() {
		return one_block;
	}
	let mut excluded = new_blocks_bit_set(cx, mth);
	// exclude method exit and loop start blocks
	excluded.set_int(BlockNode::get_id(cx, exit_block(cx, mth)));
	// exclude loop start blocks
	let loops: Vec<LoopId> = MethodNode::get_loops(cx, mth).to_vec();
	for l in loops {
		excluded.set_int(BlockNode::get_id(cx, LoopInfo::get_start(cx, l)));
	}
	if !MethodNode::is_no_exception_handlers(cx, mth) {
		// exclude exception handlers paths
		let handlers: Vec<HandlerId> = MethodNode::get_exception_handlers(cx, mth).to_vec();
		for h in handlers {
			add_exc_handler(cx, mth, h, &mut excluded);
		}
	}
	dom_front_bs.and_not(&excluded);
	let one_block = bit_set_to_one_block(cx, mth, Some(&dom_front_bs));
	if one_block.is_some() {
		return one_block;
	}
	let mut combined_df = new_blocks_bit_set(cx, mth);
	let mut k: i32 = basic_blocks(cx, mth).len() as i32;
	loop {
		// collect dom frontier blocks from current set until only one block left
		for_each_block_from_bit_set(cx, mth, Some(&dom_front_bs), |cx, block| {
			let dom_frontier = BlockNode::get_dom_frontier(cx, block).expect("NPE: block.getDomFrontier()");
			if !dom_frontier.is_empty() {
				combined_df.or(dom_frontier);
			}
		});
		combined_df.and_not(&excluded);
		let cardinality = combined_df.cardinality();
		if cardinality == 1 {
			return bit_set_to_one_block(cx, mth, Some(&combined_df));
		}
		if cardinality == 0 {
			return None;
		}
		let k_old = k;
		k = k.wrapping_sub(1);
		if k_old < 0 {
			let mut sb = JStrBuilder::new();
			sb.append_str("Path cross not found for ");
			sb.append(&blocks_to_jstring(cx, blocks));
			sb.append_str(", limit reached: ");
			sb.append_str(&basic_blocks(cx, mth).len().to_string());
			let msg = sb.build();
			cx.root.arenas.methods[mth].notification_attr_node.add_warn_comment_string(msg);
			return None;
		}
		// replace domFrontBS with combinedDF
		dom_front_bs.clear();
		dom_front_bs.or(&combined_df);
		combined_df.clear();
	}
}

fn add_exc_handler(cx: &mut Ctx<'_>, mth: MethodId, handler: HandlerId, set: &mut BitSet) {
	let handler_block = ExceptionHandler::get_handler_block(cx, handler);
	let Some(handler_block) = handler_block else {
		let mut sb = JStrBuilder::new();
		sb.append_str("Null handler block in: ");
		sb.append(&ExceptionHandler::to_jstring(cx, handler));
		let msg = sb.build();
		cx.root.arenas.methods[mth].notification_attr_node.add_debug_comment(msg);
		return;
	};
	set.set_int(BlockNode::get_id(cx, handler_block));
}

pub fn get_path_cross_method_node_block_node_block_node(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	b1: Option<BlockId>,
	b2: Option<BlockId>,
) -> Option<BlockId> {
	if b1 == b2 {
		return b1;
	}
	let (Some(b1), Some(b2)) = (b1, b2) else {
		return None;
	};
	get_path_cross_method_node_collection(cx, mth, &[b1, b2])
}

/// Collect all block dominated by 'dominator', starting from 'start'
pub fn collect_blocks_dominated_by(cx: &Ctx<'_>, mth: MethodId, dominator: BlockId, start: BlockId) -> JList<BlockId> {
	let mut result = JList::new();
	collect_while_dominates(cx, dominator, start, &mut |b| result.add(b), &mut new_blocks_bit_set(cx, mth), false);
	result
}

/// Collect all block dominated by 'dominator', starting from 'start', including exception handlers
pub fn collect_blocks_dominated_by_with_exc_handlers(
	cx: &Ctx<'_>,
	mth: MethodId,
	dominator: BlockId,
	start: BlockId,
) -> LinkedHashSet<BlockId> {
	let mut result = LinkedHashSet::default();
	collect_while_dominates(
		cx,
		dominator,
		start,
		&mut |b| {
			result.insert(b);
		},
		&mut new_blocks_bit_set(cx, mth),
		true,
	);
	result
}

/// `Collection<BlockNode> result` is either an `ArrayList` or a `LinkedHashSet`; `result.add(node)`
/// is passed as `add`.
fn collect_while_dominates(
	cx: &Ctx<'_>,
	dominator: BlockId,
	child: BlockId,
	result: &mut dyn FnMut(BlockId),
	visited: &mut BitSet,
	include_exc_handlers: bool,
) {
	if visited.get_int(BlockNode::get_id(cx, child)) {
		return;
	}
	visited.set_int(BlockNode::get_id(cx, child));
	let successors =
		if include_exc_handlers { BlockNode::get_successors(cx, child) } else { BlockNode::get_clean_successors(cx, child) };
	for &node in successors {
		if BlockNode::is_dominator(cx, node, dominator) {
			result(node);
			collect_while_dominates(cx, dominator, node, result, visited, include_exc_handlers);
		}
	}
}

/// Visit blocks on path without branching or merging paths.
pub fn visit_single_path(cx: &Ctx<'_>, start_block: Option<BlockId>, mut visitor: impl FnMut(&Ctx<'_>, BlockId)) {
	let Some(start_block) = start_block else {
		return;
	};
	visitor(cx, start_block);
	let mut next = get_next_single_path_block(cx, Some(start_block));
	while let Some(n) = next {
		visitor(cx, n);
		next = get_next_single_path_block(cx, Some(n));
	}
}

pub fn get_next_single_path_block(cx: &Ctx<'_>, block: Option<BlockId>) -> Option<BlockId> {
	let block = match block {
		Some(block) if BlockNode::get_predecessors(cx, block).len() <= 1 => block,
		_ => return None,
	};
	let successors = BlockNode::get_successors(cx, block);
	if successors.len() == 1 {
		Some(successors[0])
	} else {
		None
	}
}

pub fn build_simple_path(cx: &Ctx<'_>, block: Option<BlockId>) -> JList<BlockId> {
	let Some(block) = block else {
		return JList::empty_list();
	};
	let mut list = JList::new();
	if BlockNode::get_clean_successors(cx, block).len() >= 2 {
		return JList::empty_list();
	}
	list.add(block);

	let mut current_block = get_next_block(cx, block);
	while let Some(cb) = current_block {
		if !(BlockNode::get_clean_successors(cx, cb).len() < 2 && BlockNode::get_predecessors(cx, cb).len() == 1) {
			break;
		}
		list.add(cb);
		current_block = get_next_block(cx, cb);
	}
	list
}

/// Set 'SKIP' flag for all synthetic predecessors from start block.
pub fn skip_pred_synthetic_paths(cx: &mut Ctx<'_>, block: BlockId) {
	let preds: Vec<BlockId> = BlockNode::get_predecessors(cx, block).to_vec();
	for pred in preds {
		let matches = {
			let p = &cx.body().blocks[pred];
			p.contains_a_flag(AFlag::SYNTHETIC)
				&& !p.contains_a_flag(AFlag::EXC_TOP_SPLITTER)
				&& !p.contains_a_flag(AFlag::EXC_BOTTOM_SPLITTER)
		} && BlockNode::get_instructions(cx, pred).is_empty();
		if matches {
			cx.body_mut().blocks[pred].add_a_flag(AFlag::DONT_GENERATE);
			skip_pred_synthetic_paths(cx, pred);
		}
	}
}

/// Follow empty blocks and return end of path block (first not empty).
/// Return start block if no such path.
pub fn follow_empty_path_block_node(cx: &Ctx<'_>, start: BlockId) -> BlockId {
	follow_empty_path_block_node_boolean(cx, start, false)
}

/// Java `Boolean reverse` (boxed; no Java caller passes null).
pub fn follow_empty_path_block_node_boolean(cx: &Ctx<'_>, start: BlockId, reverse: bool) -> BlockId {
	follow_empty_path_block_node_boolean_boolean(cx, start, reverse, true)
}

pub fn follow_empty_path_block_node_boolean_boolean(cx: &Ctx<'_>, start: BlockId, reverse: bool, clean_only: bool) -> BlockId {
	let mut start = start;
	loop {
		let next = get_next_block_on_empty_path_block_node_boolean_boolean(cx, start, reverse, clean_only);
		let Some(next) = next else {
			return start;
		};
		start = next;
	}
}

pub fn follow_empty_up_path_within_set_block_node_collection(
	cx: &Ctx<'_>,
	start: BlockId,
	traversable_blocks: &[BlockId],
) -> JList<BlockId> {
	// Java `new LinkedList<>()`
	let mut results = JList::new();
	follow_empty_up_path_within_set_list_block_node_collection_collection(
		cx,
		&mut results,
		start,
		traversable_blocks,
		&mut HashSet::new(),
	);
	results
}

/// `traversedBlocks` is the `HashSet` created by the 2-arg overload (its only Java caller).
pub fn follow_empty_up_path_within_set_list_block_node_collection_collection(
	cx: &Ctx<'_>,
	results: &mut JList<BlockId>,
	start: BlockId,
	traversable_blocks: &[BlockId],
	traversed_blocks: &mut HashSet<BlockId>,
) {
	let mut start = start;
	let predecessors: JList<BlockId> =
		list_utils::filter(BlockNode::get_predecessors(cx, start), |&b| list_contains_block(cx, traversable_blocks, b));
	for &predecessor in predecessors.iter() {
		if !list_contains_block(cx, traversable_blocks, predecessor) || traversed_blocks.contains(&predecessor) {
			continue;
		}
		traversed_blocks.add(predecessor);
		if BlockNode::get_instructions(cx, predecessor).is_empty() {
			follow_empty_up_path_within_set_list_block_node_collection_collection(
				cx,
				results,
				start,
				traversable_blocks,
				traversed_blocks,
			);
		} else {
			results.add(predecessor);
		}
		start = predecessor;
	}
	let _ = start;
}

pub fn visit_blocks_on_empty_path_block_node_consumer(cx: &Ctx<'_>, start: BlockId, visitor: impl FnMut(&Ctx<'_>, BlockId)) {
	visit_blocks_on_empty_path_block_node_consumer_boolean(cx, start, visitor, false);
}

pub fn visit_blocks_on_empty_path_block_node_consumer_boolean(
	cx: &Ctx<'_>,
	start: BlockId,
	mut visitor: impl FnMut(&Ctx<'_>, BlockId),
	reverse: bool,
) {
	let mut start = start;
	loop {
		let next = get_next_block_on_empty_path_block_node_boolean(cx, start, reverse);
		let Some(next) = next else {
			return;
		};
		visitor(cx, next);
		start = next;
	}
}

#[allow(dead_code)]
fn get_next_block_on_empty_path_block_node(cx: &Ctx<'_>, block: BlockId) -> Option<BlockId> {
	get_next_block_on_empty_path_block_node_boolean(cx, block, false)
}

fn get_next_block_on_empty_path_block_node_boolean(cx: &Ctx<'_>, block: BlockId, reverse: bool) -> Option<BlockId> {
	get_next_block_on_empty_path_block_node_boolean_boolean(cx, block, reverse, true)
}

fn get_next_block_on_empty_path_block_node_boolean_boolean(
	cx: &Ctx<'_>,
	block: BlockId,
	reverse: bool,
	clean_only: bool,
) -> Option<BlockId> {
	if !BlockNode::get_instructions(cx, block).is_empty()
		|| (!reverse && BlockNode::get_predecessors(cx, block).len() > 1)
		|| (reverse && BlockNode::get_clean_successors(cx, block).len() > 1)
	{
		return None;
	}
	let next_blocks = if reverse {
		BlockNode::get_predecessors(cx, block)
	} else if clean_only {
		BlockNode::get_clean_successors(cx, block)
	} else {
		BlockNode::get_successors(cx, block)
	};
	if next_blocks.len() != 1 {
		return None;
	}
	Some(next_blocks[0])
}

/// Return true if on path from start to end no instructions and no branches.
pub fn is_empty_simple_path(cx: &Ctx<'_>, start: BlockId, end: BlockId) -> bool {
	if start == end && BlockNode::get_instructions(cx, start).is_empty() {
		return true;
	}
	if !BlockNode::get_instructions(cx, start).is_empty() || BlockNode::get_clean_successors(cx, start).len() != 1 {
		return false;
	}
	let mut block = get_next_block(cx, start);
	while let Some(b) = block {
		if !(b != end
			&& BlockNode::get_clean_successors(cx, b).len() < 2
			&& BlockNode::get_predecessors(cx, b).len() == 1
			&& BlockNode::get_instructions(cx, b).is_empty())
		{
			break;
		}
		block = get_next_block(cx, b);
	}
	block == Some(end)
}

/// Return predecessor of synthetic block or same block otherwise.
pub fn skip_synthetic_predecessor(cx: &Ctx<'_>, block: BlockId) -> BlockId {
	if BlockNode::is_synthetic(cx, block)
		&& BlockNode::get_instructions(cx, block).is_empty()
		&& BlockNode::get_predecessors(cx, block).len() == 1
	{
		return BlockNode::get_predecessors(cx, block)[0];
	}
	block
}

pub fn is_all_blocks_empty(cx: &Ctx<'_>, blocks: &[BlockId]) -> bool {
	if utils::is_empty_collection(Some(blocks)) {
		return true;
	}
	for &block in blocks {
		if !BlockNode::get_instructions(cx, block).is_empty() {
			return false;
		}
	}
	true
}

pub fn collect_all_insns(cx: &Ctx<'_>, blocks: &[BlockId]) -> JList<InsnId> {
	let mut insns = JList::new();
	for &block in blocks {
		insns.add_all(BlockNode::get_instructions(cx, block).iter().copied());
	}
	insns
}

/// Return limited number of instructions from method.
/// Return empty list if method contains more than limit.
pub fn collect_insns_with_limit(cx: &Ctx<'_>, blocks: &[BlockId], limit: i32) -> JList<InsnId> {
	// Java `new ArrayList<>(limit)`: negative capacity throws.
	if limit < 0 {
		let mut sb = JStrBuilder::new();
		sb.append_str("Illegal Capacity: ");
		sb.append_str(&limit.to_string());
		throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, sb.build()));
	}
	let mut insns = JList::with_capacity(limit as usize);
	for &block in blocks {
		let block_insns = BlockNode::get_instructions(cx, block);
		let block_size = block_insns.len() as i32;
		if block_size == 0 {
			continue;
		}
		if (insns.len() as i32).wrapping_add(block_size) > limit {
			return JList::empty_list();
		}
		insns.add_all(block_insns.iter().copied());
	}
	insns
}

/// Return insn if it is only one instruction in this method. Return null otherwise.
pub fn get_only_one_insn_from_mth(cx: &Ctx<'_>, mth: MethodId) -> Option<InsnId> {
	if MethodNode::is_no_code(&*cx.root, mth) {
		return None;
	}
	let mut insn: Option<InsnId> = None;
	for &block in basic_blocks(cx, mth) {
		let block_insns = BlockNode::get_instructions(cx, block);
		let block_size = block_insns.len();
		if block_size == 0 {
			continue;
		}
		if block_size > 1 {
			return None;
		}
		if insn.is_some() {
			return None;
		}
		insn = Some(block_insns[0]);
	}
	insn
}

pub fn is_first_insn(cx: &Ctx<'_>, mth: MethodId, insn: InsnId) -> bool {
	let start_block = follow_empty_path_block_node(cx, enter_block(cx, mth));
	// JAVA: `startBlock != null` always true — followEmptyPath returns its non-null argument or a
	// successor taken from a list.
	if !BlockNode::get_instructions(cx, start_block).is_empty() {
		return BlockNode::get_instructions(cx, start_block)[0] == insn;
	}
	// handle branching with empty blocks
	let block = get_block_by_insn_method_node_insn_node(cx, mth, Some(insn));
	let Some(block) = block else {
		let mut sb = JStrBuilder::new();
		sb.append_str("Insn not found in method: ");
		sb.append(&InsnNode::to_jstring(cx, insn));
		throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
	};
	if BlockNode::get_instructions(cx, block)[0] != insn {
		return false;
	}
	let all_paths_blocks = get_all_paths_blocks(cx, enter_block(cx, mth), block);
	for &path_block in all_paths_blocks.iter() {
		if !BlockNode::get_instructions(cx, path_block).is_empty() && path_block != block {
			return false;
		}
	}
	true
}

/// Replace insn by index i in block,
/// for proper copy attributes, assume attributes are not overlap
pub fn replace_insn_method_node_block_node_int_insn_node(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId, i: i32, insn: InsnId) {
	let prev_insn = BlockNode::get_instructions(cx, block)[i as usize];
	InsnNode::copy_attributes_from_insn_node(cx, insn, prev_insn);
	InsnNode::inherit_metadata(cx, insn, prev_insn);
	let prev_offset = InsnNode::get_offset(cx, prev_insn);
	InsnNode::set_offset(cx, insn, prev_offset);
	BlockNode::get_instructions_mut(cx, block).set(i as usize, insn);

	let result = InsnNode::get_result(cx, insn);
	let prev_result = InsnNode::get_result(cx, prev_insn);
	let same = match (result, prev_result) {
		(Some(result), Some(prev_result)) => RegisterArg::same_reg_and_s_var(cx, result, prev_result),
		_ => false,
	};
	if same {
		// Don't unbind result for same register.
		// Unbind will remove arg from PHI and not add it back on rebind.
		insn_remover::unbind_all_args(cx, Some(mth), prev_insn);
	} else {
		insn_remover::unbind_insn(cx, Some(mth), prev_insn);
	}
	InsnNode::rebind_args(cx, insn);
}

pub fn replace_insn_method_node_block_node_insn_node_insn_node(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	block: BlockId,
	old_insn: InsnId,
	new_insn: InsnId,
) -> bool {
	let size = BlockNode::get_instructions(cx, block).len();
	for i in 0..size {
		let instruction = BlockNode::get_instructions(cx, block)[i];
		if instruction == old_insn {
			replace_insn_method_node_block_node_int_insn_node(cx, mth, block, i as i32, new_insn);
			return true;
		}
	}
	false
}

pub fn remove_instructions(cx: &mut Ctx<'_>, blocks: &[BlockRef]) {
	for block in blocks {
		BlockRef::get_instructions_mut(cx, block.clone()).clear();
	}
}

pub fn insert_before_insn(cx: &mut Ctx<'_>, block: BlockId, insn: InsnId, new_insn: InsnId) -> bool {
	let index = get_insn_index_in_block(cx, block, insn);
	if index == -1 {
		return false;
	}
	BlockNode::get_instructions_mut(cx, block).insert(index as usize, new_insn);
	true
}

pub fn insert_after_insn(cx: &mut Ctx<'_>, block: BlockId, insn: InsnId, new_insn: InsnId) -> bool {
	let index = get_insn_index_in_block(cx, block, insn);
	if index == -1 {
		return false;
	}
	BlockNode::get_instructions_mut(cx, block).insert((index + 1) as usize, new_insn);
	true
}

pub fn get_insn_index_in_block(cx: &Ctx<'_>, block: BlockId, insn: InsnId) -> i32 {
	let instructions = BlockNode::get_instructions(cx, block);
	let size = instructions.len();
	for i in 0..size {
		if instructions[i] == insn {
			return i as i32;
		}
	}
	-1
}

pub fn replace_insn_method_node_insn_node_insn_node(cx: &mut Ctx<'_>, mth: MethodId, old_insn: InsnId, new_insn: InsnId) -> bool {
	// Java for-each over `mth.getBasicBlocks()`; replaceInsn never changes the block list, so
	// the live list is walked by index (24f C1).
	let mut w = LiveWalk::new();
	while let Some(block) = w.next(basic_blocks(cx, mth)) {
		if replace_insn_method_node_block_node_insn_node_insn_node(cx, mth, block, old_insn, new_insn) {
			return true;
		}
	}
	false
}

pub fn get_top_splitter_for_handler(cx: &Ctx<'_>, handler_block: BlockId) -> BlockId {
	let block = get_block_with_flag(cx, BlockNode::get_predecessors(cx, handler_block), AFlag::EXC_TOP_SPLITTER);
	let Some(block) = block else {
		let mut sb = JStrBuilder::new();
		sb.append_str("Can't find top splitter block for handler:");
		sb.append(&BlockNode::to_jstring(cx, handler_block));
		throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
	};
	block
}

/// Return out block of try catch, by finding where try branch meets catch branch.
/// It traverse domFrontier start from handler block, find the first frontier
/// whose predecessor is try end.
/// <br>
/// It could return null if they never meets, but this doesn't mean that catch
/// ends at the method exit.
/// (see TestSwitchWithTryCatch and ExcHandlersRegionMaker#processExcHandler).
pub fn get_try_and_handler_cross_block(cx: &Ctx<'_>, mth: MethodId, handler: HandlerId) -> Option<BlockId> {
	let start = ExceptionHandler::get_handler_block(cx, handler).expect("NPE: handler.getHandlerBlock()");
	let top_splitter = get_top_splitter_for_handler(cx, start);
	let try_block = ExceptionHandler::get_try_block(cx, handler).expect("NPE: handler.getTryBlock()");
	let all_handlers: Vec<HandlerId> = TryCatchBlockAttr::get_handlers(cx, try_block).to_vec();
	let mut handler_exits_candidate: Vec<BlockId> =
		bit_set_to_blocks(cx, mth, BlockNode::get_dom_frontier(cx, start)).into_items();
	let mut visited = new_blocks_bit_set(cx, mth);
	while !handler_exits_candidate.is_empty() {
		let frontier = handler_exits_candidate.remove(0);
		if visited.get_int(BlockNode::get_pos(cx, frontier)) {
			continue;
		}
		visited.set_int(BlockNode::get_pos(cx, frontier));
		// In some cases, handler's domFrontier is in the half of catch block
		// instead of the end, so we need to make sure frontier's predecessor
		// comes from try branch end:
		// 1. not from handler branch, doesn't exist path from handler to pred
		// 2. from try branch, exists path from topSplitter to pred
		// 3. skip method exit
		for &pred in BlockNode::get_predecessors(cx, frontier) {
			let pred_from_handler = all_handlers.iter().any(|&h| {
				let h_block = ExceptionHandler::get_handler_block(cx, h).expect("NPE: h.getHandlerBlock()");
				is_path_exists_block_node_block_node(cx, h_block, pred)
			});
			if !pred_from_handler
				&& is_path_exists_block_node_block_node(cx, top_splitter, pred)
				&& Some(frontier) != MethodNode::get_exit_block(cx, mth)
			{
				return Some(frontier);
			}
		}
		// if not found, add this frontier's frontier to candidate list
		handler_exits_candidate.extend(bit_set_to_blocks(cx, mth, BlockNode::get_dom_frontier(cx, frontier)).into_items());
	}
	None
}

pub fn get_block_with_flag(cx: &Ctx<'_>, blocks: &[BlockId], flag: AFlag) -> Option<BlockId> {
	for &block in blocks {
		if cx.body().blocks[block].contains_a_flag(flag) {
			return Some(block);
		}
	}
	None
}

pub fn get_catch_attr_for_insn(cx: &Ctx<'_>, mth: MethodId, insn: InsnId) -> Option<AttrRef<CatchAttr>> {
	let catch_attr = cx.body().insns[insn].get::<CatchAttr>(&a_type::EXC_CATCH);
	if catch_attr.is_some() {
		return catch_attr;
	}
	let block = get_block_by_insn_method_node_insn_node(cx, mth, Some(insn));
	let Some(block) = block else {
		return None;
	};
	cx.body().blocks[block].get::<CatchAttr>(&a_type::EXC_CATCH)
}

pub fn is_equal_paths(cx: &Ctx<'_>, b1: Option<BlockId>, b2: Option<BlockId>) -> bool {
	if b1 == b2 {
		return true;
	}
	let (Some(b1), Some(b2)) = (b1, b2) else {
		return false;
	};
	is_equal_return_blocks(cx, b1, b2) || is_empty_synthetic_path(cx, b1, b2) || is_duplicate_block_path(cx, b1, b2)
}

fn is_empty_synthetic_path(cx: &Ctx<'_>, b1: BlockId, b2: BlockId) -> bool {
	let n1 = follow_empty_path_block_node(cx, b1);
	let n2 = follow_empty_path_block_node(cx, b2);
	n1 == n2 || is_equal_return_blocks(cx, n1, n2)
}

pub fn is_equal_return_blocks(cx: &Ctx<'_>, b1: BlockId, b2: BlockId) -> bool {
	if !BlockNode::is_return_block(cx, b1) || !BlockNode::is_return_block(cx, b2) {
		return false;
	}
	let b1_insns = BlockNode::get_instructions(cx, b1);
	let b2_insns = BlockNode::get_instructions(cx, b2);
	if b1_insns.len() != 1 || b2_insns.len() != 1 {
		return false;
	}
	let i1 = b1_insns[0];
	let i2 = b2_insns[0];
	if InsnNode::get_args_count(cx, i1) != InsnNode::get_args_count(cx, i2) {
		return false;
	}
	if InsnNode::get_args_count(cx, i1) == 0 {
		return true;
	}
	let first_arg = InsnNode::get_arg(cx, i1, 0);
	let second_arg = InsnNode::get_arg(cx, i2, 0);
	if InsnArg::is_same_const(cx, first_arg, second_arg) {
		return true;
	}
	if cx.body().insns[i1].get_source_line() != cx.body().insns[i2].get_source_line() {
		return false;
	}
	InsnArg::java_equals(cx, first_arg, second_arg)
}

pub fn is_duplicate_block_path(cx: &Ctx<'_>, first: BlockId, second: BlockId) -> bool {
	if BlockNode::get_successors(cx, first).len() == 1
		&& BlockNode::get_successors(cx, second).len() == 1
		&& BlockNode::java_equals(cx, BlockNode::get_successors(cx, first)[0], BlockNode::get_successors(cx, second)[0])
	{
		return is_same_insns_blocks(cx, first, second);
	}
	false
}

pub fn is_same_insns_blocks(cx: &Ctx<'_>, first: BlockId, second: BlockId) -> bool {
	let first_insns = BlockNode::get_instructions(cx, first);
	let second_insns = BlockNode::get_instructions(cx, second);
	if first_insns.len() != second_insns.len() {
		return false;
	}
	let len = first_insns.len();
	for i in 0..len {
		let first_insn = first_insns[i];
		let second_insn = second_insns[i];
		if !is_insn_deep_equals(cx, first_insn, second_insn) {
			return false;
		}
	}
	true
}

fn is_insn_deep_equals(cx: &Ctx<'_>, first: InsnId, second: InsnId) -> bool {
	if first == second {
		return true;
	}
	InsnNode::is_same(cx, first, second)
		&& args_list_equals(cx, InsnNode::get_arguments(cx, first), InsnNode::get_arguments(cx, second))
		&& result_is_same_reg(cx, InsnNode::get_result(cx, first), InsnNode::get_result(cx, second))
}

/// `Objects.equals(List<InsnArg>, List<InsnArg>)` → `AbstractList.equals`: same size and
/// element-wise `e1.equals(e2)` (both lists are never null: `InsnNode.arguments` is final).
fn args_list_equals(cx: &Ctx<'_>, a: &[ArgId], b: &[ArgId]) -> bool {
	if a.len() != b.len() {
		return false;
	}
	a.iter().zip(b.iter()).all(|(&x, &y)| InsnArg::java_equals(cx, x, y))
}

fn result_is_same_reg(cx: &Ctx<'_>, first: Option<ArgId>, second: Option<ArgId>) -> bool {
	let (Some(first), Some(second)) = (first, second) else {
		return first == second;
	};
	RegisterArg::get_reg_num(cx, first) == RegisterArg::get_reg_num(cx, second)
}

#[cfg(test)]
mod clean_reach_tests {
	//! PORTING.md 29 H1 / H3: `CleanReach`, `AnyReach`, `CleanPathToAny`,
	//! `get_bottom_block_list_with_reaches` and `region_utils::has_path_through_block_reach`
	//! against the original Java-ported functions on random CFGs.
	use super::*;
	use crate::api::jadx_args::JadxArgs;
	use crate::core::dex::nodes::root_node::RootNode;
	use crate::ir::context::{MethodBody, Unit};
	use crate::core::dex::nodes::i_container::Container;
	use crate::core::dex::regions::region::Region;
	use crate::ir::{ClassId, Epoch, UnitId};

	struct Rng(u64);
	impl Rng {
		fn next(&mut self) -> u64 {
			self.0 ^= self.0 << 13;
			self.0 ^= self.0 >> 7;
			self.0 ^= self.0 << 17;
			self.0
		}
		fn below(&mut self, n: u64) -> u64 {
			self.next() % n
		}
	}

	#[derive(Clone, Copy)]
	enum Defect {
		None,
		NullDoms,
		EmptyKindDoms,
		NullClean,
		DupPos,
		NegPos,
	}

	/// Outcome of one query: the answer, or the panic message.
	fn outcome<T>(f: impl FnOnce() -> T) -> Result<T, String> {
		std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|e| {
			if let Some(s) = e.downcast_ref::<&str>() {
				s.to_string()
			} else if let Some(s) = e.downcast_ref::<String>() {
				s.clone()
			} else {
				"<non-string panic>".to_string()
			}
		})
	}

	/// Checks run on one random graph: `(rng, cx, blocks, n) -> (checked, thrown)`.
	type Check = fn(&mut Rng, &Ctx<'_>, &[BlockId], i32) -> (usize, usize);

	fn run_graph(rng: &mut Rng, defect: Defect) -> (usize, usize) {
		run_graph_with(rng, defect, check_clean_reach)
	}

	#[allow(deprecated)]
	fn run_graph_with(rng: &mut Rng, defect: Defect, check: Check) -> (usize, usize) {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let m = MethodId(0);
		let mut unit = Unit::new(UnitId(0), ClassId(0));
		unit.put_body(&mut root.arenas.method_body_slot, m, Some(Box::new(MethodBody::new(Epoch(0)))));
		let mut cx = Ctx::new(&mut root, &mut unit, Some(m));

		let n = 1 + rng.below(40) as i32;
		let blocks: Vec<BlockId> = (0..n).map(|i| BlockNode::new(&mut cx, i, i, i)).collect();
		let density = 1 + rng.below(4);
		for &b in &blocks {
			let deg = rng.below(density + 1);
			for _ in 0..deg {
				// self loops and duplicate edges included
				let t = blocks[rng.below(n as u64) as usize];
				BlockNode::get_successors_mut(&mut cx, b).add(t);
			}
			if rng.below(8) == 0 {
				BlockNode::get_successors_mut(&mut cx, b).add(b);
			}
		}
		for &b in &blocks {
			let null_clean = matches!(defect, Defect::NullClean) && rng.below(6) == 0;
			if !null_clean {
				BlockNode::update_clean_successors(&mut cx, b);
			}
			let doms = match defect {
				Defect::NullDoms if rng.below(5) == 0 => None,
				Defect::EmptyKindDoms if rng.below(5) == 0 => Some(BitSet::new_empty_kind()),
				_ => {
					let mut d = BitSet::new();
					let k = rng.below(4);
					for _ in 0..k {
						d.set_int(rng.below(n as u64 + 2) as i32);
					}
					if rng.below(2) == 0 {
						d.set_int(BlockNode::get_pos(&cx, b));
					}
					Some(d)
				}
			};
			BlockNode::set_doms(&mut cx, b, doms);
		}
		match defect {
			Defect::DupPos if n > 1 => {
				let b = blocks[rng.below(n as u64) as usize];
				BlockNode::set_pos(&mut cx, b, rng.below(n as u64) as i32);
			}
			Defect::NegPos => {
				let b = blocks[rng.below(n as u64) as usize];
				BlockNode::set_pos(&mut cx, b, -1);
			}
			_ => {}
		}
		// `mth.getBasicBlocks()`: mostly every block; sometimes one is missing, listed twice, or
		// the list is null (`CleanPathToAny` must then decline)
		let mut list: Vec<BlockId> = blocks.clone();
		match rng.below(10) {
			0 => {
				list.remove(rng.below(n as u64) as usize);
			}
			1 => list.push(blocks[rng.below(n as u64) as usize]),
			_ => {}
		}
		cx.body_mut().basic_blocks = if rng.below(20) == 0 { None } else { Some(JList::from(list)) };
		// regions for `has_path_through_block_reach`: sub-blocks are blocks (repeats allowed) and
		// earlier regions (acyclic)
		let nr = rng.below(8) as usize;
		let mut regions: Vec<crate::ir::RegionId> = Vec::with_capacity(nr);
		for _ in 0..nr {
			let r = Region::new_opt(&mut cx, None);
			for _ in 0..rng.below(5) {
				let c = if !regions.is_empty() && rng.below(3) == 0 {
					Container::AbstractRegion(regions[rng.below(regions.len() as u64) as usize])
				} else {
					Container::BlockNode(blocks[rng.below(n as u64) as usize])
				};
				Region::get_sub_blocks_mut(&mut cx, r).push(c);
			}
			regions.push(r);
		}

		check(rng, &cx, &blocks, n)
	}

	fn check_clean_reach(_rng: &mut Rng, cx: &Ctx<'_>, blocks: &[BlockId], n: i32) -> (usize, usize) {
		let mut checked = 0;
		let mut thrown = 0;
		for &start in blocks {
			let reach = CleanReach::new(cx, start);
			for &end in blocks {
				let expected = outcome(|| is_path_exists_block_node_block_node(cx, start, end));
				let actual = outcome(|| reach.is_path_exists(cx, end));
				assert_eq!(actual, expected, "start {start:?} end {end:?} n {n}");
				checked += 1;
				thrown += expected.is_err() as usize;
			}
		}
		(checked, thrown)
	}

	/// PORTING.md 29 H3: `AnyReach::is_any_path_exists` against `is_any_path_exists`, every pair.
	fn check_any_reach(_rng: &mut Rng, cx: &Ctx<'_>, blocks: &[BlockId], n: i32) -> (usize, usize) {
		let mut checked = 0;
		let mut thrown = 0;
		for &start in blocks {
			let reach = AnyReach::new(cx, start);
			for &end in blocks {
				let expected = outcome(|| is_any_path_exists(cx, start, end));
				let actual = outcome(|| reach.is_any_path_exists(cx, end));
				assert_eq!(actual, expected, "start {start:?} end {end:?} n {n}");
				checked += 1;
				thrown += expected.is_err() as usize;
			}
		}
		(checked, thrown)
	}

	/// PORTING.md 29 H3: `CleanPathToAny` against Java's `for (t : targets) if (isPathExists(start,
	/// t)) ..` loop. Returns (queries answered, queries declined); every answer must match a loop
	/// that did not throw.
	fn check_path_to_any(rng: &mut Rng, cx: &Ctx<'_>, blocks: &[BlockId], n: i32) -> (usize, usize) {
		let mut answered = 0;
		let mut declined = 0;
		for _ in 0..6 {
			// targets: a random subset (possibly empty), in a random order (Java HashSet order is
			// arbitrary)
			let mut targets: Vec<BlockId> = blocks.iter().copied().filter(|_| rng.below(3) == 0).collect();
			for i in (1..targets.len()).rev() {
				targets.swap(i, rng.below(i as u64 + 1) as usize);
			}
			let any = CleanPathToAny::new(cx, targets.iter().copied());
			for &start in blocks {
				let java = outcome(|| {
					for &t in &targets {
						if is_path_exists_block_node_block_node(cx, start, t) {
							return true;
						}
					}
					false
				});
				match any.any_path_exists(cx, start) {
					Some(answer) => {
						assert_eq!(Ok(answer), java, "start {start:?} targets {targets:?} n {n}");
						answered += 1;
					}
					None => declined += 1,
				}
			}
		}
		(answered, declined)
	}

	/// PORTING.md 29 H3: `get_bottom_block_list_with_reaches` against `get_bottom_block_list` on
	/// random lists (duplicates included), with reaches for a random prefix.
	fn check_bottom_block(rng: &mut Rng, cx: &Ctx<'_>, blocks: &[BlockId], n: i32) -> (usize, usize) {
		let mut checked = 0;
		let mut thrown = 0;
		for _ in 0..12 {
			let len = 1 + rng.below(8) as usize;
			let list: Vec<BlockId> = (0..len).map(|_| blocks[rng.below(n as u64) as usize]).collect();
			let prefix = rng.below(len as u64 + 1) as usize;
			let reaches: Vec<AnyReach<'_>> = list[..prefix].iter().map(|&b| AnyReach::new(cx, b)).collect();
			let expected = outcome(|| get_bottom_block_list(cx, &list));
			let actual = outcome(|| get_bottom_block_list_with_reaches(cx, &list, &reaches));
			assert_eq!(actual, expected, "list {list:?} prefix {prefix} n {n}");
			checked += 1;
			thrown += expected.is_err() as usize;
		}
		(checked, thrown)
	}

	/// PORTING.md 29 H3: `region_utils::has_path_through_block_reach` against
	/// `has_path_through_block`, for every (start, block or region container).
	fn check_path_through_block(_rng: &mut Rng, cx: &Ctx<'_>, blocks: &[BlockId], n: i32) -> (usize, usize) {
		use crate::core::utils::region_utils::{has_path_through_block, has_path_through_block_reach};
		let mut conts: Vec<Container> = blocks.iter().map(|&b| Container::BlockNode(b)).collect();
		conts.extend(cx.body().regions.ids().map(Container::AbstractRegion));
		let mut checked = 0;
		let mut thrown = 0;
		for &start in blocks {
			let reach = CleanReach::new(cx, start);
			for &cont in &conts {
				let expected = outcome(|| has_path_through_block(cx, start, cont));
				let actual = outcome(|| has_path_through_block_reach(cx, &reach, cont));
				assert_eq!(actual, expected, "start {start:?} cont {cont:?} n {n}");
				checked += 1;
				thrown += expected.is_err() as usize;
			}
		}
		(checked, thrown)
	}

	#[test]
	fn path_through_block_reach_matches_java() {
		let hook = std::panic::take_hook();
		std::panic::set_hook(Box::new(|_| {}));
		let mut rng = Rng(0xA54F_F53A_5F1D_36F1);
		let mut total = 0;
		for _ in 0..1500 {
			let (checked, thrown) = run_graph_with(&mut rng, Defect::None, check_path_through_block);
			assert_eq!(thrown, 0);
			total += checked;
		}
		assert!(total > 100_000);
		for defect in [Defect::NullDoms, Defect::EmptyKindDoms, Defect::NullClean, Defect::DupPos, Defect::NegPos] {
			for _ in 0..400 {
				run_graph_with(&mut rng, defect, check_path_through_block);
			}
		}
		std::panic::set_hook(hook);
	}

	#[test]
	fn any_reach_matches_dfs_on_random_cfgs() {
		let mut rng = Rng(0x2545_F491_4F6C_DD1D);
		let mut total = 0;
		for _ in 0..1500 {
			let (checked, thrown) = run_graph_with(&mut rng, Defect::None, check_any_reach);
			assert_eq!(thrown, 0);
			total += checked;
		}
		assert!(total > 100_000);
	}

	#[test]
	fn any_reach_matches_dfs_with_defects() {
		let hook = std::panic::take_hook();
		std::panic::set_hook(Box::new(|_| {}));
		let mut rng = Rng(0x6A09_E667_F3BC_C908);
		for defect in [Defect::NullDoms, Defect::EmptyKindDoms, Defect::NullClean, Defect::DupPos, Defect::NegPos] {
			let mut thrown = 0;
			for _ in 0..400 {
				thrown += run_graph_with(&mut rng, defect, check_any_reach).1;
			}
			// null doms / negative pos make some original queries throw (`isAnyPathExists` never
			// reads `cleanSuccessors`)
			let throws = matches!(defect, Defect::NullDoms | Defect::NegPos);
			assert_eq!(thrown > 0, throws, "{}", defect as u8);
		}
		std::panic::set_hook(hook);
	}

	#[test]
	fn path_to_any_matches_java_loop() {
		let hook = std::panic::take_hook();
		std::panic::set_hook(Box::new(|_| {}));
		let mut rng = Rng(0xBB67_AE85_84CA_A73B);
		let (mut answered, mut declined) = (0, 0);
		for _ in 0..1500 {
			let (a, d) = run_graph_with(&mut rng, Defect::None, check_path_to_any);
			answered += a;
			declined += d;
		}
		// most graphs list every block, so most queries are answered
		assert!(answered > 50_000 && declined > 1_000, "answered {answered} declined {declined}");
		for defect in [Defect::NullDoms, Defect::EmptyKindDoms, Defect::NullClean, Defect::DupPos, Defect::NegPos] {
			for _ in 0..400 {
				run_graph_with(&mut rng, defect, check_path_to_any);
			}
		}
		std::panic::set_hook(hook);
	}

	#[test]
	fn bottom_block_with_reaches_matches_java() {
		let hook = std::panic::take_hook();
		std::panic::set_hook(Box::new(|_| {}));
		let mut rng = Rng(0x3C6E_F372_FE94_F82B);
		let mut total = 0;
		for _ in 0..1500 {
			let (checked, thrown) = run_graph_with(&mut rng, Defect::None, check_bottom_block);
			assert_eq!(thrown, 0);
			total += checked;
		}
		assert!(total > 10_000);
		for defect in [Defect::NullDoms, Defect::EmptyKindDoms, Defect::NullClean, Defect::DupPos, Defect::NegPos] {
			for _ in 0..400 {
				run_graph_with(&mut rng, defect, check_bottom_block);
			}
		}
		std::panic::set_hook(hook);
	}

	#[test]
	fn clean_reach_matches_dfs_on_random_cfgs() {
		let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
		let mut total = 0;
		for _ in 0..1500 {
			let (checked, thrown) = run_graph(&mut rng, Defect::None);
			assert_eq!(thrown, 0);
			total += checked;
		}
		assert!(total > 100_000);
	}

	#[test]
	fn clean_reach_matches_dfs_with_defects() {
		// silence the expected NPE / IOOBE panic messages
		let hook = std::panic::take_hook();
		std::panic::set_hook(Box::new(|_| {}));
		let mut rng = Rng(0xD1B5_4A32_D192_ED03);
		for defect in [Defect::NullDoms, Defect::EmptyKindDoms, Defect::NullClean, Defect::DupPos, Defect::NegPos] {
			let mut thrown = 0;
			for _ in 0..400 {
				thrown += run_graph(&mut rng, defect).1;
			}
			// null doms / null cleanSuccessors / negative pos make some original queries throw
			let throws = matches!(defect, Defect::NullDoms | Defect::NullClean | Defect::NegPos);
			assert_eq!(thrown > 0, throws);
		}
		std::panic::set_hook(hook);
	}
}

#[cfg(test)]
mod c4_tests {
	use super::BlockCidSet;

	/// PORTING.md 31 b) C4: `BlockCidSet` membership equals a scan of the cid list (the old
	/// `list.contains` by cid equality), with inserts, repeats, negatives, large cids and clear.
	#[test]
	fn c4_cid_set_matches_list_scan() {
		let mut rng: u64 = 0x9e37_79b9_7f4a_7c15;
		let mut next = || {
			rng ^= rng << 13;
			rng ^= rng >> 7;
			rng ^= rng << 17;
			rng
		};
		for round in 0..200 {
			let mut set = BlockCidSet::new();
			let mut list: Vec<i32> = Vec::new();
			for step in 0..300 {
				let r = next();
				let cid: i32 = match r % 10 {
					0 => -(((r >> 8) % 5) as i32) - 1,
					1 => ((r >> 8) % 100_000) as i32,
					_ => ((r >> 8) % 200) as i32,
				};
				assert_eq!(set.contains(cid), list.contains(&cid), "round {round} step {step} cid {cid}");
				if r % 3 != 0 {
					set.insert(cid);
					list.push(cid);
				}
				if r % 97 == 0 {
					set.clear();
					list.clear();
				}
			}
		}
	}
	/// PORTING.md 31 c (review of 31 b C3 / C4): `collectAllSuccessorsUntil` with the borrowed
	/// body and the cid set gives the same list and calls the stop condition on the same blocks
	/// in the same order as the Java-shaped walk (`list.contains` by `BlockNode.equals`, the
	/// successor accessors), on random graphs with self loops, duplicate edges and repeated cids.
	#[test]
	#[allow(deprecated)]
	fn c4_collect_all_successors_until_same_as_list_walk() {
		use super::*;
		use crate::api::jadx_args::JadxArgs;
		use crate::core::dex::nodes::root_node::RootNode;
		use crate::ir::context::Unit;
		use crate::ir::{ClassId, Epoch, UnitId};

		fn old_walk(
			cx: &Ctx<'_>,
			blocks: &mut JList<BlockId>,
			current: BlockId,
			clean: bool,
			stop: &mut dyn FnMut(&Ctx<'_>, BlockId) -> bool,
		) {
			if list_contains_block(cx, blocks, current) {
				return;
			}
			blocks.add(current);
			if stop(cx, current) {
				return;
			}
			let successors: Vec<BlockId> = if clean {
				BlockNode::get_clean_successors(cx, current).to_vec()
			} else {
				BlockNode::get_successors(cx, current).to_vec()
			};
			for s in successors {
				old_walk(cx, blocks, s, clean, stop);
			}
		}

		let mut rng: u64 = 0x2545_f491_4f6c_dd1d;
		let mut next = |n: u64| {
			rng ^= rng << 13;
			rng ^= rng >> 7;
			rng ^= rng << 17;
			rng % n
		};
		for round in 0..300 {
			let mut root = RootNode::new_jadx_args(JadxArgs::new());
			let m = MethodId(0);
			let mut unit = Unit::new(UnitId(0), ClassId(0));
			unit.put_body(&mut root.arenas.method_body_slot, m, Some(Box::new(MethodBody::new(Epoch(0)))));
			let mut cx = Ctx::new(&mut root, &mut unit, Some(m));
			let n = 1 + next(40) as i32;
			// every fifth round: some blocks with cid 0 (distinct blocks equal by `BlockNode.equals`;
			// `BlockNode::new` allows a cid other than the arena index only for 0)
			let dup = round % 5 == 0;
			let blocks: Vec<BlockId> =
				(0..n).map(|i| { let cid = if dup && next(3) == 0 { 0 } else { i }; BlockNode::new(&mut cx, cid, i, i) }).collect();
			for &b in &blocks {
				for _ in 0..next(4) {
					let t = blocks[next(n as u64) as usize];
					BlockNode::get_successors_mut(&mut cx, b).add(t);
				}
			}
			for &b in &blocks {
				BlockNode::update_clean_successors(&mut cx, b);
			}
			let stop_mod = 2 + next(6) as i32;
			for clean in [false, true] {
				let start = blocks[next(n as u64) as usize];
				let mut calls_old: Vec<BlockId> = Vec::new();
				let mut expected = JList::new();
				old_walk(&cx, &mut expected, start, clean, &mut |c: &Ctx<'_>, b: BlockId| {
					calls_old.push(b);
					BlockNode::get_pos(c, b) % stop_mod == 0
				});
				let mut calls_new: Vec<BlockId> = Vec::new();
				let actual = collect_all_successors_until_method_node_block_node_boolean_predicate(
					&cx,
					m,
					start,
					clean,
					|c: &Ctx<'_>, b: BlockId| {
						calls_new.push(b);
						BlockNode::get_pos(c, b) % stop_mod == 0
					},
				);
				let e: Vec<BlockId> = expected.iter().copied().collect();
				let a: Vec<BlockId> = actual.iter().copied().collect();
				assert_eq!(e, a, "round {round} clean {clean}");
				assert_eq!(calls_old, calls_new, "round {round} clean {clean}");
			}
		}
	}
}
