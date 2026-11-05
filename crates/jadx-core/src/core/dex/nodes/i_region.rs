// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/IRegion.java

use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::regions::abstract_region::{AbstractRegion, AbstractRegionKind};
use crate::core::dex::regions::conditions::if_region::IfRegion;
use crate::core::dex::regions::loops::loop_region::LoopRegion;
use crate::core::dex::regions::region::Region;
use crate::core::dex::regions::switch_region::SwitchRegion;
use crate::core::dex::regions::synchronized_region::SynchronizedRegion;
use crate::core::dex::regions::try_catch_region::TryCatchRegion;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, RegionId};
use crate::java::list::ListMut;
use crate::java::{JList, JStr};

// Java `public interface IRegion extends IContainer` (`getParent`, `setParent`, `getSubBlocks`,
// `replaceSubBlock`).
//
// TYPES.tsv: scope `body`, Rust type `RegionId`, equality `identity`. Implementors: AbstractRegion
// and its subclasses, all body-scope arena objects addressed by `RegionId`. The closed set of
// subclasses is `AbstractRegionKind` (PORTING.md rule 2), so an `IRegion` value is a `RegionId` and
// each interface method is a free function taking `cx` and `this: RegionId`. The method matches on the
// region's kind and delegates to the subclass function; overrides live only in their subclass files.
// Methods the subclasses inherit from `AbstractRegion` (`getParent`, `setParent`, and the default
// `replaceSubBlock`) are delegated to `AbstractRegion`.
//
// The `IContainer` supertrait (`baseString`, `generate`) is `i_container.rs`'s concern.

/// Java `IRegion getParent()` (line 5). `AbstractRegion.parent` is null for the top region, so the
/// result is `Option<RegionId>` (OWNERSHIP.tsv `AbstractRegion.parent`). Not overridden by any
/// subclass, so no kind dispatch.
pub fn get_parent(cx: &Ctx<'_>, this: RegionId) -> Option<RegionId> {
	AbstractRegion::get_parent(cx, this)
}

/// Java `void setParent(IRegion parent)` (line 7). Java passes a possibly-null parent through into
/// the nullable `AbstractRegion.parent` field, so the argument is `Option<RegionId>`. Not overridden
/// by any subclass, so no kind dispatch.
pub fn set_parent(cx: &mut Ctx<'_>, this: RegionId, parent: Option<RegionId>) {
	AbstractRegion::set_parent(cx, this, parent)
}

/// Java `List<IContainer> getSubBlocks()` (line 11), read use.
///
/// Returns an owned `JList<Container>` snapshot for every kind. Java's `Region` returns its live
/// `blocks` list, and `SynchronizedRegion` returns `region.getSubBlocks()`, so a caller that mutates
/// the result must use `get_sub_blocks_mut` instead. The other kinds return a fresh `ArrayList` or
/// unmodifiable copy in Java; the snapshot matches those.
pub fn get_sub_blocks(cx: &Ctx<'_>, this: RegionId) -> JList<Container> {
	match &cx.body().regions[this].kind {
		AbstractRegionKind::Region(..) => Region::get_sub_blocks(cx, this),
		AbstractRegionKind::SwitchRegion(..) => SwitchRegion::get_sub_blocks(cx, this),
		AbstractRegionKind::SynchronizedRegion(..) => SynchronizedRegion::get_sub_blocks(cx, this),
		AbstractRegionKind::TryCatchRegion(..) => TryCatchRegion::get_sub_blocks(cx, this),
		AbstractRegionKind::IfRegion(..) => IfRegion::get_sub_blocks(cx, this),
		AbstractRegionKind::LoopRegion(..) => LoopRegion::get_sub_blocks(cx, this),
	}
}

