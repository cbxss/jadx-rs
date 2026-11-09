// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/TypeUpdate.java

use std::sync::Arc;

use crate::core::consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::instructions::arith_node::ArithNode;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::primitive_type::PrimitiveType;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::base_invoke_node::BaseInvokeNode;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::i_method_details;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::nodes::utils::type_utils::TypeUtils;
use crate::core::clsp::clsp_class::ClspClass;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::visitors::typeinference::args_list_update_callback::{ArgsListUpdateCallback, ArgsSource};
use crate::core::dex::visitors::typeinference::bound_enum::BoundEnum;
use crate::core::dex::visitors::typeinference::i_type_bound::{ITypeBound, TypeBoundKey};
use crate::core::dex::visitors::typeinference::i_type_bound_dynamic::ITypeBoundDynamic;
use crate::core::dex::visitors::typeinference::i_type_update_callback::ITypeUpdateCallback;
use crate::core::dex::visitors::typeinference::invoke_update_callback::{
	ArgTypeFunction, InvokeUpdateCallback, ReturnTypeSupplier,
};
use crate::core::dex::visitors::typeinference::type_compare::TypeCompare;
use crate::core::dex::visitors::typeinference::type_compare_enum::TypeCompareEnum;
use crate::core::dex::visitors::typeinference::type_update_flags::{
	TypeUpdateFlags, FLAGS_APPLY_DEBUG, FLAGS_EMPTY, FLAGS_WIDER, FLAGS_WIDER_IGNORE_SAME,
};
use crate::core::dex::visitors::typeinference::type_update_info::TypeUpdateInfo;
use crate::core::dex::visitors::typeinference::type_update_request::TypeUpdateRequest;
use crate::core::dex::visitors::typeinference::type_update_result::TypeUpdateResult;
use crate::core::dex::visitors::typeinference::type_update_result::TypeUpdateResult::{CHANGED, REJECT, SAME};
use crate::core::utils::exceptions::jadx_overflow_exception::JADX_OVERFLOW_EXCEPTION;
use crate::core::utils::exceptions::jadx_runtime_exception;
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::{ArgId, InsnId, MethodId, Shared, SsaVarId};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::core::dex::visitors::typeinference::type_info::TypeBounds;
use crate::java::util::{HashMap, HashSet, JavaEnum, LinkedHashSet};
use crate::java::{JStr, JStrBuilder};

/// Java `ITypeListener` bound to `this` (`this::sameFirstArgListener`, ...). Every listener in the
/// registry is a method reference on this `TypeUpdate`, so the registry stores plain function
/// pointers that receive `this` explicitly instead of `ITypeListener` objects capturing it
/// (the ordinal table stands in for the `EnumMap`).
type TypeListenerFn = fn(
	&TypeUpdate,
	&mut Ctx<'_>,
	&mut TypeUpdateInfo,
	InsnId,
	ArgId,
	&ArgType,
) -> Option<TypeUpdateResult>;

/// PORTING.md 31 b) C2(b): one bound of a `TypeSearch.fillTypeCandidates` call with its
/// `getType()` computed once for the call (a local of that call; dropped when it returns).
/// `type_` is never null: the fill call's first pass dereferences every `getType()` result (a null
/// throws the NPE there, before any candidate is checked), so `inBounds`' null skip is unreachable
/// on this path (PORTING.md 31 c).
pub(crate) struct HoistedBound {
	pub(crate) bound: BoundEnum,
	pub(crate) type_: ArgType,
}

/// Java `public final class TypeUpdate` (value class, identity equality).
///
/// Java shares one `TypeUpdate` object between `RootNode`, the visitors and every update callback
/// (`ArgsListUpdateCallback.typeUpdate`, `InvokeUpdateCallback.typeUpdate`). Its state is immutable
/// after construction, so `Clone` copies the reference: the registry is an immutable `Arc` table
/// and the comparator is the same `Shared<TypeCompare>` object (`getTypeCompare()` identity).
/// Callers reach it as `cx.root.get_type_update().clone()` before passing `cx`.
#[derive(Clone)]
pub struct TypeUpdate {
	// JAVA: private final RootNode root; — `/*&RootNode param*/` (OWNERSHIP.tsv), read via `cx.root`.
	/// Java `private final Map<InsnType, ITypeListener> listenerRegistry` (an `EnumMap`):
	/// lookup-only, indexed by `InsnType` ordinal.
	listener_registry: Arc<[Option<TypeListenerFn>]>,
	/// Java `private final TypeCompare comparator`.
	comparator: Shared<TypeCompare>,
	// JAVA: private final JadxArgs args = root.getArgs(); — the same object as `cx.root.get_args()`,
	// which is read at its only use (`new TypeUpdateInfo(mth, flags, args)`).
}

