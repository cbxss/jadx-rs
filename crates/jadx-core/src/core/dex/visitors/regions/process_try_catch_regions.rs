// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/ProcessTryCatchRegions.java

//! Java `public class ProcessTryCatchRegions extends AbstractRegionVisitor`.
//!
//! Extract blocks to separate try/catch region.
//!
//! TYPES.tsv: value class with identity equality. It has no fields and only static members, and
//! no `AbstractRegionVisitor` method is overridden, so the class is this module and its statics are
//! free functions (`DepthRegionTraversal` pattern). A unit struct is kept for the Java type name.

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::i_region;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::regions::abstract_region::{AbstractRegion, AbstractRegionKind};
use crate::core::dex::regions::loops::loop_region::LoopRegion;
use crate::core::dex::regions::region::Region;
use crate::core::dex::regions::try_catch_region::TryCatchRegion;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::trycatch::try_catch_block_attr::TryCatchBlockAttr;
use crate::core::dex::visitors::regions::depth_region_traversal;
use crate::core::dex::visitors::regions::i_region_iterative_visitor::IRegionIterativeVisitor;
use crate::core::utils::block_utils;
use crate::core::utils::region_utils;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, HandlerId, MethodId, RegionId, TryBlockId};
use crate::java::{JList, JStrBuilder};

/// Java `public class ProcessTryCatchRegions extends AbstractRegionVisitor` (no state).
pub struct ProcessTryCatchRegions;

/// Java `public static void process(MethodNode mth)`.
pub fn process(cx: &mut Ctx<'_>, mth: MethodId) {
	let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
	if MethodNode::is_no_code(&*cx.root, mth) || MethodNode::is_no_exception_handlers(cx, mth) {
		return;
	}
	let mut try_blocks: JList<TryBlockId> = collect_try_catch_blocks(cx, mth);
	if try_blocks.is_empty() {
		return;
	}
	let mut visitor = ProcessLambda { try_blocks: &mut try_blocks };
	depth_region_traversal::traverse_including_exc_handlers(cx, mth, &mut visitor);
}

/// Java lambda `(regionMth, region) -> { ... }` passed as `IRegionIterativeVisitor` in `process`;
/// captures the local `tryBlocks` list.
struct ProcessLambda<'a> {
	try_blocks: &'a mut JList<TryBlockId>,
}

// Java lambda class: `<Outer>$$Lambda` (per-run `/0x..` suffix dropped, DIVERGENCES.md).
impl crate::java::JavaObject for ProcessLambda<'_> {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.regions.ProcessTryCatchRegions$$Lambda"
	}
}

impl IRegionIterativeVisitor for ProcessLambda<'_> {
	fn visit_region(&mut self, cx: &mut Ctx<'_>, region_mth: MethodId, region: RegionId) -> bool {
		let changed: bool = check_and_wrap(cx, region_mth, self.try_blocks, region);
		changed && !self.try_blocks.is_empty()
	}
}

/// Java `private static List<TryCatchBlockAttr> collectTryCatchBlocks(MethodNode mth)`.
fn collect_try_catch_blocks(cx: &Ctx<'_>, mth: MethodId) -> JList<TryBlockId> {
	// Java `mth.getAll(AType.TRY_BLOCKS_LIST)`: absent attribute -> `Collections.emptyList()`.
	// The list is only copied (`new ArrayList<>(list)`), so a snapshot of its elements is equivalent.
	let list: Vec<TryBlockId> = match cx.root.arenas.methods[mth].get_all::<TryBlockId>(&a_type::TRY_BLOCKS_LIST) {
		Some(list) => list.get().get_list().iter().copied().collect(),
		None => Vec::new(),
	};
	if list.is_empty() {
		return JList::empty_list();
	}
	let mut try_blocks: JList<TryBlockId> = JList::from(list);
	// move parent try block to top
	// JAVA: the comparator is not a consistent total order; Java's TimSort and Rust's stable sort may
	// order such inputs differently (see guide_gaps).
	try_blocks.sort_by(|&a, &b| {
		if a == b {
			std::cmp::Ordering::Equal
		} else if TryCatchBlockAttr::get_outer_try_block(cx, a) == Some(b) {
			std::cmp::Ordering::Greater
		} else {
			std::cmp::Ordering::Less
		}
	});
	try_blocks
}

/// Java `private static boolean checkAndWrap(MethodNode mth, List<TryCatchBlockAttr> tryBlocks, IRegion region)`.
fn check_and_wrap(cx: &mut Ctx<'_>, mth: MethodId, try_blocks: &mut JList<TryBlockId>, region: RegionId) -> bool {
	// search top splitter block in this region (don't need to go deeper)
	// JAVA: for-each over tryBlocks; the body returns right after modifying the list, so iterating a
	// snapshot of the elements is equivalent.
	let snapshot: Vec<TryBlockId> = try_blocks.to_vec();
	for tb in snapshot {
		let top_splitter: Option<BlockId> = TryCatchBlockAttr::get_top_splitter(cx, tb);
		// Java `region.getSubBlocks().contains(topSplitter)`: sub blocks are never null, so a null
		// topSplitter is never contained.
		let Some(top_splitter) = top_splitter else {
			continue;
		};
		if i_region::get_sub_blocks(cx, region).contains(&Container::BlockNode(top_splitter)) {
			if !wrap_blocks(cx, Some(region), tb, top_splitter) {
				let mut msg = JStrBuilder::new();
				msg.append_str("Can't wrap try/catch for region: ");
				msg.append(&i_region::to_jstring(cx, region));
				MethodNode::add_warn(&mut *cx.root, mth, msg.build());
			}
			// Java `tryBlocks.remove(tb)`: `List.remove(Object)` uses `TryCatchBlockAttr.equals`.
			try_blocks.remove_first(|&o| TryCatchBlockAttr::java_equals(cx, tb, o));
			return true;
		}
	}
	false
}

