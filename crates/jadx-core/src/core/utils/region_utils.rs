// Ported from jadx-core/src/main/java/jadx/core/utils/RegionUtils.java

//! Java `public class RegionUtils` with a private constructor: only static members, so the class is
//! this module and its statics are free functions.
//!
//! `IContainer` is the ref-enum `Container` (`BlockNode(BlockId)`, `InsnContainer(InsnContainerId)`,
//! `AbstractRegion(RegionId)`) and `IBlock` is the ref-enum `BlockRef` (`BlockNode`, `InsnContainer`)
//! (TYPES.tsv). Java `instanceof` on them is a variant check; `instanceof` a region subclass or
//! region interface is a check of the region's `AbstractRegionKind`:
//! - `IBranchRegion`: `SwitchRegion`, `TryCatchRegion`, `IfRegion`;
//! - `IConditionRegion`: `IfRegion`, `LoopRegion` (`ConditionRegion` is abstract).
//!
//! Every `IContainer` is either an `IBlock` or an `IRegion`, so the final
//! `throw new JadxRuntimeException(unknownContainerType(container))` of each type switch is
//! unreachable for a non-null container; the branch is kept in Java's position.

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::attr_list::AttrList;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::loop_info::LoopInfo;
use crate::core::dex::attributes::nodes::loop_label_attr::LoopLabelAttr;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_branch_region;
use crate::core::dex::nodes::i_condition_region;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::i_region;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::regions::abstract_region::{AbstractRegion, AbstractRegionKind};
use crate::core::dex::regions::region::Region;
use crate::core::dex::regions::switch_region::SwitchRegion;
use crate::core::dex::regions::try_catch_region::TryCatchRegion;
use crate::core::dex::trycatch::catch_attr::CatchAttr;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::trycatch::try_catch_block_attr::TryCatchBlockAttr;
use crate::core::dex::visitors::regions::abstract_region_visitor::AbstractRegionVisitor;
use crate::core::dex::visitors::regions::depth_region_traversal;
use crate::core::dex::visitors::regions::i_region_visitor::IRegionVisitor;
use crate::core::utils::block_insn_pair::BlockInsnPair;
use crate::core::utils::block_utils;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::list_utils;
use crate::core::utils::utils;
use crate::ir::arena::Arena;
use crate::ir::context::{Attr, Ctx, JavaToString};
use crate::ir::{AttrRef, BlockId, HandlerId, InsnId, LoopId, MethodId, RegionId, TryBlockId};
use crate::java::exceptions::{self, JavaThrowable};
use crate::java::{JList, JStr, JStrBuilder};

// ---------------------------------------------------------------------------------------------
// `instanceof` / cast helpers on the ref-enums, and `IAttributeNode` calls on a `Container` /
// `BlockRef` (resolved to the arena struct, per i_attribute_node.rs).
// ---------------------------------------------------------------------------------------------

/// `container instanceof IBlock` + `(IBlock) container`.
fn as_i_block(container: Container) -> Option<BlockRef> {
	match container {
		Container::BlockNode(b) => Some(BlockRef::BlockNode(b)),
		Container::InsnContainer(c) => Some(BlockRef::InsnContainer(c)),
		Container::AbstractRegion(_) => None,
	}
}

/// `container instanceof IRegion` + `(IRegion) container`.
fn as_i_region(container: Container) -> Option<RegionId> {
	match container {
		Container::AbstractRegion(r) => Some(r),
		_ => None,
	}
}

/// `container instanceof IBranchRegion` + cast.
fn as_i_branch_region(cx: &Ctx<'_>, container: Container) -> Option<RegionId> {
	let r = as_i_region(container)?;
	match cx.body().regions[r].kind {
		AbstractRegionKind::SwitchRegion(..) | AbstractRegionKind::TryCatchRegion(..) | AbstractRegionKind::IfRegion(..) => Some(r),
		_ => None,
	}
}

/// `container instanceof IConditionRegion` + cast.
fn as_i_condition_region(cx: &Ctx<'_>, container: Container) -> Option<RegionId> {
	let r = as_i_region(container)?;
	match cx.body().regions[r].kind {
		AbstractRegionKind::IfRegion(..) | AbstractRegionKind::LoopRegion(..) => Some(r),
		_ => None,
	}
}

/// `container instanceof TryCatchRegion` + cast.
fn as_try_catch_region(cx: &Ctx<'_>, container: Container) -> Option<RegionId> {
	let r = as_i_region(container)?;
	match cx.body().regions[r].kind {
		AbstractRegionKind::TryCatchRegion(..) => Some(r),
		_ => None,
	}
}

/// `container instanceof SwitchRegion` + cast.
fn as_switch_region(cx: &Ctx<'_>, container: Container) -> Option<RegionId> {
	let r = as_i_region(container)?;
	match cx.body().regions[r].kind {
		AbstractRegionKind::SwitchRegion(..) => Some(r),
		_ => None,
	}
}

/// `container instanceof LoopRegion`.
fn is_loop_region(cx: &Ctx<'_>, container: Container) -> bool {
	match as_i_region(container) {
		Some(r) => matches!(cx.body().regions[r].kind, AbstractRegionKind::LoopRegion(..)),
		None => false,
	}
}

/// `container instanceof Region` + cast (only `Region` itself; no subclass of it exists).
fn as_region(cx: &Ctx<'_>, container: Container) -> Option<RegionId> {
	let r = as_i_region(container)?;
	match cx.body().regions[r].kind {
		AbstractRegionKind::Region(..) => Some(r),
		_ => None,
	}
}

