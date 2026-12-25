// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/RootNode.java

use std::borrow::Cow;

use jadx_input_api::api::plugins::input::data::i_class_data::IClassData;
use jadx_input_api::api::plugins::input::i_code_loader::ICodeLoader;

use crate::api::decompilation_mode::DecompilationMode;
use crate::api::i_code_cache::ICodeCache;
use crate::api::i_code_writer::ICodeWriter;
use crate::api::impl_::passes::decompile_pass_wrapper::DecompilePassWrapper;
use crate::api::impl_::passes::prepare_pass_wrapper::PreparePassWrapper;
use crate::api::jadx_args::JadxArgs;
use crate::api::jadx_decompiler::JadxDecompiler;
use crate::api::plugins::pass::jadx_pass::JadxPass;
use crate::api::plugins::pass::types::jadx_decompile_pass::{self, JadxDecompilePass};
use crate::api::plugins::pass::types::jadx_pass_type::JadxPassType;
use crate::api::plugins::pass::types::jadx_prepare_pass::{self, JadxPreparePass};
use crate::api::resource_file::ResourceFile;
use crate::api::resource_type::ResourceType;
use crate::api::resources_loader::{self, ResourcesLoader};
use crate::core::clsp::clsp_graph::ClspGraph;
use crate::core::dex::attributes::attribute_storage::AttributeStorage;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info::{self, ClassInfo};
use crate::core::dex::info::const_storage::ConstStorage;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::info::info_storage::InfoStorage;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::info::package_info::PackageInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType, WildcardBound};
use crate::core::dex::nodes::class_node::{self, ClassNode};
use crate::core::dex::nodes::i_code_data_update_listener::ICodeDataUpdateListener;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::package_node::PackageNode;
use crate::core::dex::nodes::utils::method_utils::MethodUtils;
use crate::core::dex::nodes::utils::select_from_duplicates;
use crate::core::dex::nodes::utils::type_utils::TypeUtils;
use crate::core::dex::visitors::depth_traversal;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::typeinference::type_compare::TypeCompare;
use crate::core::dex::visitors::typeinference::type_update::TypeUpdate;
use crate::core::export::gradle_info_storage::GradleInfoStorage;
use crate::core::jadx;
use crate::core::process_class::ProcessClass;
use crate::core::utils::cache_storage::CacheStorage;
use crate::core::utils::debug_checks;
use crate::core::utils::errors_counter::{self, ErrorsCounter};
use crate::core::utils::exceptions::jadx_runtime_exception;
use crate::core::utils::pass_merge::PassMerge;
use crate::core::utils::string_utils::StringUtils;
use crate::core::utils::utils;
use crate::core::utils::android::android_resources_utils;
use crate::core::xmlgen::i_res_table_parser::IResTableParser;
use crate::core::xmlgen::manifest_attributes::ManifestAttributes;
use crate::core::xmlgen::resource_storage::ResourceStorage;
use crate::core::xmlgen::entry::resource_entry::ResourceEntry;
use crate::core::xmlgen::entry::values_parser::ValuesParser;
use crate::ir::process_record::ProcessRecords;
use crate::ir::context::{Ctx, RootArenas, Unit};
use crate::ir::{Arena, ChunkArena, IdBitSet, IdVec, ClassId, ClassInfoId, FieldId, FieldInfoId, MethodId, MethodInfoId, PackageId, Shared, UnitId};
use crate::java::object::{JavaObject, ObjectIdentity};
use crate::ir::shared::{SharedRef, WeakShared};
use crate::java::exceptions::{self, java_try, JavaThrowable, EXCEPTION, ILLEGAL_STATE_EXCEPTION, RUNTIME_EXCEPTION};
use crate::java::io::InputStream;
use crate::java::list::ArrayListItr;
use crate::java::util::{HashMap, HashSet};
use crate::java::{JList, JResult, JStr, JStrBuilder, JavaHash};
use crate::java::lang::System;

/// Java `HashMap<ClassInfo, ..>` key (`clsMap`, `Collectors.groupingBy(ClassNode::getClassInfo)`):
/// the fields `ClassInfo.equals` / `hashCode` read (`this == obj`, then `type.equals`; hash =
/// `type.hashCode()`). `ClassInfo.type` is final, so the key never changes while held.
struct ClassInfoKey {
	id: ClassInfoId,
	type_: ArgType,
}

impl ClassInfoKey {
	fn of(root: &RootNode, id: ClassInfoId) -> ClassInfoKey {
		ClassInfoKey { id, type_: ClassInfo::get_type(root, id).clone() }
	}
}

impl PartialEq for ClassInfoKey {
	fn eq(&self, o: &ClassInfoKey) -> bool {
		if self.id == o.id {
			return true;
		}
		self.type_ == o.type_
	}
}

impl Eq for ClassInfoKey {}

impl JavaHash for ClassInfoKey {
	fn java_hash(&self) -> i32 {
		self.type_.java_hash()
	}
}

/// Java `public class RootNode`.
///
/// Root-scope owner (PORTING.md "Object graph and ownership"): `arenas` (not a Java field, see
/// `ir/context.rs` `RootArenas`) holds every root object; `units` (not a Java field) holds the
/// decompilation units that `Ctx::with_unit` checks out via `take_unit` / `put_unit`.
pub struct RootNode {
	/// Not a Java field: storage for every root-scope object (`ir/context.rs`).
	pub arenas: RootArenas,
	/// Not a Java field: decompilation units; `None` while checked out into a `Ctx`.
	units: Arena<UnitId, Option<Unit>>,
	/// Not a Java field: top-level `ClassNode` -> its decompilation unit (`get_class_unit`).
	class_units: crate::java::util::FxHashMap<ClassId, UnitId>,
	/// Not a Java field: top-level class -> the top-level class whose unit it joined through an
	/// `InlinedAttr` edge (`ClassNode.addInlinedClass` -> `link_units`; inlined side -> outer side,
	/// see `unit_top_class`).
	unit_links: crate::java::util::FxHashMap<ClassId, ClassId>,
	/// Not a Java field: the reverse of `unit_links` (outer side -> the inlined-side top-level
	/// classes linked to it), for `unit_member_tops` (PORTING.md 25 L1).
	unit_link_sources: crate::java::util::FxHashMap<ClassId, Vec<ClassId>>,
	/// Not a Java field: unit -> the top-level classes that became top-level after the unit was
	/// allocated and whose classes may hold references into its bodies
	/// (`keep_class_unit_on_top_change`), for `unit_member_tops` (PORTING.md 25 L1).
	unit_extra_tops: crate::java::util::FxHashMap<UnitId, Vec<ClassId>>,

	/// Java shares this object with `JadxDecompiler` (`decompiler.getArgs()`; a later
	/// `getArgs().setCodeData(..)` is read by `notifyCodeDataListeners`) → `Shared` (rule 13h).
	args: Shared<JadxArgs>,
	errors_counter: ErrorsCounter,
	string_utils: StringUtils,
	const_values: ConstStorage,
	info_storage: InfoStorage,
	cache_storage: CacheStorage,
	type_update: TypeUpdate,
	/// `None` until Java's assignment line: `new MethodUtils(this)` receives `this` during
	/// construction (PORTING.md resolved question 13c).
	method_utils: Option<MethodUtils>,
	type_utils: TypeUtils,
	attributes: AttributeStorage,

