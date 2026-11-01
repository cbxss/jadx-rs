// Ported from jadx-core/src/main/java/jadx/core/utils/BlockInsnPair.java

//! Java `public class BlockInsnPair`: a pair of (`IBlock` block, `InsnNode` insn).
//!
//! Value type (TYPES.tsv scope `value`, equality `java`). Fields per OWNERSHIP.tsv:
//! - `BlockInsnPair.block`: `IBlock` (final, `borrowed?`, value) -> `BlockRef` (ref-enum).
//! - `BlockInsnPair.insn`: `InsnNode` (final, `borrowed?`, body-value) -> `InsnId`.
//!
//! Java `equals` compares `block` with `IBlock.equals` (`BlockRef` `==`, which carries Java's
//! `BlockNode` cid / `InsnContainer` identity semantics) and `insn` with `InsnNode.equals`, which
//! is identity (ID equality). Java `hashCode` is `Objects.hash(block, insn)`; `InsnNode` keeps
//! the identity hash, so its fold uses the arena index stand-in.

use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::InsnId;
use crate::java::hash::{identity_hash_stand_in, objects_hash};
use crate::java::{JStr, JStrBuilder};

/// Java `public class BlockInsnPair`.
#[derive(Clone)]
pub struct BlockInsnPair {
	/// Java `private final IBlock block;`
	block: BlockRef,
	/// Java `private final InsnNode insn;`
	insn: InsnId,
}

impl BlockInsnPair {
	/// Java `public BlockInsnPair(IBlock block, InsnNode insn)`.
	pub fn new(block: BlockRef, insn: InsnId) -> BlockInsnPair {
		BlockInsnPair { block, insn }
	}

	/// Java `public IBlock getBlock()`.
	pub fn get_block(&self) -> BlockRef {
		self.block.clone()
	}

	/// Java `public InsnNode getInsn()`.
	pub fn get_insn(&self) -> InsnId {
		self.insn
	}
}

impl PartialEq for BlockInsnPair {
	/// Java `public boolean equals(Object o)`.
	fn eq(&self, other: &BlockInsnPair) -> bool {
		// Java: if (this == o) return true;
		if std::ptr::eq(self, other) {
			return true;
		}
		// Java: if (!(o instanceof BlockInsnPair)) return false; — the Rust type already guarantees it.
		// Java: block.equals(that.block) && insn.equals(that.insn)
		self.block == other.block && self.insn == other.insn
	}
}

impl Eq for BlockInsnPair {}

impl BlockInsnPair {
	/// Java `public boolean equals(Object o)` with the context-aware `IBlock.equals` dispatch
	/// (`BlockNode.equals` compares `cid`).
	pub fn java_equals(&self, cx: &Ctx<'_>, other: &BlockInsnPair) -> bool {
		// Java: if (this == o) return true;
		if std::ptr::eq(self, other) {
			return true;
		}
		// Java: block.equals(that.block) && insn.equals(that.insn)
		BlockRef::java_equals(cx, self.block.clone(), other.block.clone()) && self.insn == other.insn
	}

	/// Java `public int hashCode()`: `Objects.hash(block, insn)`.
	/// `IBlock.hashCode()` needs `cx` (`BlockNode.hashCode` is `cid`), so this is not a `JavaHash`
	/// impl. `InsnNode.hashCode()` is the identity hash; folded via the arena-index stand-in.
	pub fn hash_code(&self, cx: &Ctx<'_>) -> i32 {
		objects_hash(&[BlockRef::hash_code(cx, self.block.clone()), identity_hash_stand_in(self.insn.0 as usize)])
	}
}

impl BlockInsnPair {
	/// Java `public String toString()`: `"BlockInsnPair{" + block + ": " + insn + '}'`.
	/// Takes `cx` because both operands are rendered through their `toString()`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("BlockInsnPair{");
		sb.append(&self.block.java_to_string(cx));
		sb.append_str(": ");
		sb.append(&InsnNode::to_jstring(cx, self.insn));
		sb.append_char('}' as u16);
		sb.build()
	}
}

/// Java `Object.toString()` on a BlockInsnPair held generically (`"" + obj`).
impl JavaToString for BlockInsnPair {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}
