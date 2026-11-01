// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/TryCatchEdgeBlockMap.java

//! Java `public final class TryCatchEdgeBlockMap implements Map<TryEdge, List<BlockNode>>`.
//!
//! A map containing all edges within a try catch block as the key and all blocks that the
//! respective edge can traverse to within the "scope" of that edge (relative to the
//! entire try / catch).
//!
//! Value type (TYPES.tsv scope `value`, equality `identity`). Fields per OWNERSHIP.tsv:
//! `underlying`: `java_util::HashMap<TryEdge, Vec<BlockId>>`.
//!
//! The `Map` interface methods are inherent methods (no Rust trait stands for `java.util.Map`).

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::trycatch::try_catch_block_attr::{self, TryCatchBlockAttr};
use crate::core::dex::trycatch::try_edge::TryEdge;
use crate::core::dex::trycatch::try_edge_scope_group_map::TryEdgeScopeGroupMap;
use crate::core::utils::block_utils;
use crate::core::utils::list_utils;
use crate::ir::context::Ctx;
use crate::ir::ids::{BlockId, HandlerId, MethodId, TryBlockId};
use crate::java::util as java_util;
use crate::java::JList;

/// Java `public static boolean anyBlockHasNonImplicitTry(List<BlockNode> blocks)`.
pub fn any_block_has_non_implicit_try(cx: &Ctx<'_>, blocks: &[BlockId]) -> bool {
	let blocks_with_tries: JList<BlockId> =
		list_utils::filter(blocks, |blk| cx.body().blocks[*blk].contains_a_flag(AFlag::EXC_TOP_SPLITTER));
	if blocks_with_tries.is_empty() {
		return false;
	}
	for &top_splitter in blocks_with_tries.iter() {
		let mut block: Option<TryBlockId> = None;
		for &top_splitter_successor in BlockNode::get_clean_successors(cx, top_splitter) {
			if cx.body().blocks[top_splitter_successor].contains_i_jadx_attr_type(&a_type::TRY_BLOCK) {
				// `TryCatchBlockAttr` stored as an attribute (`AType.TRY_BLOCK`) holds its body ID.
				block = cx.body().blocks[top_splitter_successor]
					.get::<TryBlockId>(&a_type::TRY_BLOCK)
					.map(|a| *a.get());
			}
		}
		let Some(block) = block else {
			continue;
		};
		if !try_catch_block_attr::is_implicit_or_merged(cx, block) {
			return true;
		}
	}
	false
}

