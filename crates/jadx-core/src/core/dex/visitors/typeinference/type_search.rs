// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeSearch.java

use std::sync::Arc;

use crate::core::clsp::clsp_graph::ClspNode;
use crate::core::dex::nodes::root_node::RootNode;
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
use crate::core::dex::visitors::typeinference::type_update::{HoistedBound, TypeUpdate};
use crate::core::dex::visitors::typeinference::type_update_result::TypeUpdateResult;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{ArgId, InsnId, MethodId, Shared, SsaVarId};
use crate::core::dex::visitors::typeinference::type_info::TypeBounds;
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
enum NarrowTypes<'a> {
	List(Vec<ArgType>),
	/// `getImplementations(clsName)` of this class name; the set itself is built (or, when the
	/// bounds allow it, skipped) by `add_implementation_candidates` (PORTING.md 31 b) C2(a)).
	Implementations(&'a JStr),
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
		// PORTING.md 31 b) C10: Java iterates the live `mth.getSVars()` list; neither loop adds or
		// removes SSA variables (they only write this search's state), so it is walked by index
		// instead of being copied twice.
		let mut i = 0usize;
		while let Some(&v) = MethodNode::get_s_vars(cx, self.mth).get(i) {
			self.fill_type_candidates(cx, v);
			i += 1;
		}
		let mut i = 0usize;
		while let Some(&v) = MethodNode::get_s_vars(cx, self.mth).get(i) {
			self.collect_constraints(cx, v);
			i += 1;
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
		// PORTING.md 31 b) C10: the live set's bound objects, in its iteration order (getType()
		// below needs `&mut Ctx`); a handle list instead of a clone of the whole `TypeBounds` set.
		let bound_handles: Vec<Shared<dyn ITypeBound>> =
			SSAVar::get_type_info(cx, ssa_var).get_bounds().iter().map(type_bound_of).collect();
		// PORTING.md 31 b) C2(b): Java calls `bound.getType()` again for every candidate in
		// `inBounds`; the value is a loop invariant of this call (see `TypeUpdate::in_bounds_hoisted`),
		// so the types computed by this loop are kept for the candidate checks below. A local of
		// this call, dropped when it returns.
		let mut bounds: Vec<HoistedBound> = Vec::with_capacity(bound_handles.len());
		for bound_handle in bound_handles.iter() {
			let bound = bound_handle.get();
			let bound_enum = bound.get_bound();
			let bound_type: ArgType = bound.get_type_cx(cx).expect("NPE: ITypeBound.getType()");
			if bound_enum == BoundEnum::ASSIGN {
				assigns.insert(bound_type.clone());
			} else {
				uses.insert(bound_type.clone());
			}
			bounds.push(HoistedBound { bound: bound_enum, type_: bound_type });
		}
		drop(bound_handles);
		let bounds: &[HoistedBound] = &bounds;
		// `TypeUpdate` clones share the same Java object.
		let type_update = cx.root.get_type_update().clone();

		let mut candidate_types: LinkedHashSet<ArgType> = LinkedHashSet::default();
		Self::add_candidate_types(&*cx.root, &type_update, bounds, &mut candidate_types, assigns.iter());
		Self::add_candidate_types(&*cx.root, &type_update, bounds, &mut candidate_types, uses.iter());

		for assign_type in assigns.iter() {
			let wider = self.get_wider_types(cx, assign_type);
			Self::add_candidate_types(&*cx.root, &type_update, bounds, &mut candidate_types, wider.iter());
		}
		for use_type in uses.iter() {
			match self.get_narrow_types(use_type) {
				NarrowTypes::List(narrow) => {
					Self::add_candidate_types(&*cx.root, &type_update, bounds, &mut candidate_types, narrow.iter())
				}
				NarrowTypes::Implementations(cls_name) => {
					add_implementation_candidates(&*cx.root, &type_update, bounds, cls_name, &mut candidate_types)
				}
			}
		}

		self.add_usage_type_candidates(cx, ssa_var, &type_update, bounds, &mut candidate_types);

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
		type_update: &TypeUpdate,
		bounds: &[HoistedBound],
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
						Self::add_candidate_type(&*cx.root, type_update, bounds, candidate_types, arg_type::array_arg_type(&aput_type));
					}
				}
			}
		}
	}

	fn add_candidate_types<'a>(
		root: &RootNode,
		type_update: &TypeUpdate,
		bounds: &[HoistedBound],
		collected_types: &mut LinkedHashSet<ArgType>,
		candidate_types: impl IntoIterator<Item = &'a ArgType>,
	) {
		for candidate_type in candidate_types {
			if Self::add_candidate_type_with(root, type_update, bounds, collected_types, candidate_type) {
				return;
			}
		}
	}

	/// `addCandidateType` for a borrowed candidate; the candidate is only cloned when it is
	/// collected. `bounds` carry their types (PORTING.md 31 b) C2(b)).
	fn add_candidate_type_with(
		root: &RootNode,
		type_update: &TypeUpdate,
		bounds: &[HoistedBound],
		collected_types: &mut LinkedHashSet<ArgType>,
		candidate_type: &ArgType,
	) -> bool {
		if candidate_type.is_type_known() && type_update.in_bounds_hoisted(root, bounds, candidate_type) {
			collected_types.insert(candidate_type.clone());
			if collected_types.len() as i32 > CANDIDATES_COUNT_LIMIT {
				return true;
			}
		}
		false
	}

	fn add_candidate_type(
		root: &RootNode,
		type_update: &TypeUpdate,
		bounds: &[HoistedBound],
		collected_types: &mut LinkedHashSet<ArgType>,
		candidate_type: ArgType,
	) -> bool {
		if candidate_type.is_type_known() && type_update.in_bounds_hoisted(root, bounds, &candidate_type) {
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

	fn get_narrow_types<'a>(&self, type_: &'a ArgType) -> NarrowTypes<'a> {
		if type_.is_type_known() {
			if type_.is_object() {
				if *type_ == *arg_type::OBJECT {
					// a lot of objects to return
					return NarrowTypes::List(vec![arg_type::OBJECT.clone()]);
				}
				// JAVA: clsp.getImplementations(type.getObject()).stream().map(ArgType::object)
				// .collect(Collectors.toList()); mapped lazily by the caller (see NarrowTypes).
				return NarrowTypes::Implementations(type_.get_object_ref());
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

/// Element of `TypeInfo.bounds` (`TypeBounds`) as the Java `ITypeBound` object.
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

// ---- PORTING.md 31 b) C2(a): exact candidate prefilter for `getImplementations` candidates ----
//
// For a use type `T` that is a known object type other than `Object`, Java's `getNarrowTypes`
// returns `getImplementations(T.getObject())` mapped through `ArgType.object`, and
// `addCandidateTypes` runs `inBounds` on every element in list order until it collected more than
// `CANDIDATES_COUNT_LIMIT` types. A wildcard use type (`? super T`, `?`, ...) has object name
// `java.lang.Object`, so the list is every class of the app plus the classpath, and nearly all of
// them are rejected.
//
// The prefilter below decides, from each bound's kind and type only, a superset of the
// implementations a bound can accept, and then runs the unchanged per-candidate check on that
// superset only, in the original (class name) order. A skipped candidate is one the original loop
// rejects; it is skipped only when the original check of it could have had no observable effect:
// every candidate is a plain known class (`ClassInfo` types are plain `ObjectType`s), and the
// prefilter is used only when no bound can make `TypeCompare` return `UNKNOWN` (the only log line
// in `checkBound`) for such a candidate. Otherwise (`None`) the original loop runs on every
// implementation. The accepted candidates, their order, the limit and every log line are unchanged.

/// The implementations one bound can accept (a superset); see `plain_class_mask`.
enum PlainMask {
	/// No restriction.
	All,
	/// Rejects every plain known class.
	Nothing,
	/// Accepts at most the class `java.lang.Object`.
	OnlyObject,
	/// Accepts at most the class itself and the classes implementing it (`isImplements(c, b)`).
	SelfAndDesc(ClspNode),
	/// Accepts at most the class itself, `java.lang.Object` and the class's known ancestors.
	SelfObjAnc(ClspNode),
}

/// The implementations to check, by `plain_class_survivors`.
enum Survivors {
	All,
	Nothing,
	/// At most these nodes, ascending.
	Few(Vec<ClspNode>),
	/// At most the nodes of this bitset.
	Mask(Vec<u64>),
}

/// Superset of the plain known classes `C` that `checkBound(C, bound)` accepts, for a bound of
/// kind `bound_enum` with type `bound_type`. `None` when `compareTypes(C, bound_type)` could return
/// `UNKNOWN` (logs a warning) for some `C`, or the kind is not analysed (type variables with
/// bounds, outer generic objects). Derivation (TypeCompare, `C` plain known, `C != bound_type`):
/// - graph-free types (unknown, array, primitive, type variable without bounds): the result
///   depends on `C` only through `C == Object` (`compareWithUnknown`, `compareArrayWithOtherType`,
///   primitive/object conflict, `compareGenericTypeWithObject` with no extend types), so the real
///   `checkBound` is evaluated on `Object` and on one other class;
/// - plain object `B`: `EQUAL` for `C == B`; else `WIDER` for `C == Object`, `NARROW` for
///   `B == Object`, `NARROW` for `isImplements(C, B)`, `WIDER` for `isImplements(B, C)`, `UNKNOWN`
///   only when `B` is unknown, else `CONFLICT`. USE accepts EQUAL/NARROW, ASSIGN accepts EQUAL/WIDER
///   (`NARROW` needs an unknown bound type);
/// - generic object or wildcard `B` with object name `b`: `WIDER_BY_GENERIC` (accepted) for
///   `C.getObject() == b`, otherwise as a plain object type named `b` (`B != Object`).
fn plain_class_mask(
	root: &RootNode,
	type_update: &TypeUpdate,
	bound_enum: BoundEnum,
	bound_type: &ArgType,
	obj_node: Option<ClspNode>,
) -> Option<PlainMask> {
	let graph_free = !bound_type.is_type_known()
		|| bound_type.is_array()
		|| bound_type.is_primitive()
		|| (bound_type.is_generic_type() && bound_type.get_extend_types().is_empty());
	if graph_free {
		let accept_other = type_update.check_bound_enum(root, &arg_type::STRING, bound_enum, bound_type);
		let accept_object = type_update.check_bound_enum(root, &arg_type::OBJECT, bound_enum, bound_type);
		return Some(if accept_other {
			PlainMask::All
		} else if accept_object {
			PlainMask::OnlyObject
		} else {
			PlainMask::Nothing
		});
	}
	if !bound_type.is_object() || bound_type.is_generic_type() || bound_type.get_outer_type().is_some() {
		return None;
	}
	// ObjectType, GenericObject or WildcardType; an unknown class could compare UNKNOWN.
	let node = root.get_clsp().cls_node_of(bound_type.get_object_ref())?;
	let use_bound = bound_enum == BoundEnum::USE;
	if bound_type.is_generic() {
		return Some(if !use_bound {
			PlainMask::SelfObjAnc(node)
		} else if Some(node) == obj_node {
			PlainMask::All
		} else {
			PlainMask::SelfAndDesc(node)
		});
	}
	if *bound_type == *arg_type::OBJECT {
		return Some(if use_bound { PlainMask::All } else { PlainMask::OnlyObject });
	}
	Some(if use_bound { PlainMask::SelfAndDesc(node) } else { PlainMask::SelfObjAnc(node) })
}

/// Intersection of the bounds' `PlainMask`s, `None` when the prefilter cannot be used. Every
/// bound before the first `Nothing` must be analysable: the original loop evaluates the bounds
/// in order up to the first rejecting one.
fn plain_class_survivors(root: &RootNode, type_update: &TypeUpdate, bounds: &[HoistedBound]) -> Option<Survivors> {
	let clsp = root.get_clsp();
	let obj_node = clsp.cls_node_of(arg_type::OBJECT.get_object_ref());
	let mut few: Option<Vec<ClspNode>> = None;
	let mut desc: Vec<ClspNode> = Vec::new();
	for b in bounds {
		let bound_type = &b.type_;
		let set: Vec<ClspNode> = match plain_class_mask(root, type_update, b.bound, bound_type, obj_node)? {
			PlainMask::All => continue,
			PlainMask::Nothing => return Some(Survivors::Nothing),
			PlainMask::SelfAndDesc(n) => {
				desc.push(n);
				continue;
			}
			PlainMask::OnlyObject => obj_node.into_iter().collect(),
			PlainMask::SelfObjAnc(n) => {
				let mut set = clsp.ancestor_nodes(n);
				set.push(n);
				set.extend(obj_node);
				set.sort_unstable_by_key(|n| n.index());
				set.dedup();
				set
			}
		};
		few = Some(match few {
			None => set,
			Some(prev) => prev.into_iter().filter(|n| set.contains(n)).collect(),
		});
	}
	if let Some(few) = few {
		return Some(Survivors::Few(few));
	}
	if desc.is_empty() {
		return Some(Survivors::All);
	}
	let mut mask: Vec<u64> = vec![!0u64; clsp.node_count().div_ceil(64)];
	for n in desc {
		let mut bits = clsp.descendant_bits(n);
		let i = n.index() as usize;
		bits[i >> 6] |= 1u64 << (i & 63);
		for (m, b) in mask.iter_mut().zip(bits.iter()) {
			*m &= *b;
		}
	}
	Some(Survivors::Mask(mask))
}

/// `addCandidateTypes(bounds, collectedTypes, getNarrowTypes(useType))` for a use type whose
/// narrow types are `getImplementations(cls_name)` (PORTING.md 31 b) C2(a), see above).
fn add_implementation_candidates(
	root: &RootNode,
	type_update: &TypeUpdate,
	bounds: &[HoistedBound],
	cls_name: &JStr,
	collected_types: &mut LinkedHashSet<ArgType>,
) {
	let clsp = root.get_clsp();
	match plain_class_survivors(root, type_update, bounds) {
		None | Some(Survivors::All) => {
			let narrow = clsp.get_implementation_nodes(cls_name);
			for node in narrow.nodes() {
				let candidate_type: ArgType = clsp.get_node_type(root, node);
				if TypeSearch::add_candidate_type_with(root, type_update, bounds, collected_types, &candidate_type) {
					break;
				}
			}
		}
		Some(Survivors::Nothing) => {}
		Some(Survivors::Few(nodes)) => {
			for node in nodes {
				if !clsp.implementations_contain(cls_name, node) {
					continue;
				}
				let candidate_type: ArgType = clsp.get_node_type(root, node);
				if TypeSearch::add_candidate_type_with(root, type_update, bounds, collected_types, &candidate_type) {
					break;
				}
			}
		}
		Some(Survivors::Mask(mask)) => {
			let narrow = clsp.get_implementation_nodes(cls_name);
			for node in narrow.nodes_masked(&mask) {
				let candidate_type: ArgType = clsp.get_node_type(root, node);
				if TypeSearch::add_candidate_type_with(root, type_update, bounds, collected_types, &candidate_type) {
					break;
				}
			}
		}
	}
}

#[cfg(test)]
mod c2_tests {
	//! PORTING.md 31 b) C2(a): the prefiltered `getImplementations` candidates equal the
	//! brute-force loop, over the android classpath graph (classes, interfaces, `Object`) with
	//! plain, generic, wildcard, type-variable, array, primitive, unknown and unknown-class bounds.
	use super::*;
	use crate::api::jadx_args::JadxArgs;
	use crate::core::dex::instructions::args::arg_type::WildcardBound;

	fn obj(name: &str) -> ArgType {
		arg_type::object(&JStr::from(name))
	}

	fn pool() -> Vec<ArgType> {
		let t = arg_type::generic_type_string(&JStr::from("T"));
		vec![
			arg_type::OBJECT.clone(),
			arg_type::STRING.clone(),
			obj("java.lang.Number"),
			obj("java.lang.Integer"),
			obj("java.io.Serializable"),
			obj("java.lang.Comparable"),
			obj("java.util.Collection"),
			obj("java.util.ArrayList"),
			obj("java.util.AbstractList"),
			obj("a.b.Missing"),
			arg_type::generic_arg_type_arg_type_varargs(&obj("java.util.List"), &[arg_type::STRING.clone()]),
			arg_type::generic_arg_type_arg_type_varargs(&obj("java.util.ArrayList"), &[t.clone()]),
			arg_type::generic_arg_type_arg_type_varargs(&obj("a.b.Missing"), &[arg_type::STRING.clone()]),
			t.clone(),
			arg_type::generic_type_string_arg_type(&JStr::from("N"), &obj("java.lang.Number")),
			arg_type::wildcard(),
			arg_type::wildcard_arg_type_wildcard_bound(&t, WildcardBound::SUPER),
			arg_type::wildcard_arg_type_wildcard_bound(&obj("java.lang.Number"), WildcardBound::EXTENDS),
			arg_type::wildcard_arg_type_wildcard_bound(&arg_type::STRING, WildcardBound::SUPER),
			arg_type::array_arg_type(&arg_type::STRING),
			arg_type::array_arg_type(&arg_type::INT),
			arg_type::UNKNOWN_ARRAY.clone(),
			arg_type::INT.clone(),
			arg_type::BOOLEAN.clone(),
			arg_type::UNKNOWN.clone(),
			arg_type::UNKNOWN_OBJECT.clone(),
			arg_type::NARROW.clone(),
		]
	}

	/// The loop before C2(a): every implementation, in order, through the per-candidate check.
	fn brute(root: &RootNode, tu: &TypeUpdate, bounds: &[HoistedBound], cls: &JStr, out: &mut LinkedHashSet<ArgType>) {
		let clsp = root.get_clsp();
		for node in clsp.get_implementation_nodes(cls).nodes() {
			let c = clsp.get_node_type(root, node);
			if TypeSearch::add_candidate_type_with(root, tu, bounds, out, &c) {
				break;
			}
		}
	}

	/// When the prefilter is used, the original loop logs nothing: no evaluated bound compares
	/// `UNKNOWN` with any implementation.
	fn assert_no_unknown(root: &RootNode, tu: &TypeUpdate, bounds: &[HoistedBound], cls: &JStr) {
		let clsp = root.get_clsp();
		let tc = tu.get_type_compare();
		let tc = tc.get_ref();
		for node in clsp.get_implementation_nodes(cls).nodes() {
			let c = clsp.get_node_type(root, node);
			for b in bounds {
				let t = &b.type_;
				let r = tc.compare_types_arg_type_arg_type(root, &c, t);
				assert_ne!(r, TypeCompareEnum::UNKNOWN, "{} vs {}", c, t);
				if !tu.check_bound_enum(root, &c, b.bound, t) {
					break;
				}
			}
		}
	}

	fn check(root: &RootNode, tu: &TypeUpdate, combo: &[(BoundEnum, ArgType)], cls: &JStr, prefill: usize, used: &mut usize) {
		let bounds: Vec<HoistedBound> =
			combo.iter().map(|(e, t)| HoistedBound { bound: *e, type_: t.clone() }).collect();
		let mut start: LinkedHashSet<ArgType> = LinkedHashSet::default();
		for i in 0..prefill {
			start.insert(obj(&format!("x.Prefill{i}")));
		}
		let mut expected = start.clone();
		brute(root, tu, &bounds, cls, &mut expected);
		let mut actual = start;
		add_implementation_candidates(root, tu, &bounds, cls, &mut actual);
		let e: Vec<&ArgType> = expected.iter().collect();
		let a: Vec<&ArgType> = actual.iter().collect();
		assert_eq!(e, a, "use {} bounds {:?}", cls, combo.iter().map(|(b, t)| format!("{:?} {}", b, t)).collect::<Vec<_>>());
		match plain_class_survivors(root, tu, &bounds) {
			None | Some(Survivors::All) => {}
			Some(_) => {
				*used += 1;
				assert_no_unknown(root, tu, &bounds, cls);
			}
		}
	}

	#[test]
	#[allow(deprecated)]
	fn c2_prefilter_same_candidates_as_brute_force() {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		root.load_classes(&[]);
		root.init_class_path();
		let root = root;
		let tu = root.get_type_update().clone();
		let pool = pool();
		let mut options: Vec<(BoundEnum, ArgType)> = Vec::new();
		for t in &pool {
			options.push((BoundEnum::ASSIGN, t.clone()));
			options.push((BoundEnum::USE, t.clone()));
		}
		let small: Vec<JStr> =
			["java.util.Collection", "java.lang.Number", "java.util.AbstractList", "a.b.Missing"].map(JStr::from).to_vec();
		let large: Vec<JStr> = ["java.lang.Object", "java.io.Serializable"].map(JStr::from).to_vec();
		let mut used = 0usize;
		for cls in small.iter() {
			for a in &options {
				check(&root, &tu, &[a.clone()], cls, 0, &mut used);
				for b in &options {
					check(&root, &tu, &[a.clone(), b.clone()], cls, 0, &mut used);
				}
			}
		}
		// whole-graph use types: singles, pairs with a few second bounds, sampled triples, prefilled
		let seconds: Vec<usize> = vec![1, 3, 9, 20, 27, 31, 33, 37, 41, 51];
		let mut rng: u64 = 0x2545_f491_4f6c_dd1d;
		let mut next = |n: usize| {
			rng ^= rng << 13;
			rng ^= rng >> 7;
			rng ^= rng << 17;
			(rng % n as u64) as usize
		};
		for cls in large.iter() {
			for a in &options {
				check(&root, &tu, &[a.clone()], cls, 0, &mut used);
				check(&root, &tu, &[a.clone()], cls, 7, &mut used);
				for &s in &seconds {
					check(&root, &tu, &[a.clone(), options[s % options.len()].clone()], cls, 0, &mut used);
					check(&root, &tu, &[options[s % options.len()].clone(), a.clone()], cls, 0, &mut used);
				}
			}
			for _ in 0..150 {
				let combo = [options[next(options.len())].clone(), options[next(options.len())].clone(), options[next(options.len())].clone()];
				check(&root, &tu, &combo, cls, next(12), &mut used);
			}
		}
		assert!(used > 1000, "prefilter used {used} times");
	}

	/// `implementations_contain` is membership in `getImplementations` for every node.
	#[test]
	#[allow(deprecated)]
	fn c2_implementations_contain_matches_set() {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		root.load_classes(&[]);
		root.init_class_path();
		let clsp = root.get_clsp();
		for cls in ["java.lang.Object", "java.util.Collection", "java.lang.Number", "java.lang.Comparable", "a.b.Missing"] {
			let cls = JStr::from(cls);
			let set: Vec<u32> = clsp.get_implementation_nodes(&cls).nodes().map(|n| n.index()).collect();
			// every node: `Object`'s implementations plus `Object` itself
			let all: Vec<ClspNode> = clsp
				.get_implementation_nodes(&JStr::from("java.lang.Object"))
				.nodes()
				.chain(clsp.cls_node_of(&JStr::from("java.lang.Object")))
				.collect();
			assert_eq!(all.len(), clsp.node_count());
			let mut found = 0;
			for n in all {
				let inside = clsp.implementations_contain(&cls, n);
				assert_eq!(inside, set.binary_search(&n.index()).is_ok(), "{} {}", cls, n.index());
				found += inside as usize;
			}
			assert_eq!(found, set.len());
		}
	}
	/// PORTING.md 31 c (review of 31 b C2(a)): the same equivalence on a graph with app classes,
	/// including classes whose superclass or interface is not in the graph (`MISSING` parent edges:
	/// the `MISSING` filter in `ancestor_nodes`, `descendant_bits` / `implementations_contain` over
	/// chains through a missing class) and an app class implementing a classpath interface.
	#[test]
	#[allow(deprecated)]
	fn c2_prefilter_same_candidates_with_app_and_missing_parents() {
		use crate::core::dex::nodes::class_node::add_synthetic_class_root_node_string_int;
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		root.load_classes(&[]);
		// (name, superclass, interfaces)
		let app: [(&str, &str, &[&str]); 7] = [
			("app.A", "a.b.MissingBase", &["java.io.Serializable"]),
			("app.B", "app.A", &[]),
			("app.C", "java.util.ArrayList", &["app.MissingIface"]),
			("app.D", "java.lang.Object", &["java.lang.Comparable"]),
			("app.E", "a.b.MissingBase", &[]),
			("app.F", "app.E", &["app.MissingIface", "java.lang.Runnable"]),
			("app.G", "java.lang.Number", &[]),
		];
		for (name, sup, ifaces) in app {
			let c = add_synthetic_class_root_node_string_int(&mut root, &JStr::from(name), 0);
			root.arenas.classes[c].super_class = Some(obj(sup));
			let mut l = JList::new();
			for i in ifaces {
				l.add(obj(i));
			}
			root.arenas.classes[c].interfaces = Some(l);
		}
		root.init_class_path();
		let root = root;
		let tu = root.get_type_update().clone();
		let mut pool = pool();
		pool.extend([
			obj("app.A"),
			obj("app.B"),
			obj("app.C"),
			obj("app.E"),
			obj("a.b.MissingBase"),
			obj("app.MissingIface"),
			arg_type::generic_arg_type_arg_type_varargs(&obj("app.A"), &[arg_type::STRING.clone()]),
			arg_type::wildcard_arg_type_wildcard_bound(&obj("app.A"), WildcardBound::SUPER),
		]);
		let mut options: Vec<(BoundEnum, ArgType)> = Vec::new();
		for t in &pool {
			options.push((BoundEnum::ASSIGN, t.clone()));
			options.push((BoundEnum::USE, t.clone()));
		}
		let mut used = 0usize;
		for cls in ["a.b.MissingBase", "app.MissingIface", "app.A", "app.E", "java.util.AbstractList", "java.lang.Number"] {
			let cls = JStr::from(cls);
			for a in &options {
				check(&root, &tu, &[a.clone()], &cls, 0, &mut used);
				for b in &options {
					check(&root, &tu, &[a.clone(), b.clone()], &cls, 0, &mut used);
				}
			}
		}
		let mut rng: u64 = 0x9e37_79b9_7f4a_7c15;
		let mut next = |n: usize| {
			rng ^= rng << 13;
			rng ^= rng >> 7;
			rng ^= rng << 17;
			(rng % n as u64) as usize
		};
		for cls in ["java.lang.Object", "java.io.Serializable"] {
			let cls = JStr::from(cls);
			for a in &options {
				check(&root, &tu, &[a.clone()], &cls, 0, &mut used);
				check(&root, &tu, &[a.clone()], &cls, 5, &mut used);
			}
			for _ in 0..120 {
				let combo = [options[next(options.len())].clone(), options[next(options.len())].clone()];
				check(&root, &tu, &combo, &cls, next(12), &mut used);
			}
		}
		assert!(used > 1000, "prefilter used {used} times");
		// the app chains through the missing parent are in the graph
		let clsp = root.get_clsp();
		for (cls, member) in [("a.b.MissingBase", "app.B"), ("app.MissingIface", "app.F"), ("java.io.Serializable", "app.B")] {
			let n = clsp.cls_node_of(&JStr::from(member)).unwrap();
			assert!(clsp.implementations_contain(&JStr::from(cls), n), "{member} implements {cls}");
		}
	}
}
