// Ported from jadx-core/src/main/java/jadx/core/dex/trycatch/TryEdgeScopeGroupMap.java

//! Java `public final class TryEdgeScopeGroupMap implements Map<TryEdge, Map<TryEdge, BlockNode>>`.
//!
//! A map which stores the information of how try edges correlate with each other.
//! K is a try edge and V contains all other try edges whose who share the same logical scope.
//!
//! Value type (TYPES.tsv scope `value`, equality `identity`). Fields per OWNERSHIP.tsv:
//! - `mergedEdges`: `Vec<Pair<TryEdge>>`
//! - `tryCatch`: `TryBlockId`
//! - `underlyingMap`: `java_util::HashMap<TryEdge, java_util::HashMap<TryEdge, BlockId>>`, except
//!   the inner value is `Option<BlockId>` (resolved question 14c: Java stores null at :322 and
//!   branches on it at :159; overrides.tsv row pending, see guide gap).
//!
//! `getScopeEnds` returns `HashMap<Option<BlockId>, ..>` (OWNERSHIP.tsv
//! `TryExtractInfo.scopeTerminusGroups`): Java puts a null key at :172 (`getTopBlock` null) and
//! :244 (missing/null terminus) (resolved question 14c). `JavaHash for BlockId` = `cid`
//! (`BlockNode.hashCode()`, block_node.rs), so the map iterates in Java's order
//! (`Objects.hashCode(null)` = 0 for the null key).
//!
//! `TryEdge` keys: `TryEdge.equals`/`hashCode` read body data (`BlockNode.cid`,
//! `ExceptionHandler`), so `HashMap<TryEdge, _>` is keyed by `TryEdgeKey` (the edge plus its
//! precomputed Java `hashCode()`), resolved through `TryEdge.equals` before insertion/lookup
//! (PORTING "XKey" rule; same pattern as `TryCatchEdgeBlockMap`'s key). The maps thus iterate in
//! Java's order. Keyed `Map` methods take `cx` for that resolution.
//!
//! The `Map` interface methods are inherent methods (no Rust trait stands for `java.util.Map`).

use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::trycatch::try_catch_block_attr::TryCatchBlockAttr;
use crate::core::dex::trycatch::try_edge::TryEdge;
use crate::core::utils::block_utils;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::pair::Pair;
use crate::ir::context::Ctx;
use crate::ir::ids::{BlockId, MethodId, TryBlockId};
use crate::java::util as java_util;
use crate::jthrow;

/// Re-exported so `try_edge_scope_group_map::TryEdgeKey` imports keep working.
pub use crate::core::dex::trycatch::try_edge::TryEdgeKey;

/// Java `Map<TryEdge, BlockNode>` as held/passed in this file.
pub type TryEdgeBlockMap = java_util::HashMap<TryEdgeKey, Option<BlockId>>;

/// Java `private static final class TryEdgeScope`.
#[derive(Clone, Copy)]
struct TryEdgeScope {
	/// Java `private final TryEdge edge;`.
	edge: TryEdge,
	/// Java `private final BlockNode block;`.
	block: BlockId,
}

impl TryEdgeScope {
	/// Java `public TryEdgeScope(TryEdge edge, BlockNode block)`.
	pub fn new(edge: TryEdge, block: BlockId) -> TryEdgeScope {
		TryEdgeScope { edge, block }
	}
}

/// Java `public final class TryEdgeScopeGroupMap`.
pub struct TryEdgeScopeGroupMap {
	/// Java `private final List<Pair<TryEdge>> mergedEdges = new ArrayList<>();`.
	merged_edges: Vec<Pair<TryEdge>>,
	/// Java `private final TryCatchBlockAttr tryCatch;`.
	try_catch: TryBlockId,
	/// Java `private final Map<TryEdge, Map<TryEdge, BlockNode>> underlyingMap;`.
	underlying_map: java_util::HashMap<TryEdgeKey, TryEdgeBlockMap>,
}

impl TryEdgeScopeGroupMap {
	/// Java `public TryEdgeScopeGroupMap(MethodNode mth, TryCatchBlockAttr tryCatch, int initialCapacity)`.
	/// `mth` is unused in Java.
	pub fn new(_mth: MethodId, try_catch: TryBlockId, initial_capacity: i32) -> TryEdgeScopeGroupMap {
		if initial_capacity < 0 {
			// Java: new HashMap<>(negative) throws IllegalArgumentException
			jthrow!(
				crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION,
				"Illegal initial capacity: {}",
				initial_capacity
			);
		}
		TryEdgeScopeGroupMap {
			merged_edges: Vec::new(),
			try_catch,
			underlying_map: java_util::HashMap::with_capacity(initial_capacity as usize),
		}
	}

