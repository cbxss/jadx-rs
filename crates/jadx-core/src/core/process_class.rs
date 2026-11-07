// Ported from jadx-core/src/main/java/jadx/core/ProcessClass.java

use crate::api::decompilation_mode::DecompilationMode;
use crate::api::i_code_info::ICodeInfo;
use crate::api::impl_::simple_code_info::SimpleCodeInfo;
use crate::api::jadx_args::JadxArgs;
use crate::core::codegen::code_gen;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::decompile_mode_override_attr::DecompileModeOverrideAttr;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::load_stage::LoadStage;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::process_state::ProcessState::{
	GENERATED_AND_UNLOADED, LOADED, NOT_LOADED, PROCESS_COMPLETE, PROCESS_STARTED,
};
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::depth_traversal;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::jadx;
use crate::core::utils::exceptions::jadx_runtime_exception;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, MethodId, Shared, UnitId};
use crate::java::exceptions::{java_try, throw, JavaThrowable, EXCEPTION, STACK_OVERFLOW_ERROR};
use crate::java::object::JavaObject;
use crate::java::util::EnumMap;
use crate::java::{JStr, JStrBuilder};

// JAVA: `private static final Logger LOG = LoggerFactory.getLogger(ProcessClass.class);` →
// `tracing` at the use site.

thread_local! {
	/// Java `private static final ICodeInfo NOT_GENERATED = new SimpleCodeInfo("");`
	///
	/// `ICodeInfo` is an identity type held as `Shared<dyn ICodeInfo>`; `Shared` is not `Sync`, so
	/// the single instance lives in a `thread_local!` (resolved question 16), and every call
	/// returns the same object (identity preserved, as in Java).
	static NOT_GENERATED: Shared<dyn ICodeInfo> = Shared::new(SimpleCodeInfo::new(JStr::from(""))).upcast(|a| a as _);
}

fn not_generated() -> Shared<dyn ICodeInfo> {
	NOT_GENERATED.with(|c| c.clone())
}

/// Java `public class ProcessClass`.
///
/// TYPES.tsv: scope `value`, equality `identity`.
///
/// Ownership (guide gap): every Java caller reaches this object as `root.getProcessClasses()`
/// (OWNERSHIP.tsv `RootNode.processClasses`, a value field of `RootNode`), and every entry point
/// needs the root mutably as well (`cx` / `root`). `&self` + `root: &mut RootNode` cannot be
/// borrowed together, so the public entry points are associated functions that take `cx` / `root`
/// and first clone the pass handles out of `root.get_process_classes()` (cheap `Shared` clones of
/// the same visitor objects, so `==` identity is preserved), then run with the root free. The
/// nested instances in `modes_map` are reached the same way (`force_generate_code_for_mode`). The
/// clone is a snapshot of the list: no pass mutates `root.getPasses()` while processing.
///
/// Unit lock: Java `synchronized (cls.getClassInfo())` is the unit check-out. Java monitors are
/// re-entrant: if the caller's `cx` already holds the class's unit the body runs on it directly
/// (`with_class_unit`), otherwise the unit is checked out with `Ctx::with_unit`.
///
/// Pass re-entry (PORTING.md 18): every visit goes through the pass's shared, nestable guard
/// (`pass.get_ref()`, visits take `&self`), so a nested run re-enters the same visitor object
/// exactly as Java does: InlineMethods → `forceProcess` runs the whole pass list (InlineMethods
/// included) on another class, MarkFinallyVisitor → `processMethodUntilVisitor` reloads the
/// current method and re-runs the passes before it. Pass names are read through `get_ref()` where
/// Java reads them. `pass.get()` is taken only for `init`, which never runs inside a visit.
///
/// `passes`: OWNERSHIP.tsv `Vec<IDexTreeVisitor>`; `IDexTreeVisitor` is an identity interface with
/// an empty TYPES.tsv Rust column → `Shared<dyn IDexTreeVisitor>` (PORTING.md resolved question 9;
/// same element type as `DebugChecks.insertPasses` / `PassMerge`).
pub struct ProcessClass {
	passes: Vec<Shared<dyn IDexTreeVisitor>>,

