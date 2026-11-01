// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/ITypeListener.java

use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::visitors::typeinference::type_update_info::TypeUpdateInfo;
use crate::core::dex::visitors::typeinference::type_update_result::TypeUpdateResult;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId};

/// Java `@FunctionalInterface public interface ITypeListener` (open implementors: `TypeUpdate`'s
/// per-instruction listener methods, passed as method references, so Java lambdas -> blanket impl
/// below). Java-side handles are `Shared<dyn ITypeListener>` (TYPES.tsv: identity equality, empty
/// Rust column; PORTING.md rule 9).
///
/// Java `InsnNode insn` and `InsnArg arg` are body-scope arena objects, so they are `InsnId` and
/// `ArgId`, and the method takes `cx`. `TypeUpdateInfo` is mutated by listeners (`updateTypeForArg`
/// -> `requestUpdate`), so it is passed as `&mut`. `ArgType` is an `Arc` handle passed by value.
///
/// Java re-enters listeners synchronously (a listener's `updateTypeForArg` can run another
/// listener of the same kind), so the method takes `&self`, not `&mut self`, as in
/// `ITypeUpdateCallback`. Implementors keep mutable state in `Cell`/`RefCell` fields only.
pub trait ITypeListener {
	/// Listener function - triggered on type update.
	///
	/// `update_info` stores all allowed type updates; `arg` gets the suggested `candidate_type`.
	/// `None` (Java `null`) is returned by listeners that have no result.
	fn update(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		insn: InsnId,
		arg: ArgId,
		candidate_type: ArgType,
	) -> Option<TypeUpdateResult>;
}

/// Java lambda `(updateInfo, insn, arg, candidateType) -> ...` converted to `ITypeListener`
/// (`@FunctionalInterface`).
impl<F> ITypeListener for F
where
	F: Fn(&mut Ctx<'_>, &mut TypeUpdateInfo, InsnId, ArgId, ArgType) -> Option<TypeUpdateResult>,
{
	fn update(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		insn: InsnId,
		arg: ArgId,
		candidate_type: ArgType,
	) -> Option<TypeUpdateResult> {
		self(cx, update_info, insn, arg, candidate_type)
	}
}
