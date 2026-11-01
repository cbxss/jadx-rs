// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeInferenceVisitor.java

use crate::core::consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::anonymous_class_attr::{AnonymousClassAttr, InlineType};
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::{ArgType, UNKNOWN};
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::base_invoke_node::BaseInvokeNode;
use crate::core::dex::instructions::index_insn_node::IndexInsnNode;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::invoke_type::InvokeType;
use crate::core::dex::instructions::mods::constructor_insn::ConstructorInsn;
use crate::core::dex::nodes::i_method_details::{self, MethodDetails};
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::trycatch::exc_handler_attr::ExcHandlerAttr;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::dex::visitors::typeinference::bound_enum::BoundEnum;
use crate::core::dex::visitors::typeinference::i_type_bound::{ITypeBound, TypeBoundKey};
use crate::core::dex::visitors::typeinference::type_bound_check_cast_assign::TypeBoundCheckCastAssign;
use crate::core::dex::visitors::typeinference::type_bound_const::TypeBoundConst;
use crate::core::dex::visitors::typeinference::type_bound_field_get_assign::TypeBoundFieldGetAssign;
use crate::core::dex::visitors::typeinference::type_bound_invoke_assign::TypeBoundInvokeAssign;
use crate::core::dex::visitors::typeinference::type_bound_invoke_use::TypeBoundInvokeUse;
use crate::core::dex::visitors::typeinference::type_update::TypeUpdate;
use crate::core::dex::visitors::typeinference::type_update_result::TypeUpdateResult;
use crate::core::utils::exceptions::jadx_overflow_exception::{self, JADX_OVERFLOW_EXCEPTION};
use crate::ir::context::Ctx;
use crate::ir::{ArgId, ClassId, ClassInfoId, InsnId, MethodId, Shared, SsaVarId};
use crate::java::exceptions::{java_try, throw, BOOTSTRAP_METHOD_ERROR, EXCEPTION, STACK_OVERFLOW_ERROR};
use crate::java::util::LinkedHashSet;
use crate::java::{JResult, JStr, JStrBuilder};

/// Java annotation on the class:
/// `@JadxVisitor(name = "Type Inference", desc = "Calculate best types for SSA variables",
/// runAfter = { SSATransform.class, ConstInlineVisitor.class, AttachMethodDetails.class })`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { SSATransform.class, ConstInlineVisitor.class, AttachMethodDetails.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.ssa.SSATransform"),
		crate::java::JClass::of("jadx.core.dex.visitors.ConstInlineVisitor"),
		crate::java::JClass::of("jadx.core.dex.visitors.AttachMethodDetails"),
	];
	JadxVisitor::new(JStr::from("Type Inference"), JStr::from("Calculate best types for SSA variables"))
		.with_run_after(RUN_AFTER)
}

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(TypeInferenceVisitor.class);
// — logging goes through `tracing`.

/// Java `public final class TypeInferenceVisitor extends AbstractVisitor`.
///
/// TYPES.tsv scope `value`, identity equality (no `PartialEq`).
pub struct TypeInferenceVisitor {
	// JAVA: private RootNode root; — OWNERSHIP.tsv `Option</*&RootNode param*/>`: not stored; every
	// use reads `cx.root`, the same object `init` received.
	/// Java `private TypeUpdate typeUpdate;` (null until `init`).
	type_update: Option<TypeUpdate>,
}

crate::java_object!(TypeInferenceVisitor, "jadx.core.dex.visitors.typeinference.TypeInferenceVisitor");

/// An `ITypeBound` object created by this visitor, before it is added to `TypeInfo.bounds`.
/// The concrete class is kept so `bound instanceof ITypeBoundDynamic` (in `addBound`) is a kind
/// check: every class except `TypeBoundConst` implements `ITypeBoundDynamic`.
enum NewTypeBound {
	Const(TypeBoundConst),
	CheckCastAssign(TypeBoundCheckCastAssign),
	FieldGetAssign(TypeBoundFieldGetAssign),
	InvokeAssign(TypeBoundInvokeAssign),
	InvokeUse(TypeBoundInvokeUse),
}

