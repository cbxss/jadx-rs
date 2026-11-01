//! Typed object identities. Java `a == b` on these objects is ID equality.

use super::arena::ArenaId;

macro_rules! ids {
	($($(#[$m:meta])* $name:ident),* $(,)?) => {$(
		$(#[$m])*
		#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
		pub struct $name(pub u32);

		impl ArenaId for $name {
			fn from_index(i: usize) -> Self {
				$name(u32::try_from(i).expect(concat!(stringify!($name), " overflow")))
			}
			fn index(self) -> usize {
				self.0 as usize
			}
		}
	)*};
}

ids! {
	// root scope (RootArenas)
	ClassId, MethodId, FieldId, PackageId, ClassInfoId, MethodInfoId, FieldInfoId, ClspClassId, ClspMethodId,
	/// Top-level class + its inner/anonymous/lambda classes (decompilation unit).
	UnitId,
	// unit scope
	CodeVarId,
	// body scope (MethodBody)
	BlockId, InsnId, ArgId, SsaVarId, RegionId, InsnContainerId, LoopId, HandlerId, TryBlockId, CondId, CompareId,
}

/// `MethodNode.unload/reload` counter; body IDs held outside their body are `(MethodId, Epoch, id)`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Epoch(pub u32);

/// A body-scoped ID referenced from outside its body (same unit): checked on use.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct BodyRef<I> {
	pub mth: MethodId,
	pub epoch: Epoch,
	pub id: I,
}
