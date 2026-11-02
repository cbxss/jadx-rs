// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/ITypeUpdateCallback.java

use crate::core::dex::visitors::typeinference::type_update_info::TypeUpdateInfo;
use crate::core::dex::visitors::typeinference::type_update_result::TypeUpdateResult;
use crate::ir::context::Ctx;

/// Java `@FunctionalInterface public interface ITypeUpdateCallback` (open implementors:
/// `ArgsListUpdateCallback`, `InvokeUpdateCallback`, and Java lambdas -> blanket impl below).
///
/// Java-side handles are `Shared<dyn ITypeUpdateCallback>` (TYPES.tsv: identity equality, empty
/// Rust column; PORTING.md rule 9).
///
/// Java re-enters the same callback object while its own `updateCallback` is on the stack
/// (`ArgsListUpdateCallback.queueUpdate` passes `cb = this` to `TypeUpdate.queueTypeUpdate`, which
/// calls `updateCallback` on it synchronously), so the method takes `&self`, not `&mut self`.
/// Implementors keep mutable state in `Cell`/`RefCell` fields, borrowed only briefly and never
/// across a call that can queue an update. An implementor that passes itself on as `cb` holds a
/// self-handle (`Shared<Self>`, upcast to `Shared<dyn ITypeUpdateCallback>`).
///
/// A closure converted from a Java lambda is `'static`, so it captures owned IDs or `Shared`
/// handles only, never a borrow of a caller's local.
///
/// `update_info`: Java callbacks capture the one `TypeUpdateInfo` of the running
/// `TypeUpdate.apply` (constructor field or lambda capture). Here that object is a local of
/// `apply`, passed down by `&mut` to every call that can run a callback, so callbacks receive it
/// as a parameter instead of holding a shared handle (same object, no Arc cycle).
pub trait ITypeUpdateCallback {
	/// Called on type update result being calculated.
	///
	/// `None` (Java `null`) keeps the callback and waits for another result.
	fn update_callback(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		result: TypeUpdateResult,
	) -> Option<TypeUpdateResult>;
}

/// Java lambda `result -> ...` converted to `ITypeUpdateCallback` (`@FunctionalInterface`).
impl<F> ITypeUpdateCallback for F
where
	F: Fn(&mut Ctx<'_>, &mut TypeUpdateInfo, TypeUpdateResult) -> Option<TypeUpdateResult>,
{
	fn update_callback(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		result: TypeUpdateResult,
	) -> Option<TypeUpdateResult> {
		self(cx, update_info, result)
	}
}