/// Java `container == block` (identity) between an `IContainer` and an `IBlock`.
fn container_is_block(container: Container, block: BlockRef) -> bool {
	match (container, block) {
		(Container::BlockNode(a), BlockRef::BlockNode(b)) => a == b,
		(Container::InsnContainer(a), BlockRef::InsnContainer(b)) => a == b,
		_ => false,
	}
}

/// `IAttributeNode.get(type)` on an `IContainer`.
fn container_get<T: Attr>(cx: &Ctx<'_>, container: Container, type_: &AttrTypeKey) -> Option<AttrRef<T>> {
	match container {
		Container::BlockNode(b) => cx.body().blocks[b].get::<T>(type_),
		Container::InsnContainer(c) => cx.body().rare().insn_containers[c].get::<T>(type_),
		Container::AbstractRegion(r) => cx.body().regions[r].get::<T>(type_),
	}
}

/// `IAttributeNode.contains(flag)` on an `IBlock`.
fn block_contains_flag(cx: &Ctx<'_>, block: BlockRef, flag: AFlag) -> bool {
	match block {
		BlockRef::BlockNode(b) => cx.body().blocks[b].contains_a_flag(flag),
		BlockRef::InsnContainer(c) => cx.body().rare().insn_containers[c].contains_a_flag(flag),
	}
}

/// `IAttributeNode.getAll(type)` on an `IBlock`: the elements of the stored `AttrList`, or an empty
/// list when absent (Java `Collections.emptyList()`).
fn block_get_all<T: Copy + 'static>(cx: &Ctx<'_>, block: BlockRef, type_: &AttrTypeKey) -> Vec<T> {
	let list: Option<AttrRef<AttrList<T>>> = match block {
		BlockRef::BlockNode(b) => cx.body().blocks[b].get_all::<T>(type_),
		BlockRef::InsnContainer(c) => cx.body().rare().insn_containers[c].get_all::<T>(type_),
	};
	match list {
		Some(l) => l.get().get_list().iter().copied().collect(),
		None => Vec::new(),
	}
}

/// `IAttributeNode.add(flag)` on an `IBlock`.
fn block_add_flag(cx: &mut Ctx<'_>, block: BlockRef, flag: AFlag) {
	match block {
		BlockRef::BlockNode(b) => cx.body_mut().blocks[b].add_a_flag(flag),
		BlockRef::InsnContainer(c) => cx.body_mut().rare_mut().insn_containers[c].add_a_flag(flag),
	}
}

/// `container.get(AType.TRY_BLOCK)`: `AType<TryCatchBlockAttr>`; `TryCatchBlockAttr` is a body-scope
/// object (TYPES.tsv `TryBlockId`), stored as the attribute handle `AttrRef<TryBlockId>`.
fn container_get_try_block(cx: &Ctx<'_>, container: Container) -> Option<TryBlockId> {
	container_get::<TryBlockId>(cx, container, &a_type::TRY_BLOCK).map(|a| *a.get())
}

/// `throw new JadxRuntimeException(unknownContainerType(container))`.
fn throw_unknown_container_type(cx: &Ctx<'_>, container: Option<Container>) -> ! {
	exceptions::throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, unknown_container_type(cx, container)))
}

// ---------------------------------------------------------------------------------------------
// Java members, in Java order.
// ---------------------------------------------------------------------------------------------

/// Java `public static boolean hasExitEdge(IContainer container)`.
pub fn has_exit_edge(cx: &Ctx<'_>, container: Container) -> bool {
	if let Some(block) = as_i_block(container) {
		return block_utils::contains_exit_insn(cx, block);
	}
	if let Some(branch_region) = as_i_branch_region(cx, container) {
		// all branches must have exit edge
		for br in i_branch_region::get_branches(cx, branch_region).iter() {
			match *br {
				None => return false,
				Some(br) => {
					if !has_exit_edge(cx, br) {
						return false;
					}
				}
			}
		}
		return true;
	}
	if let Some(region) = as_i_region(container) {
		let last: Option<Container> = i_region::sub_blocks(cx, region).next_back();
		return match last {
			Some(last) => has_exit_edge(cx, last),
			None => false,
		};
	}
	throw_unknown_container_type(cx, Some(container))
}

/// Java `@Nullable public static InsnNode getFirstInsn(IContainer container)`.
pub fn get_first_insn(cx: &Ctx<'_>, container: Container) -> Option<InsnId> {
	if let Some(block) = as_i_block(container) {
		let insn_list: &[InsnId] = BlockRef::get_instructions(cx, block);
		if insn_list.is_empty() {
			return None;
		}
		Some(insn_list[0])
	} else if as_i_branch_region(cx, container).is_some() {
		None
	} else if let Some(region) = as_i_region(container) {
		match i_region::sub_blocks(cx, region).next() {
			None => None,
			Some(first) => get_first_insn(cx, first),
		}
	} else {
		throw_unknown_container_type(cx, Some(container))
	}
}

