// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/blocks/FixMultiEntryLoops.java

use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::special_edge_attr::{SpecialEdgeAttr, SpecialEdgeType};
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::visitors::blocks::block_splitter;
use crate::core::utils::block_utils::LiveWalk;
use crate::core::utils::list_utils;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, BlockId, MethodId};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::util::JavaEnum;
use crate::java::{JList, JResult, JStr, JStrBuilder};

// Java `public class FixMultiEntryLoops`: only static members, so the class is a namespace and
// every method is a free function in this module.

/// Java `public static boolean process(MethodNode mth)`.
pub fn process(cx: &mut Ctx<'_>, mth: MethodId) -> bool {
	// try { detectSpecialEdges(mth); } catch (Exception e) { ... }
	let r: JResult<()> = java_try(|| {
		detect_special_edges(cx, mth);
		Ok(())
	});
	match r {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			MethodNode::add_warn_comment_string_throwable(
				cx.root,
				mth,
				JStr::from("Failed to detect multi-entry loops"),
				e,
			);
			return false;
		}
		// not an Exception (an Error, e.g. StackOverflowError): propagate
		Err(e) => throw(e),
	}
	// Resolved question 6: `getAll` returns the AttrList handle (None = Java's empty list).
	// Snapshot the element handles so no guard is held across the calls below; nothing below
	// adds to or removes from the SPECIAL_EDGE list.
	let special_edges: Vec<AttrRef<SpecialEdgeAttr>> =
		match cx.root.arenas.methods[mth].get_all::<AttrRef<SpecialEdgeAttr>>(&a_type::SPECIAL_EDGE) {
			Some(list) => list.get().get_list().to_vec(),
			None => Vec::new(),
		};
	let multi_entry_loops: JList<AttrRef<SpecialEdgeAttr>> = {
		let mut l: JList<AttrRef<SpecialEdgeAttr>> = JList::new();
		for e in special_edges.iter() {
			if e.get().get_type() == SpecialEdgeType::BACK_EDGE && !is_single_entry_loop(cx, e) {
				l.add(e.clone());
			}
		}
		l
	};
	if multi_entry_loops.is_empty() {
		return false;
	}
	let r: JResult<bool> = java_try(|| {
		let cross_edges: JList<AttrRef<SpecialEdgeAttr>> =
			list_utils::filter(special_edges.iter(), |e| e.get().get_type() == SpecialEdgeType::CROSS_EDGE);
		let mut changed = false;
		for back_edge in multi_entry_loops.iter() {
			changed |= fix_loop(cx, mth, back_edge, &cross_edges);
		}
		Ok(changed)
	});
	match r {
		Ok(changed) => changed,
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			MethodNode::add_warn_comment_string_throwable(
				cx.root,
				mth,
				JStr::from("Failed to fix multi-entry loops"),
				e,
			);
			false
		}
		// not an Exception (an Error): propagate
		Err(e) => throw(e),
	}
}

/// Java `private static boolean fixLoop(MethodNode mth, SpecialEdgeAttr backEdge, List<SpecialEdgeAttr> crossEdges)`.
fn fix_loop(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	back_edge: &AttrRef<SpecialEdgeAttr>,
	cross_edges: &[AttrRef<SpecialEdgeAttr>],
) -> bool {
	if is_header_successor_entry(cx, mth, back_edge, cross_edges) {
		return true;
	}
	if is_end_block_entry(cx, mth, back_edge, cross_edges) {
		return true;
	}
	let mut msg = JStrBuilder::new();
	msg.append_str("Unsupported multi-entry loop pattern (");
	msg.append(&back_edge.get().to_jstring(cx));
	msg.append_str("). Please report as a decompilation issue!!!");
	cx.root.arenas.methods[mth].notification_attr_node.add_warn_comment_string(msg.build());
	false
}

/// Java `private static boolean isHeaderSuccessorEntry(MethodNode mth, SpecialEdgeAttr backEdge, List<SpecialEdgeAttr> crossEdges)`.
fn is_header_successor_entry(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	back_edge: &AttrRef<SpecialEdgeAttr>,
	cross_edges: &[AttrRef<SpecialEdgeAttr>],
) -> bool {
	let header: BlockId = back_edge.get().get_end();
	// OWNERSHIP.tsv BlockNode.idom: nullable (default null) -> Option
	let header_i_dom: Option<BlockId> = BlockNode::get_i_dom(cx, header);
	let sub_entry: Option<AttrRef<SpecialEdgeAttr>> =
		list_utils::filter_only_one(cross_edges, |e| Some(e.get().get_start()) == header_i_dom);
	let sub_entry = match sub_entry {
		None => return false,
		Some(s) => {
			if !list_utils::is_single_element(BlockNode::get_successors(cx, header), &s.get().get_end()) {
				return false;
			}
			s
		}
	};
	let loop_end: BlockId = back_edge.get().get_start();
	let sub_entry_block: BlockId = sub_entry.get().get_end();
	let copy_header: BlockId = block_splitter::insert_block_between(cx, mth, loop_end, header);
	block_splitter::copy_block_data(cx, header, copy_header);
	block_splitter::replace_connection(cx, copy_header, header, sub_entry_block);
	let mut msg = JStrBuilder::new();
	msg.append_str("Duplicate block (");
	msg.append(&BlockNode::to_jstring(cx, header));
	msg.append_str(") to fix multi-entry loop: ");
	msg.append(&back_edge.get().to_jstring(cx));
	cx.root.arenas.methods[mth].notification_attr_node.add_debug_comment(msg.build());
	true
}

