// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/args/SSAVar.java

use std::cmp::Ordering;
use std::fmt::Write as _;

use crate::core::consts::Consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type::AType;
use crate::core::dex::attributes::nodes::reg_debug_info_attr::RegDebugInfoAttr;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::code_var::{CodeVar, CodeVarId};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::class_node::Unit;
use crate::core::dex::nodes::method_node::{ArgId, InsnId, MethodBody, MethodId, MethodNode, SsaVarId};
use crate::core::dex::visitors::typeinference::type_info::TypeInfo;
use crate::core::utils::exceptions::jadx_runtime_exception::JadxRuntimeException;
use crate::core::utils::exceptions::JadxError;
use crate::core::utils::string_utils::StringUtils;
use crate::java::java_util::HashSet;
use crate::java::{JStr, JavaHash};

// private static final Logger LOG = LoggerFactory.getLogger(SSAVar.class);
// -> `tracing` macros.

/// `SSA_VAR_COMPARATOR = Comparator.comparingInt(SSAVar::getRegNum).thenComparingInt(SSAVar::getVersion)`
fn ssa_var_comparator(a: &SsaVar, b: &SsaVar) -> Ordering {
	a.get_reg_num()
		.cmp(&b.get_reg_num())
		.then_with(|| a.get_version().cmp(&b.get_version()))
}

/// Lives in the `MethodBody` arena, referenced by `SsaVarId`.
pub struct SsaVar {
	reg_num: i32,
	version: i32,

	assign: ArgId,
	use_list: Vec<ArgId>,
	used_in_phi: Option<Vec<InsnId>>,

	type_info: TypeInfo,

	/// Set in InitCodeVariables pass
	code_var: Option<CodeVarId>,
}

impl SsaVar {
	/// Java constructor: allocates the var in the body arena and calls `assign.setSVar(this)`.
	pub fn new(body: &mut MethodBody, reg_num: i32, v: i32, assign: ArgId) -> SsaVarId {
		let this = body.alloc_ssa_var(SsaVar {
			reg_num,
			version: v,
			assign,
			use_list: Vec::with_capacity(2),
			used_in_phi: None,
			type_info: TypeInfo::new(),
			code_var: None,
		});

		body.arg_mut(assign).set_s_var(this);
		this
	}

	pub fn get_reg_num(&self) -> i32 {
		self.reg_num
	}

	pub fn get_version(&self) -> i32 {
		self.version
	}

	pub fn get_assign(&self) -> ArgId {
		self.assign
	}

	pub fn get_assign_insn(&self, body: &MethodBody) -> Option<InsnId> {
		body.arg(self.assign).get_parent_insn()
	}

	pub fn set_assign(body: &mut MethodBody, this: SsaVarId, assign: ArgId) {
		let old_assign = body.ssa_var(this).assign;
		// Java `oldAssign == null` branch: `assign` is never null after construction (row: ArgId).
		if old_assign != assign {
			body.arg_mut(old_assign).reset_ssa_var();
			body.ssa_var_mut(this).assign = assign;
		}
	}

	pub fn get_use_list(&self) -> &Vec<ArgId> {
		&self.use_list
	}

	pub fn get_use_count(&self) -> i32 {
		self.use_list.len() as i32
	}

	pub fn get_immutable_type(&self, body: &MethodBody) -> Option<ArgType> {
		if self.is_type_immutable(body) {
			return Some(body.arg(self.assign).get_init_type());
		}
		None
	}

	pub fn is_type_immutable(&self, body: &MethodBody) -> bool {
		body.arg(self.assign).contains_flag(AFlag::IMMUTABLE_TYPE)
	}

	pub fn mark_as_immutable(body: &mut MethodBody, this: SsaVarId, r#type: ArgType) {
		let assign = body.ssa_var(this).assign;
		body.arg_mut(assign).add_flag(AFlag::IMMUTABLE_TYPE);
		let init_type = body.arg(assign).get_init_type();
		if init_type != r#type {
			body.arg_mut(assign).force_set_init_type(r#type.clone());
			if Consts::DEBUG_TYPE_INFERENCE {
				tracing::debug!(
					"Update immutable type at var {} assign with type: {} previous type: {}",
					body.ssa_var(this).to_short_string(),
					r#type,
					init_type
				);
			}
		}
	}

	pub fn set_type(unit: &mut Unit, mth: MethodId, this: SsaVarId, r#type: ArgType) -> Result<(), JadxError> {
		let body = unit.body(mth);
		let ssa_var = body.ssa_var(this);
		let im_type = ssa_var.get_immutable_type(body);
		if let Some(im_type) = &im_type {
			if *im_type != r#type {
				return Err(JadxRuntimeException::new(format!(
					"Can't change immutable type {} to {} for {}",
					im_type,
					r#type,
					ssa_var.to_string(unit)
				))
				.into());
			}
		}
		Self::update_type(unit, mth, this, r#type);
		Ok(())
	}

