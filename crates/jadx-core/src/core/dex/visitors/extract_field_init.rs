// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/ExtractFieldInit.java

use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::field_init_insn_attr::FieldInitInsnAttr;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::access_info::AccessInfo;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::info::info_storage::FieldInfoKey;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::{BlockKey, BlockNode};
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::insn_node::{self, InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::abstract_visitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::dex::visitors::shrink::code_shrink_visitor;
use crate::core::utils::block_utils;
use crate::core::utils::insn_remover;
use crate::core::utils::list_utils;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{ArgId, AttrRef, BlockId, ClassId, FieldId, FieldInfoId, InsnId, InsnTree, MethodId, Shared};
use crate::java::util::{HashMap, HashSet};
use crate::java::{JList, JResult, JStr};

/// Java annotation on the class:
/// `@JadxVisitor(name = "ExtractFieldInit", desc = "Move duplicated field initialization from constructors",
/// runAfter = ModVisitor.class, runBefore = ClassModifier.class)`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { ModVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.ModVisitor"),
	];
	// JAVA: runBefore = { ClassModifier.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.ClassModifier"),
	];
	JadxVisitor::new(
		JStr::from("ExtractFieldInit"),
		JStr::from("Move duplicated field initialization from constructors"),
	)
		.with_run_after(RUN_AFTER)
		.with_run_before(RUN_BEFORE)
}

/// Java `public class ExtractFieldInit extends AbstractVisitor` (stateless).
pub struct ExtractFieldInit;

crate::java_object!(ExtractFieldInit, "jadx.core.dex.visitors.ExtractFieldInit");

impl ExtractFieldInit {
	pub fn new() -> ExtractFieldInit {
		ExtractFieldInit
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		abstract_visitor::to_jstring(self)
	}
}

impl Default for ExtractFieldInit {
	fn default() -> Self {
		Self::new()
	}
}

impl IDexTreeVisitor for ExtractFieldInit {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("ExtractFieldInit")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		abstract_visitor::init(root)
	}

	/// Java `@Override public boolean visit(ClassNode cls) throws JadxException`.
	fn visit_class_node(&mut self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		// JAVA: for-each over cls.getInnerClasses(); visiting an inner class does not modify the list.
		let inner_classes: Vec<ClassId> = ClassNode::get_inner_classes(cx.root, cls).to_vec();
		for inner in inner_classes {
			self.visit_class_node(cx, inner)?;
		}
		if !ClassNode::get_fields(cx.root, cls).is_empty() {
			move_static_fields_init(cx, cls);
			move_common_fields_init(cx, cls);
		}
		Ok(false)
	}

	/// Inherited `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		abstract_visitor::visit_method_node(cx, mth)
	}
}

/// Java `private static final class FieldInitInfo`.
/// `putInsn` lives in the body of the method the info was collected from.
#[derive(Clone, Copy)]
struct FieldInitInfo {
	field_node: FieldId,
	put_insn: InsnId,
	can_move: bool,
}

impl FieldInitInfo {
	/// Java `public FieldInitInfo(FieldNode fieldNode, IndexInsnNode putInsn, boolean canMove)`.
	fn new(field_node: FieldId, put_insn: InsnId, can_move: bool) -> FieldInitInfo {
		FieldInitInfo { field_node, put_insn, can_move }
	}
}

/// Java `private static final class ConstructorInitInfo`.
struct ConstructorInitInfo {
	constructor_mth: MethodId,
	// OWNERSHIP.tsv prints `Vec<FieldInitInfo>` for this java.util.List field; read as JList
	// (PORTING.md resolved question 11e).
	field_inits: JList<FieldInitInfo>,
}

impl ConstructorInitInfo {
	/// Java `private ConstructorInitInfo(MethodNode constructorMth, List<FieldInitInfo> fieldInits)`.
	fn new(constructor_mth: MethodId, field_inits: JList<FieldInitInfo>) -> ConstructorInitInfo {
		ConstructorInitInfo { constructor_mth, field_inits }
	}
}

