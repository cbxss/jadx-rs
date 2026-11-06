// Ported from jadx-core/src/main/java/jadx/core/dex/regions/loops/LoopType.java

//! Java `public abstract class LoopType {}`: no fields, no methods, no `toString`/`equals`/
//! `hashCode` overrides. Subclasses `ForLoop` and `ForEachLoop` (their own files) are value types
//! (TYPES.tsv scope `value`, equality `identity`), so this base is one value struct with a
//! `kind` naming the subclass (PORTING.md resolved question 2/5). The base is abstract, so there
//! is no base-only variant in `LoopTypeKind`, and `new_kind` takes the subclass kind only (Java's
//! implicit no-arg `super()`).
//!
//! Value class: `LoopRegion.type` holds `Option<LoopType>` (OWNERSHIP.tsv). No `PartialEq`:
//! Java compares these by identity (`==`) and nothing in the port compares them by value.
//! No `Clone` either: Java never copies a `LoopType` (every site reads the one stored reference
//! or stores a fresh instance), so a copy path would be one Java never takes. Add `Clone` only
//! when a real caller needs it; cloning would duplicate the `InsnId`-held fields, not alias them.

use crate::core::dex::regions::loops::for_each_loop::ForEachLoop;
use crate::core::dex::regions::loops::for_loop::ForLoop;

/// Java `LoopType` (abstract base). Subclass data lives in `kind`.
pub struct LoopType {
	pub(crate) kind: LoopTypeKind,
}

/// Subclass data of `LoopType`; variants are the subclass simple names.
pub enum LoopTypeKind {
	ForEachLoop(ForEachLoop),
	ForLoop(ForLoop),
}

impl LoopType {
	/// Java implicit `LoopType()` constructor, reached through a subclass's `super()`.
	pub(crate) fn new_kind(kind: LoopTypeKind) -> LoopType {
		LoopType { kind }
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for LoopType {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		match &self.kind {
			LoopTypeKind::ForEachLoop(l) => l.trace(m),
			LoopTypeKind::ForLoop(l) => l.trace(m),
		}
	}
}