	pub fn force_set_type(unit: &mut Unit, mth: MethodId, this: SsaVarId, r#type: ArgType) {
		Self::update_type(unit, mth, this, r#type);
	}

	fn update_type(unit: &mut Unit, mth: MethodId, this: SsaVarId, r#type: ArgType) {
		let ssa_var = unit.body_mut(mth).ssa_var_mut(this);
		ssa_var.type_info.set_type(r#type.clone());
		let code_var = ssa_var.code_var;
		if let Some(code_var) = code_var {
			unit.code_var_mut(code_var).set_type(Some(r#type));
		}
	}

	pub fn r#use(body: &mut MethodBody, this: SsaVarId, arg: ArgId) {
		if let Some(old_s_var) = body.arg(arg).get_s_var() {
			body.ssa_var_mut(old_s_var).remove_use(arg);
		}
		body.arg_mut(arg).set_s_var(this);
		body.ssa_var_mut(this).use_list.push(arg);
	}

	pub fn remove_use(&mut self, arg: ArgId) {
		self.use_list.retain(|register_arg| *register_arg != arg);
	}

	pub fn add_used_in_phi(&mut self, phi_insn: InsnId) {
		if self.used_in_phi.is_none() {
			self.used_in_phi = Some(Vec::with_capacity(1));
		}
		self.used_in_phi.as_mut().unwrap().push(phi_insn);
	}

	pub fn remove_used_in_phi(&mut self, phi_insn: InsnId) {
		if let Some(used_in_phi) = &mut self.used_in_phi {
			used_in_phi.retain(|insn| *insn != phi_insn);
			if used_in_phi.is_empty() {
				self.used_in_phi = None;
			}
		}
	}

	pub fn update_used_in_phi_list(body: &mut MethodBody, this: SsaVarId) {
		body.ssa_var_mut(this).used_in_phi = None;
		// the loop body never modifies useList, so a snapshot is equivalent
		let use_list = body.ssa_var(this).use_list.clone();
		for reg in use_list {
			let parent_insn = body.arg(reg).get_parent_insn();
			if let Some(parent_insn) = parent_insn {
				if body.insn(parent_insn).get_type() == InsnType::PHI {
					body.ssa_var_mut(this).add_used_in_phi(parent_insn);
				}
			}
		}
	}

	pub fn get_only_one_use_in_phi(&self) -> Option<InsnId> {
		if let Some(used_in_phi) = &self.used_in_phi {
			if used_in_phi.len() == 1 {
				return Some(used_in_phi[0]);
			}
		}
		None
	}

	pub fn get_used_in_phi(&self) -> &[InsnId] {
		match &self.used_in_phi {
			None => &[],
			Some(used_in_phi) => used_in_phi,
		}
	}

	/// Concat assign PHI insn and usedInPhi
	pub fn get_phi_list(&self, body: &MethodBody) -> Vec<InsnId> {
		let assign_insn = body.arg(self.get_assign()).get_parent_insn();
		if let Some(assign_insn) = assign_insn {
			if body.insn(assign_insn).get_type() == InsnType::PHI {
				let assign_phi = assign_insn;
				let used_in_phi = match &self.used_in_phi {
					None => return vec![assign_phi],
					Some(used_in_phi) => used_in_phi,
				};
				let mut list = Vec::with_capacity(1 + used_in_phi.len());
				list.push(assign_phi);
				list.extend_from_slice(used_in_phi);
				return list;
			}
		}
		match &self.used_in_phi {
			None => Vec::new(),
			Some(used_in_phi) => used_in_phi.clone(),
		}
	}

	pub fn is_assign_in_phi(&self, body: &MethodBody) -> bool {
		let assign_insn = self.get_assign_insn(body);
		match assign_insn {
			Some(assign_insn) => body.insn(assign_insn).get_type() == InsnType::PHI,
			None => false,
		}
	}

	pub fn is_used_in_phi(&self) -> bool {
		match &self.used_in_phi {
			Some(used_in_phi) => !used_in_phi.is_empty(),
			None => false,
		}
	}

	pub fn set_name(unit: &mut Unit, mth: MethodId, this: SsaVarId, name: Option<JStr>) -> Result<(), JadxError> {
		if let Some(name) = name {
			let ssa_var = unit.body(mth).ssa_var(this);
			match ssa_var.code_var {
				None => {
					return Err(JadxRuntimeException::new(format!(
						"CodeVar not initialized for name set in SSAVar: {}",
						ssa_var.to_string(unit)
					))
					.into());
				}
				Some(code_var) => {
					unit.code_var_mut(code_var).set_name(Some(name));
				}
			}
		}
		Ok(())
	}

	pub fn get_name(&self, unit: &Unit) -> Option<JStr> {
		match self.code_var {
			None => None,
			Some(code_var) => unit.code_var(code_var).get_name(),
		}
	}

	pub fn get_type_info(&self) -> &TypeInfo {
		&self.type_info
	}

	pub fn get_type_info_mut(&mut self) -> &mut TypeInfo {
		&mut self.type_info
	}

	pub fn get_code_var(&self, unit: &Unit) -> Result<CodeVarId, JadxError> {
		match self.code_var {
			None => Err(JadxRuntimeException::new(format!("Code variable not set in {}", self.to_string(unit))).into()),
			Some(code_var) => Ok(code_var),
		}
	}

	pub fn set_code_var(unit: &mut Unit, mth: MethodId, this: SsaVarId, code_var: CodeVarId) {
		unit.body_mut(mth).ssa_var_mut(this).code_var = Some(code_var);
		CodeVar::add_ssa_var(unit, code_var, (mth, this));
		let body = unit.body(mth);
		let im_type = body.ssa_var(this).get_immutable_type(body);
		if let Some(im_type) = im_type {
			unit.code_var_mut(code_var).set_type(Some(im_type));
		}
	}

	pub fn reset_type_and_code_var(unit: &mut Unit, mth: MethodId, this: SsaVarId) {
		let body = unit.body(mth);
		if !body.ssa_var(this).is_type_immutable(body) {
			Self::update_type(unit, mth, this, ArgType::UNKNOWN.clone());
		}
		let ssa_var = unit.body_mut(mth).ssa_var_mut(this);
		ssa_var.type_info.get_bounds_mut().clear();
		ssa_var.code_var = None;
	}

	pub fn is_code_var_set(&self) -> bool {
		self.code_var.is_some()
	}

	pub fn get_detailed_var_info(&self, body: &MethodBody, mth: &MethodNode) -> String {
		let mut types: HashSet<ArgType> = HashSet::new();
		let mut names: HashSet<JStr> = HashSet::new(); // Collections.emptySet()

		let mut use_args: Vec<ArgId> = Vec::with_capacity(1 + self.use_list.len());
		use_args.push(self.assign);
		use_args.extend_from_slice(&self.use_list);

		if mth.contains_attr(AType::LOCAL_VARS_DEBUG_INFO) {
			names = HashSet::new();
			for &arg in &use_args {
				let debug_info_attr: Option<&RegDebugInfoAttr> = body.arg(arg).get_attr(body, AType::REG_DEBUG_INFO);
				if let Some(debug_info_attr) = debug_info_attr {
					names.add(debug_info_attr.get_name().clone());
					types.add(debug_info_attr.get_reg_type().clone());
				}
			}
		}

		for &arg in &use_args {
			let init_type = body.arg(arg).get_init_type();
			if init_type.is_type_known() {
				types.add(init_type);
			}
			let r#type = body.arg(arg).get_type(body);
			if r#type.is_type_known() {
				types.add(r#type);
			}
		}
		let mut sb = String::new();
		sb.push('r');
		let _ = write!(sb, "{}", self.reg_num);
		sb.push('v');
		let _ = write!(sb, "{}", self.version);
		if !names.is_empty() {
			let mut sorted_names: Vec<JStr> = names.iter().cloned().collect();
			sorted_names.sort_by(|a, b| a.java_cmp(b));
			let mut ordered_names = String::from("[");
			for (i, name) in sorted_names.iter().enumerate() {
				if i != 0 {
					ordered_names.push_str(", ");
				}
				let _ = write!(ordered_names, "{}", name);
			}
			ordered_names.push(']');

			sb.push_str(", names: ");
			sb.push_str(&ordered_names);
		}
		if !types.is_empty() {
			let mut sorted_types: Vec<JStr> = types.iter().map(|t| JStr::from(t.to_string().as_str())).collect();
			sorted_types.sort_by(|a, b| a.java_cmp(b));
			let mut ordered_types = String::from("[");
			for (i, t) in sorted_types.iter().enumerate() {
				if i != 0 {
					ordered_types.push_str(", ");
				}
				let _ = write!(ordered_types, "{}", t);
			}
			ordered_types.push(']');

			sb.push_str(", types: ");
			sb.push_str(&ordered_types);
		}
		sb
	}
}

impl PartialEq for SsaVar {
	fn eq(&self, o: &Self) -> bool {
		if std::ptr::eq(self, o) {
			return true;
		}
		self.reg_num == o.reg_num && self.version == o.version
	}
}

impl Eq for SsaVar {}

impl JavaHash for SsaVar {
	fn java_hash(&self) -> i32 {
		31i32.wrapping_mul(self.reg_num).wrapping_add(self.version)
	}
}

impl PartialOrd for SsaVar {
	fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
		Some(self.cmp(o))
	}
}

impl Ord for SsaVar {
	fn cmp(&self, o: &Self) -> Ordering {
		ssa_var_comparator(self, o)
	}
}

impl SsaVar {
	pub fn to_short_string(&self) -> String {
		format!("r{}v{}", self.reg_num, self.version)
	}

	/// Java `toString()`; needs the unit to resolve the `CodeVar` name.
	pub fn to_string(&self, unit: &Unit) -> String {
		let name = self.get_name(unit);
		let mut s = self.to_short_string();
		if StringUtils::not_empty(name.as_ref()) {
			let _ = write!(s, " '{}' ", name.as_ref().unwrap());
		}
		s.push(' ');
		let _ = write!(s, "{}", self.type_info.get_type());
		s
	}
}
