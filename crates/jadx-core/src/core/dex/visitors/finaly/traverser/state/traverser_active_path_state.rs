// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/state/TraverserActivePathState.java

//! Java `public class TraverserActivePathState` (TYPES.tsv: scope `value`, equality `identity`).
//!
//! Identity and aliasing (PORTING.md "Java `==` on a non-arena object → `Shared::ptr_eq`"; "caller
//! relies on the aliasing → `Shared`"):
//! - The active path state itself is held as `Shared<TraverserActivePathState>`; every
//!   `TraverserState` keeps it as its comparator state. `TraverserState.comparator_state`,
//!   `TraverserState::duplicate`, `NewBlockTraverserState::new` and the state factories take a
//!   strong `Shared<TraverserActivePathState>` (traverser_state.rs), so the states receive
//!   `d_state.clone()`. Java passes `this` from the public constructor; a strong handle cannot be
//!   upgraded inside `Shared::new_cyclic`, so the object is built first with empty state refs and
//!   the two `NewBlockTraverserState`s are stored right after (their constructors only store the
//!   handle, so no Java-visible ordering changes).
//! - Teardown (Rust-only, replaces Java's GC): the strong handles form a path-state <-> state Arc
//!   cycle (path state -> state ref -> `TraverserState.comparator_state` -> path state). Every
//!   path state built here (public constructor, `produceFromFactories`, `duplicate`) is registered
//!   with its shared `TraverserGlobalCommonState` (`register_state`); after one comparison the
//!   caller (MarkFinallyVisitor) calls `TraverserGlobalCommonState::teardown`, which clears both
//!   state refs of every registered path state and the searched-states cache, breaking every
//!   cycle so the graph is freed once the results go out of scope.
//! - `AtomicReference<TraverserState>` → `Shared<Option<Shared<TraverserState>>>`: the getters
//!   hand the reference object itself to handlers, which `set` it, and the states are compared
//!   with `==` (`getReferenceForState`, `getGlobalStateFor`).
//! - `produceFromFactories` builds a shallow clone that aliases `matchedInsns`, both completion
//!   monitor maps and the three global states of the previous state; `mergeWith` mutates them in
//!   place. So all of them are `Shared` handles.
//!
//! `Set<Pair<InsnNode>> matchedInsns`: `InsnNode.equals`/`hashCode` are identity (final
//! `super.equals`/`super.hashCode`), so Java's iteration order varies per run. It is held as
//! `MatchedInsnSet`, an insertion-ordered set keyed by the two `InsnId`s (JAVA-NONDET, same
//! treatment as `IdentityHashMap`; `Pair` has no std `Hash`, so the set keys on the id tuple).
//!
//! `Set<BlockNode>` results (`getAllFullyMatched*Blocks`) and the monitor map keys are `BlockKey`
//! (`BlockNode.hashCode()` = `cid`); each monitor stores the `BlockKey` built from `cx` at
//! creation, so the result sets are built without `cx`.
//!
//! `BlockCompletionMonitor(BlockNode)` reads `block.getInstructions().size()`, so every method that
//! can create a monitor (register, merge, duplicate) takes `cx`.
//!
//! No method mutates a field of this struct itself (every field is a handle), so all instance
//! methods take `&self` and are called through `get_ref()` (rule 13e: shared guards nest, so a
//! caller may hold one while these methods read the same or another path state). Writes go to the
//! inner handles (`state_ref.get()`, `matched_insns.get()`, the monitor maps).

use std::any::Any;

use crate::core::dex::nodes::block_node::{BlockKey, BlockNode};
use crate::core::dex::visitors::finaly::centrality_state::CentralityState;
use crate::core::dex::visitors::finaly::same_instructions_strategy::{
	SameInstructionsStrategy, SameInstructionsStrategyKind,
};
use crate::core::dex::visitors::finaly::traverser::factory::traverser_state_factory::TraverserStateFactory;
use crate::core::dex::visitors::finaly::traverser::global_traverser_source_state::GlobalTraverserSourceState;
use crate::core::dex::visitors::finaly::traverser::state::new_block_traverser_state::NewBlockTraverserState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_block_info::TraverserBlockInfo;
use crate::core::dex::visitors::finaly::traverser::state::traverser_global_common_state::TraverserGlobalCommonState;
use crate::core::dex::visitors::finaly::traverser::state::traverser_state::TraverserState;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::pair::Pair;
use crate::ir::context::Ctx;
use crate::ir::ids::{BlockId, InsnId, MethodId};
use crate::ir::Shared;
use crate::java::util::{HashMap, HashSet, LinkedHashMap};

