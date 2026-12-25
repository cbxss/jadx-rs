//! SPEC (wired into the crate in phase 4, when the referenced ported types exist).
//! The context every ported method receives. Frozen: ported files use exactly this.

use std::cell::Cell;

use crate::core::clsp::clsp_class::ClspClass;
use crate::core::clsp::clsp_method::ClspMethod;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::package_node::PackageNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::attributes::nodes::loop_info::LoopInfo;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::insn_container::InsnContainer;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::regions::abstract_region::AbstractRegion;
use crate::core::dex::regions::conditions::compare::Compare;
use crate::core::dex::regions::conditions::if_condition::IfCondition;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::trycatch::try_catch_block_attr::TryCatchBlockAttr;
use crate::java::JList;
use crate::ir::arena::ArenaId;
use crate::ir::{
	ArgId, BlockId, CompareId, CondId, HandlerId, InsnContainerId, InsnId, LoopId, RegionId, SsaVarId, TryBlockId,
	Arena, ChunkArena, GenArena, IdVec, ClassId, ClassInfoId, ClspClassId, ClspMethodId, CodeVarId, Epoch, FieldId, FieldInfoId, MethodId, MethodInfoId,
	PackageId, UnitId,
};

/// Storage for every root-scope object (`TYPES.tsv` scope `root`). `RootNode` has a field
/// `pub arenas: RootArenas` (not a Java field; the RootNode port adds it).
///
/// - `new ClassInfo(..)` → `root.arenas.class_infos.alloc(ClassInfo { .. })` (or `alloc_with`
///   when the object stores its own ID); read → `root.arenas.class_infos[id]`, write →
///   `&mut root.arenas.class_infos[id]`. Same for every arena below.
/// - Allocation is storage only. Java's interning/registration (`InfoStorage.putCls`,
///   `RootNode.classes.add`, ...) stays an explicit call/push exactly where Java does it.
/// - Other RootNode members are ported Java fields/getters: `root.get_info_storage()`,
///   `root.get_info_storage_mut()` (a `&mut` getter is how a Java caller mutates the returned object).
pub struct RootArenas {
	/// PORTING.md 31 a M4: the five largest root arenas are `ChunkArena`s (no doubling slack,
	/// no copy on growth; IDs as with `Arena`).
	pub classes: ChunkArena<ClassId, ClassNode>,
	pub methods: ChunkArena<MethodId, MethodNode>,
	pub fields: ChunkArena<FieldId, FieldNode>,
	pub packages: Arena<PackageId, PackageNode>,
	pub class_infos: Arena<ClassInfoId, ClassInfo>,
	pub method_infos: ChunkArena<MethodInfoId, MethodInfo>,
	pub field_infos: ChunkArena<FieldInfoId, FieldInfo>,
	pub clsp_classes: Arena<ClspClassId, ClspClass>,
	pub clsp_methods: Arena<ClspMethodId, ClspMethod>,
	/// Column (PORTING.md 21a "Method bodies"): where each method's most recent `Unit.bodies`
	/// entry is. Written by `Unit::put_body` in the same operation that appends the slot, never on
	/// read; `BodySlot::NONE` (also past the end) for a method that has no entry in any unit.
	pub method_body_slot: IdVec<MethodId, BodySlot>,
	/// Column (PORTING.md 26 B2): the interned `ClassInfo.makeRawFullName()` string that the
	/// `MethodInfo`s of the class share (`method_info::intern_raw_cls_name`).
	pub class_raw_name: IdVec<ClassInfoId, Option<crate::java::JStr>>,
	/// Column (PORTING.md 26 B4): the `METHOD_DETAILS` attribute object of each `MethodNode`.
	/// Java stores the `MethodNode` itself as the attribute value, one object per method; this is
	/// that object's identity, created at its first `addAttr` (`MethodDetails::into_attr`).
	pub method_details_attr: IdVec<MethodId, Option<crate::ir::AttrRef<MethodDetailsAttr>>>,
	/// Column (PORTING.md 26 B4): as `method_details_attr`, for each `ClspMethod`.
	pub clsp_method_details_attr: IdVec<ClspMethodId, Option<crate::ir::AttrRef<MethodDetailsAttr>>>,
}
use crate::core::dex::nodes::i_method_details::MethodDetailsAttr;

/// Location of a method's most recent body entry: its unit and the slot index in that unit's
/// `bodies` (PORTING.md 21a "Method bodies"). The `MULTI` bit marks a method that also has an
/// entry in an earlier unit (its class was re-linked by `link_units` / re-keyed by
/// `get_class_unit` after its bodies were loaded); only then can a unit other than `unit` hold
/// an entry for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodySlot {
	unit: UnitId,
	/// Slot index with the `MULTI` bit; `NO_SLOT` = no entry in any unit.
	slot: u32,
}

impl BodySlot {
	pub const NO_SLOT: u32 = u32::MAX;
	const MULTI: u32 = 1 << 31;
	pub const NONE: BodySlot = BodySlot { unit: UnitId(u32::MAX), slot: BodySlot::NO_SLOT };
}

impl Default for BodySlot {
	fn default() -> Self {
		BodySlot::NONE
	}
}
use crate::java::exceptions::NULL_POINTER_EXCEPTION;
use crate::jthrow;

/// Java `toString()` reached through a generic `T` or a `dyn` reference (`AttrList<T>` elements,
/// `Utils.listToString`, `"" + obj`, log `{}`): three tiers by the context the text needs
/// (PORTING.md resolved question 11). A type implements exactly ONE tier, the lowest its
/// `to_jstring` needs; the blanket impls below lift NoCx → Root → Cx, so a value of a lower tier
/// satisfies every higher bound.
///
/// Tier 0: `toString()` that reads only `self` (`java_to_string_no_cx!(Type);`).
pub trait JavaToStringNoCx {
	fn java_to_string_no_cx(&self) -> crate::java::JStr;
}

/// Tier 1: `toString()` that reads root arenas (`java_to_string_root!(Type);` next to
/// `fn to_jstring(&self, root: &RootNode)`; root IDs implement it by hand).
pub trait JavaToStringRoot {
	fn java_to_string_root(&self, root: &RootNode) -> crate::java::JStr;
}

