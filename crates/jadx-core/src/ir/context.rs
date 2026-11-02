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
use crate::ir::{
	ArgId, BlockId, CompareId, CondId, HandlerId, InsnContainerId, InsnId, LoopId, RegionId, SsaVarId, TryBlockId,
	Arena, ClassId, ClassInfoId, ClspClassId, ClspMethodId, CodeVarId, Epoch, FieldId, FieldInfoId, MethodId, MethodInfoId,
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
	pub classes: Arena<ClassId, ClassNode>,
	pub methods: Arena<MethodId, MethodNode>,
	pub fields: Arena<FieldId, FieldNode>,
	pub packages: Arena<PackageId, PackageNode>,
	pub class_infos: Arena<ClassInfoId, ClassInfo>,
	pub method_infos: Arena<MethodInfoId, MethodInfo>,
	pub field_infos: Arena<FieldInfoId, FieldInfo>,
	pub clsp_classes: Arena<ClspClassId, ClspClass>,
	pub clsp_methods: Arena<ClspMethodId, ClspMethod>,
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
}

/// Decompilation unit: a top-level class with its inner/anonymous/lambda classes.
pub struct Unit {
	pub id: UnitId,
	pub top: ClassId,
	/// `None` while unloaded (`MethodNode.unload`); `Some` after `load`.
	pub bodies: crate::java::util::LinkedHashMap<MethodId, Option<Box<MethodBody>>>,
	pub code_vars: Arena<CodeVarId, CodeVar>,
	/// Bodies still referenced from outside after their method was unloaded or reloaded.
	pub retired: RetiredBodies,
}

/// Not a Java type. In Java, an object of a method body that a node outside that body still
/// references (e.g. the `InsnArg` held by a pinned `FieldReplaceAttr`) stays alive and usable after
/// `MethodNode.unload()` / reload. Here unload drops the body, so the holder pins the body when it
/// takes the reference (`Ctx::pin_body`). When a pinned body is replaced, it moves to `bodies`
/// under `(method, epoch)` and stays readable through `Ctx::body_at` / `Ctx::with_body_at`.
/// Pins are counted per holder; when the last holder lets go (`Ctx::unpin_body`, Java: the object
/// becomes unreachable and is collected) the pin and its retired body are dropped.
#[derive(Default)]
pub struct RetiredBodies {
	pinned: std::collections::HashMap<(MethodId, Epoch), usize>,
	bodies: std::collections::HashMap<(MethodId, Epoch), Box<MethodBody>>,
}

impl RetiredBodies {
	/// Called with the body that `MethodNode.unload` / `load` replaces: keep it if pinned.
	pub fn retire(&mut self, mth: MethodId, body: Option<Box<MethodBody>>) {
		if let Some(body) = body {
			if self.pinned.contains_key(&(mth, body.epoch)) {
				self.bodies.insert((mth, body.epoch), body);
			}
		}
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
	pub insn_containers: Arena<InsnContainerId, InsnContainer>,
	pub loops: Arena<LoopId, LoopInfo>,
	pub handlers: Arena<HandlerId, ExceptionHandler>,
	pub try_blocks: Arena<TryBlockId, TryCatchBlockAttr>,
	pub conds: Arena<CondId, IfCondition>,
	pub compares: Arena<CompareId, Compare>,

	// ---- `MethodNode` fields with scope `body(MethodBody)` (OWNERSHIP.tsv) ----
	// `blocks` and `loops` name the arenas, so the Java lists `blocks` / `loops` are
	// `basic_blocks` / `loops_list`.
	/// Java `MethodNode.thisArg` (null for static methods).
	pub this_arg: Option<ArgId>,
	/// Java `MethodNode.argsList` (null until `initArguments` assigns it).
	pub args_list: Option<JList<ArgId>>,
	/// Java `MethodNode.instructions`: indexed by offset with gaps; nulled by `unloadInsnArr`.
	pub instructions: Option<Box<[Option<InsnId>]>>,
	/// Java `MethodNode.blocks` (null between load and BlockSplitter).
	pub basic_blocks: Option<JList<BlockId>>,
	/// Java `MethodNode.blocksMaxCId`.
	pub blocks_max_c_id: i32,
	/// Java `MethodNode.enterBlock`.
	pub enter_block: Option<BlockId>,
	/// Java `MethodNode.exitBlock`.
	pub exit_block: Option<BlockId>,
	/// Java `MethodNode.sVars` (`emptyList()` when unloaded, never null).
	pub s_vars: JList<SsaVarId>,
	/// Java `MethodNode.exceptionHandlers` (`emptyList()` when unloaded, never null).
	pub exception_handlers: JList<HandlerId>,
	/// Java `MethodNode.loops` (`emptyList()` when unloaded; `lockList` makes it immutable).
	pub loops_list: JList<LoopId>,
	/// Java `MethodNode.region`.
	pub region: Option<RegionId>,
}

impl MethodBody {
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
			insn_containers: Arena::new(),
			loops: Arena::new(),
			handlers: Arena::new(),
			try_blocks: Arena::new(),
			conds: Arena::new(),
			compares: Arena::new(),
			this_arg: None,
			args_list: None,
			instructions: None,
			basic_blocks: None,
			blocks_max_c_id: 0,
			enter_block: None,
			exit_block: None,
			s_vars: JList::empty_list(),
			exception_handlers: JList::empty_list(),
			loops_list: JList::empty_list(),
			region: None,
		}
	}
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
	outer_unit: Option<std::sync::Arc<OuterUnit>>,
	/// Read-only view override of `mth` for `body()` (see `with_body_view`); with an epoch, the view
	/// reads that version of the body (see `with_body_at_view`).
	view_mth: Cell<Option<(MethodId, Option<Epoch>)>>,
}

