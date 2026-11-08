//! SPEC (wired into the crate in phase 4, like `context.rs`).
//! Detached instruction: an owned deep copy of one `InsnNode` with its args and wrapped insns, held
//! by attributes that outlive or cross method bodies (`FieldInitInsnAttr.insn`,
//! `MethodInlineAttr.insn`; PORTING.md resolved question 11f).
//!
//! - Java site that stores the insn (`new FieldInitInsnAttr(mth, insn)`, `markForInline(mth, insn)`)
//!   → `InsnTree::copy_from(cx, insn)`.
//! - Plain field reads of the root insn (`getType()`, `instanceof ConstructorInsn`) →
//!   `tree.root_insn()`.
//! - Every other Java call on the stored insn → `let id = tree.copy_into(cx);` then the ordinary
//!   body function on `id` (`InsnNode::copy_without_result(cx, tree.copy_into(cx))`).
//!
//! Insn, arg, condition and compare IDs inside the tree are tree-local (indices into `insns` /
//! `args` / `conds` / `compares`). Other body IDs (SSA vars, blocks, switch/array data) are kept
//! as-is and are valid only in the source body at the source epoch. `copy_into` another body drops
//! `RegisterArg.sVar` (Java's copy points at the source method's `SSAVar`, which has no ID in the
//! target body; every Java consumer of such a copy replaces or ignores those registers, see
//! `Attach::ssa_var`); the then/else blocks of a copied condition's `IfNode` are kept unread (see
//! `Attach::body_ref`). The other kept body IDs (switch/fill-array/phi payloads) never occur in a
//! stored insn (see `Attach::body_ref`).
//! Attribute handles are cloned as-is (Java's copy shares the attribute objects), except
//! `EXC_CATCH`: its `CatchAttr` holds source `HandlerId`s, so a copy into another body gets
//! `InsnTree.catch_views` instead (a foreign `CatchAttr` with the handlers' display data taken at
//! `copy_from`, see `catch_attr::ForeignHandler`).
//! `REGION_REF` / `LOOP_LABEL` sit only on SWITCH / BREAK insns, which are never stored.

use std::collections::HashMap;
use std::sync::Arc;

use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::regions::conditions::compare::Compare;
use crate::core::dex::regions::conditions::if_condition::IfCondition;
use crate::core::dex::trycatch::catch_attr::{CatchAttr, ForeignHandler};
use crate::ir::arena::ArenaId;
use crate::ir::context::{Ctx, JavaToString, MethodBody};
use crate::ir::{Arena, ArgId, AttrRef, Shared, CodeVarId, CompareId, CondId, Epoch, InsnId, MethodId, SsaVarId, UnitId};
use crate::java::JStr;