/// Tier 2: `toString()` that reads a unit or a method body. Generic wrappers (`AttrList<T>`,
/// `Pair<T>`, `ImmutableList<E>`) implement this tier with `T: JavaToString`.
pub trait JavaToString {
	fn java_to_string(&self, cx: &Ctx<'_>) -> crate::java::JStr;
}

impl<T: JavaToStringNoCx + ?Sized> JavaToStringRoot for T {
	fn java_to_string_root(&self, _root: &RootNode) -> crate::java::JStr {
		self.java_to_string_no_cx()
	}
}

impl<T: JavaToStringRoot + ?Sized> JavaToString for T {
	fn java_to_string(&self, cx: &Ctx<'_>) -> crate::java::JStr {
		self.java_to_string_root(&*cx.root)
	}
}

/// A `Shared` handle renders as the object it points to (`AttrList` elements that are attribute
/// objects, `Shared<dyn ITypeBound>`, ...). Takes the guard only for the call.
impl<T: JavaToString + ?Sized> JavaToString for crate::ir::Shared<T> {
	fn java_to_string(&self, cx: &Ctx<'_>) -> crate::java::JStr {
		self.get_ref().java_to_string(cx)
	}
}

/// `impl JavaToStringNoCx for $t` delegating to the cx-free `to_jstring(&self)`.
#[macro_export]
macro_rules! java_to_string_no_cx {
	($($t:ty),* $(,)?) => {$(
		impl $crate::ir::context::JavaToStringNoCx for $t {
			fn java_to_string_no_cx(&self) -> $crate::java::JStr {
				self.to_jstring()
			}
		}
	)*};
}

/// `impl JavaToStringRoot for $t` delegating to `to_jstring(&self, root: &RootNode)`.
#[macro_export]
macro_rules! java_to_string_root {
	($($t:ty),* $(,)?) => {$(
		impl $crate::ir::context::JavaToStringRoot for $t {
			fn java_to_string_root(
				&self,
				root: &$crate::core::dex::nodes::root_node::RootNode,
			) -> $crate::java::JStr {
				self.to_jstring(root)
			}
		}
	)*};
}

// Java's own types: `String.valueOf(x)` / `Integer.toString` / `Boolean.toString` /
// `Character.toString` / `Float.toString` / `Double.toString` / boxed `toString`.
impl JavaToStringNoCx for crate::java::JStr {
	fn java_to_string_no_cx(&self) -> crate::java::JStr {
		self.clone()
	}
}

macro_rules! java_to_string_no_cx_int {
	($($t:ty),*) => {$(
		impl JavaToStringNoCx for $t {
			fn java_to_string_no_cx(&self) -> crate::java::JStr {
				crate::java::JStr::from(self.to_string().as_str())
			}
		}
	)*};
}
// Rust's decimal integer formatting equals `Integer/Long/Short/Byte.toString` (sign + digits).
java_to_string_no_cx_int!(i8, i16, i32, i64);

impl JavaToStringNoCx for bool {
	fn java_to_string_no_cx(&self) -> crate::java::JStr {
		crate::java::JStr::from(if *self { "true" } else { "false" })
	}
}

/// Java `char` (`u16`): `String.valueOf(c)` is the one UTF-16 unit, lone surrogates kept.
impl JavaToStringNoCx for u16 {
	fn java_to_string_no_cx(&self) -> crate::java::JStr {
		crate::java::JStr::from_utf16(&[*self])
	}
}

impl JavaToStringNoCx for f32 {
	fn java_to_string_no_cx(&self) -> crate::java::JStr {
		crate::java::JStr::from(crate::java::fmt::float_to_string(*self).as_str())
	}
}

impl JavaToStringNoCx for f64 {
	fn java_to_string_no_cx(&self) -> crate::java::JStr {
		crate::java::JStr::from(crate::java::fmt::double_to_string(*self).as_str())
	}
}

/// A nullable Java reference: `String.valueOf(obj)` is `"null"` for `null`, else `obj.toString()`.
impl<T: JavaToStringNoCx> JavaToStringNoCx for Option<T> {
	fn java_to_string_no_cx(&self) -> crate::java::JStr {
		match self {
			Some(v) => v.java_to_string_no_cx(),
			None => crate::java::JStr::from("null"),
		}
	}
}

impl JavaToStringNoCx for crate::java::JavaBoxed {
	fn java_to_string_no_cx(&self) -> crate::java::JStr {
		self.to_jstring()
	}
}

/// The object type stored in `AttributeStorage` (`OWNERSHIP.tsv`: `AttrRef<dyn Attr>`; TYPES.tsv
/// `AttrRef<IJadxAttribute>` reads as this): every attribute, core or input-API, as one erased core
/// trait (PORTING.md resolved question 11 "Attribute plumbing").
///
/// - `to_attr_string_cx` is Java `toAttrString()` (default body: `toString()`); required.
///   Core attribute classes put their text here and never implement the cx-free
///   `IJadxAttribute::to_attr_string`; input-API attribute classes get
///   `to_attr_string_cx = self.to_attr_string()` from `input_attrs!` in `attribute_storage.rs`.
/// - `JavaObject`: `getClass().getSimpleName()` / un-overridden `Object.toString()` of an erased
///   attribute (`AttrNode` debug, `DebugModAttr`). Each attribute struct has a `java_object!`
///   line in its own crate.
/// - `Send + Sync`: attributes live in `LazyLock` statics (`MethodInlineAttr` with an `InsnTree`);
///   `Shared<dyn Attr>` is `Send` only when `dyn Attr: Send + Sync`.
///
/// Upcast to the input-API view with `&*a as &dyn IJadxAttribute`; downcast with
/// `Shared::downcast::<C>(|a| a)`.
pub trait Attr:
	jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute
	+ crate::java::object::JavaObject
	+ std::any::Any
	+ Send
	+ Sync
{
	/// Java `toAttrString()`.
	fn to_attr_string_cx(&self, cx: &Ctx<'_>) -> crate::java::JStr;

	/// Not Java (PORTING.md 25 L1): pass every body ID this attribute holds to the sweep's marker
	/// (Java: the references the garbage collector follows). Every attribute type implements it,
	/// as a no-op when it holds none (`tools/sweep_trace_audit.py`).
	fn trace(&self, m: &mut crate::ir::sweep::Marker);
}

/// Decompilation unit: a top-level class with its inner/anonymous/lambda classes.
pub struct Unit {
	pub id: UnitId,
	pub top: ClassId,
	/// One slot per method with a body entry in this unit, appended at its first entry
	/// (`put_body`) and never removed or moved (a slot index is a location: see
	/// `RootArenas.method_body_slot`). The body is `None` while unloaded (`MethodNode.unload`),
	/// `Some` after `load` (or a write to an unloaded node, `body_mut_or_create`).
	/// order: never iterated in order (`body_keys` has no order-sensitive caller).
	bodies: Vec<BodyEntry>,
	/// A `CodeVarId` is held by a body of this unit (an `SSAVar`, a `DeclareVariablesAttr` of a
	/// region), transiently during a pass, or by a `ForeignSsaVar` of an `InsnTree` copied out of
	/// one of this unit's bodies (`MethodInlineAttr` / `FieldInitInsnAttr`, pinned attributes that
	/// outlive the body). When no body is left and no tree holds one (`escaped_code_vars` empty), the
	/// CodeVars are unreachable (Java: collected) and `reset_code_vars_if_no_body` drops them; IDs
	/// are not reused (`GenArena`, PORTING.md 23 M3).
	pub code_vars: GenArena<CodeVarId, CodeVar>,
	/// Not Java (PORTING.md 23 M3, 26 B3): every `CodeVarId` of this unit that an `InsnTree`
	/// recorded (`InsnTree::copy_from`), sorted, no duplicates. Java keeps such a CodeVar alive
	/// through the pinned attribute's `InsnNode -> RegisterArg -> SSAVar -> CodeVar` chain, and
	/// `RegisterArg.toString()` of the copy (or of a register materialized from it in any body of
	/// any unit, `MethodBody::s_var_view`) reads its name. Those holders are not all reachable from
	/// this unit, so these CodeVars are sweep roots, and while the list is non-empty this unit's
	/// CodeVars are never dropped as a whole (`reset_code_vars_if_no_body`).
	escaped_code_vars: Vec<CodeVarId>,
	/// Not Java (PORTING.md 25 L1): number of `ProcessClass.process` calls running on this unit
	/// (nested ones included). A pass up the stack may hold body IDs of this unit in locals, so
	/// `sweep` runs only in the outermost one.
	pub busy: u32,
	/// Not Java (PORTING.md 26 B3): set while `ProcessClass.generateCode` processes the
	/// dependencies of a class of this unit. A dependency linked into this unit (e.g. a
	/// `$$ExternalSyntheticLambda` top-level class) is processed on it, and sweeping the whole
	/// unit after each of them repeats the full mark; the sweep is recorded in `sweep_pending`
	/// instead and runs once after the dependency loops, before the class's codegen.
	pub defer_sweep: bool,
	pub sweep_pending: bool,
}

/// One `Unit.bodies` slot: the method, its current body, and the pins/retired bodies of that
/// method in this unit (see `BodyPins`).
struct BodyEntry {
	mth: MethodId,
	/// Not Java (PORTING.md 27): the slot's drop mark (`ir/body_drop.rs`), only looked at when
	/// `body` is `None` (so the loaded-body path of `Unit::body` is unchanged): 0 for an ordinary
	/// slot; `DROPPED` when the K2 body drop freed the body (`Unit::body` / `body_mut` panic); or an
	/// audit mark (`JADX_DROP_AUDIT=1`): the body is kept in `BodyPins.audit` and `Unit::body` /
	/// `body_mut` record the read and return it. Every `put_body` resets it (an audit body goes back
	/// into `body` first). A `Cell` so that `Unit::body(&self)` can record an audit read; it fits in
	/// the slot's padding (the entry stays 24 B).
	mark: Cell<u8>,
	body: Option<Box<MethodBody>>,
	/// `None` until the first `pin_body` of this method in this unit (most methods never get one).
	pins: Option<Box<BodyPins>>,
}

const _: () = assert!(std::mem::size_of::<BodyEntry>() == 24);

impl BodyEntry {
	/// The slot's loaded body for unit-internal code (sweep, compaction, `raw_body`): the current
	/// body, or the audit-marked one in `BodyPins.audit` (it is loaded, only parked so that its
	/// reads take the marked path). `None` for an unloaded or dropped body.
	#[inline]
	fn live(&self) -> Option<&MethodBody> {
		match self.body.as_deref() {
			Some(b) => Some(b),
			None => self.audit_body(),
		}
	}

	fn live_mut(&mut self) -> Option<&mut MethodBody> {
		match self.body {
			Some(ref mut b) => Some(&mut **b),
			None => self.pins.as_deref_mut().and_then(|p| p.audit.as_deref_mut()),
		}
	}

	#[cold]
	fn audit_body(&self) -> Option<&MethodBody> {
		self.pins.as_deref().and_then(|p| p.audit.as_deref())
	}

	/// Clear the mark; an audit-marked body goes back into `body`. Returns the old mark.
	fn take_mark(&mut self) -> u8 {
		let mark = self.mark.replace(0);
		if mark != 0 && mark & crate::ir::body_drop::DROPPED == 0 {
			if let Some(b) = self.pins.as_deref_mut().and_then(|p| p.audit.take()) {
				self.body = Some(b);
			}
		}
		mark
	}

	/// Put `mark` back (after `take_mark`); an audit mark parks the body in `BodyPins.audit` again.
	fn set_mark(&mut self, mark: u8) {
		if mark == 0 {
			return;
		}
		if mark & crate::ir::body_drop::DROPPED == 0 {
			if let Some(b) = self.body.take() {
				self.pins.get_or_insert_with(Default::default).audit = Some(b);
			}
		}
		self.mark.set(mark);
	}
}

/// Not a Java type. In Java, an object of a method body that a node outside that body still
/// references (e.g. the `InsnArg` held by a pinned `FieldReplaceAttr`) stays alive and usable after
/// `MethodNode.unload()` / reload. Here unload drops the body, so the holder pins the body when it
/// takes the reference (`Ctx::pin_body`). When a pinned body is replaced, it moves to `retired`
/// under its epoch and stays readable through `Ctx::body_at` / `Ctx::with_body_at` /
/// `Ctx::with_body_at_view`.
/// Pins are counted per holder; when the last holder lets go (`Ctx::unpin_body`, Java: the object
/// becomes unreachable and is collected) the pin and its retired body are dropped.
/// Stored in the method's body slot (PORTING.md 21a: the peak pinned count per unit is up to 100
/// on antennapod, too many for a per-unit linear list); per slot it holds one or two epochs.
#[derive(Default)]
struct BodyPins {
	/// `(epoch, holder count)`; count > 0.
	pinned: Vec<(Epoch, usize)>,
	retired: Vec<(Epoch, Box<MethodBody>)>,
	/// Not Java (PORTING.md 27, `JADX_DROP_AUDIT=1` only): the loaded body of an audit-marked slot
	/// (see `BodyEntry.mark`).
	audit: Option<Box<MethodBody>>,
}


impl Unit {
	/// A unit with no body entries (`RootNode.get_class_unit`; the `with_unit` placeholder).
	pub fn new(id: UnitId, top: ClassId) -> Unit {
		Unit {
			id,
			top,
			bodies: Vec::new(),
			code_vars: GenArena::new(),
			escaped_code_vars: Vec::new(),
			busy: 0,
			defer_sweep: false,
			sweep_pending: false,
		}
	}

	/// Not Java (PORTING.md 23 M3, 26 B3): `cv`, a `CodeVarId` of this unit, was stored outside its
	/// bodies (see `escaped_code_vars`); it stays for the rest of the run.
	pub fn mark_code_var_escaped(&mut self, cv: CodeVarId) {
		if let Err(i) = self.escaped_code_vars.binary_search_by_key(&cv.0, |c| c.0) {
			self.escaped_code_vars.insert(i, cv);
		}
	}

	/// Not Java (PORTING.md 23 M3): `MethodNode.unload` calls this after dropping a body. When no
	/// slot of this unit has a loaded body or a retired (pinned) one, and no `InsnTree` holds one
	/// of its CodeVars (`escaped_code_vars`), nothing references this unit's CodeVars any more, so
	/// they are dropped (Java: garbage collected). IDs continue after
	/// the dropped ones, so identity-hash order is unchanged and a stale ID panics.
	pub fn reset_code_vars_if_no_body(&mut self) {
		if self.code_vars.is_empty() || !self.escaped_code_vars.is_empty() {
			return;
		}
		// Reverse: unload runs in slot order, so a still-loaded body is usually near the end.
		let any_body = self.bodies.iter().rev().any(|e| {
			e.live().is_some() || e.pins.as_deref().is_some_and(|p| !p.retired.is_empty())
		});
		if !any_body {
			self.code_vars.reset_keep_ids();
		}
	}

	/// Not Java (PORTING.md §35 R2, R3): free the type bounds (R2) and the dominance table (R3) of
	/// every loaded body of this unit whose top-level class is `PROCESS_COMPLETE` (all passes ran;
	/// only passes read them, and a class processed again reloads its bodies). Called with the
	/// sweep, where no pass of this unit is on the stack, and before it, so that objects only the
	/// bounds held are swept too.
	pub fn release_parked_analysis(&mut self, root: &RootNode) {
		use crate::core::dex::nodes::process_state::ProcessState;
		for entry in self.bodies.iter_mut() {
			let cls = MethodNode::get_parent_class(root, entry.mth);
			let top = ClassNode::get_top_parent_class(root, cls);
			if ClassNode::get_state(root, top) != ProcessState::PROCESS_COMPLETE {
				continue;
			}
			if let Some(body) = entry.live_mut() {
				for v in body.ssa_vars.items_mut() {
					v.release_bounds();
				}
				body.block_dom.release();
			}
		}
	}

	/// Not Java (PORTING.md 23 M1): trim every arena of every loaded body of this unit, and the
	/// unit's `code_vars`, to exact capacity. Called where a class is left loaded after
	/// processing (`ProcessClass.process`); layout only, IDs and contents are unchanged.
	pub fn compact_bodies(&mut self) {
		for entry in self.bodies.iter_mut() {
			if let Some(body) = entry.live_mut() {
				body.shrink_arenas();
			}
		}
		self.code_vars.shrink_exact();
	}

	/// Not Java (PORTING.md 25 L1): free every object of this unit's loaded bodies (swept arenas:
	/// insns, args, SSA vars, regions, conditions, compares) and of its `code_vars` that is not
	/// reachable from the unit's roots (see `ir/sweep.rs`): Java's garbage collector frees these.
	/// Called where a class stays loaded after processing, with no pass of this unit on the stack.
	/// A pinned current body is swept like any other: its pin holders (`FieldReplaceAttr`s on the
	/// fields of its own class) are traced with the unit's class and field nodes. Retired bodies
	/// are never swept (PORTING.md 26 B3); every object in them is a root for the CodeVars and
	/// `BodyRef`s it holds. Returns the number of objects freed, or `None` when the sweep was
	/// skipped or abandoned.
	pub fn sweep(&mut self, root: &RootNode) -> Option<usize> {
		use crate::ir::sweep::{BodyMarks, Kind, Marker, Trace};
		let audit = sweep_audit();
		let n = self.bodies.len();
		let mut marks: Vec<Option<BodyMarks>> = Vec::with_capacity(n);
		let mut slot_keys = Vec::with_capacity(n);
		let mut by_mth: Vec<(MethodId, u32)> = Vec::new();
		for (i, e) in self.bodies.iter().enumerate() {
			match e.live() {
				Some(b) => {
					marks.push(Some(BodyMarks::new([
						b.insns.len(),
						b.args.len(),
						b.ssa_vars.len(),
						b.regions.len(),
						b.conds.len(),
						b.compares.len(),
						b.rare.as_deref().map_or(0, |r| r.loops.len()),
					])));
					slot_keys.push(Some((e.mth, b.epoch)));
					by_mth.push((e.mth, i as u32));
				}
				None => {
					marks.push(None);
					slot_keys.push(None);
				}
			}
		}
		if by_mth.is_empty() {
			// PORTING.md 31 a M1: no loaded body is left (typically every body was K2-dropped by
			// `drop_completed_bodies`, which does not go through `MethodNode.unload`). Nothing can
			// reach this unit's CodeVars any more unless a retired body or an `InsnTree` holds one,
			// which `reset_code_vars_if_no_body` checks; otherwise they are dropped, as Java's
			// garbage collector frees them. IDs continue after the dropped ones.
			// PORTING.md 31 c: in sweep-audit mode nothing is freed (as for the swept arenas), so the
			// CodeVars are kept and the audit run sees main's state.
			if !audit {
				self.reset_code_vars_if_no_body();
			}
			return None;
		}
		by_mth.sort_unstable_by_key(|e| e.0 .0);
		let cv_len = self.code_vars.len();
		let mut m = Marker {
			cur: None,
			marks,
			work: Vec::new(),
			cv_bits: vec![0u64; cv_len.div_ceil(64)],
			cv_base: self.code_vars.base(),
			cv_len,
			cv_work: Vec::new(),
			slot_keys,
			by_mth,
			abort: None,
		};
		// Roots: each loaded body's `MethodNode` fields, its blocks and rare-arena objects (never
		// swept), and the attributes of its `MethodNode`.
		for (i, e) in self.bodies.iter().enumerate() {
			if let Some(b) = e.live() {
				m.cur = Some(i as u32);
				b.trace_roots(&mut m);
				root.arenas.methods[e.mth].attr_node().trace(&mut m);
			}
		}
		// The attributes of the unit's class and field nodes (`BodyRef`s, `InsnTree`s), and of
		// its methods without a loaded body here (their bare IDs name no loaded body). The
		// classes: every class under a top-level class of this unit (`unit_member_tops`: its top,
		// tops whose groups were linked into it, tops split off it), under the current top of
		// each class with an entry here, and each such class itself.
		let mut tops: Vec<ClassId> = Vec::new();
		root.unit_member_tops(self.id, self.top, &mut tops);
		let mut classes: Vec<ClassId> = Vec::with_capacity(self.bodies.len());
		for e in self.bodies.iter() {
			let c = MethodNode::get_parent_class(root, e.mth);
			classes.push(c);
			tops.push(ClassNode::get_top_parent_class(root, c));
		}
		tops.sort_unstable_by_key(|c| c.0);
		tops.dedup();
		let mut k = classes.len();
		classes.extend_from_slice(&tops);
		while k < classes.len() {
			let c = classes[k];
			k += 1;
			for &inner in ClassNode::get_inner_classes(root, c) {
				classes.push(inner);
			}
		}
		classes.sort_unstable_by_key(|c| c.0);
		classes.dedup();
		for &c in &classes {
			m.cur = None;
			root.arenas.classes[c].attr_node().trace(&mut m);
			for &f in ClassNode::get_fields(root, c) {
				root.arenas.fields[f].attr_node().trace(&mut m);
			}
			for &mth in ClassNode::get_methods(root, c) {
				if m.by_mth.binary_search_by_key(&mth.0, |e| e.0 .0).is_err() {
					m.cur = Some(crate::ir::sweep::NO_BODY);
					root.arenas.methods[mth].attr_node().trace(&mut m);
				}
			}
		}
		// Retired (pinned, replaced) bodies: not swept; every object in them is a root. Their bare
		// IDs name no swept object (`NO_BODY`); their CodeVars and `BodyRef`s are marked.
		m.cur = Some(crate::ir::sweep::NO_BODY);
		for e in self.bodies.iter() {
			if let Some(p) = e.pins.as_deref() {
				for (_, b) in p.retired.iter() {
					b.trace_all(&mut m);
				}
			}
		}
		m.cur = None;
		// CodeVars an `InsnTree` recorded (their holders may be in other units).
		for &cv in &self.escaped_code_vars {
			m.code_var(cv);
		}
		loop {
			if let Some((slot, kind, id)) = m.work.pop() {
				let b: &MethodBody = self.bodies[slot as usize].live().expect("marked slot has a body");
				m.cur = Some(slot);
				let found = match kind {
					Kind::Insn => b.insns.try_get(InsnId(id)).map(|x| x.trace(&mut m)),
					Kind::Arg => b.args.try_get(ArgId(id)).map(|x| x.trace(&mut m)),
					Kind::Ssa => b.ssa_vars.try_get(SsaVarId(id)).map(|x| x.trace(&mut m)),
					Kind::Region => b.regions.try_get(RegionId(id)).map(|x| x.trace(&mut m)),
					Kind::Cond => b.conds.try_get(CondId(id)).map(|x| x.trace(&mut m)),
					Kind::Compare => b.compares.try_get(CompareId(id)).map(|x| x.trace(&mut m)),
					Kind::Loop => b.rare.as_deref().and_then(|r| r.loops.try_get(LoopId(id))).map(|x| x.trace(&mut m)),
				};
				if found.is_none() {
					m.fail(format!("reachable {:?} {} in slot {} was already swept", kind, id, slot));
				}
				continue;
			}
			if let Some(cv) = m.cv_work.pop() {
				m.cur = None;
				match self.code_vars.try_get(cv) {
					Some(c) => c.trace(&mut m),
					None => m.fail(format!("reachable CodeVar {} was already swept", cv.0)),
				}
				continue;
			}
			break;
		}
		if let Some(why) = m.abort {
			if audit {
				eprintln!("sweep audit: unit of {} not swept: {}", ClassNode::get_full_name(root, self.top), why);
			}
			return None;
		}
		let mut freed = 0usize;
		for (e, marks) in self.bodies.iter_mut().zip(m.marks.iter()) {
			if let (Some(b), Some(mk)) = (e.live_mut(), marks.as_ref()) {
				freed += b.insns.sweep(&mk.bits[Kind::Insn as usize], audit);
				freed += b.args.sweep(&mk.bits[Kind::Arg as usize], audit);
				freed += b.ssa_vars.sweep(&mk.bits[Kind::Ssa as usize], audit);
				freed += b.regions.sweep(&mk.bits[Kind::Region as usize], audit);
				freed += b.conds.sweep(&mk.bits[Kind::Cond as usize], audit);
				freed += b.compares.sweep(&mk.bits[Kind::Compare as usize], audit);
				if let Some(r) = b.rare.as_deref_mut() {
					freed += r.loops.sweep(&mk.bits[Kind::Loop as usize], audit);
				}
			}
		}
		freed += self.code_vars.sweep(&m.cv_bits, audit);
		if audit {
			eprintln!("sweep audit: swept {} dead in unit of {}", freed, ClassNode::get_full_name(root, self.top));
		}
		Some(freed)
	}

	/// The slot of `mth`'s entry in this unit, if it has one (PORTING.md 21a "Method bodies").
	#[inline]
	pub fn slot_of(&self, root: &RootNode, mth: MethodId) -> Option<u32> {
		self.find_slot(&root.arenas.method_body_slot, mth)
	}

	#[inline]
	fn find_slot(&self, column: &IdVec<MethodId, BodySlot>, mth: MethodId) -> Option<u32> {
		let loc: BodySlot = match column.slot(mth) {
			Some(&loc) if loc.slot != BodySlot::NO_SLOT => loc,
			_ => return None,
		};
		if loc.unit == self.id {
			// Bounds-checked: the `with_unit` placeholder has this id and no slots. A slot holding
			// `mth` in this unit's own `bodies` is its entry here. On a mismatch (another `Unit`
			// value with the same id wrote the column, e.g. a test's standalone unit) fall through:
			// the `MULTI` bit and the scan answer, as for any unit the column does not name.
			let slot = loc.slot & !BodySlot::MULTI;
			if let Some(e) = self.bodies.get(slot as usize) {
				if e.mth == mth {
					return Some(slot);
				}
			}
		}
		if loc.slot & BodySlot::MULTI == 0 {
			// The only entry of `mth` is in the unit that wrote the column.
			return None;
		}
		self.scan_slot(mth)
	}

	/// Multi-unit case: an earlier entry of a re-linked class's method (see `BodySlot`).
	#[cold]
	#[inline(never)]
	fn scan_slot(&self, mth: MethodId) -> Option<u32> {
		self.bodies.iter().position(|e| e.mth == mth).map(|i| i as u32)
	}

	/// Java-map `containsKey`: `mth` has an entry here, loaded or not (a dropped body's slot too,
	/// PORTING.md 27).
	#[inline]
	pub fn has_body(&self, root: &RootNode, mth: MethodId) -> bool {
		self.slot_of(root, mth).is_some()
	}

	/// The loaded body of `mth` in this unit, `None` when it has no entry or is unloaded.
	///
	/// PORTING.md 27: panics ("dropped body", never a Java exception, `java_try` re-raises it) when
	/// the body was dropped by the K2 body drop; Java still holds that body, so a read of it here
	/// is a hole in the keep rules (`core/process_class.rs` `drop_completed_bodies`). The mark is
	/// only looked at on the no-body path, so a loaded body is returned exactly as before.
	#[inline]
	pub fn body(&self, root: &RootNode, mth: MethodId) -> Option<&MethodBody> {
		let slot = self.slot_of(root, mth)?;
		let e = &self.bodies[slot as usize];
		match e.body.as_deref() {
			Some(b) => Some(b),
			None => Unit::marked_body(root, mth, e),
		}
	}

	/// `body` for the usual case, small enough to stay a leaf function: `mth`'s latest entry is in
	/// this unit and loaded. `None` says nothing (`body` decides).
	#[inline(always)]
	fn loaded_body(&self, root: &RootNode, mth: MethodId) -> Option<&MethodBody> {
		let loc = root.arenas.method_body_slot.slot(mth)?;
		if loc.unit != self.id {
			return None;
		}
		// `NO_SLOT` without the `MULTI` bit is past the end of any `bodies`.
		let e = self.bodies.get((loc.slot & !BodySlot::MULTI) as usize)?;
		if e.mth != mth {
			return None;
		}
		e.body.as_deref()
	}

	/// `body` on a slot without a current body: `None`, unless it is marked (panic on a dropped
	/// body; an audit read is recorded and the audit-marked body returned).
	#[cold]
	#[inline(never)]
	fn marked_body<'u>(root: &RootNode, mth: MethodId, e: &'u BodyEntry) -> Option<&'u MethodBody> {
		if e.mark.get() == 0 {
			return None;
		}
		crate::ir::body_drop::marked_read(root, mth, &e.mark);
		e.audit_body()
	}

