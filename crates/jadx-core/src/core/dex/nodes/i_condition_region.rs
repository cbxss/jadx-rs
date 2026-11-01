// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/IConditionRegion.java

use crate::core::dex::regions::conditions::condition_region::ConditionRegion;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, CondId, RegionId};

// Java `public interface IConditionRegion extends IRegion`.
//
// TYPES.tsv: scope `body`, Rust type `RegionId`, equality `identity`. Implementors: ConditionRegion
// (abstract, owns the `condition` and `conditionBlocks` state), IfRegion and LoopRegion. None of the
// five interface methods is overridden by a subclass (IfRegion.java and LoopRegion.java only extend
// ConditionRegion), so every method is implemented once in ConditionRegion and this file delegates
// to it without kind dispatch (PORTING.md rule 5). The `IRegion` supertrait lives in `i_region.rs`.

/// Java `@Nullable IfCondition getCondition()` (line 7). `ConditionRegion.condition` is nullable
/// (OWNERSHIP.tsv `ConditionRegion.condition`), so the result is `Option<CondId>`.
pub fn get_condition(cx: &Ctx<'_>, this: RegionId) -> Option<CondId> {
	ConditionRegion::get_condition(cx, this)
}

/// Java `List<BlockNode> getConditionBlocks()` (line 13). Returns the live `conditionBlocks` list
/// as a slice (OWNERSHIP.tsv `ConditionRegion.conditionBlocks`, `Vec<BlockId>`). Callers that
/// mutate the owner meanwhile re-read it.
pub fn get_condition_blocks<'a>(cx: &'a Ctx<'_>, this: RegionId) -> &'a [BlockId] {
	ConditionRegion::get_condition_blocks(cx, this)
}

/// Java `void invertCondition()` (line 17). Replaces `condition` with `IfCondition.invert(condition)`
/// when it is non-null; no-op otherwise.
pub fn invert_condition(cx: &mut Ctx<'_>, this: RegionId) {
	ConditionRegion::invert_condition(cx, this)
}

/// Java `boolean simplifyCondition()` (line 19). Returns `true` when `IfCondition.simplify` produced
/// a different condition object.
pub fn simplify_condition(cx: &mut Ctx<'_>, this: RegionId) -> bool {
	ConditionRegion::simplify_condition(cx, this)
}

/// Java `int getConditionSourceLine()` (line 21). Source line of the last insn of the first
/// condition block that has one, or `0`.
pub fn get_condition_source_line(cx: &Ctx<'_>, this: RegionId) -> i32 {
	ConditionRegion::get_condition_source_line(cx, this)
}