/// Java `@Nullable public static IBlock getFirstBlock(IContainer container)`.
pub fn get_first_block(cx: &Ctx<'_>, container: Option<Container>) -> Option<BlockRef> {
	let Some(container) = container else {
		return None;
	};
	if let Some(block) = as_i_block(container) {
		Some(block)
	} else if as_i_branch_region(cx, container).is_some() {
		None
	} else if let Some(region) = as_i_region(container) {
		match i_region::sub_blocks(cx, region).next() {
			None => None,
			Some(first) => get_first_block(cx, Some(first)),
		}
	} else {
		throw_unknown_container_type(cx, Some(container))
	}
}

/// Java `public static @Nullable BlockNode getFirstBlockNode(IContainer container)`.
pub fn get_first_block_node_i_container(cx: &Ctx<'_>, container: Container) -> Option<BlockId> {
	if let Some(block) = as_i_block(container) {
		if let BlockRef::BlockNode(b) = block {
			return Some(b);
		}
		return None;
	}
	if let Some(cond_region) = as_i_condition_region(cx, container) {
		return list_utils::first_or_null(&i_condition_region::get_condition_blocks(cx, cond_region));
	}
	if let Some(try_region) = as_try_catch_region(cx, container) {
		return get_first_block_node_i_container(cx, TryCatchRegion::get_try_region(cx, try_region));
	}
	if let Some(switch_region) = as_switch_region(cx, container) {
		return Some(SwitchRegion::get_header(cx, switch_region));
	}
	if let Some(region) = as_i_region(container) {
		return get_first_block_node_list(cx, i_region::sub_blocks(cx, region));
	}
	throw_unknown_container_type(cx, Some(container))
}

/// Java `private static @Nullable BlockNode getFirstBlockNode(List<IContainer> containers)`.
/// Takes the borrowed `getSubBlocks()` sequence (24f C1).
fn get_first_block_node_list(cx: &Ctx<'_>, containers: impl IntoIterator<Item = Container>) -> Option<BlockId> {
	for cont in containers {
		let first_block_node: Option<BlockId> = get_first_block_node_i_container(cx, cont);
		if first_block_node.is_some() {
			return first_block_node;
		}
	}
	None
}

/// Java `public static int getFirstSourceLine(IContainer container)`.
///
/// `None` is a null container: Java reaches it through `getFirstSourceLine(List)` with the null
/// entries of `IBranchRegion.getBranches()`; every `instanceof` fails and the result is `0`.
pub fn get_first_source_line_i_container(cx: &Ctx<'_>, container: Option<Container>) -> i32 {
	let Some(container) = container else {
		return 0;
	};
	if let Some(block) = as_i_block(container) {
		return block_utils::get_first_source_line(cx, block);
	}
	if let Some(cond_region) = as_i_condition_region(cx, container) {
		return i_condition_region::get_condition_source_line(cx, cond_region);
	}
	if let Some(branch_region) = as_i_branch_region(cx, container) {
		return get_first_source_line_list(cx, i_branch_region::get_branches(cx, branch_region).iter().copied());
	}
	if let Some(region) = as_i_region(container) {
		return get_first_source_line_list(cx, i_region::sub_blocks(cx, region).map(Some));
	}
	0
}

/// Java `private static int getFirstSourceLine(List<IContainer> containers)`.
/// Elements are `Option` because `IBranchRegion.getBranches()` holds nulls.
/// Takes a sequence (the borrowed `getSubBlocks()` or the branch list; 24f C1); the Java
/// `isEmpty()` early return is the empty loop.
fn get_first_source_line_list(cx: &Ctx<'_>, containers: impl IntoIterator<Item = Option<Container>>) -> i32 {
	for container in containers {
		let line: i32 = get_first_source_line_i_container(cx, container);
		if line != 0 {
			return line;
		}
	}
	0
}

/// Java `public static InsnNode getLastInsn(IContainer container)` (returns null in several branches).
pub fn get_last_insn(cx: &Ctx<'_>, container: Container) -> Option<InsnId> {
	if let Some(block) = as_i_block(container) {
		let insn_list: &[InsnId] = BlockRef::get_instructions(cx, block);
		if insn_list.is_empty() {
			return None;
		}
		Some(insn_list[insn_list.len() - 1])
	} else if as_i_branch_region(cx, container).is_some() {
		None
	} else if let Some(region) = as_i_region(container) {
		match i_region::sub_blocks(cx, region).next_back() {
			None => None,
			Some(last) => get_last_insn(cx, last),
		}
	} else {
		throw_unknown_container_type(cx, Some(container))
	}
}

/// Java `public static BlockInsnPair getLastInsnWithBlock(IContainer container)` (returns null in
/// several branches).
pub fn get_last_insn_with_block(cx: &Ctx<'_>, container: Container) -> Option<BlockInsnPair> {
	if let Some(block) = as_i_block(container) {
		let last_insn: Option<InsnId> = list_utils::last(BlockRef::get_instructions(cx, block.clone()));
		let Some(last_insn) = last_insn else {
			return None;
		};
		return Some(BlockInsnPair::new(block, last_insn));
	}
	if let Some(branch_region) = as_i_branch_region(cx, container) {
		let branches: JList<Option<Container>> = i_branch_region::get_branches(cx, branch_region);
		let count: i64 = branches.iter().filter(|b| b.is_some()).count() as i64;
		if count == 1 {
			// single branch
			for branch in branches.iter() {
				if let Some(branch) = *branch {
					return get_last_insn_with_block(cx, branch);
				}
			}
		}
		// several last instructions
		return None;
	}
	if let Some(region) = as_i_region(container) {
		return match i_region::sub_blocks(cx, region).next_back() {
			None => None,
			Some(last) => get_last_insn_with_block(cx, last),
		};
	}
	throw_unknown_container_type(cx, Some(container))
}