	/// `&mut` twin of `body` (same panic on a dropped body).
	#[inline]
	pub fn body_mut(&mut self, root: &RootNode, mth: MethodId) -> Option<&mut MethodBody> {
		if self.loaded_body(root, mth).is_some() {
			let slot = root.arenas.method_body_slot.slot(mth)?.slot & !BodySlot::MULTI;
			return self.bodies[slot as usize].body.as_deref_mut();
		}
		self.body_mut_slow(root, mth)
	}

	#[cold]
	#[inline(never)]
	fn body_mut_slow(&mut self, root: &RootNode, mth: MethodId) -> Option<&mut MethodBody> {
		let slot = self.slot_of(root, mth)?;
		let e = &mut self.bodies[slot as usize];
		if e.body.is_none() && e.mark.get() != 0 {
			crate::ir::body_drop::marked_read(root, mth, &e.mark);
			return e.live_mut();
		}
		e.body.as_deref_mut()
	}

	/// Not Java (PORTING.md 27): the raw probe for unit-internal code (the drop loop, `body_at`):
	/// the loaded body of `mth` here, `None` for no entry, an unloaded body or a dropped one. Never
	/// panics and records no audit read.
	#[inline]
	pub fn raw_body(&self, root: &RootNode, mth: MethodId) -> Option<&MethodBody> {
		let slot = self.slot_of(root, mth)?;
		self.bodies[slot as usize].live()
	}

