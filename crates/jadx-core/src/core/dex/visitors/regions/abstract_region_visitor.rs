// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/AbstractRegionVisitor.java

use crate::core::dex::nodes::i_block::BlockRef;
use crate::ir::context::Ctx;
use crate::ir::{MethodId, RegionId};

/// Java `public abstract class AbstractRegionVisitor implements IRegionVisitor`.
///
/// Value class (TYPES.tsv scope `value`, identity equality) with no fields. Java subclasses inherit
/// the three default bodies of this class and override some of them. In Rust the trait
/// `IRegionVisitor` has no default bodies, so the inherited bodies live here as associated
/// functions. An implementor that does not override a method calls the matching function
/// (`AbstractRegionVisitor::enter_region(cx, mth, region)`, Java's inherited `enterRegion`).
///
/// The Java class is abstract, so there is no `AbstractRegionVisitor` instance and no
/// `impl IRegionVisitor for AbstractRegionVisitor`.
pub struct AbstractRegionVisitor;

impl AbstractRegionVisitor {
	/// Java `@Override public boolean enterRegion(MethodNode mth, IRegion region)`: `return true;`.
	///
	/// @return true for traverse sub-blocks, false otherwise.
	pub fn enter_region(_cx: &mut Ctx<'_>, _mth: MethodId, _region: RegionId) -> bool {
		true
	}

	/// Java `@Override public void processBlock(MethodNode mth, IBlock block)`: empty.
	pub fn process_block(_cx: &mut Ctx<'_>, _mth: MethodId, _block: BlockRef) {}

	/// Java `@Override public void leaveRegion(MethodNode mth, IRegion region)`: empty.
	pub fn leave_region(_cx: &mut Ctx<'_>, _mth: MethodId, _region: RegionId) {}
}
