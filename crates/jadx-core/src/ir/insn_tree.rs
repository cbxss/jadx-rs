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
//! Insn and arg IDs inside the tree are tree-local (indices into `insns` / `args`). Other body IDs
//! (SSA vars, blocks, conditions, ...) are kept as-is and are valid only in the source body at the
//! source epoch. `copy_into` another body drops `RegisterArg.sVar` (Java's copy points at the
//! source method's `SSAVar`, which has no ID in the target body; every Java consumer of such a copy
//! replaces or ignores those registers, see `Attach::ssa_var`); any other kept body ID hits
//! `todo!("cross-body attr copy: InsnTree ...")`.

use std::collections::HashMap;

use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::insn_utils;
use crate::ir::arena::ArenaId;
use crate::ir::context::{Ctx, JavaToStringRoot};
use crate::ir::{Arena, ArgId, Epoch, InsnId, MethodId, SsaVarId};
use crate::java::{JStr, JStrBuilder};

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
	/// `RegisterArg.sVar`: kept as-is (valid only in the source body at the source epoch), or
	/// `None` when the copy is materialized in another body.
	fn ssa_var(&mut self, id: SsaVarId) -> Option<SsaVarId>;
	/// Any other body ID (`BlockId`, `CondId`, ...) a payload keeps as-is: call this once per such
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
pub struct InsnTree {
	/// Body the tree was copied from (`cx.mth` at `copy_from`).
	pub src_mth: MethodId,
	/// Epoch of that body at `copy_from`.
	pub src_epoch: Epoch,
	/// Tree-local insns; `root` and every `InsnWrapArg` target index this arena.
	pub insns: Arena<InsnId, InsnNode>,
	/// Tree-local args.
	pub args: Arena<ArgId, InsnArg>,
	pub root: InsnId,
}

/// Pass 1 of `copy_from`: assigns tree-local IDs in first-visit order by walking the source objects
/// (the copies it produces are discarded).
struct Collect<'s> {
	src_insns: &'s Arena<InsnId, InsnNode>,
	src_args: &'s Arena<ArgId, InsnArg>,
	insn_order: Vec<InsnId>,
	arg_order: Vec<ArgId>,
	insn_map: HashMap<InsnId, InsnId>,
	arg_map: HashMap<ArgId, ArgId>,
	/// Tree-local insn whose payload is being walked (owner of the args it reaches).
	current_insn: Option<InsnId>,
	/// First tree-local insn that owns each source arg (`result` / `arguments` / ...).
	arg_owner: HashMap<ArgId, InsnId>,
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

	fn ssa_var(&mut self, id: SsaVarId) -> Option<SsaVarId> {
		Some(id)
	}

	fn body_ref(&mut self, _what: &'static str) {}
}

/// Pass 2 of `copy_from`: pure lookups in the maps built by `Collect`.
struct Detach<'m> {
	insn_map: &'m HashMap<InsnId, InsnId>,
	arg_map: &'m HashMap<ArgId, ArgId>,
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
	same_body: bool,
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

	fn ssa_var(&mut self, id: SsaVarId) -> Option<SsaVarId> {
		if !self.same_body {
			// JAVA: the stored insn's registers point at the source method's SSAVars. Those have
			// no ID in this body, so the copy's registers get none: InlineMethods.replaceRegs
			// replaces every register of the copy (reading only regNum) and updateUsageInfo reads
			// only insn types and indexes. Divergences: the variable text of a register in an
			// "Unknown/Not passed register" warning, and a register argument of a field-init
			// constructor generated by InsnGen.inlineAnonymousConstructor (NPE instead of the
			// <clinit> variable's name).
			return None;
		}
		Some(id)
	}

	fn body_ref(&mut self, what: &'static str) {
		if !self.same_body {
			todo!(
				"cross-body attr copy: InsnTree {what}: Java shares the source body's object (block, \
				 condition, switch/array data) with the copy; it has no ID in the target body, and no \
				 Java path that stores such an insn and uses it in another method was found"
			);
		}
	}
}

