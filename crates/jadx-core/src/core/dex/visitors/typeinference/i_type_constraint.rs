// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/ITypeConstraint.java

use crate::core::dex::visitors::typeinference::type_search_state::TypeSearchState;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::SsaVarId;

/// Java `public interface ITypeConstraint` (open implementors: `AbstractTypeConstraint` and its
/// anonymous subclasses in `TypeSearch`), so a trait. Constraints are stored per variable as
/// `Box<dyn ITypeConstraint>` (`TypeSearchVarInfo.constraints`), hence `&self` methods only.
pub trait ITypeConstraint: JavaToString {
	/// Java `List<SSAVar> getRelatedVars()`: a live view of the constraint's own list.
	fn get_related_vars(&self) -> &[SsaVarId];

	/// Java `boolean check(TypeSearchState state)`. Reads instructions through `cx`; the state
	/// is only read here (`getArgType`, `getVarInfo`), never mutated by a check.
	fn check(&self, cx: &Ctx<'_>, state: &TypeSearchState) -> bool;
}
