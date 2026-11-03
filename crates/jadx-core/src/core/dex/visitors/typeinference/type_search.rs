// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeSearch.java

use std::sync::Arc;

use crate::core::clsp::clsp_graph::Implementations;
use crate::core::consts;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::primitive_type::PrimitiveType;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::visitors::typeinference::abstract_type_constraint::AbstractTypeConstraint;
use crate::core::dex::visitors::typeinference::bound_enum::BoundEnum;
use crate::core::dex::visitors::typeinference::i_type_bound::{ITypeBound, TypeBoundKey};
use crate::core::dex::visitors::typeinference::i_type_constraint::ITypeConstraint;
use crate::core::dex::visitors::typeinference::type_compare::TypeCompare;
use crate::core::dex::visitors::typeinference::type_compare_enum::TypeCompareEnum;
use crate::core::dex::visitors::typeinference::type_search_state::TypeSearchState;
use crate::core::dex::visitors::typeinference::type_update::TypeUpdate;
use crate::core::dex::visitors::typeinference::type_update_result::TypeUpdateResult;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{ArgId, InsnId, MethodId, Shared, SsaVarId};
use crate::java::util::LinkedHashSet;
use crate::java::{JList, JStr, JStrBuilder};

/// Slow and memory consuming multi-variable type search algorithm.
/// Used only if fast type propagation is failed for some variables.
///
/// Stages description:
/// - find all possible candidate types within bounds
/// - build dynamic constraint list for every variable
/// - run search by checking all candidates
pub struct TypeSearch {
	mth: MethodId,
	state: TypeSearchState,
	// JAVA: fields `typeCompare` / `typeUpdate` are `mth.root().getTypeUpdate()` and its
	// `getTypeCompare()`: both owned by RootNode (OWNERSHIP.tsv RootNode.typeUpdate,
	// TypeUpdate.comparator). They are re-read from `cx.root` at each use instead of being held
	// here, since a held borrow of RootNode would alias `&mut Ctx`.
}

const VARS_PROCESS_LIMIT: i32 = 5_000;
const CANDIDATES_COUNT_LIMIT: i32 = 10;

/// `getNarrowTypes` result. Java maps a class's implementations list eagerly through
/// `ArgType::object`; the mapping is pure, so `Implementations` is mapped one class at a time by
/// the candidate loop, which stops at `CANDIDATES_COUNT_LIMIT` (a wildcard use type narrows to
/// every class extending `java.lang.Object`).
enum NarrowTypes {
	List(Vec<ArgType>),
	Implementations(Implementations),
}
const SEARCH_ITERATION_LIMIT: i32 = 1_000_000;

impl TypeSearch {
	pub fn new(cx: &Ctx<'_>, mth: MethodId) -> TypeSearch {
		let state = TypeSearchState::new(cx, mth);
		// JAVA: this.typeUpdate = mth.root().getTypeUpdate();
		// JAVA: this.typeCompare = typeUpdate.getTypeCompare();
		TypeSearch { mth, state }
	}