impl InsnTree {
	/// Java storing `insn` in a detached attribute: deep copy of `insn` (in `cx.mth`'s body) with
	/// every arg and wrapped insn reachable from it.
	pub fn copy_from(cx: &Ctx<'_>, insn: InsnId) -> InsnTree {
		let src_mth = cx.mth.expect("NPE: no current method");
		let body = cx.body();
		let mut collect = Collect {
			src_insns: &body.insns,
			src_args: &body.args,
			insn_order: Vec::new(),
			arg_order: Vec::new(),
			insn_map: HashMap::new(),
			arg_map: HashMap::new(),
			current_insn: None,
			arg_owner: HashMap::new(),
		};
		let root = collect.insn(insn);
		let Collect { insn_order, arg_order, insn_map, arg_map, arg_owner, .. } = collect;
		let mut detach = Detach { insn_map: &insn_map, arg_map: &arg_map, arg_owner: &arg_owner, current_arg: None };
		let mut insns = Arena::new();
		for id in insn_order {
			let copy = body.insns[id].detached_copy(&mut detach);
			insns.alloc(copy);
		}
		let mut args = Arena::new();
		for id in arg_order {
			detach.current_arg = Some(id);
			let copy = body.args[id].detached_copy(&mut detach);
			args.alloc(copy);
		}
		InsnTree { src_mth, src_epoch: body.epoch, insns, args, root }
	}

	/// Materializes the stored insn in `cx.mth`'s body (fresh IDs, appended) and returns the root's
	/// ID. Copies everything (kind, flags, shared attribute handles, lines, offset); registers no SSA
	/// uses (Java's stored insn is in no use list). Kept body IDs (SSA vars, ...) are valid only when
	/// `cx.mth` is the source method at the same epoch.
	pub fn copy_into(&self, cx: &mut Ctx<'_>) -> InsnId {
		let same_body = cx.mth == Some(self.src_mth) && cx.body().epoch == self.src_epoch;
		let mut attach = Attach { insn_base: cx.body().insns.len(), arg_base: cx.body().args.len(), same_body };
		let insns: Vec<InsnNode> = self.insns.ids().map(|id| self.insns[id].detached_copy(&mut attach)).collect();
		let args: Vec<InsnArg> = self.args.ids().map(|id| self.args[id].detached_copy(&mut attach)).collect();
		let root = attach.insn(self.root);
		let body = cx.body_mut();
		for insn in insns {
			body.insns.alloc(insn);
		}
		for arg in args {
			body.args.alloc(arg);
		}
		root
	}

	/// Plain field reads of the stored insn (`getType()`, `instanceof ConstructorInsn`).
	pub fn root_insn(&self) -> &InsnNode {
		&self.insns[self.root]
	}

	/// `"" + insn` on the stored insn (`MethodInlineAttr`/`FieldInitInsnAttr.toString`). Debug-only
	/// text (reaches only MethodNode/FieldNode attribute strings, consumed by DebugUtils): Java's
	/// `InsnNode.toString` needs a body, so this renders `[<offset>: ]<INSN_TYPE>` plus the arg kinds
	/// `(RegisterArg, LiteralArg, ...)`. DIVERGENCES.md: "InsnTree debug_string".
	pub fn debug_string(&self, _root: &RootNode) -> JStr {
		let insn = self.root_insn();
		let mut sb = JStrBuilder::new();
		if insn.offset != -1 {
			sb.append(&insn_utils::format_offset(insn.offset));
			sb.append_str(": ");
		}
		sb.append(&insn.insn_type.to_jstring());
		if !insn.arguments.is_empty() {
			sb.append_str(" (");
			for (i, arg) in insn.arguments.iter().enumerate() {
				if i != 0 {
					sb.append_str(", ");
				}
				sb.append_str(self.args[*arg].kind.simple_name());
			}
			sb.append_char(u16::from(b')'));
		}
		sb.build()
	}

	/// Java `toString` of the stored insn (resolved question 11 tiers): `debug_string`.
	pub fn to_jstring(&self, root: &RootNode) -> JStr {
		self.debug_string(root)
	}
}

impl JavaToStringRoot for InsnTree {
	fn java_to_string_root(&self, root: &RootNode) -> JStr {
		self.to_jstring(root)
	}
}