	/// Not Java (PORTING.md 27): whether the body of `mth` here was dropped (`drop_body`). Never
	/// panics.
	pub fn is_dropped(&self, root: &RootNode, mth: MethodId) -> bool {
		self.slot_of(root, mth)
			.is_some_and(|s| self.bodies[s as usize].mark.get() & crate::ir::body_drop::DROPPED != 0)
	}

	/// Not Java (PORTING.md 27): whether a holder pinned `mth`'s loaded body here at its current
	/// epoch (keep rule (6): dropping it would only move it, unswept and unshrunk, to `retired`).
	/// Never panics.
	pub fn is_pinned_current(&self, root: &RootNode, mth: MethodId) -> bool {
		let Some(slot) = self.slot_of(root, mth) else { return false };
		let e = &self.bodies[slot as usize];
		match (e.live(), e.pins.as_deref()) {
			(Some(b), Some(p)) => p.pinned.iter().any(|&(x, _)| x == b.epoch),
			_ => false,
		}
	}

	/// Not Java (PORTING.md 27, `JADX_DROP_AUDIT=1`): an epoch-accessor read (`Ctx::body_at` /
	/// `with_body_at`) of the marked loaded body `e` of `mth` at `epoch`. Unless a holder pinned
	/// that epoch (then a real drop's retired copy would serve it) it is recorded as a read
	/// (`body_drop::marked_read`): after a real drop there is no copy to read.
	#[cold]
	#[inline(never)]
	fn epoch_read(root: &RootNode, mth: MethodId, e: &BodyEntry, epoch: Epoch) {
		if !e.pins.as_deref().is_some_and(|p| p.pinned.iter().any(|&(x, _)| x == epoch)) {
			crate::ir::body_drop::marked_read(root, mth, &e.mark);
		}
	}

	/// Not Java (PORTING.md 27): the K2 body drop of `mth`'s loaded body. The body is freed, or
	/// moves to `retired` when a holder pinned it (as on unload, `replace_body`; the drop never
	/// does this, keep rule (6) keeps a pinned body), and the slot keeps a `DROPPED` mark:
	/// `has_body` stays true, `Unit::body` / `body_mut` panic, `Ctx::body_at` / `with_body_at`
	/// read a retired copy or panic "dropped body". Root IDs, slots and CodeVar IDs are not touched.
	pub fn drop_body(&mut self, column: &mut IdVec<MethodId, BodySlot>, mth: MethodId) {
		self.replace_body(column, mth, None);
		let slot = self.find_slot(column, mth).expect("body slot");
		self.bodies[slot as usize].mark.set(crate::ir::body_drop::DROPPED);
	}

	/// Not Java (`ir/process_record.rs`): mark the slot of the unloaded method `mth` as a dropped
	/// body, as `drop_body` leaves it.
	pub fn mark_dropped(&mut self, column: &IdVec<MethodId, BodySlot>, mth: MethodId) {
		if let Some(slot) = self.find_slot(column, mth) {
			let e = &mut self.bodies[slot as usize];
			debug_assert!(e.body.is_none());
			e.mark.set(crate::ir::body_drop::DROPPED);
		}
	}

	/// Not Java (PORTING.md 27, `JADX_DROP_AUDIT=1`): mark `mth`'s loaded slot with an audit
	/// `kind` without dropping its body. The body is parked in `BodyPins.audit` so that a read takes
	/// the marked path of `body` / `body_mut` and is recorded (`body_drop::marked_read`); the sweep
	/// and every other unit-internal reader see it as loaded (`BodyEntry::live`).
	pub fn mark_body(&mut self, root: &RootNode, mth: MethodId, kind: u8) {
		let slot = self.slot_of(root, mth).expect("body slot");
		let e = &mut self.bodies[slot as usize];
		e.take_mark();
		e.set_mark(kind);
	}

	/// Java-map `put(mth, body)`: replace the body in `mth`'s slot, or append a slot (and write
	/// its location into `column` in the same step). Returns the replaced body.
	pub fn put_body(
		&mut self,
		column: &mut IdVec<MethodId, BodySlot>,
		mth: MethodId,
		body: Option<Box<MethodBody>>,
	) -> Option<Box<MethodBody>> {
		if let Some(slot) = self.find_slot(column, mth) {
			let e = &mut self.bodies[slot as usize];
			// PORTING.md 27: a put replaces whatever the slot held (an audit-marked body is the
			// current one; a dropped body is gone).
			e.take_mark();
			return std::mem::replace(&mut e.body, body);
		}
		let slot = u32::try_from(self.bodies.len()).ok().filter(|&s| s < BodySlot::MULTI).expect("body slot overflow");
		self.bodies.push(BodyEntry { mth, mark: Cell::new(0), body, pins: None });
		let loc: &mut BodySlot = column.slot_or_default(mth);
		// Any earlier entry is in another unit (this unit had none): from now on `mth` has entries
		// in more than one unit.
		let multi = if loc.slot == BodySlot::NO_SLOT { 0 } else { BodySlot::MULTI };
		*loc = BodySlot { unit: self.id, slot: slot | multi };
		None
	}