	code_data_update_listeners: Vec<Box<dyn ICodeDataUpdateListener>>,
	gradle_info_storage: GradleInfoStorage,

	/// Java `Map<ClassInfo, ClassNode> clsMap = new HashMap<>()`: keyed by `ClassInfo.equals`.
	cls_map: HashMap<ClassInfoKey, ClassId>,
	/// Not Java: answers of `resolve_class_class_info` by `ClassInfoId` (outer `None`: not asked
	/// yet). A `ClassInfo`'s type (the key) is final; `cls_map_insert` clears it.
	cls_by_info: std::cell::RefCell<Vec<Option<Option<ClassId>>>>,
	raw_cls_map: HashMap<JStr, ClassId>,
	classes: Vec<ClassId>,

	pkg_map: HashMap<JStr, PackageId>,
	packages: Vec<PackageId>,

	pre_decompile_passes: Vec<Shared<dyn IDexTreeVisitor>>,
	process_classes: ProcessClass,

	clsp: Option<ClspGraph>,
	app_package: Option<JStr>,
	app_res_class: Option<ClassId>,

	/// Optional decompiler reference
	///
	/// Back-reference to the owner (`JadxDecompiler.root`): `WeakShared`, upgraded on each use
	/// (PORTING.md resolved question 13b; OWNERSHIP.tsv `Option<JadxDecompiler>` `borrowed?`).
	decompiler: Option<WeakShared<JadxDecompiler>>,

	/// Stored by Java callees (`BinaryXMLParser.manifestAttributes`, `ResXmlGen`) → `Shared` from
	/// its `new` (PORTING.md resolved question 13h).
	manifest_attributes: Option<Shared<ManifestAttributes>>,

	/// Not a Java field: `Object.hashCode()` identity (`InMemoryUsageInfoCache` compares
	/// `root.hashCode()`; PORTING.md "Identity hash of non-arena objects").
	java_identity: ObjectIdentity,

	/// Not a Java field (PORTING.md 27): the K2 body drop is enabled (`ir/body_drop.rs`). Off by
	/// default; set only by the CLI batch save, where no class is generated twice.
	drop_completed_bodies: bool,

	/// Not a Java field (PORTING.md 27 d(7)): while the K2 body drop is enabled, the classes whose
	/// constructors a possible anonymous subclass can resolve to
	/// (`process_class::anonymous_ctor_ancestors`), and the class count when it was built. Built
	/// once from structural data when the drop is enabled; a class ID past the count is kept.
	anon_ctor_ancestors: Option<(IdBitSet<ClassId>, usize)>,

	/// Not a Java field: what processing each class left for other classes to read
	/// (`ir/process_record.rs`). Written only while the K2 body drop is enabled.
	pub process_records: ProcessRecords,
}

crate::java_object!(RootNode, "jadx.core.dex.nodes.RootNode", identity = java_identity);

impl RootNode {
	/// Java `public RootNode(JadxDecompiler decompiler)`.
	///
	/// `decompiler_now`: the same decompiler, borrowed by the caller (`JadxDecompiler.load` runs
	/// under its own guard; resolved question 13e).
	pub fn new_jadx_decompiler(decompiler: Shared<JadxDecompiler>, decompiler_now: &JadxDecompiler) -> RootNode {
		// JAVA: this(decompiler, decompiler.getArgs());
		let args: Shared<JadxArgs> = decompiler_now.get_args_handle();
		RootNode::new_jadx_decompiler_jadx_args(Some(decompiler.downgrade()), args)
	}

	/// Deprecated. Prefer `RootNode(JadxDecompiler)`
	#[deprecated]
	pub fn new_jadx_args(args: JadxArgs) -> RootNode {
		RootNode::new_jadx_decompiler_jadx_args(None, Shared::new(args))
	}

	/// Java `private RootNode(@Nullable JadxDecompiler decompiler, JadxArgs args)`.
	fn new_jadx_decompiler_jadx_args(decompiler: Option<WeakShared<JadxDecompiler>>, args: Shared<JadxArgs>) -> RootNode {
		// field initializers (Java runs them before the constructor body)
		let errors_counter = ErrorsCounter::default();
		let info_storage = InfoStorage::new();
		let cache_storage = CacheStorage::new();
		let attributes = AttributeStorage::new();
		let code_data_update_listeners: Vec<Box<dyn ICodeDataUpdateListener>> = Vec::new();
		let gradle_info_storage = GradleInfoStorage::new();
		let cls_map: HashMap<ClassInfoKey, ClassId> = HashMap::new();
		let raw_cls_map: HashMap<JStr, ClassId> = HashMap::new();
		let classes: Vec<ClassId> = Vec::new();
		let pkg_map: HashMap<JStr, PackageId> = HashMap::new();
		let packages: Vec<PackageId> = Vec::new();

		// constructor body
		let pre_decompile_passes: Vec<Shared<dyn IDexTreeVisitor>> = jadx::get_pre_decompile_passes_list().into_items();
		let process_classes = ProcessClass::new(jadx::get_passes_list(&args.get_ref()).into_items());
		let string_utils = StringUtils::new(&args.get_ref());
		let const_values = ConstStorage::new(&args.get_ref());
		// JAVA: new TypeUpdate(this) — the ported TypeUpdate::new takes no root (OWNERSHIP.tsv
		// `/*&RootNode param*/`).
		let type_update = TypeUpdate::new();
		// JAVA: new MethodUtils(this) — assigned below once `this` exists (resolved question 13c).
		// JAVA: new TypeUtils(this) — the ported TypeUtils::new takes no root.
		let type_utils = TypeUtils::new();
		let mut root = RootNode {
			arenas: RootArenas {
				classes: ChunkArena::new(),
				methods: ChunkArena::new(),
				fields: ChunkArena::new(),
				packages: Arena::new(),
				class_infos: Arena::new(),
				method_infos: ChunkArena::new(),
				field_infos: ChunkArena::new(),
				clsp_classes: Arena::new(),
				clsp_methods: Arena::new(),
				method_body_slot: IdVec::new(),
				class_raw_name: IdVec::new(),
				method_details_attr: IdVec::new(),
				clsp_method_details_attr: IdVec::new(),
			},
			units: Arena::new(),
			class_units: Default::default(),
			unit_links: Default::default(),
			unit_link_sources: Default::default(),
			unit_extra_tops: Default::default(),
			args,
			errors_counter,
			string_utils,
			const_values,
			info_storage,
			cache_storage,
			type_update,
			method_utils: None,
			type_utils,
			attributes,
			code_data_update_listeners,
			gradle_info_storage,
			cls_map,
			cls_by_info: Default::default(),
			raw_cls_map,
			classes,
			pkg_map,
			packages,
			pre_decompile_passes,
			process_classes,
			clsp: None,
			app_package: None,
			app_res_class: None,
			decompiler,
			manifest_attributes: None,
			java_identity: ObjectIdentity::new(),
			drop_completed_bodies: false,
			anon_ctor_ancestors: None,
			process_records: ProcessRecords::default(),
		};
		// JAVA: this.methodUtils = new MethodUtils(this);
		let method_utils = MethodUtils::new(&root);
		root.method_utils = Some(method_utils);
		root
	}

	/// Not a Java member: `Ctx::with_unit` (ir/context.rs) checks a unit out of the root.
	/// Checking out a unit that is already out is Java's re-entry deadlock.
	pub fn take_unit(&mut self, unit: UnitId) -> Unit {
		match self.units[unit].take() {
			Some(u) => u,
			None => exceptions::throw(JavaThrowable::new(&ILLEGAL_STATE_EXCEPTION, "Unit already checked out")),
		}
	}

