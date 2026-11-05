// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/typeinference/ArgsListUpdateCallback.java

use std::cell::{Cell, RefCell};

use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::visitors::typeinference::i_type_update_callback::ITypeUpdateCallback;
use crate::core::dex::visitors::typeinference::type_update::TypeUpdate;
use crate::core::dex::visitors::typeinference::type_update_info::TypeUpdateInfo;
use crate::core::dex::visitors::typeinference::type_update_result::TypeUpdateResult;
use crate::core::dex::visitors::typeinference::type_update_result::TypeUpdateResult::{CHANGED, REJECT, SAME};
use crate::ir::context::Ctx;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::ir::{ArgId, InsnId, Shared, SsaVarId, WeakShared};
use crate::java::JStr;

/// Java `Predicate<T>` with `T extends InsnArg` (every `T` is an `ArgId`).
pub type ArgsFilter = Box<dyn Fn(ArgId) -> bool>;

/// Type update callback to set same type for args from list.
///
/// Java `public class ArgsListUpdateCallback<T extends InsnArg> implements ITypeUpdateCallback`
/// (value class, identity equality). Handles are `Shared<ArgsListUpdateCallback>`; Java passes
/// `this` on as the callback (`queueUpdate`, `cb = this`) and re-enters `updateCallback` while it
/// is on the stack, so mutable state lives in `Cell`/`RefCell` fields (`ITypeUpdateCallback`
/// contract) and the object keeps a weak handle to itself (PORTING.md rule 13a: a strong one
/// would be an Arc cycle that keeps the callback alive forever).
pub struct ArgsListUpdateCallback {
	/// Java `private final TypeUpdate typeUpdate;`
	type_update: TypeUpdate,
	// JAVA: private final TypeUpdateInfo updateInfo; — passed to every call instead
	// (`&mut TypeUpdateInfo`, see ITypeUpdateCallback).
	/// Java `private final Iterator<T> argsIterator;` — index cursor over the list given to the
	/// constructor (OWNERSHIP.tsv `/*index cursor*/`). The list is the live owner's list, read
	/// through `cx` at each step like Java's iterator (type update never modifies it), not a copy
	/// (PORTING.md 24f C1).
	args: ArgsSource,
	args_cursor: Cell<usize>,
	/// Java `private final ArgType candidateType;`
	candidate_type: ArgType,
	/// Java `private final boolean direct;`
	direct: bool,

	/// Java `private @Nullable Predicate<T> argsFilter;`
	args_filter: RefCell<Option<ArgsFilter>>,
	/// Java `private @Nullable ITypeUpdateCallback finalResultCallback;`
	final_result_callback: RefCell<Option<Shared<dyn ITypeUpdateCallback>>>,
	/// Java `private boolean ignoreReject = false;`
	ignore_reject: Cell<bool>,

	/// Java `private boolean allSame = true;`
	all_same: Cell<bool>,
	/// Java `private boolean firstQueue = false;`
	first_queue: Cell<bool>,

	// JAVA: this — passed on as the `ITypeUpdateCallback` in `queueUpdate`.
	this_ref: WeakShared<ArgsListUpdateCallback>,
}

/// The live list an `ArgsListUpdateCallback` iterates (Java passes the list object itself).
#[derive(Clone, Copy)]
pub enum ArgsSource {
	/// `ssaVar.getUseList()`
	UseList(SsaVarId),
	/// `insn.getArgList()`
	ArgList(InsnId),
}

impl ArgsSource {
	fn list<'a>(self, cx: &'a Ctx<'_>) -> &'a [ArgId] {
		match self {
			ArgsSource::UseList(var) => SSAVar::get_use_list(cx, var),
			ArgsSource::ArgList(insn) => InsnNode::get_arg_list(cx, insn),
		}
	}
}

