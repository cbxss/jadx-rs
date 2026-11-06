// Ported from jadx-core/src/main/java/jadx/core/dex/regions/conditions/ConditionRegion.java

//! Java `public abstract class ConditionRegion extends AbstractRegion implements IConditionRegion`.
//!
//! TYPES.tsv: scope `body`, Rust type `RegionId`, equality `identity`; chain
//! `AbstractRegion > AttrNode`; implementors `IfRegion`, `LoopRegion`. PORTING.md resolved
//! questions 2/5: every region is one `AbstractRegion` arena object whose `kind` names the concrete
//! subclass. `ConditionRegion` is abstract, so it has no `AbstractRegionKind` variant of its own;
//! its state (`condition`, `conditionBlocks`) is the `ConditionRegion` struct below, embedded in the
//! payload of each concrete subclass as `condition_region` (`IfRegion.condition_region`,
//! `LoopRegion.condition_region`). Instance methods are associated functions taking `cx` and
//! `this: RegionId`; none of them is overridden by a subclass.

use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::regions::abstract_region::{AbstractRegion, AbstractRegionKind};
use crate::core::dex::regions::conditions::if_condition;
use crate::core::dex::regions::conditions::if_info::IfInfo;
use crate::core::utils::block_utils;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, CondId, InsnId, RegionId};
use crate::java::thin_vec::ThinVec;

/// State of Java `ConditionRegion` (OWNERSHIP.tsv rows), embedded in the `IfRegion` / `LoopRegion`
/// payloads.
pub struct ConditionRegion {
	/// Java `@Nullable private IfCondition condition`.
	condition: Option<CondId>,
	/// Java `private List<BlockNode> conditionBlocks = Collections.emptyList()`.
	/// OWNERSHIP.tsv: `Vec<BlockId>`; only ever replaced whole, never mutated in place, so a
	/// `ThinVec` (8 B; PORTING.md 25 L5).
	condition_blocks: ThinVec<BlockId>,
}

impl ConditionRegion {
	/// Field initializers of Java `ConditionRegion` (`condition = null`,
	/// `conditionBlocks = Collections.emptyList()`): the value each subclass payload stores in its
	/// `condition_region` field.
	pub(crate) fn new() -> ConditionRegion {
		ConditionRegion { condition: None, condition_blocks: ThinVec::new() }
	}

	/// Java `public ConditionRegion(IRegion parent)`: `super(parent)`. Subclass constructors pass
	/// their `AbstractRegionKind` variant (whose payload holds `ConditionRegion::new()`) and allocate
	/// the result in `cx.body_mut().regions`.
	pub(crate) fn new_kind(kind: AbstractRegionKind, parent: Option<RegionId>) -> AbstractRegion {
		AbstractRegion::new_kind(kind, parent)
	}

	/// The `ConditionRegion` part of region `this` (Java: the implicit `this` of a
	/// `ConditionRegion` method).
	fn data<'a>(cx: &'a Ctx<'_>, this: RegionId) -> &'a ConditionRegion {
		match &cx.body().regions[this].kind {
			AbstractRegionKind::IfRegion(data) => &data.condition_region,
			AbstractRegionKind::LoopRegion(data) => &data.condition_region,
			_ => panic!("ClassCastException: region is not a ConditionRegion"),
		}
	}

	/// Mutable twin of `data`.
	fn data_mut<'a>(cx: &'a mut Ctx<'_>, this: RegionId) -> &'a mut ConditionRegion {
		match &mut cx.body_mut().regions[this].kind {
			AbstractRegionKind::IfRegion(data) => &mut data.condition_region,
			AbstractRegionKind::LoopRegion(data) => &mut data.condition_region,
			_ => panic!("ClassCastException: region is not a ConditionRegion"),
		}
	}

	/// Java `@Override @Nullable public IfCondition getCondition()`.
	pub fn get_condition(cx: &Ctx<'_>, this: RegionId) -> Option<CondId> {
		ConditionRegion::data(cx, this).condition
	}

	/// Java `@Override public List<BlockNode> getConditionBlocks()`: the live list.
	pub fn get_condition_blocks<'a>(cx: &'a Ctx<'_>, this: RegionId) -> &'a [BlockId] {
		&ConditionRegion::data(cx, this).condition_blocks
	}

	/// Java `@Override public void invertCondition()`.
	pub fn invert_condition(cx: &mut Ctx<'_>, this: RegionId) {
		if let Some(condition) = ConditionRegion::data(cx, this).condition {
			let inverted = if_condition::invert(cx, condition);
			ConditionRegion::data_mut(cx, this).condition = Some(inverted);
		}
	}

	/// Java `@Override public boolean simplifyCondition()`. `updated != condition` is identity
	/// (`CondId` equality).
	pub fn simplify_condition(cx: &mut Ctx<'_>, this: RegionId) -> bool {
		let Some(condition) = ConditionRegion::data(cx, this).condition else {
			return false;
		};
		let updated: CondId = if_condition::simplify(cx, condition);
		if updated != condition {
			ConditionRegion::data_mut(cx, this).condition = Some(updated);
			return true;
		}
		false
	}

	/// Java `@Override public int getConditionSourceLine()`.
	pub fn get_condition_source_line(cx: &Ctx<'_>, this: RegionId) -> i32 {
		for &block in ConditionRegion::data(cx, this).condition_blocks.iter() {
			let last_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(block)));
			if let Some(last_insn) = last_insn {
				let source_line = cx.body().insns[last_insn].get_source_line();
				if source_line != 0 {
					return source_line;
				}
			}
		}
		0
	}

	/// Java `public void updateCondition(IfInfo info)`: preferred way to update condition info.
	pub fn update_condition_if_info(cx: &mut Ctx<'_>, this: RegionId, info: &IfInfo) {
		let condition: CondId = info.get_condition();
		ConditionRegion::data_mut(cx, this).condition = Some(condition);
		let condition_blocks: Vec<BlockId> = info.get_merged_blocks().to_list(cx).into_items();
		ConditionRegion::data_mut(cx, this).condition_blocks = ThinVec::from(condition_blocks);
	}

	/// Java `public void updateCondition(IfCondition condition, List<BlockNode> conditionBlocks)`.
	/// The caller's list is taken by ownership (PORTING.md: caller-supplied list stored by
	/// reference). `condition` is non-null at every Java call site.
	pub fn update_condition_if_condition_list(
		cx: &mut Ctx<'_>,
		this: RegionId,
		condition: CondId,
		condition_blocks: Vec<BlockId>,
	) {
		let data = ConditionRegion::data_mut(cx, this);
		data.condition = Some(condition);
		data.condition_blocks = ThinVec::from(condition_blocks);
	}

	/// Java `public void updateCondition(BlockNode block)`.
	pub fn update_condition_block_node(cx: &mut Ctx<'_>, this: RegionId, block: BlockId) {
		let condition: Option<CondId> = if_condition::from_if_block(cx, block);
		ConditionRegion::data_mut(cx, this).condition = condition;
		let mut blocks = ThinVec::with_capacity(1);
		blocks.push(block);
		ConditionRegion::data_mut(cx, this).condition_blocks = blocks;
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for ConditionRegion {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.condition.trace(m);
		self.condition_blocks.trace(m);
	}
}
