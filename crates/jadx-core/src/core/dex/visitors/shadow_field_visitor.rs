// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/ShadowFieldVisitor.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, ClassId, FieldId, FieldInfoId, InsnId, MethodId};
use crate::java::hash::JavaHash;
use crate::java::util::{HashMap, HashSet, JavaEnum};
use crate::java::{JList, JResult, JStr, JStrBuilder};

/// Java annotation on the class:
/// `@JadxVisitor(name = "ShadowFieldVisitor", desc = "Fix shadowed field access",
/// runAfter = TypeInferenceVisitor.class, runBefore = CodeShrinkVisitor.class)`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { TypeInferenceVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor"),
	];
	// JAVA: runBefore = { CodeShrinkVisitor.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.shrink.CodeShrinkVisitor"),
	];
	JadxVisitor::new(JStr::from("ShadowFieldVisitor"), JStr::from("Fix shadowed field access"))
		.with_run_after(RUN_AFTER)
		.with_run_before(RUN_BEFORE)
}

/// Java `public class ShadowFieldVisitor extends AbstractVisitor` (TYPES.tsv scope `value`,
/// identity equality: no `PartialEq`).
pub struct ShadowFieldVisitor {
	/// Java `private Map<String, FieldFixInfo> fixInfoMap;` (a `HashMap`, set in `init`): lookup
	/// only. OWNERSHIP.tsv: `Option<java_util::HashMap<JStr, FieldFixInfo>>`.
	fix_info_map: Option<HashMap<JStr, FieldFixInfo>>,
}

impl ShadowFieldVisitor {
	/// Java implicit default constructor.
	pub fn new() -> ShadowFieldVisitor {
		ShadowFieldVisitor { fix_info_map: None }
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for ShadowFieldVisitor {
	fn default() -> Self {
		Self::new()
	}
}

/// Java `Object.getClass()` for `ShadowFieldVisitor`.
impl crate::java::JavaObject for ShadowFieldVisitor {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.ShadowFieldVisitor"
	}
}

impl IDexTreeVisitor for ShadowFieldVisitor {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("ShadowFieldVisitor")
	}

	/// Java `@Override public void init(RootNode root)`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		let mut map: HashMap<JStr, FieldFixInfo> = HashMap::new();
		// JAVA: for (ClassNode cls : root.getClasses(true)) — the class list is not modified by
		// the loop body (only warn comments are added), so a snapshot of the IDs is equivalent.
		let classes: Vec<ClassId> = root.get_classes_boolean(true).to_vec();
		for cls in classes {
			let field_fix_map: HashMap<FieldInfoKey, FieldFixType> = search_shadowed_fields(root, cls);
			if !field_fix_map.is_empty() {
				let mut fix_info = FieldFixInfo::new();
				fix_info.field_fix_map = Some(field_fix_map);
				map.insert(ClassNode::get_raw_name(root, cls), fix_info);
			}
		}
		self.fix_info_map = Some(map);
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		Ok(true)
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if MethodNode::is_no_code(&*cx.root, mth) {
			return Ok(());
		}
		// JAVA: fixInfoMap is null only if init() was not called; the NPE then happens at the
		// first fixInfoMap.get(..) in processInsn, which is where the Option is unwrapped.
		fix_shadow_field_access(cx, mth, self.fix_info_map.as_ref());
		Ok(())
	}
}

/// Java `private static class FieldFixInfo` (TYPES.tsv scope `value`, identity equality).
struct FieldFixInfo {
	/// Java `Map<FieldInfo, FieldFixType> fieldFixMap;` (lookup only).
	/// OWNERSHIP.tsv: `Option<java_util::HashMap<FieldInfoId, FieldFixType>>`, keyed here by `FieldInfoKey`
	/// (`FieldInfoId` has no `JavaHash`). `FieldInfo` objects
	/// are interned by `InfoStorage`, so ID equality is Java `equals`.
	field_fix_map: Option<HashMap<FieldInfoKey, FieldFixType>>,
}