/// ID translation used while copying an insn tree between a method body and an `InsnTree`.
/// `DetachedCopy` implementors pass every ID field through exactly one of these methods.
pub trait IdMap {
	/// An insn owned by the one being copied (`InsnWrapArg.wrappedInsn`, `InvokeCustomNode.callInsn`):
	/// copied along with it.
	fn insn(&mut self, id: InsnId) -> InsnId;
	/// An arg owned by the insn being copied (`result`, `arguments`, `PhiInsn.blockBinds` keys):
	/// copied along with it.
	fn arg(&mut self, id: ArgId) -> ArgId;
	/// A back reference that does not own its target (`InsnArg.parentInsn`). Must point inside the
	/// copied tree.
	fn parent_insn(&mut self, id: InsnId) -> InsnId;
	/// A condition owned by the insn being copied (`TernaryInsn.condition`, `IfCondition.args`):
	/// copied along with it (Java's copy shares the `IfCondition`; it is immutable, so an owned copy
	/// reads the same).
	fn cond(&mut self, id: CondId) -> CondId;
	/// The `Compare` of a copied `IfCondition` (`IfCondition.compare`): copied along with it, its
	/// `IfNode` through `insn`.
	fn compare(&mut self, id: CompareId) -> CompareId;
	/// `RegisterArg.sVar`: kept as-is (valid only in the source body at the source epoch), or
	/// `None` when the copy is materialized in another body.
	fn ssa_var(&mut self, id: SsaVarId) -> Option<SsaVarId>;
	/// Any other body ID (`BlockId`, switch/array data, ...) a payload keeps as-is: call this once per such
	/// field with a short description (`"IfNode.thenBlock"`), then copy the ID unchanged.
	fn body_ref(&mut self, what: &'static str);
}

/// Field-for-field copy of a body object whose insn/arg/body IDs are translated through `m`.
/// Attribute handles are cloned (shared, as Java's stored object keeps its attributes); lines,
/// offset, flags, kind payload and types are copied. Implemented by `InsnNode` (in
/// `insn_node.rs`, delegating to each `InsnNodeKind` payload) and `InsnArg` (in `insn_arg.rs`,
/// delegating to each `InsnArgKind` payload). Never registers SSA uses.
pub trait DetachedCopy {
	fn detached_copy(&self, m: &mut dyn IdMap) -> Self;
}

/// Java's stored `InsnNode` reference of a detached attribute, as an owned tree.
/// JAVA: a register of a stored insn materialized in another body keeps pointing at the source
/// method's `SSAVar` object, which `RegisterArg.toString()` reads (`v<version>`, `getName()` =
/// `codeVar.getName()`, the type). That SSAVar has no ID in the target body, so the copy carries
/// what it had at `copy_from`, used only for that text: the version (final in Java), the type, and
/// the `CodeVar` (unit-scoped; a tree holding one keeps it and its unit's CodeVars,
/// `Unit.escaped_code_vars`), whose name is read when the text is built (the source method
/// usually gets its variable names later, e.g. NameGen at its codegen).
/// Divergence: a type change or `setCodeVar` on the source SSAVar after `copy_from` is not seen.
pub struct ForeignSsaVar {
	pub version: i32,
	pub type_: ArgType,
	/// `SSAVar.codeVar` at `copy_from`, with the unit that owns it.
	pub code_var: Option<(UnitId, CodeVarId)>,
}

pub struct InsnTree {
	/// Body the tree was copied from (`cx.mth` at `copy_from`).
	pub src_mth: MethodId,
	/// Epoch of that body at `copy_from`.
	pub src_epoch: Epoch,
	/// Tree-local insns; `root` and every `InsnWrapArg` target index this arena.
	pub insns: Arena<InsnId, InsnNode>,
	/// Tree-local args.
	pub args: Arena<ArgId, InsnArg>,
	/// Tree-local conditions (`TernaryInsn.condition` and its sub-conditions).
	pub conds: Arena<CondId, IfCondition>,
	/// Tree-local compares of those conditions.
	pub compares: Arena<CompareId, Compare>,
	/// Snapshot of every source `SSAVar` the tree's registers reference (see `ForeignSsaVar`).
	pub ssa_var_views: HashMap<SsaVarId, Arc<ForeignSsaVar>>,
	/// `ForeignSsaVar` of each tree-local register without an `sVar` that had one in the source
	/// body (`MethodBody::s_var_view`: a register copied from a third body), by tree-local arg,
	/// sorted. PORTING.md 25 L3.
	pub arg_s_var_views: Vec<(ArgId, Arc<ForeignSsaVar>)>,
	/// `EXC_CATCH` of a tree-local insn as seen from another body: a foreign `CatchAttr`
	/// (`CatchAttr::foreign`) snapshotted at `copy_from`, one shared handle per insn as Java shares
	/// the one `CatchAttr` object between all copies.
	pub catch_views: HashMap<InsnId, AttrRef<CatchAttr>>,
	pub root: InsnId,
}

/// Pass 1 of `copy_from`: assigns tree-local IDs in first-visit order by walking the source objects
/// (the copies it produces are discarded).
struct Collect<'s> {
	src_insns: &'s Arena<InsnId, InsnNode>,
	src_args: &'s Arena<ArgId, InsnArg>,
	src_conds: &'s Arena<CondId, IfCondition>,
	src_compares: &'s Arena<CompareId, Compare>,
	insn_order: Vec<InsnId>,
	arg_order: Vec<ArgId>,
	cond_order: Vec<CondId>,
	compare_order: Vec<CompareId>,
	insn_map: HashMap<InsnId, InsnId>,
	arg_map: HashMap<ArgId, ArgId>,
	cond_map: HashMap<CondId, CondId>,
	compare_map: HashMap<CompareId, CompareId>,
	/// Tree-local insn whose payload is being walked (owner of the args it reaches).
	current_insn: Option<InsnId>,
	/// First tree-local insn that owns each source arg (`result` / `arguments` / ...).
	arg_owner: HashMap<ArgId, InsnId>,
	/// Source SSA vars referenced by the tree's registers, in first-visit order.
	ssa_vars: Vec<SsaVarId>,
}