	/// Java `private final Map<DecompilationMode, ProcessClass> modesMap = new EnumMap<>(DecompilationMode.class);`
	modes_map: EnumMap<DecompilationMode, ProcessClass>,
}

impl ProcessClass {
	/// Java `public ProcessClass(List<IDexTreeVisitor> passesList)`. The caller's list is stored by
	/// reference in Java; no caller relies on the aliasing (RootNode builds a fresh list), so the
	/// list is taken by value.
	pub fn new(passes_list: Vec<Shared<dyn IDexTreeVisitor>>) -> ProcessClass {
		ProcessClass { passes: passes_list, modes_map: EnumMap::new() }
	}

	/// Snapshot of the pass handles of `root.getProcessClasses()` (see the struct doc).
	fn root_passes(root: &RootNode) -> Vec<Shared<dyn IDexTreeVisitor>> {
		root.get_process_classes().passes.clone()
	}

	/// Java `@Nullable private ICodeInfo process(ClassNode cls, boolean codegen)`.
	///
	/// `passes`: this instance's `passes` (see the struct doc). A nested call (e.g. InlineMethods →
	/// `forceProcess`) may visit passes that are being visited up the stack: the shared guards nest.
	fn process(
		passes: &[Shared<dyn IDexTreeVisitor>],
		cx: &mut Ctx<'_>,
		cls: ClassId,
		codegen: bool,
	) -> Option<Shared<dyn ICodeInfo>> {
		if !codegen && ClassNode::get_state(cx.root, cls) == PROCESS_COMPLETE {
			// nothing to do
			return None;
		}
		utils::check_thread_interrupt();
		// JAVA: synchronized (cls.getClassInfo()) — the class's unit is checked out for the block
		// (re-entrant when `cx` already holds it).
		with_class_unit(cx, cls, |cx| {
			// Not Java (PORTING.md 25 L1): see `Unit.busy`.
			cx.unit.busy += 1;
			let r = java_try(|| {
				if cx.root.arenas.classes[cls].contains_a_flag(AFlag::CLASS_DEEP_RELOAD) {
					cx.root.arenas.classes[cls].remove_a_flag(AFlag::CLASS_DEEP_RELOAD);
					ClassNode::deep_unload(cx, cls);
					cx.root.arenas.classes[cls].add_a_flag(AFlag::CLASS_UNLOADED);
				}
				if cx.root.arenas.classes[cls].contains_a_flag(AFlag::CLASS_UNLOADED) {
					// JAVA: cls.root().runPreDecompileStageForClass(cls);
					RootNode::run_pre_decompile_stage_for_class(cx, cls);
					cx.root.arenas.classes[cls].remove_a_flag(AFlag::CLASS_UNLOADED);
				}
				if ClassNode::get_state(cx.root, cls) == GENERATED_AND_UNLOADED {
					// force loading code again
					ClassNode::set_state(cx.root, cls, NOT_LOADED);
				}
				if codegen {
					ClassNode::set_load_stage(cx.root, cls, LoadStage::CODEGEN_STAGE);
					if cx.root.arenas.classes[cls].contains_a_flag(AFlag::RELOAD_AT_CODEGEN_STAGE) {
						cx.root.arenas.classes[cls].remove_a_flag(AFlag::RELOAD_AT_CODEGEN_STAGE);
						ClassNode::unload(cx, cls);
					}
				} else {
					ClassNode::set_load_stage(cx.root, cls, LoadStage::PROCESS_STAGE);
				}
				if ClassNode::get_state(cx.root, cls) == NOT_LOADED {
					ClassNode::load(cx, cls);
				}
				if ClassNode::get_state(cx.root, cls) == LOADED {
					ClassNode::set_state(cx.root, cls, PROCESS_STARTED);
					for visitor in passes.iter() {
						// Shared, nestable guard (PORTING.md 18b).
						depth_traversal::visit_i_dex_tree_visitor_class_node(&*visitor.get_ref(), cx, cls);
					}
					ClassNode::set_state(cx.root, cls, PROCESS_COMPLETE);
				}
				if codegen {
					utils::check_thread_interrupt();
					let code: Shared<dyn ICodeInfo> = code_gen::generate(cx, cls);
					if !cx.root.arenas.classes[cls].contains_a_flag(AFlag::DONT_UNLOAD_CLASS) {
						ClassNode::unload(cx, cls);
						ClassNode::set_state(cx.root, cls, GENERATED_AND_UNLOADED);
					} else {
						retained_unit(cx, 1);
					}
					return Ok(Some(code));
				}
				retained_unit(cx, 1);
				Ok(None)
			});
			cx.unit.busy -= 1;
			match r {
				Ok(v) => v,
				Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&EXCEPTION) => {
					if codegen {
						// JAVA: throw e; (precise rethrow; `process` declares no checked exceptions)
						throw(e);
					}
					let mut msg = JStrBuilder::new();
					msg.append_str("Class process error: ");
					msg.append_str(e.class.simple_name());
					ClassNode::add_error(cx.root, cls, msg.build(), e);
					None
				}
				// Java: not caught by the multi-catch (an Error other than StackOverflowError):
				// propagates. Only unchecked throwables reach this arm and the function returns no
				// `JResult`, so `throw` stands for `e.rethrow()`.
				Err(e) => throw(e),
			}
		})
	}

	/// Java `@NotNull public ICodeInfo generateCode(ClassNode cls)` on `root.getProcessClasses()`.
	pub fn generate_code(cx: &mut Ctx<'_>, cls: ClassId) -> Shared<dyn ICodeInfo> {
		let passes = Self::root_passes(cx.root);
		Self::generate_code_with(&passes, cx, cls)
	}

	/// Java `generateCode(ClassNode cls)` body for an instance whose `passes` are given.
	fn generate_code_with(passes: &[Shared<dyn IDexTreeVisitor>], cx: &mut Ctx<'_>, cls: ClassId) -> Shared<dyn ICodeInfo> {
		let top_parent_class = ClassNode::get_top_parent_class(cx.root, cls);
		if top_parent_class != cls {
			return Self::generate_code_with(passes, cx, top_parent_class);
		}
		// Not Java (PORTING.md 26 B3): one sweep of the current unit for the dependency loops
		// (`Unit.defer_sweep`); restored below when a throw escapes them.
		let prev_defer = cx.unit.defer_sweep;
		match java_try(|| {
			if cx.root.arenas.classes[cls].contains_a_flag(AFlag::DONT_GENERATE) {
				Self::process(passes, cx, cls, false);
				return Ok(not_generated());
			}
			cx.unit.defer_sweep = true;
			// Snapshot: OWNERSHIP.tsv ClassNode.dependencies is `Vec<ClassId>`; Java's setter
			// replaces the list (the for-each keeps iterating the old one).
			let dependencies: Vec<ClassId> = ClassNode::get_dependencies(cx.root, cls).to_vec();
			for dep_cls in dependencies {
				Self::process(passes, cx, dep_cls, false);
			}
			if !ClassNode::get_codegen_deps(cx.root, cls).is_empty() {
				Self::process(passes, cx, cls, false);
				let codegen_deps: Vec<ClassId> = ClassNode::get_codegen_deps(cx.root, cls).to_vec();
				for codegen_dep in codegen_deps {
					Self::process(passes, cx, codegen_dep, false);
				}
			}
			cx.unit.defer_sweep = prev_defer;
			if !prev_defer && cx.unit.sweep_pending {
				retained_unit(cx, 0);
			}
			let code = Self::process(passes, cx, cls, true);
			match code {
				None => throw(jadx_runtime_exception::new_string(Some(JStr::from("Codegen failed")))),
				Some(code) => Ok(code),
			}
		}) {
			Ok(code) => code,
			Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&EXCEPTION) => {
				cx.unit.defer_sweep = prev_defer;
				throw(failed_msg_exception("Failed to generate code for class: ", cx.root, cls, e))
			}
			// Only unchecked throwables reach this arm (no `JResult` return): `throw` = `e.rethrow()`.
			Err(e) => {
				cx.unit.defer_sweep = prev_defer;
				throw(e)
			}
		}
	}

	/// Java `public void forceProcess(ClassNode cls)` on `root.getProcessClasses()`: load and
	/// process class without its deps.
	pub fn force_process(cx: &mut Ctx<'_>, cls: ClassId) {
		let passes = Self::root_passes(cx.root);
		Self::force_process_with(&passes, cx, cls)
	}

	fn force_process_with(passes: &[Shared<dyn IDexTreeVisitor>], cx: &mut Ctx<'_>, cls: ClassId) {
		let top_parent_class = ClassNode::get_top_parent_class(cx.root, cls);
		if top_parent_class != cls {
			Self::force_process_with(passes, cx, top_parent_class);
			return;
		}
		match java_try(|| {
			Self::process(passes, cx, cls, false);
			Ok(())
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&EXCEPTION) => {
				throw(failed_msg_exception("Failed to process class: ", cx.root, cls, e))
			}
			// Only unchecked throwables reach this arm (no `JResult` return): `throw` = `e.rethrow()`.
			Err(e) => throw(e),
		}
	}

	/// Java `public @Nullable ICodeInfo forceGenerateCode(ClassNode cls)` on
	/// `root.getProcessClasses()`: generate code for class without processing its deps.
	pub fn force_generate_code(cx: &mut Ctx<'_>, cls: ClassId) -> Option<Shared<dyn ICodeInfo>> {
		let passes = Self::root_passes(cx.root);
		Self::force_generate_code_with(&passes, cx, cls)
	}

	fn force_generate_code_with(
		passes: &[Shared<dyn IDexTreeVisitor>],
		cx: &mut Ctx<'_>,
		cls: ClassId,
	) -> Option<Shared<dyn ICodeInfo>> {
		match java_try(|| Ok(Self::process(passes, cx, cls, true))) {
			Ok(code) => code,
			Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&EXCEPTION) => {
				throw(failed_msg_exception("Failed to generate code for class: ", cx.root, cls, e))
			}
			// Only unchecked throwables reach this arm (no `JResult` return): `throw` = `e.rethrow()`.
			Err(e) => throw(e),
		}
	}

	/// Java `public @Nullable ICodeInfo forceGenerateCodeForMode(ClassNode cls, DecompilationMode mode)`
	/// on `root.getProcessClasses()`.
	pub fn force_generate_code_for_mode(cx: &mut Ctx<'_>, cls: ClassId, mode: DecompilationMode) -> Option<Shared<dyn ICodeInfo>> {
		// JAVA: synchronized (modesMap)
		// JAVA: modesMap.computeIfAbsent(mode, m -> { .. }) — split so the new instance can be
		// initialized with the root while the map (inside the root) is not borrowed; as in Java,
		// nothing is inserted if building or initializing throws.
		if !cx.root.get_process_classes().modes_map.contains_key(mode) {
			// JAVA: RootNode root = cls.root();
			let new_pr_cls = ProcessClass::new(get_passes_for_mode(&cx.root.get_args(), mode));
			Self::init_passes_with(&new_pr_cls.passes, cx.root);
			cx.root.get_process_classes_mut().modes_map.put(mode, new_pr_cls);
		}
		let pr_cls_passes: Vec<Shared<dyn IDexTreeVisitor>> = cx
			.root
			.get_process_classes()
			.modes_map
			.get(mode)
			.expect("modesMap entry inserted above")
			.passes
			.clone();
		let r = java_try(|| {
			let attr = Shared::new(DecompileModeOverrideAttr::new(mode)).upcast(|a| a as _);
			cx.root.arenas.classes[cls].add_attr_i_jadx_attribute(attr);
			Ok(Self::force_generate_code_with(&pr_cls_passes, cx, cls))
		});
		// JAVA: finally
		cx.root.arenas.classes[cls].remove_i_jadx_attr_type(&a_type::DECOMPILE_MODE_OVERRIDE);
		match r {
			Ok(code) => code,
			// try/finally rethrow; only unchecked throwables reach here (no `JResult` return).
			Err(e) => throw(e),
		}
	}

	/// Java `public void initPasses(RootNode root)` on `root.getProcessClasses()`.
	pub fn init_passes(root: &mut RootNode) {
		let passes = Self::root_passes(root);
		Self::init_passes_with(&passes, root);
	}

	fn init_passes_with(passes: &[Shared<dyn IDexTreeVisitor>], root: &mut RootNode) {
		for pass in passes.iter() {
			match java_try(|| pass.get().init(root)) {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					// JAVA: pass.getClass().getSimpleName() — `java_simple_name()`, not `getName()`
					// (PORTING.md "getSimpleName() is not getName()").
					let name: JStr = JStr::from(pass.get_ref().java_simple_name());
					tracing::error!(error = %e, "Visitor init failed: {}", name);
				}
				// Only unchecked throwables reach this arm (no `JResult` return): `throw` = `e.rethrow()`.
				Err(e) => throw(e),
			}
		}
	}

	/// Java `public boolean processMethodUntilVisitor(MethodNode mth, String visitorName, boolean includeVisitor)`
	/// on `root.getProcessClasses()`.
	///
	/// The core caller (`MarkFinallyVisitor.undoFinallyVisitor`) runs inside MarkFinallyVisitor's
	/// own visit; names are read through the shared guards, which nest (PORTING.md 18b).
	pub fn process_method_until_visitor(cx: &mut Ctx<'_>, mth: MethodId, visitor_name: &JStr, include_visitor: bool) -> bool {
		let passes = Self::root_passes(cx.root);
		let mut found_pass: Option<Shared<dyn IDexTreeVisitor>> = None;
		let mut prev_pass: Option<Shared<dyn IDexTreeVisitor>> = None;
		for pass in passes.iter() {
			if pass.get_ref().get_name() == *visitor_name {
				if include_visitor {
					found_pass = Some(pass.clone());
				} else {
					found_pass = prev_pass;
				}
				break;
			}
			prev_pass = Some(pass.clone());
		}
		match found_pass {
			None => false,
			Some(found_pass) => Self::process_method_to_visitor_with(&passes, cx, mth, &found_pass),
		}
	}

	/// Java `public boolean processMethodToVisitor(MethodNode mth, IDexTreeVisitor lastPassToProcess)`
	/// on `root.getProcessClasses()`. `pass == lastPassToProcess` → `ptr_eq`.
	pub fn process_method_to_visitor(cx: &mut Ctx<'_>, mth: MethodId, last_pass_to_process: &Shared<dyn IDexTreeVisitor>) -> bool {
		let passes = Self::root_passes(cx.root);
		Self::process_method_to_visitor_with(&passes, cx, mth, last_pass_to_process)
	}

	fn process_method_to_visitor_with(
		passes: &[Shared<dyn IDexTreeVisitor>],
		cx: &mut Ctx<'_>,
		mth: MethodId,
		last_pass_to_process: &Shared<dyn IDexTreeVisitor>,
	) -> bool {
		// JAVA: synchronized (mth.getTopParentClass().getClassInfo()) — re-entrant check-out of
		// the method's unit (the GUI caller holds no unit; MarkFinallyVisitor holds this one).
		let top_cls = MethodNode::get_top_parent_class(cx.root, mth);
		with_class_unit(cx, top_cls, |cx| {
			match java_try(|| {
				MethodNode::unload(cx, mth);
				MethodNode::load(cx, mth)?;
				for pass in passes.iter() {
					// Shared, nestable guard (PORTING.md 18b).
					depth_traversal::visit_i_dex_tree_visitor_method_node(&*pass.get_ref(), cx, mth);
					if pass.ptr_eq(last_pass_to_process) {
						return Ok(true);
					}
				}
				Ok(false)
			}) {
				Ok(v) => v,
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					// JAVA: "..." + lastPassToProcess → AbstractVisitor.toString() returns getName()
					let last_pass_name: JStr = last_pass_to_process.get_ref().get_name();
					let mut msg = JStrBuilder::new();
					msg.append_str("Failed to process method to visitor: ");
					msg.append(&last_pass_name);
					throw(jadx_runtime_exception::new_string_throwable(Some(msg.build()), Some(e)))
				}
				// Only unchecked throwables reach this arm (no `JResult` return): `throw` = `e.rethrow()`.
				Err(e) => throw(e),
			}
		})
	}

	/// Java `public List<IDexTreeVisitor> getPasses()` (read view).
	// TODO: make passes list private and not visible
	pub fn get_passes(&self) -> &[Shared<dyn IDexTreeVisitor>] {
		&self.passes
	}

	/// JAVA: getPasses() (live list) — RootNode mutates it in place (`new PassMerge(getPasses())`,
	/// `removeIf`, `clear`, `addAll`).
	pub fn get_passes_mut(&mut self) -> &mut Vec<Shared<dyn IDexTreeVisitor>> {
		&mut self.passes
	}
}