impl NewTypeBound {
	/// The same object as the Java `ITypeBound` interface handle (`Shared<dyn ITypeBound>`,
	/// PORTING.md rule 9).
	fn into_shared(self) -> Shared<dyn ITypeBound> {
		match self {
			NewTypeBound::Const(b) => Shared::new(b).upcast(|a| a as _),
			NewTypeBound::CheckCastAssign(b) => Shared::new(b).upcast(|a| a as _),
			NewTypeBound::FieldGetAssign(b) => Shared::new(b).upcast(|a| a as _),
			NewTypeBound::InvokeAssign(b) => Shared::new(b).upcast(|a| a as _),
			NewTypeBound::InvokeUse(b) => Shared::new(b).upcast(|a| a as _),
		}
	}
}

/// Element of `TypeInfo.bounds` (`LinkedHashSet<TypeBoundKey>`, OWNERSHIP.tsv) for a new bound.
fn bound_key(bound: Shared<dyn ITypeBound>) -> TypeBoundKey {
	TypeBoundKey::new(bound)
}

/// Java `bound.getType()` on an element of `TypeInfo.bounds` (`ITypeBound` dynamic dispatch; the
/// dynamic bounds read IR, so it takes `cx`). `None` is Java's null type.
fn bound_key_get_type(cx: &mut Ctx<'_>, bound: &TypeBoundKey) -> Option<ArgType> {
	bound.bound().get_ref().get_type_cx(cx)
}

/// Java `(RegisterArg) arg`.
fn check_register_arg(cx: &Ctx<'_>, arg: ArgId) -> ArgId {
	match cx.body().args[arg].kind {
		InsnArgKind::RegisterArg(..) => arg,
		_ => panic!("ClassCastException: InsnArg cannot be cast to RegisterArg"),
	}
}

/// Java `assign.getInitType()` / `getResult().getInitType()` passed to a bound constructor whose
/// Rust `type` is non-null (`TypeBoundConst.type_: ArgType`). `site` is `<File>.java:<line>: <expr>`
/// (PORTING.md rule 14a).
fn init_type_of(cx: &Ctx<'_>, reg: ArgId, site: &str) -> ArgType {
	// JAVA: a null init type would be stored in the bound; register args always get a type from
	// InsnDecoder/SSATransform (PORTING.md rule 14a, resolved question 3).
	RegisterArg::get_init_type(cx, reg).unwrap_or_else(|| panic!("NPE: {}", site))
}

impl TypeInferenceVisitor {
	/// Implicit default constructor (fields default to null).
	pub fn new() -> TypeInferenceVisitor {
		TypeInferenceVisitor { type_update: None }
	}

	/// Java field read `typeUpdate` (NPE if `init` was not called).
	fn type_update(&self) -> &TypeUpdate {
		self.type_update.as_ref().expect("NPE: TypeInferenceVisitor.typeUpdate")
	}

	/// Java `@Override public void init(RootNode root)`.
	pub fn init(&mut self, root: &mut RootNode) {
		// JAVA: this.root = root; — not stored (see struct comment)
		// JAVA: this.typeUpdate = root.getTypeUpdate(); — an alias in Java. The clone is the same
		// object: every TypeUpdate field is `final` and never mutated after RootNode construction
		// (listener registry is an `Arc`, `comparator` the same `Shared<TypeCompare>` handle).
		self.type_update = Some(root.get_type_update().clone());
	}