impl IdMap for Collect<'_> {
	fn insn(&mut self, id: InsnId) -> InsnId {
		if let Some(&local) = self.insn_map.get(&id) {
			return local;
		}
		let local = InsnId::from_index(self.insn_order.len());
		self.insn_map.insert(id, local);
		self.insn_order.push(id);
		let src = self.src_insns;
		let prev = self.current_insn.replace(local);
		let _ = src[id].detached_copy(self);
		self.current_insn = prev;
		local
	}

	fn arg(&mut self, id: ArgId) -> ArgId {
		if let Some(&local) = self.arg_map.get(&id) {
			return local;
		}
		let local = ArgId::from_index(self.arg_order.len());
		self.arg_map.insert(id, local);
		self.arg_order.push(id);
		if let Some(owner) = self.current_insn {
			self.arg_owner.insert(id, owner);
		}
		let src = self.src_args;
		let _ = src[id].detached_copy(self);
		local
	}

	fn parent_insn(&mut self, id: InsnId) -> InsnId {
		// checked in pass 2, once the whole tree is known
		id
	}

	fn cond(&mut self, id: CondId) -> CondId {
		if let Some(&local) = self.cond_map.get(&id) {
			return local;
		}
		let local = CondId::from_index(self.cond_order.len());
		self.cond_map.insert(id, local);
		self.cond_order.push(id);
		let src = self.src_conds;
		let _ = src[id].detached_copy(self);
		local
	}

	fn compare(&mut self, id: CompareId) -> CompareId {
		if let Some(&local) = self.compare_map.get(&id) {
			return local;
		}
		let local = CompareId::from_index(self.compare_order.len());
		self.compare_map.insert(id, local);
		self.compare_order.push(id);
		let src = self.src_compares;
		let _ = src[id].detached_copy(self);
		local
	}

	fn ssa_var(&mut self, id: SsaVarId) -> Option<SsaVarId> {
		if !self.ssa_vars.contains(&id) {
			self.ssa_vars.push(id);
		}
		Some(id)
	}

	fn body_ref(&mut self, _what: &'static str) {}
}

/// Pass 2 of `copy_from`: pure lookups in the maps built by `Collect`.
struct Detach<'m> {
	insn_map: &'m HashMap<InsnId, InsnId>,
	arg_map: &'m HashMap<ArgId, ArgId>,
	cond_map: &'m HashMap<CondId, CondId>,
	compare_map: &'m HashMap<CompareId, CompareId>,
	arg_owner: &'m HashMap<ArgId, InsnId>,
	/// Source arg being copied (set by `copy_from` before each arg copy).
	current_arg: Option<ArgId>,
}