/// Java `public static TryCatchEdgeBlockMap getAllInScope(MethodNode mth, TryCatchBlockAttr tryCatch,
/// TryEdgeScopeGroupMap scopeGroups, ExceptionHandler finallyHandler,
/// Map<BlockNode, List<TryEdge>> scopeTerminusGroups)`.
pub fn get_all_in_scope(
	cx: &Ctx<'_>,
	mth: MethodId,
	try_catch: TryBlockId,
	scope_groups: &TryEdgeScopeGroupMap,
	finally_handler: HandlerId,
	scope_terminus_groups: &java_util::HashMap<BlockId, Vec<TryEdge>>,
) -> TryCatchEdgeBlockMap {
	let edge_blocks: java_util::HashMap<TryEdge, BlockId> = TryCatchBlockAttr::get_edge_block_map(cx, try_catch);
	let mut result = TryCatchEdgeBlockMap::new();
	for scope_terminus in scope_terminus_groups.keys() {
		let scope_terminus: BlockId = *scope_terminus;
		let source_edges: &Vec<TryEdge> = scope_terminus_groups.get(&scope_terminus).expect("NPE: sourceEdges");
		for &source_edge in source_edges.iter() {
			// Java `edgeBlocks.get(sourceEdge)`: null would NPE inside collectAllSuccessorsUntil.
			let edge_block: BlockId = *edge_blocks.get(&source_edge).expect("NPE: edgeBlock");
			let use_clean: bool = !(source_edge.is_not_handler_exit()
				&& list_utils::any_match(scope_groups.get_merged_scopes(), |pair| pair.get_second().is_not_handler_exit()));
			let mut all_blocks: Vec<BlockId> = block_utils::collect_all_successors_until_method_node_block_node_boolean_predicate(
				cx,
				mth,
				edge_block,
				use_clean,
				|_cx, block| block == scope_terminus,
			)
			.into_items();
			let any_block_has_try: bool = any_block_has_non_implicit_try(cx, &all_blocks);
			if any_block_has_try && use_clean {
				// If there's a try edge in the found blocks, collect all successors, not just clean successors.
				all_blocks = block_utils::collect_all_successors_until_method_node_block_node_boolean_predicate(
					cx,
					mth,
					edge_block,
					false,
					|_cx, block| block == scope_terminus,
				)
				.into_items();
			}
			if source_edge.is_not_handler_exit() {
				// If source edge is a fallthrough case, add the try body.
				// Java `allBlocks = new ArrayList<>(allBlocks)`: `all_blocks` is already an owned copy.
				all_blocks.extend_from_slice(TryCatchBlockAttr::get_blocks(cx, try_catch));
			}
			result.put(source_edge, all_blocks);
		}
	}

	// Java `result.getBlocksForHandler(finallyHandler)` returns the live list of the matching entry;
	// that entry's own edge is skipped below, so a snapshot reads the same elements.
	let finally_blocks: Option<Vec<BlockId>> = result.get_blocks_for_handler(cx, finally_handler).cloned();
	if let Some(finally_blocks) = finally_blocks {
		// The loop mutates values only (no structural change to the map).
		for (edge, blocks) in result.underlying.iter_mut() {
			if edge.is_handler_exit() && edge.get_exception_handler() == finally_handler {
				continue;
			}
			// Java `blocks.removeAll(finallyBlocks)`: removes every element `equals` to one in finallyBlocks.
			blocks.retain(|&b| !finally_blocks.iter().any(|&f| BlockNode::java_equals(cx, f, b)));
		}
	}
	result
}

/// Java `public final class TryCatchEdgeBlockMap`.
pub struct TryCatchEdgeBlockMap {
	/// Java `private final Map<TryEdge, List<BlockNode>> underlying;`.
	underlying: java_util::HashMap<TryEdge, Vec<BlockId>>,
}

impl Default for TryCatchEdgeBlockMap {
	fn default() -> Self {
		TryCatchEdgeBlockMap::new()
	}
}

impl TryCatchEdgeBlockMap {
	/// Java `public TryCatchEdgeBlockMap()`.
	pub fn new() -> TryCatchEdgeBlockMap {
		TryCatchEdgeBlockMap {
			underlying: java_util::HashMap::new(),
		}
	}

	/// Java `@Override public void clear()`.
	pub fn clear(&mut self) {
		self.underlying.clear();
	}

	/// Java `@Override public boolean containsKey(Object key)`.
	pub fn contains_key(&self, key: &TryEdge) -> bool {
		self.underlying.contains_key(key)
	}

	/// Java `@Override public boolean containsValue(Object value)`.
	/// Java checks `value instanceof TryEdge` and then looks it up as a key; the parameter is
	/// statically a `TryEdge` here.
	pub fn contains_value(&self, value: &TryEdge) -> bool {
		// JAVA: !(value instanceof TryEdge) unreachable — parameter is `&TryEdge`
		let edge: &TryEdge = value;
		self.underlying.contains_key(edge)
	}

	/// Java `@Override public Set<Entry<TryEdge, List<BlockNode>>> entrySet()`.
	pub fn entry_set(&self) -> impl Iterator<Item = (&TryEdge, &Vec<BlockId>)> {
		self.underlying.iter()
	}

	/// Java `@Override public List<BlockNode> get(Object key)`.
	/// `cx` stands for `TryEdge.equals`/`hashCode` reading body data (lookup is by Java equality).
	pub fn get(&self, _cx: &Ctx<'_>, key: &TryEdge) -> Option<&Vec<BlockId>> {
		self.underlying.get(key)
	}