	/// The methods with an entry in this unit (Java: the map's key set).
	pub fn body_keys(&self) -> impl Iterator<Item = MethodId> + '_ {
		self.bodies.iter().map(|e| e.mth)
	}

	/// `MethodNode.unload` / `load`: `put_body`, keeping the replaced body if it is pinned.
	pub fn replace_body(&mut self, column: &mut IdVec<MethodId, BodySlot>, mth: MethodId, body: Option<Box<MethodBody>>) {
		if let Some(old) = self.put_body(column, mth, body) {
			// `put_body` returned a body, so `mth` has a slot here.
			let slot = self.find_slot(column, mth).expect("body slot");
			if let Some(p) = self.bodies[slot as usize].pins.as_deref_mut() {
				let epoch = old.epoch;
				if p.pinned.iter().any(|&(e, _)| e == epoch) {
					p.put_retired(epoch, old);
				}
			}
		}
	}

	fn pins(&self, root: &RootNode, mth: MethodId) -> Option<&BodyPins> {
		let slot = self.slot_of(root, mth)?;
		self.bodies[slot as usize].pins.as_deref()
	}

	fn pins_mut(&mut self, root: &RootNode, mth: MethodId) -> Option<&mut BodyPins> {
		let slot = self.slot_of(root, mth)?;
		self.bodies[slot as usize].pins.as_deref_mut()
	}
}

impl BodyPins {
	/// Java-map `put((mth, epoch), body)` on the retired bodies.
	fn put_retired(&mut self, epoch: Epoch, body: Box<MethodBody>) {
		match self.retired.iter_mut().find(|(e, _)| *e == epoch) {
			Some(r) => r.1 = body,
			None => self.retired.push((epoch, body)),
		}
	}

	fn take_retired(&mut self, epoch: Epoch) -> Option<Box<MethodBody>> {
		let i = self.retired.iter().position(|(e, _)| *e == epoch)?;
		Some(self.retired.swap_remove(i).1)
	}

	fn retired(&self, epoch: Epoch) -> Option<&MethodBody> {
		self.retired.iter().find(|(e, _)| *e == epoch).map(|(_, b)| &**b)
	}
}

/// Everything `MethodNode` holds between `load()` and `unload()`, plus its arenas.
/// Field list: OWNERSHIP.tsv rows with scope `body(MethodBody)`; arenas for every body-scope type.
/// Allocation is storage only: registering an object in a Java list (e.g. `MethodNode.sVars`) is a
/// separate explicit push, as in Java.
pub struct MethodBody {
	pub epoch: Epoch,

	// ---- arenas (one per body-scope type, `ids.rs`) ----
	pub blocks: Arena<BlockId, BlockNode>,
	pub insns: Arena<InsnId, InsnNode>,
	pub args: Arena<ArgId, InsnArg>,
	pub ssa_vars: Arena<SsaVarId, SSAVar>,
	pub regions: Arena<RegionId, AbstractRegion>,
	pub conds: Arena<CondId, IfCondition>,
	pub compares: Arena<CompareId, Compare>,
	/// Not Java (PORTING.md §35 R3): the dominance fields of each block (`BlockDom`), by `BlockId`.
	pub block_dom: crate::core::dex::nodes::block_node::BlockDoms,
	/// The arenas most bodies never allocate in (`rare()` / `rare_mut()`); `None` until the first
	/// allocation in one of them. Layout only (PORTING.md 23 M2).
	rare: Option<Box<RareArenas>>,

	// ---- `MethodNode` fields with scope `body(MethodBody)` (OWNERSHIP.tsv) ----
	// `blocks` and `loops` name the arenas, so the Java lists `blocks` / `loops` are
	// `basic_blocks` / `loops_list`.
	/// Java `MethodNode.blocksMaxCId`.
	pub blocks_max_c_id: i32,
	/// Java `MethodNode.thisArg` (null for static methods).
	pub this_arg: OptId<ArgId>,
	/// Java `MethodNode.argsList` (null until `initArguments` assigns it).
	pub args_list: Option<JList<ArgId>>,
	/// Java `MethodNode.instructions`: indexed by offset with gaps; nulled by `unloadInsnArr`.
	pub instructions: Option<Box<[Option<InsnId>]>>,
	/// Java `MethodNode.blocks` (null between load and BlockSplitter).
	pub basic_blocks: Option<JList<BlockId>>,
	/// Java `MethodNode.enterBlock`.
	pub enter_block: OptId<BlockId>,
	/// Java `MethodNode.exitBlock`.
	pub exit_block: OptId<BlockId>,
	/// Java `MethodNode.sVars` (`emptyList()` when unloaded, never null).
	pub s_vars: JList<SsaVarId>,
	/// Java `MethodNode.region`.
	pub region: OptId<RegionId>,
	// Java `MethodNode.exceptionHandlers` / `loops` are in `RareArenas` (PORTING.md 26 B5):
	// `exception_handlers()` / `loops_list()`.
}

// PORTING.md 26 B5: 448 -> 256 B (`Store` 32 -> 16 B, `OptId`, the handler / loop lists in
// `RareArenas`).
const _: () = assert!(std::mem::size_of::<MethodBody>() <= 256);

/// Not Java (PORTING.md 26 B5): a nullable body-scope ID in 4 B (`Option<I>` takes 8). `u32::MAX`
/// is null; arena IDs never reach it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OptId<I>(u32, std::marker::PhantomData<I>);

impl<I: crate::ir::arena::ArenaId> OptId<I> {
	/// `null`.
	pub const NONE: Self = OptId(u32::MAX, std::marker::PhantomData);

	pub fn new(id: Option<I>) -> Self {
		match id {
			None => Self::NONE,
			Some(id) => {
				let i = u32::try_from(id.index()).ok().filter(|&i| i != u32::MAX).expect("OptId overflow");
				OptId(i, std::marker::PhantomData)
			}
		}
	}

	pub fn some(id: I) -> Self {
		Self::new(Some(id))
	}

	#[inline]
	pub fn get(self) -> Option<I> {
		if self.0 == u32::MAX { None } else { Some(I::from_index(self.0 as usize)) }
	}
}

/// The body arenas that most methods leave empty (no loops, no try/catch, no `InsnContainer`s),
/// boxed out of `MethodBody` so an empty set costs one null pointer (PORTING.md 23 M2).
pub struct RareArenas {
	pub insn_containers: Arena<InsnContainerId, InsnContainer>,
	pub loops: Arena<LoopId, LoopInfo>,
	pub handlers: Arena<HandlerId, ExceptionHandler>,
	pub try_blocks: Arena<TryBlockId, TryCatchBlockAttr>,
	/// Not Java (PORTING.md 25 L3): `RegisterArg`'s display-only `sVar` of a register copied in
	/// from a stored insn of another body (`ForeignSsaVar`), by arg, sorted by `ArgId` (appended
	/// by `InsnTree::copy_into` with fresh IDs). Kept out of the arg so `InsnArg` stays 48 B; read
	/// only by `RegisterArg.toString()` through `MethodBody::s_var_view`.
	pub s_var_views: Vec<(ArgId, std::sync::Arc<crate::ir::insn_tree::ForeignSsaVar>)>,
	/// Java `MethodNode.exceptionHandlers` (`emptyList()` when unloaded, never null). Here because
	/// a non-empty list holds `handlers` IDs (PORTING.md 26 B5); see `MethodBody::exception_handlers`.
	pub exception_handlers: JList<HandlerId>,
	/// Java `MethodNode.loops` (`emptyList()` when unloaded; `lockList` makes it immutable). Here
	/// because a non-empty list holds `loops` IDs (PORTING.md 26 B5); see `MethodBody::loops_list`.
	pub loops_list: JList<LoopId>,
}

impl Default for RareArenas {
	fn default() -> Self {
		RareArenas {
			insn_containers: Arena::new(),
			loops: Arena::new(),
			handlers: Arena::new(),
			try_blocks: Arena::new(),
			s_var_views: Vec::new(),
			exception_handlers: JList::empty_list(),
			loops_list: JList::empty_list(),
		}
	}
}

impl MethodBody {
	/// The rare arenas for reading. Every reader holds an ID of one of them, so they exist; a
	/// body without them has no valid ID to look up (as an index into an empty arena would).
	#[inline]
	pub fn rare(&self) -> &RareArenas {
		self.rare.as_deref().expect("MethodBody: ID into an empty rare arena")
	}

	/// The rare arenas for writing, created empty on first use.
	#[inline]
	pub fn rare_mut(&mut self) -> &mut RareArenas {
		self.rare.get_or_insert_with(Box::default)
	}

	/// Java `MethodNode.exceptionHandlers` for reading (empty without rare arenas).
	#[inline]
	pub fn exception_handlers(&self) -> &[HandlerId] {
		match self.rare.as_deref() {
			Some(r) => &r.exception_handlers,
			None => &[],
		}
	}

	/// Java `MethodNode.exceptionHandlers` for writing (`add` / `removeIf`); creates the rare arenas.
	pub fn exception_handlers_mut(&mut self) -> &mut JList<HandlerId> {
		&mut self.rare_mut().exception_handlers
	}

	/// `exceptionHandlers = list`. Without rare arenas an empty list is not stored: the field
	/// stays the unload value `emptyList()`. Every Java writer of the field replaces an empty list
	/// before adding (`addExceptionHandler`), and `removeIf` on any empty list is `false`, so the
	/// kind of an empty list is never observed (PORTING.md 26 B5).
	pub fn set_exception_handlers(&mut self, list: JList<HandlerId>) {
		if list.is_empty() && self.rare.is_none() {
			return;
		}
		self.rare_mut().exception_handlers = list;
	}

	/// Java `MethodNode.loops` for reading (empty without rare arenas).
	#[inline]
	pub fn loops_list(&self) -> &[LoopId] {
		match self.rare.as_deref() {
			Some(r) => &r.loops_list,
			None => &[],
		}
	}

	/// Java `MethodNode.loops` for writing (`add`); creates the rare arenas.
	pub fn loops_list_mut(&mut self) -> &mut JList<LoopId> {
		&mut self.rare_mut().loops_list
	}

	/// `loops = list`; an empty list without rare arenas is not stored, as in
	/// `set_exception_handlers` (`registerLoop` replaces an empty list before adding).
	pub fn set_loops_list(&mut self, list: JList<LoopId>) {
		if list.is_empty() && self.rare.is_none() {
			return;
		}
		self.rare_mut().loops_list = list;
	}

	/// `std::mem::take` of `loops` (an empty `ArrayList` is left, as `take` of the field did).
	pub fn take_loops_list(&mut self) -> JList<LoopId> {
		match self.rare.as_deref_mut() {
			Some(r) => std::mem::take(&mut r.loops_list),
			None => JList::empty_list(),
		}
	}