impl IdMap for Detach<'_> {
	fn insn(&mut self, id: InsnId) -> InsnId {
		self.insn_map[&id]
	}

	fn arg(&mut self, id: ArgId) -> ArgId {
		self.arg_map[&id]
	}

	fn cond(&mut self, id: CondId) -> CondId {
		self.cond_map[&id]
	}

	fn compare(&mut self, id: CompareId) -> CompareId {
		self.compare_map[&id]
	}

	fn parent_insn(&mut self, id: InsnId) -> InsnId {
		match self.insn_map.get(&id) {
			Some(&local) => local,
			// JAVA: an arg listed by two insns (`wrapInsnIntoArg` reuses a MOVE/CONST arg) keeps the
			// last-attached parent, which may lie outside the stored insn. That insn is in no tree
			// here, so the arg's owner inside the tree stands in (what Java's `copy()` sets).
			None => {
				let arg = self.current_arg.expect("InsnTree: parentInsn outside an arg copy");
				*self.arg_owner.get(&arg).expect("InsnTree: arg of the stored tree without an owner insn")
			}
		}
	}

	fn ssa_var(&mut self, id: SsaVarId) -> Option<SsaVarId> {
		Some(id)
	}

	fn body_ref(&mut self, _what: &'static str) {}
}

/// `copy_into`: tree-local IDs → fresh IDs appended to the target body's arenas.
struct Attach {
	insn_base: usize,
	arg_base: usize,
	cond_base: usize,
	compare_base: usize,
	same_body: bool,
	/// Set while copying the `IfNode` of a copied `Compare` (see `body_ref`).
	in_compare_insn: bool,
}

impl IdMap for Attach {
	fn insn(&mut self, id: InsnId) -> InsnId {
		InsnId::from_index(self.insn_base + id.index())
	}

	fn arg(&mut self, id: ArgId) -> ArgId {
		ArgId::from_index(self.arg_base + id.index())
	}

	fn parent_insn(&mut self, id: InsnId) -> InsnId {
		InsnId::from_index(self.insn_base + id.index())
	}

	fn cond(&mut self, id: CondId) -> CondId {
		CondId::from_index(self.cond_base + id.index())
	}

	fn compare(&mut self, id: CompareId) -> CompareId {
		CompareId::from_index(self.compare_base + id.index())
	}

	fn ssa_var(&mut self, id: SsaVarId) -> Option<SsaVarId> {
		if !self.same_body {
			// JAVA: the stored insn's registers point at the source method's SSAVars. Those have
			// no ID in this body, so the copy's registers get none: InlineMethods.replaceRegs
			// replaces every register of the copy (reading only regNum) and updateUsageInfo reads
			// only insn types and indexes. The text of such a register (`RegisterArg.toString()`
			// in an "Unknown/Not passed register" warning) reads `ssa_var_view`. Divergence: a
			// register argument of a field-init constructor generated by
			// InsnGen.inlineAnonymousConstructor (NPE instead of the <clinit> variable's name).
			return None;
		}
		Some(id)
	}

	fn body_ref(&mut self, what: &'static str) {
		if !self.same_body {
			if self.in_compare_insn {
				// JAVA: the IfNode of a ternary condition copied with a stored insn (shared in Java)
				// keeps the source method's then/else blocks; condition codegen (ConditionGen) never
				// reads them. The kept BlockIds are not valid in this body.
				return;
			}
			// Switch/fill-array/phi payloads: no stored insn holds one (fixVisibilityOfInlineCode,
			// wrapped insns have results, copyWithoutResult drops them).
			unreachable!("InsnTree: cross-body copy of {what}");
		}
	}
}

impl InsnTree {
	/// Java storing `insn` in a detached attribute: deep copy of `insn` (in `cx.mth`'s body) with
	/// every arg and wrapped insn reachable from it.
	pub fn copy_from(cx: &mut Ctx<'_>, insn: InsnId) -> InsnTree {
		let tree: InsnTree = Self::copy_out(cx, insn);
		// Not Java (PORTING.md 23 M3, 26 B3): the tree now holds CodeVarIds of this unit, which
		// Java keeps alive through the stored insn's SSAVars; keep those CodeVars.
		for v in tree.ssa_var_views.values() {
			if let Some((_, cv)) = v.code_var {
				cx.unit.mark_code_var_escaped(cv);
			}
		}
		tree
	}