	/// Mutable twin of `get` (callers mutate the returned live list).
	pub fn get_mut(&mut self, _cx: &Ctx<'_>, key: &TryEdge) -> Option<&mut Vec<BlockId>> {
		self.underlying.get_mut(key)
	}

	/// Java `@Override public boolean isEmpty()`.
	pub fn is_empty(&self) -> bool {
		self.underlying.is_empty()
	}

	/// Java `@Override public Set<TryEdge> keySet()`.
	pub fn key_set(&self) -> impl Iterator<Item = &TryEdge> {
		self.underlying.keys()
	}

	/// Java `@Override public List<BlockNode> put(TryEdge key, List<BlockNode> value)`.
	pub fn put(&mut self, key: TryEdge, value: Vec<BlockId>) -> Option<Vec<BlockId>> {
		self.underlying.insert(key, value)
	}

	/// Java `@Override public void putAll(Map<? extends TryEdge, ? extends List<BlockNode>> otherMap)`.
	pub fn put_all(&mut self, other_map: &java_util::HashMap<TryEdge, Vec<BlockId>>) {
		for (k, v) in other_map.iter() {
			self.underlying.insert(*k, v.clone());
		}
	}

	/// Java `@Override public List<BlockNode> remove(Object key)`.
	pub fn remove(&mut self, key: &TryEdge) -> Option<Vec<BlockId>> {
		self.underlying.remove(key)
	}

	/// Java `@Override public int size()`.
	pub fn size(&self) -> i32 {
		self.underlying.len() as i32
	}

	/// Java `@Override public Collection<List<BlockNode>> values()`.
	pub fn values(&self) -> impl Iterator<Item = &Vec<BlockId>> {
		self.underlying.values()
	}

	/// Java `private` search shared by `getBlocksForHandler` and its `_mut` twin: the first key (in
	/// `keySet()` order) that is a handler exit whose handler `equals` `handler`.
	fn find_edge_with_handler(&self, cx: &Ctx<'_>, handler: HandlerId) -> Option<TryEdge> {
		let mut edge_with_handler: Option<TryEdge> = None;
		for edge in self.key_set() {
			if edge.is_not_handler_exit() {
				continue;
			}
			if !ExceptionHandler::java_equals(cx, edge.get_exception_handler(), handler) {
				continue;
			}
			edge_with_handler = Some(*edge);
			break;
		}
		edge_with_handler
	}

	/// Java `@Nullable public List<BlockNode> getBlocksForHandler(ExceptionHandler handler)`.
	pub fn get_blocks_for_handler(&self, cx: &Ctx<'_>, handler: HandlerId) -> Option<&Vec<BlockId>> {
		let edge_with_handler: Option<TryEdge> = self.find_edge_with_handler(cx, handler);
		let Some(edge_with_handler) = edge_with_handler else {
			return None;
		};
		self.get(cx, &edge_with_handler)
	}

	/// Mutable twin of `getBlocksForHandler` (callers mutate the returned live list).
	pub fn get_blocks_for_handler_mut(&mut self, cx: &Ctx<'_>, handler: HandlerId) -> Option<&mut Vec<BlockId>> {
		let edge_with_handler: Option<TryEdge> = self.find_edge_with_handler(cx, handler);
		let Some(edge_with_handler) = edge_with_handler else {
			return None;
		};
		self.get_mut(cx, &edge_with_handler)
	}

	/// Java `public List<BlockNode> getBlocksForAllFallthroughs()`.
	pub fn get_blocks_for_all_fallthroughs(&self, cx: &Ctx<'_>) -> JList<BlockId> {
		let mut blks: JList<BlockId> = JList::new();
		for edge in self.key_set() {
			if edge.is_handler_exit() {
				continue;
			}

			blks.add_all(self.get(cx, edge).expect("NPE: get(edge)").iter().copied());
		}
		blks
	}
}