/// Java `AtomicReference<TraverserState>`: a shared, settable reference cell (`get()` → lock and
/// clone the content, `set(v)` → lock and overwrite).
pub type TraverserStateRef = Shared<Option<Shared<TraverserState>>>;

/// Java `new HashSet<>(Collection c)` (JDK 25): `HashMap.newHashMap(Math.max(c.size(), 12))`, i.e.
/// initial capacity `(int) Math.ceil(Math.max(c.size(), 12) / 0.75)`.
fn copy_capacity(size: usize) -> usize {
	((std::cmp::max(size, 12) as f64) / 0.75f64).ceil() as usize
}

/// Java `Set<Pair<InsnNode>>` (a `HashSet` of identity-hashed pairs).
///
/// JAVA-NONDET: Java iterates in identity-hash order (varies per run); this set iterates in
/// insertion order. Equality is `InsnNode` identity, i.e. `InsnId` equality of both elements.
pub struct MatchedInsnSet {
	underlying: LinkedHashMap<(InsnId, InsnId), Pair<InsnId>>,
}

impl MatchedInsnSet {
	/// Java `new HashSet<>()`.
	pub fn new() -> MatchedInsnSet {
		MatchedInsnSet { underlying: LinkedHashMap::default() }
	}

	/// Java `new HashSet<>(int initialCapacity)`.
	pub fn with_capacity(capacity: usize) -> MatchedInsnSet {
		MatchedInsnSet { underlying: LinkedHashMap::with_capacity_and_hasher(capacity, Default::default()) }
	}

	/// Java `boolean add(E e)`: returns `true` if the pair was not already present.
	pub fn add(&mut self, pair: Pair<InsnId>) -> bool {
		let key = (*pair.get_first(), *pair.get_second());
		if self.underlying.contains_key(&key) {
			return false;
		}
		self.underlying.insert(key, pair);
		true
	}

	/// Java `boolean contains(Object o)`.
	pub fn contains(&self, pair: &Pair<InsnId>) -> bool {
		self.underlying.contains_key(&(*pair.get_first(), *pair.get_second()))
	}

	/// Java `int size()`.
	pub fn size(&self) -> i32 {
		self.underlying.len() as i32
	}

	/// `usize` twin of `size`.
	pub fn len(&self) -> usize {
		self.underlying.len()
	}

	/// Java `boolean isEmpty()`.
	pub fn is_empty(&self) -> bool {
		self.underlying.is_empty()
	}

	/// Java for-each over the set (JAVA-NONDET order, see the struct doc).
	pub fn iter(&self) -> impl Iterator<Item = &Pair<InsnId>> {
		self.underlying.values()
	}
}

impl Default for MatchedInsnSet {
	fn default() -> MatchedInsnSet {
		MatchedInsnSet::new()
	}
}