/// Java `public static IBlock getLastBlock(IContainer container)` (returns null in several branches).
pub fn get_last_block(cx: &Ctx<'_>, container: Container) -> Option<BlockRef> {
	if let Some(block) = as_i_block(container) {
		Some(block)
	} else if as_i_branch_region(cx, container).is_some() {
		None
	} else if let Some(region) = as_i_region(container) {
		match i_region::sub_blocks(cx, region).next_back() {
			None => None,
			Some(last) => get_last_block(cx, last),
		}
	} else {
		throw_unknown_container_type(cx, Some(container))
	}
}

/// Java `public static boolean isExitBlock(MethodNode mth, IContainer container)`.
pub fn is_exit_block(cx: &Ctx<'_>, mth: MethodId, container: Container) -> bool {
	if let Container::BlockNode(b) = container {
		return block_utils::is_exit_block_method_node_block_node(cx, mth, b);
	}
	false
}

/// Return true if last block in region has no successors or jump out insn (return or break)
///
/// Java `public static boolean hasExitBlock(IContainer container)`. Java passes null (the null
/// entries of `IBranchRegion.getBranches()` through `ListUtils.allMatch`), hence `Option`.
pub fn has_exit_block_i_container(cx: &Ctx<'_>, container: Option<Container>) -> bool {
	let Some(container) = container else {
		return false;
	};
	has_exit_block_i_container_i_container(cx, container, container)
}

/// Java `private static boolean hasExitBlock(IContainer rootContainer, IContainer container)`.
fn has_exit_block_i_container_i_container(cx: &Ctx<'_>, root_container: Container, container: Container) -> bool {
	if let Container::BlockNode(block_node) = container {
		if block_utils::is_exit_block_block_node(cx, block_node) {
			return true;
		}
		return is_insn_exit_container(cx, root_container, BlockRef::BlockNode(block_node));
	}
	if let Some(branch_region) = as_i_branch_region(cx, container) {
		let branches: JList<Option<Container>> = i_branch_region::get_branches(cx, branch_region);
		return list_utils::all_match(branches.iter(), |c| has_exit_block_i_container(cx, *c));
	}
	if let Some(block) = as_i_block(container) {
		return is_insn_exit_container(cx, root_container, block);
	}
	if let Some(region) = as_i_region(container) {
		return match i_region::sub_blocks(cx, region).next_back() {
			None => false,
			Some(last) => has_exit_block_i_container_i_container(cx, root_container, last),
		};
	}
	throw_unknown_container_type(cx, Some(container))
}

/// Java `private static boolean isInsnExitContainer(IContainer rootContainer, IBlock block)`.
fn is_insn_exit_container(cx: &Ctx<'_>, root_container: Container, block: BlockRef) -> bool {
	let last_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(block));
	let Some(last_insn) = last_insn else {
		return false;
	};
	let insn_type: InsnType = InsnNode::get_type(cx, last_insn);
	if insn_type == InsnType::RETURN {
		return true;
	}
	if insn_type == InsnType::THROW {
		// check if after throw execution can continue in current container
		let catch_attr: Option<AttrRef<CatchAttr>> = cx.body().insns[last_insn].get::<CatchAttr>(&a_type::EXC_CATCH);
		if let Some(catch_attr) = catch_attr {
			let handlers: Vec<HandlerId> = catch_attr.get().get_handlers().to_vec();
			for handler in handlers {
				// Java passes `handler.getHandlerBlock()` (nullable field); with a null block
				// `isRegionContainsBlock` compares `container == null` and always yields false.
				let contains = match ExceptionHandler::get_handler_block(cx, handler) {
					Some(handler_block) => is_region_contains_block(cx, root_container, handler_block),
					None => false,
				};
				if contains {
					return false;
				}
			}
		}
		return true;
	}
	if insn_type == InsnType::BREAK {
		let loop_info_attr_list: Option<AttrRef<AttrList<LoopId>>> =
			cx.body().insns[last_insn].get::<AttrList<LoopId>>(&a_type::LOOP);
		if let Some(loop_info_attr_list) = loop_info_attr_list {
			let loops: Vec<LoopId> = loop_info_attr_list.get().get_list().iter().copied().collect();
			for loop_info in loops {
				if !is_region_contains_block(cx, root_container, LoopInfo::get_start(cx, loop_info)) {
					return true;
				}
			}
		}
		let loop_label_attr: Option<AttrRef<LoopLabelAttr>> =
			cx.body().insns[last_insn].get::<LoopLabelAttr>(&a_type::LOOP_LABEL);
		if let Some(loop_label_attr) = loop_label_attr {
			let loop_: LoopId = loop_label_attr.get().get_loop();
			if !is_region_contains_block(cx, root_container, LoopInfo::get_start(cx, loop_)) {
				return true;
			}
		}
	}
	false
}

/// Java `public static boolean hasBreakInsn(IContainer container)`.
pub fn has_break_insn(cx: &Ctx<'_>, container: Container) -> bool {
	if let Some(block) = as_i_block(container) {
		block_utils::check_last_insn_type(cx, block, InsnType::BREAK)
	} else if let Some(region) = as_i_region(container) {
		match i_region::sub_blocks(cx, region).next_back() {
			None => false,
			Some(last) => has_break_insn(cx, last),
		}
	} else {
		// JAVA: unreachable — every Container is an IBlock or an IRegion.
		let container_string: JStr = container.java_to_string(cx);
		let mut sb = JStrBuilder::new();
		sb.append_str("Unknown container type: ");
		sb.append(&container_string);
		exceptions::throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()))
	}
}

