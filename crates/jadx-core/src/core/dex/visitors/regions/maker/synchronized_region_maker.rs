// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/maker/SynchronizedRegionMaker.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::const_class_node::ConstClassNode;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::i_region;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::regions::region::Region;
use crate::core::dex::regions::synchronized_region::SynchronizedRegion;
use crate::core::dex::visitors::regions::clean_regions;
use crate::core::dex::visitors::regions::maker::region_maker::RegionMaker;
use crate::core::utils::block_utils;
use crate::core::utils::block_utils::{get_next_block, is_path_exists_block_node_block_node};
use crate::core::utils::insn_remover;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, InsnId, MethodId, RegionId};
use crate::java::util::LinkedHashSet;
use crate::java::{JStr, JStrBuilder};

// Java `private static final Logger LOG = LoggerFactory.getLogger(SynchronizedRegionMaker.class);`
// is never used in the Java class; logging goes through `tracing` (PORTING.md).

/// Java `public class SynchronizedRegionMaker`.
///
/// OWNERSHIP.tsv: `mth: MethodId` (root), `regionMaker: RegionMaker` (value, borrowed). The
/// `RegionMaker` creates this object (`new SynchronizedRegionMaker(mth, this)`) and shares itself
/// with it, so it is held as a mutable borrow for the lifetime of this object (same shape as
/// `ExcHandlersRegionMaker`).
pub struct SynchronizedRegionMaker<'a> {
	mth: MethodId,
	region_maker: &'a mut RegionMaker,
}