/// Java lambda converted to `ITypeUpdateCallback`.
fn lambda_callback(
	f: impl Fn(&mut Ctx<'_>, &mut TypeUpdateInfo, TypeUpdateResult) -> Option<TypeUpdateResult> + 'static,
) -> Shared<dyn ITypeUpdateCallback> {
	Shared::new(f).upcast(|a| a as _)
}

/// Java `callback.updateCallback(result)`.
fn run_callback(
	cx: &mut Ctx<'_>,
	update_info: &mut TypeUpdateInfo,
	callback: &Shared<dyn ITypeUpdateCallback>,
	result: TypeUpdateResult,
) -> Option<TypeUpdateResult> {
	callback.get_ref().update_callback(cx, update_info, result)
}

fn arg_to_string(cx: &Ctx<'_>, arg: ArgId) -> JStr {
	InsnArg::to_jstring(cx, arg)
}

fn opt_type_to_string(t: &Option<ArgType>) -> JStr {
	match t {
		Some(t) => t.to_jstring(),
		None => JStr::from("null"),
	}
}

impl TypeUpdate {
	/// Java `public TypeUpdate(RootNode root)`. RootNode calls it on its partially built `this`;
	/// root is `/*&RootNode param*/` (OWNERSHIP.tsv), so no parameter is needed.
	pub fn new() -> TypeUpdate {
		// JAVA: this.root = root; this.args = root.getArgs(); (see struct comments)
		let listener_registry = TypeUpdate::init_listener_registry();
		// JAVA: new TypeCompare(root) — TypeCompare.root is also `/*&RootNode param*/`.
		let comparator = Shared::new(TypeCompare::new());
		TypeUpdate { listener_registry, comparator }
	}

	/// Perform type checking and type propagation for all related variables
	pub fn apply_method_node_ssa_var_arg_type(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		ssa_var: SsaVarId,
		candidate_type: &ArgType,
	) -> TypeUpdateResult {
		self.apply_method_node_ssa_var_arg_type_type_update_flags(cx, mth, ssa_var, candidate_type, *FLAGS_EMPTY)
	}

	/// Allow wider types for apply from debug info and some special cases
	pub fn apply_with_wider_allow(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		ssa_var: SsaVarId,
		candidate_type: &ArgType,
	) -> TypeUpdateResult {
		self.apply_method_node_ssa_var_arg_type_type_update_flags(cx, mth, ssa_var, candidate_type, *FLAGS_WIDER)
	}

	/// Force type setting
	pub fn apply_with_wider_ign_same(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		ssa_var: SsaVarId,
		candidate_type: &ArgType,
	) -> TypeUpdateResult {
		self.apply_method_node_ssa_var_arg_type_type_update_flags(
			cx,
			mth,
			ssa_var,
			candidate_type,
			*FLAGS_WIDER_IGNORE_SAME,
		)
	}

	pub fn apply_debug_info(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		ssa_var: SsaVarId,
		candidate_type: &ArgType,
	) -> TypeUpdateResult {
		self.apply_method_node_ssa_var_arg_type_type_update_flags(cx, mth, ssa_var, candidate_type, *FLAGS_APPLY_DEBUG)
	}

	fn apply_method_node_ssa_var_arg_type_type_update_flags(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		ssa_var: SsaVarId,
		candidate_type: &ArgType,
		flags: TypeUpdateFlags,
	) -> TypeUpdateResult {
		let r = java_try(|| {
			// JAVA: candidateType == null — callers never pass null (PORTING.md rule 3); the
			// unknown-type half of the condition is kept.
			if !candidate_type.is_type_known() {
				return Ok(REJECT);
			}
			if consts::DEBUG_TYPE_INFERENCE {
				tracing::debug!(
					"Start type update for {} to {}",
					SSAVar::to_short_string(cx, ssa_var),
					candidate_type
				);
			}
			// JAVA: new TypeUpdateInfo(...) — a local here, passed down by `&mut` (callbacks receive it
			// as a parameter, see ITypeUpdateCallback); dropped with its queues when `apply` exits.
			let mut update_info = TypeUpdateInfo::new(&*cx.root, mth, flags, &cx.root.get_args());
			let update_info = &mut update_info;
			let assign = SSAVar::get_assign(cx, ssa_var);
			let mut result = self.queue_type_update(cx, update_info, assign, candidate_type, None);
			if result.is_none() {
				result = self.run_update(cx, update_info);
			}
			if result == Some(REJECT) {
				return Ok(REJECT);
			}
			let is_empty = update_info.is_empty();
			if is_empty {
				return Ok(SAME);
			}
			if consts::DEBUG_TYPE_INFERENCE {
				tracing::debug!("Applying type {} to {}:", candidate_type, SSAVar::to_short_string(cx, ssa_var));
				let sorted_updates = update_info.get_sorted_updates();
				for upd in sorted_updates.iter() {
					let parent = match InsnArg::get_parent_insn(cx, upd.get_arg()) {
						Some(insn) => InsnNode::to_jstring(cx, insn),
						None => JStr::from("null"),
					};
					tracing::debug!(
						"  {} -> {} in {}",
						upd.get_type(),
						InsnArg::to_short_string(cx, upd.get_arg()),
						parent
					);
				}
				drop(sorted_updates);
			}
			update_info.apply_updates(cx);
			Ok(CHANGED)
		});
		match r {
			Ok(v) => v,
			Err(e) if e.is_instance_of(&JADX_OVERFLOW_EXCEPTION) => throw(e),
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Type update failed for variable: ");
				msg.append(&SSAVar::to_jstring(cx, ssa_var));
				msg.append_str(", new type: ");
				msg.append(&candidate_type.to_jstring());
				throw(jadx_runtime_exception::new_string_throwable(Some(msg.build()), Some(e)))
			}
			// not an Exception (an Error): propagates unchanged
			Err(e) => throw(e),
		}
	}

	fn run_update(&self, cx: &mut Ctx<'_>, update_info: &mut TypeUpdateInfo) -> Option<TypeUpdateResult> {
		let mut result: Option<TypeUpdateResult> = Some(REJECT);
		loop {
			let request = update_info.poll_next_request();
			let request = match request {
				None => return result,
				Some(request) => request,
			};
			let update_arg = request.get_arg();
			let update_type = request.get_candidate_type().clone();
			let new_result = if request.is_direct() {
				self.request_update(cx, update_info, update_arg, &update_type)
			} else {
				self.update_type_for_arg(cx, update_info, update_arg, &update_type)
			};
			update_info.save_callback(request);
			match new_result {
				None => {
					// no result: continue
				}
				Some(new_result) => {
					// propagate result back through callbacks
					result = process_callbacks(cx, update_info, new_result);
				}
			}
		}
	}

	/// Queue type update for InsnArg.
	///
	/// `callback` - will be executed when result for this update is calculated,
	/// can be null - callback will pass result without change.
	/// Returns null if update added into queue, non-null result if not queued (verify failed).
	pub fn queue_type_update(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		arg: ArgId,
		candidate_type: &ArgType,
		callback: Option<Shared<dyn ITypeUpdateCallback>>,
	) -> Option<TypeUpdateResult> {
		// verify can be done in queue processing before request run, but kept here for faster processing
		// this might increase code complexity because result should be checked for null every time
		let res = self.verify_type(cx, update_info, arg, candidate_type);
		if let Some(res) = res {
			let callback = match callback {
				None => return Some(res),
				Some(callback) => callback,
			};
			let result = run_callback(cx, update_info, &callback, res);
			if result.is_none() {
				update_info.save_callback(TypeUpdateRequest::new(
					arg,
					candidate_type.clone(),
					false,
					Some(callback),
				));
			}
			return result;
		}
		update_info.queue_request(TypeUpdateRequest::new(arg, candidate_type.clone(), false, callback));
		None
	}

	pub fn queue_direct_type_update(
		&self,
		_cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		arg: ArgId,
		candidate_type: &ArgType,
		callback: Option<Shared<dyn ITypeUpdateCallback>>,
	) -> Option<TypeUpdateResult> {
		update_info.queue_request(TypeUpdateRequest::new(arg, candidate_type.clone(), true, callback));
		None
	}

	fn update_type_for_arg(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		arg: ArgId,
		candidate_type: &ArgType,
	) -> Option<TypeUpdateResult> {
		if consts::DEBUG_TYPE_INFERENCE {
			tracing::debug!("-> update type for: {} to {}", arg_to_string(cx, arg), candidate_type);
		}
		if matches!(cx.body().args[arg].kind, InsnArgKind::RegisterArg(_)) {
			let s_var = RegisterArg::get_s_var(cx, arg).expect("NPE: RegisterArg.sVar is null");
			return self.update_type_for_ssa_var(cx, update_info, s_var, candidate_type);
		}
		self.request_update(cx, update_info, arg, candidate_type)
	}

	fn verify_type(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		arg: ArgId,
		candidate_type: &ArgType,
	) -> Option<TypeUpdateResult> {
		// JAVA: if (candidateType == null) throw new JadxRuntimeException("Null type update for arg: " + arg);
		// unreachable — `candidate_type` is a non-null `&ArgType` at every call site.
		let processed = update_info.is_processed(arg);
		if processed {
			return Some(CHANGED);
		}
		let current_type: Option<ArgType> = InsnArg::get_type(cx, arg);
		let type_update_flags: TypeUpdateFlags = update_info.get_flags();
		if current_type.as_ref() == Some(candidate_type) {
			if !type_update_flags.is_ignore_same() {
				return Some(SAME);
			}
		} else {
			if candidate_type.is_wildcard() {
				if consts::DEBUG_TYPE_INFERENCE {
					tracing::debug!(
						"Wildcard type rejected for {}: candidate={}, current={}",
						arg_to_string(cx, arg),
						candidate_type,
						opt_type_to_string(&current_type)
					);
				}
				return Some(REJECT);
			}

			let compare_result = self.comparator.get_ref().compare_types_arg_type_arg_type(
				&*cx.root,
				candidate_type,
				current_type.as_ref().expect("NPE: arg type is null"),
			);
			if compare_result.is_conflict() {
				if consts::DEBUG_TYPE_INFERENCE {
					tracing::debug!(
						"Type rejected for {}: candidate={} in conflict with current={}",
						arg_to_string(cx, arg),
						candidate_type,
						opt_type_to_string(&current_type)
					);
				}
				return Some(REJECT);
			}
			if compare_result == TypeCompareEnum::UNKNOWN && type_update_flags.is_ignore_unknown() {
				return Some(REJECT);
			}
			let current_is_unknown = matches!(&current_type, Some(t) if t.same(&arg_type::UNKNOWN));
			if InsnArg::is_type_immutable(cx, arg) && !current_is_unknown {
				// don't changed type
				if compare_result == TypeCompareEnum::EQUAL {
					return Some(SAME);
				}
				if consts::DEBUG_TYPE_INFERENCE {
					tracing::debug!(
						"Type rejected for {} due to conflict: candidate={}, current={}",
						arg_to_string(cx, arg),
						candidate_type,
						opt_type_to_string(&current_type)
					);
				}
				return Some(REJECT);
			}
			if compare_result == TypeCompareEnum::WIDER_BY_GENERIC && type_update_flags.is_keep_generics() {
				if consts::DEBUG_TYPE_INFERENCE {
					tracing::debug!(
						"Type rejected for {}: candidate={} is removing generic from current={}",
						arg_to_string(cx, arg),
						candidate_type,
						opt_type_to_string(&current_type)
					);
				}
				return Some(REJECT);
			}
			if compare_result.is_wider() && !type_update_flags.is_allow_wider() {
				if consts::DEBUG_TYPE_INFERENCE {
					tracing::debug!(
						"Type rejected for {}: candidate={} is wider than current={}",
						arg_to_string(cx, arg),
						candidate_type,
						opt_type_to_string(&current_type)
					);
				}
				return Some(REJECT);
			}
			if candidate_type.contains_type_variable() {
				// reject unknown type vars
				let mth = update_info.get_mth();
				let type_utils: TypeUtils = *cx.root.get_type_utils();
				let unknown_type_var: Option<ArgType> =
					type_utils.check_for_unknown_type_vars(&mut *cx.root, mth, candidate_type);
				if let Some(unknown_type_var) = unknown_type_var {
					if consts::DEBUG_TYPE_INFERENCE {
						tracing::debug!(
							"Type rejected for {}: candidate: '{}' has unknown type var: '{}'",
							arg_to_string(cx, arg),
							candidate_type,
							unknown_type_var
						);
					}
					return Some(REJECT);
				}
			}
		}
		None
	}

	fn update_type_for_ssa_var(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		ssa_var: SsaVarId,
		candidate_type: &ArgType,
	) -> Option<TypeUpdateResult> {
		// JAVA: TypeInfo typeInfo = ssaVar.getTypeInfo(); — its bounds are read below.
		let immutable_type: Option<ArgType> = SSAVar::get_immutable_type(cx, ssa_var);
		if let Some(immutable_type) = &immutable_type {
			if immutable_type != candidate_type {
				if consts::DEBUG_TYPE_INFERENCE {
					tracing::info!(
						"Reject change immutable type {} to {} for {}",
						immutable_type,
						candidate_type,
						SSAVar::to_jstring(cx, ssa_var)
					);
				}
				return Some(REJECT);
			}
		}
		// JAVA: inBounds(updateInfo, ssaVar, typeInfo.getBounds(), candidateType) — iterates the live
		// set; both borrows of `cx` are shared, and each element is converted when it is reached.
		// PORTING.md 31 b) C10: walked by index over the live set (one element at a time; the
		// dynamic bounds take `&mut Ctx` and never modify the bounds set), not copied first.
		let in_bounds = {
			self.in_bounds_type_update_info_ssa_var_set_arg_type(cx, update_info, ssa_var, candidate_type)
		};
		if !in_bounds {
			return Some(REJECT);
		}
		// JAVA: the callback's iterator walks ssaVar.getUseList(), which type update never modifies:
		// it reads the live list (24f C1).
		let update_callback = ArgsListUpdateCallback::new(
			self.clone(),
			ArgsSource::UseList(ssa_var),
			candidate_type.clone(),
			true,
		);
		update_callback.get_ref().set_final_result_callback(Some(lambda_callback(move |cx, final_update_info, result| {
			if result == REJECT {
				// rollback update for all registers in current SSA var
				let assign = SSAVar::get_assign(cx, ssa_var);
				final_update_info.rollback_update(assign);
				// rollbackUpdate changes only the update info: borrow the live list (24f C1)
				for &use_arg in SSAVar::get_use_list(cx, ssa_var) {
					final_update_info.rollback_update(use_arg);
				}
			}
			Some(result)
		})));
		let assign = SSAVar::get_assign(cx, ssa_var);
		let callback: Shared<dyn ITypeUpdateCallback> = update_callback.upcast(|a| a as _);
		self.queue_direct_type_update(cx, update_info, assign, candidate_type, Some(callback))
	}

	fn request_update(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		arg: ArgId,
		candidate_type: &ArgType,
	) -> Option<TypeUpdateResult> {
		let processed = update_info.is_processed(arg);
		if processed {
			return Some(CHANGED);
		}
		update_info.request_update(cx, arg, candidate_type.clone());
		let insn = match InsnArg::get_parent_insn(cx, arg) {
			None => return Some(SAME),
			Some(insn) => insn,
		};
		let insn_type: InsnType = InsnNode::get_type(cx, insn);
		let listener = match self.listener_registry[insn_type.ordinal()] {
			None => return Some(CHANGED),
			Some(listener) => listener,
		};
		if consts::DEBUG_TYPE_INFERENCE {
			tracing::debug!(
				"Run listener for insn: {}, arg: {}, type: {}",
				insn_type.name(),
				arg_to_string(cx, arg),
				candidate_type
			);
		}
		listener(self, cx, update_info, insn, arg, candidate_type)
	}

	/// Java package-private `boolean inBounds(Set<ITypeBound> bounds, ArgType candidateType)`.
	///
	/// Takes `cx`: `ITypeBound.getType()` reads body IR (`insn.getArg(0).getType()`, ...).
	pub(crate) fn in_bounds_set_arg_type(
		&self,
		cx: &mut Ctx<'_>,
		bounds: &TypeBounds,
		candidate_type: &ArgType,
	) -> bool {
		for key in bounds.iter() {
			let bound = type_bound_of(key);
			let bound = bound.get_ref();
			// Java null is real: TypeBoundInvokeAssign.getReturnType returns null (PORTING.md 14c).
			// JAVA: bound.getType() — cx-carrying form (dynamic bounds read body IR, see i_type_bound.rs).
			let bound_type: Option<ArgType> = bound.get_type_cx(cx);
			if let Some(bound_type) = bound_type {
				if !self.check_bound(&*cx.root, candidate_type, &*bound, &bound_type) {
					return false;
				}
			}
		}
		true
	}

	/// PORTING.md 31 b) C2(b): Java `inBounds(Set<ITypeBound> bounds, ArgType candidateType)` with
	/// each `bound.getType()` already computed once for the whole `TypeSearch.fillTypeCandidates`
	/// call (`bounds` holds the bounds in the set's iteration order with their types). Same checks in
	/// the same order as `in_bounds_set_arg_type`; the types are loop invariants there: `getType()`
	/// reads IR and root state that nothing in the fill call changes, and its only side effect (the
	/// first `replaceClassGenerics` storing a class's `ClassTypeVarsAttr`) happened in the fill call's
	/// first `getType()` pass already.
	pub(crate) fn in_bounds_hoisted(&self, root: &RootNode, bounds: &[HoistedBound], candidate_type: &ArgType) -> bool {
		for b in bounds {
			// Java's null skip (TypeBoundInvokeAssign.getReturnType may return null, PORTING.md 14c)
			// cannot be reached here: a null type already threw in the fill call's first pass.
			if !self.check_bound_enum(root, candidate_type, b.bound, &b.type_) {
				return false;
			}
		}
		true
	}

	/// Java `private boolean inBounds(TypeUpdateInfo updateInfo, SSAVar ssaVar, Set<ITypeBound> bounds,
	/// ArgType candidateType)`. `cx` is `&mut`: `ITypeBoundDynamic.getType(updateInfo)` may resolve
	/// generics through the root caches; `bounds` (`ssaVar.getTypeInfo().getBounds()`) is walked by
	/// index, each element taken when it is reached (PORTING.md 31 b) C10).
	fn in_bounds_type_update_info_ssa_var_set_arg_type(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		ssa_var: SsaVarId,
		candidate_type: &ArgType,
	) -> bool {
		let mut index = 0usize;
		loop {
			let Some(key) = SSAVar::get_type_info(cx, ssa_var).get_bounds().as_slice().get(index) else {
				break;
			};
			let bound = type_bound_of(key);
			index += 1;
			let bound = bound.get_ref();
			let bound_type: Option<ArgType>;
			// JAVA: updateInfo != null — always true (only caller passes its non-null updateInfo)
			if let Some(dynamic) = as_type_bound_dynamic(&*bound) {
				bound_type = Some(dynamic.get_type_type_update_info(cx, update_info));
			} else {
				// JAVA: bound.getType() — cx-carrying form (see i_type_bound.rs).
				bound_type = bound.get_type_cx(cx);
			}
			// Java null is real: TypeBoundInvokeAssign.getReturnType returns null (PORTING.md 14c).
			let bound_type = match bound_type {
				None => continue,
				Some(bound_type) => bound_type,
			};
			if !self.check_bound(&*cx.root, candidate_type, &*bound, &bound_type) {
				if consts::DEBUG_TYPE_INFERENCE {
					let ssa_var_str = SSAVar::to_jstring(cx, ssa_var);
					let bound_str = type_bound_to_string(cx, &*bound);
					tracing::debug!(
						"Reject type '{}' for {} by bound: {} from {}",
						candidate_type,
						ssa_var_str,
						bound_type,
						bound_str
					);
				}
				return false;
			}
		}
		true
	}

	fn check_bound(&self, root: &RootNode, candidate_type: &ArgType, bound: &dyn ITypeBound, bound_type: &ArgType) -> bool {
		self.check_bound_enum(root, candidate_type, bound.get_bound(), bound_type)
	}

	/// `checkBound` with `bound.getBound()` read by the caller (the method reads nothing else from
	/// `bound`).
	pub(crate) fn check_bound_enum(
		&self,
		root: &RootNode,
		candidate_type: &ArgType,
		bound_enum: BoundEnum,
		bound_type: &ArgType,
	) -> bool {
		let compare_result = self.comparator.get_ref().compare_types_arg_type_arg_type(root, candidate_type, bound_type);
		match compare_result {
			TypeCompareEnum::EQUAL => true,

			TypeCompareEnum::WIDER => bound_enum != BoundEnum::USE,

			TypeCompareEnum::NARROW => {
				if bound_enum == BoundEnum::ASSIGN {
					return !bound_type.is_type_known() && self.check_assign_for_unknown(bound_type, candidate_type);
				}
				true
			}

			TypeCompareEnum::WIDER_BY_GENERIC | TypeCompareEnum::NARROW_BY_GENERIC => {
				// allow replace object to same object with known generic type
				// due to incomplete information about external methods and fields
				true
			}

			TypeCompareEnum::CONFLICT | TypeCompareEnum::CONFLICT_BY_GENERIC => false,

			TypeCompareEnum::UNKNOWN => {
				tracing::warn!("Can't compare types, unknown hierarchy: {} and {}", candidate_type, bound_type);
				self.comparator.get_ref().compare_types_arg_type_arg_type(root, candidate_type, bound_type);
				true
			} // JAVA: default: throw new JadxRuntimeException("Not processed type compare enum: " + compareResult);
			  // unreachable — the match is exhaustive over TypeCompareEnum.
		}
	}

	fn check_assign_for_unknown(&self, bound_type: &ArgType, candidate_type: &ArgType) -> bool {
		if bound_type.same(&arg_type::UNKNOWN) {
			return true;
		}
		let candidate_array = candidate_type.is_array();
		if bound_type.is_array() && candidate_array {
			return self.check_assign_for_unknown(
				&bound_type.get_array_element().expect("NPE: array element is null"),
				&candidate_type.get_array_element().expect("NPE: array element is null"),
			);
		}
		if candidate_array && bound_type.contains(PrimitiveType::ARRAY) {
			return true;
		}
		if candidate_type.is_object() && bound_type.contains(PrimitiveType::OBJECT) {
			return true;
		}
		if candidate_type.is_primitive()
			&& bound_type.contains(candidate_type.get_primitive_type().expect("NPE: primitive type is null"))
		{
			return true;
		}
		false
	}

	fn init_listener_registry() -> Arc<[Option<TypeListenerFn>]> {
		// JAVA: new EnumMap<>(InsnType.class)
		let mut registry: Vec<Option<TypeListenerFn>> = vec![None; InsnType::VALUES.len()];
		registry[InsnType::CONST.ordinal()] = Some(TypeUpdate::same_first_arg_listener);
		registry[InsnType::MOVE.ordinal()] = Some(TypeUpdate::move_listener);
		registry[InsnType::PHI.ordinal()] = Some(TypeUpdate::all_same_listener);
		registry[InsnType::AGET.ordinal()] = Some(TypeUpdate::array_get_listener);
		registry[InsnType::APUT.ordinal()] = Some(TypeUpdate::array_put_listener);
		registry[InsnType::IF.ordinal()] = Some(TypeUpdate::if_listener);
		registry[InsnType::ARITH.ordinal()] = Some(TypeUpdate::arith_listener);
		registry[InsnType::NEG.ordinal()] = Some(TypeUpdate::suggest_all_same_listener);
		registry[InsnType::NOT.ordinal()] = Some(TypeUpdate::suggest_all_same_listener);
		registry[InsnType::CHECK_CAST.ordinal()] = Some(TypeUpdate::check_cast_listener);
		registry[InsnType::INVOKE.ordinal()] = Some(TypeUpdate::invoke_listener);
		registry[InsnType::CONSTRUCTOR.ordinal()] = Some(TypeUpdate::invoke_listener);
		Arc::from(registry)
	}

	fn invoke_listener(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		insn: InsnId,
		arg: ArgId,
		candidate_type: &ArgType,
	) -> Option<TypeUpdateResult> {
		// JAVA: BaseInvokeNode invoke = (BaseInvokeNode) insn; — the BaseInvokeNode accessors
		// below check the kind (ClassCastException otherwise).
		let invoke: InsnId = insn;
		if is_assign(cx, invoke, arg) {
			// TODO: implement backward type propagation (from result to instance)
			return Some(SAME);
		}
		if BaseInvokeNode::get_instance_arg(cx, invoke) == Some(arg) {
			// JAVA: root.getMethodUtils().getMethodDetails(invoke) — MethodUtils is stateless, clone it
			// to release the `cx.root` borrow before passing `&mut cx`.
			let method_utils = cx.root.get_method_utils().clone();
			let method_details = method_utils.get_method_details_base_invoke_node(cx, invoke);
			let method_details = match method_details {
				None => return Some(SAME),
				Some(method_details) => method_details,
			};
			let mth = update_info.get_mth();
			let type_utils: TypeUtils = *cx.root.get_type_utils();
			let known_type_vars: HashSet<ArgType> = type_utils.get_known_type_vars_at_method(&mut *cx.root, mth);
			let type_vars_map: HashMap<ArgType, ArgType> =
				type_utils.get_type_variables_mapping(&mut *cx.root, candidate_type);

			let return_type: ArgType = i_method_details::get_return_type(&*cx.root, &method_details);
			let arg_types: Vec<ArgType> = i_method_details::get_arg_types(&*cx.root, &method_details);
			let args_count = arg_types.len() as i32;

			let get_return_type: ReturnTypeSupplier;
			let get_arg_type: ArgTypeFunction;
			if type_vars_map.is_empty() {
				// generics can't be resolved => use as is
				get_return_type = Box::new(move |_cx| Some(return_type.clone()));
				get_arg_type = Box::new(move |_cx, arg_num| Some(arg_types[arg_num as usize].clone()));
			} else {
				// resolve types before apply
				get_return_type = Box::new(move |cx| {
					cx.root.get_type_utils().replace_type_variables_using_map(&return_type, &type_vars_map)
				});
				let instance_type = candidate_type.clone();
				// JAVA: root.getTypeUtils().replaceClassGenerics(candidateType, argTypes.get(argNum)) —
				// caches class type vars on the root, so it needs `&mut RootNode` (ArgTypeFunction
				// must receive `&mut Ctx`, see invoke_update_callback.rs).
				get_arg_type = Box::new(move |cx, arg_num| {
					let type_utils: TypeUtils = *cx.root.get_type_utils();
					type_utils.replace_class_generics_arg_type_arg_type(
						&mut *cx.root,
						&instance_type,
						&arg_types[arg_num as usize],
					)
				});
			}
			let callback = InvokeUpdateCallback::new(
				self.clone(),
				invoke,
				args_count,
				known_type_vars,
				get_return_type,
				get_arg_type,
			);
			return callback.get_ref().run_queue(cx, update_info);
		}
		Some(SAME)
	}

	fn same_first_arg_listener(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		insn: InsnId,
		arg: ArgId,
		candidate_type: &ArgType,
	) -> Option<TypeUpdateResult> {
		let change_arg: Option<ArgId> =
			if is_assign(cx, insn, arg) { Some(InsnNode::get_arg(cx, insn, 0)) } else { InsnNode::get_result(cx, insn) };
		let has_update = match change_arg {
			Some(change_arg) => update_info.has_update_with_type(change_arg, candidate_type),
			None => false,
		};
		if has_update {
			return Some(CHANGED);
		}
		// Java passes the null `changeArg` on: queueTypeUpdate -> verifyType throws at `arg.getType()`.
		let change_arg = change_arg.expect(
			"NullPointerException: Cannot invoke \"jadx.core.dex.instructions.args.InsnArg.getType()\" because \"arg\" is null",
		);
		self.queue_type_update(cx, update_info, change_arg, candidate_type, None)
	}

	fn move_listener(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		insn: InsnId,
		arg: ArgId,
		candidate_type: &ArgType,
	) -> Option<TypeUpdateResult> {
		let result_arg = InsnNode::get_result(cx, insn);
		if result_arg.is_none() {
			return Some(CHANGED);
		}
		let assign_changed = is_assign(cx, insn, arg);
		let change_arg: ArgId = if assign_changed { InsnNode::get_arg(cx, insn, 0) } else { result_arg.unwrap() };

		// allow result to be wider
		let change_arg_type = InsnArg::get_type(cx, change_arg);
		let cmp = self.comparator.get_ref().compare_types_arg_type_arg_type(
			&*cx.root,
			candidate_type,
			change_arg_type.as_ref().expect("NPE: arg type is null"),
		);
		let correct_type = cmp.is_equal() || (if assign_changed { cmp.is_wider() } else { cmp.is_narrow() });

		let cb_candidate_type = candidate_type.clone();
		let callback = lambda_callback(move |cx, _update_info, result| {
			if result == SAME && !correct_type {
				if consts::DEBUG_TYPE_INFERENCE {
					tracing::debug!(
						"Move insn types mismatch: {} -> {}, change arg: {}, insn: {}",
						cb_candidate_type,
						opt_type_to_string(&InsnArg::get_type(cx, change_arg)),
						arg_to_string(cx, change_arg),
						InsnNode::to_jstring(cx, insn)
					);
				}
				return Some(REJECT);
			}
			if result == REJECT && correct_type {
				return Some(CHANGED);
			}
			Some(result)
		});
		self.queue_type_update(cx, update_info, change_arg, candidate_type, Some(callback))
	}

	/// All args must have same types
	fn all_same_listener(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		insn: InsnId,
		arg: ArgId,
		candidate_type: &ArgType,
	) -> Option<TypeUpdateResult> {
		if !is_assign(cx, insn, arg) {
			let result_arg = InsnNode::get_result(cx, insn).expect("NPE: insn result is null");
			return self.queue_type_update(cx, update_info, result_arg, candidate_type, None);
		}
		// update args with same type
		let update_callback =
			ArgsListUpdateCallback::new(self.clone(), ArgsSource::ArgList(insn), candidate_type.clone(), false);
		update_callback.get_ref().set_args_filter(Some(Box::new(move |a: ArgId| a != arg)));
		update_callback.get_ref().run_first_queue(cx, update_info)
	}

	fn arith_listener(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		insn: InsnId,
		arg: ArgId,
		candidate_type: &ArgType,
	) -> Option<TypeUpdateResult> {
		// JAVA: ArithNode arithInsn = (ArithNode) insn; — ArithNode::get_op checks the kind.
		if candidate_type.same(&arg_type::BOOLEAN) && ArithNode::get_op(cx, insn).is_bit_op() {
			// force all args to boolean
			return self.all_same_listener(cx, update_info, insn, arg, candidate_type);
		}
		self.suggest_all_same_listener(cx, update_info, insn, arg, candidate_type)
	}

	/// Try to set candidate type to all args, don't fail on reject
	fn suggest_all_same_listener(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		insn: InsnId,
		arg: ArgId,
		candidate_type: &ArgType,
	) -> Option<TypeUpdateResult> {
		let update_callback =
			ArgsListUpdateCallback::new(self.clone(), ArgsSource::ArgList(insn), candidate_type.clone(), false);
		update_callback.get_ref().set_args_filter(Some(Box::new(move |a: ArgId| a != arg)));
		update_callback.get_ref().set_ignore_reject(true);
		if !is_assign(cx, insn, arg) {
			let result_arg = InsnNode::get_result(cx, insn);
			if let Some(result_arg) = result_arg {
				// start with result
				let callback: Shared<dyn ITypeUpdateCallback> = update_callback.upcast(|a| a as _);
				return self.queue_type_update(cx, update_info, result_arg, candidate_type, Some(callback));
			}
		}
		// start with first arg
		update_callback.get_ref().run_first_queue(cx, update_info)
	}

	fn check_cast_listener(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		insn: InsnId,
		arg: ArgId,
		candidate_type: &ArgType,
	) -> Option<TypeUpdateResult> {
		// JAVA: IndexInsnNode checkCast = (IndexInsnNode) insn; — IndexInsnNode::get_index checks the kind.
		let check_cast: InsnId = insn;
		if is_assign(cx, insn, arg) {
			let insn_arg = InsnNode::get_arg(cx, insn, 0);
			return self.queue_type_update(
				cx,
				update_info,
				insn_arg,
				candidate_type,
				Some(lambda_callback(|_cx, _update_info, r| if r == REJECT { Some(SAME) } else { Some(r) })),
			);
		}
		let cast_type: ArgType = match IndexInsnNode::get_index(cx, check_cast) {
			InsnIndex::Type(t) => t.clone(),
			_ => panic!("ClassCastException: IndexInsnNode index is not an ArgType"),
		};
		let res = self.comparator.get_ref().compare_types_arg_type_arg_type(&*cx.root, candidate_type, &cast_type);
		if res == TypeCompareEnum::CONFLICT {
			// allow casting one interface to another
			if !self.is_interfaces(&*cx.root, candidate_type, &cast_type) {
				return Some(REJECT);
			}
		}
		if res == TypeCompareEnum::CONFLICT_BY_GENERIC {
			if !cx.body().insns[insn].contains_a_flag(AFlag::SOFT_CAST) {
				return Some(REJECT);
			}
		}
		if res == TypeCompareEnum::NARROW_BY_GENERIC && candidate_type.contains_generic() {
			// propagate generic type to result
			let result_arg = InsnNode::get_result(cx, check_cast).expect("NPE: check-cast result is null");
			return self.queue_type_update(cx, update_info, result_arg, candidate_type, None);
		}
		let first_arg = InsnNode::get_arg(cx, check_cast, 0);
		let current_type: Option<ArgType> = InsnArg::get_type(cx, first_arg);
		if Some(candidate_type) == current_type.as_ref() { Some(SAME) } else { Some(CHANGED) }
	}

	fn is_interfaces(&self, root: &RootNode, first_type: &ArgType, second_type: &ArgType) -> bool {
		if !first_type.is_object() || !second_type.is_object() {
			return false;
		}
		let first_cls = root.get_clsp().get_cls_details(first_type);
		let second_cls = root.get_clsp().get_cls_details(second_type);
		if let Some(first_cls) = first_cls {
			if !ClspClass::is_interface(root, first_cls) {
				return false;
			}
		}
		if let Some(second_cls) = second_cls {
			if !ClspClass::is_interface(root, second_cls) {
				return false;
			}
		}
		let (first_cls, second_cls) = match (first_cls, second_cls) {
			(Some(f), Some(s)) => (f, s),
			_ => return true,
		};
		ClspClass::is_interface(root, second_cls) && ClspClass::is_interface(root, first_cls)
	}

	fn array_get_listener(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		insn: InsnId,
		arg: ArgId,
		candidate_type: &ArgType,
	) -> Option<TypeUpdateResult> {
		if is_assign(cx, insn, arg) {
			let arr_arg = InsnNode::get_arg(cx, insn, 0);
			let comparator = self.comparator.clone();
			let cb_candidate_type = candidate_type.clone();
			let callback = lambda_callback(move |cx, _update_info, result| {
				if result == REJECT {
					let first = InsnNode::get_arg(cx, insn, 0);
					let arr_type = InsnArg::get_type(cx, first).expect("NPE: arg type is null");
					if arr_type.is_type_known()
						&& arr_type.is_array()
						&& arr_type.get_array_element().expect("NPE: array element is null").is_primitive()
					{
						let comp_result = comparator.get_ref().compare_types_arg_type_arg_type(
							&*cx.root,
							&cb_candidate_type,
							&arr_type.get_array_element().expect("NPE: array element is null"),
						);
						if comp_result == TypeCompareEnum::WIDER {
							// allow implicit upcast for primitive types (int a = byteArr[n])
							return Some(CHANGED);
						}
					}
				}
				Some(result)
			});
			return self.queue_type_update(
				cx,
				update_info,
				arr_arg,
				&arg_type::array_arg_type(candidate_type),
				Some(callback),
			);
		}
		let arr_arg = InsnNode::get_arg(cx, insn, 0);
		if arr_arg == arg {
			let array_element = match candidate_type.get_array_element() {
				None => return Some(REJECT),
				Some(array_element) => array_element,
			};
			let comparator = self.comparator.clone();
			let cb_array_element = array_element.clone();
			let callback = lambda_callback(move |cx, _update_info, result| {
				if result == REJECT {
					let res = InsnNode::get_result(cx, insn).expect("NPE: insn result is null");
					let res_type = InsnArg::get_type(cx, res).expect("NPE: arg type is null");
					if res_type.is_type_known() && res_type.is_primitive() {
						let comp_result =
							comparator.get_ref().compare_types_arg_type_arg_type(&*cx.root, &res_type, &cb_array_element);
						if comp_result == TypeCompareEnum::WIDER {
							// allow implicit upcast for primitive types (int a = byteArr[n])
							return Some(CHANGED);
						}
					}
				}
				Some(result)
			});
			let result_arg = InsnNode::get_result(cx, insn).expect("NPE: insn result is null");
			return self.queue_type_update(cx, update_info, result_arg, &array_element, Some(callback));
		}
		// index argument
		Some(SAME)
	}

	fn array_put_listener(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		insn: InsnId,
		arg: ArgId,
		candidate_type: &ArgType,
	) -> Option<TypeUpdateResult> {
		let arr_arg = InsnNode::get_arg(cx, insn, 0);
		let put_arg = InsnNode::get_arg(cx, insn, 2);
		if arr_arg == arg {
			let array_element = match candidate_type.get_array_element() {
				None => return Some(REJECT),
				Some(array_element) => array_element,
			};
			let comparator = self.comparator.clone();
			let cb_array_element = array_element.clone();
			let callback = lambda_callback(move |cx, _update_info, result| {
				if result == REJECT {
					let put_type = InsnArg::get_type(cx, put_arg).expect("NPE: arg type is null");
					if put_type.is_type_known() {
						let comp_result =
							comparator.get_ref().compare_types_arg_type_arg_type(&*cx.root, &cb_array_element, &put_type);
						if comp_result == TypeCompareEnum::WIDER || comp_result == TypeCompareEnum::WIDER_BY_GENERIC {
							// allow wider result (i.e. allow put any objects in Object[] or byte in int[])
							return Some(CHANGED);
						}
					}
				}
				Some(result)
			});
			return self.queue_type_update(cx, update_info, put_arg, &array_element, Some(callback));
		}
		if arr_arg == put_arg {
			return self.queue_type_update(cx, update_info, arr_arg, &arg_type::array_arg_type(candidate_type), None);
		}
		// index
		Some(SAME)
	}

	fn if_listener(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		insn: InsnId,
		arg: ArgId,
		candidate_type: &ArgType,
	) -> Option<TypeUpdateResult> {
		let first_arg = InsnNode::get_arg(cx, insn, 0);
		let second_arg = InsnNode::get_arg(cx, insn, 1);
		let update_arg = if first_arg == arg { second_arg } else { first_arg };
		let cb_candidate_type = candidate_type.clone();
		let callback = lambda_callback(move |cx, _update_info, result| {
			if result == REJECT {
				// soft checks for objects and array - exact type not compared
				let update_arg_type = InsnArg::get_type(cx, update_arg).expect("NPE: arg type is null");
				if cb_candidate_type.is_object() && update_arg_type.can_be_object() {
					return Some(SAME);
				}
				if cb_candidate_type.is_array() && update_arg_type.can_be_array() {
					return Some(SAME);
				}
				if cb_candidate_type.is_primitive() {
					if update_arg_type.can_be_primitive(
						cb_candidate_type.get_primitive_type().expect("NPE: primitive type is null"),
					) {
						return Some(SAME);
					}
					if update_arg_type.is_type_known() && cb_candidate_type.get_reg_count() == update_arg_type.get_reg_count() {
						return Some(SAME);
					}
				}
			}
			Some(result)
		});
		self.queue_type_update(cx, update_info, update_arg, candidate_type, Some(callback))
	}

	pub fn get_type_compare(&self) -> Shared<TypeCompare> {
		self.comparator.clone()
	}
}