/// Java `public static int insnsCount(IContainer container)`.
pub fn insns_count(cx: &Ctx<'_>, container: Container) -> i32 {
	if let Some(block) = as_i_block(container) {
		let insn_list: &[InsnId] = BlockRef::get_instructions(cx, block);
		let mut count: i32 = 0;
		for &insn in insn_list.iter() {
			if cx.body().insns[insn].contains_a_flag(AFlag::DONT_GENERATE) {
				continue;
			}
			count = count.wrapping_add(1);
		}
		return count;
	}
	if let Some(region) = as_i_region(container) {
		let mut count: i32 = 0;
		for block in i_region::sub_blocks(cx, region) {
			count = count.wrapping_add(insns_count(cx, block));
		}
		return count;
	}
	throw_unknown_container_type(cx, Some(container))
}

/// Java `public static List<InsnNode> collectInsns(MethodNode mth, IContainer container)`.
pub fn collect_insns(cx: &mut Ctx<'_>, mth: MethodId, container: Container) -> JList<InsnId> {
	let mut list: JList<InsnId> = JList::new();
	visit_blocks(cx, mth, container, |cx, block| {
		list.add_all(BlockRef::get_instructions(cx, block).iter().copied());
	});
	list
}

/// Java `public static boolean isEmpty(IContainer container)`.
/// Java callers pass null (`IfRegionVisitor.orderBranches`: `ifRegion.getElseRegion()`;
/// `InsnGen`: `ctor.getRegion()`) and rely on `isEmpty(null) == true`, hence `Option`.
pub fn is_empty(cx: &Ctx<'_>, container: Option<Container>) -> bool {
	!not_empty(cx, container)
}

/// Java `public static boolean notEmpty(@Nullable IContainer container)`.
pub fn not_empty(cx: &Ctx<'_>, container: Option<Container>) -> bool {
	let Some(container) = container else {
		return false;
	};
	if let Some(block) = as_i_block(container) {
		let insn_list: &[InsnId] = BlockRef::get_instructions(cx, block);
		for &insn_node in insn_list.iter() {
			if !cx.body().insns[insn_node].contains_a_flag(AFlag::DONT_GENERATE) {
				return true;
			}
		}
		return false;
	}
	if is_loop_region(cx, container) {
		return true;
	}
	if let Some(region) = as_i_region(container) {
		for block in i_region::sub_blocks(cx, region) {
			if not_empty(cx, Some(block)) {
				return true;
			}
		}
		return false;
	}
	throw_unknown_container_type(cx, Some(container))
}

/// Java `public static void getAllRegionBlocks(IContainer container, Set<IBlock> blocks)`.
///
/// Every Java caller (`ExcHandlersRegionMaker.processHandlersOutBlocks`,
/// `DotGraphUtils.processMethodRegion`) uses the set for `contains` / `removeAll` only and never
/// iterates it into output, so Java's iteration order doesn't matter: a lookup-only std set keyed
/// by `BlockRef`'s derived `Eq`/`Hash` (arena-ID identity = `BlockNode.equals` by id), since
/// `BlockRef` has no `JavaHash` (`BlockNode.hashCode` needs `cx`).
pub fn get_all_region_blocks(cx: &Ctx<'_>, container: Container, blocks: &mut std::collections::HashSet<BlockRef>) {
	if let Some(block) = as_i_block(container) {
		blocks.insert(block);
	} else if let Some(region) = as_i_region(container) {
		for block in i_region::sub_blocks(cx, region) {
			get_all_region_blocks(cx, block, blocks);
		}
	} else {
		throw_unknown_container_type(cx, Some(container));
	}
}

/// Java `public static boolean isRegionContainsBlock(IContainer container, BlockNode block)`.
pub fn is_region_contains_block(cx: &Ctx<'_>, container: Container, block: BlockId) -> bool {
	if as_i_block(container).is_some() {
		container == Container::BlockNode(block)
	} else if let Some(region) = as_i_region(container) {
		for b in i_region::sub_blocks(cx, region) {
			if is_region_contains_block(cx, b, block) {
				return true;
			}
		}
		false
	} else {
		throw_unknown_container_type(cx, Some(container))
	}
}

/// Java `public static IContainer getSingleSubBlock(IContainer container)` (returns null).
pub fn get_single_sub_block(cx: &Ctx<'_>, container: Container) -> Option<Container> {
	if let Some(region) = as_region(cx, container) {
		let sub_blocks: &[Container] = Region::sub_blocks_slice(cx, region);
		if sub_blocks.len() == 1 {
			return Some(ignore_simple_region_wrapper(cx, sub_blocks[0]));
		}
	}
	None
}

/// Java `private static IContainer ignoreSimpleRegionWrapper(IContainer container)`.
fn ignore_simple_region_wrapper(cx: &Ctx<'_>, mut container: Container) -> Container {
	loop {
		if let Some(region) = as_region(cx, container) {
			let sub_blocks: &[Container] = Region::sub_blocks_slice(cx, region);
			if sub_blocks.len() != 1 {
				return container;
			}
			container = sub_blocks[0];
		} else {
			return container;
		}
	}
}

