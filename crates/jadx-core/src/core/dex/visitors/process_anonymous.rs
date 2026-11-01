// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/ProcessAnonymous.java

use jadx_input_api::api::plugins::input::data::access_flags;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::anonymous_class_attr::{AnonymousClassAttr, InlineType};
use crate::core::dex::info::access_info::AccessInfo;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::nodes::class_node::{ClassNode, ClassNodeKey};
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::i_usage_info_node::IUsageInfoNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::utils::list_utils;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, ClassId, FieldId, MethodId};
use crate::java::exceptions::{java_try, throw, EXCEPTION, STACK_OVERFLOW_ERROR};
use crate::java::fmt::collection_to_string;
use crate::java::lang::Character;
use crate::java::util::{HashMap, HashSet};
use crate::java::{JList, JResult, JStr, JStrBuilder};

/// Java annotation on the class:
/// `@JadxVisitor(name = "ProcessAnonymous", desc = "Mark anonymous and lambda classes (for future
/// inline)", runAfter = { UsageInfoVisitor.class })`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { UsageInfoVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.usage.UsageInfoVisitor"),
	];
	JadxVisitor::new(
		JStr::from("ProcessAnonymous"),
		JStr::from("Mark anonymous and lambda classes (for future inline)"),
	)
		.with_run_after(RUN_AFTER)
}

/// Java `public class ProcessAnonymous extends AbstractVisitor`.
///
/// Field `private boolean inlineAnonymousClasses;` (default `false`).
pub struct ProcessAnonymous {
	inline_anonymous_classes: bool,
}

crate::java_object!(ProcessAnonymous, "jadx.core.dex.visitors.ProcessAnonymous");

impl Default for ProcessAnonymous {
	fn default() -> Self {
		Self::new()
	}
}

impl ProcessAnonymous {
	/// Java implicit public no-argument constructor.
	pub fn new() -> ProcessAnonymous {
		ProcessAnonymous { inline_anonymous_classes: false }
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}

	/// Java `private void visitClassAndInners(ClassNode cls)`.
	fn visit_class_and_inners(&self, root: &mut RootNode, cls: ClassId) {
		process_class(root, cls);
		// JAVA: cls.getInnerClasses().forEach(this::visitClassAndInners) — processClass does not
		// change the inner classes list, so a snapshot is equivalent.
		let inner_classes: Vec<ClassId> = ClassNode::get_inner_classes(&*root, cls).to_vec();
		for inner in inner_classes {
			self.visit_class_and_inners(root, inner);
		}
	}

	/// Java `private void mergeAnonymousDeps(RootNode root)`.
	fn merge_anonymous_deps(&self, root: &mut RootNode) {
		// Collect edges to build bidirectional tree:
		// inline edge: anonymous -> outer (one-to-one)
		// use edges: outer -> *anonymous (one-to-many)
		let mut inline_map: HashMap<ClassNodeKey, ClassId> = HashMap::new();
		let mut use_map: HashMap<ClassNodeKey, JList<ClassId>> = HashMap::new();
		let classes: Vec<ClassId> = root.get_classes().to_vec();
		for anonymous_cls in classes {
			let attr: Option<AttrRef<AnonymousClassAttr>> =
				root.arenas.classes[anonymous_cls].get::<AnonymousClassAttr>(&a_type::ANONYMOUS_CLASS);
			if let Some(attr) = attr {
				let outer_cls: ClassId = attr.get().get_outer_cls();
				let outer_key = ClassNodeKey::of(&*root, outer_cls);
				let need_new = match use_map.get(&outer_key) {
					None => true,
					Some(list) => list.is_empty(),
				};
				if need_new {
					use_map.insert(outer_key.clone(), JList::with_capacity(2));
				}
				use_map.get_mut(&outer_key).expect("list present").add(anonymous_cls);
				// put leaf explicitly
				let anonymous_key = ClassNodeKey::of(&*root, anonymous_cls);
				if !use_map.contains_key(&anonymous_key) {
					use_map.insert(anonymous_key.clone(), JList::empty_list());
				}
				inline_map.insert(anonymous_key, outer_cls);
			}
		}
		if inline_map.is_empty() {
			return;
		}
		// starting from leaf process deps in nodes up to root
		let mut added: HashSet<ClassNodeKey> = HashSet::new();
		// JAVA: useMap.forEach(..) — updateDeps never modifies useMap, so iterating a snapshot of
		// the leaf keys (in Java HashMap order) is equivalent.
		let leaves: Vec<ClassId> =
			use_map.iter().filter(|(_key, list)| list.is_empty()).map(|(key, _list)| key.id).collect();
		for key in leaves {
			added.clear();
			self.update_deps(root, key, &inline_map, &mut added);
		}
		let classes: Vec<ClassId> = root.get_classes().to_vec();
		for cls in classes {
			// JAVA: deps is the live codegenDeps list mutated in place (clear/addAll/sort);
			// ClassNode has no `_mut` twin, so the copy is written back with the setter.
			let mut deps: Vec<ClassId> = ClassNode::get_codegen_deps(&*root, cls).to_vec();
			if deps.len() > 1 {
				// distinct sorted dep, reusing collections to reduce memory allocations :)
				added.clear();
				for &d in deps.iter() {
					added.add(ClassNodeKey::of(&*root, d));
				}
				deps.clear();
				deps.extend(added.iter().map(|k| k.id));
				// Collections.sort(deps): stable sort by ClassNode.compareTo
				deps.sort_by(|a, b| ClassNode::compare_to(&*root, *a, *b));
				ClassNode::set_codegen_deps(root, cls, JList::from(deps));
			}
		}
	}

