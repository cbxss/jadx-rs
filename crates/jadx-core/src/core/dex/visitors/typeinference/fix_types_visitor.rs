// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/FixTypesVisitor.java

use crate::core::consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::phi_list_attr::PhiListAttr;
use crate::core::dex::instructions::arith_node::ArithNode;
use crate::core::dex::instructions::arith_op::ArithOp;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg::{self, InsnArg};
use crate::core::dex::instructions::args::literal_arg::LiteralArg;
use crate::core::dex::instructions::args::primitive_type::PrimitiveType;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::phi_insn::PhiInsn;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_method_details::{self, MethodDetails};
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::nodes::utils::type_utils::TypeUtils;
use crate::core::dex::visitors::abstract_visitor;
use crate::core::dex::visitors::blocks::block_splitter;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::init_code_variables;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::dex::visitors::mod_visitor;
use crate::core::dex::visitors::typeinference::bound_enum::BoundEnum;
use crate::core::dex::visitors::typeinference::i_type_bound::TypeBoundKey;
use crate::core::dex::visitors::typeinference::type_bound_check_cast_assign::TypeBoundCheckCastAssign;
use crate::core::dex::visitors::typeinference::type_compare_enum::TypeCompareEnum;
use crate::core::dex::visitors::typeinference::type_inference_visitor::TypeInferenceVisitor;
use crate::core::dex::visitors::typeinference::type_search::TypeSearch;
use crate::core::dex::visitors::typeinference::type_update::TypeUpdate;
use crate::core::dex::visitors::typeinference::type_update_result::TypeUpdateResult;
use crate::core::utils::block_utils;
use crate::core::utils::exceptions::jadx_overflow_exception::JADX_OVERFLOW_EXCEPTION;
use crate::core::utils::insn_list;
use crate::core::utils::insn_utils;
use crate::core::utils::utils::{get_stack_trace_throwable, list_to_string_iterable_function};
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, ClassId, InsnId, MethodId, Shared, SsaVarId};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::list::ArrayListItr;
use crate::java::util::LinkedHashSet;
use crate::java::{JResult, JStr, JStrBuilder};

/// Java annotation on the class:
/// `@JadxVisitor(name = "Fix Types Visitor", desc = "Try various methods to fix unresolved types",
/// runAfter = { TypeInferenceVisitor.class }, runBefore = { FinishTypeInference.class })`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { TypeInferenceVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor"),
	];
	// JAVA: runBefore = { FinishTypeInference.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.typeinference.FinishTypeInference"),
	];
	JadxVisitor::new(JStr::from("Fix Types Visitor"), JStr::from("Try various methods to fix unresolved types"))
		.with_run_after(RUN_AFTER)
		.with_run_before(RUN_BEFORE)
}

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(FixTypesVisitor.class);
// — logging goes through `tracing`.

