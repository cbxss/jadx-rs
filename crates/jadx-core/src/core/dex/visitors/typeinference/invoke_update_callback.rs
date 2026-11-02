// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/InvokeUpdateCallback.java

use std::cell::{Cell, RefCell};

use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::base_invoke_node::BaseInvokeNode;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::visitors::typeinference::i_type_update_callback::ITypeUpdateCallback;
use crate::core::dex::visitors::typeinference::type_compare_enum::TypeCompareEnum;
use crate::core::dex::visitors::typeinference::type_update::TypeUpdate;
use crate::core::dex::visitors::typeinference::type_update_info::TypeUpdateInfo;
use crate::core::dex::visitors::typeinference::type_update_result::TypeUpdateResult;
use crate::core::dex::visitors::typeinference::type_update_result::TypeUpdateResult::{CHANGED, REJECT, SAME};
use crate::ir::context::Ctx;
use crate::ir::{ArgId, InsnId, Shared, WeakShared};
use crate::java::util::HashSet;

/// Java `Supplier<ArgType>` (OWNERSHIP.tsv `Box<dyn Fn/*Supplier<ArgType>*/>`); the suppliers built
/// in `TypeUpdate.invokeListener` read root data, so they receive the context. Returns `None` for
/// Java `null` (`TypeUtils.replaceTypeVariablesUsingMap` is `@Nullable`).
pub type ReturnTypeSupplier = Box<dyn Fn(&Ctx<'_>) -> Option<ArgType>>;
/// Java `Function<Integer, ArgType>` (OWNERSHIP.tsv `Box<dyn Fn/*Function<i32, ArgType>*/>`).
/// Receives `&mut Ctx`: `TypeUtils.replaceClassGenerics` caches `ClassTypeVarsAttr` on the root.
pub type ArgTypeFunction = Box<dyn Fn(&mut Ctx<'_>, i32) -> Option<ArgType>>;

/// Java `public class InvokeUpdateCallback implements ITypeUpdateCallback` (value class, identity
/// equality). Handles are `Shared<InvokeUpdateCallback>`; Java passes `this` on as the callback
/// (`runQueue`, `updateCallback` with `firstQueue`) and re-enters `updateCallback` while it is on
/// the stack, so mutable state lives in `Cell`/`RefCell` fields (`ITypeUpdateCallback` contract)
/// and the object keeps a handle to itself.
pub struct InvokeUpdateCallback {
	/// Java `private final TypeUpdate typeUpdate;`
	type_update: TypeUpdate,
	// JAVA: private final TypeUpdateInfo updateInfo; — passed to every call instead
	// (`&mut TypeUpdateInfo`, see ITypeUpdateCallback).
	/// Java `private final BaseInvokeNode invoke;`
	invoke: InsnId,
	/// Java `private final int argsCount;`
	args_count: i32,
	/// Java `private final Set<ArgType> knownTypeVars;`
	known_type_vars: HashSet<ArgType>,
	/// Java `private final Supplier<ArgType> getReturnType;`
	get_return_type: ReturnTypeSupplier,
	/// Java `private final Function<Integer, ArgType> getArgType;`
	get_arg_type: ArgTypeFunction,

	/// Java `private boolean isAssign;`
	is_assign: Cell<bool>,
	/// Java `private boolean allSame = true;`
	all_same: Cell<bool>,
	/// Java `private int currentArg = -1;`
	current_arg: Cell<i32>,

	/// Java `private InsnArg updateArg;`
	update_arg: Cell<Option<ArgId>>,
	/// Java `private ArgType updateType;`
	update_type: RefCell<Option<ArgType>>,
	/// Java `private boolean firstQueue = false;`
	first_queue: Cell<bool>,

	// JAVA: this — passed on as the `ITypeUpdateCallback` to `queueTypeUpdate`. Weak (PORTING.md
	// rule 13a): a strong self handle is an Arc cycle that never frees the callback.
	this_ref: WeakShared<InvokeUpdateCallback>,
}

impl InvokeUpdateCallback {
	/// Java `public InvokeUpdateCallback(TypeUpdate typeUpdate, TypeUpdateInfo updateInfo,
	/// BaseInvokeNode invoke, int argsCount, Set<ArgType> knownTypeVars,
	/// Supplier<ArgType> getReturnType, Function<Integer, ArgType> getArgType)`; `updateInfo` is
	/// passed to each call.
	pub fn new(
		type_update: TypeUpdate,
		invoke: InsnId,
		args_count: i32,
		known_type_vars: HashSet<ArgType>,
		get_return_type: ReturnTypeSupplier,
		get_arg_type: ArgTypeFunction,
	) -> Shared<InvokeUpdateCallback> {
		Shared::new_cyclic(|this| InvokeUpdateCallback {
			type_update,
			invoke,
			args_count,
			known_type_vars,
			get_return_type,
			get_arg_type,
			is_assign: Cell::new(false),
			all_same: Cell::new(true),
			current_arg: Cell::new(-1),
			update_arg: Cell::new(None),
			update_type: RefCell::new(None),
			first_queue: Cell::new(false),
			this_ref: this.clone(),
		})
	}

	fn self_cb(&self) -> Shared<dyn ITypeUpdateCallback> {
		self.this_ref.upgrade().upcast(|a| a as _)
	}

	fn current_update_arg(&self) -> ArgId {
		self.update_arg.get().expect("NPE: InvokeUpdateCallback.updateArg is null")
	}

	fn current_update_type(&self) -> ArgType {
		self.update_type.borrow().clone().expect("NPE: InvokeUpdateCallback.updateType is null")
	}

	/// Java `@Override public @Nullable TypeUpdateResult updateCallback(TypeUpdateResult result)`.
	fn update_callback_impl(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		result: TypeUpdateResult,
	) -> Option<TypeUpdateResult> {
		let mut result = result;
		loop {
			match result {
				CHANGED => {
					self.all_same.set(false);
				}

				REJECT => {
					let update_type = self.current_update_type();
					let update_arg_type = InsnArg::get_type(cx, self.current_update_arg())
						.expect("NPE: TypeCompare.compareTypes(updateType, updateArg.getType()) with null type");
					let compare: TypeCompareEnum = self
						.type_update
						.get_type_compare()
						.get()
						.compare_types_arg_type_arg_type(&*cx.root, &update_type, &update_arg_type);
					if if self.is_assign.get() { compare.is_wider() } else { compare.is_narrow() } {
						return Some(REJECT);
					}
				}
				_ => {}
			}
			if !self.get_next_arg(cx) {
				return Some(if self.all_same.get() { SAME } else { CHANGED });
			}
			let cb: Option<Shared<dyn ITypeUpdateCallback>>;
			if self.first_queue.get() {
				cb = Some(self.self_cb());
				self.first_queue.set(false);
			} else {
				cb = None;
			}
			let update_arg = self.current_update_arg();
			let update_type = self.current_update_type();
			match self.type_update.queue_type_update(cx, update_info, update_arg, &update_type, cb) {
				None => return None,
				Some(r) => result = r,
			}
		}
	}

	/// Java `public TypeUpdateResult runQueue()` (returns `null` when the update was queued).
	pub fn run_queue(&self, cx: &mut Ctx<'_>, update_info: &mut TypeUpdateInfo) -> Option<TypeUpdateResult> {
		self.first_queue.set(true);
		let mut result = SAME;
		let result_arg = InsnNode::get_result(cx, self.invoke);
		if let Some(result_arg) = result_arg {
			if !InsnArg::is_type_immutable(cx, result_arg) {
				let return_type = self.check_type(&self.known_type_vars, (self.get_return_type)(&*cx));
				if let Some(return_type) = return_type {
					self.update_arg.set(Some(result_arg));
					*self.update_type.borrow_mut() = Some(return_type);
					self.is_assign.set(true);
					self.first_queue.set(false);
					let update_arg = self.current_update_arg();
					let update_type = self.current_update_type();
					let cb = self.self_cb();
					match self.type_update.queue_type_update(cx, update_info, update_arg, &update_type, Some(cb)) {
						None => return None,
						Some(r) => result = r,
					}
				}
			}
		}
		self.update_callback_impl(cx, update_info, result)
	}

	/// Java `private boolean getNextArg()`.
	fn get_next_arg(&self, cx: &mut Ctx<'_>) -> bool {
		loop {
			self.current_arg.set(self.current_arg.get().wrapping_add(1));
			let i = self.current_arg.get();
			if i >= self.args_count {
				return false;
			}
			let arg_offset = BaseInvokeNode::get_first_arg_offset(cx, self.invoke);
			let invoke_arg = InsnNode::get_arg(cx, self.invoke, arg_offset.wrapping_add(i));
			if !InsnArg::is_type_immutable(cx, invoke_arg) {
				let arg_type = self.check_type(&self.known_type_vars, (self.get_arg_type)(cx, i));
				if let Some(arg_type) = arg_type {
					self.update_arg.set(Some(invoke_arg));
					*self.update_type.borrow_mut() = Some(arg_type);
					self.is_assign.set(false);
					return true;
				}
			}
		}
	}

	/// Java `private @Nullable ArgType checkType(Set<ArgType> knownTypeVars, @Nullable ArgType type)`.
	fn check_type(&self, known_type_vars: &HashSet<ArgType>, type_: Option<ArgType>) -> Option<ArgType> {
		let type_ = match type_ {
			None => return None,
			Some(type_) => type_,
		};
		if type_.is_wildcard() {
			return None;
		}
		if type_.contains_type_variable() {
			if known_type_vars.is_empty() {
				return None;
			}
			let has_unknown: Option<bool> = type_.visit_types(&mut |t: &ArgType| self.is_unknown(t));
			if has_unknown.is_some() {
				return None;
			}
		}
		Some(type_)
	}

	/// Java `private @Nullable Boolean isUnknown(ArgType t)`.
	fn is_unknown(&self, t: &ArgType) -> Option<bool> {
		if t.is_generic_type() && !self.known_type_vars.contains(t) {
			return Some(true);
		}
		None
	}
}

impl ITypeUpdateCallback for InvokeUpdateCallback {
	fn update_callback(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		result: TypeUpdateResult,
	) -> Option<TypeUpdateResult> {
		self.update_callback_impl(cx, update_info, result)
	}
}