impl FieldFixInfo {
	/// Java implicit default constructor.
	fn new() -> FieldFixInfo {
		FieldFixInfo { field_fix_map: None }
	}
}

/// Key of Java `Map<FieldInfo, FieldFixType>` (PORTING.md "XKey"): `FieldInfo.equals` compares
/// declClass/name/type, and `FieldInfo` objects are interned by `InfoStorage`, so ID equality is
/// Java `equals`; `hashCode()` is `FieldInfo.hashCode()` (final fields, precomputed).
#[derive(Clone, Copy)]
struct FieldInfoKey {
	id: FieldInfoId,
	hash: i32,
}

impl FieldInfoKey {
	fn of(root: &RootNode, id: FieldInfoId) -> FieldInfoKey {
		FieldInfoKey { id, hash: FieldInfo::java_hash(root, id) }
	}
}

impl PartialEq for FieldInfoKey {
	fn eq(&self, o: &FieldInfoKey) -> bool {
		self.id == o.id
	}
}

impl Eq for FieldInfoKey {}

impl JavaHash for FieldInfoKey {
	fn java_hash(&self) -> i32 {
		self.hash
	}
}

/// Java `private enum FieldFixType`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(non_camel_case_types)]
enum FieldFixType {
	SUPER,
	CAST,
}

impl JavaEnum for FieldFixType {
	/// Java `FieldFixType.values()` (declaration order).
	const VALUES: &'static [Self] = &[FieldFixType::SUPER, FieldFixType::CAST];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl FieldFixType {
	/// Java `Enum.name()`.
	#[allow(dead_code)]
	fn name(self) -> &'static str {
		match self {
			FieldFixType::SUPER => "SUPER",
			FieldFixType::CAST => "CAST",
		}
	}
}

/// Java `private static Map<FieldInfo, FieldFixType> searchShadowedFields(ClassNode thisCls)`.
/// Takes `&mut RootNode` because `collectAllInstanceFields` may add warn comments to classes.
fn search_shadowed_fields(root: &mut RootNode, this_cls: ClassId) -> HashMap<FieldInfoKey, FieldFixType> {
	let all_fields: JList<FieldId> = collect_all_instance_fields(root, this_cls);
	if all_fields.is_empty() {
		// JAVA: Collections.emptyMap() — the caller only checks isEmpty() and drops it.
		return HashMap::new();
	}
	let mut map_by_name: HashMap<JStr, JList<FieldId>> = group_by_name(root, &all_fields);
	map_by_name.retain(|_, v| v.len() != 1);
	if map_by_name.is_empty() {
		// JAVA: Collections.emptyMap()
		return HashMap::new();
	}
	let mut fix_map: HashMap<FieldInfoKey, FieldFixType> = HashMap::new();
	for fields in map_by_name.values() {
		let from_this_cls: bool = FieldNode::get_parent_class(root, fields[0]) == this_cls;
		if from_this_cls && fields.len() == 2 {
			// only one super class contains same field => can use super
			let other_field: FieldId = fields[1];
			if FieldNode::get_parent_class(root, other_field) != this_cls {
				let other_info: FieldInfoId = FieldNode::get_field_info(root, other_field);
				fix_map.insert(FieldInfoKey::of(root, other_info), FieldFixType::SUPER);
			}
		} else {
			// several super classes contains same field => can't use super, need cast to exact class
			for &field in fields.iter() {
				if FieldNode::get_parent_class(root, field) != this_cls {
					let info: FieldInfoId = FieldNode::get_field_info(root, field);
					fix_map.insert(FieldInfoKey::of(root, info), FieldFixType::CAST);
				}
			}
		}
	}
	fix_map
}