/// Java `public static List<IContainer> getExcHandlersForRegion(IContainer region)`.
///
/// Elements are `eh.getHandlerRegion()`, a nullable field (OWNERSHIP.tsv
/// `ExceptionHandler.handlerRegion`), added as-is, hence `Option`.
pub fn get_exc_handlers_for_region(cx: &Ctx<'_>, region: Container) -> JList<Option<Container>> {
	let tb: Option<TryBlockId> = container_get_try_block(cx, region);
	if let Some(tb) = tb {
		let mut list: JList<Option<Container>> =
			JList::with_capacity(TryCatchBlockAttr::get_handlers_count(cx, tb).max(0) as usize);
		let handlers: Vec<HandlerId> = TryCatchBlockAttr::get_handlers(cx, tb).to_vec();
		for eh in handlers {
			list.add(ExceptionHandler::get_handler_region(cx, eh).map(Container::AbstractRegion));
		}
		return list;
	}
	JList::empty_list()
}

/// Java `public static List<LoopInfo> getLoopsStartInRegion(MethodNode mth, IRegion r)`.
pub fn get_loops_start_in_region(cx: &mut Ctx<'_>, mth: MethodId, r: RegionId) -> JList<LoopId> {
	let mut loops: JList<LoopId> = JList::new();
	visit_blocks(cx, mth, Container::AbstractRegion(r), |cx, b| {
		if block_contains_flag(cx, b.clone(), AFlag::LOOP_START) {
			loops.add_all(block_get_all::<LoopId>(cx, b, &a_type::LOOP));
		}
	});
	loops
}

/// Java `private static boolean isRegionContainsExcHandlerRegion(IContainer container, IRegion region)`.
/// `container` is null when `isRegionContainsRegion` was given a null container.
pub(crate) fn is_region_contains_exc_handler_region(cx: &Ctx<'_>, container: Option<Container>, region: RegionId) -> bool {
	if container == Some(Container::AbstractRegion(region)) {
		return true;
	}
	if let Some(r) = container.and_then(as_i_region) {
		// process sub blocks
		for b in i_region::sub_blocks(cx, r) {
			// process try block
			let tb: Option<TryBlockId> = container_get_try_block(cx, b);
			if let Some(tb) = tb {
				if as_i_region(b).is_some() {
					let handlers: Vec<HandlerId> = TryCatchBlockAttr::get_handlers(cx, tb).to_vec();
					for eh in handlers {
						let handler_region = ExceptionHandler::get_handler_region(cx, eh).map(Container::AbstractRegion);
						if is_region_contains_region(cx, handler_region, Some(region)) {
							return true;
						}
					}
				}
			}
			if is_region_contains_region(cx, Some(b), Some(region)) {
				return true;
			}
		}
	}
	false
}

/// Check if {@code region} contains in {@code container}.
/// <br>
/// For simple region (not from exception handlers) search in parents
/// otherwise run recursive search because exception handlers can have several parents
///
/// Java `public static boolean isRegionContainsRegion(IContainer container, IRegion region)`.
/// Both may be null in Java (`eh.getHandlerRegion()` as container; explicit `region == null` check).
pub fn is_region_contains_region(cx: &Ctx<'_>, container: Option<Container>, region: Option<RegionId>) -> bool {
	is_region_contains_region_in(cx, &cx.body().regions, container, region)
}

/// `isRegionContainsRegion` with the current body's region arena (`regions == &cx.body().regions`)
/// already resolved by the caller. Java's `getParent()` is a field read; resolving the body once per
/// walk (instead of a body lookup on every `getParent()` step) keeps hot callers such as
/// `ProcessVariables.isAllUseAfter` (subBlocks x usePlaces x depth) from being dominated by lookups.
pub(crate) fn is_region_contains_region_in(
	cx: &Ctx<'_>,
	regions: &Arena<RegionId, AbstractRegion>,
	container: Option<Container>,
	region: Option<RegionId>,
) -> bool {
	if container == region.map(Container::AbstractRegion) {
		return true;
	}
	let Some(mut region) = region else {
		return false;
	};
	// `IRegion.getParent()` is `AbstractRegion.parent` (`i_region::get_parent`, no kind dispatch).
	let mut parent: Option<RegionId> = regions[region].parent();
	while container != parent.map(Container::AbstractRegion) {
		let Some(p) = parent else {
			if regions[region].contains_i_jadx_attr_type(&a_type::EXC_HANDLER) {
				return is_region_contains_exc_handler_region(cx, container, region);
			}
			return false;
		};
		region = p;
		parent = regions[region].parent();
	}
	true
}

/// Java `public static IContainer getBlockContainer(IContainer container, IBlock block)` (returns null).
pub fn get_block_container(cx: &Ctx<'_>, container: Container, block: BlockRef) -> Option<Container> {
	if as_i_block(container).is_some() {
		return if container_is_block(container, block) { Some(container) } else { None };
	}
	if let Some(region) = as_i_region(container) {
		for c in i_region::sub_blocks(cx, region) {
			let res: Option<Container> = get_block_container(cx, c, block.clone());
			if let Some(res) = res {
				return if as_i_block(res).is_some() { Some(Container::AbstractRegion(region)) } else { Some(res) };
			}
		}
		return None;
	}
	throw_unknown_container_type(cx, Some(container))
}