/// Java `List<IContainer> getSubBlocks()` (line 11), borrowed read use (PORTING.md 24f C1).
///
/// Yields the same containers in the same order as `get_sub_blocks` without building a list:
/// `Region`/`SynchronizedRegion` walk the live `blocks` list, `IfRegion` (condition blocks, then,
/// else) and `LoopRegion` (preCondition, condition blocks, body) walk their fields. `SwitchRegion`
/// and `TryCatchRegion` (rare) still build their list. The iterator borrows `cx`, so it is only for
/// callers that don't mutate the method while iterating (callers that keep the list across a
/// mutation keep `get_sub_blocks`).
pub fn sub_blocks<'a>(cx: &'a Ctx<'_>, this: RegionId) -> SubBlocks<'a> {
	let src = match &cx.body().regions[this].kind {
		AbstractRegionKind::Region(..) => SubBlocksSrc::List(Region::sub_blocks_slice(cx, this)),
		AbstractRegionKind::SynchronizedRegion(..) => {
			SubBlocksSrc::List(Region::sub_blocks_slice(cx, SynchronizedRegion::get_region(cx, this)))
		}
		AbstractRegionKind::IfRegion(..) => {
			let (conds, then_region, else_region) = IfRegion::sub_blocks_parts(cx, this);
			SubBlocksSrc::cond(None, conds, then_region, else_region)
		}
		AbstractRegionKind::LoopRegion(..) => {
			let (pre_condition, conds, body) = LoopRegion::sub_blocks_parts(cx, this);
			SubBlocksSrc::cond(pre_condition, conds, body, None)
		}
		AbstractRegionKind::SwitchRegion(..) => SubBlocksSrc::Owned(SwitchRegion::get_sub_blocks(cx, this).into_items()),
		AbstractRegionKind::TryCatchRegion(..) => {
			SubBlocksSrc::Owned(TryCatchRegion::get_sub_blocks(cx, this).into_items())
		}
	};
	let back = src.len();
	SubBlocks { src, front: 0, back }
}

/// Borrowed `getSubBlocks()` sequence (see `sub_blocks`): double-ended and exact-size, so
/// callers take `next()` for the first element, `next_back()` for the last and `rev()` for the
/// reverse walk Java does by index.
pub struct SubBlocks<'a> {
	src: SubBlocksSrc<'a>,
	front: usize,
	back: usize,
}

enum SubBlocksSrc<'a> {
	List(&'a [Container]),
	/// `head?`, `blocks` as `BlockNode`s, then `tail[..tail_len]`.
	Cond { head: Option<Container>, blocks: &'a [BlockId], tail: [Option<Container>; 2], tail_len: usize },
	Owned(Vec<Container>),
}

impl<'a> SubBlocksSrc<'a> {
	fn cond(head: Option<Container>, blocks: &'a [BlockId], t1: Option<Container>, t2: Option<Container>) -> Self {
		let tail = match (t1, t2) {
			(Some(a), b) => [Some(a), b],
			(None, b) => [b, None],
		};
		let tail_len = tail.iter().filter(|c| c.is_some()).count();
		SubBlocksSrc::Cond { head, blocks, tail, tail_len }
	}

	fn len(&self) -> usize {
		match self {
			SubBlocksSrc::List(l) => l.len(),
			SubBlocksSrc::Cond { head, blocks, tail_len, .. } => head.is_some() as usize + blocks.len() + tail_len,
			SubBlocksSrc::Owned(v) => v.len(),
		}
	}

	#[inline]
	fn get(&self, i: usize) -> Container {
		match self {
			SubBlocksSrc::List(l) => l[i],
			SubBlocksSrc::Cond { head, blocks, tail, .. } => {
				let mut i = i;
				if let Some(h) = head {
					if i == 0 {
						return *h;
					}
					i -= 1;
				}
				if i < blocks.len() {
					return Container::BlockNode(blocks[i]);
				}
				tail[i - blocks.len()].expect("SubBlocks: index in range")
			}
			SubBlocksSrc::Owned(v) => v[i],
		}
	}
}

impl SubBlocks<'_> {
	/// Java `subBlocks.get(i)` on the full sequence (independent of iteration state).
	pub fn get(&self, i: usize) -> Container {
		self.src.get(i)
	}
}

impl Iterator for SubBlocks<'_> {
	type Item = Container;

	#[inline]
	fn next(&mut self) -> Option<Container> {
		if self.front == self.back {
			return None;
		}
		let c = self.src.get(self.front);
		self.front += 1;
		Some(c)
	}

	fn size_hint(&self) -> (usize, Option<usize>) {
		let n = self.back - self.front;
		(n, Some(n))
	}

	fn last(mut self) -> Option<Container> {
		self.next_back()
	}
}

impl DoubleEndedIterator for SubBlocks<'_> {
	#[inline]
	fn next_back(&mut self) -> Option<Container> {
		if self.front == self.back {
			return None;
		}
		self.back -= 1;
		Some(self.src.get(self.back))
	}
}

impl ExactSizeIterator for SubBlocks<'_> {}

