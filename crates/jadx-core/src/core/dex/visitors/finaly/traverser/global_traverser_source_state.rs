// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/GlobalTraverserSourceState.java

use crate::ir::ids::BlockId;
use crate::java::util::HashSet;

/// Java `public final class GlobalTraverserSourceState`.
///
/// A state used by the traverser controller for storing information regarding an entire path to
/// take during traversal. This should be static amongst all states following the same path.
///
/// TYPES.tsv: scope `value`, equality `identity` (no `equals` override), so no `PartialEq`.
/// `containedBlocks` is `Set<BlockNode>` (OWNERSHIP.tsv: `java_util::HashSet<BlockId>`, body scope):
/// `BlockNode` is a body-scope class whose Rust type is `BlockId`, so the set holds IDs and no `cx`
/// is needed (membership reads no IR).
pub struct GlobalTraverserSourceState {
	/// Java `private final Set<BlockNode> containedBlocks`.
	contained_blocks: HashSet<BlockId>,
}

impl GlobalTraverserSourceState {
	/// Java `public GlobalTraverserSourceState(Set<BlockNode> containedBlocks)`.
	///
	/// Callers pass a fresh `new HashSet<>(..)` (TraverserActivePathState.java:249-250), so the
	/// set is taken by value; no caller keeps aliasing it.
	pub fn new(contained_blocks: HashSet<BlockId>) -> GlobalTraverserSourceState {
		GlobalTraverserSourceState { contained_blocks }
	}

	/// Java `public boolean isBlockContained(BlockNode block)`.
	pub fn is_block_contained(&self, block: BlockId) -> bool {
		self.contained_blocks.contains(&block)
	}

	/// Java `public Set<BlockNode> getContainedBlocks()`.
	///
	/// Returns the live set, as Java does; callers only read it
	/// (BlockUtils.getBottomCommonPredecessor).
	pub fn get_contained_blocks(&self) -> &HashSet<BlockId> {
		&self.contained_blocks
	}
}