/// Check if two blocks in same region on same level
/// TODO: Add 'region' annotation to all blocks to speed up checks
///
/// Java `public static boolean isBlocksInSameRegion(MethodNode mth, BlockNode firstBlock, BlockNode secondBlock)`.
pub fn is_blocks_in_same_region(cx: &Ctx<'_>, mth: MethodId, first_block: BlockId, second_block: BlockId) -> bool {
	let region: Option<RegionId> = MethodNode::get_region(cx, mth);
	let Some(region) = region else {
		return false;
	};
	let first_container: Option<Container> =
		get_block_container(cx, Container::AbstractRegion(region), BlockRef::BlockNode(first_block));
	if let Some(first_region) = first_container.and_then(as_i_region) {
		if as_i_branch_region(cx, Container::AbstractRegion(first_region)).is_some() {
			return false;
		}
		// Java `subBlocks.contains(secondBlock)`: `secondBlock.equals(e)` (BlockNode.equals: false
		// for anything that is not a BlockNode).
		return i_region::sub_blocks(cx, first_region).any(|e| match e {
			Container::BlockNode(b) => BlockRef::java_equals(cx, BlockRef::BlockNode(second_block), BlockRef::BlockNode(b)),
			_ => false,
		});
	}
	false
}

/// Java `public static boolean isDominatedBy(BlockNode dom, IContainer cont)`.
pub fn is_dominated_by(cx: &Ctx<'_>, dom: BlockId, cont: Container) -> bool {
	if cont == Container::BlockNode(dom) {
		return true;
	}
	if let Container::BlockNode(block) = cont {
		BlockNode::is_dominator(cx, block, dom)
	} else if as_i_block(cont).is_some() {
		false
	} else if let Some(region) = as_i_region(cont) {
		for c in i_region::sub_blocks(cx, region) {
			if !is_dominated_by(cx, dom, c) {
				return false;
			}
		}
		true
	} else {
		throw_unknown_container_type(cx, Some(cont))
	}
}

/// Java `public static boolean hasPathThroughBlock(BlockNode block, IContainer cont)`.
pub fn has_path_through_block(cx: &Ctx<'_>, block: BlockId, cont: Container) -> bool {
	if cont == Container::BlockNode(block) {
		return true;
	}
	if let Container::BlockNode(cont_block) = cont {
		return block_utils::is_path_exists_block_node_block_node(cx, block, cont_block);
	}
	if as_i_block(cont).is_some() {
		return false;
	}
	if let Some(region) = as_i_region(cont) {
		for c in i_region::sub_blocks(cx, region) {
			if has_path_through_block(cx, block, c) {
				return true;
			}
		}
		return false;
	}
	throw_unknown_container_type(cx, Some(cont))
}

/// Not Java (PORTING.md 29 H3): `has_path_through_block(cx, reach.start(), cont)` with the leaf
/// `isPathExists(block, (BlockNode) cont)` answered by `reach`, which has that call's value,
/// exceptions and (no) effects. Recursion order, the `block == cont` and `IBlock` cases and the
/// unknown-container throw are Java's.
pub(crate) fn has_path_through_block_reach(cx: &Ctx<'_>, reach: &block_utils::CleanReach<'_>, cont: Container) -> bool {
	let block = reach.start();
	if cont == Container::BlockNode(block) {
		return true;
	}
	if let Container::BlockNode(cont_block) = cont {
		return reach.is_path_exists(cx, cont_block);
	}
	if as_i_block(cont).is_some() {
		return false;
	}
	if let Some(region) = as_i_region(cont) {
		for c in i_region::sub_blocks(cx, region) {
			if has_path_through_block_reach(cx, reach, c) {
				return true;
			}
		}
		return false;
	}
	throw_unknown_container_type(cx, Some(cont))
}

/// Check if path exists from block to container start.
/// Return false if block is inside container.
///
/// Java `public static boolean isPathExists(BlockNode block, IContainer container)`.
pub fn is_path_exists(cx: &Ctx<'_>, block: BlockId, container: Container) -> bool {
	let first_block: Option<BlockId> = get_first_block_node_i_container(cx, container);
	if let Some(first_block) = first_block {
		return block_utils::is_path_exists_block_node_block_node(cx, block, first_block);
	}
	false
}

/// Java `protected static String unknownContainerType(IContainer container)`.
/// `container.getClass()` renders as `Class.toString()`: `"class " + <fully qualified name>`.
pub(crate) fn unknown_container_type(cx: &Ctx<'_>, container: Option<Container>) -> JStr {
	let Some(container) = container else {
		return JStr::from("Null container variable");
	};
	let class_name: &str = match container {
		Container::BlockNode(_) => "jadx.core.dex.nodes.BlockNode",
		Container::InsnContainer(_) => "jadx.core.dex.nodes.InsnContainer",
		Container::AbstractRegion(r) => match cx.body().regions[r].kind {
			AbstractRegionKind::Region(..) => "jadx.core.dex.regions.Region",
			AbstractRegionKind::SwitchRegion(..) => "jadx.core.dex.regions.SwitchRegion",
			AbstractRegionKind::SynchronizedRegion(..) => "jadx.core.dex.regions.SynchronizedRegion",
			AbstractRegionKind::TryCatchRegion(..) => "jadx.core.dex.regions.TryCatchRegion",
			AbstractRegionKind::IfRegion(..) => "jadx.core.dex.regions.conditions.IfRegion",
			AbstractRegionKind::LoopRegion(..) => "jadx.core.dex.regions.loops.LoopRegion",
		},
	};
	let mut sb = JStrBuilder::new();
	sb.append_str("Unknown container type: ");
	sb.append_str("class ");
	sb.append_str(class_name);
	sb.build()
}