/// Java `private static TypeUpdateResult processCallbacks(TypeUpdateInfo updateInfo, TypeUpdateResult result)`.
fn process_callbacks(
	cx: &mut Ctx<'_>,
	update_info: &mut TypeUpdateInfo,
	result: TypeUpdateResult,
) -> Option<TypeUpdateResult> {
	let mut current: Option<TypeUpdateResult> = Some(result);
	loop {
		let cb_req = update_info.poll_next_callback();
		let cb_req = match cb_req {
			None => return current,
			Some(cb_req) => cb_req,
		};
		let callback: Shared<dyn ITypeUpdateCallback> =
			cb_req.get_callback().expect("NPE: Objects.requireNonNull(callback)");
		current = run_callback(cx, update_info, &callback, current.expect("NPE: callback result is null"));
		match current {
			None => {
				// no result, put callback back into queue
				// so it can be executed once result is calculated
				update_info.save_callback(cb_req);
				return None;
			}
			Some(REJECT) => {
				update_info.rollback_update(cb_req.get_arg());
			}
			Some(_) => {}
		}
		// proceed to next callback
	}
}

/// Java `private static boolean isAssign(InsnNode insn, InsnArg arg)`.
fn is_assign(cx: &Ctx<'_>, insn: InsnId, arg: ArgId) -> bool {
	InsnNode::get_result(cx, insn) == Some(arg)
}

/// Element of `TypeInfo.bounds` (`TypeBounds`) as the Java `ITypeBound` object.
/// `TypeBoundKey` (i_type_bound.rs) wraps the `Shared<dyn ITypeBound>` handle; `bound()` returns it.
fn type_bound_of(key: &TypeBoundKey) -> Shared<dyn ITypeBound> {
	key.bound().clone()
}

/// Java `bound instanceof ITypeBoundDynamic` + cast on a `dyn ITypeBound`.
/// Uses the `ITypeBound::as_dynamic` downcast hook (default `None`, overridden by the four
/// `ITypeBoundDynamic` implementors).
fn as_type_bound_dynamic(bound: &dyn ITypeBound) -> Option<&dyn ITypeBoundDynamic> {
	bound.as_dynamic()
}

/// Java `"" + bound` on an `ITypeBound` (string concatenation calls its `toString()`).
/// `&mut Ctx`: the dynamic bounds' `toString()` call `getType()` (see `ITypeBound::java_to_string_cx`).
fn type_bound_to_string(cx: &mut Ctx<'_>, bound: &dyn ITypeBound) -> JStr {
	bound.java_to_string_cx(cx)
}