	/// Not Java (PORTING.md 25 L3): the `ForeignSsaVar` of `arg` (a register copied from another
	/// body's stored insn), if it has one (see `RareArenas.s_var_views`).
	pub fn s_var_view(&self, arg: ArgId) -> Option<&std::sync::Arc<crate::ir::insn_tree::ForeignSsaVar>> {
		let views = &self.rare.as_deref()?.s_var_views;
		views.binary_search_by_key(&arg, |(a, _)| *a).ok().map(|i| &views[i].1)
	}

	/// Not Java (PORTING.md 25 L1): the sweep roots of this body: the `MethodNode` body fields,
	/// and every block and rare-arena object except `LoopInfo`s (those arenas are never swept;
	/// loops are, PORTING.md 26 B3).
	pub fn trace_roots(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace;
		self.this_arg.get().trace(m);
		self.args_list.trace(m);
		self.instructions.trace(m);
		self.basic_blocks.trace(m);
		self.enter_block.get().trace(m);
		self.exit_block.get().trace(m);
		self.s_vars.trace(m);
		self.exception_handlers().trace(m);
		self.loops_list().trace(m);
		self.region.get().trace(m);
		for id in self.blocks.ids() {
			self.blocks[id].trace(m);
		}
		self.block_dom.trace(m);
		if let Some(rare) = self.rare.as_deref() {
			for id in rare.insn_containers.ids() {
				rare.insn_containers[id].trace(m);
			}
			for id in rare.handlers.ids() {
				rare.handlers[id].trace(m);
			}
			for id in rare.try_blocks.ids() {
				rare.try_blocks[id].trace(m);
			}
		}
	}

	/// Not Java (PORTING.md 26 B3): trace every live object of this body (a retired body, which is
	/// never swept: all of its objects are roots).
	fn trace_all(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace;
		fn all<I: crate::ir::arena::ArenaId, T: Trace>(a: &Arena<I, T>, m: &mut crate::ir::sweep::Marker) {
			for id in a.ids() {
				if let Some(x) = a.try_get(id) {
					x.trace(m);
				}
			}
		}
		// `trace_roots` covers the blocks and the never-swept rare arenas.
		self.trace_roots(m);
		all(&self.insns, m);
		all(&self.args, m);
		all(&self.ssa_vars, m);
		all(&self.regions, m);
		all(&self.conds, m);
		all(&self.compares, m);
		if let Some(rare) = self.rare.as_deref() {
			all(&rare.loops, m);
		}
	}

	/// Not Java (PORTING.md 23 M1): `Arena::shrink_exact` on every arena of this body.
	pub fn shrink_arenas(&mut self) {
		self.blocks.shrink_exact();
		self.block_dom.shrink_exact();
		self.insns.shrink_exact();
		self.args.shrink_exact();
		self.ssa_vars.shrink_exact();
		self.regions.shrink_exact();
		self.conds.shrink_exact();
		self.compares.shrink_exact();
		if let Some(rare) = self.rare.as_deref_mut() {
			rare.insn_containers.shrink_exact();
			rare.loops.shrink_exact();
			rare.handlers.shrink_exact();
			rare.try_blocks.shrink_exact();
			rare.s_var_views.shrink_to_fit();
		}
	}

	/// A fresh body holding Java's `MethodNode.unload()` values for the body fields
	/// (`thisArg`/`argsList`/`instructions`/`blocks`/`enterBlock`/`exitBlock`/`region` null,
	/// `sVars`/`exceptionHandlers`/`loops` `Collections.emptyList()`, `blocksMaxCId` 0) and
	/// empty arenas.
	pub fn new(epoch: Epoch) -> Self {
		MethodBody {
			epoch,
			blocks: Arena::new(),
			insns: Arena::new(),
			args: Arena::new(),
			ssa_vars: Arena::new(),
			regions: Arena::new(),
			conds: Arena::new(),
			compares: Arena::new(),
			block_dom: Default::default(),
			rare: None,
			this_arg: OptId::NONE,
			args_list: None,
			instructions: None,
			basic_blocks: None,
			blocks_max_c_id: 0,
			enter_block: OptId::NONE,
			exit_block: OptId::NONE,
			s_vars: JList::empty_list(),
			region: OptId::NONE,
		}
	}
}

/// PORTING.md 25 L1: `JADX_SWEEP_AUDIT=1` makes `Unit::sweep` mark unreachable objects dead
/// without freeing them (a read of one still panics with "swept object") and report every
/// abandoned sweep on stderr. Read once.
fn sweep_audit() -> bool {
	static AUDIT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
	*AUDIT.get_or_init(|| std::env::var_os("JADX_SWEEP_AUDIT").is_some_and(|v| v == "1"))
}

/// Missing body: NullPointerException (kept out of line so `body_of` inlines small).
#[cold]
#[inline(never)]
fn body_not_loaded() -> ! {
	jthrow!(NULL_POINTER_EXCEPTION, "method body not loaded")
}

/// `cx`: first parameter of every ported method that touches a unit or a method body.
/// Methods of root-scope classes that touch only root data take `root: &RootNode` / `&mut RootNode`.
pub struct Ctx<'a> {
	pub root: &'a mut RootNode,
	pub unit: &'a mut Unit,
	/// The method whose body is being processed (Java `mth` parameter of passes).
	pub mth: Option<MethodId>,
	/// The unit that was current when this unit was re-entered through `with_unit`. That unit is
	/// parked back in `RootNode` while the re-entered unit runs (as is every unit further up the
	/// stack), so it is reachable through `with_unit` / `with_outer_unit` at any depth.
	outer_unit: Option<jadx_java::jarc::JArc<OuterUnit>>,
	/// Read-only view override of `mth` for `body()` (see `with_body_view`); with an epoch, the view
	/// reads that version of the body (see `with_body_at_view`); or a body owned by no unit (see
	/// `with_detached_body_view`).
	view_mth: Cell<Option<BodyView>>,
}

/// What `Ctx::body()` reads while a view is active.
#[derive(Clone, Copy)]
enum BodyView {
	/// `with_body_view` (epoch `None`) / `with_body_at_view` (epoch `Some`).
	Mth(MethodId, Option<Epoch>),
	/// `with_detached_body_view`: a body borrowed for the duration of the call.
	Detached(DetachedBody),
}

/// Pointer to the body of an active `with_detached_body_view`. Set and cleared on one thread
/// around a call whose closure cannot keep a borrow of `Ctx` (higher-ranked lifetime), so the
/// pointee outlives every `body()` reference made through it.
#[derive(Clone, Copy)]
struct DetachedBody(std::ptr::NonNull<MethodBody>);

// SAFETY: see `DetachedBody` and `Ctx::with_detached_body_view`; the pointer is never read on another thread (it is only set inside
// `with_detached_body_view`, which restores the previous view before it returns or unwinds).
unsafe impl Send for DetachedBody {}

/// Puts the previous view back when a `with_*_view` call returns or unwinds.
struct RestoreView<'c>(&'c Cell<Option<BodyView>>, Option<BodyView>);

impl Drop for RestoreView<'_> {
	fn drop(&mut self) {
		self.0.set(self.1);
	}
}

