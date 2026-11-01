// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeSearchState.java

use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::{SSAVar, SSAVarKey};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::visitors::typeinference::type_search_var_info::TypeSearchVarInfo;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, MethodId, SsaVarId};
use crate::java::exceptions::throw;
use crate::java::util::LinkedHashMap;
use crate::java::{JList, JStrBuilder, JavaThrowable};

/// Java `public class TypeSearchState` (value type, identity equality).
///
/// The Java map is keyed by `SSAVar` with Java `equals` (regNum + version), so the key is the
/// `SSAVarKey` value struct; the stored `TypeSearchVarInfo` keeps the `SsaVarId` it was created with.
pub struct TypeSearchState {
	var_info_map: LinkedHashMap<SSAVarKey, TypeSearchVarInfo>,
}

impl TypeSearchState {
	pub fn new(cx: &Ctx<'_>, mth: MethodId) -> TypeSearchState {
		let vars = MethodNode::get_s_vars(cx, mth);
		let mut var_info_map = LinkedHashMap::with_capacity(vars.len());
		for &var in vars {
			var_info_map.insert(SSAVarKey::of(cx, var), TypeSearchVarInfo::new(var));
		}
		TypeSearchState { var_info_map }
	}

	pub fn get_var_info(&self, cx: &Ctx<'_>, var: SsaVarId) -> &TypeSearchVarInfo {
		let key = SSAVarKey::of(cx, var);
		match self.var_info_map.get(&key) {
			Some(var_info) => var_info,
			None => var_info_not_found(cx, Some(var)),
		}
	}

	/// Mutable twin of `getVarInfo()` (callers mutate the returned info).
	pub fn get_var_info_mut(&mut self, cx: &Ctx<'_>, var: SsaVarId) -> &mut TypeSearchVarInfo {
		let key = SSAVarKey::of(cx, var);
		match self.var_info_map.get_mut(&key) {
			Some(var_info) => var_info,
			None => var_info_not_found(cx, Some(var)),
		}
	}

	pub fn get_arg_type(&self, cx: &Ctx<'_>, arg: ArgId) -> Option<ArgType> {
		if InsnArg::is_register(cx, arg) {
			// JAVA: (RegisterArg) arg cast is checked by isRegister()
			let s_var = RegisterArg::get_s_var(cx, arg);
			let var_info = match s_var {
				Some(s_var) => self.get_var_info(cx, s_var),
				// JAVA: getVarInfo(null) → map.get(null) misses → JadxRuntimeException
				None => var_info_not_found(cx, None),
			};
			return var_info.get_current_type().clone();
		}
		InsnArg::get_type(cx, arg)
	}

	/// Java returns a new `ArrayList` of the stored infos; the infos are handed out by their
	/// `SsaVarId` (`get_var_info_mut` re-fetches the same object, as Java callers see it).
	pub fn get_all_vars(&self) -> JList<SsaVarId> {
		let mut list = JList::new();
		for var_info in self.var_info_map.values() {
			list.add(var_info.get_var());
		}
		list
	}

	/// See `get_all_vars()` for the handle representation.
	pub fn get_unresolved_vars(&self) -> JList<SsaVarId> {
		let mut list = JList::new();
		for var_info in self.var_info_map.values() {
			if !var_info.is_type_resolved() {
				list.add(var_info.get_var());
			}
		}
		list
	}

	/// See `get_all_vars()` for the handle representation.
	pub fn get_resolved_vars(&self) -> JList<SsaVarId> {
		let mut list = JList::new();
		for var_info in self.var_info_map.values() {
			if var_info.is_type_resolved() {
				list.add(var_info.get_var());
			}
		}
		list
	}
}

/// `throw new JadxRuntimeException("TypeSearchVarInfo not found in map for var: " + var)`.
fn var_info_not_found(cx: &Ctx<'_>, var: Option<SsaVarId>) -> ! {
	let mut sb = JStrBuilder::new();
	sb.append_str("TypeSearchVarInfo not found in map for var: ");
	match var {
		Some(var) => {
			sb.append(&SSAVar::to_jstring(cx, var));
		}
		None => {
			sb.append_str("null");
		}
	}
	throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()))
}