/// Java `private static Map<String, List<FieldNode>> groupByName(List<FieldNode> allFields)`.
fn group_by_name(root: &RootNode, all_fields: &[FieldId]) -> HashMap<JStr, JList<FieldId>> {
	let mut group_by_name: HashMap<JStr, JList<FieldId>> = HashMap::with_capacity(all_fields.len());
	for &field in all_fields {
		group_by_name.compute_if_absent(FieldNode::get_name(root, field), |_k| JList::new()).add(field);
	}
	group_by_name
}

/// Element of Java `Set<ClassNode> visited` (a `HashSet` keyed by `ClassNode.equals` /
/// `hashCode`, PORTING.md "XKey"). `ClassNode.equals`: same node, else `clsInfo.equals(..)` =
/// same `ClassInfo`, else `ClassInfo.type` equal; `hashCode` is `clsInfo.hashCode()` =
/// `type.hashCode()`. `clsInfo` and its `type` are final, so the key never changes while held.
struct ClassNodeKey {
	id: ClassId,
	cls_info_type: ArgType,
}

impl ClassNodeKey {
	fn of(root: &RootNode, id: ClassId) -> ClassNodeKey {
		let cls_info = ClassNode::get_class_info(root, id);
		ClassNodeKey { id, cls_info_type: ClassInfo::get_type(root, cls_info).clone() }
	}
}

impl PartialEq for ClassNodeKey {
	fn eq(&self, o: &ClassNodeKey) -> bool {
		if self.id == o.id {
			return true;
		}
		// ClassInfo.equals: `this == obj` (interned, implied by the type check) then `type.equals`.
		self.cls_info_type == o.cls_info_type
	}
}

impl Eq for ClassNodeKey {}

impl JavaHash for ClassNodeKey {
	fn java_hash(&self) -> i32 {
		self.cls_info_type.java_hash()
	}
}

/// Java `private static List<FieldNode> collectAllInstanceFields(ClassNode cls)`.
fn collect_all_instance_fields(root: &mut RootNode, cls: ClassId) -> JList<FieldId> {
	let mut fields_list: JList<FieldId> = JList::new();
	let mut visited: HashSet<ClassNodeKey> = HashSet::new();
	let mut current_class: Option<ClassId> = Some(cls);
	while let Some(cur) = current_class {
		if !visited.add(ClassNodeKey::of(root, cur)) {
			// JAVA: "Found 'super' loop in classes: " + visited — AbstractCollection.toString():
			// "[" + elements (ClassNode.toString()) joined by ", " + "]", in HashSet order.
			let mut msg = JStrBuilder::new();
			msg.append_str("Found 'super' loop in classes: ");
			msg.append_str("[");
			let mut first = true;
			for key in visited.iter() {
				if !first {
					msg.append_str(", ");
				}
				first = false;
				msg.append(&ClassNode::to_jstring(root, key.id));
			}
			msg.append_str("]");
			let msg: JStr = msg.build();
			let visited_ids: Vec<ClassId> = visited.iter().map(|k| k.id).collect();
			for c in visited_ids {
				ClassNode::add_warn_comment_string(root, c, msg.clone());
			}
			return fields_list;
		}
		for &field in ClassNode::get_fields(root, cur) {
			if !FieldNode::get_access_flags(root, field).is_static() {
				fields_list.add(field);
			}
		}
		let super_class: Option<ArgType> = ClassNode::get_super_class(root, cur);
		let super_class = match super_class {
			None => break,
			Some(super_class) => super_class,
		};
		// JAVA: cls.root().resolveClass(superClass)
		current_class = root.resolve_class_arg_type(&super_class);
	}
	fields_list
}

/// Java `private static void fixShadowFieldAccess(MethodNode mth, Map<String, FieldFixInfo> fixInfoMap)`.
fn fix_shadow_field_access(cx: &mut Ctx<'_>, mth: MethodId, fix_info_map: Option<&HashMap<JStr, FieldFixInfo>>) {
	// JAVA: for (BlockNode block : mth.getBasicBlocks()) — the block list is not modified by the
	// loop body, so a snapshot of the block IDs is equivalent.
	let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
	for block in blocks {
		// JAVA: for (InsnNode insn : block.getInstructions()) — processInsn only replaces args
		// inside an instruction (wrapInstruction), never the block's instruction list.
		let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
		for insn in insns {
			process_insn(cx, mth, insn, fix_info_map);
		}
	}
}