/// Java `private static boolean isEndBlockEntry(MethodNode mth, SpecialEdgeAttr backEdge, List<SpecialEdgeAttr> crossEdges)`.
fn is_end_block_entry(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	back_edge: &AttrRef<SpecialEdgeAttr>,
	cross_edges: &[AttrRef<SpecialEdgeAttr>],
) -> bool {
	let loop_end: BlockId = back_edge.get().get_start();
	let sub_entry: Option<AttrRef<SpecialEdgeAttr>> =
		list_utils::filter_only_one(cross_edges, |e| e.get().get_end() == loop_end);
	let sub_entry = match sub_entry {
		None => return false,
		Some(s) => s,
	};
	let start = sub_entry.get().get_start();
	let end = back_edge.get().get_end();
	dup_path(cx, mth, start, loop_end, end);
	let mut msg = JStrBuilder::new();
	msg.append_str("Duplicate block (");
	msg.append(&BlockNode::to_jstring(cx, loop_end));
	msg.append_str(") to fix multi-entry loop: ");
	msg.append(&back_edge.get().to_jstring(cx));
	cx.root.arenas.methods[mth].notification_attr_node.add_debug_comment(msg.build());
	true
}

/// Duplicate 'center' block on path from 'start' to 'end'
///
/// Java `private static void dupPath(MethodNode mth, BlockNode start, BlockNode center, BlockNode end)`.
fn dup_path(cx: &mut Ctx<'_>, mth: MethodId, start: BlockId, center: BlockId, end: BlockId) {
	let copy_center: BlockId = block_splitter::insert_block_between(cx, mth, start, end);
	block_splitter::copy_block_data(cx, center, copy_center);
	block_splitter::remove_connection(cx, start, center);
}

/// Java `private static boolean isSingleEntryLoop(SpecialEdgeAttr e)`.
fn is_single_entry_loop(cx: &Ctx<'_>, e: &AttrRef<SpecialEdgeAttr>) -> bool {
	let header: BlockId = e.get().get_end();
	let loop_end: BlockId = e.get().get_start();
	header == loop_end
		|| BlockNode::get_doms(cx, loop_end).get_int(BlockNode::get_id(cx, header)) // header dominates loop end
}

/// Java `private enum BlockColor { WHITE, GRAY, BLACK }`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum BlockColor {
	WHITE,
	GRAY,
	BLACK,
}

impl JavaEnum for BlockColor {
	const VALUES: &'static [Self] = &[BlockColor::WHITE, BlockColor::GRAY, BlockColor::BLACK];

	fn ordinal(self) -> usize {
		self as usize
	}
}

impl BlockColor {
	/// Java `Enum.name()`.
	#[allow(dead_code)]
	fn name(self) -> &'static str {
		match self {
			BlockColor::WHITE => "WHITE",
			BlockColor::GRAY => "GRAY",
			BlockColor::BLACK => "BLACK",
		}
	}
}

/// Java `private static void detectSpecialEdges(MethodNode mth)`.
fn detect_special_edges(cx: &mut Ctx<'_>, mth: MethodId) {
	let size = MethodNode::get_basic_blocks(cx, mth)
		.expect("NPE: MethodNode.getBasicBlocks() is null")
		.len();
	// new BlockColor[size]; Arrays.fill(colors, BlockColor.WHITE);
	let mut colors: Vec<BlockColor> = vec![BlockColor::WHITE; size];
	let enter_block = MethodNode::get_enter_block(cx, mth).expect("NPE: MethodNode.getEnterBlock() is null");
	color_dfs(cx, mth, &mut colors, enter_block);
}

// TODO: transform to non-recursive form
/// Java `private static void colorDFS(MethodNode mth, BlockColor[] colors, BlockNode block)`.
fn color_dfs(cx: &mut Ctx<'_>, mth: MethodId, colors: &mut [BlockColor], block: BlockId) {
	colors[BlockNode::get_id(cx, block) as usize] = BlockColor::GRAY;
	// for (BlockNode v : block.getSuccessors()): the body never modifies `block`'s successors
	// (it only adds SPECIAL_EDGE attributes to the method and recurses), so iterating a snapshot
	// is equivalent; the live list is walked by index to avoid holding a body borrow across the
	// calls (24f C1).
	let mut w = LiveWalk::new();
	while let Some(v) = w.next(BlockNode::get_successors(cx, block)) {
		match colors[BlockNode::get_id(cx, v) as usize] {
			BlockColor::WHITE => {
				color_dfs(cx, mth, colors, v);
			}
			BlockColor::GRAY => {
				cx.root.arenas.methods[mth].add_attr_i_jadx_attr_type_t(
					&a_type::SPECIAL_EDGE,
					AttrRef::new(SpecialEdgeAttr::new(SpecialEdgeType::BACK_EDGE, block, v)),
				);
			}
			BlockColor::BLACK => {
				cx.root.arenas.methods[mth].add_attr_i_jadx_attr_type_t(
					&a_type::SPECIAL_EDGE,
					AttrRef::new(SpecialEdgeAttr::new(SpecialEdgeType::CROSS_EDGE, block, v)),
				);
			}
		}
	}
	colors[BlockNode::get_id(cx, block) as usize] = BlockColor::BLACK;
}
