//! Not Java (PORTING.md 25 L1): free the objects of a retained unit that nothing references any
//! more, which Java's garbage collector frees.
//!
//! Arenas are append-only: an object a pass removes, replaces or re-creates keeps its slot until
//! the whole body is dropped. For a class that stays loaded after processing (a re-processed
//! dependency, `PROCESS_COMPLETE`) that is until teardown. `Unit::sweep` marks every object
//! reachable from the unit's roots (the loaded bodies' `MethodNode` fields, the attributes of the
//! unit's class / method / field nodes) and frees the rest of the swept arenas (`insns`, `args`,
//! `ssa_vars`, `regions`, `conds`, `compares` of each body, and the unit's `code_vars`). IDs are
//! never renumbered (`Arena::sweep`), so identities and identity-hash order do not change, and a
//! read of a freed ID panics instead of aliasing.
//!
//! Tracing: every struct that holds a body ID implements `Trace` next to its definition and
//! passes every ID field to the `Marker` (`tools/sweep_trace_audit.py` checks that each one
//! does). Bare body IDs are resolved in the body that holds them (`Marker::cur`), a `BodyRef` in
//! its own body. Blocks and the rare arenas other than `loops` (insn containers, handlers, try
//! blocks) are never swept: every one of their objects is a root. `LoopInfo`s are swept
//! (PORTING.md 26 B3): Java recomputes loops and its GC frees the old ones. Whenever the marker meets something it
//! cannot resolve (a bare ID outside a body, an ID past the end of its arena, a reference to an
//! object a previous sweep freed, a `CodeVarId` of a dropped generation), the sweep of the unit is
//! abandoned and nothing is freed.

use crate::ir::arena::ArenaId;
use crate::ir::{
	ArgId, BlockId, BodyRef, CodeVarId, CompareId, CondId, HandlerId, InsnContainerId, InsnId, LoopId, RegionId, SsaVarId,
	TryBlockId,
};
use crate::java::JList;

/// The swept body arenas, as indices into `BodyMarks.bits`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Kind {
	Insn = 0,
	Arg = 1,
	Ssa = 2,
	Region = 3,
	Cond = 4,
	Compare = 5,
	/// `RareArenas.loops` (PORTING.md 26 B3).
	Loop = 6,
}

pub const KINDS: usize = 7;

/// Mark bits of one body (one per swept arena), sized by the arena's ID count.
pub struct BodyMarks {
	pub bits: [Vec<u64>; KINDS],
	pub lens: [u32; KINDS],
}

impl BodyMarks {
	pub fn new(lens: [usize; KINDS]) -> BodyMarks {
		BodyMarks {
			bits: lens.map(|n| vec![0u64; n.div_ceil(64)]),
			lens: lens.map(|n| n as u32),
		}
	}
}

/// `Marker::cur` while tracing the attributes of a method that has no loaded body in the unit.
pub const NO_BODY: u32 = u32::MAX;

/// Mark state of one `Unit::sweep`.
pub struct Marker {
	/// Body slot (index into the unit's body entries) whose bare IDs are being traced; `None`
	/// while tracing the attributes of a class or field node.
	pub cur: Option<u32>,
	/// Per body slot; `None` for a slot without a loaded body.
	pub marks: Vec<Option<BodyMarks>>,
	pub work: Vec<(u32, Kind, u32)>,
	/// Mark bits of the unit's `code_vars` (bit `id - cv_base`).
	pub cv_bits: Vec<u64>,
	pub cv_base: usize,
	pub cv_len: usize,
	pub cv_work: Vec<CodeVarId>,
	/// `(method, epoch)` of each body slot with a loaded body (`BodyRef` resolution).
	pub slot_keys: Vec<Option<(crate::ir::MethodId, crate::ir::Epoch)>>,
	/// Slot of each method with a loaded body in this unit, sorted by method (`BodyRef`).
	pub by_mth: Vec<(crate::ir::MethodId, u32)>,
	/// Why the sweep was abandoned, if it was.
	pub abort: Option<String>,
}

