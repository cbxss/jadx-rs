// Ported from jadx-core/src/main/java/jadx/core/dex/regions/conditions/IfInfo.java

//! Java `public final class IfInfo`.
//!
//! TYPES.tsv: value scope, identity equality. Methods take `&self` / `&mut self`, plus `cx` where
//! they read IR.
//!
//! Java's copying constructor and `invert` alias `mergedBlocks`, `skipBlocks` and
//! `forceInlineInsns` of the source `IfInfo`. Every Java call site (`IfRegionMaker`,
//! `LoopRegionMaker`) discards the source right after (`info = IfInfo.invert(info)`,
//! `info = new IfInfo(info, ..)`), so the aliasing is not observable: these take the source by
//! value and move the collections (PORTING.md "caller-supplied list stored by reference").
//!
//! `thenBlock` / `elseBlock` are `Option<BlockId>` although OWNERSHIP.tsv lists `BlockId`:
//! `IfRegionMaker.restructureIf` passes `null` (`new IfInfo(info, null, null)`,
//! `new IfInfo(info, thenBlock, null)`), PORTING.md resolved question 3.

use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::regions::conditions::if_condition;
use crate::core::utils::blocks::block_set::BlockSet;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, CondId, InsnId, MethodId};
use crate::java::util::HashSet;
use crate::java::{JList, JStr, JStrBuilder};

/// Java `IfInfo`.
pub struct IfInfo {
	/// Java `private final MethodNode mth`.
	mth: MethodId,
	/// Java `private final IfCondition condition`.
	condition: CondId,
	/// Java `private final BlockSet mergedBlocks`.
	merged_blocks: BlockSet,
	/// Java `private final BlockNode thenBlock` (null from `IfRegionMaker.restructureIf`).
	then_block: Option<BlockId>,
	/// Java `private final BlockNode elseBlock` (null from `IfRegionMaker.restructureIf`).
	else_block: Option<BlockId>,
	/// Java `private final Set<BlockNode> skipBlocks` (`HashSet`). Key hash is `BlockNode.hashCode()`
	/// = `cid`; needs `impl JavaHash for BlockId` (block_node.rs, shared with `LoopInfo.loopBlocks`).
	/// order: java HashSet bucket order. It is iterated (`merge`, `IfRegionMaker.confirmMerge`), so it
	/// stays a HashSet. Both loops only add to a set / set a flag, so the order does not reach output;
	/// turning it into an `IdBitSet` would also change `IfRegionMaker.getBranchBlock`'s parameter.
	skip_blocks: HashSet<BlockId>,
	/// Java `private final List<InsnNode> forceInlineInsns` (`ArrayList`).
	force_inline_insns: JList<InsnId>,
	/// Java `private @Nullable BlockNode outBlock`.
	out_block: Option<BlockId>,
}

impl IfInfo {
	/// Java `public IfInfo(MethodNode mth, IfCondition condition, BlockNode thenBlock, BlockNode elseBlock)`.
	pub fn new_method_node_if_condition_block_node_block_node(
		cx: &Ctx<'_>,
		mth: MethodId,
		condition: CondId,
		then_block: BlockId,
		else_block: BlockId,
	) -> IfInfo {
		IfInfo::new_method_node_if_condition_block_node_block_node_block_set_set_list(
			mth,
			condition,
			Some(then_block),
			Some(else_block),
			BlockSet::empty(cx, mth),
			HashSet::new(),
			JList::new(),
		)
	}

	/// Java `public IfInfo(IfInfo info, BlockNode thenBlock, BlockNode elseBlock)`.
	/// Takes `info` by value: its collections move into the new object (Java aliases them).
	pub fn new_if_info_block_node_block_node(
		info: IfInfo,
		then_block: Option<BlockId>,
		else_block: Option<BlockId>,
	) -> IfInfo {
		let mth = info.get_mth();
		let condition = info.get_condition();
		IfInfo::new_method_node_if_condition_block_node_block_node_block_set_set_list(
			mth,
			condition,
			then_block,
			else_block,
			info.merged_blocks,
			info.skip_blocks,
			info.force_inline_insns,
		)
	}

