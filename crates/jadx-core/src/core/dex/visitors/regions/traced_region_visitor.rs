// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/TracedRegionVisitor.java

//! Java `public abstract class TracedRegionVisitor implements IRegionVisitor`.
//!
//! PORTING.md resolved question 5 (subclass mechanics): the abstract base is one value struct with
//! the base state (`regionStack`) and `pub(crate) kind: TracedRegionVisitorKind`. The subclass
//! payloads (`ReturnRemoverVisitor` in `return_visitor.rs`, `CollectUsageRegionVisitor` in
//! `variables/collect_usage_region_visitor.rs`) live in their own files. Their constructors return
//! `TracedRegionVisitor` via `new_kind`. Their overrides are associated functions taking
//! `this: &mut TracedRegionVisitor`. This file's dispatch matches on `kind` and calls the override.
//!
//! Java `regionStack` is an `ArrayDeque`. `push` is `addFirst` and `peek`/`pop` act on the first
//! element, so the stack top is the front of the `VecDeque`. Iteration order is the same as
//! Java's (head first).

use std::collections::VecDeque;

use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::visitors::regions::i_region_visitor::IRegionVisitor;
use crate::core::dex::visitors::regions::return_visitor::ReturnRemoverVisitor;
use crate::core::dex::visitors::regions::variables::collect_usage_region_visitor::CollectUsageRegionVisitor;
use crate::ir::context::Ctx;
use crate::ir::{MethodId, RegionId};
use crate::java::exceptions::{self, JavaThrowable, NO_SUCH_ELEMENT_EXCEPTION};

/// Java `public abstract class TracedRegionVisitor implements IRegionVisitor`.
///
/// Java's `private final Deque<IRegion> regionStack` is `region_stack`. The `kind` field holds the
/// subclass payload (PORTING.md rule 2). The base is never instantiated on its own in Java, so the
/// only constructor is `new_kind`, which is Java's implicit `super()` for a subclass.
pub struct TracedRegionVisitor {
	region_stack: VecDeque<RegionId>,
	pub(crate) kind: TracedRegionVisitorKind,
}

/// Closed set of `TracedRegionVisitor` subclasses (TYPES.tsv `extends TracedRegionVisitor`). Each
/// variant holds the subclass payload.
pub enum TracedRegionVisitorKind {
	ReturnRemoverVisitor(ReturnRemoverVisitor),
	CollectUsageRegionVisitor(CollectUsageRegionVisitor),
}

impl TracedRegionVisitor {
	/// Java implicit `TracedRegionVisitor()` constructor (called as `super()` by a subclass):
	/// initializes `regionStack = new ArrayDeque<>()`.
	pub(crate) fn new_kind(kind: TracedRegionVisitorKind) -> TracedRegionVisitor {
		TracedRegionVisitor { region_stack: VecDeque::new(), kind }
	}

	/// Java `public boolean enterRegion(MethodNode mth, IRegion region)` as inherited by a subclass
	/// that does not override it, or called through `super.enterRegion(..)`.
	///
	/// @return true for traverse sub-blocks, false otherwise.
	pub fn enter_region_super(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId, region: RegionId) -> bool {
		self.region_stack.push_front(region);
		true
	}

	/// Java `public abstract void processBlockTraced(MethodNode mth, IBlock block, IRegion parentRegion)`.
	/// Dispatches to the override of the current subclass.
	pub fn process_block_traced(&mut self, cx: &mut Ctx<'_>, mth: MethodId, block: BlockRef, parent_region: RegionId) {
		match self.kind {
			TracedRegionVisitorKind::ReturnRemoverVisitor(_) => {
				ReturnRemoverVisitor::process_block_traced(cx, self, mth, block, parent_region)
			}
			TracedRegionVisitorKind::CollectUsageRegionVisitor(_) => {
				CollectUsageRegionVisitor::process_block_traced(cx, self, mth, block, parent_region)
			}
		}
	}

	/// Java `public Deque<IRegion> getRegionStack()`: the live stack, head (top) first.
	pub fn get_region_stack(&self) -> &VecDeque<RegionId> {
		&self.region_stack
	}

	/// `_mut` twin of `get_region_stack` (PORTING.md rule 1): callers that mutate the Java deque.
	pub fn get_region_stack_mut(&mut self) -> &mut VecDeque<RegionId> {
		&mut self.region_stack
	}
}

impl IRegionVisitor for TracedRegionVisitor {
	/// Java `@Override public void processBlock(MethodNode mth, IBlock block)`.
	fn process_block(&mut self, cx: &mut Ctx<'_>, mth: MethodId, container: BlockRef) {
		// Objects.requireNonNull(regionStack.peek())
		let cur_region = *self.region_stack.front().expect("NullPointerException: region stack is empty");
		self.process_block_traced(cx, mth, container, cur_region);
	}

	/// Java `@Override public boolean enterRegion(MethodNode mth, IRegion region)`. Only
	/// `ReturnRemoverVisitor` overrides it; every other subclass inherits the base body.
	fn enter_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool {
		match self.kind {
			TracedRegionVisitorKind::ReturnRemoverVisitor(_) => {
				ReturnRemoverVisitor::enter_region(cx, self, mth, region)
			}
			TracedRegionVisitorKind::CollectUsageRegionVisitor(_) => self.enter_region_super(cx, mth, region),
		}
	}

	/// Java `@Override public void leaveRegion(MethodNode mth, IRegion region)`: `regionStack.pop()`.
	fn leave_region(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId, _region: RegionId) {
		// Deque.pop == removeFirst: NoSuchElementException on empty
		if self.region_stack.pop_front().is_none() {
			exceptions::throw(JavaThrowable::without_message(&NO_SUCH_ELEMENT_EXCEPTION));
		}
	}
}