	/// Java `private void updateDeps(ClassNode leafCls, Map<ClassNode, ClassNode> inlineMap,
	/// Set<ClassNode> added)`.
	fn update_deps(
		&self,
		root: &mut RootNode,
		leaf_cls: ClassId,
		inline_map: &HashMap<ClassNodeKey, ClassId>,
		added: &mut HashSet<ClassNodeKey>,
	) {
		let top_node: ClassId;
		let mut current: ClassId = leaf_cls;
		loop {
			let current_key = ClassNodeKey::of(&*root, current);
			if !added.add(current_key.clone()) {
				let mut msg = JStrBuilder::new();
				msg.append_str("Loop in anonymous inline: ");
				msg.append(&ClassNode::to_jstring(&*root, current));
				msg.append_str(", path: ");
				msg.append(&collection_to_string(added.iter(), |k: &ClassNodeKey| ClassNode::to_jstring(&*root, k.id)));
				ClassNode::add_warn_comment_string(root, current, msg.build());
				let path: Vec<ClassId> = added.iter().map(|k| k.id).collect();
				for c in path {
					undo_anonymous_mark(root, c);
				}
				return;
			}
			let next: Option<ClassId> = inline_map.get(&current_key).copied();
			match next {
				None => {
					top_node = ClassNode::get_top_parent_class(&*root, current);
					break;
				}
				Some(next) => {
					current = next;
				}
			}
		}
		if added.len() <= 2 {
			// first level deps already processed
			return;
		}
		// JAVA: deps is the live codegenDeps list (or a fresh one set when empty) appended in place;
		// ClassNode has no `_mut` twin, so the copy is written back with the setter. Duplicates
		// are kept (deduplicated later in mergeAnonymousDeps).
		let mut deps: Vec<ClassId> = ClassNode::get_codegen_deps(&*root, top_node).to_vec();
		if deps.is_empty() {
			deps = Vec::with_capacity(added.len());
		}
		for add in added.iter() {
			deps.push(ClassNode::get_top_parent_class(&*root, add.id));
		}
		ClassNode::set_codegen_deps(root, top_node, JList::from(deps));
	}
}

impl IDexTreeVisitor for ProcessAnonymous {
	/// Java `@Override public String getName()`.
	fn get_name(&self) -> JStr {
		JStr::from("ProcessAnonymous")
	}

	/// Java `@Override public void init(RootNode root)`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		self.inline_anonymous_classes = root.get_args().is_inline_anonymous_classes();
		if !self.inline_anonymous_classes {
			return Ok(());
		}
		// JAVA: root.getClasses().forEach(ProcessAnonymous::processClass) — processClass does not
		// change the classes list, so a snapshot is equivalent.
		let classes: Vec<ClassId> = root.get_classes().to_vec();
		for cls in classes {
			process_class(root, cls);
		}
		self.merge_anonymous_deps(root);
		Ok(())
	}

	/// Java `@Override public boolean visit(ClassNode cls) throws JadxException`.
	fn visit_class_node(&mut self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		if self.inline_anonymous_classes && cx.root.arenas.classes[cls].contains_a_flag(AFlag::CLASS_UNLOADED) {
			// enter only on class reload
			self.visit_class_and_inners(cx.root, cls);
		}
		Ok(false)
	}

	/// Inherited `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&mut self, _cx: &mut Ctx<'_>, _mth: MethodId) -> JResult<()> {
		Ok(())
	}
}