impl ArgsListUpdateCallback {
	/// Java `public ArgsListUpdateCallback(TypeUpdate typeUpdate, TypeUpdateInfo updateInfo,
	/// List<T> args, ArgType candidateType, boolean direct)`; `updateInfo` is passed to each call.
	pub fn new(
		type_update: TypeUpdate,
		args: ArgsSource,
		candidate_type: ArgType,
		direct: bool,
	) -> Shared<ArgsListUpdateCallback> {
		Shared::new_cyclic(|this| ArgsListUpdateCallback {
			type_update,
			// JAVA: this.argsIterator = args.iterator();
			args,
			args_cursor: Cell::new(0),
			candidate_type,
			direct,
			args_filter: RefCell::new(None),
			final_result_callback: RefCell::new(None),
			ignore_reject: Cell::new(false),
			all_same: Cell::new(true),
			first_queue: Cell::new(false),
			this_ref: this.clone(),
		})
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
			if !self.ignore_reject.get() {
				if result == REJECT {
					return self.final_result(cx, update_info, result);
				}
			}
			if result != SAME {
				self.all_same.set(false);
			}
			let next = self.get_next_arg(cx);
			let next = match next {
				None => {
					return self.final_result(cx, update_info, if self.all_same.get() { SAME } else { CHANGED });
				}
				Some(next) => next,
			};
			match self.queue_update(cx, update_info, next) {
				None => {
					// keep this callback
					return None;
				}
				Some(r) => result = r,
			}
		}
	}

	/// Java `private @Nullable TypeUpdateResult queueUpdate(T next)`.
	fn queue_update(&self, cx: &mut Ctx<'_>, update_info: &mut TypeUpdateInfo, next: ArgId) -> Option<TypeUpdateResult> {
		let cb: Option<Shared<dyn ITypeUpdateCallback>>;
		if self.first_queue.get() {
			cb = Some(self.this_ref.upgrade().upcast(|a| a as _));
			self.first_queue.set(false);
		} else {
			cb = None;
		}
		if self.direct {
			return self.type_update.queue_direct_type_update(cx, update_info, next, &self.candidate_type, cb);
		}
		self.type_update.queue_type_update(cx, update_info, next, &self.candidate_type, cb)
	}

	/// Java `public @Nullable TypeUpdateResult runFirstQueue()`.
	pub fn run_first_queue(&self, cx: &mut Ctx<'_>, update_info: &mut TypeUpdateInfo) -> Option<TypeUpdateResult> {
		self.first_queue.set(true);
		self.update_callback_impl(cx, update_info, SAME)
	}

	/// Java `public void setFinalResultCallback(@Nullable ITypeUpdateCallback finalResultCallback)`.
	pub fn set_final_result_callback(&self, final_result_callback: Option<Shared<dyn ITypeUpdateCallback>>) {
		*self.final_result_callback.borrow_mut() = final_result_callback;
	}

	/// Java `public void setArgsFilter(@Nullable Predicate<T> argsFilter)`.
	pub fn set_args_filter(&self, args_filter: Option<ArgsFilter>) {
		*self.args_filter.borrow_mut() = args_filter;
	}

	/// Java `public void setIgnoreReject(boolean ignoreReject)`.
	pub fn set_ignore_reject(&self, ignore_reject: bool) {
		self.ignore_reject.set(ignore_reject);
	}

	/// Java `private @Nullable TypeUpdateResult finalResult(TypeUpdateResult result)`.
	fn final_result(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		result: TypeUpdateResult,
	) -> Option<TypeUpdateResult> {
		let final_result_callback = self.final_result_callback.borrow().clone();
		if let Some(final_result_callback) = final_result_callback {
			return final_result_callback.get().update_callback(cx, update_info, result);
		}
		Some(result)
	}

	/// Java `private @Nullable T getNextArg()`.
	fn get_next_arg(&self, cx: &Ctx<'_>) -> Option<ArgId> {
		let filter = self.args_filter.borrow();
		let args: &[ArgId] = self.args.list(cx);
		loop {
			// JAVA: if (!it.hasNext()) return null;
			let pos = self.args_cursor.get();
			if pos >= args.len() {
				return None;
			}
			// JAVA: T next = it.next();
			let next = args[pos];
			self.args_cursor.set(pos + 1);
			match filter.as_ref() {
				None => return Some(next),
				Some(f) => {
					if f(next) {
						return Some(next);
					}
				}
			}
		}
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(&self) -> JStr {
		JStr::from("ArgsListUpdateCallback")
	}
}

impl ITypeUpdateCallback for ArgsListUpdateCallback {
	fn update_callback(
		&self,
		cx: &mut Ctx<'_>,
		update_info: &mut TypeUpdateInfo,
		result: TypeUpdateResult,
	) -> Option<TypeUpdateResult> {
		self.update_callback_impl(cx, update_info, result)
	}
}

crate::java_to_string_no_cx!(ArgsListUpdateCallback);