/// Java `(FieldInfo) ((IndexInsnNode) insn).getIndex()` (both casts).
fn index_as_field_info(cx: &Ctx<'_>, insn: InsnId) -> FieldInfoId {
	if !matches!(cx.body().insns[insn].kind, InsnNodeKind::IndexInsnNode(..)) {
		panic!("ClassCastException: InsnNode cannot be cast to IndexInsnNode");
	}
	match IndexInsnNode::get_index(cx, insn) {
		InsnIndex::Field(fi) => *fi,
		_ => panic!("ClassCastException: index cannot be cast to FieldInfo"),
	}
}

/// Key of a `HashSet<FieldInfo>`: `FieldInfo.equals`/`hashCode` read name, type and declClass type
/// (all final), as `InfoStorage` keys them.
fn field_info_key(root: &RootNode, fi: FieldInfoId) -> FieldInfoKey {
	FieldInfoKey::new(
		FieldInfo::get_name(root, fi),
		FieldInfo::get_type(root, fi),
		ClassInfo::get_type(root, FieldInfo::get_decl_class(root, fi)),
	)
}

/// Key of a `HashMap<FieldNode, _>`: `FieldNode.equals`/`hashCode` delegate to its `fieldInfo`.
fn field_node_key(root: &RootNode, field: FieldId) -> FieldInfoKey {
	field_info_key(root, FieldNode::get_field_info(root, field))
}

/// Java `List<FieldNode>.indexOf(field)` (FieldNode `equals`).
fn field_list_index_of(root: &RootNode, list: &[FieldId], field: FieldId) -> i32 {
	match list.iter().position(|&f| FieldNode::java_equals(root, field, f)) {
		Some(i) => i as i32,
		None => -1,
	}
}

fn move_static_fields_init(cx: &mut Ctx<'_>, cls: ClassId) {
	let class_init_mth: Option<MethodId> = ClassNode::get_class_init_mth(cx.root, cls);
	let class_init_mth = match class_init_mth {
		None => return,
		Some(m) => m,
	};
	if !MethodNode::get_access_flags(cx.root, class_init_mth).is_static()
		|| MethodNode::is_no_code(cx.root, class_init_mth)
		|| MethodNode::get_basic_blocks(cx, class_init_mth).is_none()
	{
		return;
	}
	{
		let root: &RootNode = &*cx.root;
		if list_utils::none_match(ClassNode::get_fields(root, cls), |&f| FieldNode::is_static(root, f)) {
			return;
		}
	}
	while process_static_fields(cx, cls, class_init_mth) {
		// sometimes instructions moved to field init prevent from vars inline -> inline and try again
		code_shrink_visitor::shrink_method(&mut cx.for_mth(class_init_mth), class_init_mth);
	}
}

fn process_static_fields(cx: &mut Ctx<'_>, cls: ClassId, class_init_mth: MethodId) -> bool {
	let cx: &mut Ctx<'_> = &mut cx.for_mth(class_init_mth);
	let mut inits: JList<FieldInitInfo> = collect_fields_init(cx, cls, class_init_mth, InsnType::SPUT);
	if inits.is_empty() {
		return false;
	}
	// ignore field init constant if field initialized in class init method
	for field_init in inits.iter().copied() {
		let field: FieldId = field_init.field_node;
		if FieldNode::get_access_flags(cx.root, field).is_final() {
			cx.root.arenas.fields[field].remove_i_jadx_attr_type(&jadx_attr_type::CONSTANT_VALUE);
		}
	}
	filter_fields_init(cx, &mut inits);
	if inits.is_empty() {
		return false;
	}
	for field_init in inits.iter().copied() {
		let insn: InsnId = field_init.put_insn;
		let arg: ArgId = InsnNode::get_arg(cx, insn, 0);
		if InsnArg::is_insn_wrap(cx, arg) {
			let wrap_insn = InsnWrapArg::get_wrap_insn(cx, arg);
			cx.body_mut().insns[wrap_insn].add_a_flag(AFlag::DECLARE_VAR);
		}
		insn_remover::remove_method_node_insn_node(cx, class_init_mth, Some(insn));
		add_field_init_attr(cx, class_init_mth, field_init.field_node, insn);
	}
	fix_fields_order(cx, cls, &inits);
	true
}

