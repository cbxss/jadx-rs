// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/traverser/state/ISourceBlockState.java

use crate::ir::ids::BlockId;

/// Java `public interface ISourceBlockState`.
///
/// TYPES.tsv: scope `value`, equality `identity`, implementor `NoBlockTraverserState` (a closed
/// set of value types in this file's cluster). `getSourceBlock()` returns `BlockNode`, a body-scope
/// class whose Rust type is `BlockId` (TYPES.tsv `BlockNode` rust column), so no `cx` is needed:
/// the method only hands back the ID.
///
/// The trait is the open-implementor form. Its TYPES.tsv row has an empty Rust column with
/// identity equality, so PORTING.md rule 9 applies: wherever the interface is held as a value (for
/// example `PredecessorBlockPathTraverserHandler.sourceBlockState`, OWNERSHIP.tsv row 938), the
/// holder is `Shared<dyn ISourceBlockState>`. This file defines only the trait. NOTE: OWNERSHIP.tsv
/// row 938 lists the field as the bare `ISourceBlockState`, which conflicts with rule 9. The
/// handler port must pick one and record the choice. The only Java use is a read of the immutable
/// `sourceBlock`, so both representations are observationally equal.
pub trait ISourceBlockState {
	/// Java `BlockNode getSourceBlock()`.
	fn get_source_block(&self) -> BlockId;
}
