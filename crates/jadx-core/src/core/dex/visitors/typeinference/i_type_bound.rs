// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/ITypeBound.java

use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::visitors::typeinference::bound_enum::BoundEnum;
use crate::ir::ids::ArgId;

/// Java `public interface ITypeBound` (open implementors: `TypeBoundConst`,
/// `TypeBoundCheckCastAssign`, `TypeBoundFieldGetAssign`, `TypeBoundInvokeAssign`,
/// `TypeBoundInvokeUse`), so a trait. Java-side handles are `Shared<dyn ITypeBound>` (TYPES.tsv:
/// identity/java equality, empty Rust column; PORTING.md rule 9).
///
/// Java `@Nullable RegisterArg getArg()` returns a body-scope arena node, so it is `Option<ArgId>`;
/// the `RegisterArg` is read through `cx` by callers, never held here.
pub trait ITypeBound {
	/// Java `BoundEnum getBound()`.
	fn get_bound(&self) -> BoundEnum;

	/// Java `ArgType getType()`. `ArgType` is an `Arc` handle, so this returns a clone of the
	/// handle (the same Java object).
	fn get_type(&self) -> ArgType;

	/// Java `@Nullable RegisterArg getArg()`.
	fn get_arg(&self) -> Option<ArgId>;
}
