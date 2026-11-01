// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/ITypeBoundDynamic.java

use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::visitors::typeinference::i_type_bound::ITypeBound;
use crate::core::dex::visitors::typeinference::type_update_info::TypeUpdateInfo;
use crate::ir::context::Ctx;

/// Java `public interface ITypeBoundDynamic extends ITypeBound`: 'Dynamic' type bound allows to use
/// requested and not yet applied types from `TypeUpdateInfo` for more precise restrictions.
///
/// Open implementors (`TypeBoundCheckCastAssign`, `TypeBoundFieldGetAssign`,
/// `TypeBoundInvokeAssign`, `TypeBoundInvokeUse`), so a trait. The implementors read IR
/// (instructions, `root.getTypeUtils()`), hence the `cx` parameter, as in `ITypeConstraint`.
pub trait ITypeBoundDynamic: ITypeBound {
	/// Java `ArgType getType(TypeUpdateInfo updateInfo)`.
	///
	/// This method will be executed instead of `ITypeBound::get_type()` if `TypeUpdateInfo` is
	/// available.
	///
	/// `cx` is `&mut` because implementors call `TypeUtils.replaceClassGenerics`, which resolves
	/// classes and caches `ClassTypeVarsAttr` on them (needs `&mut RootNode`).
	fn get_type_type_update_info(&self, cx: &mut Ctx<'_>, update_info: &TypeUpdateInfo) -> ArgType;
}
