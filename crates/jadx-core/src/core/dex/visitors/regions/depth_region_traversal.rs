// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/DepthRegionTraversal.java

use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::i_region;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::visitors::regions::i_region_iterative_visitor::IRegionIterativeVisitor;
use crate::core::dex::visitors::regions::i_region_partial_visitor::IRegionPartialVisitor;
use crate::core::dex::visitors::regions::i_region_visitor::IRegionVisitor;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::list_utils;
use crate::ir::context::Ctx;
use crate::ir::{HandlerId, MethodId, RegionId};
use crate::java::JList;
use crate::jthrow;

// Java `public class DepthRegionTraversal` with a private constructor: only static members, so the
// class is this module and its statics are free functions.

const ITERATIVE_LIMIT_MULTIPLIER: i32 = 5;

/// Java `public static void traverse(MethodNode mth, IRegionVisitor visitor)`.
pub fn traverse_method_node_i_region_visitor<V: IRegionVisitor + ?Sized>(cx: &mut Ctx<'_>, mth: MethodId, visitor: &mut V) {
	let start = MethodNode::get_region(cx, mth).map(Container::AbstractRegion);
	jadx_java::jframe!("jadx.core.dex.visitors.regions.DepthRegionTraversal", "traverse", "DepthRegionTraversal.java", 27; "traverseInternal", "getRegion");
	traverse_internal(cx, mth, visitor, start);
}

/// Java `public static void traverse(MethodNode mth, IContainer container, IRegionVisitor visitor)`.
pub fn traverse_method_node_i_container_i_region_visitor<V: IRegionVisitor + ?Sized>(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	container: Container,
	visitor: &mut V,
) {
	jadx_java::jframe!("jadx.core.dex.visitors.regions.DepthRegionTraversal", "traverse", "DepthRegionTraversal.java", 31; "traverseInternal");
	traverse_internal(cx, mth, visitor, Some(container));
}

/// Java `public static <R> @Nullable R traversePartial(MethodNode mth, IRegionPartialVisitor<R> visitor)`.
pub fn traverse_partial_method_node_i_region_partial_visitor<R, V: IRegionPartialVisitor<R> + ?Sized>(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	visitor: &mut V,
) -> Option<R> {
	let start = MethodNode::get_region(cx, mth).map(Container::AbstractRegion);
	traverse_partial_internal(cx, mth, visitor, start)
}

/// Java `public static <R> @Nullable R traversePartial(MethodNode mth, IContainer container, IRegionPartialVisitor<R> visitor)`.
pub fn traverse_partial_method_node_i_container_i_region_partial_visitor<R, V: IRegionPartialVisitor<R> + ?Sized>(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	container: Container,
	visitor: &mut V,
) -> Option<R> {
	traverse_partial_internal(cx, mth, visitor, Some(container))
}

/// Java `visitor.getClass().getName()` used in the limit exception message.
// DIVERGENCE: Rust has no runtime Java class name; the Rust type name of the visitor stands in.
fn visitor_class_name<V: ?Sized>() -> &'static str {
	std::any::type_name::<V>()
}

/// Java `mth.getBasicBlocks().size()` (NPE when blocks are null, as in Java).
fn basic_blocks_size(cx: &Ctx<'_>, mth: MethodId) -> i32 {
	MethodNode::get_basic_blocks(cx, mth).expect("NPE: MethodNode.getBasicBlocks() is null").len() as i32
}