	/// Java `private IfInfo(MethodNode mth, IfCondition condition, BlockNode thenBlock, BlockNode elseBlock,
	/// BlockSet mergedBlocks, Set<BlockNode> skipBlocks, List<InsnNode> forceInlineInsns)`.
	fn new_method_node_if_condition_block_node_block_node_block_set_set_list(
		mth: MethodId,
		condition: CondId,
		then_block: Option<BlockId>,
		else_block: Option<BlockId>,
		merged_blocks: BlockSet,
		skip_blocks: HashSet<BlockId>,
		force_inline_insns: JList<InsnId>,
	) -> IfInfo {
		IfInfo {
			mth,
			condition,
			then_block,
			else_block,
			merged_blocks,
			skip_blocks,
			force_inline_insns,
			out_block: None,
		}
	}

	/// Java `public void merge(IfInfo... arr)`.
	pub fn merge(&mut self, arr: &[&IfInfo]) {
		for info in arr {
			self.merged_blocks.add_all_block_set(info.get_merged_blocks());
			for b in info.get_skip_blocks().iter() {
				self.skip_blocks.add(*b);
			}
			self.add_insns_for_forced_inline(info.get_force_inline_insns());
		}
	}

	/// Java `@Deprecated public BlockNode getFirstIfBlock()`.
	pub fn get_first_if_block(&self, cx: &Ctx<'_>) -> BlockId {
		self.merged_blocks.get_first(cx)
	}

	/// Java `public BlockSet getMergedBlocks()`.
	pub fn get_merged_blocks(&self) -> &BlockSet {
		&self.merged_blocks
	}

	/// Mutable twin of `getMergedBlocks()` (callers mutate the returned set).
	pub fn get_merged_blocks_mut(&mut self) -> &mut BlockSet {
		&mut self.merged_blocks
	}

	/// Java `public MethodNode getMth()`.
	pub fn get_mth(&self) -> MethodId {
		self.mth
	}

	/// Java `public IfCondition getCondition()`.
	pub fn get_condition(&self) -> CondId {
		self.condition
	}

	/// Java `public Set<BlockNode> getSkipBlocks()`.
	pub fn get_skip_blocks(&self) -> &HashSet<BlockId> {
		&self.skip_blocks
	}

	/// Mutable twin of `getSkipBlocks()` (callers add to / clear the returned set).
	pub fn get_skip_blocks_mut(&mut self) -> &mut HashSet<BlockId> {
		&mut self.skip_blocks
	}

	/// Java `public BlockNode getThenBlock()`.
	pub fn get_then_block(&self) -> Option<BlockId> {
		self.then_block
	}

	/// Java `public BlockNode getElseBlock()`.
	pub fn get_else_block(&self) -> Option<BlockId> {
		self.else_block
	}

	/// Java `public @Nullable BlockNode getOutBlock()`.
	pub fn get_out_block(&self) -> Option<BlockId> {
		self.out_block
	}

	/// Java `public void setOutBlock(@Nullable BlockNode outBlock)`.
	pub fn set_out_block(&mut self, out_block: Option<BlockId>) {
		self.out_block = out_block;
	}

	/// Java `public List<InsnNode> getForceInlineInsns()`.
	pub fn get_force_inline_insns(&self) -> &JList<InsnId> {
		&self.force_inline_insns
	}

	/// Java `public void resetForceInlineInsns()`.
	pub fn reset_force_inline_insns(&mut self) {
		self.force_inline_insns.clear();
	}

	/// Java `public void addInsnsForForcedInline(List<InsnNode> insns)`.
	pub fn add_insns_for_forced_inline(&mut self, insns: &[InsnId]) {
		self.force_inline_insns.add_all(insns.iter().copied());
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("IfInfo: then: ");
		sb.append(&block_to_jstring(cx, self.then_block));
		sb.append_str(", else: ");
		sb.append(&block_to_jstring(cx, self.else_block));
		sb.build()
	}
}

/// Java `public static IfInfo invert(IfInfo info)`.
/// Takes `info` by value: its collections move into the result (Java aliases them).
pub fn invert(cx: &mut Ctx<'_>, info: IfInfo) -> IfInfo {
	let mth = info.get_mth();
	let condition = if_condition::invert(cx, info.get_condition());
	let then_block = info.get_else_block();
	let else_block = info.get_then_block();
	IfInfo::new_method_node_if_condition_block_node_block_node_block_set_set_list(
		mth,
		condition,
		then_block,
		else_block,
		info.merged_blocks,
		info.skip_blocks,
		info.force_inline_insns,
	)
}

/// Java string concatenation of a possibly-null `BlockNode` (`"" + block`).
fn block_to_jstring(cx: &Ctx<'_>, block: Option<BlockId>) -> JStr {
	match block {
		Some(b) => BlockNode::to_jstring(cx, b),
		None => JStr::from("null"),
	}
}