	pub fn run(&mut self, cx: &mut Ctx<'_>) -> bool {
		let s_vars_count = MethodNode::get_s_vars(cx, self.mth).len() as i32;
		if s_vars_count > VARS_PROCESS_LIMIT {
			let mut msg = JStrBuilder::new();
			msg.append_str("Multi-variable search skipped. Vars limit reached: ");
			msg.append_str(&MethodNode::get_s_vars(cx, self.mth).len().to_string());
			msg.append_str(" (expected less than ");
			msg.append_str(&VARS_PROCESS_LIMIT.to_string());
			msg.append_str(")");
			// JAVA: mth.addWarnComment(..) — NotificationAttrNode instance method on the method node
			cx.root.arenas.methods[self.mth].notification_attr_node.add_warn_comment_string(msg.build());
			return false;
		}
		let s_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, self.mth).to_vec();
		for &v in &s_vars {
			self.fill_type_candidates(cx, v);
		}
		let s_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, self.mth).to_vec();
		for &v in &s_vars {
			self.collect_constraints(cx, v);
		}

		// quick search for variables without dependencies
		for var_info in self.state.get_unresolved_vars() {
			self.resolve_independent_variables(cx, var_info);
		}

		let search_success: bool;
		let vars: JList<SsaVarId> = self.state.get_unresolved_vars();
		if vars.is_empty() {
			search_success = true;
		} else {
			search_success = self.search(cx, &vars) && self.full_check(cx, &vars);
			if consts::DEBUG_TYPE_INFERENCE && !search_success {
				tracing::debug!("Multi-variable search failed");
			}
		}
		if search_success {
			return self.apply_resolved_vars(cx);
		}
		false
	}

	fn apply_resolved_vars(&mut self, cx: &mut Ctx<'_>) -> bool {
		let resolved_vars: JList<SsaVarId> = self.state.get_resolved_vars();
		let mut updated_vars: Vec<SsaVarId> = Vec::new();
		for var in resolved_vars {
			let ssa_var = self.state.get_var_info(cx, var).get_var();
			let resolved_type: ArgType =
				self.state.get_var_info(cx, var).get_current_type().cloned().expect("NPE: TypeSearchVarInfo.currentType");
			if !resolved_type.is_type_known() {
				// ignore unknown variables
				continue;
			}
			let current_ssa_type: ArgType = SSAVar::get_type_info(cx, ssa_var).get_type().clone();
			if resolved_type == current_ssa_type {
				// type already set
				continue;
			}
			SSAVar::set_type(cx, ssa_var, resolved_type);
			updated_vars.push(var);
		}
		let mut apply_success = true;
		for var in updated_vars {
			let ssa_var = self.state.get_var_info(cx, var).get_var();
			let current_type: ArgType =
				self.state.get_var_info(cx, var).get_current_type().cloned().expect("NPE: TypeSearchVarInfo.currentType");
			// JAVA: typeUpdate.applyWithWiderIgnSame(mth, var.getVar(), var.getCurrentType());
			// TypeUpdate lives in RootNode; its Clone shares the same Java object (type_update.rs).
			let type_update: TypeUpdate = cx.root.get_type_update().clone();
			let res = type_update.apply_with_wider_ign_same(cx, self.mth, ssa_var, &current_type);
			if res == TypeUpdateResult::REJECT {
				let mut msg = JStrBuilder::new();
				msg.append_str("Multi-variable search result rejected for ");
				msg.append(&self.state.get_var_info(cx, var).to_jstring(cx));
				cx.root.arenas.methods[self.mth].notification_attr_node.add_debug_comment(msg.build());
				apply_success = false;
			}
		}
		apply_success
	}

	fn search(&mut self, cx: &Ctx<'_>, vars: &[SsaVarId]) -> bool {
		let len = vars.len() as i32;
		if consts::DEBUG_TYPE_INFERENCE {
			tracing::debug!("Run multi-variable search for {} vars: ", len);
			let mut sb = JStrBuilder::new();
			let mut count: i64 = 1;
			for &var in vars {
				tracing::debug!("  {}", self.state.get_var_info(cx, var).to_jstring(cx));
				let size = self.state.get_var_info(cx, var).get_candidate_types().len() as i32;
				sb.append_str(" * ").append_str(&size.to_string());
				count = count.wrapping_mul(size as i64);
			}
			sb.append_str(" = ").append_str(&count.to_string());
			tracing::debug!(" max iterations count = {}", sb.build());
		}

		// PERF: resolve vars and their constraints to state slots once; the loop below is the
		// Java loop (same order, same limit) over `fullCheck` / `nextType` on these slots.
		let slots: Vec<usize> = vars.iter().map(|&var| self.state.slot_of(cx, var)).collect();
		let compiled: Vec<Vec<CompiledConstraint>> =
			slots.iter().map(|&slot| self.compile_constraints(cx, slot)).collect();
		// JAVA: typeCompare field (root TypeUpdate's TypeCompare); checks only read it.
		let tc_handle = cx.root.get_type_update().get_type_compare();
		let tc = tc_handle.get_ref();

		// prepare vars
		for &slot in &slots {
			self.state.slot_mut(slot).reset();
		}
		// check all types combinations
		let mut n: i32 = 0;
		let i: i32 = 0;
		while !self.full_check_compiled(cx, &tc, &slots, &compiled) {
			let first = slots[i as usize];
			if self.state.slot_mut(first).next_type() {
				let mut k = i + 1;
				if k >= len {
					return false;
				}
				let mut next = slots[k as usize];
				loop {
					if self.state.slot_mut(next).next_type() {
						k += 1;
						if k >= len {
							return false;
						}
						next = slots[k as usize];
					} else {
						break;
					}
				}
			}
			n += 1;
			if n > SEARCH_ITERATION_LIMIT {
				if consts::DEBUG_TYPE_INFERENCE {
					tracing::debug!(" > iterations limit reached: {}", SEARCH_ITERATION_LIMIT);
				}
				return false;
			}
		}
		if consts::DEBUG_TYPE_INFERENCE {
			tracing::debug!(" > done after {} iterations", n);
		}
		// mark all vars as resolved
		for &slot in &slots {
			self.state.slot_mut(slot).set_type_resolved(true);
		}
		true
	}

	/// `fullCheck(vars)` over pre-resolved slots (same result and evaluation order).
	fn full_check_compiled(
		&self,
		cx: &Ctx<'_>,
		tc: &TypeCompare,
		slots: &[usize],
		compiled: &[Vec<CompiledConstraint>],
	) -> bool {
		for (idx, &slot) in slots.iter().enumerate() {
			// JAVA: singleCheck(var)
			if self.state.slot(slot).is_type_resolved() {
				continue;
			}
			for c in &compiled[idx] {
				if !self.check_compiled(cx, tc, c) {
					return false;
				}
			}
		}
		true
	}

	#[inline]
	fn src_type<'a>(&'a self, src: &'a ArgSrc) -> Option<&'a ArgType> {
		match src {
			ArgSrc::Slot(slot) => self.state.slot(*slot).get_current_type(),
			ArgSrc::Fixed(t) => t.as_ref(),
		}
	}

	fn check_compiled(&self, cx: &Ctx<'_>, tc: &TypeCompare, c: &CompiledConstraint) -> bool {
		match c {
			CompiledConstraint::Move { res, arg } => {
				let res_type: &ArgType = self.src_type(res).expect("NPE: TypeSearchState.getArgType()");
				let arg_type: &ArgType = self.src_type(arg).expect("NPE: TypeSearchState.getArgType()");
				let r: TypeCompareEnum = tc.compare_types_arg_type_arg_type(&*cx.root, res_type, arg_type);
				r.is_equal() || r.is_wider()
			}
			CompiledConstraint::Phi { res, args } => {
				let res_type: Option<&ArgType> = self.src_type(res);
				for a in args {
					let arg_type: &ArgType = self.src_type(a).expect("NPE: ArgType.equals on null");
					if !arg_type.java_equals(res_type) {
						return false;
					}
				}
				true
			}
			CompiledConstraint::Generic(constraint) => constraint.get_ref().check(cx, &self.state),
		}
	}

	/// Pre-resolve the constraints of the var in `slot` (what `getArgType` would look up on each
	/// check: instructions and arg types do not change while the search runs). Anything that
	/// would throw inside `check` stays a `Generic` constraint, so it throws at the same point.
	fn compile_constraints(&self, cx: &Ctx<'_>, slot: usize) -> Vec<CompiledConstraint> {
		let var_info = self.state.slot(slot);
		if var_info.is_type_resolved() {
			return Vec::new();
		}
		let mut list = Vec::new();
		for constraint in var_info.get_constraints().iter() {
			list.push(self.compile_constraint(cx, constraint).unwrap_or_else(|| CompiledConstraint::Generic(constraint.clone())));
		}
		list
	}

	fn compile_constraint(&self, cx: &Ctx<'_>, constraint: &Shared<dyn ITypeConstraint>) -> Option<CompiledConstraint> {
		if let Some(c) = constraint.downcast::<MoveTypeConstraint>(no_as_any) {
			let insn = c.get_ref().insn;
			let res = self.compile_arg(cx, InsnNode::get_result(cx, insn)?)?;
			let arg = self.compile_arg(cx, InsnNode::get_arg(cx, insn, 0))?;
			return Some(CompiledConstraint::Move { res, arg });
		}
		if let Some(c) = constraint.downcast::<PhiTypeConstraint>(no_as_any) {
			let insn = c.get_ref().insn;
			let res = self.compile_arg(cx, InsnNode::get_result(cx, insn)?)?;
			let mut args = Vec::new();
			for &insn_arg in InsnNode::get_arguments(cx, insn).iter() {
				args.push(self.compile_arg(cx, insn_arg)?);
			}
			return Some(CompiledConstraint::Phi { res, args });
		}
		None
	}

	/// `TypeSearchState.getArgType(arg)` as a slot reference (register) or a fixed type.
	fn compile_arg(&self, cx: &Ctx<'_>, arg: ArgId) -> Option<ArgSrc> {
		if InsnArg::is_register(cx, arg) {
			let s_var = RegisterArg::get_s_var(cx, arg)?;
			return Some(ArgSrc::Slot(self.state.find_slot(cx, s_var)?));
		}
		Some(ArgSrc::Fixed(InsnArg::get_type(cx, arg)))
	}

	fn resolve_independent_variables(&mut self, cx: &Ctx<'_>, var_info: SsaVarId) -> bool {
		let mut all_related_vars_resolved = true;
		'outer: for c in self.state.get_var_info(cx, var_info).get_constraints() {
			let constraint = c.get();
			for &v in constraint.get_related_vars() {
				if !self.state.get_var_info(cx, v).is_type_resolved() {
					all_related_vars_resolved = false;
					break 'outer;
				}
			}
		}
		if !all_related_vars_resolved {
			return false;
		}
		// variable is independent, run single search
		self.state.get_var_info_mut(cx, var_info).reset();
		loop {
			if self.single_check(cx, var_info) {
				self.state.get_var_info_mut(cx, var_info).set_type_resolved(true);
				return true;
			}
			if self.state.get_var_info_mut(cx, var_info).next_type() {
				break;
			}
		}

		false
	}

	fn full_check(&self, cx: &Ctx<'_>, vars: &[SsaVarId]) -> bool {
		for &var in vars {
			if !self.single_check(cx, var) {
				return false;
			}
		}
		true
	}

	fn single_check(&self, cx: &Ctx<'_>, var: SsaVarId) -> bool {
		let var_info = self.state.get_var_info(cx, var);
		if var_info.is_type_resolved() {
			return true;
		}
		for constraint in var_info.get_constraints() {
			if !constraint.get().check(cx, &self.state) {
				return false;
			}
		}
		true
	}

	fn fill_type_candidates(&mut self, cx: &mut Ctx<'_>, ssa_var: SsaVarId) {
		// JAVA: TypeSearchVarInfo varInfo = state.getVarInfo(ssaVar); (throws if missing)
		let _ = self.state.get_var_info(cx, ssa_var);
		let immutable_type: Option<ArgType> = SSAVar::get_immutable_type(cx, ssa_var);
		if let Some(immutable_type) = immutable_type {
			self.state.get_var_info_mut(cx, ssa_var).mark_resolved(immutable_type);
			return;
		}
		let current_type: ArgType = SSAVar::get_type_info(cx, ssa_var).get_type().clone();
		if current_type.is_type_known() {
			self.state.get_var_info_mut(cx, ssa_var).mark_resolved(current_type);
			return;
		}

		let mut assigns: LinkedHashSet<ArgType> = LinkedHashSet::default();
		let mut uses: LinkedHashSet<ArgType> = LinkedHashSet::default();
		// Snapshot of the live set (same bound objects); getType() below needs `&mut Ctx`.
		let bounds_snapshot: LinkedHashSet<TypeBoundKey> = SSAVar::get_type_info(cx, ssa_var).get_bounds().clone();
		let bounds: &LinkedHashSet<TypeBoundKey> = &bounds_snapshot;
		for key in bounds.iter() {
			let bound_handle: Shared<dyn ITypeBound> = type_bound_of(key);
			let bound = bound_handle.get();
			if bound.get_bound() == BoundEnum::ASSIGN {
				assigns.insert(bound.get_type_cx(cx).expect("NPE: ITypeBound.getType()"));
			} else {
				uses.insert(bound.get_type_cx(cx).expect("NPE: ITypeBound.getType()"));
			}
		}

		let mut candidate_types: LinkedHashSet<ArgType> = LinkedHashSet::default();
		self.add_candidate_types(cx, bounds, &mut candidate_types, assigns.iter());
		self.add_candidate_types(cx, bounds, &mut candidate_types, uses.iter());

		for assign_type in assigns.iter() {
			let wider = self.get_wider_types(cx, assign_type);
			self.add_candidate_types(cx, bounds, &mut candidate_types, wider.iter());
		}
		for use_type in uses.iter() {
			match self.get_narrow_types(cx, use_type) {
				NarrowTypes::List(narrow) => self.add_candidate_types(cx, bounds, &mut candidate_types, narrow.iter()),
				NarrowTypes::Implementations(narrow) => {
					// add_candidate_types over the mapped list, mapping one class at a time.
					let type_update = cx.root.get_type_update().clone();
					for node in narrow.nodes() {
						let candidate_type: ArgType = cx.root.get_clsp().get_node_type(&*cx.root, node);
						if Self::add_candidate_type_with(cx, &type_update, bounds, &mut candidate_types, &candidate_type) {
							break;
						}
					}
				}
			}
		}

		self.add_usage_type_candidates(cx, ssa_var, bounds, &mut candidate_types);

		let size = candidate_types.len() as i32;
		if size == 0 {
			let var_info = self.state.get_var_info_mut(cx, ssa_var);
			var_info.set_type_resolved(true);
			var_info.set_current_type(arg_type::UNKNOWN.clone());
			var_info.set_candidate_types(JList::empty_list());
		} else if size == 1 {
			let first: ArgType = candidate_types.iter().next().expect("NoSuchElementException").clone();
			let var_info = self.state.get_var_info_mut(cx, ssa_var);
			var_info.set_type_resolved(true);
			var_info.set_current_type(first);
			var_info.set_candidate_types(JList::empty_list());
		} else {
			{
				let var_info = self.state.get_var_info_mut(cx, ssa_var);
				var_info.set_type_resolved(false);
				var_info.set_current_type(arg_type::UNKNOWN.clone());
			}
			let mut types: Vec<ArgType> = candidate_types.into_iter().collect();
			// JAVA: types.sort(typeCompare.getReversedComparator()) — Java TimSort (comparator is not a total order)
			let tc_handle = cx.root.get_type_update().get_type_compare();
			{
				let tc = tc_handle.get();
				let cmp = tc.get_reversed_comparator();
				jadx_java::java::tim_sort::sort_by(&mut types, |a, b| cmp(&*cx.root, a, b).cmp(&0));
			}
			// JAVA: Collections.unmodifiableList(types)
			self.state.get_var_info_mut(cx, ssa_var).set_candidate_types(JList::unmodifiable(types));
		}
	}

	fn add_usage_type_candidates(
		&self,
		cx: &mut Ctx<'_>,
		ssa_var: SsaVarId,
		bounds: &LinkedHashSet<TypeBoundKey>,
		candidate_types: &mut LinkedHashSet<ArgType>,
	) {
		let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, ssa_var).iter().copied().collect();
		for &use_arg in use_list.iter() {
			let parent_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, use_arg);
			if let Some(parent_insn) = parent_insn {
				let insn_type: InsnType = InsnNode::get_type(cx, parent_insn);
				if insn_type == InsnType::APUT {
					let aput_type: ArgType =
						InsnArg::get_type(cx, InsnNode::get_arg(cx, parent_insn, 2)).expect("NPE: InsnArg.getType()");
					if aput_type.is_type_known() {
						self.add_candidate_type(cx, bounds, candidate_types, arg_type::array_arg_type(&aput_type));
					}
				}
			}
		}
	}

	fn add_candidate_types<'a>(
		&self,
		cx: &mut Ctx<'_>,
		bounds: &LinkedHashSet<TypeBoundKey>,
		collected_types: &mut LinkedHashSet<ArgType>,
		candidate_types: impl IntoIterator<Item = &'a ArgType>,
	) {
		// PERF: one `TypeUpdate` handle for the whole loop (clones share the same Java object).
		let type_update = cx.root.get_type_update().clone();
		for candidate_type in candidate_types {
			if Self::add_candidate_type_with(cx, &type_update, bounds, collected_types, candidate_type) {
				return;
			}
		}
	}

	/// `addCandidateType` with the root `TypeUpdate` handle already taken; the candidate is only
	/// cloned when it is collected.
	fn add_candidate_type_with(
		cx: &mut Ctx<'_>,
		type_update: &TypeUpdate,
		bounds: &LinkedHashSet<TypeBoundKey>,
		collected_types: &mut LinkedHashSet<ArgType>,
		candidate_type: &ArgType,
	) -> bool {
		if candidate_type.is_type_known() && type_update.in_bounds_set_arg_type(cx, bounds, candidate_type) {
			collected_types.insert(candidate_type.clone());
			if collected_types.len() as i32 > CANDIDATES_COUNT_LIMIT {
				return true;
			}
		}
		false
	}

	fn add_candidate_type(
		&self,
		cx: &mut Ctx<'_>,
		bounds: &LinkedHashSet<TypeBoundKey>,
		collected_types: &mut LinkedHashSet<ArgType>,
		candidate_type: ArgType,
	) -> bool {
		if candidate_type.is_type_known()
			&& {
				// `TypeUpdate` clones share the same Java object.
				let type_update = cx.root.get_type_update().clone();
				type_update.in_bounds_set_arg_type(cx, bounds, &candidate_type)
			}
		{
			collected_types.insert(candidate_type);
			if collected_types.len() as i32 > CANDIDATES_COUNT_LIMIT {
				return true;
			}
		}
		false
	}

	fn get_wider_types(&self, cx: &Ctx<'_>, type_: &ArgType) -> Vec<ArgType> {
		if type_.is_type_known() {
			if type_.is_object() {
				let clsp = cx.root.get_clsp();
				let ancestors = clsp.get_super_types(&*cx.root, type_.get_object_ref());
				return ancestors.iter().map(|s| arg_type::object(s)).collect();
			}
		} else {
			return self.expand_unknown_type(type_);
		}
		// JAVA: Collections.emptyList()
		Vec::new()
	}

	fn get_narrow_types(&self, cx: &Ctx<'_>, type_: &ArgType) -> NarrowTypes {
		if type_.is_type_known() {
			if type_.is_object() {
				if *type_ == *arg_type::OBJECT {
					// a lot of objects to return
					return NarrowTypes::List(vec![arg_type::OBJECT.clone()]);
				}
				// JAVA: clsp.getImplementations(type.getObject()).stream().map(ArgType::object)
				// .collect(Collectors.toList()); mapped lazily by the caller (see NarrowTypes).
				return NarrowTypes::Implementations(cx.root.get_clsp().get_implementation_nodes(type_.get_object_ref()));
			}
		} else {
			return NarrowTypes::List(self.expand_unknown_type(type_));
		}
		// JAVA: Collections.emptyList()
		NarrowTypes::List(Vec::new())
	}

	fn expand_unknown_type(&self, type_: &ArgType) -> Vec<ArgType> {
		let mut list: Vec<ArgType> = Vec::new();
		for &possible_type in type_.get_possible_types() {
			let possible_type: PrimitiveType = possible_type;
			list.push(arg_type::convert_from_primitive_type(possible_type));
		}
		list
	}

	fn collect_constraints(&mut self, cx: &Ctx<'_>, var: SsaVarId) {
		if self.state.get_var_info(cx, var).is_type_resolved() {
			// JAVA: Collections.emptyList()
			self.state.get_var_info_mut(cx, var).set_constraints(JList::empty_list());
			return;
		}
		// JAVA: new ArrayList<>()
		self.state.get_var_info_mut(cx, var).set_constraints(JList::new());
		let assign_constraint = self.make_constraint(cx, SSAVar::get_assign(cx, var));
		self.add_constraint(cx, var, assign_constraint);
		let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, var).to_vec();
		for reg_arg in use_list {
			let constraint = self.make_constraint(cx, reg_arg);
			self.add_constraint(cx, var, constraint);
		}
	}

	fn add_constraint(&mut self, cx: &Ctx<'_>, var_info: SsaVarId, constraint: Option<Shared<dyn ITypeConstraint>>) {
		if let Some(constraint) = constraint {
			self.state.get_var_info_mut(cx, var_info).get_constraints_mut().add(constraint);
		}
	}

	fn make_constraint(&self, cx: &Ctx<'_>, arg: ArgId) -> Option<Shared<dyn ITypeConstraint>> {
		let insn: Option<InsnId> = InsnArg::get_parent_insn(cx, arg);
		let insn = match insn {
			Some(insn) if !RegisterArg::is_type_immutable(cx, arg) => insn,
			_ => return None,
		};
		match InsnNode::get_type(cx, insn) {
			InsnType::MOVE => self.make_move_constraint(cx, insn, arg),

			InsnType::PHI => Some(self.make_phi_constraint(cx, insn, arg)),

			_ => None,
		}
	}

	fn make_move_constraint(&self, cx: &Ctx<'_>, insn: InsnId, arg: ArgId) -> Option<Shared<dyn ITypeConstraint>> {
		if !InsnArg::is_register(cx, InsnNode::get_arg(cx, insn, 0)) {
			return None;
		}
		let c = MoveTypeConstraint { base: AbstractTypeConstraint::new(cx, insn, arg), insn };
		Some(Shared::new(c).upcast(|a| a as _))
	}

	fn make_phi_constraint(&self, cx: &Ctx<'_>, insn: InsnId, arg: ArgId) -> Shared<dyn ITypeConstraint> {
		let c = PhiTypeConstraint { base: AbstractTypeConstraint::new(cx, insn, arg), insn };
		Shared::new(c).upcast(|a| a as _)
	}
}

