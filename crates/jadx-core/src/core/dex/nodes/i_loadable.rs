// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/ILoadable.java

use crate::ir::context::Ctx;
use crate::java::exceptions::JResult;

/// Java `public interface ILoadable` (`void load() throws DecodeException;`, `void unload();`).
///
/// Interface with open implementors (`ClassNode`, `MethodNode`) -> `trait`. TYPES.tsv: scope `value`,
/// equality `java`. Both implementors are root-scope arena nodes addressed by ID (`ClassId`,
/// `MethodId`), so the members follow the `IPackageUpdate` / `IUsageInfoNode` convention: `type Id`
/// is the implementor's identity type and each member is an associated function taking `this: Self::Id`.
///
/// The implementations load and free the method body / unit (`MethodNode.load` builds the `MethodBody`,
/// `ClassNode.load` loads the unit's classes), which are unit/body-scope. Per the calling convention
/// they take `cx`, not `root`: the caller holds the `Ctx` that owns those bodies.
///
/// `load() throws DecodeException` -> `JResult<()>` (a checked exception is returned as `Err`).
/// `unload()` declares no exception and returns `()`.
pub trait ILoadable {
	/// Identity type of the implementing arena node (`ClassId` for `ClassNode`, `MethodId` for
	/// `MethodNode`).
	type Id: Copy;

	/// Java `void load() throws DecodeException` — "On demand loading".
	fn load(cx: &mut Ctx<'_>, this: Self::Id) -> JResult<()>;

	/// Java `void unload()` — "Free resources".
	fn unload(cx: &mut Ctx<'_>, this: Self::Id);
}