/// Java `private static void processInsn(MethodNode mth, InsnNode insn, Map<String, FieldFixInfo> fixInfoMap)`.
fn process_insn(cx: &mut Ctx<'_>, mth: MethodId, insn: InsnId, fix_info_map: Option<&HashMap<JStr, FieldFixInfo>>) {
	let field_info: Option<FieldInfoId> = get_field_info(cx, insn);
	let field_info = match field_info {
		None => return,
		Some(field_info) => field_info,
	};
	let arg: ArgId = InsnNode::get_arg(cx, insn, InsnNode::get_args_count(cx, insn).wrapping_sub(1));
	let type_: ArgType = InsnArg::get_type(cx, arg).expect("NPE: arg.getType()");
	if !type_.is_type_known() || !type_.is_object() {
		return;
	}
	let field_fix_info: Option<&FieldFixInfo> =
		fix_info_map.expect("NPE: fixInfoMap").get(&type_.get_object());
	let field_fix_info = match field_fix_info {
		None => return,
		Some(field_fix_info) => field_fix_info,
	};
	let field_fix_type: Option<FieldFixType> = field_fix_info
		.field_fix_map
		.as_ref()
		.expect("NPE: fieldFixInfo.fieldFixMap")
		.get(&FieldInfoKey::of(&*cx.root, field_info))
		.copied();
	let field_fix_type = match field_fix_type {
		None => return,
		Some(field_fix_type) => field_fix_type,
	};
	fix_field_access(cx, mth, field_info, field_fix_type, arg);
}

/// Java `@Nullable private static FieldInfo getFieldInfo(InsnNode insn)`.
fn get_field_info(cx: &Ctx<'_>, insn: InsnId) -> Option<FieldInfoId> {
	match InsnNode::get_type(cx, insn) {
		InsnType::IPUT | InsnType::IGET => {
			// JAVA: (FieldInfo) ((IndexInsnNode) insn).getIndex()
			match IndexInsnNode::get_index(cx, insn) {
				InsnIndex::Field(f) => Some(*f),
				InsnIndex::Type(_) => panic!("ClassCastException: ArgType cannot be cast to FieldInfo"),
			}
		}
		_ => None,
	}
}

/// Java `private static void fixFieldAccess(MethodNode mth, FieldInfo fieldInfo, FieldFixType fieldFixType, InsnArg arg)`.
fn fix_field_access(cx: &mut Ctx<'_>, mth: MethodId, field_info: FieldInfoId, field_fix_type: FieldFixType, arg: ArgId) {
	if field_fix_type == FieldFixType::SUPER {
		if InsnArg::is_this(cx, arg) {
			// convert 'this' to 'super'
			cx.body_mut().args[arg].add_a_flag(AFlag::SUPER);
			return;
		}
	}
	// apply cast
	let decl_cls_type: ArgType = ClassInfo::get_type(&*cx.root, FieldInfo::get_decl_class(&*cx.root, field_info)).clone();
	let cast_insn: InsnId = IndexInsnNode::new(cx, InsnType::CAST, InsnIndex::Type(decl_cls_type), 1);
	let dup: ArgId = InsnArg::duplicate(cx, arg);
	InsnNode::add_arg(cx, cast_insn, dup);
	cx.body_mut().insns[cast_insn].add_a_flag(AFlag::SYNTHETIC);
	cx.body_mut().insns[cast_insn].add_a_flag(AFlag::EXPLICIT_CAST);
	InsnArg::wrap_instruction_method_node_insn_node_boolean(cx, arg, mth, cast_insn, false);
}