	/// Java `@Override public void visit(MethodNode mth)` (OVERLOADS.tsv: `visit_method_node`).
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		if MethodNode::is_no_code(&*cx.root, mth) {
			return;
		}
		// `mth` becomes the current method of the context (`cx.body()` reads its IR).
		let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
		if consts::DEBUG_TYPE_INFERENCE {
			// JAVA: LOG.info("Start type inference in method: {}", mth);
			unreachable!("DEBUG-only (DEBUG_TYPE_INFERENCE = false): TypeInferenceVisitor.java:70");
		}
		match java_try(|| {
			{
				jadx_java::jframe!("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor", "visit", "TypeInferenceVisitor.java", 73; "assignImmutableTypes");
				self.assign_immutable_types(cx, mth);
			}
			{
				jadx_java::jframe!("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor", "visit", "TypeInferenceVisitor.java", 74; "initTypeBounds");
				self.init_type_bounds(cx, mth);
			}
			{
				jadx_java::jframe!("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor", "visit", "TypeInferenceVisitor.java", 75; "runTypePropagation");
				self.run_type_propagation(cx, mth);
			}
			Ok(())
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&BOOTSTRAP_METHOD_ERROR) => {
				MethodNode::add_error(
					cx.root,
					mth,
					JStr::from("Type inference failed with stack overflow"),
					jadx_overflow_exception::new(e.get_message().cloned()),
				);
			}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				jadx_java::jframe!("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor", "visit", "TypeInferenceVisitor.java", 79; "addError");
				MethodNode::add_error(cx.root, mth, JStr::from("Type inference failed"), e);
			}
			// Java: an Error other than the listed ones is not caught: unchecked, propagates.
			Err(e) => throw(e),
		}
	}

	/// Collect initial type bounds from assign and usages
	pub(crate) fn init_type_bounds(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		// Also called directly by FixTypesVisitor: `mth` is the current method of the context.
		let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
		// JAVA: ssaVars.forEach(..) — attachBounds/mergePhiBounds only change TypeInfo bounds, never
		// the sVars list, so iterating a snapshot is equivalent.
		let ssa_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
		for &var in &ssa_vars {
			self.attach_bounds(cx, var);
		}
		for &var in &ssa_vars {
			self.merge_phi_bounds(cx, var);
		}
		if consts::DEBUG_TYPE_INFERENCE {
			// JAVA: ssaVars.stream().sorted()
			// JAVA:         .forEach(ssaVar -> LOG.debug("Type bounds for {}: {}", ssaVar.toShortString(), ssaVar.getTypeInfo().getBounds()));
			unreachable!("DEBUG-only (DEBUG_TYPE_INFERENCE = false): TypeInferenceVisitor.java:91");
		}
	}

	/// Guess type from usage and try to set it to current variable
	/// and all connected instructions with `TypeUpdate::apply(MethodNode, SSAVar, ArgType)`
	pub(crate) fn run_type_propagation(&self, cx: &mut Ctx<'_>, mth: MethodId) -> bool {
		// Also called directly by FixTypesVisitor: `mth` is the current method of the context.
		let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
		// JAVA: ssaVars.forEach(..) — type updates do not change the sVars list (snapshot).
		let ssa_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
		for &var in &ssa_vars {
			jadx_java::jframe!("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor", "runTypePropagation", "TypeInferenceVisitor.java", 102; "forEach", "setImmutableType");
			jadx_java::jframe!(module "java.base", "java.util.ArrayList", "forEach", "ArrayList.java", 1604; "lambda$runTypePropagation$0");
			jadx_java::jframe!("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor", "lambda$runTypePropagation$0", "TypeInferenceVisitor.java", 102; "forEach", "setImmutableType");
			self.set_immutable_type(cx, mth, var);
		}
		for &var in &ssa_vars {
			jadx_java::jframe!("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor", "runTypePropagation", "TypeInferenceVisitor.java", 103; "forEach", "setBestType");
			jadx_java::jframe!(module "java.base", "java.util.ArrayList", "forEach", "ArrayList.java", 1604; "lambda$runTypePropagation$1");
			jadx_java::jframe!("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor", "lambda$runTypePropagation$1", "TypeInferenceVisitor.java", 103; "forEach", "setBestType");
			self.set_best_type(cx, mth, var);
		}
		true
	}

	fn set_immutable_type(&self, cx: &mut Ctx<'_>, mth: MethodId, ssa_var: SsaVarId) {
		match java_try(|| {
			let immutable_type: Option<ArgType> = SSAVar::get_immutable_type(cx, ssa_var);
			if let Some(immutable_type) = immutable_type {
				let result: TypeUpdateResult = {
					jadx_java::jframe!("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor", "setImmutableType", "TypeInferenceVisitor.java", 111; "applyWithWiderIgnSame");
					self.type_update().apply_with_wider_ign_same(cx, mth, ssa_var, &immutable_type)
				};
				if consts::DEBUG_TYPE_INFERENCE && result == TypeUpdateResult::REJECT {
					// JAVA: LOG.info("Reject initial immutable type {} for {}", immutableType, ssaVar);
					unreachable!("DEBUG-only (DEBUG_TYPE_INFERENCE = false): TypeInferenceVisitor.java:113");
				}
			}
			Ok(())
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&JADX_OVERFLOW_EXCEPTION) => throw(e),
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Failed to set immutable type for var: ");
				msg.append(&SSAVar::to_jstring(cx, ssa_var));
				MethodNode::add_warn_comment_string_throwable(&mut *cx.root, mth, msg.build(), e);
			}
			Err(e) => throw(e),
		}
	}

	fn set_best_type(&self, cx: &mut Ctx<'_>, mth: MethodId, ssa_var: SsaVarId) {
		match java_try(|| {
			jadx_java::jframe!("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor", "setBestType", "TypeInferenceVisitor.java", 125; "calculateFromBounds");
			self.calculate_from_bounds(cx, mth, ssa_var);
			Ok(())
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&JADX_OVERFLOW_EXCEPTION) => throw(e),
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Failed to calculate best type for var: ");
				msg.append(&SSAVar::to_jstring(cx, ssa_var));
				MethodNode::add_warn_comment_string_throwable(&mut *cx.root, mth, msg.build(), e);
			}
			Err(e) => throw(e),
		}
	}

	fn calculate_from_bounds(&self, cx: &mut Ctx<'_>, mth: MethodId, ssa_var: SsaVarId) {
		// JAVA: TypeInfo typeInfo = ssaVar.getTypeInfo(); Set<ITypeBound> bounds = typeInfo.getBounds();
		// — the live set is re-read from the variable at each use.
		let best_type_opt: Option<ArgType> = {
			let bounds = SSAVar::get_type_info(cx, ssa_var).get_bounds().clone();
			self.select_best_type_from_bounds(cx, &bounds)
		};
		let Some(candidate_type) = best_type_opt else {
			if consts::DEBUG_TYPE_INFERENCE {
				// JAVA: LOG.warn("Failed to select best type from bounds, count={} : ", bounds.size());
				// JAVA: for (ITypeBound bound : bounds) { LOG.warn("  {}", bound); }
				unreachable!("DEBUG-only (DEBUG_TYPE_INFERENCE = false): TypeInferenceVisitor.java:139");
			}
			return;
		};
		let result: TypeUpdateResult = {
			jadx_java::jframe!("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor", "calculateFromBounds", "TypeInferenceVisitor.java", 147; "apply");
			self.type_update().apply_method_node_ssa_var_arg_type(cx, mth, ssa_var, &candidate_type)
		};
		if consts::DEBUG_TYPE_INFERENCE && result == TypeUpdateResult::REJECT {
			// JAVA: if (ssaVar.getTypeInfo().getType().equals(candidateType)) {
			// JAVA:     LOG.info("Same type rejected: {} -> {}, bounds: {}", ssaVar, candidateType, bounds);
			// JAVA: } else if (candidateType.isTypeKnown()) {
			// JAVA:     LOG.debug("Type rejected: {} -> {}, bounds: {}", ssaVar, candidateType, bounds);
			// JAVA: }
			unreachable!("DEBUG-only (DEBUG_TYPE_INFERENCE = false): TypeInferenceVisitor.java:149");
		}
	}

	fn select_best_type_from_bounds(&self, cx: &mut Ctx<'_>, bounds: &LinkedHashSet<TypeBoundKey>) -> Option<ArgType> {
		// JAVA: bounds.stream().map(ITypeBound::getType).filter(Objects::nonNull)
		//           .max(typeUpdate.getTypeCompare().getComparator());
		// `Stream.max` reduces with `BinaryOperator.maxBy`: `compare(a, b) >= 0 ? a : b`.
		let type_compare = self.type_update().get_type_compare();
		let mut best: Option<ArgType> = None;
		for bound in bounds.iter() {
			let Some(t) = bound_key_get_type(cx, bound) else {
				continue;
			};
			best = Some(match best {
				None => t,
				Some(a) => {
					// Read-only access (shared guard, may nest), held only for the comparison.
					let cmp: i32 = type_compare.get_ref().get_comparator()(&*cx.root, &a, &t);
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

	fn attach_bounds(&self, cx: &mut Ctx<'_>, var: SsaVarId) {
		// JAVA: TypeInfo typeInfo = var.getTypeInfo(); — `addBound` reaches it through `var`.
		SSAVar::get_type_info_mut(cx, var).get_bounds_mut().clear();
		let assign: ArgId = SSAVar::get_assign(cx, var);
		self.add_assign_bound(cx, var, assign);

		// makeUseBound/addBound do not change the use list (snapshot).
		let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, var).to_vec();
		for reg_arg in use_list {
			let bound = self.make_use_bound(cx, reg_arg);
			self.add_bound(cx, var, bound);
		}
	}

	fn merge_phi_bounds(&self, cx: &mut Ctx<'_>, ssa_var: SsaVarId) {
		let used_in_phi: Vec<InsnId> = SSAVar::get_used_in_phi(cx, ssa_var).to_vec();
		for used_in_phi in used_in_phi {
			// JAVA: bounds.addAll(usedInPhi.getResult().getSVar().getTypeInfo().getBounds());
			let result: ArgId = InsnNode::get_result(cx, used_in_phi).expect("NPE: TypeInferenceVisitor.java:178: usedInPhi.getResult()");
			let result_var: SsaVarId =
				RegisterArg::get_s_var(cx, result).expect("NPE: TypeInferenceVisitor.java:178: usedInPhi.getResult().getSVar()");
			let to_add: Vec<TypeBoundKey> = SSAVar::get_type_info(cx, result_var).get_bounds().iter().cloned().collect();
			let bounds = SSAVar::get_type_info_mut(cx, ssa_var).get_bounds_mut();
			for b in to_add {
				bounds.insert(b);
			}
			let arguments: Vec<ArgId> = InsnNode::get_arguments(cx, used_in_phi).to_vec();
			for arg in arguments {
				let reg = check_register_arg(cx, arg);
				let arg_var: SsaVarId =
					RegisterArg::get_s_var(cx, reg).expect("NPE: TypeInferenceVisitor.java:180: ((RegisterArg) arg).getSVar()");
				let to_add: Vec<TypeBoundKey> = SSAVar::get_type_info(cx, arg_var).get_bounds().iter().cloned().collect();
				let bounds = SSAVar::get_type_info_mut(cx, ssa_var).get_bounds_mut();
				for b in to_add {
					bounds.insert(b);
				}
			}
		}
	}

	/// Java `private void addBound(TypeInfo typeInfo, ITypeBound bound)`; `typeInfo` is
	/// `var.getTypeInfo()` at every call site, so the variable is passed.
	fn add_bound(&self, cx: &mut Ctx<'_>, var: SsaVarId, bound: Option<NewTypeBound>) {
		let Some(bound) = bound else {
			return;
		};
		let add = match &bound {
			// `bound instanceof ITypeBoundDynamic` is false; `bound.getType() != ArgType.UNKNOWN`
			NewTypeBound::Const(c) => !c.get_type().same(&UNKNOWN),
			// `bound instanceof ITypeBoundDynamic`
			NewTypeBound::CheckCastAssign(_)
			| NewTypeBound::FieldGetAssign(_)
			| NewTypeBound::InvokeAssign(_)
			| NewTypeBound::InvokeUse(_) => true,
		};
		if add {
			let key = bound_key(bound.into_shared());
			SSAVar::get_type_info_mut(cx, var).get_bounds_mut().insert(key);
		}
	}

	/// Java `private void addAssignBound(TypeInfo typeInfo, RegisterArg assign)` (`typeInfo` is
	/// `var.getTypeInfo()`, see `add_bound`).
	fn add_assign_bound(&self, cx: &mut Ctx<'_>, var: SsaVarId, assign: ArgId) {
		let immutable_type: Option<ArgType> = RegisterArg::get_immutable_type(cx, assign);
		if let Some(immutable_type) = immutable_type {
			self.add_bound(
				cx,
				var,
				Some(NewTypeBound::Const(TypeBoundConst::new_bound_enum_arg_type(BoundEnum::ASSIGN, immutable_type))),
			);
			return;
		}
		let insn: Option<InsnId> = InsnArg::get_parent_insn(cx, assign);
		let insn: InsnId = match insn {
			Some(insn) if InsnNode::get_result(cx, insn).is_some() => insn,
			_ => {
				let t = init_type_of(cx, assign, "TypeInferenceVisitor.java:203: assign.getInitType()");
				self.add_bound(cx, var, Some(NewTypeBound::Const(TypeBoundConst::new_bound_enum_arg_type(BoundEnum::ASSIGN, t))));
				return;
			}
		};
		match InsnNode::get_type(cx, insn) {
			InsnType::NEW_INSTANCE => {
				// JAVA: (ArgType) ((IndexInsnNode) insn).getIndex()
				let cls_type: ArgType = IndexInsnNode::get_index_as_type(cx, insn);
				self.add_bound(
					cx,
					var,
					Some(NewTypeBound::Const(TypeBoundConst::new_bound_enum_arg_type(BoundEnum::ASSIGN, cls_type))),
				);
			}

			InsnType::CONSTRUCTOR => {
				let ctr_cls_type: ArgType = self.replace_anonymous_type(cx, insn);
				self.add_bound(
					cx,
					var,
					Some(NewTypeBound::Const(TypeBoundConst::new_bound_enum_arg_type(BoundEnum::ASSIGN, ctr_cls_type))),
				);
			}

			InsnType::CONST => {
				// JAVA: (LiteralArg) insn.getArg(0)
				let const_lit: ArgId = InsnNode::get_arg(cx, insn, 0);
				if !matches!(cx.body().args[const_lit].kind, InsnArgKind::LiteralArg(..)) {
					panic!("ClassCastException: InsnArg cannot be cast to LiteralArg");
				}
				// JAVA: a literal always has a type (non-null bound type, see init_type_of)
				let lit_type: ArgType = InsnArg::get_type(cx, const_lit).expect("NPE: TypeInferenceVisitor.java:219: constLit.getType()");
				self.add_bound(
					cx,
					var,
					Some(NewTypeBound::Const(TypeBoundConst::new_bound_enum_arg_type(BoundEnum::ASSIGN, lit_type))),
				);
			}

			InsnType::MOVE_EXCEPTION => {
				let exc_handler_attr: Option<Shared<ExcHandlerAttr>> =
					cx.body().insns[insn].get::<ExcHandlerAttr>(&a_type::EXC_HANDLER);
				if let Some(exc_handler_attr) = exc_handler_attr {
					let handler = exc_handler_attr.get_ref().get_handler();
					let catch_types: Vec<ClassInfoId> = ExceptionHandler::get_catch_types(cx, handler).to_vec();
					for catch_type in catch_types {
						let t: ArgType = ClassInfo::get_type(&*cx.root, catch_type);
						self.add_bound(cx, var, Some(NewTypeBound::Const(TypeBoundConst::new_bound_enum_arg_type(BoundEnum::ASSIGN, t))));
					}
				} else {
					let result: ArgId =
						InsnNode::get_result(cx, insn).expect("NPE: TypeInferenceVisitor.java:229: insn.getResult()");
					let t = init_type_of(cx, result, "TypeInferenceVisitor.java:229: insn.getResult().getInitType()");
					self.add_bound(cx, var, Some(NewTypeBound::Const(TypeBoundConst::new_bound_enum_arg_type(BoundEnum::ASSIGN, t))));
				}
			}

			InsnType::INVOKE => {
				// JAVA: (InvokeNode) insn — every INVOKE insn is an InvokeNode or a subclass of it.
				if !matches!(
					cx.body().insns[insn].kind,
					InsnNodeKind::InvokeNode(_)
						| InsnNodeKind::InvokeCustomNode(_)
						| InsnNodeKind::InvokeCustomRawNode(_)
						| InsnNodeKind::InvokePolymorphicNode(_)
				) {
					panic!("ClassCastException: InsnNode cannot be cast to InvokeNode");
				}
				let bound = self.make_assign_invoke_bound(cx, insn);
				self.add_bound(cx, var, Some(bound));
			}

			InsnType::IGET => {
				// JAVA: (IndexInsnNode) insn
				if !matches!(cx.body().insns[insn].kind, InsnNodeKind::IndexInsnNode(_)) {
					panic!("ClassCastException: InsnNode cannot be cast to IndexInsnNode");
				}
				let bound = self.make_assign_field_get_bound(cx, insn);
				self.add_bound(cx, var, Some(bound));
			}

			InsnType::CHECK_CAST => {
				if cx.body().insns[insn].contains_a_flag(AFlag::SOFT_CAST) {
					// ignore bound, will run checks on update
				} else {
					// JAVA: new TypeBoundCheckCastAssign(root, (IndexInsnNode) insn)
					if !matches!(cx.body().insns[insn].kind, InsnNodeKind::IndexInsnNode(_)) {
						panic!("ClassCastException: InsnNode cannot be cast to IndexInsnNode");
					}
					self.add_bound(cx, var, Some(NewTypeBound::CheckCastAssign(TypeBoundCheckCastAssign::new(insn))));
				}
			}

			_ => {
				let result: ArgId =
					InsnNode::get_result(cx, insn).expect("NPE: TypeInferenceVisitor.java:250: insn.getResult()");
				let type_: ArgType = init_type_of(cx, result, "TypeInferenceVisitor.java:250: insn.getResult().getInitType()");
				self.add_bound(cx, var, Some(NewTypeBound::Const(TypeBoundConst::new_bound_enum_arg_type(BoundEnum::ASSIGN, type_))));
			}
		}
	}

	/// Java `private ArgType replaceAnonymousType(ConstructorInsn ctr)`.
	fn replace_anonymous_type(&self, cx: &mut Ctx<'_>, ctr: InsnId) -> ArgType {
		if ConstructorInsn::is_new_instance(cx, ctr) {
			let class_type: ClassInfoId = ConstructorInsn::get_class_type(cx, ctr);
			let ctr_cls: Option<ClassId> = cx.root.resolve_class_class_info(class_type);
			if let Some(ctr_cls) = ctr_cls {
				if cx.root.arenas.classes[ctr_cls].contains_a_flag(AFlag::DONT_GENERATE) {
					let base_type_attr: Option<Shared<AnonymousClassAttr>> =
						cx.root.arenas.classes[ctr_cls].get::<AnonymousClassAttr>(&a_type::ANONYMOUS_CLASS);
					if let Some(base_type_attr) = base_type_attr {
						let attr = base_type_attr.get_ref();
						if attr.get_inline_type() == InlineType::CONSTRUCTOR {
							return attr.get_base_type().clone();
						}
					}
				}
			}
		}
		let class_type: ClassInfoId = ConstructorInsn::get_class_type(cx, ctr);
		ClassInfo::get_type(&*cx.root, class_type)
	}

	/// Java `private ITypeBound makeAssignFieldGetBound(IndexInsnNode insn)`.
	fn make_assign_field_get_bound(&self, cx: &mut Ctx<'_>, insn: InsnId) -> NewTypeBound {
		let result: ArgId = InsnNode::get_result(cx, insn).expect("NPE: TypeInferenceVisitor.java:270: insn.getResult()");
		let init_type: ArgType = init_type_of(cx, result, "TypeInferenceVisitor.java:270: insn.getResult().getInitType()");
		if init_type.contains_type_variable() {
			return NewTypeBound::FieldGetAssign(TypeBoundFieldGetAssign::new(cx, insn, init_type));
		}
		NewTypeBound::Const(TypeBoundConst::new_bound_enum_arg_type(BoundEnum::ASSIGN, init_type))
	}

	/// Java `private ITypeBound makeAssignInvokeBound(InvokeNode invokeNode)`.
	fn make_assign_invoke_bound(&self, cx: &mut Ctx<'_>, invoke_node: InsnId) -> NewTypeBound {
		let call_mth = InvokeNode::get_call_mth(cx, invoke_node);
		let mut bound_type: ArgType = MethodInfo::get_return_type(&*cx.root, call_mth);
		let method_utils = cx.root.get_method_utils().clone();
		let generic_return_type: Option<ArgType> = method_utils.get_method_generic_return_type(cx, invoke_node);
		let cxr: &Ctx<'_> = cx;
		if let Some(generic_return_type) = generic_return_type {
			if generic_return_type.contains_type_variable() {
				let invoke_type: InvokeType = InvokeNode::get_invoke_type(cxr, invoke_node);
				if InsnNode::get_args_count(cxr, invoke_node) != 0
					&& invoke_type != InvokeType::STATIC
					&& invoke_type != InvokeType::SUPER
				{
					return NewTypeBound::InvokeAssign(TypeBoundInvokeAssign::new(invoke_node, generic_return_type));
				}
			} else {
				bound_type = generic_return_type;
			}
		}
		NewTypeBound::Const(TypeBoundConst::new_bound_enum_arg_type(BoundEnum::ASSIGN, bound_type))
	}

	/// Java `@Nullable private ITypeBound makeUseBound(RegisterArg regArg)`.
	fn make_use_bound(&self, cx: &mut Ctx<'_>, reg_arg: ArgId) -> Option<NewTypeBound> {
		let insn: InsnId = InsnArg::get_parent_insn(cx, reg_arg)?;
		// JAVA: insn instanceof BaseInvokeNode
		// (BaseInvokeNode subclasses: InvokeNode, InvokeCustomNode, InvokeCustomRawNode,
		// InvokePolymorphicNode, ConstructorInsn)
		let is_base_invoke = matches!(
			cx.body().insns[insn].kind,
			InsnNodeKind::InvokeNode(_)
				| InsnNodeKind::InvokeCustomNode(_)
				| InsnNodeKind::InvokeCustomRawNode(_)
				| InsnNodeKind::InvokePolymorphicNode(_)
				| InsnNodeKind::ConstructorInsn(_)
		);
		if is_base_invoke {
			let invoke_use_bound: Option<NewTypeBound> = self.make_invoke_use_bound(cx, reg_arg, insn);
			if invoke_use_bound.is_some() {
				return invoke_use_bound;
			}
		}
		if InsnNode::get_type(cx, insn) == InsnType::CHECK_CAST && cx.body().insns[insn].contains_a_flag(AFlag::SOFT_CAST) {
			// ignore
			return None;
		}
		let init_type: ArgType = init_type_of(cx, reg_arg, "TypeInferenceVisitor.java:310: regArg.getInitType()");
		Some(NewTypeBound::Const(TypeBoundConst::new_bound_enum_arg_type_register_arg(
			BoundEnum::USE,
			init_type,
			Some(reg_arg),
		)))
	}

	/// Java `private ITypeBound makeInvokeUseBound(RegisterArg regArg, BaseInvokeNode invoke)`.
	fn make_invoke_use_bound(&self, cx: &mut Ctx<'_>, reg_arg: ArgId, invoke: InsnId) -> Option<NewTypeBound> {
		let instance_arg: ArgId = BaseInvokeNode::get_instance_arg(cx, invoke)?;
		// JAVA: MethodUtils methodUtils = root.getMethodUtils();
		let method_utils = cx.root.get_method_utils().clone();
		let method_details: MethodDetails = method_utils.get_method_details_base_invoke_node(cx, invoke)?;
		let cxr: &Ctx<'_> = cx;
		if instance_arg != reg_arg {
			let arg_index: i32 = InsnNode::get_arg_index(cxr, invoke, reg_arg)
				.wrapping_sub(BaseInvokeNode::get_first_arg_offset(cxr, invoke));
			let arg_types: Vec<ArgType> = i_method_details::get_arg_types(&*cxr.root, &method_details);
			let arg_type: ArgType = match usize::try_from(arg_index).ok().and_then(|i| arg_types.get(i)) {
				Some(t) => t.clone(),
				None => panic!("index out of bounds: the len is {} but the index is {}", arg_types.len(), arg_index),
			};
			if !arg_type.contains_type_variable() {
				return None;
			}
			return Some(NewTypeBound::InvokeUse(TypeBoundInvokeUse::new(invoke, reg_arg, arg_type)));
		}

		// for override methods use origin declared class as a type
		if let MethodDetails::Mth(call_mth) = method_details {
			let decl_cls: ClassInfoId = cxr.root.get_method_utils().get_method_origin_decl_class(&*cxr.root, call_mth);
			let decl_type: ArgType = ClassInfo::get_type(&*cxr.root, decl_cls);
			return Some(NewTypeBound::Const(TypeBoundConst::new_bound_enum_arg_type_register_arg(
				BoundEnum::USE,
				decl_type,
				Some(reg_arg),
			)));
		}
		None
	}

	fn assign_immutable_types(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		// markAsImmutable does not change the sVars list (snapshot).
		let ssa_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
		for ssa_var in ssa_vars {
			let immutable_type: Option<ArgType> = get_ssa_immutable_type(cx, ssa_var);
			if let Some(immutable_type) = immutable_type {
				SSAVar::mark_as_immutable(cx, ssa_var, immutable_type);
			}
		}
	}

	/// Java `@Override public String getName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from("TypeInferenceVisitor")
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

/// Java `@Nullable private static ArgType getSsaImmutableType(SSAVar ssaVar)`.
fn get_ssa_immutable_type(cx: &Ctx<'_>, ssa_var: SsaVarId) -> Option<ArgType> {
	let assign: ArgId = SSAVar::get_assign(cx, ssa_var);
	if cx.body().args[assign].contains_a_flag(AFlag::IMMUTABLE_TYPE) {
		return RegisterArg::get_init_type(cx, assign);
	}
	for &reg in SSAVar::get_use_list(cx, ssa_var).iter() {
		if cx.body().args[reg].contains_a_flag(AFlag::IMMUTABLE_TYPE) {
			return RegisterArg::get_init_type(cx, reg);
		}
	}
	None
}

impl Default for TypeInferenceVisitor {
	fn default() -> Self {
		TypeInferenceVisitor::new()
	}
}

impl IDexTreeVisitor for TypeInferenceVisitor {
	fn get_name(&self) -> JStr {
		TypeInferenceVisitor::get_name(self)
	}

	/// Java `init(RootNode)` override (declares no checked exception).
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		TypeInferenceVisitor::init(self, root);
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Java `visit(MethodNode)`: delegates to the inherent override above.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		TypeInferenceVisitor::visit_method_node(self, cx, mth);
		Ok(())
	}
}