fn move_common_fields_init(cx: &mut Ctx<'_>, cls: ClassId) {
	{
		let root: &RootNode = &*cx.root;
		if list_utils::none_match(ClassNode::get_fields(root, cls), |&f| FieldNode::is_instance(root, f)) {
			return;
		}
	}
	let constructors: JList<MethodId> = get_constructors_list(cx, cls);
	if constructors.is_empty() {
		return;
	}
	let mut info_list: JList<ConstructorInitInfo> = JList::with_capacity(constructors.len());
	for constructor_mth in constructors.iter().copied() {
		let cx: &mut Ctx<'_> = &mut cx.for_mth(constructor_mth);
		let mut inits: JList<FieldInitInfo> = collect_fields_init(cx, cls, constructor_mth, InsnType::IPUT);
		filter_fields_init(cx, &mut inits);
		if inits.is_empty() {
			return;
		}
		info_list.add(ConstructorInitInfo::new(constructor_mth, inits));
	}
	// compare collected instructions
	// JAVA: `ConstructorInitInfo common` is a reference into infoList; held here as its index.
	let mut common: Option<usize> = None;
	for (i, info) in info_list.iter().enumerate() {
		let common_idx = match common {
			None => {
				common = Some(i);
				continue;
			}
			Some(c) => c,
		};
		let common_info = &info_list[common_idx];
		if !compare_field_inits(cx, common_info.constructor_mth, &common_info.field_inits, info.constructor_mth, &info.field_inits) {
			return;
		}
	}
	let common_idx = match common {
		None => return,
		Some(c) => c,
	};
	// all checks passed
	for info in info_list.iter() {
		let constructor_mth = info.constructor_mth;
		let cx: &mut Ctx<'_> = &mut cx.for_mth(constructor_mth);
		for field_init in info.field_inits.iter().copied() {
			let put_insn: InsnId = field_init.put_insn;
			let arg: ArgId = InsnNode::get_arg(cx, put_insn, 0);
			if InsnArg::is_insn_wrap(cx, arg) {
				let wrap_insn = InsnWrapArg::get_wrap_insn(cx, arg);
				cx.body_mut().insns[wrap_insn].add_a_flag(AFlag::DECLARE_VAR);
			}
			insn_remover::remove_method_node_insn_node(cx, constructor_mth, Some(put_insn));
		}
	}
	let common_info = &info_list[common_idx];
	let common_mth = common_info.constructor_mth;
	{
		let cx: &mut Ctx<'_> = &mut cx.for_mth(common_mth);
		for field_init in common_info.field_inits.iter().copied() {
			add_field_init_attr(cx, common_mth, field_init.field_node, field_init.put_insn);
		}
		// the put insns read by fixFieldsOrder live in the common constructor's body
		fix_fields_order(cx, cls, &common_info.field_inits);
	}
}

/// `cx` must be scoped to `mth` (`cx.for_mth(mth)`).
fn collect_fields_init(cx: &mut Ctx<'_>, cls: ClassId, mth: MethodId, put_type: InsnType) -> JList<FieldInitInfo> {
	let mut fields_init: JList<FieldInitInfo> = JList::new();
	let mut single_path_blocks: HashSet<BlockKey> = HashSet::new();
	let enter_block: Option<BlockId> = MethodNode::get_enter_block(cx, mth);
	block_utils::visit_single_path(&*cx, enter_block, |cx: &Ctx<'_>, b: BlockId| {
		// Java `singlePathBlocks::add`
		single_path_blocks.add(BlockKey::of(cx, b));
	});

	let mut can_reorder = true;
	// JAVA: for-each over mth.getBasicBlocks() / block.getInstructions(); the body only reads them.
	let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
	for block in blocks {
		let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
		for insn in insns {
			let mut field_insn = false;
			if InsnNode::get_type(cx, insn) == put_type {
				let put_insn: InsnId = insn;
				let field: FieldInfoId = index_as_field_info(cx, put_insn);
				let cls_info = ClassNode::get_class_info(cx.root, cls);
				if ClassInfo::java_equals(cx.root, FieldInfo::get_decl_class(cx.root, field), Some(cls_info)) {
					let fn_: Option<FieldId> = ClassNode::search_field(cx.root, cls, field);
					if let Some(fn_) = fn_ {
						let can_move = can_reorder && single_path_blocks.contains(&BlockKey::of(cx, block));
						fields_init.add(FieldInitInfo::new(fn_, put_insn, can_move));
						field_insn = true;
					}
				}
			}
			if !field_insn && can_reorder && !InsnNode::can_reorder(cx, insn) {
				can_reorder = false;
			}
		}
	}
	fields_init
}

