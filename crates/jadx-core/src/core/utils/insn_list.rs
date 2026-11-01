// Ported from jadx-core/src/main/java/jadx/core/utils/InsnList.java

//! Java `public final class InsnList implements Iterable<InsnNode>`.
//!
//! Value type (TYPES.tsv scope `value`, equality `identity`). Field per OWNERSHIP.tsv:
//! - `InsnList.list`: `List<InsnNode>` (final, `borrowed?`, body-value) -> `Vec<InsnId>`.
//!
//! `InsnNode` is an arena object, so Java `==` on it is `InsnId` equality.
//! The constructor takes the list by value (see `new`).

use crate::core::dex::nodes::block_node::BlockNode;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, InsnId};

pub struct InsnList {
	list: Vec<InsnId>,
}

impl InsnList {
	/// `public InsnList(List<InsnNode> list)`.
	///
	/// Java stores the caller's list by reference. Here the list is owned; the only caller
	/// (`CodeShrinkVisitor.shrinkBlock`) does not mutate the block's instructions while its
	/// `InsnList` is in use, so the aliasing is not observable there.
	pub fn new(list: Vec<InsnId>) -> InsnList {
		InsnList { list }
	}

	/// `public int getIndex(InsnNode insn)`.
	pub fn get_index_insn_node(&self, insn: InsnId) -> i32 {
		get_index_list_insn_node(&self.list, insn)
	}

	/// `public boolean contains(InsnNode insn)`.
	pub fn contains_insn_node(&self, insn: InsnId) -> bool {
		self.get_index_insn_node(insn) != -1
	}

	/// `public void remove(InsnNode insn)`.
	pub fn remove_insn_node(&mut self, insn: InsnId) {
		remove_list_insn_node(&mut self.list, insn);
	}

	/// `public Iterator<InsnNode> iterator()`.
	pub fn iterator(&self) -> std::slice::Iter<'_, InsnId> {
		self.list.iter()
	}

	/// `public InsnNode get(int index)`.
	pub fn get(&self, index: i32) -> InsnId {
		self.list[index as usize]
	}

	/// `public int size()`.
	pub fn size(&self) -> i32 {
		self.list.len() as i32
	}
}

/// `public static void remove(List<InsnNode> list, InsnNode insn)`.
pub fn remove_list_insn_node(list: &mut Vec<InsnId>, insn: InsnId) {
	// JAVA: for (Iterator<InsnNode> iterator = list.iterator(); iterator.hasNext();)
	let mut i = 0;
	while i < list.len() {
		let next = list[i];
		if next == insn {
			// JAVA: iterator.remove();
			list.remove(i);
			return;
		}
		i += 1;
	}
}

/// `public static void remove(BlockNode block, InsnNode insn)`.
pub fn remove_block_node_insn_node(cx: &mut Ctx<'_>, block: BlockId, insn: InsnId) {
	// JAVA: remove(block.getInstructions(), insn);
	// The block's list is a `JList` (fail-fast ArrayList shim); `remove_first` with identity
	// equality is the same loop as `remove(List, InsnNode)` (first match, `iterator.remove()`
	// bumps modCount, unmodifiable lists throw).
	BlockNode::get_instructions_mut(cx, block).remove_first(|next| *next == insn);
}

/// `public static int getIndex(List<InsnNode> list, InsnNode insn)`.
pub fn get_index_list_insn_node(list: &[InsnId], insn: InsnId) -> i32 {
	get_index_list_insn_node_int(list, insn, 0)
}

/// `public static int getIndex(List<InsnNode> list, InsnNode insn, int startOffset)`.
pub fn get_index_list_insn_node_int(list: &[InsnId], insn: InsnId, start_offset: i32) -> i32 {
	let size = list.len() as i32;
	let mut i = start_offset;
	while i < size {
		// JAVA: list.get(i) — negative index → IndexOutOfBoundsException (indexing panics)
		if list[i as usize] == insn {
			return i;
		}
		i += 1;
	}
	-1
}

/// `public static boolean contains(List<InsnNode> list, InsnNode insn)`.
pub fn contains_list_insn_node(list: &[InsnId], insn: InsnId) -> bool {
	get_index_list_insn_node_int(list, insn, 0) != -1
}

/// `public static boolean contains(List<InsnNode> list, InsnNode insn, int startOffset)`.
pub fn contains_list_insn_node_int(list: &[InsnId], insn: InsnId, start_offset: i32) -> bool {
	get_index_list_insn_node_int(list, insn, start_offset) != -1
}