impl Marker {
	#[cold]
	#[inline(never)]
	pub fn fail(&mut self, why: String) {
		if self.abort.is_none() {
			self.abort = Some(why);
		}
	}

	#[inline]
	fn mark_in(&mut self, slot: u32, kind: Kind, id: u32) {
		let Some(Some(m)) = self.marks.get_mut(slot as usize) else {
			self.fail(format!("{:?} {} in a body slot {} that is not loaded", kind, id, slot));
			return;
		};
		let k = kind as usize;
		if id >= m.lens[k] {
			let len = m.lens[k];
			self.fail(format!("{:?} {} past the end of its arena ({}) in slot {}", kind, id, len, slot));
			return;
		}
		let w = &mut m.bits[k][(id / 64) as usize];
		let bit = 1u64 << (id % 64);
		if *w & bit == 0 {
			*w |= bit;
			self.work.push((slot, kind, id));
		}
	}

	#[inline]
	fn mark(&mut self, kind: Kind, id: u32) {
		match self.cur {
			// The attributes of a method with no loaded body here: its bare IDs name no swept object.
			Some(NO_BODY) => {}
			Some(slot) => self.mark_in(slot, kind, id),
			None => self.fail(format!("bare {:?} {} outside a method body", kind, id)),
		}
	}

	#[inline]
	pub fn insn(&mut self, id: InsnId) {
		self.mark(Kind::Insn, id.0);
	}

	#[inline]
	pub fn arg(&mut self, id: ArgId) {
		self.mark(Kind::Arg, id.0);
	}

	#[inline]
	pub fn ssa(&mut self, id: SsaVarId) {
		self.mark(Kind::Ssa, id.0);
	}

	#[inline]
	pub fn region(&mut self, id: RegionId) {
		self.mark(Kind::Region, id.0);
	}

	#[inline]
	pub fn cond(&mut self, id: CondId) {
		self.mark(Kind::Cond, id.0);
	}

	#[inline]
	pub fn compare(&mut self, id: CompareId) {
		self.mark(Kind::Compare, id.0);
	}

	#[inline]
	pub fn loop_(&mut self, id: LoopId) {
		self.mark(Kind::Loop, id.0);
	}

	/// A unit-scoped `CodeVar`.
	#[inline]
	pub fn code_var(&mut self, id: CodeVarId) {
		let Some(i) = id.index().checked_sub(self.cv_base) else {
			self.fail(format!("CodeVar {} of a dropped generation", id.0));
			return;
		};
		if i >= self.cv_len {
			self.fail(format!("CodeVar {} past the end of code_vars", id.0));
			return;
		}
		let w = &mut self.cv_bits[i / 64];
		let bit = 1u64 << (i % 64);
		if *w & bit == 0 {
			*w |= bit;
			self.cv_work.push(id);
		}
	}

	/// Slot of the loaded body `r` points into, `None` when that body is not loaded in this unit
	/// at `r.epoch` (a stale or foreign reference: its target is not in any swept arena).
	fn ref_slot<I>(&self, r: &BodyRef<I>) -> Option<u32> {
		let i = self.by_mth.binary_search_by(|e| e.0 .0.cmp(&r.mth.0)).ok()?;
		let slot = self.by_mth[i].1;
		match self.slot_keys[slot as usize] {
			Some((_, epoch)) if epoch == r.epoch => Some(slot),
			_ => None,
		}
	}

	pub fn insn_ref(&mut self, r: &BodyRef<InsnId>) {
		if let Some(slot) = self.ref_slot(r) {
			self.mark_in(slot, Kind::Insn, r.id.0);
		}
	}

	pub fn arg_ref(&mut self, r: &BodyRef<ArgId>) {
		if let Some(slot) = self.ref_slot(r) {
			self.mark_in(slot, Kind::Arg, r.id.0);
		}
	}

	pub fn ssa_ref(&mut self, r: &BodyRef<SsaVarId>) {
		if let Some(slot) = self.ref_slot(r) {
			self.mark_in(slot, Kind::Ssa, r.id.0);
		}
	}