	/// Java `@Override public void clear()`.
	pub fn clear(&mut self) {
		self.underlying_map.clear();
	}

	/// Java `@Override public boolean containsKey(Object key)`.
	pub fn contains_key(&self, cx: &Ctx<'_>, key: &TryEdge) -> bool {
		let key = TryEdgeKey::resolve(cx, &self.underlying_map, key);
		self.underlying_map.contains_key(&key)
	}

	/// Java `@Override public boolean containsValue(Object value)`.
	/// Java callers can only reach the `true` path with a `TryEdge`; the parameter is typed so.
	pub fn contains_value(&self, cx: &Ctx<'_>, value: &TryEdge) -> bool {
		// JAVA: !(value instanceof TryEdge) unreachable — parameter is `&TryEdge`
		let edge = value;
		let edge = TryEdgeKey::resolve(cx, &self.underlying_map, edge);
		self.underlying_map.contains_key(&edge)
	}

	/// Java `@Override public Set<Entry<TryEdge, Map<TryEdge, BlockNode>>> entrySet()`.
	pub fn entry_set(&self) -> impl Iterator<Item = (&TryEdge, &TryEdgeBlockMap)> {
		self.underlying_map.iter().map(|(k, v)| (&k.edge, v))
	}

	/// Java `@Override public Map<TryEdge, BlockNode> get(Object key)`.
	pub fn get(&self, cx: &Ctx<'_>, key: &TryEdge) -> Option<&TryEdgeBlockMap> {
		let key = TryEdgeKey::resolve(cx, &self.underlying_map, key);
		self.underlying_map.get(&key)
	}

	/// Java `@Override public boolean isEmpty()`.
	pub fn is_empty(&self) -> bool {
		self.underlying_map.is_empty()
	}

	/// Java `@Override public Set<TryEdge> keySet()`.
	pub fn key_set(&self) -> impl Iterator<Item = &TryEdge> {
		self.underlying_map.keys().map(|k| &k.edge)
	}

	/// Java `@Override public Map<TryEdge, BlockNode> put(TryEdge key, Map<TryEdge, BlockNode> value)`.
	pub fn put(&mut self, cx: &Ctx<'_>, key: TryEdge, value: TryEdgeBlockMap) -> Option<TryEdgeBlockMap> {
		let key = TryEdgeKey::resolve(cx, &self.underlying_map, &key);
		self.underlying_map.insert(key, value)
	}

	/// Java `@Override public void putAll(Map<? extends TryEdge, ? extends Map<TryEdge, BlockNode>> otherMap)`.
	pub fn put_all(&mut self, cx: &Ctx<'_>, other_map: &java_util::HashMap<TryEdgeKey, TryEdgeBlockMap>) {
		for (k, v) in other_map.iter() {
			let k = TryEdgeKey::resolve(cx, &self.underlying_map, &k.edge);
			self.underlying_map.insert(k, v.clone());
		}
	}

	/// Java `@Override public Map<TryEdge, BlockNode> remove(Object key)`.
	pub fn remove(&mut self, cx: &Ctx<'_>, key: &TryEdge) -> Option<TryEdgeBlockMap> {
		let key = TryEdgeKey::resolve(cx, &self.underlying_map, key);
		self.underlying_map.remove(&key)
	}

	/// Java `@Override public int size()`.
	pub fn size(&self) -> i32 {
		self.underlying_map.len() as i32
	}

	/// Java `@Override public Collection<Map<TryEdge, BlockNode>> values()`.
	pub fn values(&self) -> impl Iterator<Item = &TryEdgeBlockMap> {
		self.underlying_map.values()
	}

	/// Java `public boolean hasMergedEdges()`.
	pub fn has_merged_edges(&self) -> bool {
		!self.merged_edges.is_empty()
	}

	/// Java `public List<Pair<TryEdge>> getMergedScopes()`.
	pub fn get_merged_scopes(&self) -> &[Pair<TryEdge>] {
		&self.merged_edges
	}

	/// Java `public void populateFromEdges(Map<TryEdge, BlockNode> edges)`.
	/// `edges` keys are `TryEdgeKey`s resolved by the caller (`TryCatchBlockAttr.getEdgeBlockMap`).
	pub fn populate_from_edges(&mut self, cx: &Ctx<'_>, edges: &java_util::HashMap<TryEdgeKey, BlockId>) {
		self.merge_same_scopes(cx, edges);

		// JAVA-NONDET: TryEdge.hashCode folds in TryEdgeType's identity hash; keySet order varies per run
		let keys: Vec<TryEdgeKey> = edges.keys().copied().collect();
		for edge in keys {
			let edge_block: BlockId = *edges.get(&edge).expect("NPE: edges.get(edge)");

			let handler_fallthrough_map = self.create_edge_terminus_map(cx, edges, edge.edge, edge_block);
			self.put(cx, edge.edge, handler_fallthrough_map);
		}
	}