	/// Not a Java member: returns a unit checked out by `take_unit`.
	pub fn put_unit(&mut self, unit: Unit) {
		let id = unit.id;
		self.units[id] = Some(unit);
	}

	/// Not a Java member (PORTING.md 27): enable or disable the K2 body drop
	/// (`ir/body_drop.rs`). Only a caller that never generates a completed class again may enable
	/// it: the CLI batch save (`JadxDecompiler.save` with a NoOp code cache and no `getCode`
	/// afterwards). API and plugin use must leave it off: regenerating a class whose bodies were
	/// dropped panics.
	pub fn set_drop_completed_bodies(&mut self, enabled: bool) {
		self.drop_completed_bodies = enabled;
		self.process_records.clear();
		self.anon_ctor_ancestors = if enabled {
			Some((crate::core::process_class::anonymous_ctor_ancestors(self), self.arenas.classes.len()))
		} else {
			None
		};
	}

	/// Not a Java member (PORTING.md 27 d(7)): whether a possible anonymous subclass of `cls` can
	/// resolve a constructor of `cls` (`anon_ctor_ancestors`). True (keep) when the drop is not
	/// enabled or `cls` was created after the set was built.
	pub fn is_anon_ctor_ancestor(&self, cls: ClassId) -> bool {
		match &self.anon_ctor_ancestors {
			Some((set, len)) => cls.0 as usize >= *len || set.contains(cls),
			None => true,
		}
	}

	/// Not a Java member (PORTING.md 27): whether the K2 body drop is enabled.
	pub fn is_drop_completed_bodies(&self) -> bool {
		self.drop_completed_bodies
	}

	/// Not a Java member: read access to a unit held by root (`None` while it is checked out).
	pub fn peek_unit(&self, unit: UnitId) -> Option<&Unit> {
		self.units[unit].as_ref()
	}

	/// Not a Java member: whether `unit` is currently held by root (not checked out into a Ctx).
	pub fn is_unit_available(&self, unit: UnitId) -> bool {
		self.units[unit].is_some()
	}

	/// Not a Java member: the decompilation unit of `cls` (PORTING.md "Object graph and
	/// ownership": a unit is a top-level class with its inner/anonymous/lambda classes, Java's lock
	/// unit `cls.getTopParentClass()`). The unit is allocated on first request for its top-level
	/// class and reused afterwards; its bodies start empty (`MethodNode.load` fills them).
	/// A class whose top parent changes after its unit was allocated keeps using the unit of the
	/// top parent at lookup time (bodies loaded earlier stay in the old unit).
	///
	/// A class inlined into a class of another top-level class (`ClassNode.addInlinedClass`)
	/// joins the unit of the class it is inlined into (see `unit_top_class`): Java's codegen of the
	/// outer class reads the inlined class's loaded method bodies directly (`InsnGen`
	/// `inlineAnonymousConstructor` → `getArgRegs`) and shares `CodeVar`s with them, which needs
	/// both in one unit.
	pub fn get_class_unit(&mut self, cls: ClassId) -> UnitId {
		let top: ClassId = self.unit_top_class(cls);
		if let Some(&id) = self.class_units.get(&top) {
			return id;
		}
		let id: UnitId = self.units.alloc_with(|id| Some(Unit::new(id, top)));
		self.class_units.insert(top, id);
		id
	}

	/// Not a Java member: the class whose unit holds `cls`: its top parent class, followed along
	/// the `link_units` edges (inlined side -> outer side) to the end of the chain.
	///
	/// Links can be added after bodies are loaded (`EnumVisitor` in the decompile stage, `InsnGen`
	/// at codegen, `ProcessAnonymous` on reload), so a link must never change the unit of the outer
	/// class: only the inlined class's group is re-keyed onto the outer group's existing unit.
	pub fn unit_top_class(&self, cls: ClassId) -> ClassId {
		let mut top: ClassId = ClassNode::get_top_parent_class(self, cls);
		// `link_units` never closes a cycle, so this walk terminates.
		while let Some(&next) = self.unit_links.get(&top) {
			top = next;
		}
		top
	}

	/// Not a Java member: records that `cls` is inlined into `outer` (`ClassNode.addInlinedClass`):
	/// the group of `cls`'s top-level class joins the unit of `outer`'s group (see `unit_top_class`).
	/// No-op when both are already in one group (also for an inline cycle seen from the other side).
	pub fn link_units(&mut self, outer: ClassId, cls: ClassId) {
		let outer_top: ClassId = self.unit_top_class(outer);
		let cls_top: ClassId = self.unit_top_class(cls);
		if outer_top == cls_top {
			return;
		}
		self.unit_links.insert(cls_top, outer_top);
		self.unit_link_sources.entry(outer_top).or_default().push(cls_top);
	}

	/// Not a Java member (PORTING.md 25 L1): pushes onto `out` every top-level class whose classes
	/// may belong to, or hold references into the bodies of, the unit `unit` with top `top`: `top`,
	/// the tops recorded for `unit` by `keep_class_unit_on_top_change`, and, transitively, every
	/// top linked into one of these (`link_units`). May push duplicates.
	pub fn unit_member_tops(&self, unit: UnitId, top: ClassId, out: &mut Vec<ClassId>) {
		let start = out.len();
		out.push(top);
		if let Some(extra) = self.unit_extra_tops.get(&unit) {
			out.extend_from_slice(extra);
		}
		let mut k = start;
		while k < out.len() {
			let t = out[k];
			k += 1;
			if let Some(src) = self.unit_link_sources.get(&t) {
				// `link_units` never closes a cycle, so this walk terminates.
				out.extend_from_slice(src);
			}
		}
	}

	/// Not a Java member: ClassId -> UnitId lookup (resolves the top-level parent class and maps it
	/// to its Unit, allocating the unit on first request, see `get_class_unit`). Callers whose
	/// method bodies live in another unit do
	/// `let u = cx.root.unit_of_class(cls); cx.with_unit(u, |cx| ...)`.
	pub fn unit_of_class(&mut self, cls: ClassId) -> UnitId {
		self.get_class_unit(cls)
	}

	/// Not a Java member: `cls` changed its top parent (`ClassNode.notInner`) and now resolves to
	/// the unit top `new_top` instead of `old_top`. Java keeps every loaded method body on its
	/// `MethodNode`, so bodies loaded before the change (the class, its inner classes, classes
	/// inlined into it) must stay reachable: the new top keeps the old top's unit, if one was
	/// allocated and the new top has none yet.
	pub fn keep_class_unit_on_top_change(&mut self, old_top: ClassId, new_top: ClassId) {
		if old_top == new_top {
			return;
		}
		if let Some(&id) = self.class_units.get(&old_top) {
			self.class_units.entry(new_top).or_insert(id);
			// The bodies loaded in `id` before the change stay there, also when `new_top` already
			// had a unit: the classes of `new_top` stay roots of `id`'s sweep (`unit_member_tops`).
			self.unit_extra_tops.entry(id).or_default().push(new_top);
		}
	}