/// Produces a shallow clone of the {@link TraverserActivePathState}. Since this is a shallow clone,
/// it should only be used for a singular branch. If a branch is used and this needs to be
/// duplicated, be sure to use the deep clone duplication on the previous
/// {@link TraverserActivePathState} before invoking this method on it.
///
/// Java `public static TraverserActivePathState produceFromFactories(TraverserActivePathState
/// previousTraverserState, TraverserStateFactory<?> finallyStateProducer, TraverserStateFactory<?>
/// candidateStateProducer)`.
pub fn produce_from_factories(
	previous_traverser_state: &Shared<TraverserActivePathState>,
	finally_state_producer: &dyn TraverserStateFactory<State = TraverserState>,
	candidate_state_producer: &dyn TraverserStateFactory<State = TraverserState>,
) -> Shared<TraverserActivePathState> {
	let d_state = {
		let prev = previous_traverser_state.get_ref();
		TraverserActivePathState::new_set_block_completion_monitor_map_block_completion_monitor_map_traverser_global_common_state_global_traverser_source_state_global_traverser_source_state(
			prev.matched_insns.clone(),
			prev.finally_completion_monitor.clone(),
			prev.candidate_completion_monitor.clone(),
			prev.common_global_state.clone(),
			prev.finally_global_state.clone(),
			prev.candidate_global_state.clone(),
		)
	};

	let d_finally_state = Shared::new(finally_state_producer.generate_state(d_state.clone()));
	let d_candidate_state = Shared::new(candidate_state_producer.generate_state(d_state.clone()));
	{
		let d = d_state.get_ref();
		*d.candidate_state_ref.get() = Some(d_candidate_state);
		*d.finally_state_ref.get() = Some(d_finally_state);
	}
	register_with_common_state(&d_state);
	d_state
}

/// Rust-only bookkeeping (no Java counterpart): records a newly built path state with its shared
/// `TraverserGlobalCommonState` so `teardown` can break the path-state <-> state Arc cycle.
fn register_with_common_state(state: &Shared<TraverserActivePathState>) {
	let common = state.get_ref().common_global_state.clone();
	common.get().register_state(state.clone());
}

/// Tracks the comparison state of a given block.
/// i.e. how many of the instructions have been compared in the Traversal.
///
/// Java `private static final class BlockCompletionMonitor`.
struct BlockCompletionMonitor {
	block: BlockKey,
	matched_indices: HashSet<i32>,
}

impl BlockCompletionMonitor {
	/// Java `private BlockCompletionMonitor(BlockNode block)`.
	fn new(cx: &Ctx<'_>, block: BlockId) -> BlockCompletionMonitor {
		let insn_count = BlockNode::get_instructions(cx, block).len() as i32;
		let mut matched_indices = HashSet::with_capacity(insn_count as usize);
		let mut i: i32 = 0;
		while i < insn_count {
			matched_indices.add(i);
			i += 1;
		}
		BlockCompletionMonitor { block: BlockKey::of(cx, block), matched_indices }
	}

	/// Java `private void registerWithBlockInfo(TraverserBlockInfo info, int numberMatched)`.
	fn register_with_block_info(&mut self, info: &TraverserBlockInfo, number_matched: i32) {
		// JAVA: if (info.getBlock() != block) return;  (a null block returns early)
		if info.get_block_opt() != Some(self.block.block) {
			return;
		}
		let bot_pointer = info.get_bottom_offset();
		let mut i: i32 = 0;
		while i < number_matched {
			let index_matched = bot_pointer.wrapping_add(i);
			self.matched_indices.remove(&index_matched);
			i += 1;
		}
		let bottom_implicit_count = info.get_bottom_implicit_count();
		let no_path_end_insns = bot_pointer.wrapping_sub(bottom_implicit_count) == 0;
		if no_path_end_insns {
			let mut i: i32 = 0;
			while i < bottom_implicit_count {
				self.matched_indices.remove(&i);
				i += 1;
			}
		}
	}

	/// Java `private BlockCompletionMonitor duplicate()`.
	fn duplicate(&self, cx: &Ctx<'_>) -> BlockCompletionMonitor {
		let mut dup = BlockCompletionMonitor::new(cx, self.block.block);
		// Java: dup.matchedIndices.retainAll(matchedIndices);
		dup.matched_indices.retain(|i| self.matched_indices.contains(i));
		dup
	}

	/// Java `private void mergeWith(BlockCompletionMonitor other)`.
	fn merge_with(&mut self, other: &BlockCompletionMonitor) {
		if other.block.block != self.block.block {
			return;
		}
		// Java: matchedIndices.retainAll(other.matchedIndices);
		self.matched_indices.retain(|i| other.matched_indices.contains(i));
	}

	/// Java `private boolean isEntireBlock()`.
	fn is_entire_block(&self) -> bool {
		self.matched_indices.is_empty()
	}
}

