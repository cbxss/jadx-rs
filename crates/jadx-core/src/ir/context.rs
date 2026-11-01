//! SPEC (wired into the crate in phase 4, when the referenced ported types exist).
//! The context every ported method receives. Frozen: ported files use exactly this.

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
use crate::ir::{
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

/// Java `Objects.toString(o)` / string concatenation on a value reached through a generic `T` or a
/// `dyn` reference (`AttrList<T>` elements, `Utils.listToString`, `"x" + obj`). Generic code bounds
/// `T: JavaToString`. Implement it next to the type's `to_jstring`: types whose `to_jstring` takes
/// `cx` forward it; others ignore it via `java_to_string_no_cx!(Type)`.
pub trait JavaToString {
	fn java_to_string(&self, cx: &Ctx<'_>) -> crate::java::JStr;
}

/// `impl JavaToString for $t` delegating to the cx-free `to_jstring(&self)`.
#[macro_export]
macro_rules! java_to_string_no_cx {
	($($t:ty),* $(,)?) => {$(
		impl $crate::ir::context::JavaToString for $t {
			fn java_to_string(&self, _cx: &$crate::ir::context::Ctx<'_>) -> $crate::java::JStr {
				self.to_jstring()
			}
		}
	)*};
}

/// The object type stored in `AttributeStorage` (`OWNERSHIP.tsv`: `AttrRef<dyn Attr>`): every
/// attribute — core or input-API — as one erased core trait. `jadx-input-api` can't name `Ctx`, so
/// `IJadxAttribute.toAttrString()` stays cx-free there; core rendering goes through
/// `to_attr_string_cx`, which defaults to it and is overridden by attributes whose text renders IR
/// (e.g. `AttrList<LoopInfo>`). Upcast to the input-API view with `&*a as &dyn IJadxAttribute`;
/// downcast with `Shared::downcast::<C>(|a| a)`.
/// Input-API attribute types get their (empty) `impl Attr for X {}` in `attribute_storage.rs`.
pub trait Attr: jadx_input_api::api::plugins::input::data::attributes::i_jadx_attribute::IJadxAttribute + std::any::Any {
	fn to_attr_string_cx(&self, _cx: &Ctx<'_>) -> crate::java::JStr {
		self.to_attr_string()
	}
}

/// Decompilation unit: a top-level class with its inner/anonymous/lambda classes.
pub struct Unit {
	pub id: UnitId,
	pub top: ClassId,
	/// `None` while unloaded (`MethodNode.unload`); `Some` after `load`.
	pub bodies: crate::java::util::LinkedHashMap<MethodId, Option<Box<MethodBody>>>,
	pub code_vars: Arena<CodeVarId, CodeVar>,
}

/// Everything `MethodNode` holds between `load()` and `unload()`, plus its arenas.
/// Field list: OWNERSHIP.tsv rows with scope `body(MethodBody)`; arenas for every body-scope type.
pub struct MethodBody {
	pub epoch: Epoch,
	// arenas: blocks, insns, args, ssa_vars, regions, insn_containers, loops, handlers,
	// try_blocks, conds, compares (see ids.rs). Allocation is storage only: registering an
	// object in a Java list (e.g. `MethodNode.sVars`) is a separate explicit push, as in Java.
	// ... (completed by the MethodNode port in phase 4)
}

/// `cx`: first parameter of every ported method that touches a unit or a method body.
/// Methods of root-scope classes that touch only root data take `root: &RootNode` / `&mut RootNode`.
pub struct Ctx<'a> {
	pub root: &'a mut RootNode,
	pub unit: &'a mut Unit,
	/// The method whose body is being processed (Java `mth` parameter of passes).
	pub mth: Option<MethodId>,
}

impl<'a> Ctx<'a> {
	/// Body of `self.mth`. Missing body → NullPointerException (Java would NPE on unloaded data).
	pub fn body(&self) -> &MethodBody {
		self.body_of(self.mth.expect("NPE: no current method"))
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
		Ctx { root: self.root, unit: self.unit, mth: Some(mth) }
	}

	/// Run `f` with another unit checked out (Java re-entry: `forceProcess`, `ensureProcessed`).
	/// Checking out the current unit again is a Java deadlock → IllegalStateException.
	pub fn with_unit<R>(&mut self, unit: UnitId, f: impl FnOnce(&mut Ctx<'_>) -> R) -> R {
		let mut other = self.root.take_unit(unit);
		let r = f(&mut Ctx { root: self.root, unit: &mut other, mth: None });
		self.root.put_unit(other);
		r
	}
}
