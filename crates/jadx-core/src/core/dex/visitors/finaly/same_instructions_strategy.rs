// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/finaly/SameInstructionsStrategy.java

use crate::core::dex::visitors::finaly::same_instructions_strategy_impl::SameInstructionsStrategyImpl;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId};

/// Java `public abstract class SameInstructionsStrategy`.
///
/// Value scope with identity equality (TYPES.tsv). The class is abstract with one subclass,
/// `SameInstructionsStrategyImpl` (PORTING.md rule 2/5): one struct with `kind:
/// SameInstructionsStrategyKind`. The base has no fields of its own; the two abstract methods
/// dispatch on the kind to the subclass file's associated functions. The `InsnNode` and `InsnArg`
/// parameters are body-scope arena IDs (`InsnId`, `ArgId`), so the methods take `cx`.
pub struct SameInstructionsStrategy {
	pub(crate) kind: SameInstructionsStrategyKind,
}

/// The subclasses of `SameInstructionsStrategy`: `SameInstructionsStrategyImpl` only. The
/// subclass has no instance fields, so its variant carries no data.
pub(crate) enum SameInstructionsStrategyKind {
	SameInstructionsStrategyImpl,
}

impl SameInstructionsStrategy {
	/// Java subclass `super()` call: wraps a subclass kind in the base (PORTING.md rule 5).
	pub(crate) fn new_kind(kind: SameInstructionsStrategyKind) -> SameInstructionsStrategy {
		SameInstructionsStrategy { kind }
	}

	/// Java `public abstract boolean sameInsns(InsnNode dupInsn, InsnNode fInsn)`, dispatched to
	/// the subclass.
	pub fn same_insns(&self, cx: &Ctx<'_>, dup_insn: InsnId, f_insn: InsnId) -> bool {
		match &self.kind {
			SameInstructionsStrategyKind::SameInstructionsStrategyImpl => {
				SameInstructionsStrategyImpl::same_insns(self, cx, dup_insn, f_insn)
			}
		}
	}

	/// Java `public abstract boolean isSameArgs(InsnArg dupArg, InsnArg fArg)`, dispatched to the
	/// subclass.
	pub fn is_same_args(&self, cx: &Ctx<'_>, dup_arg: ArgId, f_arg: ArgId) -> bool {
		match &self.kind {
			SameInstructionsStrategyKind::SameInstructionsStrategyImpl => {
				SameInstructionsStrategyImpl::is_same_args(self, cx, dup_arg, f_arg)
			}
		}
	}
}
