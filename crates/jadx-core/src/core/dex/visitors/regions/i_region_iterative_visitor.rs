// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/IRegionIterativeVisitor.java

use crate::ir::context::Ctx;
use crate::ir::{MethodId, RegionId};
use crate::java::JavaObject;

/// Java `public interface IRegionIterativeVisitor`.
///
/// Interface with open implementors (PORTING.md: interface with open impls -> `trait`). Implementors
/// in TYPES.tsv: NonFinalResIdsVisitor, RemoveRedundantElseVisitor, SwitchOverStringVisitor,
/// TernaryMod.
///
/// `IRegion` is a body-scope interface whose Rust type is `RegionId` (TYPES.tsv). `MethodNode` is a
/// root-scope class whose Rust type is `MethodId`. The method reads and rewrites regions of the
/// method body, so it takes `cx` first. Implementors keep state, so the method takes `&mut self`.
///
/// `JavaObject` supertrait (PORTING.md "Erased values"): `DepthRegionTraversal` prints
/// `visitor.getClass().getName()` in its "Iterative traversal limit reached" error.
pub trait IRegionIterativeVisitor: JavaObject {
	/// Java `boolean visitRegion(MethodNode mth, IRegion region)`.
	///
	/// If return 'true' traversal will be restarted.
	fn visit_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool;
}