impl<'a> Ctx<'a> {
	/// A context over `unit` (checked out of `root`) for the method `mth`.
	pub fn new(root: &'a mut RootNode, unit: &'a mut Unit, mth: Option<MethodId>) -> Ctx<'a> {
		Ctx { root, unit, mth, outer_unit: None, view_mth: Cell::new(None) }
	}

	/// Body of `self.mth` (or of the method of an active `with_body_view`). Missing body →
	/// NullPointerException (Java would NPE on unloaded data).
	#[inline]
	pub fn body(&self) -> &MethodBody {
		// Hot path inlined into the arena accessors (PORTING.md 24g C2); views, the NPE and the
		// other cases of `body_of` are cold.
		if self.view_mth.get().is_none() {
			if let Some(mth) = self.mth {
				if let Some(b) = self.unit.loaded_body(self.root, mth) {
					return b;
				}
			}
		}
		self.body_slow()
	}

	#[cold]
	#[inline(never)]
	fn body_slow(&self) -> &MethodBody {
		match (self.view_mth.get(), self.mth) {
			(None, Some(mth)) => self.body_of(mth),
			_ => self.body_view_or_npe(),
		}
	}

	#[cold]
	#[inline(never)]
	fn body_view_or_npe(&self) -> &MethodBody {
		match self.view_mth.get() {
			Some(BodyView::Mth(mth, Some(epoch))) => self.body_at(mth, epoch),
			Some(BodyView::Mth(mth, None)) => self.body_of(mth),
			// SAFETY: see `DetachedBody`.
			Some(BodyView::Detached(body)) => unsafe { body.0.as_ref() },
			None => self.body_of(self.mth.expect("NPE: no current method")),
		}
	}

	/// Mark the current body of `mth` as referenced from outside it (Java: an object reference that
	/// keeps the body's objects alive) and return its epoch for the `BodyRef`.
	pub fn pin_body(&mut self, mth: MethodId) -> Epoch {
		let epoch = self.body_of(mth).epoch;
		// `body_of` succeeded, so `mth` has a slot in this unit.
		let slot = self.unit.slot_of(self.root, mth).expect("body slot");
		let p: &mut BodyPins = self.unit.bodies[slot as usize].pins.get_or_insert_with(Default::default);
		match p.pinned.iter_mut().find(|(e, _)| *e == epoch) {
			Some(n) => n.1 += 1,
			None => p.pinned.push((epoch, 1)),
		}
		epoch
	}

	/// A holder that pinned `(mth, epoch)` (`pin_body`) no longer references it. When no holder is
	/// left, the pin and the retired body it kept (if any) are dropped.
	pub fn unpin_body(&mut self, mth: MethodId, epoch: Epoch) {
		if let Some(p) = self.unit.pins_mut(&*self.root, mth) {
			if let Some(i) = p.pinned.iter().position(|&(e, _)| e == epoch) {
				p.pinned[i].1 -= 1;
				if p.pinned[i].1 == 0 {
					p.pinned.swap_remove(i);
					p.take_retired(epoch);
				}
			}
		}
	}

	/// The body of `mth` at `epoch`: the current body, or the pinned body it replaced.
	///
	/// PORTING.md 27: a dropped current body is a non-matching one (the raw probe, no panic): a
	/// pinned copy is read from `retired`. Without one (an unpinned `BodyRef` into the dropped body,
	/// which Java still serves) this panics "dropped body" (`java_try` re-raises it), never the
	/// catchable "stale body reference". An audit-marked body's unpinned read is recorded
	/// (`Unit::epoch_read`).
	pub fn body_at(&self, mth: MethodId, epoch: Epoch) -> &MethodBody {
		if let Some(slot) = self.unit.slot_of(self.root, mth) {
			let e = &self.unit.bodies[slot as usize];
			if let Some(b) = e.live() {
				if b.epoch == epoch {
					if e.mark.get() != 0 {
						Unit::epoch_read(self.root, mth, e, epoch);
					}
					return b;
				}
			}
			if let Some(b) = e.pins.as_deref().and_then(|p| p.retired(epoch)) {
				return b;
			}
			if e.mark.get() & crate::ir::body_drop::DROPPED != 0 {
				crate::ir::body_drop::dropped_read(self.root, mth);
			}
		}
		panic!("stale body reference: {:?} {:?} was not pinned", mth, epoch)
	}

	/// Run `f` with `mth` as the current method, its body being the version at `epoch` (the current
	/// body, or the pinned body it replaced, swapped in for the duration of `f` and restored after,
	/// even when `f` throws).
	///
	/// PORTING.md 27: a dropped current body is a non-matching one (raw probe, no panic); the slot's
	/// mark (`DROPPED`, or an audit mark) is cleared while `f` reads the body at `epoch` and put
	/// back after it, so `f` sees exactly what it sees without the drop.
	pub fn with_body_at<R>(&mut self, mth: MethodId, epoch: Epoch, f: impl FnOnce(&mut Ctx<'_>) -> R) -> R {
		let current = matches!(self.unit.raw_body(self.root, mth), Some(b) if b.epoch == epoch);
		if current {
			let mark: u8 = match self.unit.slot_of(self.root, mth) {
				Some(slot) => {
					let e = &mut self.unit.bodies[slot as usize];
					if e.mark.get() != 0 {
						Unit::epoch_read(&*self.root, mth, e, epoch);
					}
					e.take_mark()
				}
				None => 0,
			};
			if mark == 0 {
				return f(&mut self.for_mth(mth));
			}
			let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut self.for_mth(mth))));
			self.restore_mark(mth, mark);
			return match r {
				Ok(v) => v,
				Err(payload) => std::panic::resume_unwind(payload),
			};
		}
		let old: Box<MethodBody> = match self.unit.pins_mut(&*self.root, mth).and_then(|p| p.take_retired(epoch)) {
			Some(b) => b,
			// PORTING.md 27: see `body_at`.
			None if self.unit.is_dropped(&*self.root, mth) => crate::ir::body_drop::dropped_read(&*self.root, mth),
			None => panic!("stale body reference: {:?} {:?} was not pinned", mth, epoch),
		};
		// `take_retired` succeeded, so `mth` has a slot here.
		let mark: u8 = self.unit.bodies[self.unit.slot_of(self.root, mth).expect("body slot") as usize].mark.get();
		// Swapped inside `mth`'s slot (appended if this unit has none, as Java-map `put` would).
		let cur: Option<Box<MethodBody>> = self.unit.put_body(&mut self.root.arenas.method_body_slot, mth, Some(old));
		let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut self.for_mth(mth))));
		if let Some(old) = self.unit.put_body(&mut self.root.arenas.method_body_slot, mth, cur) {
			// `mth` has a slot here (`put_body` above appended one if needed).
			let root: &RootNode = &*self.root;
			let slot = self.unit.slot_of(root, mth).expect("body slot");
			self.unit.bodies[slot as usize].pins.get_or_insert_with(Default::default).put_retired(epoch, old);
		}
		self.restore_mark(mth, mark);
		match r {
			Ok(v) => v,
			Err(payload) => std::panic::resume_unwind(payload),
		}
	}

	/// `with_body_at`: put the slot's drop mark back (`put_body` / `take_mark` reset it).
	fn restore_mark(&mut self, mth: MethodId, mark: u8) {
		if mark != 0 {
			let slot = self.unit.slot_of(self.root, mth).expect("body slot");
			self.unit.bodies[slot as usize].set_mark(mark);
		}
	}

	/// `with_body_view` for the version of `mth`'s body at `epoch` (see `body_at`).
	pub fn with_body_at_view<R>(&self, mth: MethodId, epoch: Epoch, f: impl FnOnce(&Ctx<'a>) -> R) -> R {
		let prev = self.view_mth.replace(Some(BodyView::Mth(mth, Some(epoch))));
		let _restore = RestoreView(&self.view_mth, prev);
		f(self)
	}

	/// Read-only view of a body that belongs to no unit (`InsnTree::to_jstring`: a stored insn
	/// laid out in a scratch body so the ordinary `&Ctx` readers render it, as Java's `toString`
	/// renders the stored object). Inside `f`, `body()` reads `body`; `cx.mth` still names the
	/// current method, so `f` must only read through `body()`.
	///
	/// # Safety
	/// `f` must not let a reference returned by `body()` outlive the call. Through its own
	/// argument it cannot (the closure's lifetime is higher-ranked); the caller must also not call
	/// `body()` on this `Ctx` through a reference captured from outside and return or store the
	/// result.
	pub unsafe fn with_detached_body_view<R>(&self, body: &MethodBody, f: impl FnOnce(&Ctx<'a>) -> R) -> R {
		let view = BodyView::Detached(DetachedBody(std::ptr::NonNull::from(body)));
		let prev = self.view_mth.replace(Some(view));
		let _restore = RestoreView(&self.view_mth, prev);
		f(self)
	}

	#[inline]
	pub fn body_mut(&mut self) -> &mut MethodBody {
		let m = self.mth.expect("NPE: no current method");
		self.body_of_mut(m)
	}

	#[inline]
	pub fn body_of(&self, mth: MethodId) -> &MethodBody {
		match self.unit.body(self.root, mth) {
			Some(b) => b,
			None => body_not_loaded(),
		}
	}

	#[inline]
	pub fn body_of_mut(&mut self, mth: MethodId) -> &mut MethodBody {
		match self.unit.body_mut(&*self.root, mth) {
			Some(b) => b,
			None => body_not_loaded(),
		}
	}

	/// Reborrow for another method of the same unit (e.g. lambda / synthetic method of this class).
	pub fn for_mth(&mut self, mth: MethodId) -> Ctx<'_> {
		self.reborrow_with_mth(Some(mth))
	}

	/// Reborrow of this context (same unit, same outer unit) with `mth` as the current method.
	pub fn reborrow_with_mth(&mut self, mth: Option<MethodId>) -> Ctx<'_> {
		Ctx {
			root: &mut *self.root,
			unit: &mut *self.unit,
			mth,
			outer_unit: self.outer_unit.clone(),
			view_mth: Cell::new(None),
		}
	}

	/// Read-only view of another method body of the same unit: inside `f`, `body()` (and so every
	/// `&Ctx` reader such as `InsnNode::to_jstring`) reads `mth`'s body. Used where Java renders an
	/// object of another method through `toString()` and only a `&Ctx` is at hand. `cx.mth` itself
	/// still names the current method, so `f` must only read through `body()`.
	pub fn with_body_view<R>(&self, mth: MethodId, f: impl FnOnce(&Ctx<'a>) -> R) -> R {
		let prev = self.view_mth.replace(Some(BodyView::Mth(mth, None)));
		let _restore = RestoreView(&self.view_mth, prev);
		f(self)
	}

	/// Run `f` with another unit checked out (Java re-entry: `forceProcess`, `ensureProcessed`).
	///
	/// JAVA: `synchronized (cls.getClassInfo())` is re-entrant and releases the monitor when the
	/// block exits by an exception. So:
	/// - re-entering the current unit runs `f` on it directly;
	/// - otherwise the current unit is parked back in `RootNode` while `f` runs (every unit up the
	///   stack is then reachable through `take_unit` at any depth, e.g. A -> B -> A or A -> B -> C
	///   reading A), and the requested unit is checked out;
	/// - both units are restored even when `f` throws; the throw then continues unwinding.
	pub fn with_unit<R>(&mut self, unit: UnitId, f: impl FnOnce(&mut Ctx<'_>) -> R) -> R {
		if unit == self.unit.id {
			// JAVA: monitor re-entered by the thread that already holds it.
			return f(&mut self.reborrow_with_mth(None));
		}
		let cur_id: UnitId = self.unit.id;
		let cur_top: ClassId = self.unit.top;
		let outer = jadx_java::jarc::JArc::new(OuterUnit {
			id: cur_id,
			parent: self.outer_unit.clone(),
		});
		let cur: Unit = std::mem::replace(&mut *self.unit, Unit::new(cur_id, cur_top));
		self.root.put_unit(cur);
		let root: &mut RootNode = &mut *self.root;
		let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
			let mut other: Unit = root.take_unit(unit);
			let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
				f(&mut Ctx {
					root: &mut *root,
					unit: &mut other,
					mth: None,
					outer_unit: Some(outer),
					view_mth: Cell::new(None),
				})
			}));
			root.put_unit(other);
			match r {
				Ok(v) => v,
				Err(payload) => std::panic::resume_unwind(payload),
			}
		}));
		*self.unit = self.root.take_unit(cur_id);
		match r {
			Ok(v) => v,
			Err(payload) => std::panic::resume_unwind(payload),
		}
	}

	/// Inside `with_unit`: run `f` on the unit that was current before the re-entry (it is parked
	/// in `RootNode`, so this is `with_unit` on it). `None` when this context was not entered
	/// through `with_unit`.
	pub fn with_outer_unit<R>(&mut self, f: impl FnOnce(&mut Ctx<'_>) -> R) -> Option<R> {
		let outer: UnitId = self.outer_unit.as_ref()?.id;
		Some(self.with_unit(outer, f))
	}

	/// The unit that was current before `with_unit` re-entered this one, if any (it is parked in
	/// `RootNode` under its id; read it there with `RootNode::peek_unit`).
	pub fn outer_unit(&self) -> Option<&OuterUnit> {
		self.outer_unit.as_deref()
	}

	/// Run `f` with `unit` as the current unit if it is on this context's re-entry stack (the
	/// current unit or any unit parked by an enclosing `with_unit`); `None` otherwise. Parked units
	/// live in `RootNode`, so this is `with_unit` on it (same restore-on-throw behavior).
	pub fn with_chain_unit<R>(&mut self, unit: UnitId, f: impl FnOnce(&mut Ctx<'_>) -> R) -> Option<R> {
		let mut in_chain = unit == self.unit.id;
		let mut o: Option<&OuterUnit> = self.outer_unit.as_deref();
		while !in_chain {
			match o {
				Some(u) => {
					in_chain = u.id == unit;
					o = u.parent.as_deref();
				}
				None => break,
			}
		}
		if !in_chain {
			return None;
		}
		Some(self.with_unit(unit, f))
	}
}

/// Not a Java type: what `Ctx::outer_unit` reports about the unit parked by `Ctx::with_unit`.
pub struct OuterUnit {
	pub id: UnitId,
	/// The unit parked before this one (next entry further up the re-entry stack), if any.
	parent: Option<jadx_java::jarc::JArc<OuterUnit>>,
}

impl OuterUnit {
	/// The unit parked before this one on the re-entry stack, if any.
	pub fn parent(&self) -> Option<&OuterUnit> {
		self.parent.as_deref()
	}
}

#[cfg(test)]
mod tests {
	use super::{BodySlot, JavaToStringNoCx, MethodBody, Unit};
	use crate::ir::{ClassId, Epoch, IdVec, MethodId, UnitId};
	use crate::java::{JStr, JavaBoxed};

	fn has(u: &Unit, col: &IdVec<MethodId, BodySlot>, m: MethodId) -> bool {
		u.find_slot(col, m).is_some()
	}

	fn epoch_of(u: &Unit, col: &IdVec<MethodId, BodySlot>, m: MethodId) -> Option<u32> {
		u.find_slot(col, m).and_then(|s| u.bodies[s as usize].body.as_ref().map(|b| b.epoch.0))
	}

	/// PORTING.md 21a "Method bodies": a class's bodies are loaded in unit A, the class is then
	/// re-linked (`link_units`) into unit B and reloaded there. Both units keep their entry (Java
	/// map `containsKey` in each), each answers with its own body, and the placeholder `Unit` that
	/// `with_unit` parks with A's id has none.
	#[test]
	fn body_slots_multi_unit() {
		let mut col: IdVec<MethodId, BodySlot> = IdVec::new();
		let (m1, m2, other) = (MethodId(5), MethodId(9), MethodId(2));
		let mut a = Unit::new(UnitId(0), ClassId(0));
		let mut b = Unit::new(UnitId(1), ClassId(1));
		// load in A
		assert!(a.put_body(&mut col, m1, Some(Box::new(MethodBody::new(Epoch(0))))).is_none());
		assert!(a.put_body(&mut col, m2, Some(Box::new(MethodBody::new(Epoch(0))))).is_none());
		assert!(b.put_body(&mut col, other, None).is_none());
		assert!(has(&a, &col, m1) && has(&a, &col, m2) && !has(&a, &col, other));
		assert!(!has(&b, &col, m1) && has(&b, &col, other) && epoch_of(&b, &col, other).is_none());
		// unload in A: the key stays (value None)
		assert_eq!(a.put_body(&mut col, m1, None).map(|b| b.epoch.0), Some(0));
		assert!(has(&a, &col, m1) && epoch_of(&a, &col, m1).is_none());
		// re-linked into B, reloaded there: a second entry; A keeps its own
		assert!(b.put_body(&mut col, m1, Some(Box::new(MethodBody::new(Epoch(1))))).is_none());
		assert!(has(&b, &col, m1) && epoch_of(&b, &col, m1) == Some(1));
		assert!(has(&a, &col, m1) && epoch_of(&a, &col, m1).is_none());
		// a write through A replaces A's slot, not B's
		assert!(a.put_body(&mut col, m1, Some(Box::new(MethodBody::new(Epoch(7))))).is_none());
		assert_eq!(epoch_of(&a, &col, m1), Some(7));
		assert_eq!(epoch_of(&b, &col, m1), Some(1));
		assert_eq!(epoch_of(&a, &col, m2), Some(0));
		assert!(!has(&b, &col, m2));
		// the with_unit placeholder: same id as A, no slots
		let placeholder = Unit::new(UnitId(0), ClassId(0));
		assert!(!has(&placeholder, &col, m1) && !has(&placeholder, &col, m2));
		// a method past the column's end, and the key list
		assert!(!has(&a, &col, MethodId(1000)));
		let mut keys: Vec<MethodId> = a.body_keys().collect();
		keys.sort();
		assert_eq!(keys, vec![m1, m2]);
	}

	/// Two `Unit` values with the same id (a test's standalone unit next to a root-allocated one):
	/// each answers for its own entries, whichever wrote the column last.
	#[test]
	fn body_slots_same_id() {
		let mut col: IdVec<MethodId, BodySlot> = IdVec::new();
		let (m, n) = (MethodId(3), MethodId(4));
		let mut x = Unit::new(UnitId(0), ClassId(0));
		let mut y = Unit::new(UnitId(0), ClassId(1));
		x.put_body(&mut col, m, Some(Box::new(MethodBody::new(Epoch(1)))));
		y.put_body(&mut col, n, None);
		assert!(y.put_body(&mut col, m, Some(Box::new(MethodBody::new(Epoch(2))))).is_none());
		assert_eq!(epoch_of(&x, &col, m), Some(1));
		assert_eq!(epoch_of(&y, &col, m), Some(2));
		assert!(!has(&x, &col, n) && has(&y, &col, n));
		// a write through x replaces x's slot (no duplicate) and leaves y's entry visible
		assert_eq!(x.put_body(&mut col, m, None).map(|b| b.epoch.0), Some(1));
		assert_eq!(x.bodies.len(), 1);
		assert_eq!(epoch_of(&y, &col, m), Some(2));
		assert!(has(&x, &col, m) && epoch_of(&x, &col, m).is_none());
	}

	/// Pins and retired bodies (`Ctx::pin_body` / `unpin_body` / `body_at` / `with_body_at`, and
	/// `Unit::replace_body` as `MethodNode.unload` / `load` call it).
	#[test]
	fn body_pins_retire_and_drop() {
		use super::Ctx;
		use crate::api::jadx_args::JadxArgs;
		use crate::core::dex::nodes::root_node::RootNode;
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let (m, q) = (MethodId(0), MethodId(1));
		let mut unit = Unit::new(UnitId(0), ClassId(0));
		unit.put_body(&mut root.arenas.method_body_slot, m, Some(Box::new(MethodBody::new(Epoch(0)))));
		unit.put_body(&mut root.arenas.method_body_slot, q, Some(Box::new(MethodBody::new(Epoch(0)))));
		let mut cx = Ctx::new(&mut root, &mut unit, Some(m));
		let retired = |cx: &Ctx<'_>, e: u32| cx.unit.pins(cx.root, m).and_then(|p| p.retired(Epoch(e))).is_some();
		// two holders pin epoch 0
		assert_eq!(cx.pin_body(m), Epoch(0));
		assert_eq!(cx.pin_body(m), Epoch(0));
		// unload: the pinned body is retired; reload as epoch 1
		cx.unit.replace_body(&mut cx.root.arenas.method_body_slot, m, None);
		assert!(retired(&cx, 0));
		cx.unit.replace_body(&mut cx.root.arenas.method_body_slot, m, Some(Box::new(MethodBody::new(Epoch(1)))));
		// an unpinned body is not retired
		cx.unit.replace_body(&mut cx.root.arenas.method_body_slot, q, None);
		assert!(cx.unit.pins(cx.root, q).is_none());
		assert_eq!(cx.body_at(m, Epoch(0)).epoch, Epoch(0));
		assert_eq!(cx.body_at(m, Epoch(1)).epoch, Epoch(1));
		// with_body_at on the current epoch
		assert_eq!(cx.with_body_at(m, Epoch(1), |c| c.body().epoch.0), 1);
		// with_body_at on the retired epoch: swapped in, then restored
		assert_eq!(cx.with_body_at(m, Epoch(0), |c| c.body().epoch.0), 0);
		assert_eq!(cx.body_of(m).epoch, Epoch(1));
		assert!(retired(&cx, 0));
		// a panicking closure still restores both bodies
		let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
			cx.with_body_at(m, Epoch(0), |c| {
				assert_eq!(c.body().epoch, Epoch(0));
				panic!("in closure");
			})
		}));
		assert!(r.is_err());
		assert_eq!(cx.body_of(m).epoch, Epoch(1));
		assert_eq!(cx.body_at(m, Epoch(0)).epoch, Epoch(0));
		assert_eq!(cx.unit.bodies.len(), 2);
		// one holder lets go: still retired; the last one: dropped
		cx.unpin_body(m, Epoch(0));
		assert!(retired(&cx, 0));
		cx.unpin_body(m, Epoch(0));
		assert!(!retired(&cx, 0));
		let p = cx.unit.pins(cx.root, m).expect("pins");
		assert!(p.pinned.is_empty() && p.retired.is_empty());
		// unpinning an unknown pin is a no-op
		cx.unpin_body(m, Epoch(0));
		cx.unpin_body(q, Epoch(0));
		let stale = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
			cx.body_at(m, Epoch(0)).epoch
		}));
		assert!(stale.is_err());
	}

	/// Expected strings from JDK 25: `String.valueOf(x)` for each Java type.
	#[test]
	fn java_value_of_primitives() {
		assert_eq!(i64::MIN.java_to_string_no_cx(), JStr::from("-9223372036854775808"));
		assert_eq!((-128i8).java_to_string_no_cx(), JStr::from("-128"));
		assert_eq!(i16::MAX.java_to_string_no_cx(), JStr::from("32767"));
		assert_eq!(0i32.java_to_string_no_cx(), JStr::from("0"));
		assert_eq!(true.java_to_string_no_cx(), JStr::from("true"));
		assert_eq!(0x41u16.java_to_string_no_cx(), JStr::from("A"));
		assert_eq!(0xD800u16.java_to_string_no_cx(), JStr::from_utf16(&[0xD800]));
		assert_eq!(1.0f32.java_to_string_no_cx(), JStr::from("1.0"));
		assert_eq!(1.0e10f64.java_to_string_no_cx(), JStr::from("1.0E10"));
		assert_eq!(JavaBoxed::Integer(-5).java_to_string_no_cx(), JStr::from("-5"));
		assert_eq!(JStr::from("s").java_to_string_no_cx(), JStr::from("s"));
	}
}
