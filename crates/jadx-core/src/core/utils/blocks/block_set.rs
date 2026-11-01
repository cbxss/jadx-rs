// Ported from jadx-core/src/main/java/jadx/core/utils/blocks/BlockSet.java

//! BlockNode set implementation based on BitSet.
//!
//! `BlockSet` is a value type (`TYPES.tsv`) holding `mth: MethodId` and a `java.util.BitSet`.
//! Everything that reads blocks (`block.getPos()`, `mth.getBasicBlocks()`) takes `cx`.
//!
//! JAVA: `java.util.BitSet` — `crate::java::util::BitSet` is not yet in the shared core
//! (same gap as `empty_bit_set.rs`). Method names follow the OVERLOADS.tsv convention used there:
//! `new_int(nbits)`, `get_int`, `set_int`, `clear_int`, `clear`, `or`, `and`, `is_empty`,
//! `cardinality`, `next_set_bit`.

use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{BlockId, MethodId};
use crate::java::util::BitSet;
use crate::java::exceptions::NO_SUCH_ELEMENT_EXCEPTION;
use crate::java::{JList, JStr, JStrBuilder, JavaThrowable};

/// Java `public class BlockSet implements Iterable<BlockNode>`.
pub struct BlockSet {
	mth: MethodId,
	bs: BitSet,
}

/// `mth.getBasicBlocks()`; a null list NPEs at Java's use.
fn basic_blocks<'c>(cx: &'c Ctx<'_>, mth: MethodId) -> &'c [BlockId] {
	MethodNode::get_basic_blocks(cx, mth).expect("NPE: MethodNode.getBasicBlocks() is null")
}

impl BlockSet {
	/// Java `public static BlockSet empty(MethodNode mth)`.
	pub fn empty(cx: &Ctx<'_>, mth: MethodId) -> BlockSet {
		BlockSet::new(cx, mth)
	}

	/// Java `public static BlockSet from(MethodNode mth, Collection<BlockNode> blocks)`.
	pub fn from(cx: &Ctx<'_>, mth: MethodId, blocks: impl IntoIterator<Item = BlockId>) -> BlockSet {
		let mut new_bs = BlockSet::new(cx, mth);
		new_bs.add_all_collection(cx, blocks);
		new_bs
	}

	/// Java `public BlockSet(MethodNode mth)`.
	pub fn new(cx: &Ctx<'_>, mth: MethodId) -> BlockSet {
		let size = basic_blocks(cx, mth).len() as i32;
		BlockSet { mth, bs: BitSet::new_int(size) }
	}

	pub fn contains(&self, cx: &Ctx<'_>, block: BlockId) -> bool {
		self.bs.get_int(BlockNode::get_pos(cx, block))
	}

	pub fn add(&mut self, cx: &Ctx<'_>, block: BlockId) {
		self.bs.set_int(BlockNode::get_pos(cx, block));
	}

	/// Java `public void addAll(Collection<BlockNode> blocks)`.
	pub fn add_all_collection(&mut self, cx: &Ctx<'_>, blocks: impl IntoIterator<Item = BlockId>) {
		for block in blocks {
			self.add(cx, block);
		}
	}

	/// Java `public void addAll(BlockSet otherBlockSet)`.
	pub fn add_all_block_set(&mut self, other_block_set: &BlockSet) {
		self.bs.or(&other_block_set.bs);
	}

	/// Java `public void remove(BlockNode block)`.
	pub fn remove_block_node(&mut self, cx: &Ctx<'_>, block: BlockId) {
		self.bs.clear_int(BlockNode::get_pos(cx, block));
	}

	/// Java `public void remove(Collection<BlockNode> blocks)`.
	pub fn remove_collection(&mut self, cx: &Ctx<'_>, blocks: impl IntoIterator<Item = BlockId>) {
		for block in blocks {
			self.remove_block_node(cx, block);
		}
	}

	pub fn add_checked(&mut self, cx: &Ctx<'_>, block: BlockId) -> bool {
		let id = BlockNode::get_pos(cx, block);
		let state = self.bs.get_int(id);
		self.bs.set_int(id);
		state
	}

	pub fn contains_all(&self, cx: &Ctx<'_>, blocks: &[BlockId]) -> bool {
		for &block in blocks {
			if !self.contains(cx, block) {
				return false;
			}
		}
		true
	}

	pub fn intersects(&self, cx: &Ctx<'_>, blocks: &[BlockId]) -> bool {
		for &block in blocks {
			if self.contains(cx, block) {
				return true;
			}
		}
		false
	}

	pub fn intersect(&self, cx: &Ctx<'_>, blocks: &[BlockId]) -> BlockSet {
		let input = BlockSet::from(cx, self.mth, blocks.iter().copied());
		let mut result = BlockSet::new(cx, self.mth);
		let result_bs = &mut result.bs;
		result_bs.or(&self.bs);
		result_bs.and(&input.bs);
		result
	}

	pub fn is_empty(&self) -> bool {
		self.bs.is_empty()
	}

	pub fn size(&self) -> i32 {
		self.bs.cardinality()
	}