/// Java `private static final class BlockCompletionMonitorMap implements Map<BlockNode,
/// BlockCompletionMonitor>`.
struct BlockCompletionMonitorMap {
	underlying: HashMap<BlockKey, BlockCompletionMonitor>,
}

impl BlockCompletionMonitorMap {
	/// Java `public BlockCompletionMonitorMap()`.
	pub fn new() -> BlockCompletionMonitorMap {
		BlockCompletionMonitorMap { underlying: HashMap::new() }
	}

	/// Java `public void clear()`.
	pub fn clear(&mut self) {
		self.underlying.clear();
	}

	/// Java `public boolean containsKey(Object key)`.
	pub fn contains_key(&self, key: BlockKey) -> bool {
		self.underlying.contains_key(&key)
	}

	/// Java `public boolean containsValue(Object value)`: checks `value instanceof BlockNode`, then
	/// looks it up as a key (as Java does).
	pub fn contains_value(&self, value: &dyn Any) -> bool {
		let edge = match value.downcast_ref::<BlockKey>() {
			Some(edge) => *edge,
			None => return false,
		};
		self.underlying.contains_key(&edge)
	}

	/// Java `public Set<Entry<BlockNode, BlockCompletionMonitor>> entrySet()` (read-only view).
	pub fn entry_set(&self) -> impl Iterator<Item = (&BlockKey, &BlockCompletionMonitor)> {
		self.underlying.iter()
	}

	/// Java `public BlockCompletionMonitor get(Object key)`.
	pub fn get(&self, key: BlockKey) -> Option<&BlockCompletionMonitor> {
		self.underlying.get(&key)
	}

	/// `_mut` twin of `get` (callers mutate the returned monitor).
	pub fn get_mut(&mut self, key: BlockKey) -> Option<&mut BlockCompletionMonitor> {
		self.underlying.get_mut(&key)
	}

	/// Java `public boolean isEmpty()`.
	pub fn is_empty(&self) -> bool {
		self.underlying.is_empty()
	}

	/// Java `public Set<BlockNode> keySet()` (read-only view).
	pub fn key_set(&self) -> impl Iterator<Item = &BlockKey> {
		self.underlying.keys()
	}

	/// Java `public BlockCompletionMonitor put(BlockNode key, BlockCompletionMonitor value)`.
	pub fn put(&mut self, key: BlockKey, value: BlockCompletionMonitor) -> Option<BlockCompletionMonitor> {
		self.underlying.insert(key, value)
	}

	/// Java `public void putAll(Map<? extends BlockNode, ? extends BlockCompletionMonitor> otherMap)`.
	pub fn put_all(&mut self, other_map: impl IntoIterator<Item = (BlockKey, BlockCompletionMonitor)>) {
		for (k, v) in other_map {
			self.underlying.insert(k, v);
		}
	}

	/// Java `public BlockCompletionMonitor remove(Object key)`.
	pub fn remove(&mut self, key: BlockKey) -> Option<BlockCompletionMonitor> {
		self.underlying.remove(&key)
	}

	/// Java `public int size()`.
	pub fn size(&self) -> i32 {
		self.underlying.len() as i32
	}

	/// Java `public Collection<BlockCompletionMonitor> values()` (read-only view).
	pub fn values(&self) -> impl Iterator<Item = &BlockCompletionMonitor> {
		self.underlying.values()
	}

	/// Java `private void registerWithBlockInfo(TraverserBlockInfo info, int numberMatched)`.
	fn register_with_block_info(&mut self, cx: &Ctx<'_>, info: &TraverserBlockInfo, number_matched: i32) {
		let block = BlockKey::of(cx, info.get_block());
		if self.contains_key(block) {
			self.get_mut(block)
				.expect("NPE: BlockCompletionMonitorMap.get returned null")
				.register_with_block_info(info, number_matched);
		} else {
			let mut monitor = BlockCompletionMonitor::new(cx, block.block);
			monitor.register_with_block_info(info, number_matched);
			self.put(block, monitor);
		}
	}