/// Java `Function<MethodNode, Boolean>` built from `this::<method>` method references: every
/// resolver is a method of this visitor, so it receives `this` explicitly.
///
/// Deviation from OWNERSHIP.tsv (`Option<Vec<Box<dyn Fn/*Function<MethodId, bool>*/>>>`): a boxed
/// closure capturing `this` would make the visitor self-referential, and the resolvers also need
/// `&mut Ctx`. Every element is a bound `this::` method reference with no other captured state, so
/// a plain fn pointer taking the receiver and `cx` explicitly is equivalent. (Needs an
/// overrides.tsv row; not editable from this file.)
type Resolver = fn(&FixTypesVisitor, &mut Ctx<'_>, MethodId) -> bool;

/// Java `public final class FixTypesVisitor extends AbstractVisitor`.
///
/// TYPES.tsv scope `value`, identity equality (no `PartialEq`).
pub struct FixTypesVisitor {
	/// Java `private final TypeInferenceVisitor typeInference = new TypeInferenceVisitor();`
	type_inference: TypeInferenceVisitor,
	/// Java `private TypeUpdate typeUpdate;` (null until `init`). `TypeUpdate` clones share the
	/// same Java object (see `type_update.rs`).
	type_update: Option<TypeUpdate>,
	/// Java `private List<Function<MethodNode, Boolean>> resolvers;` (null until `init`).
	resolvers: Option<Vec<Resolver>>,
}

crate::java_object!(FixTypesVisitor, "jadx.core.dex.visitors.typeinference.FixTypesVisitor");

// ---- TypeInfo.bounds element access (`ITypeBound` objects stored as `TypeBoundKey`) ----

/// Java `bound.getType()` on an element of `TypeInfo.bounds` (`ITypeBound` dynamic dispatch; the
/// dynamic bounds read IR, so it takes `cx`). `None` is Java's null type.
fn bound_get_type(cx: &mut Ctx<'_>, bound: &TypeBoundKey) -> Option<ArgType> {
	bound.bound().get_ref().get_type_cx(cx)
}

/// Java `bound.getBound()` on an element of `TypeInfo.bounds`.
fn bound_get_bound(bound: &TypeBoundKey) -> BoundEnum {
	bound.bound().get_ref().get_bound()
}

/// Java `bound instanceof TypeBoundCheckCastAssign` + `(TypeBoundCheckCastAssign) bound` on an
/// element of `TypeInfo.bounds`: the same object, or `None` for other bound classes.
fn bound_as_check_cast(bound: &TypeBoundKey) -> Option<Shared<TypeBoundCheckCastAssign>> {
	bound.as_check_cast()
}


impl FixTypesVisitor {
	/// Implicit default constructor (`typeInference` initialized, other fields null).
	pub fn new() -> FixTypesVisitor {
		FixTypesVisitor { type_inference: TypeInferenceVisitor::new(), type_update: None, resolvers: None }
	}

	/// Java field read `typeUpdate` (NPE if `init` was not called).
	fn type_update(&self) -> &TypeUpdate {
		self.type_update.as_ref().expect("NPE: FixTypesVisitor.typeUpdate")
	}

	/// Java `@Override public void init(RootNode root)`.
	pub fn init(&mut self, root: &mut RootNode) {
		self.type_update = Some(root.get_type_update().clone());
		self.type_inference.init(root);
		// JAVA: Arrays.asList(this::applyFieldType, ...) — fixed-size list in this order.
		self.resolvers = Some(vec![
			FixTypesVisitor::apply_field_type as Resolver,
			FixTypesVisitor::try_restore_type_var_casts,
			FixTypesVisitor::try_insert_casts,
			FixTypesVisitor::try_deduce_types,
			FixTypesVisitor::try_split_const_insns,
			FixTypesVisitor::try_to_fix_incompatible_primitives,
			FixTypesVisitor::try_to_force_immutable_types,
			FixTypesVisitor::try_insert_additional_move,
			FixTypesVisitor::run_multi_variable_search,
			FixTypesVisitor::try_remove_generics,
		]);
	}

	/// Java `@Override public void visit(MethodNode mth)` (OVERLOADS.tsv: `visit_method_node`).
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		if MethodNode::is_no_code(&*cx.root, mth) || check_types(cx, mth) {
			return;
		}
		// JAVA: resolvers is never modified after init; fn pointers are copied out.
		let resolvers: Vec<Resolver> = self.resolvers.as_ref().expect("NPE: FixTypesVisitor.resolvers").clone();
		let this: &FixTypesVisitor = self;
		let res = java_try(|| {
			for resolver in resolvers.iter() {
				// Resolvers are method references: their lambda frames are hidden in Java traces.
				let resolved = {
					jadx_java::jframe!("jadx.core.dex.visitors.typeinference.FixTypesVisitor", "visit", "FixTypesVisitor.java", 94; "apply", "checkTypes", "applyFieldType", "tryRestoreTypeVarCasts", "tryInsertCasts", "tryDeduceTypes", "trySplitConstInsns", "tryToFixIncompatiblePrimitives", "tryToForceImmutableTypes", "tryInsertAdditionalMove", "runMultiVariableSearch", "tryRemoveGenerics");
					resolver(this, cx, mth)
				};
				if resolved && check_types(cx, mth) {
					break;
				}
			}
			Ok(())
		});
		match res {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				MethodNode::add_error(cx.root, mth, JStr::from("Types fix failed"), e);
			}
			Err(e) => throw(e),
		}
	}

	fn run_multi_variable_search(&self, cx: &mut Ctx<'_>, mth: MethodId) -> bool {
		let res = java_try(|| {
			let mut type_search = TypeSearch::new(cx, mth);
			if !type_search.run(cx) {
				MethodNode::add_warn_comment_string(cx.root, mth, JStr::from("Multi-variable type inference failed"));
			}
			// JAVA: for-each over mth.getSVars(); the body does not modify the list.
			let s_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
			for var in s_vars {
				if !SSAVar::get_type_info(cx, var).get_type().is_type_known() {
					return Ok(false);
				}
			}
			Ok(true)
		});
		match res {
			Ok(v) => v,
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Multi-variable type inference failed. Error: ");
				msg.append(&get_stack_trace_throwable(&e));
				MethodNode::add_warn_comment_string(cx.root, mth, msg.build());
				false
			}
			Err(e) => throw(e),
		}
	}

	fn set_best_type(&self, cx: &mut Ctx<'_>, mth: MethodId, ssa_var: SsaVarId) -> bool {
		let res = java_try(|| {
			jadx_java::jframe!("jadx.core.dex.visitors.typeinference.FixTypesVisitor", "setBestType", "FixTypesVisitor.java", 136; "calculateFromBounds");
			Ok(self.calculate_from_bounds(cx, mth, ssa_var))
		});
		match res {
			Ok(v) => v,
			Err(e) if e.is_instance_of(&JADX_OVERFLOW_EXCEPTION) => throw(e),
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Failed to calculate best type for var: ");
				msg.append(&SSAVar::to_jstring(cx, ssa_var));
				MethodNode::add_warn_comment_string_throwable(cx.root, mth, msg.build(), e);
				false
			}
			Err(e) => throw(e),
		}
	}

	fn calculate_from_bounds(&self, cx: &mut Ctx<'_>, mth: MethodId, ssa_var: SsaVarId) -> bool {
		// JAVA: TypeInfo typeInfo = ssaVar.getTypeInfo(); Set<ITypeBound> bounds = typeInfo.getBounds();
		// — the live set is re-read from the var at each use.
		let best_type_opt: Option<ArgType> = {
			let bounds = SSAVar::get_type_info(cx, ssa_var).get_bounds().clone();
			self.select_best_type_from_bounds(cx, &bounds)
		};
		let Some(candidate_type) = best_type_opt else {
			if consts::DEBUG_TYPE_INFERENCE {
				// JAVA: LOG.warn("Failed to select best type from bounds, count={} : ", bounds.size());
				// JAVA: for (ITypeBound bound : bounds) { LOG.warn("  {}", bound); }
				unreachable!("DEBUG-only (DEBUG_TYPE_INFERENCE = false): FixTypesVisitor.java:150");
			}
			return false;
		};
		let result: TypeUpdateResult = {
			jadx_java::jframe!("jadx.core.dex.visitors.typeinference.FixTypesVisitor", "calculateFromBounds", "FixTypesVisitor.java", 159; "apply");
			self.type_update().apply_method_node_ssa_var_arg_type(cx, mth, ssa_var, &candidate_type)
		};
		if result == TypeUpdateResult::REJECT {
			if consts::DEBUG_TYPE_INFERENCE {
				// JAVA: if (ssaVar.getTypeInfo().getType().equals(candidateType)) {
				// JAVA:     LOG.info("Same type rejected: {} -> {}, bounds: {}", ssaVar, candidateType, bounds);
				// JAVA: } else if (candidateType.isTypeKnown()) {
				// JAVA:     LOG.debug("Type rejected: {} -> {}, bounds: {}", ssaVar, candidateType, bounds);
				// JAVA: }
				unreachable!("DEBUG-only (DEBUG_TYPE_INFERENCE = false): FixTypesVisitor.java:161");
			}
			return false;
		}
		result == TypeUpdateResult::CHANGED
	}

	/// Java `bounds.stream().map(ITypeBound::getType).filter(Objects::nonNull)
	/// .max(typeUpdate.getTypeCompare().getComparator())`. `Stream.max` reduces with
	/// `BinaryOperator.maxBy`: `compare(a, b) >= 0 ? a : b` (ties keep the earlier element).
	/// The stream is lazy: each bound's `getType` runs between comparisons. No `TypeCompare` guard
	/// is held while `getType` runs (dynamic bounds such as `TypeBoundCheckCastAssign` read the
	/// same `TypeCompare`); the shared guard is taken only for each comparison.
	fn select_best_type_from_bounds(&self, cx: &mut Ctx<'_>, bounds: &LinkedHashSet<TypeBoundKey>) -> Option<ArgType> {
		let type_compare = self.type_update().get_type_compare();
		let mut best: Option<ArgType> = None;
		for bound in bounds.iter() {
			let Some(t) = bound_get_type(cx, bound) else {
				continue;
			};
			best = Some(match best {
				None => t,
				Some(a) => {
					let cmp: i32 = {
						let tc = type_compare.get_ref();
						let comparator = tc.get_comparator();
						comparator(&*cx.root, &a, &t)
					};
					if cmp >= 0 {
						a
					} else {
						t
					}
				}
			});
		}
		best
	}

	fn try_possible_types(&self, cx: &mut Ctx<'_>, mth: MethodId, var: SsaVarId, type_: &ArgType) -> bool {
		let types: Vec<ArgType> = self.make_possible_types_list(cx, type_, Some(var));
		if types.is_empty() {
			return false;
		}
		for candidate_type in types.iter() {
			let result: TypeUpdateResult = {
				jadx_java::jframe!("jadx.core.dex.visitors.typeinference.FixTypesVisitor", "tryPossibleTypes", "FixTypesVisitor.java", 186; "apply");
				self.type_update().apply_method_node_ssa_var_arg_type(cx, mth, var, candidate_type)
			};
			if result == TypeUpdateResult::CHANGED {
				return true;
			}
		}
		false
	}

	fn make_possible_types_list(&self, cx: &mut Ctx<'_>, type_: &ArgType, var: Option<SsaVarId>) -> Vec<ArgType> {
		if type_.is_array() {
			let mut list: Vec<ArgType> = Vec::new();
			let elem = type_.get_array_element().expect("NPE: ArgType.getArrayElement()");
			for arr_elem_type in self.make_possible_types_list(cx, &elem, None) {
				list.push(arg_type::array_arg_type(&arr_elem_type));
			}
			return list;
		}
		if let Some(var) = var {
			let bounds = SSAVar::get_type_info(cx, var).get_bounds().clone();
			for bound in bounds.iter() {
				let bound_type = bound_get_type(cx, bound).expect("NPE: ITypeBound.getType()");
				if bound_type.is_object() || bound_type.is_array() {
					// don't add primitive types
					// JAVA: Collections.emptyList()
					return Vec::new();
				}
			}
		}
		let mut list: Vec<ArgType> = Vec::new();
		for &possible_type in type_.get_possible_types() {
			if possible_type == PrimitiveType::VOID {
				continue;
			}
			list.push(arg_type::convert_from_primitive_type(possible_type));
		}
		list
	}

	fn try_deduce_types(&self, cx: &mut Ctx<'_>, mth: MethodId) -> bool {
		let mut fixed = false;
		// JAVA: for-each over mth.getSVars(); type updates never add or remove SSA vars.
		let s_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
		for ssa_var in s_vars {
			jadx_java::jframe!("jadx.core.dex.visitors.typeinference.FixTypesVisitor", "tryDeduceTypes", "FixTypesVisitor.java", 224; "deduceType");
			if self.deduce_type(cx, mth, ssa_var) {
				fixed = true;
			}
		}
		fixed
	}

	fn deduce_type(&self, cx: &mut Ctx<'_>, mth: MethodId, var: SsaVarId) -> bool {
		if SSAVar::is_type_immutable(cx, var) {
			return false;
		}
		let type_: ArgType = SSAVar::get_type_info(cx, var).get_type().clone();
		if type_.is_type_known() {
			return false;
		}
		// try best type from bounds again
		if {
			jadx_java::jframe!("jadx.core.dex.visitors.typeinference.FixTypesVisitor", "deduceType", "FixTypesVisitor.java", 241; "setBestType");
			self.set_best_type(cx, mth, var)
		} {
			return true;
		}
		// try all possible types (useful for primitives)
		if {
			jadx_java::jframe!("jadx.core.dex.visitors.typeinference.FixTypesVisitor", "deduceType", "FixTypesVisitor.java", 245; "tryPossibleTypes");
			self.try_possible_types(cx, mth, var, &type_)
		} {
			return true;
		}
		// for objects try super types
		if {
			jadx_java::jframe!("jadx.core.dex.visitors.typeinference.FixTypesVisitor", "deduceType", "FixTypesVisitor.java", 249; "tryWiderObjects");
			self.try_wider_objects(cx, mth, var)
		} {
			return true;
		}
		false
	}

	fn try_remove_generics(&self, cx: &mut Ctx<'_>, mth: MethodId) -> bool {
		let mut resolved = true;
		// JAVA: for-each over mth.getSVars(); type updates never add or remove SSA vars.
		let s_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
		for var in s_vars {
			let type_known = SSAVar::get_type_info(cx, var).get_type().is_type_known();
			if !type_known && !SSAVar::is_type_immutable(cx, var) && !self.try_raw_type(cx, mth, var) {
				resolved = false;
			}
		}
		resolved
	}

	fn try_raw_type(&self, cx: &mut Ctx<'_>, mth: MethodId, var: SsaVarId) -> bool {
		let mut obj_types: LinkedHashSet<ArgType> = LinkedHashSet::new();
		let bounds = SSAVar::get_type_info(cx, var).get_bounds().clone();
		for bound in bounds.iter() {
			let bound_type = bound_get_type(cx, bound).expect("NPE: ITypeBound.getType()");
			if bound_type.is_type_known() && bound_type.is_object() {
				obj_types.insert(bound_type);
			}
		}
		if obj_types.is_empty() {
			return false;
		}
		for obj_type in obj_types.iter() {
			if self.check_raw_type(cx, mth, var, obj_type) {
				let mut msg = JStrBuilder::new();
				msg.append_str("Type inference failed for ");
				msg.append(&SSAVar::to_short_string(cx, var));
				msg.append_str(".");
				msg.append_str(" Raw type applied. Possible types: ");
				msg.append(&list_to_string_iterable_function(obj_types.iter(), |t: &ArgType| t.to_jstring()));
				MethodNode::add_debug_comment(cx.root, mth, msg.build());
				return true;
			}
		}
		false
	}

	fn check_raw_type(&self, cx: &mut Ctx<'_>, mth: MethodId, var: SsaVarId, obj_type: &ArgType) -> bool {
		if obj_type.is_object() && obj_type.contains_generic() {
			let raw_type: ArgType = if obj_type.is_generic_type() {
				arg_type::OBJECT.clone()
			} else {
				arg_type::object(&obj_type.get_object())
			};
			let result: TypeUpdateResult = self.type_update().apply_with_wider_allow(cx, mth, var, &raw_type);
			return result == TypeUpdateResult::CHANGED;
		}
		false
	}

	/// Use type for var assigned from field (IGET or SGET).
	/// Insert additional casts at var use places.
	fn apply_field_type(&self, cx: &mut Ctx<'_>, mth: MethodId) -> bool {
		let res = java_try(|| {
			let mut changed = false;
			// will add new SSA vars, can't use for-each loop
			let vars_count = MethodNode::get_s_vars(cx, mth).len();
			for i in 0..vars_count {
				let ssa_var: SsaVarId = MethodNode::get_s_vars(cx, mth)[i];
				jadx_java::jframe!("jadx.core.dex.visitors.typeinference.FixTypesVisitor", "applyFieldType", "FixTypesVisitor.java", 309; "tryFieldTypeWithNewCasts");
				if self.try_field_type_with_new_casts(cx, mth, ssa_var, true) {
					changed = true;
				}
			}
			if !changed {
				return Ok(false);
			}
			// rerun full type inference
			init_code_variables::rerun(cx, mth);
			self.type_inference.init_type_bounds(cx, mth);
			self.type_inference.run_type_propagation(cx, mth);

			// check if changed var types are fixed
			let mut success = true;
			// JAVA: for-each over mth.getSVars(); with insertCasts=false the body only sets types.
			let s_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
			for ssa_var in s_vars {
				if self.try_field_type_with_new_casts(cx, mth, ssa_var, false) {
					success = false;
				}
			}
			if !success {
				self.type_inference.init_type_bounds(cx, mth);
				self.type_inference.run_type_propagation(cx, mth);
				MethodNode::add_warn_comment_string(
					cx.root,
					mth,
					JStr::from("Type inference incomplete: some casts might be missing"),
				);
			}
			Ok(success)
		});
		match res {
			Ok(v) => v,
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				MethodNode::add_warn_comment_string_throwable(
					cx.root,
					mth,
					JStr::from("Type inference fix 'apply assigned field type' failed"),
					e,
				);
				false
			}
			Err(e) => throw(e),
		}
	}

	fn try_field_type_with_new_casts(&self, cx: &mut Ctx<'_>, mth: MethodId, ssa_var: SsaVarId, insert_casts: bool) -> bool {
		let type_: ArgType = SSAVar::get_type_info(cx, ssa_var).get_type().clone();
		if type_.is_type_known() || SSAVar::is_type_immutable(cx, ssa_var) {
			return false;
		}
		let Some(assign_insn) = SSAVar::get_assign_insn(cx, ssa_var) else {
			return false;
		};
		let insn_type: InsnType = InsnNode::get_type(cx, assign_insn);
		if insn_type != InsnType::IGET && insn_type != InsnType::SGET {
			return false;
		}
		let field_type: Option<ArgType> = RegisterArg::get_init_type(
			cx,
			InsnNode::get_result(cx, assign_insn).expect("NPE: InsnNode.getResult()"),
		);
		// field type should be used
		if insert_casts {
			// try to find a use place and insert cast
			let mut inserted = false;
			// JAVA: for-each over ssaVar.getUseList(); inserting a cast for another invoke arg of the
			// same var changes this list (ArrayList.Itr behavior kept).
			let mut it = ArrayListItr::new(SSAVar::get_use_list(cx, ssa_var));
			while it.has_next(SSAVar::get_use_list(cx, ssa_var)) {
				let use_arg: ArgId = it.next(SSAVar::get_use_list(cx, ssa_var));
				jadx_java::jframe!("jadx.core.dex.visitors.typeinference.FixTypesVisitor", "tryFieldTypeWithNewCasts", "FixTypesVisitor.java", 359; "insertExplicitUseCast");
				if self.insert_explicit_use_cast(cx, mth, ssa_var, use_arg, field_type.as_ref()) {
					inserted = true;
				}
			}
			return inserted;
		}
		// force field type, will make type inference incomplete,
		// but it is better that completely unknown type
		// JAVA: ssaVar.setType(fieldType) — Java would store a null type here (the var is not
		// immutable) and fail later; SSAVar::set_type takes a non-null ArgType, so a null init type
		// (assumed impossible for an IGET/SGET result) panics here instead (FixTypesVisitor.java:367).
		SSAVar::set_type(cx, ssa_var, field_type.expect("NPE: field type (IGET/SGET result init type)"));
		true
	}

	fn insert_explicit_use_cast(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		ssa_var: SsaVarId,
		use_arg: ArgId,
		field_type: Option<&ArgType>,
	) -> bool {
		let parent_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, use_arg);
		if !insn_utils::is_insn_type(cx, parent_insn, InsnType::INVOKE) {
			return false;
		}
		// JAVA: InvokeNode invoke = (InvokeNode) parentInsn; — the kind check is in InvokeNode's accessors.
		let invoke: InsnId = parent_insn.expect("NPE: parentInsn");
		let instance_arg: Option<ArgId> = InvokeNode::get_instance_arg(cx, invoke);
		let instance_arg: ArgId = match instance_arg {
			Some(a) if InsnArg::is_same_var_ssa_var(cx, a, Some(ssa_var)) => a,
			_ => return false,
		};
		let details: Option<MethodDetails> = {
			// MethodUtils is stateless (Clone); cloned to release the root borrow before passing &mut cx.
			let method_utils = MethodNode::root(&*cx.root, mth).get_method_utils().clone();
			method_utils.get_method_details_base_invoke_node(cx, invoke)
		};
		let Some(details) = details else {
			return false;
		};
		let mut new_casts: i32 = 0;
		let mut k: i32 = -1;
		// JAVA: for-each over invoke.getArgList(); replaceArg sets elements in place (ArrayList.set
		// does not change modCount); the iterator is kept for Java's behavior.
		let mut it = ArrayListItr::new(InsnNode::get_arg_list(cx, invoke));
		while it.has_next(InsnNode::get_arg_list(cx, invoke)) {
			let inv_arg: ArgId = it.next(InsnNode::get_arg_list(cx, invoke));
			if inv_arg == instance_arg {
				continue;
			}
			k = k.wrapping_add(1);
			if !InsnArg::is_register(cx, inv_arg) {
				continue;
			}
			let details_arg: ArgType = {
				let arg_types: Vec<ArgType> = i_method_details::get_arg_types(&*cx.root, &details);
				match usize::try_from(k).ok().and_then(|i| arg_types.get(i)) {
					Some(t) => t.clone(),
					None => panic!("index out of bounds: the len is {} but the index is {}", arg_types.len(), k),
				}
			};
			// JAVA: invArg.getType() — invArg is a register here (isRegister() above), whose type
			// falls back to UNKNOWN, never null.
			let inv_arg_type: ArgType = InsnArg::get_type(cx, inv_arg).expect("NPE: InsnArg.getType()");
			// JAVA: replaceClassGenerics(fieldType, ..) — genericSourceType/typeWithGeneric are non-null
			// here, so Java dereferences instanceType (getOuterType()) and NPEs on a null fieldType.
			let field_type: &ArgType = field_type.expect("NPE: field type (IGET/SGET result init type)");
			let type_utils: TypeUtils = *MethodNode::root(&*cx.root, mth).get_type_utils();
			let resolved_type: Option<ArgType> = {
				jadx_java::jframe!("jadx.core.dex.visitors.typeinference.FixTypesVisitor", "insertExplicitUseCast", "FixTypesVisitor.java", 397; "root", "getTypeUtils", "replaceClassGenerics");
				type_utils.replace_class_generics_arg_type_arg_type_arg_type(
					&mut *cx.root,
					field_type,
					&inv_arg_type,
					&details_arg,
				)
			};
			if let Some(resolved_type) = resolved_type {
				if inv_arg_type != resolved_type {
					// JAVA: (RegisterArg) invArg — checked by isRegister() above
					let cast_insn: Option<InsnId> = self.insert_use_cast(cx, mth, inv_arg, Some(&resolved_type));
					if let Some(cast_insn) = cast_insn {
						cx.body_mut().insns[cast_insn].add_a_flag(AFlag::EXPLICIT_CAST);
						new_casts = new_casts.wrapping_add(1);
					}
				}
			}
		}
		new_casts > 0
	}

	/// Fix check casts to type var extend type:
	///
	/// `<T extends Comparable> T var = (Comparable) obj; => T var = (T) obj;`
	fn try_restore_type_var_casts(&self, cx: &mut Ctx<'_>, mth: MethodId) -> bool {
		let mut changed: i32 = 0;
		// JAVA: for-each over mth.getSVars(); updating cast indexes never changes the list.
		let mth_s_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
		for var in mth_s_vars {
			changed = changed.wrapping_add(self.restore_type_var_casts(cx, var));
		}
		if changed == 0 {
			return false;
		}
		if consts::DEBUG_TYPE_INFERENCE {
			// JAVA: mth.addDebugComment("Restore " + changed + " type vars casts");
			unreachable!("DEBUG-only (DEBUG_TYPE_INFERENCE = false): FixTypesVisitor.java:423");
		}
		self.type_inference.init_type_bounds(cx, mth);
		self.type_inference.run_type_propagation(cx, mth)
	}

	fn restore_type_var_casts(&self, cx: &mut Ctx<'_>, var: SsaVarId) -> i32 {
		// JAVA: TypeInfo typeInfo = var.getTypeInfo(); Set<ITypeBound> bounds = typeInfo.getBounds();
		// JAVA: ListUtils.anyMatch(bounds, t -> t.getType().isGenericType()) — short-circuits.
		let any_generic = SSAVar::get_type_info(cx, var)
			.get_bounds()
			.clone()
			.iter()
			.any(|b| bound_get_type(cx, b).expect("NPE: ITypeBound.getType()").is_generic_type());
		if !any_generic {
			return 0;
		}
		// JAVA: ListUtils.filter(bounds, TypeBoundCheckCastAssign.class::isInstance), then each
		// element is cast to TypeBoundCheckCastAssign below; both are done here (same objects).
		let casts: Vec<Shared<TypeBoundCheckCastAssign>> =
			SSAVar::get_type_info(cx, var).get_bounds().iter().filter_map(bound_as_check_cast).collect();
		if casts.is_empty() {
			return 0;
		}
		let best_type: ArgType = {
			let bounds = SSAVar::get_type_info(cx, var).get_bounds().clone();
			self.select_best_type_from_bounds(cx, &bounds)
				.unwrap_or_else(|| arg_type::UNKNOWN.clone())
		};
		if !best_type.is_generic_type() {
			return 0;
		}
		let extend_types = best_type.get_extend_types();
		if extend_types.len() != 1 {
			return 0;
		}
		let mut fixed: i32 = 0;
		let extend_type: ArgType = extend_types[0].clone();
		for cast in casts.iter() {
			let cast_type: ArgType = cast.get_ref().get_type_cx(cx);
			let result: TypeCompareEnum = {
				let type_compare = self.type_update().get_type_compare();
				let r = type_compare.get_ref().compare_types_arg_type_arg_type(&*cx.root, &extend_type, &cast_type);
				r
			};
			if result.is_equal() || result == TypeCompareEnum::NARROW_BY_GENERIC {
				let insn: InsnId = cast.get_ref().get_insn();
				IndexInsnNode::update_index(cx, insn, InsnIndex::Type(best_type.clone()));
				fixed = fixed.wrapping_add(1);
			}
		}
		fixed
	}

	fn try_insert_casts(&self, cx: &mut Ctx<'_>, mth: MethodId) -> bool {
		let mut added: i32 = 0;
		let vars_count = MethodNode::get_s_vars(cx, mth).len();
		for i in 0..vars_count {
			let var: SsaVarId = MethodNode::get_s_vars(cx, mth)[i];
			let type_known = SSAVar::get_type_info(cx, var).get_type().is_type_known();
			if !type_known && !SSAVar::is_type_immutable(cx, var) {
				added = added.wrapping_add(self.try_insert_var_cast(cx, mth, var));
			}
		}
		if added != 0 {
			init_code_variables::rerun(cx, mth);
			self.type_inference.init_type_bounds(cx, mth);
			return self.type_inference.run_type_propagation(cx, mth);
		}
		false
	}

	fn try_insert_var_cast(&self, cx: &mut Ctx<'_>, mth: MethodId, var: SsaVarId) -> i32 {
		// JAVA: for-each over var.getTypeInfo().getBounds(); the loop returns on the first matching
		// bound, before any modification. getType() is evaluated lazily, one bound at a time; the
		// bounds set is re-read per step (it is not modified before the loop exits).
		let bounds_count = SSAVar::get_type_info(cx, var).get_bounds().len();
		for idx in 0..bounds_count {
			let bound_type: ArgType = {
				let bound =
					SSAVar::get_type_info(cx, var).get_bounds().iter().nth(idx).expect("bounds unchanged").clone();
				bound_get_type(cx, &bound).expect("NPE: ITypeBound.getType()")
			};
			// JAVA: `&&` chain; the last operand (containsUnknownTypeVar) is evaluated only when the
			// earlier ones hold.
			let matches = bound_type.is_type_known()
				&& bound_type != *SSAVar::get_type_info(cx, var).get_type()
				&& bound_type.contains_type_variable()
				&& {
					let type_utils: TypeUtils = *MethodNode::root(&*cx.root, mth).get_type_utils();
					!type_utils.contains_unknown_type_var(&mut *cx.root, mth, &bound_type)
				};
			if matches {
				let cast_insn: Option<InsnId> = self.insert_assign_cast(cx, mth, var, &bound_type);
				if let Some(cast_insn) = cast_insn {
					cx.body_mut().insns[cast_insn].add_a_flag(AFlag::SOFT_CAST);
					return 1;
				}
				return self.insert_use_casts(cx, mth, var);
			}
		}
		0
	}

	fn insert_use_casts(&self, cx: &mut Ctx<'_>, mth: MethodId, var: SsaVarId) -> i32 {
		let use_list = SSAVar::get_use_list(cx, var);
		if use_list.is_empty() {
			return 0;
		}
		let mut use_casts: i32 = 0;
		// JAVA: new ArrayList<>(useList)
		let use_list_copy: Vec<ArgId> = use_list.to_vec();
		for use_reg in use_list_copy {
			let init_type: Option<ArgType> = RegisterArg::get_init_type(cx, use_reg);
			let cast_insn: Option<InsnId> = self.insert_use_cast(cx, mth, use_reg, init_type.as_ref());
			if let Some(cast_insn) = cast_insn {
				cx.body_mut().insns[cast_insn].add_a_flag(AFlag::SOFT_CAST);
				use_casts = use_casts.wrapping_add(1);
			}
		}
		use_casts
	}

	fn insert_assign_cast(&self, cx: &mut Ctx<'_>, mth: MethodId, var: SsaVarId, cast_type: &ArgType) -> Option<InsnId> {
		let assign_arg: ArgId = SSAVar::get_assign(cx, var);
		let assign_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, assign_arg);
		let assign_insn: InsnId = match assign_insn {
			Some(i) if InsnNode::get_type(cx, i) != InsnType::PHI => i,
			_ => return None,
		};
		let assign_block: BlockId = block_utils::get_block_by_insn_method_node_insn_node(cx, mth, Some(assign_insn))?;
		let new_result: ArgId = RegisterArg::duplicate_with_new_ssa_var(cx, assign_arg, mth);
		InsnNode::set_result(cx, assign_insn, Some(new_result));
		let result_dup: ArgId = RegisterArg::duplicate(cx, assign_arg);
		let arg_dup: ArgId =
			RegisterArg::duplicate(cx, InsnNode::get_result(cx, assign_insn).expect("NPE: InsnNode.getResult()"));
		let cast_insn: InsnId = self.make_cast_insn(cx, result_dup, arg_dup, cast_type);
		if !block_utils::insert_after_insn(cx, assign_block, assign_insn, cast_insn) {
			return None;
		}
		Some(cast_insn)
	}

	/// `cast_type` is Java's nullable `ArgType` (`useReg.getInitType()`); it is only read when the
	/// cast instruction is built.
	fn insert_use_cast(&self, cx: &mut Ctx<'_>, mth: MethodId, use_arg: ArgId, cast_type: Option<&ArgType>) -> Option<InsnId> {
		let use_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, use_arg);
		let use_insn: InsnId = match use_insn {
			Some(i) if InsnNode::get_type(cx, i) != InsnType::PHI => i,
			_ => return None,
		};
		if InsnNode::get_type(cx, use_insn) == InsnType::IF
			&& InsnArg::is_zero_const(cx, InsnNode::get_arg(cx, use_insn, 1))
		{
			// cast isn't needed if compare with null
			return None;
		}
		let use_block: BlockId = block_utils::get_block_by_insn_method_node_insn_node(cx, mth, Some(use_insn))?;
		let result: ArgId = RegisterArg::duplicate_with_new_ssa_var(cx, use_arg, mth);
		let arg: ArgId = RegisterArg::duplicate(cx, use_arg);
		// JAVA: new IndexInsnNode(CHECK_CAST, castType, 1) stores a null index without a check;
		// InsnIndex::Type cannot hold null, so a null cast type panics here instead of later.
		let cast_type: &ArgType = cast_type.expect("NPE: cast type (RegisterArg.getInitType() is null)");
		let cast_insn: InsnId = self.make_cast_insn(cx, result, arg, cast_type);
		let new_arg: ArgId =
			RegisterArg::duplicate(cx, InsnNode::get_result(cx, cast_insn).expect("NPE: InsnNode.getResult()"));
		InsnNode::replace_arg(cx, use_insn, use_arg, new_arg);
		let inserted = block_utils::insert_before_insn(cx, use_block, use_insn, cast_insn);
		if !inserted {
			return None;
		}
		if consts::DEBUG_TYPE_INFERENCE {
			// JAVA: LOG.info("Insert cast for {} before {} in {}", useArg, useInsn, useBlock);
			unreachable!("DEBUG-only (DEBUG_TYPE_INFERENCE = false): FixTypesVisitor.java:556");
		}
		Some(cast_insn)
	}

	fn make_cast_insn(&self, cx: &mut Ctx<'_>, result: ArgId, arg: ArgId, cast_type: &ArgType) -> InsnId {
		let cast_insn: InsnId = IndexInsnNode::new(cx, InsnType::CHECK_CAST, InsnIndex::Type(cast_type.clone()), 1);
		InsnNode::set_result(cx, cast_insn, Some(result));
		InsnNode::add_arg(cx, cast_insn, arg);
		cx.body_mut().insns[cast_insn].add_a_flag(AFlag::SYNTHETIC);
		cast_insn
	}

	fn try_split_const_insns(&self, cx: &mut Ctx<'_>, mth: MethodId) -> bool {
		let mut const_split = false;
		// JAVA: new ArrayList<>(mth.getSVars())
		let s_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
		for var in s_vars {
			if self.check_and_split_const_insn(cx, mth, var) {
				const_split = true;
			}
		}
		if !const_split {
			return false;
		}
		init_code_variables::rerun(cx, mth);
		self.type_inference.init_type_bounds(cx, mth);
		self.type_inference.run_type_propagation(cx, mth)
	}

	fn check_and_split_const_insn(&self, cx: &mut Ctx<'_>, mth: MethodId, var: SsaVarId) -> bool {
		let type_known = SSAVar::get_type_info(cx, var).get_type().is_type_known();
		if type_known || SSAVar::is_type_immutable(cx, var) {
			return false;
		}
		split_by_phi(cx, mth, var) || self.dup_const(cx, mth, var)
	}

	fn dup_const(&self, cx: &mut Ctx<'_>, mth: MethodId, var: SsaVarId) -> bool {
		let assign_insn: Option<InsnId> = RegisterArg::get_assign_insn(cx, SSAVar::get_assign(cx, var));
		if !insn_utils::is_insn_type(cx, assign_insn, InsnType::CONST) {
			return false;
		}
		let assign_insn: InsnId = assign_insn.expect("NPE: assignInsn");
		if SSAVar::get_use_list(cx, var).len() < 2 {
			return false;
		}
		let Some(assign_block) = block_utils::get_block_by_insn_method_node_insn_node(cx, mth, Some(assign_insn)) else {
			return false;
		};
		cx.body_mut().insns[assign_insn].remove_a_flag(AFlag::DONT_INLINE);
		let insert_index: i32 = 1i32.wrapping_add(block_utils::get_insn_index_in_block(cx, assign_block, assign_insn));
		// JAVA: new ArrayList<>(var.getUseList())
		let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, var).to_vec();
		let use_count = use_list.len();
		for i in 0..use_count {
			let use_arg: ArgId = use_list[i];
			cx.body_mut().args[use_arg].typed.attr_node.remove_a_flag(AFlag::DONT_INLINE_CONST);
			if i == 0 {
				continue;
			}
			let Some(use_insn) = InsnArg::get_parent_insn(cx, use_arg) else {
				continue;
			};
			let new_insn: InsnId = InsnNode::copy_with_new_ssa_var(cx, assign_insn, mth);
			// JAVA: List.add(int, E): IndexOutOfBounds for a negative index (usize conversion panics)
			let idx = usize::try_from(insert_index).expect("IndexOutOfBoundsException");
			BlockNode::get_instructions_mut(cx, assign_block).insert(idx, new_insn);
			let new_arg: ArgId =
				RegisterArg::duplicate(cx, InsnNode::get_result(cx, new_insn).expect("NPE: InsnNode.getResult()"));
			InsnNode::replace_arg(cx, use_insn, use_arg, new_arg);
		}
		if consts::DEBUG_TYPE_INFERENCE {
			// JAVA: LOG.debug("Duplicate const insn {} times: {} in {}", useList.size(), assignInsn, assignBlock);
			unreachable!("DEBUG-only (DEBUG_TYPE_INFERENCE = false): FixTypesVisitor.java:622");
		}
		true
	}

	fn try_insert_additional_move(&self, cx: &mut Ctx<'_>, mth: MethodId) -> bool {
		let mut insns_added: i32 = 0;
		// JAVA: for-each over mth.getBasicBlocks(); inserting moves never changes the block list.
		let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
		for block in blocks {
			let phi_list_attr = cx.body().blocks[block].get::<PhiListAttr>(&a_type::PHI_LIST);
			if let Some(phi_list_attr) = phi_list_attr {
				// JAVA: for-each over phiListAttr.getList(); the body never changes the PHI list.
				let phi_list: Vec<InsnId> = phi_list_attr.get_ref().get_list().to_vec();
				for phi_insn in phi_list {
					insns_added = insns_added.wrapping_add(self.try_insert_additional_insn(cx, mth, phi_insn));
				}
			}
		}
		if insns_added == 0 {
			return false;
		}
		if consts::DEBUG_TYPE_INFERENCE {
			// JAVA: mth.addDebugComment("Additional " + insnsAdded + " move instructions added to help type inference");
			unreachable!("DEBUG-only (DEBUG_TYPE_INFERENCE = false): FixTypesVisitor.java:673");
		}
		init_code_variables::rerun(cx, mth);
		self.type_inference.init_type_bounds(cx, mth);
		if self.type_inference.run_type_propagation(cx, mth) && check_types(cx, mth) {
			return true;
		}
		self.try_deduce_types(cx, mth)
	}

	/// Add MOVE instruction before PHI in bound blocks to make 'soft' type link.
	/// This allows using different types in blocks merged by PHI.
	fn try_insert_additional_insn(&self, cx: &mut Ctx<'_>, mth: MethodId, phi_insn: InsnId) -> i32 {
		let phi_type: Option<ArgType> = self.get_common_type_for_phi_args(cx, phi_insn);
		if let Some(phi_type) = &phi_type {
			if phi_type.is_type_known() {
				// all args have the same known type => nothing to do here
				return 0;
			}
		}
		// check if instructions can be inserted
		if self.insert_moves_for_phi(cx, mth, phi_insn, false) == 0 {
			return 0;
		}
		// check passed => apply
		self.insert_moves_for_phi(cx, mth, phi_insn, true)
	}

	fn get_common_type_for_phi_args(&self, cx: &Ctx<'_>, phi_insn: InsnId) -> Option<ArgType> {
		let mut phi_arg_type: Option<ArgType> = None;
		for &arg in InsnNode::get_arguments(cx, phi_insn) {
			let type_: Option<ArgType> = InsnArg::get_type(cx, arg);
			if phi_arg_type.is_none() {
				phi_arg_type = type_;
			} else if phi_arg_type.as_ref() != type_.as_ref() {
				// JAVA: !phiArgType.equals(type) — equals(null) is false
				return None;
			}
		}
		phi_arg_type
	}

	fn insert_moves_for_phi(&self, cx: &mut Ctx<'_>, mth: MethodId, phi_insn: InsnId, apply: bool) -> i32 {
		let args_count = InsnNode::get_args_count(cx, phi_insn);
		let mut count: i32 = 0;
		for arg_index in 0..args_count {
			let reg: ArgId = PhiInsn::get_arg(cx, phi_insn, arg_index);
			let start_block: BlockId = PhiInsn::get_block_by_arg_index(cx, phi_insn, arg_index);
			let Some(block_node) = self.check_block_for_insn_insert(cx, start_block) else {
				let mut msg = JStrBuilder::new();
				msg.append_str("Failed to insert an additional move for type inference into block ");
				msg.append(&BlockNode::to_jstring(cx, start_block));
				MethodNode::add_debug_comment(cx.root, mth, msg.build());
				return 0;
			};
			let mut add = true;
			let var: SsaVarId = RegisterArg::get_s_var(cx, reg).expect("NPE: RegisterArg.getSVar()");
			let assign_insn: Option<InsnId> = RegisterArg::get_assign_insn(cx, SSAVar::get_assign(cx, var));
			if let Some(assign_insn) = assign_insn {
				let assign_type: InsnType = InsnNode::get_type(cx, assign_insn);
				if assign_type == InsnType::CONST || (assign_type == InsnType::MOVE && SSAVar::get_use_count(cx, var) == 1) {
					add = false;
				}
			}
			if add {
				count = count.wrapping_add(1);
				if apply {
					self.insert_move(cx, mth, block_node, phi_insn, reg);
				}
			}
		}
		count
	}

	fn insert_move(&self, cx: &mut Ctx<'_>, mth: MethodId, block_node: BlockId, phi_insn: InsnId, reg: ArgId) {
		let var: Option<SsaVarId> = RegisterArg::get_s_var(cx, reg);
		let reg_num: i32 = RegisterArg::get_reg_num(cx, reg);
		let result_arg: ArgId = RegisterArg::duplicate_int_ssa_var(cx, reg, reg_num, None);
		let new_ssa_var: SsaVarId = MethodNode::make_new_s_var_register_arg(cx, mth, result_arg);
		let arg: ArgId = RegisterArg::duplicate_int_ssa_var(cx, reg, reg_num, var);

		let move_insn: InsnId = InsnNode::new_insn_type_int(cx, InsnType::MOVE, 1);
		InsnNode::set_result(cx, move_insn, Some(result_arg));
		InsnNode::add_arg(cx, move_insn, arg);
		cx.body_mut().insns[move_insn].add_a_flag(AFlag::SYNTHETIC);
		BlockNode::get_instructions_mut(cx, block_node).add(move_insn);

		let new_reg: ArgId = RegisterArg::duplicate_int_ssa_var(cx, reg, reg_num, Some(new_ssa_var));
		PhiInsn::replace_arg(cx, phi_insn, reg, new_reg);
	}

	fn check_block_for_insn_insert(&self, cx: &Ctx<'_>, block_node: BlockId) -> Option<BlockId> {
		if BlockNode::is_synthetic(cx, block_node) {
			return None;
		}
		let last_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(block_node)));
		if let Some(last_insn) = last_insn {
			if block_splitter::is_separate(InsnNode::get_type(cx, last_insn)) {
				// can't insert move in a block with 'separate' instruction => try previous block by simple path
				let preds = BlockNode::get_predecessors(cx, block_node);
				if preds.len() == 1 {
					let pred = preds[0];
					return self.check_block_for_insn_insert(cx, pred);
				}
				return None;
			}
		}
		Some(block_node)
	}

	fn try_wider_objects(&self, cx: &mut Ctx<'_>, mth: MethodId, var: SsaVarId) -> bool {
		let mut obj_types: LinkedHashSet<ArgType> = LinkedHashSet::new();
		let bounds = SSAVar::get_type_info(cx, var).get_bounds().clone();
		for bound in bounds.iter() {
			let bound_type = bound_get_type(cx, bound).expect("NPE: ITypeBound.getType()");
			if bound_type.is_type_known() && bound_type.is_object() {
				obj_types.insert(bound_type);
			}
		}
		if obj_types.is_empty() {
			return false;
		}
		// JAVA: ClspGraph clsp = mth.root().getClsp(); — re-read per use (owned by RootNode).
		for obj_type in obj_types.iter() {
			// JAVA: for-each over clsp.getSuperTypes(..); type updates never change the classpath graph.
			let ancestors: Vec<JStr> = MethodNode::root(&*cx.root, mth)
				.get_clsp()
				.get_super_types(&obj_type.get_object())
				.iter()
				.cloned()
				.collect();
			for ancestor in ancestors.iter() {
				let ancestor_type: ArgType = arg_type::object(ancestor);
				let result: TypeUpdateResult = {
					jadx_java::jframe!("jadx.core.dex.visitors.typeinference.FixTypesVisitor", "tryWiderObjects", "FixTypesVisitor.java", 795; "applyWithWiderAllow");
					self.type_update().apply_with_wider_allow(cx, mth, var, &ancestor_type)
				};
				if result == TypeUpdateResult::CHANGED {
					return true;
				}
			}
		}
		false
	}

	fn try_to_fix_incompatible_primitives(&self, cx: &mut Ctx<'_>, mth: MethodId) -> bool {
		let mut fixed = false;
		let ssa_vars_count = MethodNode::get_s_vars(cx, mth).len();
		// new vars will be added at a list end if fix is applied (can't use for-each loop here)
		for i in 0..ssa_vars_count {
			let var: SsaVarId = MethodNode::get_s_vars(cx, mth)[i];
			if self.process_incompatible_primitives(cx, mth, var) {
				fixed = true;
			}
		}
		if !fixed {
			return false;
		}
		init_code_variables::rerun(cx, mth);
		self.type_inference.init_type_bounds(cx, mth);
		self.type_inference.run_type_propagation(cx, mth)
	}

	fn process_incompatible_primitives(&self, cx: &mut Ctx<'_>, mth: MethodId, var: SsaVarId) -> bool {
		// JAVA: TypeInfo typeInfo = var.getTypeInfo();
		if SSAVar::get_type_info(cx, var).get_type().is_type_known() {
			return false;
		}
		let mut assigned = false;
		{
			let bounds = SSAVar::get_type_info(cx, var).get_bounds().clone();
			for bound in bounds.iter() {
				let bound_type: Option<ArgType> = bound_get_type(cx, bound);
				match bound_get_bound(bound) {
					BoundEnum::ASSIGN => {
						if !bound_type.expect("NPE: ITypeBound.getType()").contains(PrimitiveType::BOOLEAN) {
							return false;
						}
						assigned = true;
					}
					BoundEnum::USE => {
						if !bound_type.expect("NPE: ITypeBound.getType()").can_be_any_number() {
							return false;
						}
					}
				}
			}
		}
		if !assigned {
			return false;
		}

		let mut fixed = false;
		// JAVA: new ArrayList<>(var.getUseList())
		let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, var).to_vec();
		for arg in use_list {
			if self.fix_boolean_usage(cx, mth, arg) {
				fixed = true;
				if consts::DEBUG_TYPE_INFERENCE {
					// JAVA: LOG.info("Fixed boolean usage for arg {} from {}", arg, arg.getParentInsn());
					unreachable!("DEBUG-only (DEBUG_TYPE_INFERENCE = false): FixTypesVisitor.java:853");
				}
			}
		}
		fixed
	}

	fn fix_boolean_usage(&self, cx: &mut Ctx<'_>, mth: MethodId, bound_arg: ArgId) -> bool {
		let bound_type: Option<ArgType> = RegisterArg::get_init_type(cx, bound_arg);
		// JAVA: boundType == ArgType.BOOLEAN (identity), then boundType.isTypeKnown() (NPE on null)
		let is_boolean = matches!(&bound_type, Some(t) if t.same(&arg_type::BOOLEAN));
		if is_boolean || {
			let t = bound_type.as_ref().expect("NPE: RegisterArg.getInitType()");
			t.is_type_known() && !t.is_primitive()
		} {
			return false;
		}
		let bound_type: ArgType = bound_type.expect("NPE: RegisterArg.getInitType()");
		let insn: InsnId = match InsnArg::get_parent_insn(cx, bound_arg) {
			Some(i) if InsnNode::get_type(cx, i) != InsnType::IF => i,
			_ => return false,
		};
		let Some(block_node) = block_utils::get_block_by_insn_method_node_insn_node(cx, mth, Some(insn)) else {
			return false;
		};
		// JAVA: List<InsnNode> insnList = blockNode.getInstructions(); — live list, re-read at each use.
		let insn_index: i32 = insn_list::get_index_list_insn_node(BlockNode::get_instructions(cx, block_node), insn);
		if insn_index == -1 {
			return false;
		}
		let insn_type: InsnType = InsnNode::get_type(cx, insn);
		if insn_type == InsnType::CAST {
			// replace cast
			// JAVA: (ArgType) ((IndexInsnNode) insn).getIndex()
			let type_: ArgType = match IndexInsnNode::get_index(cx, insn) {
				InsnIndex::Type(t) => t.clone(),
				_ => panic!("ClassCastException: index cannot be cast to ArgType"),
			};
			let result: Option<ArgId> = InsnNode::get_result(cx, insn);
			let convert_insn: InsnId = self.prepare_boolean_convert_insn(cx, result, bound_arg, &type_);
			block_utils::replace_insn_method_node_block_node_int_insn_node(cx, mth, block_node, insn_index, convert_insn);
			return true;
		}
		if insn_type == InsnType::ARITH {
			// JAVA: ArithNode arithInsn = (ArithNode) insn;
			let arith_insn: InsnId = insn;
			if ArithNode::get_op(cx, arith_insn) == ArithOp::XOR && InsnNode::get_args_count(cx, arith_insn) == 2 {
				// replace (boolean ^ 1) with (!boolean)
				let second_arg: ArgId = InsnNode::get_arg(cx, arith_insn, 1);
				if InsnArg::is_literal(cx, second_arg) && LiteralArg::get_literal(cx, second_arg) == 1 {
					let convert_insn: InsnId = self.not_boolean_to_int(cx, arith_insn, bound_arg);
					block_utils::replace_insn_method_node_block_node_int_insn_node(
						cx,
						mth,
						block_node,
						insn_index,
						convert_insn,
					);
					return true;
				}
			}
		}

		// insert before insn
		let result_arg: ArgId = RegisterArg::duplicate_with_new_ssa_var(cx, bound_arg, mth);
		let convert_insn: InsnId = self.prepare_boolean_convert_insn(cx, Some(result_arg), bound_arg, &bound_type);
		// JAVA: List.add(int, E) on the live block list
		BlockNode::get_instructions_mut(cx, block_node).insert(insn_index as usize, convert_insn);
		let new_arg: ArgId =
			RegisterArg::duplicate(cx, InsnNode::get_result(cx, convert_insn).expect("NPE: InsnNode.getResult()"));
		InsnNode::replace_arg(cx, insn, bound_arg, new_arg);
		true
	}

	fn not_boolean_to_int(&self, cx: &mut Ctx<'_>, insn: InsnId, bound_arg: ArgId) -> InsnId {
		let not_insn: InsnId = InsnNode::new_insn_type_int(cx, InsnType::NOT, 1);
		let dup: ArgId = RegisterArg::duplicate(cx, bound_arg);
		InsnNode::add_arg(cx, not_insn, dup);
		cx.body_mut().insns[not_insn].add_a_flag(AFlag::SYNTHETIC);

		let res_type: ArgType =
			RegisterArg::get_type(cx, InsnNode::get_result(cx, insn).expect("NPE: InsnNode.getResult()"));
		if res_type.can_be_primitive(PrimitiveType::BOOLEAN) {
			let result: Option<ArgId> = InsnNode::get_result(cx, insn);
			InsnNode::set_result(cx, not_insn, result);
			return not_insn;
		}
		let not_arg: ArgId = insn_arg::wrap_arg(cx, not_insn);
		InsnArg::set_type(cx, not_arg, Some(arg_type::BOOLEAN.clone()));
		let result: Option<ArgId> = InsnNode::get_result(cx, insn);
		let convert_insn: InsnId = mod_visitor::make_boolean_convert_insn(cx, result, not_arg, &arg_type::INT);
		cx.body_mut().insns[convert_insn].add_a_flag(AFlag::SYNTHETIC);
		convert_insn
	}

	fn prepare_boolean_convert_insn(
		&self,
		cx: &mut Ctx<'_>,
		result_arg: Option<ArgId>,
		bound_arg: ArgId,
		use_type: &ArgType,
	) -> InsnId {
		let s_var: SsaVarId = RegisterArg::get_s_var(cx, bound_arg).expect("NPE: RegisterArg.getSVar()");
		let use_arg: ArgId = RegisterArg::duplicate(cx, SSAVar::get_assign(cx, s_var));
		let convert_insn: InsnId = mod_visitor::make_boolean_convert_insn(cx, result_arg, use_arg, use_type);
		cx.body_mut().insns[convert_insn].add_a_flag(AFlag::SYNTHETIC);
		convert_insn
	}

	fn try_to_force_immutable_types(&self, cx: &mut Ctx<'_>, mth: MethodId) -> bool {
		let mut fixed = false;
		// JAVA: for-each over mth.getSVars(); setting types never changes the list.
		let s_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
		for ssa_var in s_vars {
			let type_known = SSAVar::get_type_info(cx, ssa_var).get_type().is_type_known();
			if !type_known && SSAVar::is_type_immutable(cx, ssa_var) {
				if self.force_immutable_type(cx, ssa_var) {
					fixed = true;
				}
			}
		}
		if !fixed {
			return false;
		}
		self.type_inference.run_type_propagation(cx, mth)
	}

	fn force_immutable_type(&self, cx: &mut Ctx<'_>, ssa_var: SsaVarId) -> bool {
		// JAVA: for-each over ssaVar.getUseList(); the loop returns right after the only mutation.
		let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, ssa_var).to_vec();
		for use_arg in use_list {
			let parent_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, use_arg);
			if let Some(parent_insn) = parent_insn {
				let insn_type: InsnType = InsnNode::get_type(cx, parent_insn);
				if insn_type == InsnType::AGET || insn_type == InsnType::APUT {
					let immutable_type: ArgType =
						SSAVar::get_immutable_type(cx, ssa_var).expect("NPE: SSAVar.getImmutableType()");
					SSAVar::set_type(cx, ssa_var, immutable_type);
					return true;
				}
			}
		}
		false
	}

	/// Java `@Override public String getName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from("FixTypesVisitor")
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