	/// Run `f` with bare IDs resolved in the body of `(mth, epoch)` (an `InsnTree`'s source body),
	/// or skip it when that body is not loaded here at that epoch.
	pub fn with_body_of(&mut self, mth: crate::ir::MethodId, epoch: crate::ir::Epoch, f: impl FnOnce(&mut Marker)) {
		let r = BodyRef { mth, epoch, id: () };
		if let Some(slot) = self.ref_slot(&r) {
			let prev = self.cur.replace(slot);
			f(self);
			self.cur = prev;
		}
	}
}

/// Pass every body ID this value holds to the marker (PORTING.md 25 L1). Implemented next to
/// each struct that holds one; `tools/sweep_trace_audit.py` checks the list.
pub trait Trace {
	fn trace(&self, m: &mut Marker);
}

impl Trace for InsnId {
	#[inline]
	fn trace(&self, m: &mut Marker) {
		m.insn(*self);
	}
}

impl Trace for ArgId {
	#[inline]
	fn trace(&self, m: &mut Marker) {
		m.arg(*self);
	}
}

impl Trace for SsaVarId {
	#[inline]
	fn trace(&self, m: &mut Marker) {
		m.ssa(*self);
	}
}

impl Trace for RegionId {
	#[inline]
	fn trace(&self, m: &mut Marker) {
		m.region(*self);
	}
}

impl Trace for CondId {
	#[inline]
	fn trace(&self, m: &mut Marker) {
		m.cond(*self);
	}
}

impl Trace for CompareId {
	#[inline]
	fn trace(&self, m: &mut Marker) {
		m.compare(*self);
	}
}

impl Trace for LoopId {
	#[inline]
	fn trace(&self, m: &mut Marker) {
		m.loop_(*self);
	}
}

impl Trace for CodeVarId {
	#[inline]
	fn trace(&self, m: &mut Marker) {
		m.code_var(*self);
	}
}

/// Not swept: every block and every object of the rare arenas other than `loops` is a root
/// (`Unit::sweep`).
macro_rules! trace_root_ids {
	($($t:ty),*) => {$(
		impl Trace for $t {
			#[inline]
			fn trace(&self, _m: &mut Marker) {}
		}
	)*};
}
trace_root_ids!(BlockId, InsnContainerId, HandlerId, TryBlockId);

impl Trace for BodyRef<InsnId> {
	fn trace(&self, m: &mut Marker) {
		m.insn_ref(self);
	}
}

impl Trace for BodyRef<ArgId> {
	fn trace(&self, m: &mut Marker) {
		m.arg_ref(self);
	}
}

impl Trace for BodyRef<SsaVarId> {
	fn trace(&self, m: &mut Marker) {
		m.ssa_ref(self);
	}
}

impl<T: Trace> Trace for Option<T> {
	#[inline]
	fn trace(&self, m: &mut Marker) {
		if let Some(v) = self {
			v.trace(m);
		}
	}
}

impl<T: Trace> Trace for [T] {
	#[inline]
	fn trace(&self, m: &mut Marker) {
		for v in self {
			v.trace(m);
		}
	}
}

impl<T: Trace> Trace for Vec<T> {
	#[inline]
	fn trace(&self, m: &mut Marker) {
		self.as_slice().trace(m);
	}
}

impl<T: Trace + ?Sized> Trace for Box<T> {
	#[inline]
	fn trace(&self, m: &mut Marker) {
		(**self).trace(m);
	}
}

impl<T: Trace + ?Sized> Trace for crate::ir::Shared<T> {
	#[inline]
	fn trace(&self, m: &mut Marker) {
		self.get_ref().trace(m);
	}
}

impl<T: Trace> Trace for JList<T> {
	#[inline]
	fn trace(&self, m: &mut Marker) {
		for v in self.iter() {
			v.trace(m);
		}
	}
}

/// A value type that holds no body ID (an `AttrList` element type, ...).
#[macro_export]
macro_rules! trace_none {
	($($t:ty),* $(,)?) => {$(
		impl $crate::ir::sweep::Trace for $t {
			#[inline]
			fn trace(&self, _m: &mut $crate::ir::sweep::Marker) {}
		}
	)*};
}
