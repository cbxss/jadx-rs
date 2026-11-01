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

// PORTING.md: an arena node's identity hashCode -> identity_hash_stand_in(index).
// Only for IDs whose Java class keeps Object identity hashCode (no override, or an override
// built on super.hashCode()): InsnNode (final identity), CodeVar, Region, InsnContainer,
// LoopInfo, IfCondition (super.hashCode() + ...), Compare; UnitId has no Java class.
// IDs whose Java class overrides hashCode with a content hash get NO impl here, so they
// cannot silently key a java::util::HashMap/HashSet in arena order; key those maps by a
// content-hash wrapper instead: ClassNode/ClassInfo/ClspClass (ArgType hash),
// MethodNode/MethodInfo/ClspMethod (MethodInfo hash), FieldNode/FieldInfo (FieldInfo hash),
// PackageNode (PackageInfo hash), RegisterArg (regNum), SSAVar (31*regNum+version),
// ExceptionHandler (Objects.hash(catchTypes, handlerOffset)),
// TryCatchBlockAttr (handlers.hashCode() + 31 * blocks.hashCode()).
// BlockId is excluded too: its JavaHash (Java BlockNode.hashCode() == cid, with arena
// index == cid) lives in core/dex/nodes/block_node.rs; a second impl here would conflict (E0119).
macro_rules! identity_java_hash {
	($($name:ident),* $(,)?) => {$(
		impl crate::java::hash::JavaHash for $name {
			fn java_hash(&self) -> i32 {
				crate::java::hash::identity_hash_stand_in(self.0 as usize)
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

identity_java_hash! {
	UnitId, CodeVarId,
	InsnId, RegionId, InsnContainerId, LoopId, CondId, CompareId,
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