/// Anonymous `AbstractRegionVisitor` of `visitBlocks` (`RegionUtils$1`): overrides `processBlock`;
/// the other members delegate to the inherited `AbstractRegionVisitor` bodies.
struct VisitBlocksVisitor<F> {
	visitor: F,
}

impl<F: FnMut(&mut Ctx<'_>, BlockRef)> IRegionVisitor for VisitBlocksVisitor<F> {
	fn process_block(&mut self, cx: &mut Ctx<'_>, _mth: MethodId, block: BlockRef) {
		(self.visitor)(cx, block);
	}

	fn enter_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool {
		AbstractRegionVisitor::enter_region(cx, mth, region)
	}

	fn leave_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) {
		AbstractRegionVisitor::leave_region(cx, mth, region)
	}
}

/// Java `public static void visitBlocks(MethodNode mth, IContainer container, Consumer<IBlock> visitor)`.
pub fn visit_blocks(cx: &mut Ctx<'_>, mth: MethodId, container: Container, visitor: impl FnMut(&mut Ctx<'_>, BlockRef)) {
	let mut v = VisitBlocksVisitor { visitor };
	depth_region_traversal::traverse_method_node_i_container_i_region_visitor(cx, mth, container, &mut v);
}

/// Anonymous `AbstractRegionVisitor` of `visitBlockNodes` (`RegionUtils$2`): overrides
/// `processBlock` only; the other members delegate to the inherited `AbstractRegionVisitor` bodies.
struct VisitBlockNodesVisitor<F> {
	visitor: F,
}

impl<F: FnMut(&mut Ctx<'_>, BlockId)> IRegionVisitor for VisitBlockNodesVisitor<F> {
	fn process_block(&mut self, cx: &mut Ctx<'_>, _mth: MethodId, block: BlockRef) {
		if let BlockRef::BlockNode(b) = block {
			(self.visitor)(cx, b);
		}
	}

	fn enter_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool {
		AbstractRegionVisitor::enter_region(cx, mth, region)
	}

	fn leave_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) {
		AbstractRegionVisitor::leave_region(cx, mth, region)
	}
}

/// Java `public static void visitBlockNodes(MethodNode mth, IContainer container, Consumer<BlockNode> visitor)`.
pub fn visit_block_nodes(cx: &mut Ctx<'_>, mth: MethodId, container: Container, visitor: impl FnMut(&mut Ctx<'_>, BlockId)) {
	let mut v = VisitBlockNodesVisitor { visitor };
	depth_region_traversal::traverse_method_node_i_container_i_region_visitor(cx, mth, container, &mut v);
}

/// Anonymous `AbstractRegionVisitor` of `visitRegions` (`RegionUtils$3`): overrides `enterRegion`
/// only; `processBlock` / `leaveRegion` delegate to the inherited `AbstractRegionVisitor` bodies.
struct VisitRegionsVisitor<F> {
	visitor: F,
}

impl<F: FnMut(&mut Ctx<'_>, RegionId) -> bool> IRegionVisitor for VisitRegionsVisitor<F> {
	fn process_block(&mut self, cx: &mut Ctx<'_>, mth: MethodId, block: BlockRef) {
		AbstractRegionVisitor::process_block(cx, mth, block)
	}

	fn enter_region(&mut self, cx: &mut Ctx<'_>, _mth: MethodId, region: RegionId) -> bool {
		(self.visitor)(cx, region)
	}

	fn leave_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) {
		AbstractRegionVisitor::leave_region(cx, mth, region)
	}
}

/// Java `public static void visitRegions(MethodNode mth, IContainer container, Predicate<IRegion> visitor)`.
pub fn visit_regions(cx: &mut Ctx<'_>, mth: MethodId, container: Container, visitor: impl FnMut(&mut Ctx<'_>, RegionId) -> bool) {
	let mut v = VisitRegionsVisitor { visitor };
	depth_region_traversal::traverse_method_node_i_container_i_region_visitor(cx, mth, container, &mut v);
}

/// Java `public static @Nullable IContainer getNextContainer(MethodNode mth, IRegion region)`.
pub fn get_next_container(cx: &Ctx<'_>, _mth: MethodId, region: RegionId) -> Option<Container> {
	let parent: RegionId = i_region::get_parent(cx, region).expect("NPE: region.getParent()");
	// Java `subBlocks.indexOf(region)` (`region.equals(e)`, identity for regions; first match),
	// then `subBlocks.get(index + 1)` if in range: the element after the first match on the
	// borrowed sequence (24f C1).
	let mut sub_blocks = i_region::sub_blocks(cx, parent);
	while let Some(c) = sub_blocks.next() {
		if c == Container::AbstractRegion(region) {
			return sub_blocks.next();
		}
	}
	None
}

/// Add a flag to all blocks in a region
///
/// Java `public static void addToAll(MethodNode mth, IContainer container, AFlag flag)`.
pub fn add_to_all(cx: &mut Ctx<'_>, mth: MethodId, container: Container, flag: AFlag) {
	visit_blocks(cx, mth, container, |cx, t| {
		block_add_flag(cx, t, flag);
	});
}