	/// Java `private void mergeEntry(BlockCompletionMonitor other)`.
	fn merge_entry(&mut self, cx: &Ctx<'_>, other: &BlockCompletionMonitor) {
		let block = other.block;
		if self.contains_key(block) {
			self.get_mut(block)
				.expect("NPE: BlockCompletionMonitorMap.get returned null")
				.merge_with(other);
		} else {
			let monitor = other.duplicate(cx);
			self.put(block, monitor);
		}
	}

	/// Java `private void mergeMap(BlockCompletionMonitorMap other)`.
	///
	/// Merging a map with itself is a no-op in Java (each monitor retains its own indices); callers
	/// holding aliased handles skip that case before locking twice (see `merge_with`).
	fn merge_map(&mut self, cx: &Ctx<'_>, other: &BlockCompletionMonitorMap) {
		for monitor in other.values() {
			self.merge_entry(cx, monitor);
		}
	}

	/// Java `private BlockCompletionMonitorMap duplicate()`.
	fn duplicate(&self, cx: &Ctx<'_>) -> BlockCompletionMonitorMap {
		let mut dup = BlockCompletionMonitorMap::new();
		for &source_block in self.key_set() {
			let monitor = self.get(source_block).expect("NPE: BlockCompletionMonitorMap.get returned null");
			dup.put(source_block, monitor.duplicate(cx));
		}
		dup
	}
}

/// A state used by the traverser controller. For two given branches, the "finally" branch and the
/// "candidate" branch whilst determining similar instructions and blocks, the active path state
/// contains information regarding the current matched instructions and blocks, as well as the
/// current state of both the finally and candidate path being explored.
///
/// Java `public class TraverserActivePathState`.
pub struct TraverserActivePathState {
	finally_state_ref: TraverserStateRef,
	candidate_state_ref: TraverserStateRef,
	finally_global_state: Shared<GlobalTraverserSourceState>,
	candidate_global_state: Shared<GlobalTraverserSourceState>,
	common_global_state: Shared<TraverserGlobalCommonState>,

	matched_insns: Shared<MatchedInsnSet>,
	finally_completion_monitor: Shared<BlockCompletionMonitorMap>,
	candidate_completion_monitor: Shared<BlockCompletionMonitorMap>,
}