/// Java `private static List<IDexTreeVisitor> getPassesForMode(JadxArgs baseArgs, DecompilationMode mode)`.
///
/// Guide gap: `jadx::get_fallback_passes_list` / `get_simple_mode_passes` must return
/// `Vec<Shared<dyn IDexTreeVisitor>>` (resolved question 9; `ProcessClass` needs `Shared` for the
/// `pass == lastPassToProcess` identity check).
fn get_passes_for_mode(base_args: &JadxArgs, mode: DecompilationMode) -> Vec<Shared<dyn IDexTreeVisitor>> {
	match mode {
		DecompilationMode::FALLBACK => jadx::get_fallback_passes_list().into_items(),

		DecompilationMode::SIMPLE => {
			// copy properties into new args
			// keep in sync with properties usage in Jadx.getSimpleModePasses method
			let mut args = JadxArgs::new();
			args.set_debug_info(base_args.is_debug_info());
			args.set_comments_level(base_args.get_comments_level());
			jadx::get_simple_mode_passes(&args).into_items()
		}

		_ => {
			let mut msg = JStrBuilder::new();
			msg.append_str("Unexpected decompilation mode: ");
			msg.append(&mode.to_jstring());
			throw(jadx_runtime_exception::new_string(Some(msg.build())))
		}
	}
}