/// `cx` must be scoped to the method the inits were collected from.
fn filter_fields_init(cx: &mut Ctx<'_>, inits: &mut JList<FieldInitInfo>) {
	// exclude fields initialized several times
	// JAVA: Collectors.toMap(fi -> fi.fieldNode, fi -> 1, Integer::sum) (a HashMap keyed by
	// FieldNode.equals; the entry keeps the first FieldNode), then the keys with count > 1 mapped to
	// FieldInfo into a HashSet. Only membership of the result is ever read.
	let mut excluded_fields: HashSet<FieldInfoKey> = HashSet::new();
	{
		let root: &RootNode = &*cx.root;
		let mut counts: HashMap<FieldInfoKey, (FieldId, i32)> = HashMap::new();
		for fi in inits.iter() {
			let key = field_node_key(root, fi.field_node);
			match counts.get_mut(&key) {
				Some((_, v)) => *v = v.wrapping_add(1),
				None => {
					counts.insert(key, (fi.field_node, 1));
				}
			}
		}
		for (_, (k, v)) in counts.iter() {
			if *v > 1 {
				excluded_fields.add(field_node_key(root, *k));
			}
		}
	}

	for init_info in inits.iter().copied() {
		if !check_insn(cx, init_info) {
			excluded_fields.add(field_node_key(cx.root, init_info.field_node));
		}
	}
	if !excluded_fields.is_empty() {
		let mut changed: bool;
		loop {
			changed = false;
			for init_info in inits.iter().copied() {
				let field_info: FieldInfoKey = field_node_key(cx.root, init_info.field_node);
				if excluded_fields.contains(&field_info) {
					continue;
				}
				if insn_use_excluded_field(cx, init_info, &excluded_fields) {
					excluded_fields.add(field_info);
					changed = true;
				}
			}
			if !changed {
				break;
			}
		}
	}

	// apply
	if !excluded_fields.is_empty() {
		let root: &RootNode = &*cx.root;
		inits.remove_if(|fi| excluded_fields.contains(&field_node_key(root, fi.field_node)));
	}
}

fn check_insn(cx: &Ctx<'_>, init_info: FieldInitInfo) -> bool {
	if !init_info.can_move {
		return false;
	}
	let insn: InsnId = init_info.put_insn;
	let arg: ArgId = InsnNode::get_arg(cx, insn, 0);
	if InsnArg::is_insn_wrap(cx, arg) {
		let wrap_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, arg);
		if !InsnNode::can_reorder(cx, wrap_insn) && cx.body().insns[insn].contains_i_jadx_attr_type(&a_type::EXC_CATCH) {
			return false;
		}
	} else {
		return InsnArg::is_literal(cx, arg) || InsnArg::is_this(cx, arg);
	}
	// JAVA: HashSet<RegisterArg>; only checked with an all-match below, so duplicates don't matter.
	let mut regs: JList<ArgId> = JList::new();
	InsnNode::get_register_args(cx, insn, &mut regs);
	if !regs.is_empty() {
		for reg in regs.iter().copied() {
			if !InsnArg::is_this(cx, reg) {
				return false;
			}
		}
	}
	true
}

fn insn_use_excluded_field(cx: &mut Ctx<'_>, init_info: FieldInitInfo, excluded_fields: &HashSet<FieldInfoKey>) -> bool {
	if excluded_fields.is_empty() {
		return false;
	}
	let insn: InsnId = init_info.put_insn;
	let static_field = InsnNode::get_type(cx, insn) == InsnType::SPUT;
	let use_type = if static_field { InsnType::SGET } else { InsnType::IGET };
	// exclude if init code use any excluded field
	let exclude: Option<bool> = InsnNode::visit_insns_function(cx, insn, &mut |cx: &mut Ctx<'_>, inner_insn: InsnId| {
		if InsnNode::get_type(cx, inner_insn) == use_type {
			let field_info: FieldInfoId = index_as_field_info(cx, inner_insn);
			if excluded_fields.contains(&field_info_key(cx.root, field_info)) {
				return Some(true);
			}
		}
		None
	});
	// Java `Objects.equals(exclude, Boolean.TRUE)`
	exclude == Some(true)
}