/// Java `private static void processClass(ClassNode cls)`.
fn process_class(root: &mut RootNode, cls: ClassId) {
	match java_try(|| {
		mark_anonymous_class(root, cls);
		Ok(())
	}) {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&EXCEPTION) => {
			ClassNode::add_error(root, cls, JStr::from("Anonymous visitor error"), e);
		}
		// Java: not caught by the multi-catch. Checked exceptions are all `Exception`s (caught
		// above), so only an unchecked Error other than StackOverflowError reaches here; it
		// propagates (what `e.rethrow()` would do for an unchecked throwable).
		Err(e) => throw(e),
	}
}

/// Java `private static void markAnonymousClass(ClassNode cls)`.
fn mark_anonymous_class(root: &mut RootNode, cls: ClassId) {
	if !can_be_anonymous(root, cls) {
		return;
	}
	let anonymous_constructor: Option<MethodId> = {
		let r: &RootNode = &*root;
		list_utils::filter_only_one(ClassNode::get_methods(r, cls), |&m| MethodNode::is_constructor(r, m))
	};
	let Some(anonymous_constructor) = anonymous_constructor else {
		return;
	};
	let inline_type: Option<InlineType> = check_usage(root, cls, anonymous_constructor);
	let Some(inline_type) = inline_type else {
		return;
	};
	let base_type: Option<ArgType> = get_base_type(root, cls);
	let Some(base_type) = base_type else {
		return;
	};
	let outer_cls: ClassId = if inline_type == InlineType::INSTANCE_FIELD {
		MethodNode::get_parent_class(&*root, ClassNode::get_use_in_mth(&*root, cls)[0])
	} else {
		MethodNode::get_parent_class(&*root, MethodNode::get_use_in(&*root, anonymous_constructor)[0])
	};
	ClassNode::add_inlined_class(root, outer_cls, cls);
	root.arenas.classes[cls].add_attr_i_jadx_attribute(
		AttrRef::new(AnonymousClassAttr::new(outer_cls, base_type, inline_type)).upcast(|a| a as _),
	);
	root.arenas.classes[cls].add_a_flag(AFlag::DONT_GENERATE);
	root.arenas.methods[anonymous_constructor].add_a_flag(AFlag::ANONYMOUS_CONSTRUCTOR);

	// force anonymous class to be processed before outer class,
	// actual usage of outer class will be removed at anonymous class process,
	// see ModVisitor.processAnonymousConstructor method
	let top_outer_cls: ClassId = ClassNode::get_top_parent_class(&*root, outer_cls);
	ClassNode::remove_dependency(root, cls, top_outer_cls);
	// JAVA: ListUtils.safeRemove(outerCls.getUseIn(), cls) — in place on the live list;
	// List.remove(Object) matches by ClassNode.equals.
	if !ClassNode::get_use_in(&*root, outer_cls).is_empty() {
		let idx: Option<usize> = {
			let r: &RootNode = &*root;
			ClassNode::get_use_in(r, outer_cls).iter().position(|&e| ClassNode::java_equals(r, cls, e))
		};
		if let Some(idx) = idx {
			<ClassNode as IUsageInfoNode>::get_use_in_mut(root, outer_cls).remove_at(idx);
		}
	}

	// move dependency to codegen stage
	if ClassNode::is_top_class(&*root, cls) {
		ClassNode::remove_dependency(root, top_outer_cls, cls);
		ClassNode::add_codegen_dep(root, top_outer_cls, cls);
	}
}

/// Java `private static void undoAnonymousMark(ClassNode cls)`.
fn undo_anonymous_mark(root: &mut RootNode, cls: ClassId) {
	let attr: AttrRef<AnonymousClassAttr> = root.arenas.classes[cls]
		.get::<AnonymousClassAttr>(&a_type::ANONYMOUS_CLASS)
		.expect("NPE: ProcessAnonymous.java:114: cls.get(AType.ANONYMOUS_CLASS)");
	let outer_cls: ClassId = attr.get().get_outer_cls();
	let outer_top: ClassId = ClassNode::get_top_parent_class(&*root, outer_cls);
	let deps = list_utils::safe_add(JList::from(ClassNode::get_dependencies(&*root, cls).to_vec()), outer_top);
	ClassNode::set_dependencies(root, cls, deps);
	let use_in = list_utils::safe_add(JList::from(ClassNode::get_use_in(&*root, outer_cls).to_vec()), cls);
	ClassNode::set_use_in(root, outer_cls, use_in);

	root.arenas.classes[cls].remove_i_jadx_attr_type(&a_type::ANONYMOUS_CLASS);
	root.arenas.classes[cls].remove_a_flag(AFlag::DONT_GENERATE);
	let methods: Vec<MethodId> = ClassNode::get_methods(&*root, cls).to_vec();
	for mth in methods {
		if MethodNode::is_constructor(&*root, mth) {
			root.arenas.methods[mth].remove_a_flag(AFlag::ANONYMOUS_CONSTRUCTOR);
		}
	}
	ClassNode::add_debug_comment(root, cls, JStr::from("Anonymous mark cleared"));
}

