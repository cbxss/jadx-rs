// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/state/TraverserGlobalCommonState.java

//! Java `public final class TraverserGlobalCommonState`.
//!
//! Value type (TYPES.tsv scope `value`, equality `identity`): no `equals`/`hashCode` override,
//! so it has no Rust equality impls. Fields per OWNERSHIP.tsv:
//! - `mth`: `MethodNode` (final, root scope) -> `MethodId`.
//! - `searchedStates`: `Map<Pair<BlockNode>, List<TraverserActivePathState>>` (final, body-value,
//!   HashMap) -> `java_util::HashMap<Pair<BlockId>, Vec<TraverserActivePathState>>`.
//!
//! Keys are body-scoped `BlockId`s, so no `cx` is needed: the methods only hash and compare IDs.

use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::utils::pair::Pair;
use crate::ir::ids::{BlockId, MethodId};
use crate::java::util::HashMap;

/// Java `public final class TraverserGlobalCommonState`.
pub struct TraverserGlobalCommonState {
	/// Java `private final MethodNode mth;`
	mth: MethodId,
	/// Java `private final Map<Pair<BlockNode>, List<TraverserActivePathState>> searchedStates;`
	searched_states: HashMap<Pair<BlockId>, Vec<TraverserActivePathState>>,
}

impl TraverserGlobalCommonState {
	/// Java `public TraverserGlobalCommonState(MethodNode mth)`.
	pub fn new(mth: MethodId) -> TraverserGlobalCommonState {
		TraverserGlobalCommonState {
			mth,
			searched_states: HashMap::new(),
		}
	}

	/// Java `public void addCachedStateFor(BlockNode finallyBlock, BlockNode candidateBlock,
	/// List<TraverserActivePathState> state)`.
	pub fn add_cached_state_for(
		&mut self,
		finally_block: BlockId,
		candidate_block: BlockId,
		state: Vec<TraverserActivePathState>,
	) {
		// Java: Pair<BlockNode> blocks = new Pair<>(finallyBlock, candidateBlock);
		let blocks = Pair::new(finally_block, candidate_block);
		// Java: searchedStates.put(blocks, state);
		self.searched_states.insert(blocks, state);
	}

	/// Java `@Nullable public List<TraverserActivePathState> getCachedStateFor(BlockNode finallyBlock,
	/// BlockNode candidateBlock)`.
	pub fn get_cached_state_for(
		&self,
		finally_block: BlockId,
		candidate_block: BlockId,
	) -> Option<&[TraverserActivePathState]> {
		// Java: Pair<BlockNode> blocks = new Pair<>(finallyBlock, candidateBlock);
		let blocks = Pair::new(finally_block, candidate_block);
		// Java: return searchedStates.get(blocks);
		self.searched_states.get(&blocks).map(|states| states.as_slice())
	}

	/// Java `public boolean hasBlocksBeenCached(BlockNode finallyBlock, BlockNode candidateBlock)`.
	pub fn has_blocks_been_cached(&self, finally_block: BlockId, candidate_block: BlockId) -> bool {
		// Java: Pair<BlockNode> blocks = new Pair<>(finallyBlock, candidateBlock);
		let blocks = Pair::new(finally_block, candidate_block);
		// Java: return searchedStates.containsKey(blocks);
		self.searched_states.contains_key(&blocks)
	}

	/// Java `public MethodNode getMethodNode()`.
	pub fn get_method_node(&self) -> MethodId {
		self.mth
	}
}