	/// Java `public void remove()`.
	pub fn remove(&mut self) {
		self.bs.clear();
	}

	/// Java `public @Nullable BlockNode getOne()`.
	pub fn get_one(&self, cx: &Ctx<'_>) -> Option<BlockId> {
		if self.bs.cardinality() == 1 {
			return Some(basic_blocks(cx, self.mth)[self.bs.next_set_bit(0) as usize]);
		}
		None
	}

	pub fn get_first(&self, cx: &Ctx<'_>) -> BlockId {
		// next_set_bit = -1 → index out of bounds panic (Java IndexOutOfBoundsException)
		let pos = self.bs.next_set_bit(0);
		basic_blocks(cx, self.mth)[pos as usize]
	}

	/// Java `@Override public void forEach(Consumer<? super BlockNode> consumer)`.
	/// The block list is re-read from `mth` each step (Java holds the live list).
	pub fn for_each(&self, cx: &mut Ctx<'_>, mut consumer: impl FnMut(&mut Ctx<'_>, BlockId)) {
		if self.bs.is_empty() {
			return;
		}
		let mut i = self.bs.next_set_bit(0);
		while i >= 0 {
			let block = basic_blocks(cx, self.mth)[i as usize];
			consumer(cx, block);
			i = self.bs.next_set_bit(i.wrapping_add(1));
		}
	}

	/// Java `@Override public @NotNull Iterator<BlockNode> iterator()`.
	pub fn iterator<'a>(&'a self, cx: &'a Ctx<'_>) -> BlockSetIterator<'a> {
		BlockSetIterator::new(&self.bs, self.size(), basic_blocks(cx, self.mth))
	}

	/// Java `@Override public Spliterator<BlockNode> spliterator()`:
	/// `Spliterators.spliterator(iterator, size, ORDERED | DISTINCT)` — a sized, ordered stream
	/// source; the Rust iterator reports the same exact size.
	pub fn spliterator<'a>(&'a self, cx: &'a Ctx<'_>) -> BlockSetIterator<'a> {
		let size = self.size();
		let iterator = BlockSetIterator::new(&self.bs, size, basic_blocks(cx, self.mth));
		iterator
	}

	pub fn to_list(&self, cx: &Ctx<'_>) -> JList<BlockId> {
		// JAVA: `bs == null || bs == EmptyBitSet.EMPTY` unreachable — `bs` is final and assigned
		// `new BitSet(..)` in the only constructor (never null, never the EmptyBitSet singleton);
		// Java would return Collections.emptyList() here.
		let size = self.bs.cardinality();
		if size == 0 {
			return JList::empty_list();
		}
		let mth_blocks = basic_blocks(cx, self.mth);
		let mut blocks = JList::with_capacity(size as usize);
		let mut i = self.bs.next_set_bit(0);
		while i >= 0 {
			blocks.add(mth_blocks[i as usize]);
			i = self.bs.next_set_bit(i.wrapping_add(1));
		}
		blocks
	}

	/// Java `toString()`: `toList().toString()` (AbstractCollection: `[e1, e2]`).
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let list = self.to_list(cx);
		let mut sb = JStrBuilder::new();
		sb.append_str("[");
		let mut first = true;
		for &block in list.iter() {
			if !first {
				sb.append_str(", ");
			}
			first = false;
			sb.append(&BlockNode::to_jstring(cx, block));
		}
		sb.append_str("]");
		sb.build()
	}
}

impl JavaToString for BlockSet {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

/// Java `private static final class BlockSetIterator implements Iterator<BlockNode>`.
pub struct BlockSetIterator<'a> {
	bs: &'a BitSet,
	size: i32,
	blocks: &'a [BlockId],

	cursor: i32,
	start: i32,
}

impl<'a> BlockSetIterator<'a> {
	pub fn new(bs: &'a BitSet, size: i32, blocks: &'a [BlockId]) -> BlockSetIterator<'a> {
		BlockSetIterator { bs, size, blocks, cursor: 0, start: 0 }
	}

	pub fn has_next(&self) -> bool {
		self.cursor != self.size
	}

	/// Java `next()`; `NoSuchElementException` is unchecked → unwinds.
	pub fn next(&mut self) -> BlockId {
		let pos = self.bs.next_set_bit(self.start);
		if pos == -1 {
			crate::java::exceptions::throw(JavaThrowable::without_message(&NO_SUCH_ELEMENT_EXCEPTION));
		}
		self.start = pos.wrapping_add(1);
		self.cursor = self.cursor.wrapping_add(1);
		self.blocks[pos as usize]
	}
}

/// for-each over a `BlockSet` (`hasNext()` / `next()`).
impl<'a> Iterator for BlockSetIterator<'a> {
	type Item = BlockId;

	fn next(&mut self) -> Option<BlockId> {
		if self.has_next() {
			Some(BlockSetIterator::next(self))
		} else {
			None
		}
	}

	fn size_hint(&self) -> (usize, Option<usize>) {
		let rem = self.size.wrapping_sub(self.cursor).max(0) as usize;
		(rem, Some(rem))
	}
}