/// Java `public static void traverseIterative(MethodNode mth, IRegionIterativeVisitor visitor)`.
pub fn traverse_iterative<V: IRegionIterativeVisitor + ?Sized>(cx: &mut Ctx<'_>, mth: MethodId, visitor: &mut V) {
	let mut repeat: bool;
	let mut k: i32 = 0;
	let limit: i32 = ITERATIVE_LIMIT_MULTIPLIER.wrapping_mul(basic_blocks_size(cx, mth));
	loop {
		let start = MethodNode::get_region(cx, mth);
		repeat = {
			jadx_java::jframe!("jadx.core.dex.visitors.regions.DepthRegionTraversal", "traverseIterative", "DepthRegionTraversal.java", 47; "traverseIterativeStepInternal", "getRegion");
			traverse_iterative_step_internal(cx, mth, visitor, start)
		};
		let cur = k;
		k = k.wrapping_add(1);
		if cur > limit {
			// The trace line of a multi-line `throw new` is that of its last call (`.size()`).
			jadx_java::jframe!("jadx.core.dex.visitors.regions.DepthRegionTraversal", "traverseIterative", "DepthRegionTraversal.java", 51; "getBasicBlocks", "size", throws);
			jthrow!(
				JADX_RUNTIME_EXCEPTION,
				"Iterative traversal limit reached: limit: {}, visitor: {}, blocks count: {}",
				limit,
				visitor_class_name::<V>(),
				basic_blocks_size(cx, mth)
			);
		}
		if !repeat {
			break;
		}
	}
}

/// Java `public static void traverseIncludingExcHandlers(MethodNode mth, IRegionIterativeVisitor visitor)`.
pub fn traverse_including_exc_handlers<V: IRegionIterativeVisitor + ?Sized>(cx: &mut Ctx<'_>, mth: MethodId, visitor: &mut V) {
	let mut repeat: bool;
	let mut k: i32 = 0;
	let limit: i32 = ITERATIVE_LIMIT_MULTIPLIER.wrapping_mul(basic_blocks_size(cx, mth));
	loop {
		let start = MethodNode::get_region(cx, mth);
		repeat = traverse_iterative_step_internal(cx, mth, visitor, start);
		if !repeat {
			// Snapshot of the handler IDs: the body is mutably borrowed by the visitor during the loop.
			let handlers: Vec<HandlerId> = MethodNode::get_exception_handlers(cx, mth).to_vec();
			for h in handlers {
				let handler_region = ExceptionHandler::get_handler_region(cx, h);
				repeat = traverse_iterative_step_internal(cx, mth, visitor, handler_region);
				if repeat {
					break;
				}
			}
		}
		let cur = k;
		k = k.wrapping_add(1);
		if cur > limit {
			jthrow!(
				JADX_RUNTIME_EXCEPTION,
				"Iterative traversal limit reached: limit: {}, visitor: {}, blocks count: {}",
				limit,
				visitor_class_name::<V>(),
				basic_blocks_size(cx, mth)
			);
		}
		if !repeat {
			break;
		}
	}
}

/// Stack element of `traverseInternal`. Java pushes the identity sentinel
/// `private static final IContainer LEAVE_REGION_MARK = new InsnContainer(Collections.emptyList())`
/// onto the `List<IContainer>` stack and tests `current == LEAVE_REGION_MARK`; that sentinel is never
/// visited or exposed, so it is a separate variant here.
enum StackItem {
	Container(Container),
	LeaveRegionMark,
}

/// Java `private static void traverseInternal(MethodNode mth, IRegionVisitor visitor, IContainer startContainer)`.
///
/// `start_container` is `None` when Java passes a null `mth.getRegion()`: Java adds null to the stack,
/// `ListUtils.removeLast` returns it and the method returns immediately.
fn traverse_internal<V: IRegionVisitor + ?Sized>(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	visitor: &mut V,
	start_container: Option<Container>,
) {
	let mut stack: JList<StackItem> = JList::new();
	let mut region_leave_stack: JList<RegionId> = JList::new();
	let Some(start_container) = start_container else {
		return;
	};
	stack.add(StackItem::Container(start_container));
	loop {
		let current = list_utils::remove_last(&mut stack);
		let Some(current) = current else {
			return;
		};
		match current {
			StackItem::LeaveRegionMark => {
				let region = list_utils::remove_last(&mut region_leave_stack);
				jadx_java::jframe!("jadx.core.dex.visitors.regions.DepthRegionTraversal", "traverseInternal", "DepthRegionTraversal.java", 91; "leaveRegion", "requireNonNull");
				visitor.leave_region(cx, mth, region.expect("NPE: Objects.requireNonNull(region)"));
			}
			StackItem::Container(Container::BlockNode(b)) => {
				jadx_java::jframe!("jadx.core.dex.visitors.regions.DepthRegionTraversal", "traverseInternal", "DepthRegionTraversal.java", 93; "processBlock");
				visitor.process_block(cx, mth, BlockRef::BlockNode(b));
			}
			StackItem::Container(Container::InsnContainer(c)) => {
				jadx_java::jframe!("jadx.core.dex.visitors.regions.DepthRegionTraversal", "traverseInternal", "DepthRegionTraversal.java", 93; "processBlock");
				visitor.process_block(cx, mth, BlockRef::InsnContainer(c));
			}
			StackItem::Container(Container::AbstractRegion(region)) => {
				let visit_region = {
					jadx_java::jframe!("jadx.core.dex.visitors.regions.DepthRegionTraversal", "traverseInternal", "DepthRegionTraversal.java", 96; "enterRegion");
					visitor.enter_region(cx, mth, region)
				};
				stack.add(StackItem::LeaveRegionMark);
				region_leave_stack.add(region);
				if visit_region {
					add_sub_blocks_to_stack(cx, &mut stack, region);
				}
			}
		}
	}
}