/// `cx` must be scoped to the method the inits were collected from.
fn fix_fields_order(cx: &mut Ctx<'_>, cls: ClassId, inits: &[FieldInitInfo]) {
	let ordered_fields: JList<FieldId> = process_fields_dependencies(cx, cls, inits);
	apply_fields_order(cx, cls, &ordered_fields);
}

fn process_fields_dependencies(cx: &mut Ctx<'_>, cls: ClassId, inits: &[FieldInitInfo]) -> JList<FieldId> {
	let ordered_fields: JList<FieldId> = utils::collection_map(inits, |v| v.field_node);
	// collect dependant fields
	// JAVA: HashMap<FieldNode, List<FieldNode>> keyed by FieldNode.equals; lookup-only (never iterated).
	let mut deps: HashMap<FieldInfoKey, JList<FieldId>> = HashMap::with_capacity(inits.len());
	for init_info in inits.iter().copied() {
		let insn: InsnId = init_info.put_insn;
		let static_field = InsnNode::get_type(cx, insn) == InsnType::SPUT;
		let use_type = if static_field { InsnType::SGET } else { InsnType::IGET };
		InsnNode::visit_insns_consumer(cx, insn, &mut |cx: &mut Ctx<'_>, sub_insn: InsnId| {
			if InsnNode::get_type(cx, sub_insn) == use_type {
				let field_info: FieldInfoId = index_as_field_info(cx, sub_insn);
				let root: &RootNode = &*cx.root;
				let cls_info = ClassNode::get_class_info(root, cls);
				if ClassInfo::java_equals(root, FieldInfo::get_decl_class(root, field_info), Some(cls_info)) {
					let dep_field: Option<FieldId> = ClassNode::search_field(root, cls, field_info);
					if let Some(dep_field) = dep_field {
						// Java `deps.computeIfAbsent(initInfo.fieldNode, k -> new ArrayList<>()).add(depField)`
						deps.compute_if_absent(field_node_key(root, init_info.field_node), |_| JList::new()).add(dep_field);
					}
				}
			}
		});
	}
	if deps.is_empty() {
		return ordered_fields;
	}
	let root: &RootNode = &*cx.root;
	// build new list with deps fields before usage field
	let mut result: JList<FieldId> = JList::new();
	for field in ordered_fields.iter().copied() {
		let idx: i32 = field_list_index_of(root, &result, field);
		let field_deps: Option<Vec<FieldId>> = deps.get(&field_node_key(root, field)).map(|list| list.to_vec());
		let field_deps = match field_deps {
			None => {
				if idx == -1 {
					result.add(field);
				}
				continue;
			}
			Some(d) => d,
		};
		if idx == -1 {
			for dep_field in field_deps.iter().copied() {
				// Java `result.contains(depField)`
				if field_list_index_of(root, &result, dep_field) == -1 {
					result.add(dep_field);
				}
			}
			result.add(field);
			continue;
		}
		for dep_field in field_deps.iter().copied() {
			let dep_idx: i32 = field_list_index_of(root, &result, dep_field);
			if dep_idx == -1 {
				result.insert(idx as usize, dep_field);
			} else if dep_idx > idx {
				result.remove_at(dep_idx as usize);
				result.insert(idx as usize, dep_field);
			}
		}
	}
	result
}