impl<'a> Ctx<'a> {
	/// A context over `unit` (checked out of `root`) for the method `mth`.
	pub fn new(root: &'a mut RootNode, unit: &'a mut Unit, mth: Option<MethodId>) -> Ctx<'a> {
		Ctx { root, unit, mth, outer_unit: None, view_mth: Cell::new(None) }
	}

	/// Body of `self.mth` (or of the method of an active `with_body_view`). Missing body →
	/// NullPointerException (Java would NPE on unloaded data).
	pub fn body(&self) -> &MethodBody {
		match self.view_mth.get() {
			Some((mth, Some(epoch))) => self.body_at(mth, epoch),
			Some((mth, None)) => self.body_of(mth),
			None => self.body_of(self.mth.expect("NPE: no current method")),
		}
	}

	/// Mark the current body of `mth` as referenced from outside it (Java: an object reference that
	/// keeps the body's objects alive) and return its epoch for the `BodyRef`.
	pub fn pin_body(&mut self, mth: MethodId) -> Epoch {
		let epoch = self.body_of(mth).epoch;
		*self.unit.retired.pinned.entry((mth, epoch)).or_insert(0) += 1;
		epoch
	}

	/// A holder that pinned `(mth, epoch)` (`pin_body`) no longer references it. When no holder is
	/// left, the pin and the retired body it kept (if any) are dropped.
	pub fn unpin_body(&mut self, mth: MethodId, epoch: Epoch) {
		let key = (mth, epoch);
		if let Some(n) = self.unit.retired.pinned.get_mut(&key) {
			*n -= 1;
			if *n == 0 {
				self.unit.retired.pinned.remove(&key);
				self.unit.retired.bodies.remove(&key);
			}
		}
	}

	/// The body of `mth` at `epoch`: the current body, or the pinned body it replaced.
	pub fn body_at(&self, mth: MethodId, epoch: Epoch) -> &MethodBody {
		if let Some(Some(b)) = self.unit.bodies.get(&mth) {
			if b.epoch == epoch {
				return b;
			}
		}
		match self.unit.retired.bodies.get(&(mth, epoch)) {
			Some(b) => b,
			None => panic!("stale body reference: {:?} {:?} was not pinned", mth, epoch),
		}
	}

	/// Run `f` with `mth` as the current method, its body being the version at `epoch` (the current
	/// body, or the pinned body it replaced, swapped in for the duration of `f` and restored after,
	/// even when `f` throws).
	pub fn with_body_at<R>(&mut self, mth: MethodId, epoch: Epoch, f: impl FnOnce(&mut Ctx<'_>) -> R) -> R {
		let current = matches!(self.unit.bodies.get(&mth), Some(Some(b)) if b.epoch == epoch);
		if current {
			return f(&mut self.for_mth(mth));
		}
		let old: Box<MethodBody> = match self.unit.retired.bodies.remove(&(mth, epoch)) {
			Some(b) => b,
			None => panic!("stale body reference: {:?} {:?} was not pinned", mth, epoch),
		};
		let cur: Option<Box<MethodBody>> = self.unit.bodies.insert(mth, Some(old)).flatten();
		let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut self.for_mth(mth))));
		if let Some(Some(old)) = self.unit.bodies.insert(mth, cur) {
			self.unit.retired.bodies.insert((mth, epoch), old);
		}
		match r {
			Ok(v) => v,
			Err(payload) => std::panic::resume_unwind(payload),
		}
	}

	/// `with_body_view` for the version of `mth`'s body at `epoch` (see `body_at`).
	pub fn with_body_at_view<R>(&self, mth: MethodId, epoch: Epoch, f: impl FnOnce(&Ctx<'a>) -> R) -> R {
		struct Restore<'c>(&'c Cell<Option<(MethodId, Option<Epoch>)>>, Option<(MethodId, Option<Epoch>)>);
		impl Drop for Restore<'_> {
			fn drop(&mut self) {
				self.0.set(self.1);
			}
		}
		let prev = self.view_mth.replace(Some((mth, Some(epoch))));
		let _restore = Restore(&self.view_mth, prev);
		f(self)
	}

	pub fn body_mut(&mut self) -> &mut MethodBody {
		let m = self.mth.expect("NPE: no current method");
		self.body_of_mut(m)
	}

	pub fn body_of(&self, mth: MethodId) -> &MethodBody {
		match self.unit.bodies.get(&mth) {
			Some(Some(b)) => b,
			_ => jthrow!(NULL_POINTER_EXCEPTION, "method body not loaded"),
		}
	}

	pub fn body_of_mut(&mut self, mth: MethodId) -> &mut MethodBody {
		match self.unit.bodies.get_mut(&mth) {
			Some(Some(b)) => b,
			_ => jthrow!(NULL_POINTER_EXCEPTION, "method body not loaded"),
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
		struct Restore<'c>(&'c Cell<Option<(MethodId, Option<Epoch>)>>, Option<(MethodId, Option<Epoch>)>);
		impl Drop for Restore<'_> {
			fn drop(&mut self) {
				self.0.set(self.1);
			}
		}
		let prev = self.view_mth.replace(Some((mth, None)));
		let _restore = Restore(&self.view_mth, prev);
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
		let outer = std::sync::Arc::new(OuterUnit {
			id: cur_id,
			bodies: BodyKeys(self.unit.bodies.keys().copied().collect()),
			parent: self.outer_unit.clone(),
		});
		let cur: Unit = std::mem::replace(
			&mut *self.unit,
			Unit {
				id: cur_id,
				top: cur_top,
				bodies: crate::java::util::LinkedHashMap::new(),
				code_vars: Arena::new(),
				retired: RetiredBodies::default(),
			},
		);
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

	/// The unit that was current before `with_unit` re-entered this one, if any (its id and the
	/// methods whose bodies it held at re-entry).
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
	pub bodies: BodyKeys,
	/// The unit parked before this one (next entry further up the re-entry stack), if any.
	parent: Option<std::sync::Arc<OuterUnit>>,
}

impl OuterUnit {
	/// The unit parked before this one on the re-entry stack, if any.
	pub fn parent(&self) -> Option<&OuterUnit> {
		self.parent.as_deref()
	}
}

/// Not a Java type: the methods whose bodies a parked unit held when it was parked.
pub struct BodyKeys(std::collections::HashSet<MethodId>);

impl BodyKeys {
	pub fn contains_key(&self, mth: &MethodId) -> bool {
		self.0.contains(mth)
	}
}

#[cfg(test)]
mod tests {
	use super::JavaToStringNoCx;
	use crate::java::{JStr, JavaBoxed};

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
