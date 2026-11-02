// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/state/TraverserGlobalCommonState.java

//! Java `public final class TraverserGlobalCommonState`.
//!
//! Value type (TYPES.tsv scope `value`, equality `identity`): no `equals`/`hashCode` override,
//! so it has no Rust equality impls. Fields per OWNERSHIP.tsv:
//! - `mth`: `MethodNode` (final, root scope) -> `MethodId`.
//! - `searchedStates`: `Map<Pair<BlockNode>, List<TraverserActivePathState>>` (final, body-value,
//!   HashMap) -> `java_util::HashMap<Pair<BlockKey>, Vec<Shared<TraverserActivePathState>>>`.
//!
//! `Pair.equals`/`hashCode` call `BlockNode.equals`/`hashCode`, which read the final `cid`; the key
//! is the shared `BlockKey` (block_node.rs), so every method takes `cx` to build it.
//! The cached list elements are the same path-state objects the handlers return
//! (`List.of(newState)`), so they are held as `Shared` handles to keep Java's aliasing.

use crate::core::dex::nodes::block_node::BlockKey;
use crate::core::dex::visitors::finaly::traverser::state::traverser_active_path_state::TraverserActivePathState;
use crate::core::utils::pair::Pair;
use crate::ir::context::Ctx;
use crate::ir::ids::{BlockId, MethodId};
use crate::ir::Shared;
use crate::java::util::HashMap;

/// Java `public final class TraverserGlobalCommonState`.
pub struct TraverserGlobalCommonState {
	/// Java `private final MethodNode mth;`
	mth: MethodId,
	/// Java `private final Map<Pair<BlockNode>, List<TraverserActivePathState>> searchedStates;`
	searched_states: HashMap<Pair<BlockKey>, Vec<Shared<TraverserActivePathState>>>,
	/// Rust-only: every path state created for this comparison, registered so `teardown` can
	/// break the path-state <-> `TraverserState` Arc cycle that Java's GC collects.
	created_states: Vec<Shared<TraverserActivePathState>>,
}

impl TraverserGlobalCommonState {
	/// Java `public TraverserGlobalCommonState(MethodNode mth)`.
	pub fn new(mth: MethodId) -> TraverserGlobalCommonState {
		TraverserGlobalCommonState {
			mth,
			searched_states: HashMap::new(),
			created_states: Vec::new(),
		}
	}

	/// Java `public void addCachedStateFor(BlockNode finallyBlock, BlockNode candidateBlock,
	/// List<TraverserActivePathState> state)`.
	pub fn add_cached_state_for(
		&mut self,
		cx: &Ctx<'_>,
		finally_block: BlockId,
		candidate_block: BlockId,
		state: Vec<Shared<TraverserActivePathState>>,
	) {
		// Java: Pair<BlockNode> blocks = new Pair<>(finallyBlock, candidateBlock);
		let blocks = Pair::new(BlockKey::of(cx, finally_block), BlockKey::of(cx, candidate_block));
		// Java: searchedStates.put(blocks, state);
		self.searched_states.insert(blocks, state);
	}

	/// Java `@Nullable public List<TraverserActivePathState> getCachedStateFor(BlockNode finallyBlock,
	/// BlockNode candidateBlock)`.
	pub fn get_cached_state_for(
		&self,
		cx: &Ctx<'_>,
		finally_block: BlockId,
		candidate_block: BlockId,
	) -> Option<&[Shared<TraverserActivePathState>]> {
		// Java: Pair<BlockNode> blocks = new Pair<>(finallyBlock, candidateBlock);
		let blocks = Pair::new(BlockKey::of(cx, finally_block), BlockKey::of(cx, candidate_block));
		// Java: return searchedStates.get(blocks);
		self.searched_states.get(&blocks).map(|states| states.as_slice())
	}

	/// Java `public boolean hasBlocksBeenCached(BlockNode finallyBlock, BlockNode candidateBlock)`.
	/// Both blocks are nullable in Java (callers may pass a null terminus).
	pub fn has_blocks_been_cached(
		&self,
		cx: &Ctx<'_>,
		finally_block: Option<BlockId>,
		candidate_block: Option<BlockId>,
	) -> bool {
		// JAVA: java.util.HashMap.containsKey -> getNode only calls hash(key) (and so Pair.hashCode(),
		// which dereferences first then second) once `table != null && table.length > 0`. The table is
		// allocated by the first put and searchedStates is never cleared while in use, so an empty map
		// returns false without touching the key; a non-empty one throws NPE on a null element.
		let (finally_block, candidate_block) = match (finally_block, candidate_block) {
			(Some(f), Some(c)) => (f, c),
			_ if self.searched_states.is_empty() => return false,
			(None, _) => panic!("NullPointerException: Cannot invoke \"Object.hashCode()\" because \"this.first\" is null"),
			(_, None) => panic!("NullPointerException: Cannot invoke \"Object.hashCode()\" because \"this.second\" is null"),
		};
		// Java: Pair<BlockNode> blocks = new Pair<>(finallyBlock, candidateBlock);
		let blocks = Pair::new(BlockKey::of(cx, finally_block), BlockKey::of(cx, candidate_block));
		// Java: return searchedStates.containsKey(blocks);
		self.searched_states.contains_key(&blocks)
	}

	/// Java `public MethodNode getMethodNode()`.
	pub fn get_method_node(&self) -> MethodId {
		self.mth
	}

	/// Rust-only: records a path state sharing this common state, for `teardown`.
	pub fn register_state(&mut self, s: Shared<TraverserActivePathState>) {
		self.created_states.push(s);
	}

	/// Rust-only teardown (replaces Java's GC): drops the cache and hands back every registered
	/// path state. The caller must release the guard on this common state before taking any
	/// path-state guard to clear its refs; prefer the free fn [`teardown`].
	pub fn teardown(&mut self) -> Vec<Shared<TraverserActivePathState>> {
		self.searched_states.clear();
		std::mem::take(&mut self.created_states)
	}
}

/// Rust-only teardown that replaces Java's GC by breaking the path-state <-> `TraverserState`
/// Arc cycle: drains the registered path states (releasing the common-state guard first), then
/// clears each state's finally/candidate `TraverserState` refs.
pub fn teardown(common: &Shared<TraverserGlobalCommonState>) {
	let states = common.get().teardown();
	for s in states {
		let (f, c) = {
			let r = s.get_ref();
			(r.get_finally_state_ref(), r.get_candidate_state_ref())
		};
		*f.get() = None;
		*c.get() = None;
	}
}