	/// Not a Java member: run `f` with the unit holding `cls` checked out (Java calls class
	/// methods that touch method bodies directly on the `ClassNode`). The unit is put back even
	/// when `f` throws (the throw then continues unwinding).
	pub fn with_class_unit<R>(&mut self, cls: ClassId, f: impl FnOnce(&mut Ctx<'_>) -> R) -> R {
		let unit_id: UnitId = self.get_class_unit(cls);
		let mut unit = self.take_unit(unit_id);
		let r = java_try(|| Ok(f(&mut Ctx::new(&mut *self, &mut unit, None))));
		self.put_unit(unit);
		match r {
			Ok(v) => v,
			Err(e) => exceptions::throw(e),
		}
	}

	pub fn init(&mut self) {
		if self.args.get_ref().is_deobfuscation_on() || !self.args.get_ref().get_rename_flags().is_empty() {
			let alias_provider = self.args.get_ref().get_alias_provider();
			alias_provider.get().init(self);
		}
		if self.args.get_ref().is_deobfuscation_on() {
			let rename_condition = self.args.get_ref().get_rename_condition();
			rename_condition.get().init(self);
		}
	}

	pub fn load_classes(&mut self, loaded_inputs: &[Shared<dyn ICodeLoader>]) {
		for code_loader in loaded_inputs {
			code_loader.get().visit_classes(&mut |cls: Shared<dyn IClassData>| {
				let r = java_try(|| {
					let cls_node = ClassNode::new_root_node_i_class_data(&mut *self, cls.clone());
					self.add_class_node(cls_node);
					Ok(())
				});
				match r {
					Ok(()) => {}
					Err(e) if e.is_instance_of(&EXCEPTION) => {
						self.add_dummy_class(&cls, e);
					}
					Err(e) => exceptions::throw(e),
				}
				utils::check_thread_interrupt();
			});
		}
	}

	pub fn finish_class_load(&mut self) {
		if self.classes.len() != self.cls_map.len() {
			// class name duplication detected
			self.fix_duplicated_classes();
		}
		self.classes = self.cls_map.values().copied().collect();

		// print stats for loaded classes
		let mut mth_count: i32 = 0;
		for &c in self.classes.iter() {
			mth_count = mth_count.wrapping_add(ClassNode::get_methods(self, c).len() as i32);
		}
		let mut insns_count: i32 = 0;
		for &c in self.classes.iter() {
			for &m in ClassNode::get_methods(self, c).iter() {
				insns_count = insns_count.wrapping_add(MethodNode::get_insns_count(self, m));
			}
		}
		tracing::info!(
			"Loaded classes: {}, methods: {}, instructions: {}",
			self.classes.len(),
			mth_count,
			insns_count
		);

		// sort classes by name, expect top classes before inner
		let mut classes = std::mem::take(&mut self.classes);
		classes.sort_by(|a, b| ClassNode::get_raw_name(self, *a).java_cmp(&ClassNode::get_raw_name(self, *b)));
		self.classes = classes;

		if self.args.get_ref().is_move_inner_classes() {
			// detect and move inner classes
			self.init_inner_classes();
		}
		// sort packages
		let mut packages = std::mem::take(&mut self.packages);
		packages.sort_by(|a, b| PackageNode::compare_to(self, *a, *b));
		self.packages = packages;
	}

	fn add_dummy_class(&mut self, class_data: &Shared<dyn IClassData>, exc: JavaThrowable) {
		let r = java_try(|| {
			let type_str: JStr = class_data.get().get_type();
			let mut name: Option<JStr> = None;
			match java_try(|| {
				let cls_info = class_info::from_name(&mut *self, &type_str);
				// JAVA: if (clsInfo != null) — always true: ClassInfo.fromName never returns null
				Ok(ClassInfo::get_short_name(self, cls_info))
			}) {
				Ok(short_name) => {
					name = Some(short_name);
				}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					tracing::error!(error = %e, "Failed to get name for class with type {}", type_str);
				}
				Err(e) => exceptions::throw(e),
			}
			let name: JStr = match name {
				Some(n) if !n.is_empty() => n,
				_ => {
					let mut sb = JStrBuilder::new();
					sb.append_str("CLASS_").append(&type_str);
					sb.build()
				}
			};
			let access_flags = class_data.get().get_access_flags();
			let cls_node = class_node::add_synthetic_class_root_node_string_int(&mut *self, &name, access_flags);
			errors_counter::error(&mut *self, cls_node, JStr::from("Load error"), Some(exc.clone()));
			Ok(())
		});
		match r {
			Ok(()) => {}
			Err(inner_exc) if inner_exc.is_instance_of(&EXCEPTION) => {
				// JAVA: logs `exc` (the load error), not `innerExc`
				tracing::error!(
					error = %exc,
					"Failed to load class from file: {}",
					class_data.get().get_input_file_name()
				);
			}
			Err(inner_exc) => exceptions::throw(inner_exc),
		}
	}

	fn fix_duplicated_classes(&mut self) {
		// Collectors.groupingBy(ClassNode::getClassInfo) -> HashMap<ClassInfo, List<ClassNode>>
		let mut groups: HashMap<ClassInfoKey, JList<ClassId>> = HashMap::new();
		for &cls in self.classes.iter() {
			let key = ClassInfoKey::of(self, ClassNode::get_class_info(self, cls));
			groups.compute_if_absent(key, |_| JList::new()).add(cls);
		}
		let entries: Vec<(ClassInfoId, JList<ClassId>)> = groups
			.iter()
			.filter(|(_, v)| v.len() > 1)
			.map(|(k, v)| (k.id, v.clone()))
			.collect();
		for (cls_info, dup_cls_list) in entries {
			let selected_cls: ClassId =
				select_from_duplicates::process(self, &dup_cls_list).expect("NPE: SelectFromDuplicates.process");

			// keep only selected class in classes maps
			let key = ClassInfoKey::of(self, cls_info);
			self.cls_map_insert(key, selected_cls);
			let raw_name = ClassNode::get_raw_name(self, selected_cls);
			self.raw_cls_map.insert(raw_name, selected_cls);

			let selected_source: Option<JStr> = ClassNode::get_input_file_name(self, selected_cls);
			let mut source_names: Vec<JStr> = dup_cls_list
				.iter()
				.map(|c| ClassNode::get_input_file_name(self, *c).expect("NPE: sorted() on null input file name"))
				.collect();
			source_names.sort_by(|a, b| a.java_cmp(b));
			let mut sb = JStrBuilder::new();
			for (i, s) in source_names.iter().enumerate() {
				if i > 0 {
					sb.append_str("\n  ");
				}
				sb.append(s);
			}
			let sources: JStr = sb.build();
			tracing::warn!(
				"Found duplicated class: {}, count: {}, sources:\n  {}\n Keep class with source: {}, others will be removed.",
				ClassInfo::to_jstring(self, cls_info),
				dup_cls_list.len(),
				sources,
				match &selected_source {
					Some(s) => s.clone(),
					None => JStr::from("null"),
				}
			);
			let mut msg = JStrBuilder::new();
			msg.append_str("Classes with same name are omitted, all sources:\n  ")
				.append(&sources)
				.append_char('\n' as u16);
			ClassNode::add_warn_comment_string(self, selected_cls, msg.build());
		}
	}

	pub fn add_class_node(&mut self, cls_node: ClassId) {
		self.classes.push(cls_node);
		let key = ClassInfoKey::of(self, ClassNode::get_class_info(self, cls_node));
		self.cls_map_insert(key, cls_node);
		let raw_name = ClassNode::get_raw_name(self, cls_node);
		self.raw_cls_map.insert(raw_name, cls_node);
	}