	/// Returns a map of all points where edges meet with each other, dictating the end of that
	/// edge's scope.
	///
	/// Java `public Map<BlockNode, List<TryEdge>> getScopeEnds(MethodNode mth)`.
	pub fn get_scope_ends(&self, cx: &Ctx<'_>, mth: MethodId) -> java_util::HashMap<Option<BlockId>, Vec<TryEdge>> {
		let mut groups: java_util::HashMap<Option<BlockId>, Vec<TryEdge>> = java_util::HashMap::new();

		// A list containing pairs of edges where there are no shared common clean successors between the
		// two handlers. This usually indicates that these edge pairs must be processed differently.
		let mut isolated_edge_pairs: Vec<TryEdge> = Vec::new();

		// JAVA-NONDET: TryEdge.hashCode folds in TryEdgeType's identity hash; keySet order varies per run
		for merge_edge_a in self.key_set() {
			let merge_edge_a: TryEdge = *merge_edge_a;
			let edge_merged_pair: Option<&Pair<TryEdge>> = self.get_merged_node_from_edge(cx, &merge_edge_a);

			if edge_merged_pair.is_some() {
				continue;
			}

			let handler_relations = self.get(cx, &merge_edge_a).expect("NPE: get(mergeEdgeA)");

			let mut scope_ends: Vec<BlockId> = Vec::with_capacity(handler_relations.len());
			// JAVA-NONDET: TryEdge.hashCode folds in TryEdgeType's identity hash; keySet order varies per run
			for merge_edge_b_key in handler_relations.keys() {
				let merge_edge_b: TryEdge = merge_edge_b_key.edge;
				let merged_pair_from_relation = self.get_merged_node_from_edge(cx, &merge_edge_b);
				if let Some(pair) = merged_pair_from_relation {
					// JAVA: identity `==` → java_equals: both are keys of one equals-keyed map, so equals ⇔ identity
					if pair.get_first().java_equals(cx, &merge_edge_a) {
						continue;
					}
				}

				let shared_terminator: Option<BlockId> = handler_relations.get(merge_edge_b_key).copied().flatten();

				match shared_terminator {
					None => {
						// There are no common clean succesors between the two handlers.
						isolated_edge_pairs.push(merge_edge_b);
					}
					Some(shared_terminator) => {
						scope_ends.push(shared_terminator);
					}
				}
			}

			if scope_ends.is_empty() {
				// Isolated edge pairs found - we will deal with them later
				continue;
			}

			let top_grouping: Option<BlockId> = block_utils::get_top_block(cx, &scope_ends);

			if groups.contains_key(&top_grouping) {
				groups.get_mut(&top_grouping).expect("NPE: groups.get(topGrouping)").push(merge_edge_a);
			} else {
				let mut grouping_handlers: Vec<TryEdge> = Vec::new();
				grouping_handlers.push(merge_edge_a);
				groups.insert(top_grouping, grouping_handlers);
			}
		}

		for isolated_edge in isolated_edge_pairs.iter().copied() {
			let mut is_in_list = false;
			for found_edges in groups.values() {
				let found_edges: &Vec<TryEdge> = found_edges;
				if found_edges.iter().any(|e: &TryEdge| e.java_equals(cx, &isolated_edge)) {
					is_in_list = true;
					break;
				}
			}

			if is_in_list {
				// The isolated edge is not isolated with another handler - we can ignore this edge.
				break;
			}

			// If an isolated edge has not been added to the groupings, we will add it now.
			// This will be added by locating the point where the search for a common successor stops.
			// Since a common successor of all blocks which do have some clean path can be found in the method
			// exit node, the mentioned point will be the farthest successor of the edge target which has no
			// clean successors.

			let target: BlockId = isolated_edge.get_target();
			let successor_blocks = block_utils::collect_all_successors(cx, mth, target, true);
			let clean_successor_end: BlockId = match block_utils::get_bottom_block_list(cx, &successor_blocks) {
				Some(b) => b,
				None => jthrow!(JADX_RUNTIME_EXCEPTION, "Could not find bottom clean successor for isolated try edge"),
			};

			let clean_successor_end: Option<BlockId> = Some(clean_successor_end);
			if !groups.contains_key(&clean_successor_end) {
				groups.insert(clean_successor_end, Vec::new());
			}
			let scope_terminus_list = groups.get_mut(&clean_successor_end).expect("NPE: groups.get(cleanSuccessorEnd)");
			scope_terminus_list.push(isolated_edge);
		}

		if groups.len() == 1 {
			for pair in self.merged_edges.iter() {
				let kept_edge: TryEdge = *pair.get_first();
				let removed_edge: TryEdge = *pair.get_second();

				// Java: List.contains(o) → o.equals(element)
				if kept_edge.is_handler_exit()
					&& !TryCatchBlockAttr::get_handlers(cx, self.try_catch)
						.iter()
						.any(|&h| ExceptionHandler::java_equals(cx, kept_edge.get_exception_handler(), h))
				{
					continue;
				}
				if removed_edge.is_handler_exit()
					&& !TryCatchBlockAttr::get_handlers(cx, self.try_catch)
						.iter()
						.any(|&h| ExceptionHandler::java_equals(cx, removed_edge.get_exception_handler(), h))
				{
					continue;
				}

				// If both handlers are not handler exits, we can assume that the code paths merge at some Phi node
				// which begins the finally duplicated code.
				if kept_edge.is_not_handler_exit() && removed_edge.is_not_handler_exit() {
					continue;
				}

				for edges_with_terminus in groups.values_mut() {
					let edges_with_terminus: &mut Vec<TryEdge> = edges_with_terminus;
					if edges_with_terminus.iter().any(|e: &TryEdge| e.java_equals(cx, &kept_edge)) {
						// Java: List.remove(Object) removes the first equal element
						if let Some(pos) = edges_with_terminus.iter().position(|e: &TryEdge| e.java_equals(cx, &kept_edge)) {
							edges_with_terminus.remove(pos);
						}
					}
				}

				let kept_relations: &TryEdgeBlockMap = self.get(cx, &kept_edge).expect("NPE: get(keptEdge)");
				let removed_key = TryEdgeKey::resolve(cx, kept_relations, &removed_edge);
				let terminus: Option<BlockId> = kept_relations.get(&removed_key).copied().flatten();
				if !groups.contains_key(&terminus) {
					let mut terminus_edges: Vec<TryEdge> = Vec::new();
					terminus_edges.push(kept_edge);
					groups.insert(terminus, terminus_edges);
				}
				let terminus_edges = groups.get_mut(&terminus).expect("NPE: groups.get(terminus)");
				terminus_edges.push(removed_edge);
			}
		}

		groups
	}