/// Check if all types resolved
fn check_types(cx: &Ctx<'_>, mth: MethodId) -> bool {
	for &var in MethodNode::get_s_vars(cx, mth) {
		let type_: &ArgType = SSAVar::get_type_info(cx, var).get_type();
		if !type_.is_type_known() {
			return false;
		}
	}
	true
}

/// For every PHI make separate CONST insn
fn split_by_phi(cx: &mut Ctx<'_>, mth: MethodId, var: SsaVarId) -> bool {
	if SSAVar::get_used_in_phi(cx, var).len() < 2 {
		return false;
	}
	let assign_insn: Option<InsnId> = RegisterArg::get_assign_insn(cx, SSAVar::get_assign(cx, var));
	let Some(const_insn) = insn_utils::check_insn_type(cx, assign_insn, InsnType::CONST) else {
		return false;
	};
	let Some(block_node) = block_utils::get_block_by_insn_method_node_insn_node(cx, mth, Some(const_insn)) else {
		return false;
	};
	let mut first = true;
	// JAVA: for-each over var.getUsedInPhi(); PhiInsn.replaceArg -> updateUsedInPhiList replaces
	// the field with a new list, so Java keeps iterating the original (unmodified) list object.
	let used_in_phi: Vec<InsnId> = SSAVar::get_used_in_phi(cx, var).to_vec();
	for phi_insn in used_in_phi {
		if first {
			first = false;
			continue;
		}
		let copy_insn: InsnId = InsnNode::copy_with_new_ssa_var(cx, const_insn, mth);
		cx.body_mut().insns[copy_insn].add_a_flag(AFlag::SYNTHETIC);
		block_utils::insert_after_insn(cx, block_node, const_insn, copy_insn);

		let phi_arg: Option<ArgId> = PhiInsn::get_arg_by_ssa_var(cx, phi_insn, var);
		let new_arg: ArgId =
			RegisterArg::duplicate(cx, InsnNode::get_result(cx, copy_insn).expect("NPE: InsnNode.getResult()"));
		match phi_arg {
			Some(phi_arg) => {
				PhiInsn::replace_arg(cx, phi_insn, phi_arg, new_arg);
			}
			None => {
				// JAVA: replaceArg(null, ..) — `from instanceof RegisterArg` is false: returns false.
			}
		}
	}
	true
}

impl Default for FixTypesVisitor {
	fn default() -> Self {
		FixTypesVisitor::new()
	}
}

impl IDexTreeVisitor for FixTypesVisitor {
	fn get_name(&self) -> JStr {
		FixTypesVisitor::get_name(self)
	}

	/// Java `init(RootNode)` override (declares no checked exception).
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		FixTypesVisitor::init(self, root);
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		abstract_visitor::visit_class_node(cx, cls)
	}

	/// Java `visit(MethodNode)`: delegates to the inherent override above.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		FixTypesVisitor::visit_method_node(self, cx, mth);
		Ok(())
	}
}
