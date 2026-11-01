// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/IBranchRegion.java

use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::regions::conditions::if_region;
use crate::core::dex::regions::switch_region;
use crate::core::dex::regions::try_catch_region;
use crate::ir::context::Ctx;
use crate::ir::ids::RegionId;
use crate::java::JList;

// IBranchRegion extends IRegion (body scope, RegionId). Implementors: SwitchRegion, TryCatchRegion,
// IfRegion. The region's kind is stored in the body arena, so the interface method dispatches on
// the arena kind and delegates to the subclass function (guide rule 5).

/// `IBranchRegion.getBranches()`: list of branches in this region.
/// NOTE: contains `None` elements for empty branches.
pub fn get_branches(cx: &Ctx, this: RegionId) -> JList<Option<Container>> {
	match &cx.body().regions[this].kind {
		AbstractRegionKind::SwitchRegion(..) => switch_region::SwitchRegion::get_branches(cx, this),
		AbstractRegionKind::TryCatchRegion(..) => try_catch_region::TryCatchRegion::get_branches(cx, this),
		AbstractRegionKind::IfRegion(..) => if_region::IfRegion::get_branches(cx, this),
		_ => panic!("ClassCastException: region is not an IBranchRegion"),
	}
}