/// Java `private static boolean canBeAnonymous(ClassNode cls)`.
fn can_be_anonymous(root: &RootNode, cls: ClassId) -> bool {
	if ClassNode::get_access_flags(root, cls).is_synthetic() {
		return true;
	}
	let short_name: JStr = ClassInfo::get_short_name(root, ClassNode::get_class_info(root, cls));
	if short_name.contains(&JStr::from("$")) || Character::is_digit(i32::from(short_name.char_at(0))) {
		return true;
	}
	if ClassNode::get_use_in(root, cls).len() == 1 && ClassNode::get_use_in_mth(root, cls).len() == 1 {
		let use_mth: MethodId = ClassNode::get_use_in_mth(root, cls)[0];
		// allow use in enum class init
		return MethodInfo::is_class_init(root, MethodNode::get_method_info(root, use_mth))
			&& ClassNode::is_enum(root, MethodNode::get_parent_class(root, use_mth));
	}
	false
}

/// Java `private static InlineType checkUsage(ClassNode cls, MethodNode ctr)`.
///
/// Checks:
/// - class have only one constructor which used only once (allow common code for field init)
/// - methods or fields not used outside (allow only nested inner classes with synthetic usage)
/// - if constructor used only in class init check if possible inline by instance field
///
/// Returns decided inline type.
fn check_usage(root: &mut RootNode, cls: ClassId, ctr: MethodId) -> Option<InlineType> {
	if MethodNode::get_use_in(&*root, ctr).len() != 1 {
		// check if used in common field init in all constructors
		if !check_for_common_field_init(&*root, ctr) {
			return None;
		}
	}
	let ctr_use_mth: MethodId = MethodNode::get_use_in(&*root, ctr)[0];
	let ctr_use_cls: ClassId = MethodNode::get_parent_class(&*root, ctr_use_mth);
	if ClassNode::java_equals(&*root, ctr_use_cls, cls) {
		if check_for_instance_field_usage(root, cls, ctr) {
			return Some(InlineType::INSTANCE_FIELD);
		}
		// exclude self usage
		return None;
	}
	if ClassNode::java_equals(&*root, ClassNode::get_top_parent_class(&*root, ctr_use_cls), cls) {
		// exclude usage inside inner classes
		return None;
	}
	if !check_methods_usage(&*root, cls, ctr, ctr_use_mth) {
		return None;
	}
	let fields: Vec<FieldId> = ClassNode::get_fields(&*root, cls).to_vec();
	for field in fields {
		let use_in: Vec<MethodId> = FieldNode::get_use_in(&*root, field).to_vec();
		for use_mth in use_in {
			if bad_method_usage(&*root, cls, use_mth, &FieldNode::get_access_flags(&*root, field)) {
				return None;
			}
		}
	}
	Some(InlineType::CONSTRUCTOR)
}

/// Java `private static boolean checkMethodsUsage(ClassNode cls, MethodNode ctr, MethodNode ctrUseMth)`.
fn check_methods_usage(root: &RootNode, cls: ClassId, ctr: MethodId, ctr_use_mth: MethodId) -> bool {
	for &mth in ClassNode::get_methods(root, cls).iter() {
		if mth == ctr {
			continue;
		}
		for &use_mth in MethodNode::get_use_in(root, mth).iter() {
			if MethodNode::java_equals(root, use_mth, ctr_use_mth) {
				continue;
			}
			if bad_method_usage(root, cls, use_mth, &MethodNode::get_access_flags(root, mth)) {
				return false;
			}
		}
	}
	true
}