	pub fn load_resources(&mut self, res_loader: &ResourcesLoader, resources: &mut [ResourceFile]) {
		let arsc: Option<usize> = RootNode::get_resource_file(resources);
		let arsc: usize = match arsc {
			Some(a) => a,
			None => {
				tracing::debug!("'resources.arsc' or 'resources.pb' file not found");
				return;
			}
		};
		let r = java_try(|| {
			let parser: Shared<dyn IResTableParser> = {
				let arsc: &ResourceFile = &resources[arsc];
				resources_loader::decode_stream(
					arsc,
					|_size: i64, is: &mut dyn InputStream| -> JResult<Shared<dyn IResTableParser>> {
						res_loader.decode_table(&mut *self, arsc, is)
					},
				)?
			};
			// JAVA: if (parser != null) — decodeTable never returns null (ResourcesLoader port)
			{
				let p = parser.get();
				self.process_resources(p.get_res_storage());
			}
			self.update_obfuscated_files(&*parser.get(), resources);
			self.init_manifest_attributes().get().update_attributes(&*parser.get());
			Ok(())
		});
		match r {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				tracing::error!(error = %e, "Failed to parse 'resources.pb'/'.arsc' file");
			}
			Err(e) => exceptions::throw(e),
		}
	}

	/// Java `private @Nullable ResourceFile getResourceFile(List<ResourceFile> resources)`.
	/// Returns the index of the found element in `resources` (Java returns the object itself):
	/// `loadResources` later mutates `resources` (`setAlias`), which a held `&ResourceFile` would
	/// forbid. Reads no instance state.
	fn get_resource_file(resources: &[ResourceFile]) -> Option<usize> {
		for (i, rf) in resources.iter().enumerate() {
			if rf.get_type() == ResourceType::ARSC {
				return Some(i);
			}
		}
		None
	}

	pub fn process_resources(&mut self, res_storage: &ResourceStorage) {
		self.const_values.set_resources_names(res_storage.get_resources_names());
		self.app_package = res_storage.get_app_package().cloned();
		self.app_res_class = Some(android_resources_utils::search_app_res_class(self, res_storage));
	}

	pub fn init_class_path(&mut self) {
		let r = java_try(|| {
			if self.clsp.is_none() {
				let mut new_clsp = ClspGraph::new();
				if self.args.get_ref().is_load_jadx_cls_set_file() {
					new_clsp.load_cls_set_file(&mut *self)?;
				}
				let classes: Vec<ClassId> = self.classes.clone();
				new_clsp.add_app(&mut *self, &classes);
				new_clsp.init_cache(self);
				self.clsp = Some(new_clsp);
			}
			Ok(())
		});
		match r {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				exceptions::throw(jadx_runtime_exception::new_string_throwable(
					Some(JStr::from("Error loading jadx class set")),
					Some(e),
				));
			}
			Err(e) => exceptions::throw(e),
		}
	}

	fn update_obfuscated_files(&self, parser: &dyn IResTableParser, resources: &mut [ResourceFile]) {
		if self.args.get_ref().is_skip_resources() {
			return;
		}
		let use_headers = self.args.get_ref().is_use_headers_for_detect_resource_extensions();
		let start: i64 = System::current_time_millis();
		let mut renamed_count: i32 = 0;
		let res_storage: &ResourceStorage = parser.get_res_storage();
		// JAVA: ValuesParser shares parser.getStrings(); BinaryXMLStrings is immutable here, so a clone is equivalent
		let mut values_parser: ValuesParser =
			ValuesParser::new(parser.get_strings().cloned(), std::sync::Arc::new(res_storage.get_resources_names()));
		{
			let mut entry_names: HashMap<JStr, Shared<ResourceEntry>> = HashMap::new();
			for res_entry in res_storage.get_resources().iter() {
				let val: Option<JStr> = values_parser.get_simple_value_string(&*res_entry.get());
				if let Some(val) = val {
					entry_names.insert(val, res_entry.clone());
				}
			}
			for resource in resources.iter_mut() {
				let res_entry: Option<Shared<ResourceEntry>> = entry_names.get(resource.get_original_name()).cloned();
				if let Some(res_entry) = res_entry {
					if resource.set_alias(&*res_entry.get(), use_headers) {
						renamed_count = renamed_count.wrapping_add(1);
					}
				}
			}
			if tracing::enabled!(tracing::Level::DEBUG) {
				tracing::debug!(
					"Renamed obfuscated resources: {}, duration: {}ms",
					renamed_count,
					{
						let now: i64 = System::current_time_millis();
						now.wrapping_sub(start)
					}
				);
			}
		}
	}

	fn init_inner_classes(&mut self) {
		// move inner classes
		let mut inner: Vec<ClassId> = Vec::new();
		for &cls in self.classes.iter() {
			if ClassInfo::is_inner(self, ClassNode::get_class_info(self, cls)) {
				inner.push(cls);
			}
		}
		let mut updated: Vec<ClassId> = Vec::new();
		for &cls in inner.iter() {
			let cls_info = ClassNode::get_class_info(self, cls);
			let parent = self.resolve_parent_class(cls_info);
			match parent {
				None => {
					updated.push(cls);
					ClassNode::not_inner(self, cls);
				}
				Some(parent) => {
					ClassNode::add_inner_class(self, parent, cls);
				}
			}
		}
		// reload names for inner classes of updated parents
		for &upd_cls in updated.iter() {
			let inner_classes: Vec<ClassId> = ClassNode::get_inner_classes(self, upd_cls).to_vec();
			for inner_cls in inner_classes {
				let info = ClassNode::get_class_info(self, inner_cls);
				ClassInfo::update_names(self, info);
			}
		}
		let packages: Vec<PackageId> = self.packages.clone();
		for pkg in packages {
			// removeIf(cls -> cls.getClassInfo().isInner()): predicate values computed first (same
			// order), then applied — the predicate only reads.
			let flags: Vec<bool> = self.arenas.packages[pkg]
				.get_classes()
				.iter()
				.map(|c| ClassInfo::is_inner(self, ClassNode::get_class_info(self, *c)))
				.collect();
			let mut i = 0usize;
			self.arenas.packages[pkg].get_classes_mut().remove_if(|_| {
				let f = flags[i];
				i += 1;
				f
			});
		}
	}

	pub fn merge_passes(&mut self, custom_passes: &HashMap<JadxPassType, Vec<Shared<dyn JadxPass>>>) {
		let mode = self.args.get_ref().get_decompilation_mode();
		if mode == DecompilationMode::FALLBACK || mode == DecompilationMode::SIMPLE {
			// for predefined modes ignore custom (and plugin) passes
			return;
		}

		PassMerge::new(&mut self.pre_decompile_passes).merge(
			custom_passes.get(&*jadx_prepare_pass::TYPE).map(|v| v.as_slice()),
			|p| {
				// JAVA: (JadxPreparePass) p
				let pass: Shared<dyn JadxPreparePass> = p
					.get_ref()
					.as_prepare_pass(&p)
					.unwrap_or_else(|| panic!("ClassCastException: (JadxPreparePass) p"));
				Shared::new(PreparePassWrapper::new(pass)).upcast(|a| a as _)
			},
		);
		PassMerge::new(self.process_classes.get_passes_mut()).merge(
			custom_passes.get(&*jadx_decompile_pass::TYPE).map(|v| v.as_slice()),
			|p| {
				// JAVA: (JadxDecompilePass) p
				let pass: Shared<dyn JadxDecompilePass> = p
					.get_ref()
					.as_decompile_pass(&p)
					.unwrap_or_else(|| panic!("ClassCastException: (JadxDecompilePass) p"));
				Shared::new(DecompilePassWrapper::new(pass)).upcast(|a| a as _)
			},
		);

		if self.args.get_ref().is_run_debug_checks() {
			self.pre_decompile_passes = debug_checks::insert_passes(&self.pre_decompile_passes);
			self.process_classes = ProcessClass::new(debug_checks::insert_passes(self.process_classes.get_passes()));
		}
		let disabled_passes: JList<JStr> = self.args.get_ref().get_disabled_passes().clone();
		if !disabled_passes.is_empty() {
			let mut disabled_set: HashSet<JStr> = HashSet::new();
			for p in disabled_passes.iter() {
				disabled_set.add(p.clone());
			}
			let filter = |p: &Shared<dyn IDexTreeVisitor>| -> bool {
				if disabled_set.contains(&p.get_ref().get_name()) {
					tracing::debug!("Disable pass: {}", p.get_ref().get_name());
					return true;
				}
				false
			};
			self.pre_decompile_passes.retain(|p| !filter(p));
			self.process_classes.get_passes_mut().retain(|p| !filter(p));
		}
	}

	pub fn run_pre_decompile_stage(&mut self) {
		let debug_enabled = tracing::enabled!(tracing::Level::DEBUG);
		let passes: Vec<Shared<dyn IDexTreeVisitor>> = self.pre_decompile_passes.clone();
		for pass in passes {
			utils::check_thread_interrupt();
			let start: i64 = if debug_enabled {
				System::current_time_millis()
			} else {
				0
			};
			match java_try(|| pass.get().init(&mut *self)) {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					// JAVA: pass.getClass().getSimpleName() — `java_simple_name()`, not `getName()`
					// (PORTING.md "getSimpleName() is not getName()").
					tracing::error!(error = %e, "Visitor init failed: {}", pass.get_ref().java_simple_name());
				}
				Err(e) => exceptions::throw(e),
			}
			let classes: Vec<ClassId> = self.classes.clone();
			for cls in classes {
				if ClassNode::is_inner(self, cls) {
					continue;
				}
				self.with_class_unit(cls, |cx| {
					depth_traversal::visit_i_dex_tree_visitor_class_node(&*pass.get_ref(), cx, cls);
				});
			}
			if debug_enabled {
				// JAVA: '{}' with pass -> AbstractVisitor.toString() == getName()
				tracing::debug!(
					"Prepare pass: '{}' - {}ms",
					pass.get_ref().get_name(),
					{
						let now: i64 = System::current_time_millis();
						now.wrapping_sub(start)
					}
				);
			}
		}
	}

	pub fn run_pre_decompile_stage_for_class(cx: &mut Ctx<'_>, cls: ClassId) {
		let passes: Vec<Shared<dyn IDexTreeVisitor>> = cx.root.pre_decompile_passes.clone();
		for pass in passes {
			depth_traversal::visit_i_dex_tree_visitor_class_node(&*pass.get_ref(), cx, cls);
		}
	}

	// TODO: make better API for reload passes lists
	pub fn reset_passes(&mut self) {
		self.pre_decompile_passes.clear();
		self.pre_decompile_passes.extend(jadx::get_pre_decompile_passes_list().into_items());

		self.process_classes.get_passes_mut().clear();
		let passes = jadx::get_passes_list(&self.args.get_ref()).into_items();
		self.process_classes.get_passes_mut().extend(passes);
	}

	pub fn restart_visitors(&mut self) {
		let classes: Vec<ClassId> = self.classes.clone();
		for cls in classes {
			self.with_class_unit(cls, |cx| ClassNode::unload(cx, cls));
			self.arenas.classes[cls].clear_attributes();
			ClassNode::unload_from_cache(self, cls);
		}
		self.run_pre_decompile_stage();
	}

	pub fn get_classes(&self) -> &[ClassId] {
		&self.classes
	}

	/// Always a new list (`getClasses(false)`): `JList` (resolved question 6).
	pub fn get_classes_without_inner(&self) -> JList<ClassId> {
		JList::from(self.get_classes_boolean(false).into_owned())
	}

	/// `includeInner` → the internal list (live view); otherwise a new list. The return depends on
	/// the argument, so neither `&[T]` nor `JList` alone fits (resolved question 6): read-only
	/// `Cow` (`Borrowed` = Java's field, `Owned` = Java's `new ArrayList`).
	pub fn get_classes_boolean(&self, include_inner: bool) -> Cow<'_, [ClassId]> {
		if include_inner {
			return Cow::Borrowed(&self.classes);
		}
		let mut not_inner_classes: Vec<ClassId> = Vec::new();
		for &cls in self.classes.iter() {
			if !ClassInfo::is_inner(self, ClassNode::get_class_info(self, cls)) {
				not_inner_classes.push(cls);
			}
		}
		Cow::Owned(not_inner_classes)
	}

	pub fn get_packages(&self) -> &[PackageId] {
		&self.packages
	}

	pub fn resolve_package_string(&self, full_pkg: &JStr) -> Option<PackageId> {
		self.pkg_map.get(full_pkg).copied()
	}

	pub fn resolve_package_package_info(&self, pkg_info: Option<&PackageInfo>) -> Option<PackageId> {
		match pkg_info {
			None => None,
			Some(pkg_info) => self.pkg_map.get(&pkg_info.get_full_name()).copied(),
		}
	}

	pub fn add_package(&mut self, pkg: PackageId) {
		let full_name = self.arenas.packages[pkg].get_pkg_info().get_full_name();
		self.pkg_map.insert(full_name, pkg);
		self.packages.push(pkg);
	}

	pub fn remove_package(&mut self, pkg: PackageId) {
		let full_name = self.arenas.packages[pkg].get_pkg_info().get_full_name();
		if self.pkg_map.remove(&full_name).is_some() {
			// packages.remove(pkg): first element equal by PackageNode.equals
			let idx = self.packages.iter().position(|p| PackageNode::java_equals(self, *p, pkg));
			if let Some(idx) = idx {
				self.packages.remove(idx);
			}
			let parent_pkg: Option<PackageId> = self.arenas.packages[pkg].get_parent_pkg();
			if let Some(parent_pkg) = parent_pkg {
				let idx = self.arenas.packages[parent_pkg]
					.get_sub_packages()
					.iter()
					.position(|p| PackageNode::java_equals(self, *p, pkg));
				if let Some(idx) = idx {
					self.arenas.packages[parent_pkg].get_sub_packages_mut().remove_at(idx);
				}
				if self.arenas.packages[parent_pkg].is_empty() {
					self.remove_package(parent_pkg);
				}
			}
			// for-each over pkg.getSubPackages(): removePackage(subPkg) removes subPkg from this
			// list (Java's skip/CME behavior kept via ArrayListItr).
			let mut it = ArrayListItr::new(self.arenas.packages[pkg].get_sub_packages());
			while it.has_next(self.arenas.packages[pkg].get_sub_packages()) {
				let sub_pkg: PackageId = it.next(self.arenas.packages[pkg].get_sub_packages());
				self.remove_package(sub_pkg);
			}
		}
	}

	pub fn sort_packages(&mut self) {
		// Collections.sort(packages) (PackageNode.compareTo)
		let mut packages = std::mem::take(&mut self.packages);
		packages.sort_by(|a, b| PackageNode::compare_to(self, *a, *b));
		self.packages = packages;
	}

	pub fn remove_cls_from_package(&mut self, pkg: PackageId, cls: ClassId) {
		// pkg.getClasses().remove(cls): first element equal by ClassNode.equals
		let idx = self.arenas.packages[pkg]
			.get_classes()
			.iter()
			.position(|c| ClassNode::java_equals(self, *c, cls));
		let removed = match idx {
			Some(idx) => {
				self.arenas.packages[pkg].get_classes_mut().remove_at(idx);
				true
			}
			None => false,
		};
		if removed && self.arenas.packages[pkg].is_empty() {
			self.remove_package(pkg);
		}
	}

	/// Update sub packages
	pub fn run_packages_update(&mut self) {
		let packages: Vec<PackageId> = self.get_packages().to_vec();
		for pkg in packages {
			if self.arenas.packages[pkg].is_root() {
				PackageNode::update_packages(self, pkg);
			}
		}
	}

	pub fn resolve_class_class_info(&self, cls_info: ClassInfoId) -> Option<ClassId> {
		let i = crate::ir::arena::ArenaId::index(cls_info);
		if let Some(&Some(known)) = self.cls_by_info.borrow().get(i) {
			return known;
		}
		let cls = self.cls_map.get(&ClassInfoKey::of(self, cls_info)).copied();
		let mut by_info = self.cls_by_info.borrow_mut();
		if by_info.len() <= i {
			by_info.resize(i + 1, None);
		}
		by_info[i] = Some(cls);
		cls
	}

	fn cls_map_insert(&mut self, key: ClassInfoKey, cls: ClassId) {
		self.cls_by_info.get_mut().clear();
		self.cls_map.insert(key, cls);
	}

	pub fn resolve_class_arg_type(&mut self, cls_type: &ArgType) -> Option<ClassId> {
		if !cls_type.is_type_known() || cls_type.is_generic_type() {
			return None;
		}
		if cls_type.get_wildcard_bound() == Some(WildcardBound::UNBOUND) {
			return None;
		}
		let mut cls_type: ArgType = cls_type.clone();
		if cls_type.is_generic() {
			cls_type = arg_type::object(&cls_type.get_object());
		}
		let cls_info = class_info::from_type(self, &cls_type);
		self.resolve_class_class_info(cls_info)
	}

	pub fn resolve_class_string(&mut self, full_name: &JStr) -> Option<ClassId> {
		let cls_info = class_info::from_name(self, full_name);
		self.resolve_class_class_info(cls_info)
	}

	pub fn resolve_raw_class(&self, raw_full_name: &JStr) -> Option<ClassId> {
		self.raw_cls_map.get(raw_full_name).copied()
	}

	/// Find and correct the parent of an inner class.
	///
	/// Sometimes inner ClassInfo generated wrong parent info.
	/// e.g. inner is `Cls$mth$1`, current parent = `Cls$mth`, real parent = `Cls`
	pub fn resolve_parent_class(&mut self, cls_info: ClassInfoId) -> Option<ClassId> {
		let parent_info: Option<ClassInfoId> = ClassInfo::get_parent_class(self, cls_info);
		// JAVA: resolveClass(null) -> clsMap.get(null) -> null
		let mut parent_node: Option<ClassId> = match parent_info {
			Some(p) => self.resolve_class_class_info(p),
			None => None,
		};
		if parent_node.is_none() {
			if let Some(parent_info) = parent_info {
				let par_cls_name: JStr = ClassInfo::get_full_name(self, parent_info);
				// strip last part as method name
				let sep: i32 = par_cls_name.last_index_of_char('.' as u16);
				if sep > 0 && sep != (par_cls_name.len_utf16() as i32).wrapping_sub(1) {
					let mth_name: JStr = par_cls_name.substring_from(sep.wrapping_add(1));
					let upper_par_cls_name: JStr = par_cls_name.substring(0, sep);
					let tmp_parent: Option<ClassId> = self.resolve_class_string(&upper_par_cls_name);
					if let Some(tmp_parent) = tmp_parent {
						if ClassNode::search_method_by_short_name(self, tmp_parent, &mth_name).is_some() {
							parent_node = Some(tmp_parent);
							ClassInfo::convert_to_inner(self, cls_info, tmp_parent);
						}
					}
				}
			}
		}
		parent_node
	}

	/// Searches for ClassNode by its full name (original or alias name)
	///
	/// Warning: This method has a runtime of O(n) (n = number of classes).
	pub fn search_class_by_full_alias(&self, full_name: &JStr) -> Option<ClassId> {
		for &cls in self.classes.iter() {
			let class_info = ClassNode::get_class_info(self, cls);
			if ClassInfo::get_full_name(self, class_info) == *full_name
				|| ClassInfo::get_alias_full_name(self, class_info) == *full_name
			{
				return Some(cls);
			}
		}
		None
	}

	pub fn search_class_by_short_name(&self, short_name: &JStr) -> JList<ClassId> {
		let mut list: JList<ClassId> = JList::new();
		for &cls in self.classes.iter() {
			if ClassInfo::get_short_name(self, ClassNode::get_class_info(self, cls)) == *short_name {
				list.add(cls);
			}
		}
		list
	}

	pub fn resolve_method(&mut self, mth: MethodInfoId) -> Option<MethodId> {
		let decl_class = MethodInfo::get_decl_class(self, mth);
		let cls: ClassId = self.resolve_class_class_info(decl_class)?;
		let method_node: Option<MethodId> = ClassNode::search_method(self, cls, mth);
		if method_node.is_some() {
			return method_node;
		}
		let signature = MethodInfo::make_signature_boolean(self, mth, false);
		self.deep_resolve_method(cls, &signature)
	}

	pub fn resolve_direct_method(&self, raw_cls_name: &JStr, mth_short_id: &JStr) -> MethodId {
		let cls_node: Option<ClassId> = self.resolve_raw_class(raw_cls_name);
		let cls_node = match cls_node {
			Some(c) => c,
			None => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Class not found: ").append(raw_cls_name);
				exceptions::throw(JavaThrowable::new(&RUNTIME_EXCEPTION, msg.build()));
			}
		};
		let method_node: Option<MethodId> = ClassNode::search_method_by_short_id(self, cls_node, mth_short_id);
		match method_node {
			Some(m) => m,
			None => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Method not found: ").append(raw_cls_name).append_str(".").append(mth_short_id);
				exceptions::throw(JavaThrowable::new(&RUNTIME_EXCEPTION, msg.build()));
			}
		}
	}

	fn deep_resolve_method(&mut self, cls: ClassId, signature: &JStr) -> Option<MethodId> {
		for &m in ClassNode::get_methods(self, cls).iter() {
			if MethodInfo::get_short_id(self, MethodNode::get_method_info(self, m)).starts_with(signature) {
				return Some(m);
			}
		}
		let mut found: Option<MethodId>;
		let super_class: Option<ArgType> = ClassNode::get_super_class(self, cls);
		if let Some(super_class) = super_class {
			let super_node: Option<ClassId> = self.resolve_class_arg_type(&super_class);
			if let Some(super_node) = super_node {
				found = self.deep_resolve_method(super_node, signature);
				if found.is_some() {
					return found;
				}
			}
		}
		let interfaces: Vec<ArgType> = ClassNode::get_interfaces(self, cls).to_vec();
		for i_face_type in interfaces.iter() {
			let i_face_node: Option<ClassId> = self.resolve_class_arg_type(i_face_type);
			if let Some(i_face_node) = i_face_node {
				found = self.deep_resolve_method(i_face_node, signature);
				if found.is_some() {
					return found;
				}
			}
		}
		None
	}

	pub fn resolve_field(&mut self, field: FieldInfoId) -> Option<FieldId> {
		let decl_class = FieldInfo::get_decl_class(self, field);
		let cls: ClassId = self.resolve_class_class_info(decl_class)?;
		let field_node: Option<FieldId> = ClassNode::search_field(self, cls, field);
		if field_node.is_some() {
			return field_node;
		}
		self.deep_resolve_field(cls, field)
	}

	fn deep_resolve_field(&mut self, cls: ClassId, field_info: FieldInfoId) -> Option<FieldId> {
		let field: Option<FieldId> = ClassNode::search_field_by_name_and_type(self, cls, field_info);
		if field.is_some() {
			return field;
		}
		let super_class: Option<ArgType> = ClassNode::get_super_class(self, cls);
		if let Some(super_class) = super_class {
			let super_node: Option<ClassId> = self.resolve_class_arg_type(&super_class);
			if let Some(super_node) = super_node {
				let found = self.deep_resolve_field(super_node, field_info);
				if found.is_some() {
					return found;
				}
			}
		}
		let interfaces: Vec<ArgType> = ClassNode::get_interfaces(self, cls).to_vec();
		for i_face_type in interfaces.iter() {
			let i_face_node: Option<ClassId> = self.resolve_class_arg_type(i_face_type);
			if let Some(i_face_node) = i_face_node {
				let found = self.deep_resolve_field(i_face_node, field_info);
				if found.is_some() {
					return found;
				}
			}
		}
		None
	}

	pub fn get_process_classes(&self) -> &ProcessClass {
		&self.process_classes
	}

	pub fn get_process_classes_mut(&mut self) -> &mut ProcessClass {
		&mut self.process_classes
	}

	pub fn get_passes(&self) -> &[Shared<dyn IDexTreeVisitor>] {
		self.process_classes.get_passes()
	}

	pub fn get_pre_decompile_passes(&self) -> &[Shared<dyn IDexTreeVisitor>] {
		&self.pre_decompile_passes
	}

	pub fn init_passes(&mut self) {
		// JAVA: processClasses.initPasses(this) — `processClasses` lives inside this RootNode, so
		// the call takes the root and reads `root.get_process_classes()` itself.
		ProcessClass::init_passes(self);
	}

	pub fn make_code_writer(&self) -> Shared<dyn ICodeWriter> {
		let jadx_args = self.args.get_ref();
		(jadx_args.get_code_writer_provider())(&jadx_args)
	}

	pub fn register_code_data_update_listener(&mut self, listener: Box<dyn ICodeDataUpdateListener>) {
		self.code_data_update_listeners.push(listener);
	}

	pub fn notify_code_data_listeners(&mut self) {
		let code_data = self.args.get_ref().get_code_data();
		// The list is taken out of the root while iterating so a listener can be handed the root
		// (RenameVisitor `codeData -> process(root)`). Registration order is kept, and any
		// listeners registered during the callbacks are appended after the existing ones.
		let mut ls = std::mem::take(&mut self.code_data_update_listeners);
		for l in ls.iter_mut() {
			l.updated(self, code_data.clone());
		}
		ls.append(&mut self.code_data_update_listeners);
		self.code_data_update_listeners = ls;
	}

	/// Real null before `initClassPath`, only dereferenced by readers (resolved question 14b):
	/// non-null getter. `init_class_path` checks `self.clsp` directly.
	pub fn get_clsp(&self) -> &ClspGraph {
		self.clsp.as_ref().expect("NPE: RootNode.clsp")
	}

	pub fn get_errors_counter(&self) -> &ErrorsCounter {
		&self.errors_counter
	}

	pub fn get_errors_counter_mut(&mut self) -> &mut ErrorsCounter {
		&mut self.errors_counter
	}

	pub fn get_app_package(&self) -> Option<&JStr> {
		self.app_package.as_ref()
	}

	pub fn get_app_res_class(&self) -> Option<ClassId> {
		self.app_res_class
	}

	pub fn get_string_utils(&self) -> &StringUtils {
		&self.string_utils
	}

	pub fn get_const_values(&self) -> &ConstStorage {
		&self.const_values
	}

	pub fn get_const_values_mut(&mut self) -> &mut ConstStorage {
		&mut self.const_values
	}

	pub fn get_info_storage(&self) -> &InfoStorage {
		&self.info_storage
	}

	pub fn get_info_storage_mut(&mut self) -> &mut InfoStorage {
		&mut self.info_storage
	}

	/// Not Java (PORTING.md §34 F2): the storage plus read access to the arenas its ID-only
	/// tables compare against.
	pub(crate) fn info_storage_and_arenas(&mut self) -> (&mut InfoStorage, &crate::ir::context::RootArenas) {
		(&mut self.info_storage, &self.arenas)
	}

	pub fn get_cache_storage(&self) -> &CacheStorage {
		&self.cache_storage
	}

	pub fn get_cache_storage_mut(&mut self) -> &mut CacheStorage {
		&mut self.cache_storage
	}

	/// Read guard on the shared args (Java returns the shared object).
	pub fn get_args(&self) -> SharedRef<'_, JadxArgs> {
		self.args.get_ref()
	}

	/// Not a Java member: the shared args handle itself (Java `getArgs()` stored by callers).
	pub fn get_args_handle(&self) -> Shared<JadxArgs> {
		self.args.clone()
	}

	pub fn get_decompiler(&self) -> Option<Shared<JadxDecompiler>> {
		self.decompiler.as_ref().map(|d| d.upgrade())
	}

	pub fn get_type_update(&self) -> &TypeUpdate {
		&self.type_update
	}

	pub fn get_type_compare(&self) -> Shared<TypeCompare> {
		self.type_update.get_type_compare()
	}

	pub fn get_code_cache(&self) -> Shared<dyn ICodeCache> {
		self.args.get_ref().get_code_cache()
	}

	pub fn get_method_utils(&self) -> &MethodUtils {
		self.method_utils.as_ref().expect("NPE: RootNode.methodUtils read during construction")
	}

	pub fn get_type_utils(&self) -> &TypeUtils {
		&self.type_utils
	}

	pub fn get_attributes(&self) -> &AttributeStorage {
		&self.attributes
	}

	pub fn get_attributes_mut(&mut self) -> &mut AttributeStorage {
		&mut self.attributes
	}

	pub fn get_gradle_info_storage(&self) -> &GradleInfoStorage {
		&self.gradle_info_storage
	}

	pub fn get_gradle_info_storage_mut(&mut self) -> &mut GradleInfoStorage {
		&mut self.gradle_info_storage
	}

	pub fn init_manifest_attributes(&mut self) -> Shared<ManifestAttributes> {
		// JAVA: synchronized(this)
		let attrs: Shared<ManifestAttributes> = match &self.manifest_attributes {
			Some(attrs) => attrs.clone(),
			None => {
				let attrs = Shared::new(ManifestAttributes::new(self.args.get_ref().get_security()));
				self.manifest_attributes = Some(attrs.clone());
				attrs
			}
		};
		attrs
	}
}