/// Pre-resolved `getArgType(arg)` source used by `TypeSearch::search`.
enum ArgSrc {
	/// Register arg: current type of the var info in this state slot.
	Slot(usize),
	/// Non-register arg: `arg.getType()`.
	Fixed(Option<ArgType>),
}

/// Pre-resolved form of a constraint for the `search` loop.
enum CompiledConstraint {
	Move { res: ArgSrc, arg: ArgSrc },
	Phi { res: ArgSrc, args: Vec<ArgSrc> },
	Generic(Shared<dyn ITypeConstraint>),
}

/// `Shared::downcast` never calls its accessor (it checks the recorded concrete type).
fn no_as_any<'a>(_: &'a (dyn ITypeConstraint + 'static)) -> &'a (dyn std::any::Any + 'static) {
	unreachable!()
}

/// Element of `TypeInfo.bounds` (`LinkedHashSet<TypeBoundKey>`) as the Java `ITypeBound` object.
fn type_bound_of(key: &TypeBoundKey) -> Shared<dyn ITypeBound> {
	key.bound().clone()
}

/// Java anonymous `new AbstractTypeConstraint(insn, arg) { ... }` in `makeMoveConstraint`.
struct MoveTypeConstraint {
	base: AbstractTypeConstraint,
	/// JAVA: inherited `AbstractTypeConstraint.insn` (same object as the captured parameter).
	insn: InsnId,
}

impl ITypeConstraint for MoveTypeConstraint {
	fn get_related_vars(&self) -> &[SsaVarId] {
		self.base.get_related_vars()
	}

	fn check(&self, cx: &Ctx<'_>, state: &TypeSearchState) -> bool {
		let insn = self.insn;
		let res_type: ArgType = state
			.get_arg_type(cx, InsnNode::get_result(cx, insn).expect("NPE: InsnNode.getResult()"))
			.expect("NPE: TypeSearchState.getArgType()");
		let arg_type: ArgType =
			state.get_arg_type(cx, InsnNode::get_arg(cx, insn, 0)).expect("NPE: TypeSearchState.getArgType()");
		// JAVA: typeCompare captured from the enclosing TypeSearch (= root TypeUpdate's TypeCompare)
		let tc_handle = cx.root.get_type_update().get_type_compare();
		let res: TypeCompareEnum = tc_handle.get_ref().compare_types_arg_type_arg_type(&*cx.root, &res_type, &arg_type);
		res.is_equal() || res.is_wider()
	}
}

impl JavaToString for MoveTypeConstraint {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.base.to_jstring(cx)
	}
}

/// Java anonymous `new AbstractTypeConstraint(insn, arg) { ... }` in `makePhiConstraint`.
struct PhiTypeConstraint {
	base: AbstractTypeConstraint,
	/// JAVA: inherited `AbstractTypeConstraint.insn` (same object as the captured parameter).
	insn: InsnId,
}

impl ITypeConstraint for PhiTypeConstraint {
	fn get_related_vars(&self) -> &[SsaVarId] {
		self.base.get_related_vars()
	}

	fn check(&self, cx: &Ctx<'_>, state: &TypeSearchState) -> bool {
		let insn = self.insn;
		let res_type: Option<ArgType> =
			state.get_arg_type(cx, InsnNode::get_result(cx, insn).expect("NPE: InsnNode.getResult()"));
		for &insn_arg in InsnNode::get_arguments(cx, insn).iter() {
			let arg_type: ArgType = state.get_arg_type(cx, insn_arg).expect("NPE: ArgType.equals on null");
			// JAVA: argType.equals(resType) — false when resType is null
			if !arg_type.java_equals(res_type.as_ref()) {
				return false;
			}
		}
		true
	}
}

impl JavaToString for PhiTypeConstraint {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.base.to_jstring(cx)
	}
}