/// Java `private static boolean wrapBlocks(IRegion replaceRegion, TryCatchBlockAttr tb, BlockNode dominator)`.
///
/// Extract all block dominated by 'dominator' to separate region and mark as try/catch block.
/// `replace_region` is `None` when Java passes a null `loop.getBody()` / `getParent()`.
fn wrap_blocks(cx: &mut Ctx<'_>, replace_region: Option<RegionId>, tb: TryBlockId, dominator: BlockId) -> bool {
	let Some(replace_region) = replace_region else {
		return false;
	};
	if let AbstractRegionKind::LoopRegion(..) = cx.body().regions[replace_region].kind {
		let body = LoopRegion::get_body(cx, replace_region);
		return wrap_blocks(cx, body, tb, dominator);
	}
	// Java `replaceRegion instanceof IBranchRegion`: implementors SwitchRegion, TryCatchRegion, IfRegion.
	if matches!(
		cx.body().regions[replace_region].kind,
		AbstractRegionKind::SwitchRegion(..) | AbstractRegionKind::TryCatchRegion(..) | AbstractRegionKind::IfRegion(..)
	) {
		let parent = i_region::get_parent(cx, replace_region);
		return wrap_blocks(cx, parent, tb, dominator);
	}

	let try_region: RegionId = Region::new(cx, replace_region);
	// Java `List<IContainer> subBlocks = replaceRegion.getSubBlocks()`: the live list (replaceRegion is
	// a Region or SynchronizedRegion here). The loop below does not modify it, so it reads a snapshot;
	// the later `removeAll` goes through `get_sub_blocks_mut`.
	let sub_blocks: JList<Container> = i_region::get_sub_blocks(cx, replace_region);
	// traverse the enclosing region for blocks that have a path from the dominator but don't have a
	// path from any of the exception handlers i.e. they are not before the end of the try block so
	// should be inside the try block.
	//
	// Not Java (PORTING.md 29 H3): every `hasPathThroughBlock(dominator, ..)` of the loop has the
	// same source, so its leaf `isPathExists` queries are answered by one `CleanReach` of
	// `dominator`. The loop is split in two phases so that the reach lives only under a shared
	// borrow: (1) Java's tests, in order, collecting the containers Java adds; (2) the adds, in the
	// same order. The tests read sub-block lists, blocks, the CFG and `tb`'s handlers; the adds
	// write `cont.parent` and the fresh `tryRegion`'s list, which no test reads (`tryRegion` is no
	// container's descendant). So the tests give the same answers in either order. When a test
	// throws, the adds Java made before it are made first and then the same panic continues
	// (`resume_unwind` of the original payload; the panic hook already ran at the throw), so the
	// state and the exception are Java's.
	let mut to_add: Vec<Container> = Vec::new();
	let tests = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
		let cx: &Ctx<'_> = &*cx;
		let reach = block_utils::CleanReach::new(cx, dominator);
		for &cont in sub_blocks.iter() {
			if region_utils::has_path_through_block_reach(cx, &reach, cont) {
				if is_handler_path(cx, tb, cont) {
					// this block/region has a path from an exception handler so is after the end of the try block
					continue;
				}
				to_add.push(cont);
			}
		}
	}));
	for cont in to_add {
		Region::add_i_container(cx, try_region, cont);
	}
	if let Err(payload) = tests {
		std::panic::resume_unwind(payload);
	}
	if Region::get_sub_blocks(cx, try_region).is_empty() {
		return false;
	}

	let try_catch_region: RegionId = TryCatchRegion::new(cx, replace_region, Container::AbstractRegion(try_region));
	i_region::set_parent(cx, try_region, Some(try_catch_region));
	TryCatchRegion::set_try_catch_block(cx, try_catch_region, tb);

	// replace first node by region
	let first_node: Container = Region::get_sub_blocks(cx, try_region)[0];
	if !i_region::replace_sub_block(cx, replace_region, first_node, Container::AbstractRegion(try_catch_region)) {
		return false;
	}
	// Java `subBlocks.removeAll(tryRegion.getSubBlocks())`: `IContainer.equals` is identity.
	let try_sub_blocks: JList<Container> = Region::get_sub_blocks(cx, try_region);
	i_region::get_sub_blocks_mut(cx, replace_region).remove_if(|c| try_sub_blocks.contains(c));

	// fix parents for tryRegion sub blocks
	for &cont in Region::get_sub_blocks(cx, try_region).iter() {
		if let Container::AbstractRegion(a_reg) = cont {
			AbstractRegion::set_parent(cx, a_reg, Some(try_region));
		}
	}
	true
}

/// Java `private static boolean isHandlerPath(TryCatchBlockAttr tb, IContainer container)`.
fn is_handler_path(cx: &Ctx<'_>, tb: TryBlockId, container: Container) -> bool {
	let handlers: Vec<HandlerId> = TryCatchBlockAttr::get_handlers(cx, tb).to_vec();
	for h in handlers {
		let handler_block: Option<BlockId> = ExceptionHandler::get_handler_block(cx, h);
		if let Some(handler_block) = handler_block {
			if !cx.body().blocks[handler_block].attr_node.contains_a_flag(AFlag::REMOVE)
				&& region_utils::is_path_exists(cx, handler_block, container)
			{
				return true;
			}
		}
	}
	false
}