fn apply_fields_order(cx: &mut Ctx<'_>, cls: ClassId, ordered_fields: &[FieldId]) {
	let root: &RootNode = &*cx.root;
	let cls_fields: &[FieldId] = ClassNode::get_fields(root, cls);
	// check if already ordered
	// Java `Collections.indexOfSubList(clsFields, orderedFields) != -1` (FieldNode equals).
	let ordered = {
		let source_size = cls_fields.len();
		let target_size = ordered_fields.len();
		let mut found = false;
		if target_size <= source_size {
			let max_candidate = source_size - target_size;
			for candidate in 0..=max_candidate {
				if (0..target_size).all(|i| FieldNode::java_equals(root, ordered_fields[i], cls_fields[candidate + i])) {
					found = true;
					break;
				}
			}
		}
		found
	};
	if !ordered {
		// Java `clsFields.removeAll(orderedFields)`: removal decided by FieldNode equals against the
		// current elements, computed before taking the mutable list (retain visits each once, in order).
		let remove_flags: Vec<bool> = cls_fields
			.iter()
			.map(|&f| ordered_fields.iter().any(|&o| FieldNode::java_equals(root, o, f)))
			.collect();
		let cls_fields_mut: &mut JList<FieldId> = ClassNode::get_fields_mut(cx.root, cls);
		let mut i = 0usize;
		cls_fields_mut.remove_if(|_| {
			let r = remove_flags[i];
			i += 1;
			r
		});
		// Java `clsFields.addAll(orderedFields)`
		cls_fields_mut.add_all(ordered_fields.iter().copied());
	}
}

/// `base` put insns live in `base_mth`'s body, `other` put insns in `other_mth`'s body.
fn compare_field_inits(
	_cx: &Ctx<'_>,
	_base_mth: MethodId,
	base: &[FieldInitInfo],
	_other_mth: MethodId,
	other: &[FieldInitInfo],
) -> bool {
	if base.len() != other.len() {
		return false;
	}
	let count = base.len();
	for i in 0..count {
		let _base_insn: InsnId = base[i].put_insn;
		let _other_insn: InsnId = other[i].put_insn;
		// JAVA: `baseInsn.isSame(otherInsn)`; the two insns live in different constructor bodies.
		// InsnNode::is_same (and every subclass is_same it dispatches to) reads both insns through
		// cx.body(), and InsnTree::copy_into of the other insn into base's body hits
		// todo!("cross-body attr copy: InsnTree sVar") for the RegisterArgs (`this`, value regs).
		let same: bool = todo!(
			"needs core::dex::nodes::insn_node::InsnNode::is_same_cross_body(cx, base_mth, base_insn, other_mth, other_insn) (ExtractFieldInit.java:366 baseInsn.isSame(otherInsn) across two constructor bodies)"
		);
		if !same {
			return false;
		}
	}
	true
}

fn get_constructors_list(cx: &mut Ctx<'_>, cls: ClassId) -> JList<MethodId> {
	let mut list: JList<MethodId> = JList::new();
	// JAVA: for-each over cls.getMethods(); the body does not modify the list.
	let methods: Vec<MethodId> = ClassNode::get_methods(cx.root, cls).to_vec();
	for mth in methods {
		let acc_flags: AccessInfo = MethodNode::get_access_flags(cx.root, mth);
		if !acc_flags.is_static() && acc_flags.is_constructor() {
			list.add(mth);
			if MethodNode::is_no_code(cx.root, mth) || {
				let mcx: &mut Ctx<'_> = &mut cx.for_mth(mth);
				// Java isAllBlocksEmpty(null) is true (Utils.isEmpty), same as for an empty list.
				block_utils::is_all_blocks_empty(&*mcx, MethodNode::get_basic_blocks(&*mcx, mth).unwrap_or(&[]))
			} {
				return JList::empty_list();
			}
		}
	}
	list
}

/// `cx` must be scoped to `mth`.
fn add_field_init_attr(cx: &mut Ctx<'_>, mth: MethodId, field: FieldId, put_insn: InsnId) {
	let assign_insn: InsnId;
	let fld_arg: ArgId = InsnNode::get_arg(cx, put_insn, 0);
	if InsnArg::is_insn_wrap(cx, fld_arg) {
		assign_insn = InsnWrapArg::get_wrap_insn(cx, fld_arg);
	} else {
		assign_insn = insn_node::wrap_arg(cx, fld_arg);
	}
	// OWNERSHIP.tsv: FieldInitInsnAttr.insn is detached -> owned InsnTree copied out of this body
	// (PORTING.md resolved question 11f: storing site -> InsnTree::copy_from).
	let insn_tree: InsnTree = InsnTree::copy_from(&*cx, assign_insn);
	let attr: AttrRef<dyn Attr> = Shared::new(FieldInitInsnAttr::new(mth, insn_tree)).upcast(|a| a as _);
	cx.root.arenas.fields[field].add_attr_i_jadx_attribute(attr);
}