impl TraverserActivePathState {
	/// Creates a new instance of a traversal active path. This constructor is used to create a new
	/// path to be used by the traverser controller to begin a new traversal.
	///
	/// Java `public TraverserActivePathState(MethodNode mth, SameInstructionsStrategy
	/// sameInstructionsStrategy, BlockNode finallyBlockTerminus, BlockNode candidateBlockTerminus,
	/// List<BlockNode> finallyBlocks, List<BlockNode> candidateBlocks)`.
	///
	/// Java passes `this` to the two `NewBlockTraverserState`s: the object is allocated first with
	/// empty state refs, then the states (holding a strong handle, as `TraverserState` requires)
	/// are stored into `finallyStateRef` / `candidateStateRef`.
	pub fn new_method_node_same_instructions_strategy_block_node_block_node_list_list(
		cx: &Ctx<'_>,
		mth: MethodId,
		same_instructions_strategy: SameInstructionsStrategy,
		finally_block_terminus: BlockId,
		candidate_block_terminus: BlockId,
		finally_blocks: &[BlockId],
		candidate_blocks: &[BlockId],
	) -> Shared<TraverserActivePathState> {
		let should_finally_allow_first_block_skip = !BlockNode::get_instructions(cx, finally_block_terminus).is_empty();
		let should_candidate_allow_first_block_skip =
			!BlockNode::get_instructions(cx, candidate_block_terminus).is_empty();
		// JAVA: both CentralityStates share one SameInstructionsStrategy (field-less; same stand-in
		// as CentralityState's private copy_strategy, which this file cannot call).
		let finally_strategy = match &same_instructions_strategy.kind {
			SameInstructionsStrategyKind::SameInstructionsStrategyImpl => {
				SameInstructionsStrategy::new_kind(SameInstructionsStrategyKind::SameInstructionsStrategyImpl)
			}
		};
		let finally_centrality_state =
			Shared::new(CentralityState::new(finally_strategy, should_finally_allow_first_block_skip));
		let candidate_centrality_state =
			Shared::new(CentralityState::new(same_instructions_strategy, should_candidate_allow_first_block_skip));

		let finally_block_info = TraverserBlockInfo::new_block_node(finally_block_terminus);
		let candidate_block_info = TraverserBlockInfo::new_block_node(candidate_block_terminus);

		// Java `this.finallyGlobalState = new GlobalTraverserSourceState(new HashSet<>(finallyBlocks));` etc.
		let mut finally_set = HashSet::with_capacity(copy_capacity(finally_blocks.len()));
		for &b in finally_blocks {
			finally_set.add(b);
		}
		let mut candidate_set = HashSet::with_capacity(copy_capacity(candidate_blocks.len()));
		for &b in candidate_blocks {
			candidate_set.add(b);
		}

		let this = Shared::new(TraverserActivePathState {
			finally_global_state: Shared::new(GlobalTraverserSourceState::new(finally_set)),
			candidate_global_state: Shared::new(GlobalTraverserSourceState::new(candidate_set)),
			common_global_state: Shared::new(TraverserGlobalCommonState::new(mth)),
			finally_state_ref: Shared::new(None),
			candidate_state_ref: Shared::new(None),
			matched_insns: Shared::new(MatchedInsnSet::new()),
			finally_completion_monitor: Shared::new(BlockCompletionMonitorMap::new()),
			candidate_completion_monitor: Shared::new(BlockCompletionMonitorMap::new()),
		});

		// Java: TraverserState finallyState = new NewBlockTraverserState(this, finallyCentralityState, finallyBlockInfo);
		let finally_state =
			Shared::new(NewBlockTraverserState::new(this.clone(), finally_centrality_state, finally_block_info));
		// Java: TraverserState candidateState = new NewBlockTraverserState(this, candidateCentralityState, candidateBlockInfo);
		let candidate_state =
			Shared::new(NewBlockTraverserState::new(this.clone(), candidate_centrality_state, candidate_block_info));

		{
			let t = this.get_ref();
			// Java: this.finallyStateRef = new AtomicReference<>(finallyState);
			*t.finally_state_ref.get() = Some(finally_state);
			// Java: this.candidateStateRef = new AtomicReference<>(candidateState);
			*t.candidate_state_ref.get() = Some(candidate_state);
		}
		register_with_common_state(&this);
		this
	}

	/// Creates a new instance of a traversal active path. This constructor is used to duplicate a
	/// state between a previous traverser controller and is a liaison for initialising non-null
	/// final fields for the {@link TraverserActivePathState#produceFromFactories} function.
	///
	/// Java `private TraverserActivePathState(Set<Pair<InsnNode>> matchedInsns,
	/// BlockCompletionMonitorMap finallyCompletionMonitor, BlockCompletionMonitorMap
	/// candidateCompletionMonitor, TraverserGlobalCommonState commonGlobalState,
	/// GlobalTraverserSourceState finallyGlobalState, GlobalTraverserSourceState candidateGlobalState)`.
	fn new_set_block_completion_monitor_map_block_completion_monitor_map_traverser_global_common_state_global_traverser_source_state_global_traverser_source_state(
		matched_insns: Shared<MatchedInsnSet>,
		finally_completion_monitor: Shared<BlockCompletionMonitorMap>,
		candidate_completion_monitor: Shared<BlockCompletionMonitorMap>,
		common_global_state: Shared<TraverserGlobalCommonState>,
		finally_global_state: Shared<GlobalTraverserSourceState>,
		candidate_global_state: Shared<GlobalTraverserSourceState>,
	) -> Shared<TraverserActivePathState> {
		Shared::new(TraverserActivePathState {
			finally_state_ref: Shared::new(None),
			candidate_state_ref: Shared::new(None),
			matched_insns,
			finally_global_state,
			candidate_global_state,
			common_global_state,
			finally_completion_monitor,
			candidate_completion_monitor,
		})
	}