/// Mutating twin of `getSubBlocks()` (line 11): the Java caller calls `add`, `set`, `remove`,
/// `removeIf` or `removeAll` on the returned list, which is the live `blocks` list of a `Region`.
///
/// PORTING.md resolved question 15: `ListMut::Live` for `Region` and `SynchronizedRegion` (which
/// delegates to its `Region`); `LoopRegion` returns a fresh `ArrayList` (`ListMut::Fresh`, mutations
/// dropped); `IfRegion`, `SwitchRegion` and `TryCatchRegion` return
/// `Collections.unmodifiableList` (`ListMut::Unmodifiable`, every mutator throws UOE).
///
/// Call-site check against the Java (receiver static types):
/// - `SynchronizedRegionMaker`, `SwitchRegionMaker`, `IfRegionMaker`, `LoopRegionMaker`: the
///   `currentRegion`/`curRegion` argument is the `Region` local built by `RegionMaker.makeRegion`
///   (`stack.peekRegion()` is only used as a parent for new regions, never as a mutation receiver).
/// - `SwitchBreakVisitor` `addBreakRegion` entries are `getParent()` of an `IBranchRegion` (a
///   `Region`, since branch regions are added to `Region`s); the `cleanupSet` entries come from
///   `RegionUtils.getBlockContainer` and are reached only when they are visited by the traversal.
/// - `CleanRegions` guards with `instanceof Region` before `removeIf`.
/// - `SwitchOverStringVisitor` `part2Region.getParent()` is the `Region` that held the switch.
/// - `PrepareForCodeGen` and `MethodNode.getRegion()` are `Region`.
/// The `cleanupSet` path (`getBlockContainer` returning a non-`Region` container) gets Java's
/// copy semantics from the `ListMut` variant.
pub fn get_sub_blocks_mut<'a>(cx: &'a mut Ctx<'_>, this: RegionId) -> ListMut<'a, Container> {
	match cx.body().regions[this].kind {
		AbstractRegionKind::Region(..) => ListMut::Live(Region::get_sub_blocks_mut(cx, this)),
		AbstractRegionKind::SynchronizedRegion(..) => ListMut::Live(SynchronizedRegion::get_sub_blocks_mut(cx, this)),
		// JAVA: `return all;` (a new ArrayList)
		AbstractRegionKind::LoopRegion(..) => ListMut::Fresh(LoopRegion::get_sub_blocks(cx, this).into_items()),
		// JAVA: `return Collections.unmodifiableList(all);`
		AbstractRegionKind::IfRegion(..) => ListMut::Unmodifiable(IfRegion::get_sub_blocks(cx, this).into_items()),
		AbstractRegionKind::SwitchRegion(..) => ListMut::Unmodifiable(SwitchRegion::get_sub_blocks(cx, this).into_items()),
		AbstractRegionKind::TryCatchRegion(..) => {
			ListMut::Unmodifiable(TryCatchRegion::get_sub_blocks(cx, this).into_items())
		}
	}
}

/// Java `boolean replaceSubBlock(IContainer oldBlock, IContainer newBlock)` (line 13).
///
/// `Region`, `IfRegion` and `LoopRegion` override it. `SwitchRegion`, `SynchronizedRegion` and
/// `TryCatchRegion` inherit `AbstractRegion`'s default (warn and return `false`). Java's
/// `oldBlock == thenRegion` comparisons are identity on the `Container` value, handled in the
/// subclass functions.
pub fn replace_sub_block(cx: &mut Ctx<'_>, this: RegionId, old_block: Container, new_block: Container) -> bool {
	match cx.body().regions[this].kind {
		AbstractRegionKind::Region(..) => Region::replace_sub_block(cx, this, old_block, new_block),
		AbstractRegionKind::IfRegion(..) => IfRegion::replace_sub_block(cx, this, old_block, new_block),
		AbstractRegionKind::LoopRegion(..) => LoopRegion::replace_sub_block(cx, this, old_block, new_block),
		AbstractRegionKind::SwitchRegion(..)
		| AbstractRegionKind::SynchronizedRegion(..)
		| AbstractRegionKind::TryCatchRegion(..) => AbstractRegion::replace_sub_block(cx, this, old_block, new_block),
	}
}

/// Java `String toString()` on an `IRegion` receiver: the virtual `Object.toString()` dispatch over
/// the region subclasses (each overrides it). Not declared in `IRegion.java`; this is the shared
/// kind dispatcher so callers like `UsePlace.toString()` need not duplicate it.
pub fn to_jstring(cx: &Ctx<'_>, this: RegionId) -> JStr {
	match &cx.body().regions[this].kind {
		AbstractRegionKind::Region(..) => Region::to_jstring(cx, this),
		AbstractRegionKind::SwitchRegion(..) => SwitchRegion::to_jstring(cx, this),
		AbstractRegionKind::SynchronizedRegion(..) => SynchronizedRegion::to_jstring(cx, this),
		AbstractRegionKind::TryCatchRegion(..) => TryCatchRegion::to_jstring(cx, this),
		AbstractRegionKind::IfRegion(..) => IfRegion::to_jstring(cx, this),
		AbstractRegionKind::LoopRegion(..) => LoopRegion::to_jstring(cx, this),
	}
}
