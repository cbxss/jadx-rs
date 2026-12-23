// Ported from jadx-core/src/main/java/jadx/core/ProcessClass.java

use std::collections::HashSet;

use crate::api::decompilation_mode::DecompilationMode;
use crate::api::i_code_info::ICodeInfo;
use crate::api::impl_::simple_code_info::SimpleCodeInfo;
use crate::api::jadx_args::JadxArgs;
use crate::core::codegen::code_gen;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::anonymous_class_attr::AnonymousClassAttr;
use crate::core::dex::attributes::nodes::decompile_mode_override_attr::DecompileModeOverrideAttr;
use crate::core::dex::attributes::nodes::inlined_attr::InlinedAttr;
use crate::core::dex::attributes::nodes::method_inline_attr::MethodInlineAttr;
use crate::core::dex::attributes::nodes::method_throws_attr::MethodThrowsAttr;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_method_details::{MethodDetails, MethodDetailsAttr};
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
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
use crate::ir::body_drop;
use crate::ir::context::Ctx;
use crate::ir::process_record;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::ir::{Arena, ClassId, IdBitSet, InsnId, MethodId, Shared, UnitId};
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
			// Not Java (PORTING.md 27): the drop audit classifies reads by this frame's top.
			let _frame = body_drop::enter_frame(cx.root, cls);
			// Not Java (PORTING.md 25 L1): see `Unit.busy`.
			cx.unit.busy += 1;
			let r = java_try(|| {
				// Not Java (PORTING.md 27): a dependency that was already generated (K2).
				let was_generated = ClassNode::get_state(cx.root, cls) == GENERATED_AND_UNLOADED;
				// Not Java (`ir/process_record.rs`): this class was generated already, and everything
				// that other classes read from it is recorded.
				let use_records = cx.root.is_drop_completed_bodies() && process_record::enabled();
				if use_records
					&& was_generated
					&& !codegen
					&& !cx.root.arenas.classes[cls].contains_a_flag(AFlag::CLASS_DEEP_RELOAD)
					&& !cx.root.arenas.classes[cls].contains_a_flag(AFlag::CLASS_UNLOADED)
					&& process_record::replay(cx.root, cls)
				{
					// As after the K2 body drop: a read of a body that the record can't replace fails
					// loudly.
					for c in process_record::with_inner_classes(cx.root, cls) {
						for m in ClassNode::get_methods(cx.root, c).to_vec() {
							cx.root.arenas.methods[m].loaded = true;
							cx.unit.mark_dropped(&cx.root.arenas.method_body_slot, m);
						}
						ClassNode::set_load_stage(cx.root, c, LoadStage::PROCESS_STAGE);
					}
					ClassNode::set_state(cx.root, cls, PROCESS_COMPLETE);
					return Ok(None);
				}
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
				let record = use_records && matches!(ClassNode::get_state(cx.root, cls), NOT_LOADED | LOADED);
				if record {
					process_record::begin(cx.root, cls);
				}
				let processed = java_try(|| {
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
					Ok(())
				});
				if record {
					match &processed {
						Ok(()) => process_record::end(cx.root, cls),
						Err(_) => process_record::discard(cx.root, cls),
					}
				}
				processed?;
				if codegen {
					utils::check_thread_interrupt();
					if use_records {
						let replaceable = is_record_sufficient(cx, cls);
						process_record::set_replaceable(cx.root, cls, replaceable);
					}
					let code: Shared<dyn ICodeInfo> = code_gen::generate(cx, cls);
					if !cx.root.arenas.classes[cls].contains_a_flag(AFlag::DONT_UNLOAD_CLASS) {
						ClassNode::unload(cx, cls);
						ClassNode::set_state(cx.root, cls, GENERATED_AND_UNLOADED);
					} else {
						retained_unit(cx, 1);
					}
					return Ok(Some(code));
				}
				if was_generated && cx.root.is_drop_completed_bodies() && ClassNode::get_state(cx.root, cls) == PROCESS_COMPLETE {
					drop_completed_bodies(cx, cls);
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
	if !unit_on_stack(cx, busy) {
		// PORTING.md §35 R2/R3: analysis data of parked bodies first, so the sweep also frees what
		// only it held.
		cx.unit.release_parked_analysis(cx.root);
		cx.unit.sweep(cx.root);
	}
	cx.unit.compact_bodies();
}

/// Not Java (PORTING.md 25 L1): whether a frame up the stack may hold body IDs of the current
/// unit: another `process` runs on it (`Unit.busy` is not `busy`), or it is parked further up the
/// re-entry stack (A -> B -> A).
fn unit_on_stack(cx: &Ctx<'_>, busy: u32) -> bool {
	let mut on_stack = cx.unit.busy != busy;
	let mut o = cx.outer_unit();
	while let Some(u) = o {
		if on_stack {
			break;
		}
		on_stack = u.id == cx.unit.id;
		o = u.parent();
	}
	on_stack
}

/// Not Java (PORTING.md 27 d, the K2 body drop): `cls` was generated and unloaded before, and has
/// just been re-processed as a dependency of another class (`PROCESS_COMPLETE`). With the drop
/// enabled (CLI batch save only, `RootNode::set_drop_completed_bodies`) its own codegen never runs
/// again, so Java's retained IR of it is read only by the cross-class readers of PORTING.md 27 b.
/// Drop the loaded body of every method of `cls` and of its inner classes (recursively) in this
/// unit, unless a keep rule says such a reader can reach it (`keep_rule`, `codegen_host_elsewhere`)
/// or a holder pinned it (rule (6), retention only: a pinned drop would free nothing), or it is a
/// constructor an inlined anonymous subclass can resolve to (rule (7), `anonymous_ctor_ancestors`),
/// or the body of a lambda that is inlined into other classes along with the method that creates it
/// (rule (8), `inlined_lambda_bodies`).
/// Every rule is decided from data that does not change afterwards, and a read of a dropped body
/// panics (`Unit::body`), so a hole in the rules fails loudly instead of changing output.
/// Root attributes, IDs and slots are untouched; the sweep that follows (`retained_unit`) frees the
/// CodeVars only the dropped bodies held. `JADX_DROP_AUDIT=1` marks instead of dropping
/// (`ir/body_drop.rs`).
fn drop_completed_bodies(cx: &mut Ctx<'_>, cls: ClassId) {
	// Same guard as the sweep: no frame up the stack may hold IDs of this unit's bodies.
	if unit_on_stack(cx, 1) {
		body_drop::count_guard_skip();
		return;
	}
	body_drop::count_class();
	let audit = body_drop::is_audit();
	let top: ClassId = ClassNode::get_top_parent_class(cx.root, cls);
	let mut classes: Vec<ClassId> = vec![cls];
	let mut k = 0;
	while k < classes.len() {
		let c = classes[k];
		k += 1;
		classes.extend_from_slice(ClassNode::get_inner_classes(cx.root, c));
	}
	// Rule (8), before any body of these classes is dropped.
	let inlined_lambdas: HashSet<MethodId> = inlined_lambda_bodies(cx, &classes);
	for c in classes {
		// Rule (4), one decision per class.
		let host_kind: Option<u8> = codegen_host_elsewhere(cx.root, c, top);
		// Rule (7), one decision per class.
		let anon_super: bool = cx.root.is_anon_ctor_ancestor(c);
		let mths: Vec<MethodId> = ClassNode::get_methods(cx.root, c).to_vec();
		for m in mths {
			if cx.unit.raw_body(cx.root, m).is_none() {
				continue;
			}
			// (6) A body pinned at its current epoch (a `BodyRef` holder, e.g. FIELD_REPLACE) is kept:
			// dropping it would only move it whole to `retired`, where no sweep or shrink reaches it.
			let kind: u8 = keep_rule(cx.root, m, host_kind)
				.or_else(|| cx.unit.is_pinned_current(cx.root, m).then_some(body_drop::KIND_PINNED))
				.or_else(|| {
					(anon_super && MethodInfo::is_constructor(cx.root, cx.root.arenas.methods[m].mth_info))
						.then_some(body_drop::KIND_ANON_SUPER_CTOR)
				})
				.or_else(|| inlined_lambdas.contains(&m).then_some(body_drop::KIND_INLINED_LAMBDA))
				.unwrap_or(body_drop::KIND_DROP);
			body_drop::count_decision(kind);
			if audit {
				cx.unit.mark_body(cx.root, m, kind);
			} else if kind == body_drop::KIND_DROP {
				cx.unit.drop_body(&mut cx.root.arenas.method_body_slot, m);
			}
		}
	}
}

/// Keep rule (8): the lambda methods whose bodies InsnGen.makeInlinedLambdaMethod can read from
/// another top's codegen. A method inlined into its callers (Scala 3 calls a lambda's creator in
/// another class through a static accessor) takes its `invoke-custom` insns along, and the lambda
/// body they call stays in the class of the inlined method (CustomLambdaCall inlines only lambdas of
/// the same class). So: every lambda called from the inline template of a method of `classes`, or
/// from the body of one that can still get a template (rule (1)), and the lambdas inside those.
fn inlined_lambda_bodies(cx: &Ctx<'_>, classes: &[ClassId]) -> HashSet<MethodId> {
	let root: &RootNode = &*cx.root;
	let mut found: HashSet<MethodId> = HashSet::new();
	let mut queue: Vec<MethodId> = Vec::new();
	for &c in classes {
		for &m in ClassNode::get_methods(root, c) {
			let n = &root.arenas.methods[m];
			if let Some(inline) = n.get::<MethodInlineAttr>(&a_type::METHOD_INLINE) {
				if let Some(tree) = inline.get_ref().get_insn() {
					collect_inlined_lambdas(&tree.insns, &mut queue);
				}
			} else if n.contains_a_flag(AFlag::METHOD_CANDIDATE_FOR_INLINE) {
				if let Some(body) = cx.unit.raw_body(root, m) {
					collect_inlined_lambdas(&body.insns, &mut queue);
				}
			}
		}
	}
	while let Some(m) = queue.pop() {
		if found.insert(m) {
			if let Some(body) = cx.unit.raw_body(root, m) {
				collect_inlined_lambdas(&body.insns, &mut queue);
			}
		}
	}
	found
}

fn collect_inlined_lambdas(insns: &Arena<InsnId, InsnNode>, out: &mut Vec<MethodId>) {
	for id in insns.ids() {
		let Some(InsnNodeKind::InvokeCustomNode(node)) = insns.try_get(id).map(|insn| &insn.kind) else {
			continue;
		};
		let Some(call_insn) = node.inlined_call_insn().and_then(|call| insns.try_get(call)) else {
			continue;
		};
		if let Some(details) = call_insn.get::<MethodDetailsAttr>(&a_type::METHOD_DETAILS) {
			if let MethodDetails::Mth(m) = details.get_ref().0 {
				out.push(m);
			}
		}
	}
}

/// Not Java (`ir/process_record.rs`): whether nothing but the process record of the processed
/// top-level class `cls` is needed by the classes that depend on it: no method body that a keep rule
/// of the K2 body drop holds, and no enum attribute.
fn is_record_sufficient(cx: &Ctx<'_>, cls: ClassId) -> bool {
	let root: &RootNode = cx.root;
	let top: ClassId = ClassNode::get_top_parent_class(root, cls);
	let classes: Vec<ClassId> = process_record::with_inner_classes(root, cls);
	let nodes_sufficient = classes.iter().all(|&c| {
		let node = &root.arenas.classes[c];
		if node.contains_i_jadx_attr_type(&a_type::ENUM_CLASS)
			|| node.contains_i_jadx_attr_type(&a_type::ENUM_MAP)
			|| codegen_host_elsewhere(root, c, top).is_some()
		{
			return false;
		}
		let anon_super: bool = root.is_anon_ctor_ancestor(c);
		ClassNode::get_methods(root, c).iter().all(|&m| {
			keep_rule(root, m, None).is_none()
				&& !(anon_super && MethodInfo::is_constructor(root, root.arenas.methods[m].mth_info))
		})
	});
	nodes_sufficient && inlined_lambda_bodies(cx, &classes).is_empty()
}

/// PORTING.md 27 d: the first keep rule that holds for method `m` of a K2 class (rules (1)-(3) are
/// the entry conditions of readers 1-3 of b; `host_kind` is rule (4) for `m`'s class; (5) is the
/// values-provider test of reader 5), as a `body_drop::KIND_*`; `None` = drop.
fn keep_rule(root: &RootNode, m: MethodId, host_kind: Option<u8>) -> Option<u8> {
	let n = &root.arenas.methods[m];
	// (1) MarkMethodsForInline.process (InlineMethods) reads the body while there is no
	// METHOD_INLINE yet.
	if n.contains_a_flag(AFlag::METHOD_CANDIDATE_FOR_INLINE) && !n.contains_i_jadx_attr_type(&a_type::METHOD_INLINE) {
		return Some(body_drop::KIND_INLINE);
	}
	// (2) MethodThrowsVisitor.visit(cMth) from a caller reads the body until the attribute is
	// visited.
	match n.get::<MethodThrowsAttr>(&a_type::METHOD_THROWS) {
		Some(a) if a.get().is_visited() => {}
		_ => return Some(body_drop::KIND_THROWS),
	}
	// (3) ProcessVariables.isArgUnused reads `getArgRegs()` of a constructor with skipped args.
	if n.contains_i_jadx_attr_type(&a_type::SKIP_MTH_ARGS) {
		return Some(body_drop::KIND_SKIP_ARGS);
	}
	// (4) The class's code is generated from another top (inlined anonymous / lambda class, at any
	// depth).
	if host_kind.is_some() {
		return host_kind;
	}
	// (5) EnumVisitor.extractEnumFieldsFromInvoke reads the pre-exit blocks of the method whose
	// result fills `$VALUES`: a non-void method returning an array. Structural (signature and
	// current return type), so it cannot change after this decision, unlike `useIn`.
	if n.ret_type.is_array() || MethodInfo::get_return_type(root, n.mth_info).is_array() {
		return Some(body_drop::KIND_ARRAY_RET);
	}
	None
}

/// PORTING.md 27 d(4): `codegen_host(c)` is reached by following `ANONYMOUS_CLASS.outer` or
/// `INLINED.inlineCls` when `c` has one, else the parent class when `c` is inner, until a top
/// class with neither. When that host is not `top`, another top's codegen generates `c`'s code
/// (InsnGen.inlineAnonymousConstructor -> ClassGen.addClassBody, inner classes included) and reads
/// its bodies: keep them all. Returns `KIND_HOST_OWN` when `c`'s own attribute already leads to
/// another top, `KIND_HOST_CHAIN` when only the chain above `c` does, `None` when the host is
/// `top`. The walk is step-bounded (a loop cannot occur after ProcessAnonymous's
/// `undoAnonymousMark`, but it must not hang); exceeding the bound keeps the class.
fn codegen_host_elsewhere(root: &RootNode, c: ClassId, top: ClassId) -> Option<u8> {
	let own_next: Option<ClassId> = codegen_link(root, c);
	if let Some(n) = own_next {
		if ClassNode::get_top_parent_class(root, n) != top {
			return Some(body_drop::KIND_HOST_OWN);
		}
	}
	let mut cur = c;
	// Bounded by the number of classes: a walk longer than that has repeated a class.
	let mut steps = root.arenas.classes.len() + 1;
	loop {
		let next = match codegen_link(root, cur) {
			Some(n) => n,
			None if ClassNode::is_inner(root, cur) => ClassNode::get_parent_class(root, cur),
			None => break,
		};
		cur = next;
		steps -= 1;
		if steps == 0 {
			return Some(body_drop::KIND_HOST_CHAIN);
		}
	}
	if cur != top { Some(body_drop::KIND_HOST_CHAIN) } else { None }
}

/// PORTING.md 27 d(7): the classes that have a class with exactly one constructor below them on
/// its superclass chain (the class itself excluded), as a set of class IDs. Built when the K2
/// drop is enabled (`RootNode::set_drop_completed_bodies`); the drop keeps the constructors of
/// these classes. InsnGen.inlineAnonymousConstructor (InsnGen.java:827-838) resolves the called
/// constructor with `RootNode.resolveMethod`, which falls back to `deepResolveMethod` through
/// the superclasses when the anonymous class does not declare that signature
/// (RootNode.java:592-644; R8 output does this, e.g. libretube's
/// `MediaSessionManager$RemoteUserInfoImplApi28`), and then reads (and writes the CodeVars of)
/// `callMth.getArgRegs()`: a constructor body of an ancestor, from the codegen of whichever class
/// holds the `new`.
/// Which classes are anonymous is not fixed during the save: `ANONYMOUS_CLASS` is removed by
/// codegen (InsnGen.java:809) and set again by ProcessAnonymous.visit on a class reload
/// (ProcessAnonymous.java:50-55), from usage lists that InlineMethods.replaceClsUsage
/// (InlineMethods.java:192-195) and the field/method `setUseIn` calls rewrite while classes are
/// processed; `useIn` is not fixed either. So the set is built only from data that is: the
/// superclass of a class (read at load, never changed) and its method list, and it covers every
/// class that can ever be marked anonymous, which needs exactly one constructor
/// (`ListUtils.filterOnlyOne(cls.getMethods(), MethodNode::isConstructor)`,
/// ProcessAnonymous.java:76). A superclass is matched by its raw type name, as `resolveClass`
/// does through `ClassInfo.fromType`; every class of that name is marked (no interning here,
/// so building the set changes no ClassInfo IDs). Each class is marked once, so a superclass
/// loop ends.
pub(crate) fn anonymous_ctor_ancestors(root: &RootNode) -> IdBitSet<ClassId> {
	let n = root.arenas.classes.len();
	// Temporary name index for this one pass (dropped on return).
	let mut by_name: std::collections::HashMap<&JStr, Vec<ClassId>> = std::collections::HashMap::with_capacity(n);
	for c in root.arenas.classes.ids() {
		let t: &ArgType = ClassInfo::get_type(root, ClassNode::get_class_info(root, c));
		by_name.entry(t.get_object_ref()).or_default().push(c);
	}
	let mut marks: IdBitSet<ClassId> = IdBitSet::with_capacity(n);
	let mut stack: Vec<ClassId> = Vec::new();
	for u in root.arenas.classes.ids() {
		// A class whose constructor threw at load (`RootNode.loadClasses` adds a dummy class instead)
		// is unreachable in Java but stays in the arena, without its method list: nothing resolves it.
		let Some(methods) = root.arenas.classes[u].methods.as_deref() else {
			continue;
		};
		let ctors = methods
			.iter()
			.filter(|&&m| MethodInfo::is_constructor(root, root.arenas.methods[m].mth_info))
			.count();
		if ctors != 1 {
			continue;
		}
		stack.push(u);
		while let Some(cur) = stack.pop() {
			let sup: &ArgType = match &root.arenas.classes[cur].super_class {
				Some(sup) if sup.is_object() => sup,
				_ => continue,
			};
			if let Some(list) = by_name.get(sup.get_object_ref()) {
				for &s in list {
					if marks.insert(s) {
						stack.push(s);
					}
				}
			}
		}
	}
	marks
}

/// The class `c`'s code is generated into, per its own attribute: `ANONYMOUS_CLASS.outer`, else
/// `INLINED.inlineCls`.
fn codegen_link(root: &RootNode, c: ClassId) -> Option<ClassId> {
	let n = &root.arenas.classes[c];
	if let Some(a) = n.get::<AnonymousClassAttr>(&a_type::ANONYMOUS_CLASS) {
		return Some(a.get().get_outer_cls());
	}
	if let Some(a) = n.get::<InlinedAttr>(&a_type::INLINED) {
		return Some(a.get().get_inline_cls());
	}
	None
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

#[cfg(test)]
pub(crate) mod tests {
	//! PORTING.md 27 f(1): the K2 body drop's keep rules and its `Dropped` slot marker.
	use super::*;
	use crate::core::dex::attributes::nodes::anonymous_class_attr::InlineType;
	use crate::core::dex::attributes::nodes::field_replace_attr::FieldReplaceAttr;
	use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
	use crate::core::dex::info::access_info::{AFType, AccessInfo};
	use crate::core::dex::info::{field_info, method_info};
	use crate::core::dex::instructions::args::arg_type::{self, ArgType};
	use crate::core::dex::instructions::args::literal_arg;
	use crate::core::dex::nodes::class_node::add_synthetic_class_root_node_string_int;
	use crate::core::dex::nodes::field_node::FieldNode;
	use crate::ir::context::{MethodBody, Unit};
	use crate::ir::{AttrRef, BodyRef, Epoch, FieldId};
	use crate::java::util::HashSet;
	use crate::java::JList;
	use crate::api::jadx_args::JadxArgs;

	pub(crate) fn cls(root: &mut RootNode, name: &str, parent: Option<ClassId>) -> ClassId {
		let c = add_synthetic_class_root_node_string_int(root, &JStr::from(name), 0);
		if let Some(p) = parent {
			root.arenas.classes[c].parent_class = p;
			ClassNode::add_inner_class(root, p, c);
		}
		c
	}

	/// A method whose readers 1-3 are done (no inline candidate, METHOD_THROWS visited, no
	/// SKIP_MTH_ARGS), so only rules (4) and (5) can keep it.
	pub(crate) fn mth(root: &mut RootNode, c: ClassId, name: &str, ret: ArgType) -> MethodId {
		let ci = ClassNode::get_class_info(root, c);
		let info = method_info::from_details(root, ci, JStr::from(name), JList::new(), ret.clone());
		let m = root.arenas.methods.alloc(MethodNode {
			notification_attr_node: NotificationAttrNode::new(),
			mth_info: info,
			parent_class: c,
			acc_flags: AccessInfo::new(0, AFType::METHOD),
			code_reader: None,
			insns_count: 0,
			no_code: true,
			regs_count: 0,
			args_start_reg: 0,
			loaded: true,
			ret_type: ret,
			arg_types: Some(Box::new([])),
			type_parameters: crate::java::thin_vec::ThinVec::new(),
			use_in: JList::empty_list(),
			unresolved_used: crate::java::thin_vec::ThinVec::new(),
			methods_used: crate::core::dex::nodes::method_node::MethodsUsedLog::new(),
			calls_self: false,
			java_node: None,
			body_epoch: Epoch::default(),
		});
		root.arenas.classes[c].methods.as_mut().expect("methods").add(m);
		let throws: AttrRef<MethodThrowsAttr> = AttrRef::new(MethodThrowsAttr::new_empty());
		throws.get().set_visited(true);
		root.arenas.methods[m].add_attr_i_jadx_attribute(throws.upcast(|a| a as _));
		m
	}

	fn anonymous(root: &mut RootNode, c: ClassId, outer: ClassId) {
		let base = ClassNode::get_type(root, c);
		root.arenas.classes[c].add_attr_i_jadx_attribute(
			AttrRef::new(AnonymousClassAttr::new(outer, base, InlineType::CONSTRUCTOR)).upcast(|a| a as _),
		);
	}

	struct Fixture {
		root: RootNode,
		unit: Unit,
		top: ClassId,
		/// T.run (void): dropped.
		run: MethodId,
		/// T.values (String[]): kept by rule (5).
		values: MethodId,
		/// A = anonymous class of T inlined into the other top X: kept, own attribute.
		a: MethodId,
		/// B = anonymous class of A: kept, inherited from the chain.
		b: MethodId,
		/// C = named inner class of A: kept, inherited from the chain.
		c: MethodId,
		/// D = anonymous class of T inlined into T: dropped.
		d: MethodId,
		/// E = named inner class of T: dropped.
		e: MethodId,
		/// T.f: a field whose FIELD_REPLACE VAR holds a pinned `BodyRef` into T.run.
		field: FieldId,
	}

	#[allow(deprecated)]
	fn fixture() -> Fixture {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let x = cls(&mut root, "p.X", None);
		let top = cls(&mut root, "p.T", None);
		let ca = cls(&mut root, "p.T_1", Some(top));
		anonymous(&mut root, ca, x);
		let cb = cls(&mut root, "p.T_1_1", Some(ca));
		anonymous(&mut root, cb, ca);
		let cc = cls(&mut root, "p.T_1_Named", Some(ca));
		let cd = cls(&mut root, "p.T_2", Some(top));
		anonymous(&mut root, cd, top);
		let ce = cls(&mut root, "p.T_Inner", Some(top));
		let void = arg_type::VOID.clone();
		let run = mth(&mut root, top, "run", void.clone());
		let values = mth(&mut root, top, "values", arg_type::array_arg_type(&arg_type::STRING));
		let a = mth(&mut root, ca, "a", void.clone());
		let b = mth(&mut root, cb, "b", void.clone());
		let c = mth(&mut root, cc, "c", void.clone());
		let d = mth(&mut root, cd, "d", void.clone());
		let e = mth(&mut root, ce, "e", void);
		let ci = ClassNode::get_class_info(&root, top);
		let fi = field_info::from(&mut root, ci, JStr::from("f"), arg_type::INT.clone());
		let fnode = FieldNode::new(&root, top, fi, 0);
		let field = root.arenas.fields.alloc(fnode);
		let mut unit = Unit::new(UnitId(0), top);
		for m in [run, values, a, b, c, d, e] {
			unit.put_body(&mut root.arenas.method_body_slot, m, Some(Box::new(MethodBody::new(Epoch(0)))));
		}
		Fixture { root, unit, top, run, values, a, b, c, d, e, field }
	}

	/// The values `codegen_host_elsewhere` and `keep_rule` give each class / method of the fixture.
	#[test]
	fn k2_keep_rules() {
		let f = fixture();
		let r = &f.root;
		let kind = |m: MethodId| {
			let c = MethodNode::get_parent_class(r, m);
			keep_rule(r, m, codegen_host_elsewhere(r, c, f.top)).unwrap_or(body_drop::KIND_DROP)
		};
		assert_eq!(kind(f.run), body_drop::KIND_DROP);
		assert_eq!(kind(f.values), body_drop::KIND_ARRAY_RET);
		assert_eq!(kind(f.a), body_drop::KIND_HOST_OWN);
		assert_eq!(kind(f.b), body_drop::KIND_HOST_CHAIN);
		assert_eq!(kind(f.c), body_drop::KIND_HOST_CHAIN);
		assert_eq!(kind(f.d), body_drop::KIND_DROP);
		assert_eq!(kind(f.e), body_drop::KIND_DROP);
	}

	/// b4: a nested anonymous class (B) and a named inner class (C) of an anonymous class (A) of the
	/// K2 top that is inlined into another top keep their bodies; b5: a values provider keeps its
	/// body; everything else is dropped, and its slot stays (`has_body`).
	#[test]
	fn k2_drop_keeps_nested_cross_top_and_values_provider() {
		let mut f = fixture();
		f.unit.busy = 1;
		let mut cx = Ctx::new(&mut f.root, &mut f.unit, None);
		drop_completed_bodies(&mut cx, f.top);
		for m in [f.values, f.a, f.b, f.c] {
			assert!(cx.unit.raw_body(cx.root, m).is_some(), "kept");
			assert!(!cx.unit.is_dropped(cx.root, m));
			// A kept body is read as before.
			assert_eq!(cx.body_of(m).epoch, Epoch(0));
		}
		for m in [f.run, f.d, f.e] {
			assert!(cx.unit.is_dropped(cx.root, m), "dropped");
			assert!(cx.unit.raw_body(cx.root, m).is_none());
			assert!(cx.unit.has_body(cx.root, m));
		}
	}

	/// Keep rule (7) (libretube-32.1, `MediaSessionManager$RemoteUserInfoImplBase.<init>`): an
	/// anonymous class that does not declare the called constructor signature makes
	/// InsnGen.inlineAnonymousConstructor resolve it in a superclass (RootNode.deepResolveMethod)
	/// and read its `getArgRegs()` from another top's codegen. The constructors of every class
	/// above a class with exactly one constructor (one that can be marked anonymous, now or on a
	/// reload) are kept, also through a named subclass in between and for a class whose own
	/// anonymous subclass is its inner class. The set is built from `super_class` and the method
	/// lists only: `useIn` does not matter, e.g. after InlineMethods.replaceClsUsage replaced the
	/// anonymous class in its superclass's `useIn` (here `p.Base` lists only `p.X`). Other
	/// methods of those classes, the constructors of a class whose only subclass has two
	/// constructors, and the constructors of a leaf class are dropped.
	#[test]
	#[allow(deprecated)]
	fn k2_keeps_constructors_of_anonymous_superclass() {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let x = cls(&mut root, "p.X", None);
		let base = cls(&mut root, "p.Base", None);
		let mid = cls(&mut root, "p.Mid", None);
		let anon = cls(&mut root, "p.Anon", None);
		let outer = cls(&mut root, "p.Outer", None);
		let outer_anon = cls(&mut root, "p.Outer_1", Some(outer));
		let lone = cls(&mut root, "p.Lone", None);
		let lone_sub = cls(&mut root, "p.LoneSub", None);
		let extend = |root: &mut RootNode, sub: ClassId, sup: ClassId| {
			let t = ClassNode::get_type(root, sup);
			root.arenas.classes[sub].super_class = Some(t);
		};
		extend(&mut root, mid, base);
		extend(&mut root, anon, mid);
		extend(&mut root, outer_anon, outer);
		extend(&mut root, lone_sub, lone);
		// `p.Anon` is not marked (yet): ProcessAnonymous.visit can mark it on a reload.
		anonymous(&mut root, outer_anon, outer);
		// InlineMethods.replaceClsUsage rewrote `p.Base`'s useIn: no subclass is listed.
		root.arenas.classes[base].use_in = JList::from(vec![x]);
		let void = arg_type::VOID.clone();
		let base_init = mth(&mut root, base, "<init>", void.clone());
		let base_run = mth(&mut root, base, "run", void.clone());
		let mid_init = mth(&mut root, mid, "<init>", void.clone());
		mth(&mut root, anon, "<init>", void.clone());
		let outer_init = mth(&mut root, outer, "<init>", void.clone());
		mth(&mut root, outer_anon, "<init>", void.clone());
		let lone_init = mth(&mut root, lone, "<init>", void.clone());
		mth(&mut root, lone_sub, "<init>", void.clone());
		mth(&mut root, lone_sub, "<init>", void.clone());
		let anon_run = mth(&mut root, anon, "run", void);
		root.set_drop_completed_bodies(true);
		for c in [base, mid, outer] {
			assert!(root.is_anon_ctor_ancestor(c));
		}
		for c in [x, anon, outer_anon, lone, lone_sub] {
			assert!(!root.is_anon_ctor_ancestor(c));
		}
		let mut unit = Unit::new(UnitId(0), base);
		for m in [base_init, base_run, mid_init, outer_init, lone_init, anon_run] {
			unit.put_body(&mut root.arenas.method_body_slot, m, Some(Box::new(MethodBody::new(Epoch(0)))));
		}
		unit.busy = 1;
		let mut cx = Ctx::new(&mut root, &mut unit, None);
		for top in [base, mid, outer, lone, anon] {
			drop_completed_bodies(&mut cx, top);
		}
		for m in [base_init, mid_init, outer_init] {
			assert!(!cx.unit.is_dropped(cx.root, m), "kept");
			assert_eq!(cx.body_of(m).epoch, Epoch(0));
		}
		for m in [base_run, lone_init, anon_run] {
			assert!(cx.unit.is_dropped(cx.root, m), "dropped");
		}
	}

	/// The sweep guard: with another `process` of the unit on the stack nothing is dropped.
	#[test]
	fn k2_drop_skipped_when_unit_busy() {
		let mut f = fixture();
		f.unit.busy = 2;
		let mut cx = Ctx::new(&mut f.root, &mut f.unit, None);
		drop_completed_bodies(&mut cx, f.top);
		assert!(!cx.unit.is_dropped(cx.root, f.run));
		assert!(cx.unit.raw_body(cx.root, f.run).is_some());
	}

	/// Keep rule (6): a body pinned at its current epoch (here by a FIELD_REPLACE VAR, as
	/// AnonymousClassVisitor makes it) is not dropped; the `BodyRef` reads it as before.
	#[test]
	fn k2_pinned_current_body_is_kept() {
		let mut f = fixture();
		f.unit.busy = 1;
		let mut cx = Ctx::new(&mut f.root, &mut f.unit, None);
		let run = f.run;
		let arg = literal_arg::make(&mut cx.for_mth(run), 7, Some(arg_type::INT.clone()));
		let epoch = cx.pin_body(run);
		assert!(cx.unit.is_pinned_current(cx.root, run));
		drop_completed_bodies(&mut cx, f.top);
		assert!(!cx.unit.is_dropped(cx.root, run));
		assert!(cx.unit.raw_body(cx.root, run).is_some());
		assert_eq!(cx.with_body_at(run, epoch, |c| literal_arg::LiteralArg::get_literal(c, arg)), 7);
		assert_eq!(cx.body_of(run).epoch, epoch);
		// Unpinned again: the next decision drops it.
		cx.unpin_body(run, epoch);
		assert!(!cx.unit.is_pinned_current(cx.root, run));
		drop_completed_bodies(&mut cx, f.top);
		assert!(cx.unit.is_dropped(cx.root, run));
	}

	/// An unpinned `BodyRef` into a dropped body at its epoch (EnumField.constr_insn, CodeVar
	/// ssa_vars) has no retired copy: `body_at` / `with_body_at` / `with_body_at_view` panic
	/// "dropped body", and `java_try` re-raises it (never the catchable "stale body reference").
	#[test]
	fn k2_unpinned_epoch_read_of_dropped_body_panics() {
		let mut f = fixture();
		f.unit.busy = 1;
		let mut cx = Ctx::new(&mut f.root, &mut f.unit, None);
		let run = f.run;
		let epoch = cx.body_of(run).epoch;
		drop_completed_bodies(&mut cx, f.top);
		assert!(cx.unit.is_dropped(cx.root, run));
		let expect_dropped = |r: std::thread::Result<()>| {
			let p = r.expect_err("a read of a dropped body panics");
			let msg = p.downcast_ref::<String>().cloned().unwrap_or_default();
			assert!(msg.starts_with("dropped body: p.T.run"), "{}", msg);
		};
		expect_dropped(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
			let _ = cx.body_at(run, epoch);
		})));
		expect_dropped(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
			let _ = java_try(|| {
				cx.with_body_at_view(run, epoch, |c| {
					let _ = c.body().epoch;
				});
				Ok(())
			});
		})));
		expect_dropped(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
			let _ = java_try(|| {
				cx.with_body_at(run, epoch, |c| {
					let _ = c.body().epoch;
				});
				Ok(())
			});
		})));
		// The marker survives the failed reads.
		assert!(cx.unit.is_dropped(cx.root, run));
	}

	/// A pinned `BodyRef` into a dropped body (only reachable when a body is dropped while pinned,
	/// which rule (6) prevents in `drop_completed_bodies`; `Unit::drop_body` itself allows it) is
	/// read from the retired copy through `body_at` / `with_body_at`, as InsnGen.instanceField
	/// does, without a panic; afterwards the slot is still dropped.
	#[test]
	fn k2_pinned_body_ref_read_through_body_at() {
		let mut f = fixture();
		f.unit.busy = 1;
		let mut cx = Ctx::new(&mut f.root, &mut f.unit, None);
		let run = f.run;
		let arg = literal_arg::make(&mut cx.for_mth(run), 7, Some(arg_type::INT.clone()));
		let epoch = cx.pin_body(run);
		cx.root.arenas.fields[f.field]
			.add_attr_i_jadx_attribute(AttrRef::new(FieldReplaceAttr::new_insn_arg(BodyRef { mth: run, epoch, id: arg })).upcast(|a| a as _));
		cx.unit.drop_body(&mut cx.root.arenas.method_body_slot, run);
		assert!(cx.unit.is_dropped(cx.root, run));
		let var_ref = cx.root.arenas.fields[f.field]
			.get::<FieldReplaceAttr>(&a_type::FIELD_REPLACE)
			.expect("FIELD_REPLACE")
			.get_ref()
			.get_var_ref();
		// `body()` of a view with an epoch reads `body_at`.
		let n = cx.with_body_at_view(var_ref.mth, var_ref.epoch, |c| {
			assert_eq!(c.body().epoch, epoch);
			c.body().args.len()
		});
		assert_eq!(n, 1);
		assert_eq!(cx.body_at(var_ref.mth, var_ref.epoch).epoch, epoch);
		let lit = cx.with_body_at(var_ref.mth, var_ref.epoch, |c| literal_arg::LiteralArg::get_literal(c, var_ref.id));
		assert_eq!(lit, 7);
		// The marker is back after `with_body_at`.
		assert!(cx.unit.is_dropped(cx.root, run));
		assert!(cx.unit.raw_body(cx.root, run).is_none());
		let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cx.body_of(run).epoch));
		assert!(r.is_err());
	}

	/// A lookup of a dropped body panics with "dropped body", and `java_try` re-raises it instead of
	/// turning it into a Java exception.
	#[test]
	fn k2_dropped_body_lookup_panics() {
		let mut f = fixture();
		f.unit.busy = 1;
		let mut cx = Ctx::new(&mut f.root, &mut f.unit, None);
		drop_completed_bodies(&mut cx, f.top);
		let run = f.run;
		let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cx.unit.body(cx.root, run).is_some()));
		let msg = r.expect_err("body() of a dropped body panics");
		let msg = msg.downcast_ref::<String>().cloned().unwrap_or_default();
		assert!(msg.starts_with("dropped body: p.T.run"), "{}", msg);
		let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cx.unit.body_mut(cx.root, run).is_some()));
		assert!(r.is_err());
		let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
			java_try(|| {
				let _ = MethodNode::get_basic_blocks(&cx, run);
				Ok(())
			})
			.is_err()
		}));
		assert!(r.is_err(), "java_try must re-raise, not catch");
		// A put (unload / load) replaces the dropped slot.
		cx.unit.replace_body(&mut cx.root.arenas.method_body_slot, run, None);
		assert!(!cx.unit.is_dropped(cx.root, run));
		assert!(cx.unit.body(cx.root, run).is_none());
	}

	/// Audit: an epoch-accessor read of a would-be-dropped body that no holder pinned at that epoch
	/// (it would panic after a real drop) is recorded as a dropped-body read, through `body_at`,
	/// `with_body_at_view` and `with_body_at` alike.
	#[test]
	fn k2_audit_records_unpinned_epoch_read() {
		for how in 0..3 {
			let mut f = fixture();
			let mut cx = Ctx::new(&mut f.root, &mut f.unit, None);
			let run = f.run;
			let epoch = cx.body_of(run).epoch;
			cx.unit.mark_body(cx.root, run, body_drop::KIND_DROP);
			// Process-wide counters, other tests may add to them too: only an increase is asserted.
			let before = body_drop::dropped_reads();
			match how {
				0 => assert_eq!(cx.body_at(run, epoch).epoch, epoch),
				1 => assert_eq!(cx.with_body_at_view(run, epoch, |c| c.body().epoch), epoch),
				_ => assert_eq!(cx.with_body_at(run, epoch, |c| c.body().epoch), epoch),
			}
			assert!(body_drop::dropped_reads() > before, "unpinned epoch read {} recorded", how);
			assert!(cx.unit.raw_body(cx.root, run).is_some());
		}
	}

	/// `JADX_DROP_AUDIT=1` marks instead of dropping: a marked body stays loaded for every reader
	/// (recorded by `body_drop::marked_read`), keeps its mark across `with_body_at`, and a put
	/// (unload / load) clears the mark and hands the body back.
	#[test]
	fn k2_audit_mark_keeps_body_readable() {
		// (The epoch reads below are pinned, so `Unit::epoch_read` records nothing; the read
		// counters are process-wide statistics and not asserted on.)
		let mut f = fixture();
		let mut cx = Ctx::new(&mut f.root, &mut f.unit, None);
		let run = f.run;
		let arg = literal_arg::make(&mut cx.for_mth(run), 9, Some(arg_type::INT.clone()));
		let epoch = cx.pin_body(run);
		cx.unit.mark_body(cx.root, run, body_drop::KIND_DROP);
		assert!(!cx.unit.is_dropped(cx.root, run));
		assert!(cx.unit.raw_body(cx.root, run).is_some());
		assert_eq!(literal_arg::LiteralArg::get_literal(&cx.for_mth(run), arg), 9);
		assert!(cx.unit.body_mut(cx.root, run).is_some());
		assert_eq!(cx.body_at(run, epoch).epoch, epoch);
		assert_eq!(cx.with_body_at(run, epoch, |c| literal_arg::LiteralArg::get_literal(c, arg)), 9);
		// Still marked, still readable; the sweep sees it as loaded.
		assert_eq!(cx.body_of(run).epoch, epoch);
		// (`arg` is held by no traced holder, so the sweep frees it as it would unmarked.)
		cx.unit.sweep(cx.root);
		assert_eq!(cx.body_of(run).epoch, epoch);
		assert!(cx.unit.raw_body(cx.root, run).is_some());
		let old = cx.unit.put_body(&mut cx.root.arenas.method_body_slot, run, None);
		assert_eq!(old.map(|b| b.epoch), Some(epoch));
		assert!(cx.unit.body(cx.root, run).is_none());
	}

	/// PORTING.md 31 a M1: after every body of a unit was K2-dropped, the sweep that follows
	/// (`retained_unit`) frees the unit's CodeVars, as `MethodNode.unload` does
	/// (`reset_code_vars_if_no_body`); the next CodeVar gets the ID it would have got before (IDs
	/// continue, identity-hash order is unchanged).
	#[test]
	fn m1_code_vars_freed_when_every_body_dropped() {
		use crate::core::dex::instructions::args::code_var::CodeVar;
		let mut f = fixture();
		f.unit.busy = 1;
		let mths = [f.run, f.values, f.a, f.b, f.c, f.d, f.e];
		let mut cx = Ctx::new(&mut f.root, &mut f.unit, None);
		let c0 = CodeVar::new(&mut cx);
		let c1 = CodeVar::new(&mut cx);
		assert_eq!((c0.0, c1.0), (0, 1));
		for m in mths {
			cx.unit.drop_body(&mut cx.root.arenas.method_body_slot, m);
		}
		retained_unit(&mut cx, 1);
		assert!(cx.unit.code_vars.is_empty());
		assert_eq!(cx.unit.code_vars.base(), 2);
		assert!(cx.unit.code_vars.try_get(c0).is_none());
		assert_eq!(CodeVar::new(&mut cx).0, 2);
	}

	/// PORTING.md 31 a M1: CodeVars stay while one body is still loaded, or while an `InsnTree`
	/// holds one of them (`escaped_code_vars`), as before.
	#[test]
	fn m1_code_vars_kept_when_body_loaded_or_escaped() {
		use crate::core::dex::instructions::args::code_var::CodeVar;
		let mut f = fixture();
		f.unit.busy = 1;
		let mths = [f.run, f.values, f.a, f.b, f.c, f.d, f.e];
		let mut cx = Ctx::new(&mut f.root, &mut f.unit, None);
		let c0 = CodeVar::new(&mut cx);
		cx.unit.mark_code_var_escaped(c0);
		for m in mths {
			cx.unit.drop_body(&mut cx.root.arenas.method_body_slot, m);
		}
		retained_unit(&mut cx, 1);
		assert_eq!(cx.unit.code_vars.len(), 1);
		assert!(cx.unit.code_vars.try_get(c0).is_some());
	}
}