	/// Java `public final TraverserActivePathState duplicate()`.
	pub fn duplicate(&self, cx: &Ctx<'_>) -> Shared<TraverserActivePathState> {
		let d_matched_insns = {
			let matched_insns = self.matched_insns.get_ref();
			let mut d = MatchedInsnSet::with_capacity(copy_capacity(matched_insns.len()));
			for p in matched_insns.iter() {
				d.add(p.clone());
			}
			d
		};
		let d_finally_completion_monitor = self.finally_completion_monitor.get_ref().duplicate(cx);
		let d_candidate_completion_monitor = self.candidate_completion_monitor.get_ref().duplicate(cx);
		let d_state = TraverserActivePathState::new_set_block_completion_monitor_map_block_completion_monitor_map_traverser_global_common_state_global_traverser_source_state_global_traverser_source_state(
			Shared::new(d_matched_insns),
			Shared::new(d_finally_completion_monitor),
			Shared::new(d_candidate_completion_monitor),
			self.common_global_state.clone(),
			self.finally_global_state.clone(),
			self.candidate_global_state.clone(),
		);

		let d_finally_state = Shared::new(self.get_finally_state().get_ref().duplicate(d_state.clone()));
		let d_candidate_state = Shared::new(self.get_candidate_state().get_ref().duplicate(d_state.clone()));
		{
			let d = d_state.get_ref();
			*d.candidate_state_ref.get() = Some(d_candidate_state);
			*d.finally_state_ref.get() = Some(d_finally_state);
		}
		register_with_common_state(&d_state);
		d_state
	}

	/// Java `public final TraverserState getFinallyState()`.
	///
	/// The reference is only empty inside `produceFromFactories` / `duplicate` before both states
	/// are set, where Java never reads it.
	pub fn get_finally_state(&self) -> Shared<TraverserState> {
		self.finally_state_ref.get_ref().clone().expect("NPE: finallyStateRef holds null")
	}

	/// Java `public final TraverserState getCandidateState()`.
	pub fn get_candidate_state(&self) -> Shared<TraverserState> {
		self.candidate_state_ref.get_ref().clone().expect("NPE: candidateStateRef holds null")
	}

	/// Java `public final AtomicReference<TraverserState> getFinallyStateRef()`.
	pub fn get_finally_state_ref(&self) -> TraverserStateRef {
		self.finally_state_ref.clone()
	}

	/// Java `public final AtomicReference<TraverserState> getCandidateStateRef()`.
	pub fn get_candidate_state_ref(&self) -> TraverserStateRef {
		self.candidate_state_ref.clone()
	}

	/// Java `public final Set<Pair<InsnNode>> getMatchedInsns()` (live set: callers mutate it).
	pub fn get_matched_insns(&self) -> Shared<MatchedInsnSet> {
		self.matched_insns.clone()
	}

	/// Java `@Nullable public final AtomicReference<TraverserState> getReferenceForState(TraverserState state)`.
	pub fn get_reference_for_state(&self, state: &Shared<TraverserState>) -> Option<TraverserStateRef> {
		if ref_holds(&self.finally_state_ref, state) {
			return Some(self.finally_state_ref.clone());
		}
		if ref_holds(&self.candidate_state_ref, state) {
			return Some(self.candidate_state_ref.clone());
		}
		None
	}

	/// Java `public final GlobalTraverserSourceState getGlobalStateFor(TraverserState state)`.
	pub fn get_global_state_for(&self, state: &Shared<TraverserState>) -> Shared<GlobalTraverserSourceState> {
		if ref_holds(&self.finally_state_ref, state) {
			return self.finally_global_state.clone();
		}
		if ref_holds(&self.candidate_state_ref, state) {
			return self.candidate_global_state.clone();
		}
		crate::jthrow!(JADX_RUNTIME_EXCEPTION, "Orphaned TraverserState node")
	}

	/// Java `public final GlobalTraverserSourceState getFinallyGlobalState()`.
	pub fn get_finally_global_state(&self) -> Shared<GlobalTraverserSourceState> {
		self.finally_global_state.clone()
	}