	fn copy_out(cx: &Ctx<'_>, insn: InsnId) -> InsnTree {
		let src_mth = cx.mth.expect("NPE: no current method");
		let body = cx.body();
		let mut collect = Collect {
			src_insns: &body.insns,
			src_args: &body.args,
			src_conds: &body.conds,
			src_compares: &body.compares,
			insn_order: Vec::new(),
			arg_order: Vec::new(),
			cond_order: Vec::new(),
			compare_order: Vec::new(),
			insn_map: HashMap::new(),
			arg_map: HashMap::new(),
			cond_map: HashMap::new(),
			compare_map: HashMap::new(),
			current_insn: None,
			arg_owner: HashMap::new(),
			ssa_vars: Vec::new(),
		};
		let root = collect.insn(insn);
		let Collect {
			insn_order, arg_order, cond_order, compare_order, insn_map, arg_map, cond_map, compare_map, arg_owner, ssa_vars, ..
		} = collect;
		let ssa_var_views: HashMap<SsaVarId, Arc<ForeignSsaVar>> = ssa_vars
			.into_iter()
			.map(|id| {
				let code_var: Option<(UnitId, CodeVarId)> = if SSAVar::is_code_var_set(cx, id) {
					Some((cx.unit.id, SSAVar::get_code_var(cx, id)))
				} else {
					None
				};
				let view = ForeignSsaVar {
					version: SSAVar::get_version(cx, id),
					type_: SSAVar::get_type_info(cx, id).get_type().clone(),
					code_var,
				};
				(id, Arc::new(view))
			})
			.collect();
		let mut detach = Detach {
			insn_map: &insn_map,
			arg_map: &arg_map,
			cond_map: &cond_map,
			compare_map: &compare_map,
			arg_owner: &arg_owner,
			current_arg: None,
		};
		let mut insns = Arena::new();
		let mut catch_views: HashMap<InsnId, AttrRef<CatchAttr>> = HashMap::new();
		for id in insn_order {
			let copy = body.insns[id].detached_copy(&mut detach);
			let local = insns.alloc(copy);
			if let Some(catch_attr) = body.insns[id].get::<CatchAttr>(&a_type::EXC_CATCH) {
				let view = if catch_attr.get().get_foreign_handlers().is_some() {
					// already a copy from a third body: keep sharing its snapshot
					catch_attr
				} else {
					let handlers: Vec<ForeignHandler> =
						catch_attr.get().get_handlers().iter().map(|&h| ForeignHandler::snapshot(cx, h)).collect();
					Shared::new(CatchAttr::foreign(handlers))
				};
				catch_views.insert(local, view);
			}
		}
		let mut args = Arena::new();
		let mut arg_s_var_views: Vec<(ArgId, Arc<ForeignSsaVar>)> = Vec::new();
		for id in arg_order {
			detach.current_arg = Some(id);
			let copy = body.args[id].detached_copy(&mut detach);
			let local = args.alloc(copy);
			// A register without an `sVar` keeps the source's `ForeignSsaVar` (one with an `sVar`
			// gets its view from `ssa_var_views` at `copy_into`).
			if let InsnArgKind::RegisterArg(r) = &args[local].kind {
				if r.s_var_raw().is_none() {
					if let Some(view) = body.s_var_view(id) {
						arg_s_var_views.push((local, view.clone()));
					}
				}
			}
		}
		detach.current_arg = None;
		let mut conds = Arena::new();
		for id in cond_order {
			let copy = body.conds[id].detached_copy(&mut detach);
			conds.alloc(copy);
		}
		let mut compares = Arena::new();
		for id in compare_order {
			let copy = body.compares[id].detached_copy(&mut detach);
			compares.alloc(copy);
		}
		InsnTree {
			src_mth,
			src_epoch: body.epoch,
			insns,
			args,
			conds,
			compares,
			ssa_var_views,
			arg_s_var_views,
			catch_views,
			root,
		}
	}

