// Ported from jadx-core/src/main/java/jadx/core/dex/regions/loops/ForLoop.java

//! Java `public final class ForLoop extends LoopType`.
//!
//! PORTING.md resolved question 5 (subclass mechanics): `LoopType` is one value struct whose
//! `kind: LoopTypeKind` names the subclass; `LoopTypeKind::ForLoop(ForLoop)` carries this file's
//! data. The subclass constructor `ForLoop::new(..)` returns the `LoopType` base (Java's
//! `super()` is `LoopType::new_kind`). The subclass getters are plain methods on the payload, since
//! Java declares them on `ForLoop` only; a caller holding a `LoopType` reaches them through a
//! `match` on `LoopTypeKind::ForLoop` (Java's cast).
//!
//! `initInsn` / `incrInsn` are `InsnNode` fields (OWNERSHIP.tsv: `body-value`, `InsnId`, final,
//! never null: no `@Nullable` in Java), so they are stored as `InsnId` and the getters return the
//! ID by copy. Reading or mutating the instruction itself goes through `cx` at the caller.
//! `ForLoop` is a `value` type (TYPES.tsv) with identity equality (no `equals` override), so there
//! is no `PartialEq`, `Clone` or `to_jstring` here.

use crate::core::dex::regions::loops::loop_type::{LoopType, LoopTypeKind};
use crate::ir::InsnId;

/// Java `ForLoop` payload. Inherited `LoopType` state lives in the base `LoopType`; this struct is
/// only the `LoopTypeKind::ForLoop` variant data.
pub struct ForLoop {
	/// Java `private final InsnNode initInsn`.
	init_insn: InsnId,
	/// Java `private final InsnNode incrInsn`.
	incr_insn: InsnId,
}

impl ForLoop {
	/// Java `public ForLoop(InsnNode initInsn, InsnNode incrInsn)`: implicit `super()`
	/// (`LoopType()`), then the subclass fields. Returns the `LoopType` base holding this kind.
	pub fn new(init_insn: InsnId, incr_insn: InsnId) -> LoopType {
		LoopType::new_kind(LoopTypeKind::ForLoop(ForLoop { init_insn, incr_insn }))
	}

	/// Java `public InsnNode getInitInsn()`.
	pub fn get_init_insn(&self) -> InsnId {
		self.init_insn
	}

	/// Java `public InsnNode getIncrInsn()`.
	pub fn get_incr_insn(&self) -> InsnId {
		self.incr_insn
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for ForLoop {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.init_insn.trace(m);
		self.incr_insn.trace(m);
	}
}
