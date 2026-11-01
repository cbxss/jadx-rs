// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/IRegionVisitor.java

use crate::core::dex::nodes::i_block::BlockRef;
use crate::ir::context::Ctx;
use crate::ir::{MethodId, RegionId};

/// Java `public interface IRegionVisitor`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`). Implementors
/// in TYPES.tsv: AbstractRegionVisitor, LoopRegionVisitor, TracedRegionVisitor, RemoveRegionVisitor,
/// RegionCounterVisitor, ProcessIfRegionVisitor, PostProcessRegions, ProcessTryCatchRegions,
/// IterativeSwitchRegionVisitor, BaseSwitchRegionVisitor, TernaryMod, ReturnRemoverVisitor,
/// CollectUsageRegionVisitor, ExtractCommonBreak, RemoveUnreachableBreak.
///
/// `IBlock` is a ref-enum (TYPES.tsv `BlockRef`). `IRegion` is a body-scope interface whose Rust type
/// is `RegionId`. `MethodNode` is a root-scope class whose Rust type is `MethodId`. The methods read
/// and rewrite regions of the method body, so they take `cx` first. Implementors keep state, so the
/// methods take `&mut self`.
pub trait IRegionVisitor {
	/// Java `void processBlock(MethodNode mth, IBlock container)`.
	fn process_block(&mut self, cx: &mut Ctx<'_>, mth: MethodId, container: BlockRef);

	/// Java `boolean enterRegion(MethodNode mth, IRegion region)`.
	///
	/// @return true for traverse sub-blocks, false otherwise.
	fn enter_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool;

	/// Java `void leaveRegion(MethodNode mth, IRegion region)`.
	fn leave_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId);
}