	/// Materializes the stored insn in `cx.mth`'s body (fresh IDs, appended) and returns the root's
	/// ID. Copies everything (kind, flags, shared attribute handles, lines, offset); registers no SSA
	/// uses (Java's stored insn is in no use list). Kept body IDs (SSA vars, ...) are valid only when
	/// `cx.mth` is the source method at the same epoch.
	pub fn copy_into(&self, cx: &mut Ctx<'_>) -> InsnId {
		let same_body = cx.mth == Some(self.src_mth) && cx.body().epoch == self.src_epoch;
		self.attach_into(cx.body_mut(), same_body)
	}

	/// `copy_into` on `body`, appending to its arenas; `same_body`: `body` is the source body at
	/// the source epoch (kept body IDs stay valid).
	fn attach_into(&self, body: &mut MethodBody, same_body: bool) -> InsnId {
		let mut attach = Attach {
			insn_base: body.insns.len(),
			arg_base: body.args.len(),
			cond_base: body.conds.len(),
			compare_base: body.compares.len(),
			same_body,
			in_compare_insn: false,
		};
		let compare_insns = self.compare_insns();
		let insns: Vec<InsnNode> = self
			.insns
			.ids()
			.map(|id| {
				attach.in_compare_insn = compare_insns.contains(&id);
				let mut copy = self.insns[id].detached_copy(&mut attach);
				attach.in_compare_insn = false;
				if !same_body {
					if let Some(view) = self.catch_views.get(&id) {
						copy.add_attr_i_jadx_attribute(view.clone().upcast(|a| a as _));
					}
				}
				copy
			})
			.collect();
		let args: Vec<InsnArg> = self.args.ids().map(|id| self.args[id].detached_copy(&mut attach)).collect();
		// JAVA: a register of the stored insn keeps the source `SSAVar`; a copy in another body
		// has no ID for it and reads its `ForeignSsaVar` (PORTING.md 25 L3: kept in the body).
		let mut views: Vec<(ArgId, Arc<ForeignSsaVar>)> = Vec::new();
		for id in self.args.ids() {
			if let InsnArgKind::RegisterArg(r) = &self.args[id].kind {
				let view = match r.s_var_raw() {
					Some(_) if same_body => None,
					Some(s_var) => self.ssa_var_views.get(&s_var).cloned(),
					None => self.arg_s_var_view(id).cloned(),
				};
				if let Some(view) = view {
					views.push((attach.arg(id), view));
				}
			}
		}
		let conds: Vec<IfCondition> = self.conds.ids().map(|id| self.conds[id].detached_copy(&mut attach)).collect();
		let compares: Vec<Compare> =
			self.compares.ids().map(|id| self.compares[id].detached_copy(&mut attach)).collect();
		let root = attach.insn(self.root);
		for insn in insns {
			body.insns.alloc(insn);
		}
		for arg in args {
			body.args.alloc(arg);
		}
		if !views.is_empty() {
			body.rare_mut().s_var_views.extend(views);
		}
		for cond in conds {
			body.conds.alloc(cond);
		}
		for compare in compares {
			body.compares.alloc(compare);
		}
		root
	}

	/// `ForeignSsaVar` of tree-local `arg` (see `arg_s_var_views`).
	fn arg_s_var_view(&self, arg: ArgId) -> Option<&Arc<ForeignSsaVar>> {
		let views = &self.arg_s_var_views;
		views.binary_search_by_key(&arg, |(a, _)| *a).ok().map(|i| &views[i].1)
	}