/// Java `private static <R> @Nullable R traversePartialInternal(MethodNode mth, IRegionPartialVisitor<R> visitor, IContainer startContainer)`.
///
/// `start_container` is `None` when Java passes a null `mth.getRegion()` (returns null at once).
fn traverse_partial_internal<R, V: IRegionPartialVisitor<R> + ?Sized>(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	visitor: &mut V,
	start_container: Option<Container>,
) -> Option<R> {
	let mut stack: JList<StackItem> = JList::new();
	let Some(start_container) = start_container else {
		return None;
	};
	stack.add(StackItem::Container(start_container));
	loop {
		let current = list_utils::remove_last(&mut stack);
		let current = match current {
			None => return None,
			Some(StackItem::Container(c)) => c,
			Some(StackItem::LeaveRegionMark) => unreachable!("LEAVE_REGION_MARK is only pushed by traverseInternal"),
		};
		let result = visitor.visit(cx, mth, current.clone());
		if result.is_some() {
			return result;
		}
		if let Container::AbstractRegion(region) = current {
			add_sub_blocks_to_stack(cx, &mut stack, region);
		}
	}
}

/// Java `private static void addSubBlocksToStack(List<IContainer> stack, IRegion region)`.
fn add_sub_blocks_to_stack(cx: &Ctx<'_>, stack: &mut JList<StackItem>, region: RegionId) {
	let sub_blocks: JList<Container> = i_region::get_sub_blocks(cx, region);
	// add in reverse order to keep original order during visit
	let mut i = sub_blocks.len() as i32 - 1;
	while i >= 0 {
		stack.add(StackItem::Container(sub_blocks[i as usize].clone()));
		i -= 1;
	}
}

/// Java `private static boolean traverseIterativeStepInternal(MethodNode mth, IRegionIterativeVisitor visitor, IRegion startRegion)`.
///
/// `start_region` is `None` when Java passes a null `mth.getRegion()` / `h.getHandlerRegion()`: Java
/// adds null to the stack, `ListUtils.removeLast` returns it and the method returns false.
fn traverse_iterative_step_internal<V: IRegionIterativeVisitor + ?Sized>(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	visitor: &mut V,
	start_region: Option<RegionId>,
) -> bool {
	let mut stack: JList<RegionId> = JList::new();
	let Some(start_region) = start_region else {
		return false;
	};
	stack.add(start_region);
	loop {
		let region = list_utils::remove_last(&mut stack);
		let Some(region) = region else {
			return false;
		};
		if {
			jadx_java::jframe!("jadx.core.dex.visitors.regions.DepthRegionTraversal", "traverseIterativeStepInternal", "DepthRegionTraversal.java", 140; "visitRegion");
			visitor.visit_region(cx, mth, region)
		} {
			return true;
		}
		let sub_blocks: JList<Container> = i_region::get_sub_blocks(cx, region);
		// add in reverse order to keep original order during visit
		let mut i = sub_blocks.len() as i32 - 1;
		while i >= 0 {
			let sub_block = &sub_blocks[i as usize];
			if let Container::AbstractRegion(r) = sub_block {
				stack.add(*r);
			}
			i -= 1;
		}
	}
}
