// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/state/TraverserBlockInfo.java

use crate::core::dex::nodes::block_node::BlockNode;
use crate::ir::context::Ctx;
use crate::ir::ids::{BlockId, InsnId};
use crate::java::exceptions::{throw, JavaThrowable, INDEX_OUT_OF_BOUNDS_EXCEPTION};
use crate::java::jstr::{JStr, JStrBuilder};

/// Java `public final class TraverserBlockInfo` (TYPES.tsv: scope `value`, equality `identity`).
/// `block` is a body-scope `BlockNode` held as `BlockId` (OWNERSHIP.tsv).
#[derive(Clone, Debug)]
pub struct TraverserBlockInfo {
	// JAVA: `BlockNode block` is nullable (callers may construct with null); held as Option.
	block: Option<BlockId>,

	// These offsets are the instruction indices NOT an instruction size.
	bottom_offset: i32,
	top_offset: i32,
	bottom_implicit_count: i32,
}

impl TraverserBlockInfo {
	/// Java `public TraverserBlockInfo(BlockNode block)`.
	pub fn new_block_node(block: BlockId) -> TraverserBlockInfo {
		TraverserBlockInfo::new_block_node_int_int_int(block, 0, 0, 0)
	}

	/// Java `public TraverserBlockInfo(BlockNode block, int bottomOffset, int topOffset, int bottomImplicitCount)`.
	pub fn new_block_node_int_int_int(
		block: BlockId,
		bottom_offset: i32,
		top_offset: i32,
		bottom_implicit_count: i32,
	) -> TraverserBlockInfo {
		TraverserBlockInfo {
			bottom_offset,
			top_offset,
			block: Some(block),
			bottom_implicit_count,
		}
	}

	/// Java `public TraverserBlockInfo(BlockNode block)` called with a possibly-null block.
	pub fn new_nullable_block_node(block: Option<BlockId>) -> TraverserBlockInfo {
		TraverserBlockInfo {
			block,
			bottom_offset: 0,
			top_offset: 0,
			bottom_implicit_count: 0,
		}
	}

	/// Java `@Override public String toString()` (OVERLOADS.tsv: `to_string`; named `to_jstring`
	/// per PORTING.md's toString rule).
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		self.to_string_string(cx, &JStr::from(""))
	}

	/// Java `public String toString(String indent)`.
	pub fn to_string_string(&self, cx: &Ctx<'_>, _indent: &JStr) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("BlockInsnInfo - ");
		// JAVA: block.toString() NPEs on a null block; get_block() panics likewise.
		sb.append(&BlockNode::to_jstring(cx, self.get_block()));
		sb.append_str(" [↑ ");
		sb.append_str(&self.bottom_offset.to_string());
		sb.append_str("] [↓ ");
		sb.append_str(&self.top_offset.to_string());
		sb.append_str("] ");
		sb.build()
	}

	/// Java `public TraverserBlockInfo duplicate()`.
	pub fn duplicate(&self) -> TraverserBlockInfo {
		TraverserBlockInfo {
			block: self.block,
			bottom_offset: self.bottom_offset,
			top_offset: self.top_offset,
			bottom_implicit_count: self.bottom_implicit_count,
		}
	}

	/// Java `getBlock()` returning the possibly-null block.
	pub fn get_block_opt(&self) -> Option<BlockId> {
		self.block
	}

	/// Java `getBlock()` at sites that dereference the result (NPE on null).
	pub fn get_block(&self) -> BlockId {
		self.block.expect("NPE: TraverserBlockInfo.block")
	}

	pub fn get_top_offset(&self) -> i32 {
		self.top_offset
	}

	pub fn set_top_offset(&mut self, top_offset: i32) {
		self.top_offset = top_offset;
	}

	pub fn get_bottom_offset(&self) -> i32 {
		self.bottom_offset
	}

	pub fn set_bottom_offset(&mut self, bottom_offset: i32) {
		self.bottom_offset = bottom_offset;
	}

	pub fn get_bottom_implicit_count(&self) -> i32 {
		self.bottom_implicit_count
	}

	pub fn set_bottom_implicit_offset(&mut self, bottom_implicit_count: i32) {
		self.bottom_implicit_count = bottom_implicit_count;
	}

	/// Java `public List<InsnNode> getInsnsSlice()`: returns a `subList` view of the block's
	/// instruction list, so a borrowed slice of it.
	pub fn get_insns_slice<'a>(&self, cx: &'a Ctx<'_>) -> &'a [InsnId] {
		let insns = BlockNode::get_instructions(cx, self.get_block());
		let total_skipped_count = self.bottom_offset.wrapping_add(self.top_offset);
		if total_skipped_count > insns.len() as i32 {
			let mut msg = JStrBuilder::new();
			msg.append_str("Attempted to get instructions slice of block ");
			msg.append(&BlockNode::to_jstring(cx, self.get_block()));
			msg.append_str(" with ");
			msg.append_str(&total_skipped_count.to_string());
			msg.append_str(" skipped instructions whilst only having ");
			msg.append_str(&insns.len().to_string());
			msg.append_str(" instructions in block.");
			throw(JavaThrowable::new(&INDEX_OUT_OF_BOUNDS_EXCEPTION, msg.build()));
		}
		let start_index = self.top_offset;
		let end_index = (insns.len() as i32).wrapping_sub(self.bottom_offset);
		// JAVA: subList throws IndexOutOfBounds / IllegalArgument on bad indices; slice indexing
		// panics in the same cases (negative offsets panic on the usize conversion).
		&insns[usize::try_from(start_index).expect("IndexOutOfBoundsException: fromIndex < 0")
			..usize::try_from(end_index).expect("IndexOutOfBoundsException: toIndex < 0")]
	}
}