	/// Tree-local `IfNode`s held by the tree's compares (`Compare.insn` is private to
	/// `compare.rs`; read through its `DetachedCopy`).
	fn compare_insns(&self) -> Vec<InsnId> {
		struct Recorder(Vec<InsnId>);
		impl IdMap for Recorder {
			fn insn(&mut self, id: InsnId) -> InsnId {
				self.0.push(id);
				id
			}
			fn arg(&mut self, id: ArgId) -> ArgId {
				id
			}
			fn parent_insn(&mut self, id: InsnId) -> InsnId {
				id
			}
			fn cond(&mut self, id: CondId) -> CondId {
				id
			}
			fn compare(&mut self, id: CompareId) -> CompareId {
				id
			}
			fn ssa_var(&mut self, id: SsaVarId) -> Option<SsaVarId> {
				Some(id)
			}
			fn body_ref(&mut self, _what: &'static str) {}
		}
		let mut rec = Recorder(Vec::new());
		for id in self.compares.ids() {
			let _ = self.compares[id].detached_copy(&mut rec);
		}
		rec.0
	}

	/// Plain field reads of the stored insn (`getType()`, `instanceof ConstructorInsn`).
	pub fn root_insn(&self) -> &InsnNode {
		&self.insns[self.root]
	}

	/// Java `"" + insn` on the stored insn (`MethodInlineAttr` / `FieldInitInsnAttr.toString`):
	/// `InsnNode.toString()` of the stored object. The tree is laid out in a scratch body as
	/// `copy_into` lays it out in another method's body (registers that had an `sVar` read their
	/// `ForeignSsaVar`, DIVERGENCES.md "RegisterArg.toString() of a stored insn's register"), and
	/// the ordinary `InsnNode::to_jstring` renders it there (`Ctx::with_detached_body_view`).
	pub fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut body = MethodBody::new(self.src_epoch);
		let root = self.attach_into(&mut body, false);
		// SAFETY: the closure reads the scratch body only through its own argument and returns
		// an owned string.
		unsafe { cx.with_detached_body_view(&body, |cx| InsnNode::to_jstring(cx, root)) }
	}
}

impl JavaToString for InsnTree {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		self.to_jstring(cx)
	}
}

/// PORTING.md 25 L1: a stored insn keeps the source method's `SSAVar`s of its registers alive
/// (Java: `RegisterArg.sVar` of the stored `InsnNode`), and its shared attribute objects. Its own
/// insns / args / conditions / compares are tree-local and not in any body arena.
impl crate::ir::sweep::Trace for InsnTree {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		m.with_body_of(self.src_mth, self.src_epoch, |m| {
			for id in self.args.ids() {
				let arg = &self.args[id];
				arg.typed.attr_node.trace(m);
				if let InsnArgKind::RegisterArg(r) = &arg.kind {
					r.s_var_raw().trace(m);
				}
			}
			for id in self.insns.ids() {
				self.insns[id].line_attr_node.attr_node.trace(m);
			}
			for id in self.conds.ids() {
				self.conds[id].attr_node.trace(m);
			}
		});
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::api::jadx_args::JadxArgs;
	use crate::core::dex::instructions::args::{arg_type, insn_arg, literal_arg};
	use crate::core::dex::instructions::insn_type::InsnType;
	use crate::core::dex::nodes::root_node::RootNode;
	use crate::ir::context::Unit;
	use crate::ir::UnitId;
	use crate::java::JList;

