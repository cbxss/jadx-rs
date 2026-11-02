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
	// JAVA: `Map<SSAVar, TypeSearchVarInfo> varInfoMap = new LinkedHashMap<>()`.
	// PERF: the infos live in a dense `Vec` (slot order = LinkedHashMap insertion order of the
	// key; a re-inserted equal key replaces the value in place, as `LinkedHashMap.put` does),
	// the map holds key -> slot, and `id_slot` caches SsaVarId -> slot for the vars the map was
	// built from (same result as the key lookup; keys do not change during a type search).
	var_info_map: LinkedHashMap<SSAVarKey, usize>,
	infos: Vec<TypeSearchVarInfo>,
	id_slot: Vec<u32>,
}

const NO_SLOT: u32 = u32::MAX;

impl TypeSearchState {
	pub fn new(cx: &Ctx<'_>, mth: MethodId) -> TypeSearchState {
		let vars = MethodNode::get_s_vars(cx, mth);
		let mut var_info_map: LinkedHashMap<SSAVarKey, usize> = LinkedHashMap::with_capacity_and_hasher(vars.len(), Default::default());
		let mut infos: Vec<TypeSearchVarInfo> = Vec::with_capacity(vars.len());
		let max_id = vars.iter().map(|v| v.0 as usize + 1).max().unwrap_or(0);
		let mut id_slot: Vec<u32> = vec![NO_SLOT; max_id];
		for &var in vars {
			let key = SSAVarKey::of(cx, var);
			let slot = match var_info_map.get(&key) {
				Some(&slot) => {
					infos[slot] = TypeSearchVarInfo::new(var);
					slot
				}
				None => {
					let slot = infos.len();
					infos.push(TypeSearchVarInfo::new(var));
					var_info_map.insert(key, slot);
					slot
				}
			};
			id_slot[var.0 as usize] = slot as u32;
		}
		TypeSearchState { var_info_map, infos, id_slot }
	}

	/// Slot of the info `getVarInfo(var)` returns, or None if the map has no such key.
	pub(crate) fn find_slot(&self, cx: &Ctx<'_>, var: SsaVarId) -> Option<usize> {
		if let Some(&slot) = self.id_slot.get(var.0 as usize) {
			if slot != NO_SLOT {
				return Some(slot as usize);
			}
		}
		self.var_info_map.get(&SSAVarKey::of(cx, var)).copied()
	}

	pub(crate) fn slot_of(&self, cx: &Ctx<'_>, var: SsaVarId) -> usize {
		match self.find_slot(cx, var) {
			Some(slot) => slot,
			None => var_info_not_found(cx, Some(var)),
		}
	}

	#[inline]
	pub(crate) fn slot(&self, slot: usize) -> &TypeSearchVarInfo {
		&self.infos[slot]
	}

	#[inline]
	pub(crate) fn slot_mut(&mut self, slot: usize) -> &mut TypeSearchVarInfo {
		&mut self.infos[slot]
	}

	pub fn get_var_info(&self, cx: &Ctx<'_>, var: SsaVarId) -> &TypeSearchVarInfo {
		&self.infos[self.slot_of(cx, var)]
	}

	/// Mutable twin of `getVarInfo()` (callers mutate the returned info).
	pub fn get_var_info_mut(&mut self, cx: &Ctx<'_>, var: SsaVarId) -> &mut TypeSearchVarInfo {
		let slot = self.slot_of(cx, var);
		&mut self.infos[slot]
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
		for var_info in self.infos.iter() {
			list.add(var_info.get_var());
		}
		list
	}

	/// See `get_all_vars()` for the handle representation.
	pub fn get_unresolved_vars(&self) -> JList<SsaVarId> {
		let mut list = JList::new();
		for var_info in self.infos.iter() {
			if !var_info.is_type_resolved() {
				list.add(var_info.get_var());
			}
		}
		list
	}

	/// See `get_all_vars()` for the handle representation.
	pub fn get_resolved_vars(&self) -> JList<SsaVarId> {
		let mut list = JList::new();
		for var_info in self.infos.iter() {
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