impl<'a> SynchronizedRegionMaker<'a> {
	/// Java `SynchronizedRegionMaker(MethodNode mth, RegionMaker regionMaker)` (package-private).
	pub(crate) fn new(mth: MethodId, region_maker: &'a mut RegionMaker) -> SynchronizedRegionMaker<'a> {
		SynchronizedRegionMaker { mth, region_maker }
	}

	/// Java `BlockNode process(IRegion curRegion, BlockNode block, InsnNode insn, RegionStack stack)`.
	///
	/// The Java `stack` parameter is always `regionMaker.stack` (the only call site,
	/// `RegionMaker.traverse`, passes its own field), so it is not a separate parameter here: it is
	/// re-fetched from the region maker at each use (`get_stack_mut()`), which is the same object.
	pub(crate) fn process(&mut self, cx: &mut Ctx<'_>, cur_region: RegionId, block: BlockId, insn: InsnId) -> Option<BlockId> {
		let synch_region: RegionId = SynchronizedRegion::new(cx, cur_region, insn);
		SynchronizedRegion::get_sub_blocks_mut(cx, synch_region).push(Container::BlockNode(block));
		i_region::get_sub_blocks_mut(cx, cur_region).add(Container::AbstractRegion(synch_region));

		let mut exits: LinkedHashSet<BlockId> = LinkedHashSet::default();
		// JAVA: `Set<BlockNode> cacheSet = new HashSet<>();` -- only used for membership checks (never
		// iterated), so an insertion-ordered set is behaviorally identical; `BlockId` has no `JavaHash`.
		let mut cache_set: LinkedHashSet<BlockId> = LinkedHashSet::default();
		let arg0: ArgId = InsnNode::get_arg(cx, insn, 0);
		traverse_monitor_exits(cx, synch_region, arg0, block, &mut exits, &mut cache_set);

		let exit_insns: Vec<InsnId> = SynchronizedRegion::get_exit_insns(cx, synch_region).to_vec();
		for &exit_insn in exit_insns.iter() {
			let insn_block: Option<BlockId> = block_utils::get_block_by_insn_method_node_insn_node(cx, self.mth, Some(exit_insn));
			if let Some(insn_block) = insn_block {
				cx.body_mut().blocks[insn_block].add_a_flag(AFlag::DONT_GENERATE);
			}
			// remove arg from MONITOR_EXIT to allow inline in MONITOR_ENTER
			let _ = InsnNode::remove_arg_int(cx, exit_insn, 0);
			cx.body_mut().insns[exit_insn].add_a_flag(AFlag::DONT_GENERATE);
		}

		let body: Option<BlockId> = get_next_block(cx, block);
		let body: BlockId = match body {
			Some(body) => body,
			None => {
				MethodNode::add_warn(&mut *cx.root, self.mth, JStr::from("Unexpected end of synchronized block"));
				return None;
			}
		};
		let mut exit: Option<BlockId> = None;
		if exits.len() == 1 {
			let first: BlockId = *exits.iter().next().expect("NoSuchElementException");
			exit = get_next_block(cx, first);
		} else if exits.len() > 1 {
			cache_set.clear();
			exit = traverse_monitor_exits_cross(cx, body, &exits, &mut cache_set);
		}

		self.region_maker.get_stack_mut().push(synch_region);
		if let Some(exit) = exit {
			self.region_maker.get_stack_mut().add_exit(Some(exit));
		} else {
			let exits_list: Vec<BlockId> = exits.iter().copied().collect();
			for &exit_block in exits_list.iter() {
				// don't add exit blocks which leads to method end blocks ('return', 'throw', etc)
				let list: Vec<BlockId> = block_utils::build_simple_path(cx, Some(exit_block)).to_vec();
				if list.is_empty()
					|| !block_utils::is_exit_block_method_node_block_node(
						cx,
						self.mth,
						*utils::last_list(&list).expect("NPE: Utils.last(list)"),
					) {
					self.region_maker.get_stack_mut().add_exit(Some(exit_block));
					// we can still try using this as an exit block to make sure it's visited.
					exit = Some(exit_block);
				}
			}
		}
		let made: RegionId = self.region_maker.make_region(cx, body);
		SynchronizedRegion::get_sub_blocks_mut(cx, synch_region).push(Container::AbstractRegion(made));
		self.region_maker.get_stack_mut().pop();
		exit
	}
}

/// Traverse from monitor-enter thru successors and collect blocks contains monitor-exit
///
/// Java `private static void traverseMonitorExits(SynchronizedRegion region, InsnArg arg,
/// BlockNode block, Set<BlockNode> exits, Set<BlockNode> visited)`.
fn traverse_monitor_exits(
	cx: &mut Ctx<'_>,
	region: RegionId,
	arg: ArgId,
	block: BlockId,
	exits: &mut LinkedHashSet<BlockId>,
	visited: &mut LinkedHashSet<BlockId>,
) {
	visited.insert(block);
	let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
	for &insn in insns.iter() {
		if InsnNode::get_type(cx, insn) == InsnType::MONITOR_EXIT
			&& InsnNode::get_args_count(cx, insn) > 0
			&& InsnArg::java_equals(cx, InsnNode::get_arg(cx, insn, 0), arg)
		{
			exits.insert(block);
			SynchronizedRegion::get_exit_insns_mut(cx, region).push(insn);
			return;
		}
	}
	let successors: Vec<BlockId> = BlockNode::get_successors(cx, block).to_vec();
	for &node in successors.iter() {
		if !visited.contains(&node) {
			traverse_monitor_exits(cx, region, arg, node, exits, visited);
		}
	}
}

/// Traverse from monitor-enter thru successors and search for exit paths cross
///
/// Java `private static BlockNode traverseMonitorExitsCross(BlockNode block, Set<BlockNode> exits,
/// Set<BlockNode> visited)`.
fn traverse_monitor_exits_cross(
	cx: &Ctx<'_>,
	block: BlockId,
	exits: &LinkedHashSet<BlockId>,
	visited: &mut LinkedHashSet<BlockId>,
) -> Option<BlockId> {
	visited.insert(block);
	let clean_successors: Vec<BlockId> = BlockNode::get_clean_successors(cx, block).to_vec();
	for &node in clean_successors.iter() {
		let mut cross: bool = true;
		for &exit_block in exits.iter() {
			let p: bool = is_path_exists_block_node_block_node(cx, exit_block, node);
			if !p {
				cross = false;
				break;
			}
		}
		if cross {
			return Some(node);
		}
		if !visited.contains(&node) {
			let res: Option<BlockId> = traverse_monitor_exits_cross(cx, node, exits, visited);
			if res.is_some() {
				return res;
			}
		}
	}
	None
}

/// Java `public static void removeSynchronized(MethodNode mth)`.
pub fn remove_synchronized(cx: &mut Ctx<'_>, mth: MethodId) {
	let start_region: RegionId = MethodNode::get_region(cx, mth).expect("NPE: mth.getRegion()");
	let first: Option<Container> = {
		let sub_blocks = Region::get_sub_blocks(cx, start_region);
		if sub_blocks.is_empty() { None } else { Some(sub_blocks[0].clone()) }
	};
	if let Some(Container::AbstractRegion(synch_region)) = first {
		if matches!(cx.body().regions[synch_region].kind, AbstractRegionKind::SynchronizedRegion(..)) {
			let sync_insn: InsnId = SynchronizedRegion::get_enter_insn(cx, synch_region);
			if can_remove_sync_block(cx, mth, sync_insn) {
				// replace synchronized block with an inner region
				let inner: RegionId = SynchronizedRegion::get_region(cx, synch_region);
				Region::get_sub_blocks_mut(cx, start_region)[0] = Container::AbstractRegion(inner);
				// remove 'monitor-enter' instruction
				insn_remover::remove_method_node_insn_node(cx, mth, Some(sync_insn));
				// remove 'monitor-exit' instruction
				let exit_insns: Vec<InsnId> = SynchronizedRegion::get_exit_insns(cx, synch_region).to_vec();
				for &exit in exit_insns.iter() {
					insn_remover::remove_method_node_insn_node(cx, mth, Some(exit));
				}
				// run region cleaner again
				clean_regions::process(cx, mth);
				// assume that CodeShrinker will be run after this
			}
		}
	}
}

/// Java `private static boolean canRemoveSyncBlock(MethodNode mth, InsnNode synchInsn)`.
fn can_remove_sync_block(cx: &mut Ctx<'_>, mth: MethodId, synch_insn: InsnId) -> bool {
	let sync_arg: ArgId = InsnNode::get_arg(cx, synch_insn, 0);
	if MethodNode::get_access_flags(&*cx.root, mth).is_static() {
		if InsnArg::is_insn_wrap(cx, sync_arg) && InsnArg::is_const(cx, sync_arg) {
			let const_insn: InsnId = InsnArg::unwrap(cx, sync_arg).expect("NPE: syncArg.unwrap()");
			if InsnNode::get_type(cx, const_insn) == InsnType::CONST_CLASS {
				let cls_type = ConstClassNode::get_cls_type(cx, const_insn);
				let parent_class = MethodNode::get_parent_class(&*cx.root, mth);
				if cls_type == ClassNode::get_type(&*cx.root, parent_class) {
					return true;
				}
			}
		}
		let mut msg = JStrBuilder::new();
		msg.append_str("In static synchronized method top region not synchronized by class const: ");
		msg.append(&InsnArg::to_jstring(cx, sync_arg));
		MethodNode::add_warn_comment_string(&mut *cx.root, mth, msg.build());
	} else {
		if InsnArg::is_this(cx, sync_arg) {
			return true;
		}
		let mut msg = JStrBuilder::new();
		msg.append_str("In synchronized method top region not synchronized by 'this': ");
		msg.append(&InsnArg::to_jstring(cx, sync_arg));
		MethodNode::add_warn_comment_string(&mut *cx.root, mth, msg.build());
	}
	false
}