	/// Java `@Nullable private Pair<TryEdge> getMergedNodeFromEdge(TryEdge edge)`.
	fn get_merged_node_from_edge(&self, cx: &Ctx<'_>, edge: &TryEdge) -> Option<&Pair<TryEdge>> {
		for pair in self.merged_edges.iter() {
			// JAVA: identity `==` → java_equals: both are keys of one equals-keyed map, so equals ⇔ identity
			if pair.get_second().java_equals(cx, edge) {
				return Some(pair);
			}
		}
		None
	}

	/// Java `private Map<TryEdge, BlockNode> createEdgeTerminusMap(Map<TryEdge, BlockNode> edgeStartMap,
	/// TryEdge edge, BlockNode edgeStart)`.
	fn create_edge_terminus_map(
		&mut self,
		cx: &Ctx<'_>,
		edge_start_map: &java_util::HashMap<TryEdgeKey, BlockId>,
		edge: TryEdge,
		edge_start: BlockId,
	) -> TryEdgeBlockMap {
		let cap: i32 = (edge_start_map.len() as i32).wrapping_sub(1);
		if cap < 0 {
			// JAVA: new HashMap<>(-1) throws IllegalArgumentException; unreachable — `edge` is a key of edgeStartMap
			jthrow!(crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION, "Illegal initial capacity: {}", cap);
		}
		let mut scope_relations: TryEdgeBlockMap = java_util::HashMap::with_capacity(cap as usize);
		// JAVA-NONDET: TryEdge.hashCode folds in TryEdgeType's identity hash; keySet order varies per run
		for other_edge_key in edge_start_map.keys() {
			let other_edge_key: TryEdgeKey = *other_edge_key;
			let other_edge: TryEdge = other_edge_key.edge;
			// JAVA: identity `==` → java_equals: both are keys of one equals-keyed map, so equals ⇔ identity
			if edge.java_equals(cx, &other_edge) {
				continue;
			}

			let other_edge_start: BlockId = *edge_start_map.get(&other_edge_key).expect("NPE: edgeStartMap.get(otherEdge)");

			let either_edge_is_handler = edge.is_handler_exit() || other_edge.is_handler_exit();
			if other_edge_start == edge_start && either_edge_is_handler {
				continue;
			}

			if BlockNode::is_mth_exit_block(cx, other_edge_start) {
				scope_relations.insert(other_edge_key, Some(other_edge_start));
				// Everything leads to the exit node so merged edges are no longer needed
				self.merged_edges.clear();
				continue;
			}
			if BlockNode::is_mth_exit_block(cx, edge_start) {
				scope_relations.insert(other_edge_key, Some(edge_start));
				// Everything leads to the exit node so merged edges are no longer needed
				self.merged_edges.clear();
				continue;
			}

			let mut shared_post_dominators = BlockNode::get_post_doms(cx, edge_start).clone();
			let other_post_doms = BlockNode::get_post_doms(cx, other_edge_start);
			if shared_post_dominators.is_empty() || other_post_doms.is_empty() {
				continue;
			}
			shared_post_dominators.and(other_post_doms);

			let mut post_dom_handler: Vec<BlockId> = Vec::new();
			let mut current_block: Option<BlockId> = Some(edge_start);
			while let Some(cur) = current_block {
				post_dom_handler.push(cur);
				current_block = BlockNode::get_i_post_dom(cx, cur);
			}

			let mut common_post_dom: Option<BlockId> = None;
			current_block = Some(other_edge_start);
			while let Some(cur) = current_block {
				// Java: List.contains uses BlockNode.equals
				if post_dom_handler.iter().any(|&b| BlockNode::java_equals(cx, b, cur)) {
					common_post_dom = Some(cur);
					break;
				}
				current_block = BlockNode::get_i_post_dom(cx, cur);
			}

			let scope_end: Option<BlockId> = common_post_dom;
			scope_relations.insert(other_edge_key, scope_end);
		}
		scope_relations
	}