	/// Java `"" + insn` on a stored insn: `InsnTree::to_jstring` gives `InsnNode.toString()` of the
	/// stored object, the same text as the source insn, also while another method is current.
	#[test]
	#[allow(deprecated)]
	fn to_jstring_renders_the_stored_insn_like_insn_node_to_string() {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let (src, other) = (MethodId::from_index(0), MethodId::from_index(1));
		let mut unit = Unit::new(UnitId(0), crate::ir::ClassId::from_index(0));
		for m in [src, other] {
			unit.put_body(&mut root.arenas.method_body_slot, m, Some(Box::new(MethodBody::new(Epoch(0)))));
		}
		let mut cx = Ctx::new(&mut root, &mut unit, Some(src));
		let reg = insn_arg::reg_int_arg_type(&mut cx, 3, Some(arg_type::INT.clone()));
		let lit = literal_arg::make(&mut cx, 7, Some(arg_type::INT.clone()));
		let insn = InsnNode::new_insn_type_list(&mut cx, InsnType::ARITH, JList::from(vec![reg, lit]));
		let expected = InsnNode::to_jstring(&cx, insn);
		assert!(expected.to_string().contains("(r3 I:int)"), "{}", expected);
		let tree = InsnTree::copy_from(&mut cx, insn);
		assert_eq!(tree.to_jstring(&cx), expected);
		let other_cx = cx.for_mth(other);
		assert_eq!(tree.to_jstring(&other_cx), expected);
		// the scratch body is gone afterwards: `body()` reads the current method again
		assert_eq!(other_cx.body().insns.len(), 0);
	}

	/// As above with SSA-bound registers (result and use, named through a `CodeVar`) and a wrapped
	/// insn arg: the stored copy prints the `sVar` version, name and type from its `ForeignSsaVar`
	/// snapshot, as Java's live `SSAVar` would, and the wrapped insn inline.
	#[test]
	#[allow(deprecated)]
	fn to_jstring_renders_ssa_bound_and_wrapped_args() {
		use crate::core::dex::instructions::args::code_var::CodeVar;
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let (src, other) = (MethodId::from_index(0), MethodId::from_index(1));
		let mut unit = Unit::new(UnitId(0), crate::ir::ClassId::from_index(0));
		for m in [src, other] {
			unit.put_body(&mut root.arenas.method_body_slot, m, Some(Box::new(MethodBody::new(Epoch(0)))));
		}
		let mut cx = Ctx::new(&mut root, &mut unit, Some(src));
		let ssa_reg = |cx: &mut Ctx<'_>, reg_num: i32, version: i32, name: &str| {
			let assign = insn_arg::reg_int_arg_type(cx, reg_num, Some(arg_type::INT.clone()));
			let sv = SSAVar::new(cx, reg_num, version, assign);
			let code_var = CodeVar::new(cx);
			SSAVar::set_code_var(cx, sv, code_var);
			SSAVar::set_type(cx, sv, arg_type::INT.clone());
			SSAVar::set_name(cx, sv, Some(JStr::from(name)));
			(assign, sv)
		};
		let (_, used_sv) = ssa_reg(&mut cx, 5, 2, "y");
		let used = insn_arg::reg_int_arg_type(&mut cx, 5, Some(arg_type::INT.clone()));
		SSAVar::use_(&mut cx, used_sv, used);
		let (res, _) = ssa_reg(&mut cx, 1, 0, "x");
		let inner_reg = insn_arg::reg_int_arg_type(&mut cx, 3, Some(arg_type::INT.clone()));
		let lit = literal_arg::make(&mut cx, 7, Some(arg_type::INT.clone()));
		let inner = InsnNode::new_insn_type_list(&mut cx, InsnType::ARITH, JList::from(vec![inner_reg, lit]));
		let wrapped = insn_arg::wrap_arg(&mut cx, inner);
		let insn = InsnNode::new_insn_type_list(&mut cx, InsnType::ARITH, JList::from(vec![wrapped, used]));
		InsnNode::set_result(&mut cx, insn, Some(res));
		let expected = InsnNode::to_jstring(&cx, insn);
		let text = expected.to_string();
		assert!(text.contains("(r1v0 'x' int)") && text.contains("(r5v2 'y' int)"), "{}", text);
		assert!(text.contains("(wrap ??:ARITH (r3 I:int), (7 int) A[WRAPPED])"), "{}", text);
		let tree = InsnTree::copy_from(&mut cx, insn);
		assert_eq!(tree.to_jstring(&cx), expected);
		let other_cx = cx.for_mth(other);
		assert_eq!(tree.to_jstring(&other_cx), expected);
	}
}