/// Java `private static boolean checkForInstanceFieldUsage(ClassNode cls, MethodNode ctr)`.
fn check_for_instance_field_usage(root: &mut RootNode, cls: ClassId, ctr: MethodId) -> bool {
	let ctr_use_mth: MethodId = MethodNode::get_use_in(&*root, ctr)[0];
	if !MethodInfo::is_class_init(&*root, MethodNode::get_method_info(&*root, ctr_use_mth)) {
		return false;
	}
	if ClassNode::get_use_in_mth(&*root, cls).is_empty() {
		// no outside usage, inline not needed
		return false;
	}
	let inst_fld: Option<FieldId> = {
		let r: &RootNode = &*root;
		let cls_type: ArgType = ClassInfo::get_type(r, ClassNode::get_class_info(r, cls));
		list_utils::filter_only_one(ClassNode::get_fields(r, cls), |&f| {
			FieldNode::get_access_flags(r, f).contains_flags(&[
				access_flags::PUBLIC,
				access_flags::STATIC,
				access_flags::FINAL,
			]) && FieldInfo::get_type(r, FieldNode::get_field_info(r, f)) == cls_type
		})
	};
	let Some(inst_fld) = inst_fld else {
		return false;
	};
	{
		let r: &RootNode = &*root;
		let inst_fld_use_in: &[MethodId] = FieldNode::get_use_in(r, inst_fld);
		// List.contains / containsAll use MethodNode.equals
		let contains = |m: MethodId| inst_fld_use_in.iter().any(|&e| MethodNode::java_equals(r, m, e));
		if inst_fld_use_in.len() != 2
			|| !contains(ctr_use_mth) // initialized in class init
			|| !ClassNode::get_use_in_mth(r, cls).iter().all(|&m| contains(m))
		// class used only with this field
		{
			return false;
		}
		if !check_methods_usage(r, cls, ctr, ctr_use_mth) {
			return false;
		}
		for &field in ClassNode::get_fields(r, cls).iter() {
			if field == inst_fld {
				continue;
			}
			for &use_mth in FieldNode::get_use_in(r, field).iter() {
				if bad_method_usage(r, cls, use_mth, &FieldNode::get_access_flags(r, field)) {
					return false;
				}
			}
		}
	}
	root.arenas.fields[inst_fld].add_a_flag(AFlag::INLINE_INSTANCE_FIELD);
	true
}

/// Java `private static boolean badMethodUsage(ClassNode cls, MethodNode useMth, AccessInfo accessFlags)`.
fn bad_method_usage(root: &RootNode, cls: ClassId, use_mth: MethodId, access_flags: &AccessInfo) -> bool {
	let use_cls: ClassId = MethodNode::get_parent_class(root, use_mth);
	if ClassNode::java_equals(root, use_cls, cls) {
		return false;
	}
	if access_flags.is_synthetic() {
		// allow synthetic usage in inner class
		return !ClassNode::java_equals(root, ClassNode::get_parent_class(root, use_cls), cls);
	}
	true
}

/// Java `private static boolean checkForCommonFieldInit(MethodNode ctrMth)`.
///
/// Checks:
/// + all in constructors
/// + all usage in one class
/// - same field put (ignored: methods not loaded yet)
fn check_for_common_field_init(root: &RootNode, ctr_mth: MethodId) -> bool {
	let ctr_use: &[MethodId] = MethodNode::get_use_in(root, ctr_mth);
	if ctr_use.is_empty() {
		return false;
	}
	let first_use_cls: ClassId = MethodNode::get_parent_class(root, ctr_use[0]);
	list_utils::all_match(ctr_use, |&m| {
		MethodNode::is_constructor(root, m)
			&& ClassNode::java_equals(root, MethodNode::get_parent_class(root, m), first_use_cls)
	})
}

/// Java `@Nullable private static ArgType getBaseType(ClassNode cls)`.
fn get_base_type(root: &RootNode, cls: ClassId) -> Option<ArgType> {
	let interfaces_count: usize = ClassNode::get_interfaces(root, cls).len();
	if interfaces_count > 1 {
		return None;
	}
	let super_cls: Option<ArgType> = ClassNode::get_super_class(root, cls);
	let super_cls: ArgType = match super_cls {
		Some(s) if s != *arg_type::OBJECT => s,
		_ => {
			if interfaces_count == 1 {
				return Some(ClassNode::get_interfaces(root, cls)[0].clone());
			}
			return Some(arg_type::OBJECT.clone());
		}
	};
	if interfaces_count == 0 {
		return Some(super_cls);
	}
	// check if super class already implement that interface (weird case)
	let interface_type: ArgType = ClassNode::get_interfaces(root, cls)[0].clone();
	if root
		.get_clsp()
		.is_implements(&super_cls.get_object(), &interface_type.get_object())
	{
		return Some(super_cls);
	}
	if root.get_args().is_allow_inline_kotlin_lambda() {
		if super_cls.get_object() == JStr::from("kotlin.jvm.internal.Lambda") {
			// Inline such class with have different semantic: missing 'arity' property.
			// For now, it is unclear how it may affect code execution.
			return Some(interface_type);
		}
	}
	None
}