	/// If two scopes ever merge, as in if one edge leads to the same execution point as the target of
	/// another edge, this function will record it.
	///
	/// Java `private Map<TryEdge, BlockNode> mergeSameScopes(Map<TryEdge, BlockNode> handlers)`.
	fn merge_same_scopes(
		&mut self,
		cx: &Ctx<'_>,
		handlers: &java_util::HashMap<TryEdgeKey, BlockId>,
	) -> java_util::HashMap<TryEdgeKey, BlockId> {
		// JAVA-NONDET: TryEdge.hashCode folds in TryEdgeType's identity hash; entrySet order varies per run
		let exception_handlers: Vec<(TryEdge, BlockId)> = handlers.iter().map(|(k, v)| (k.edge, *v)).collect();

		let mut handler_pairs: Vec<Pair<TryEdgeScope>> = Vec::new();
		for i in 0..exception_handlers.len() {
			for j in (i + 1)..exception_handlers.len() {
				let a = TryEdgeScope::new(exception_handlers[i].0, exception_handlers[i].1);
				let b = TryEdgeScope::new(exception_handlers[j].0, exception_handlers[j].1);
				handler_pairs.push(Pair::new(a, b));
			}
		}

		let mut simplified_scopes: java_util::HashMap<TryEdgeKey, BlockId> = handlers.clone();

		let mut i: usize = 0;
		while i < handler_pairs.len() {
			let handler_pair: &Pair<TryEdgeScope> = &handler_pairs[i];

			let edge_scope_a: TryEdgeScope = *handler_pair.get_first();
			let edge_scope_b: TryEdgeScope = *handler_pair.get_second();
			let edge_block_a: BlockId = edge_scope_a.block;
			let edge_block_b: BlockId = edge_scope_b.block;
			let path_exists = block_utils::is_path_exists_block_node_block_node(cx, edge_block_a, edge_block_b)
				|| block_utils::is_path_exists_block_node_block_node(cx, edge_block_b, edge_block_a);
			if path_exists {
				let bottom_block: Option<BlockId> = block_utils::get_bottom_block_list(cx, &[edge_block_a, edge_block_b]);
				// The two blocks are within the same scope - remove these from the matrix
				let remove_handler: TryEdge = if Some(edge_block_a) != bottom_block { edge_scope_a.edge } else { edge_scope_b.edge };
				let keep_handler: TryEdge = if Some(edge_block_a) == bottom_block { edge_scope_a.edge } else { edge_scope_b.edge };
				let remove_key = TryEdgeKey::resolve(cx, &simplified_scopes, &remove_handler);
				simplified_scopes.remove(&remove_key);
				handler_pairs.remove(i);

				self.merged_edges.push(Pair::new(keep_handler, remove_handler));
			} else {
				i += 1;
			}
		}

		simplified_scopes
	}
}