	/// Java `public final GlobalTraverserSourceState getCandidateGlobalState()`.
	pub fn get_candidate_global_state(&self) -> Shared<GlobalTraverserSourceState> {
		self.candidate_global_state.clone()
	}

	/// Java `public final TraverserGlobalCommonState getGlobalCommonState()`.
	pub fn get_global_common_state(&self) -> Shared<TraverserGlobalCommonState> {
		self.common_global_state.clone()
	}

	/// Java `public final void mergeWith(List<TraverserActivePathState> otherStates)`.
	///
	/// `other_states` may contain this state or states aliasing its sets/maps (shallow clones from
	/// `produceFromFactories`). Java's `addAll`/`mergeMap` of a collection with itself is a no-op, so
	/// aliased handles are skipped instead of being borrowed twice.
	pub fn merge_with(&self, cx: &Ctx<'_>, other_states: &[Shared<TraverserActivePathState>]) {
		for other_state in other_states {
			let o = other_state.get_ref();

			// Java: matchedInsns.addAll(otherState.getMatchedInsns());
			let other_matched_insns = o.get_matched_insns();
			if !self.matched_insns.ptr_eq(&other_matched_insns) {
				let other = other_matched_insns.get_ref();
				let mut mine = self.matched_insns.get();
				for p in other.iter() {
					mine.add(p.clone());
				}
			}

			// Java: finallyCompletionMonitor.mergeMap(otherState.finallyCompletionMonitor);
			if !self.finally_completion_monitor.ptr_eq(&o.finally_completion_monitor) {
				let other = o.finally_completion_monitor.get_ref();
				self.finally_completion_monitor.get().merge_map(cx, &other);
			}
			// Java: candidateCompletionMonitor.mergeMap(otherState.candidateCompletionMonitor);
			if !self.candidate_completion_monitor.ptr_eq(&o.candidate_completion_monitor) {
				let other = o.candidate_completion_monitor.get_ref();
				self.candidate_completion_monitor.get().merge_map(cx, &other);
			}
		}
	}

	/// Java `public final void registerWithBlockInfo(TraverserBlockInfo info, int numberMatched)`.
	pub fn register_with_block_info(&self, cx: &Ctx<'_>, info: &TraverserBlockInfo, number_matched: i32) {
		let block = info.get_block();
		let is_finally_block = self.finally_global_state.get_ref().is_block_contained(block);
		let monitor_map = if is_finally_block {
			&self.finally_completion_monitor
		} else {
			&self.candidate_completion_monitor
		};
		monitor_map.get().register_with_block_info(cx, info, number_matched);
	}

	/// Java `public final Set<BlockNode> getAllFullyMatchedFinallyBlocks()`.
	pub fn get_all_fully_matched_finally_blocks(&self) -> HashSet<BlockKey> {
		TraverserActivePathState::get_all_fully_matched_blocks(&self.finally_completion_monitor.get_ref())
	}

	/// Java `public final Set<BlockNode> getAllFullyMatchedCandidateBlocks()`.
	pub fn get_all_fully_matched_candidate_blocks(&self) -> HashSet<BlockKey> {
		TraverserActivePathState::get_all_fully_matched_blocks(&self.candidate_completion_monitor.get_ref())
	}

	/// Java `private Set<BlockNode> getAllFullyMatchedBlocks(BlockCompletionMonitorMap monitorMap)`.
	fn get_all_fully_matched_blocks(monitor_map: &BlockCompletionMonitorMap) -> HashSet<BlockKey> {
		let mut matches = HashSet::new();
		for monitor in monitor_map.values() {
			if !monitor.is_entire_block() {
				continue;
			}
			matches.add(monitor.block);
		}
		matches
	}
}

/// Java `ref.get() == state` on an `AtomicReference<TraverserState>` (null never equals a state).
fn ref_holds(r: &TraverserStateRef, state: &Shared<TraverserState>) -> bool {
	match &*r.get_ref() {
		Some(held) => held.ptr_eq(state),
		None => false,
	}
}