/// Java `throw new JadxRuntimeException(<prefix> + cls.getFullName(), e)`.
fn failed_msg_exception(prefix: &str, root: &RootNode, cls: ClassId, e: JavaThrowable) -> JavaThrowable {
	let mut msg = JStrBuilder::new();
	msg.append_str(prefix);
	msg.append(&ClassNode::get_full_name(root, cls));
	jadx_runtime_exception::new_string_throwable(Some(msg.build()), Some(e))
}

/// Not Java: the class stays loaded after processing. PORTING.md 25 L1: free what Java's garbage
/// collector frees (`Unit::sweep`), when no pass of this unit is on the stack: `busy` is the
/// `Unit.busy` of the caller with no other `process` on the unit (1 in `process`, 0 after the
/// dependency loops of `generateCode`) and the unit is not parked further up the re-entry stack
/// (A -> B -> A). PORTING.md 23 M1: then trim the arenas to exact capacity. PORTING.md 26 B3:
/// while `Unit.defer_sweep` is set, only record that a sweep is due (`Unit.sweep_pending`).
fn retained_unit(cx: &mut Ctx<'_>, busy: u32) {
	if cx.unit.defer_sweep {
		cx.unit.sweep_pending = true;
		return;
	}
	cx.unit.sweep_pending = false;
	let mut on_stack = cx.unit.busy != busy;
	let mut o = cx.outer_unit();
	while let Some(u) = o {
		if on_stack {
			break;
		}
		on_stack = u.id == cx.unit.id;
		o = u.parent();
	}
	if !on_stack {
		cx.unit.sweep(cx.root);
	}
	cx.unit.compact_bodies();
}

/// Java `synchronized (cls.getClassInfo()) { .. }`: runs `f` with the unit of `cls` checked out.
///
/// Java monitors are re-entrant: when `cx` already holds the unit whose top class is `cls`'s top
/// parent, `f` runs on that unit directly (e.g. InlineMethods → `forceProcess` of a class in the
/// same unit sees `PROCESS_STARTED` and does nothing). Otherwise the unit is checked out with
/// `Ctx::with_unit`, which parks every unit up the stack back in `RootNode` (so A -> B -> A
/// re-enters A's unit as Java re-enters A's monitor) and puts the units back even when `f` throws
/// (the throw then continues unwinding).
fn with_class_unit<R>(cx: &mut Ctx<'_>, cls: ClassId, f: impl FnOnce(&mut Ctx<'_>) -> R) -> R {
	let top = cx.root.unit_top_class(cls);
	if cx.unit.top == top {
		// JAVA: monitor re-entered by the thread that already holds it.
		return f(&mut cx.reborrow_with_mth(None));
	}
	// Unit lookup: `RootNode::get_class_unit` (the unit of `cls`'s top parent).
	let unit_id: UnitId = cx.root.get_class_unit(cls);
	cx.with_unit(unit_id, f)
}
