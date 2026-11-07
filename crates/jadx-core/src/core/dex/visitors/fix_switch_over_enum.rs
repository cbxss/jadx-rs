// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/FixSwitchOverEnum.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::enum_class_attr::{EnumClassAttr, EnumField};
use crate::core::dex::attributes::nodes::enum_map_attr::EnumMapAttr;
use crate::core::dex::attributes::nodes::region_ref_attr::RegionRefAttr;
use crate::core::dex::info::access_info::AccessInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::literal_arg::LiteralArg;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::switch_insn::{SwitchInsn, SwitchKey};
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::i_field_info_ref::FieldInfoRef;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::regions::switch_region::SwitchRegion;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::dex::visitors::shrink::code_shrink_visitor;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{ArgId, AttrRef, BlockId, ClassId, FieldId, InsnId, MethodId, RegionId, Shared};
use crate::java::object::JavaObject;
use crate::java::{JResult, JStr, JavaBoxed};

/// Java annotation on the class:
/// `@JadxVisitor(name = "FixSwitchOverEnum", desc = "Simplify synthetic code in switch over enum",
/// runAfter = { CodeShrinkVisitor.class, EnumVisitor.class })`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { CodeShrinkVisitor.class, EnumVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.shrink.CodeShrinkVisitor"),
		crate::java::JClass::of("jadx.core.dex.visitors.EnumVisitor"),
	];
	JadxVisitor::new(JStr::from("FixSwitchOverEnum"), JStr::from("Simplify synthetic code in switch over enum"))
		.with_run_after(RUN_AFTER)
}

/// Java `public class FixSwitchOverEnum extends AbstractVisitor` (stateless).
pub struct FixSwitchOverEnum;

crate::java_object!(FixSwitchOverEnum, "jadx.core.dex.visitors.FixSwitchOverEnum");

impl FixSwitchOverEnum {
	pub fn new() -> FixSwitchOverEnum {
		FixSwitchOverEnum
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for FixSwitchOverEnum {
	fn default() -> Self {
		Self::new()
	}
}

impl IDexTreeVisitor for FixSwitchOverEnum {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	/// PORTING "Identity hash and class names": `JStr::from(self.java_simple_name())`
	/// (`abstract_visitor::get_name` does not take the visitor yet, so it is spelled out here).
	fn get_name(&self) -> JStr {
		JStr::from(self.java_simple_name())
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// no op implementation
		Ok(())
	}

	/// Java `@Override public boolean visit(ClassNode cls) throws JadxException`.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		init_cls_enum_map(cx, cls);
		Ok(true)
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if MethodNode::is_no_code(&*cx.root, mth) {
			return Ok(());
		}
		let mut changed = false;
		// JAVA: for (BlockNode block : mth.getBasicBlocks()) / for (InsnNode insn : block.getInstructions())
		// — processEnumSwitch only replaces switch args and keys, never the block or instruction
		// lists, so snapshots are equivalent.
		let blocks: Vec<BlockId> =
			MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
		for block in blocks {
			let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
			for insn in insns {
				if InsnNode::get_type(cx, insn) == InsnType::SWITCH
					&& !cx.body().insns[insn].contains_a_flag(AFlag::REMOVE)
				{
					// JAVA: (SwitchInsn) insn — same InsnId; the type is SWITCH.
					changed |= process_enum_switch(cx, mth, insn);
				}
			}
		}
		if changed {
			code_shrink_visitor::shrink_method(cx, mth);
		}
		Ok(())
	}
}

/// Java `private static boolean processEnumSwitch(MethodNode mth, SwitchInsn insn)`.
fn process_enum_switch(cx: &mut Ctx<'_>, mth: MethodId, insn: InsnId) -> bool {
	let arg: ArgId = InsnNode::get_arg(cx, insn, 0);
	if !InsnArg::is_insn_wrap(cx, arg) {
		return false;
	}
	let wrap_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, arg);
	match InsnNode::get_type(cx, wrap_insn) {
		InsnType::AGET => {
			return process_remapped_enum_switch(cx, mth, insn, wrap_insn, arg);
		}
		InsnType::INVOKE => {
			// JAVA: (InvokeNode) wrapInsn — same InsnId; the type is INVOKE.
			return process_direct_enum_switch(cx, mth, insn, wrap_insn, arg);
		}
		_ => {}
	}
	false
}

/// Java `Object.equals` on the switch keys stored as `Object` (`Integer`, `String`, `FieldNode`,
/// `FieldInfo`, `DEFAULT_CASE_KEY`): wrapper/`String` equals, `FieldNode.equals` /
/// `FieldInfo.equals` (different classes never equal), identity for the default sentinel.
fn switch_key_equals(root: &RootNode, a: &SwitchKey, b: &SwitchKey) -> bool {
	match (a, b) {
		(SwitchKey::Int(x), SwitchKey::Int(y)) => x == y,
		(SwitchKey::Str(x), SwitchKey::Str(y)) => x == y,
		(SwitchKey::Field(FieldInfoRef::FieldNode(x)), SwitchKey::Field(FieldInfoRef::FieldNode(y))) => {
			FieldNode::java_equals(root, *x, *y)
		}
		(SwitchKey::Field(FieldInfoRef::FieldInfo(x)), SwitchKey::Field(FieldInfoRef::FieldInfo(y))) => {
			FieldInfo::java_equals(root, *x, *y)
		}
		(SwitchKey::Default, SwitchKey::Default) => true,
		_ => false,
	}
}

/// `Objects.equals` on two nullable switch keys (HashMap key lookup with null keys allowed).
fn switch_key_equals_nullable(root: &RootNode, a: Option<&SwitchKey>, b: Option<&SwitchKey>) -> bool {
	match (a, b) {
		(None, None) => true,
		(Some(a), Some(b)) => switch_key_equals(root, a, b),
		_ => false,
	}
}

/// Java `private static boolean executeReplace(SwitchInsn swInsn, InsnArg arg, InsnArg invVar,
/// IntFunction<Object> caseReplace)`.
///
/// `caseReplace` returns `None` for Java's `null` element.
fn execute_replace(
	cx: &mut Ctx<'_>,
	sw_insn: InsnId,
	arg: ArgId,
	inv_var: ArgId,
	case_replace: &mut dyn FnMut(&Ctx<'_>, i32) -> Option<SwitchKey>,
) -> bool {
	let region_ref_attr: Option<AttrRef<RegionRefAttr>> =
		cx.body().insns[sw_insn].get::<RegionRefAttr>(&a_type::REGION_REF);
	let Some(region_ref_attr) = region_ref_attr else {
		return false;
	};
	if !InsnNode::replace_arg(cx, sw_insn, arg, inv_var) {
		return false;
	}
	// JAVA: Map<Object, Object> replaceMap = new HashMap<>() — lookup-only (never iterated), so a
	// list with HashMap.put replace-on-equal-key semantics gives the same `get` results. Keys and
	// values are nullable (`None`), as in a Java HashMap.
	let mut replace_map: Vec<(Option<SwitchKey>, Option<SwitchKey>)> = Vec::new();
	let case_count = SwitchInsn::get_keys(cx, sw_insn).len() as i32;
	let mut i: i32 = 0;
	while i < case_count {
		let key: Option<SwitchKey> = SwitchInsn::get_key(cx, sw_insn, i);
		// JAVA: null on the direct-enum path when the switch has duplicate ordinal keys (mapToCases
		// leaves a slot null); stored as is, Utils.getOrElse below then keeps the original key.
		let replace_obj: Option<SwitchKey> = case_replace(&*cx, i);
		SwitchInsn::modify_key(cx, sw_insn, i, replace_obj.clone());
		{
			let root: &RootNode = &*cx.root;
			match replace_map.iter_mut().find(|(k, _)| switch_key_equals_nullable(root, k.as_ref(), key.as_ref())) {
				Some(entry) => entry.1 = replace_obj,
				None => replace_map.push((key, replace_obj)),
			}
		}
		i = i.wrapping_add(1);
	}
	// JAVA: (SwitchRegion) regionRefAttr.getRegion() — same RegionId; panics in SwitchRegion
	// accessors if the kind differs (ClassCastException).
	let region: RegionId = region_ref_attr.get().get_region();
	let cases_count = SwitchRegion::get_cases(cx, region).len();
	for c in 0..cases_count {
		// JAVA: caseInfo.getKeys().replaceAll(key -> Utils.getOrElse(replaceMap.get(key), key))
		let new_keys: Vec<SwitchKey> = {
			let root: &RootNode = &*cx.root;
			SwitchRegion::get_cases(cx, region)[c]
				.get_keys()
				.iter()
				.map(|key| {
					let found: Option<SwitchKey> = replace_map
						.iter()
						.find(|(k, _)| switch_key_equals_nullable(root, k.as_ref(), Some(key)))
						.and_then(|(_, v)| v.clone());
					utils::get_or_else(found, key.clone())
				})
				.collect()
		};
		let keys: &mut Vec<SwitchKey> = SwitchRegion::get_cases_mut(cx, region).get_mut(c).get_keys_mut();
		for (slot, new_key) in keys.iter_mut().zip(new_keys) {
			*slot = new_key;
		}
	}
	true
}

/// Java `private static boolean processDirectEnumSwitch(MethodNode mth, SwitchInsn swInsn,
/// InvokeNode invInsn, InsnArg arg)`.
fn process_direct_enum_switch(cx: &mut Ctx<'_>, _mth: MethodId, sw_insn: InsnId, inv_insn: InsnId, arg: ArgId) -> bool {
	let call_mth = InvokeNode::get_call_mth(cx, inv_insn);
	if *MethodInfo::get_short_id(&*cx.root, call_mth) != "ordinal()I" {
		return false;
	}
	let inv_var: ArgId = InsnNode::get_arg(cx, inv_insn, 0);
	let inv_var_type = InsnArg::get_type(cx, inv_var).expect("NPE: invVar.getType()");
	let enum_cls: Option<ClassId> = cx.root.resolve_class_arg_type(&inv_var_type);
	let Some(enum_cls) = enum_cls else {
		return false;
	};
	let enum_class_attr: Option<AttrRef<EnumClassAttr>> =
		cx.root.arenas.classes[enum_cls].get::<EnumClassAttr>(&a_type::ENUM_CLASS);
	let Some(enum_class_attr) = enum_class_attr else {
		return false;
	};
	let cases_replace_arr: Option<Vec<Option<FieldId>>> = {
		let guard = enum_class_attr.get();
		map_to_cases(cx, sw_insn, guard.get_fields())
	};
	let Some(cases_replace_arr) = cases_replace_arr else {
		return false;
	};
	execute_replace(cx, sw_insn, arg, inv_var, &mut |_cx, i| {
		cases_replace_arr[i as usize].map(|f| SwitchKey::Field(FieldInfoRef::FieldNode(f)))
	})
}

/// Java `private static @Nullable FieldNode[] mapToCases(SwitchInsn swInsn,
/// List<EnumClassAttr.EnumField> fields)`.
fn map_to_cases(cx: &Ctx<'_>, sw_insn: InsnId, fields: &[EnumField]) -> Option<Vec<Option<FieldId>>> {
	let case_count = SwitchInsn::get_keys(cx, sw_insn).len() as i32;
	if (fields.len() as i32) < case_count {
		return None;
	}
	let mut cases_map: Vec<Option<FieldId>> = vec![None; case_count as usize];
	let mut i: i32 = 0;
	while i < case_count {
		let key: Option<SwitchKey> = SwitchInsn::get_key(cx, sw_insn, i);
		// JAVA: `key instanceof Integer` (false for null)
		if let Some(SwitchKey::Int(ordinal)) = key {
			// JAVA: try { casesMap[ordinal] = fields.get(ordinal).getField(); } catch (Exception e)
			// { return null; } — the only possible exceptions are the index-out-of-bounds of
			// fields.get and of the array store.
			if ordinal < 0 || ordinal as usize >= fields.len() {
				return None;
			}
			let field: FieldId = fields[ordinal as usize].get_field();
			if ordinal as usize >= cases_map.len() {
				return None;
			}
			cases_map[ordinal as usize] = Some(field);
		} else {
			return None;
		}
		i = i.wrapping_add(1);
	}
	Some(cases_map)
}

/// `KeyValueMap.get(Object key)` with a switch key: only `Integer` keys are ever stored, so any
/// other key class, and a null key, returns `null`.
fn value_map_get(root: &RootNode, map_attr: &AttrRef<EnumMapAttr>, field: FieldId, key: Option<&SwitchKey>) -> Option<FieldId> {
	let guard = map_attr.get();
	let value_map = guard.get_map(root, field).expect("NPE: valueMap (checked by getEnumMap)");
	match key {
		Some(SwitchKey::Int(i)) => value_map.get(&JavaBoxed::Integer(*i)),
		Some(SwitchKey::Str(s)) => value_map.get(&JavaBoxed::String(s.clone())),
		_ => None,
	}
}

/// Java `private static boolean processRemappedEnumSwitch(MethodNode mth, SwitchInsn insn,
/// InsnNode wrapInsn, InsnArg arg)`.
fn process_remapped_enum_switch(cx: &mut Ctx<'_>, _mth: MethodId, insn: InsnId, wrap_insn: InsnId, arg: ArgId) -> bool {
	let enum_map_info: Option<EnumMapInfo> = check_enum_map_access(cx, wrap_insn);
	let Some(enum_map_info) = enum_map_info else {
		return false;
	};
	let enum_map_field: FieldId = enum_map_info.get_map_field();
	let inv_arg: ArgId = enum_map_info.get_arg();

	// JAVA: EnumMapAttr.KeyValueMap valueMap = getEnumMap(enumMapField); — the map lives inside
	// the class attribute, so the attribute handle is kept and the map re-read on each lookup.
	let value_map: Option<AttrRef<EnumMapAttr>> = get_enum_map(&*cx.root, enum_map_field);
	let Some(value_map) = value_map else {
		return false;
	};
	let case_count = SwitchInsn::get_keys(cx, insn).len() as i32;
	let mut i: i32 = 0;
	while i < case_count {
		let key: Option<SwitchKey> = SwitchInsn::get_key(cx, insn, i);
		let new_key: Option<FieldId> = value_map_get(&*cx.root, &value_map, enum_map_field, key.as_ref());
		if new_key.is_none() {
			return false;
		}
		i = i.wrapping_add(1);
	}
	if execute_replace(cx, insn, arg, inv_arg, &mut |cx, i| {
		let key = SwitchInsn::get_key(cx, insn, i);
		value_map_get(&*cx.root, &value_map, enum_map_field, key.as_ref()).map(|f| SwitchKey::Field(FieldInfoRef::FieldNode(f)))
	}) {
		cx.root.arenas.fields[enum_map_field].add_a_flag(AFlag::DONT_GENERATE);
		let parent: ClassId = FieldNode::get_parent_class(&*cx.root, enum_map_field);
		check_and_hide_class(&mut *cx.root, parent);
		return true;
	}
	false
}

/// Java `private static void initClsEnumMap(ClassNode enumCls)`.
fn init_cls_enum_map(cx: &mut Ctx<'_>, enum_cls: ClassId) {
	let cls_init_mth: Option<MethodId> = ClassNode::get_class_init_mth(&*cx.root, enum_cls);
	let Some(cls_init_mth) = cls_init_mth else {
		return;
	};
	if MethodNode::is_no_code(&*cx.root, cls_init_mth) || MethodNode::get_basic_blocks(cx, cls_init_mth).is_none() {
		return;
	}
	let cx: &mut Ctx<'_> = &mut cx.for_mth(cls_init_mth);
	let mut map_attr = EnumMapAttr::new();
	let blocks: Vec<BlockId> =
		MethodNode::get_basic_blocks(cx, cls_init_mth).expect("NPE: clsInitMth.getBasicBlocks()").to_vec();
	for block in blocks {
		let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
		for insn in insns {
			if InsnNode::get_type(cx, insn) == InsnType::APUT {
				// JAVA: addToEnumMap(enumCls.root(), mapAttr, insn)
				add_to_enum_map(cx, &mut map_attr, insn);
			}
		}
	}
	if !map_attr.is_empty() {
		let attr: AttrRef<dyn Attr> = Shared::new(map_attr).upcast(|a| a as _);
		cx.root.arenas.classes[enum_cls].add_attr_i_jadx_attribute(attr);
	}
}

/// Java `private static @Nullable EnumMapAttr.KeyValueMap getEnumMap(FieldNode field)`.
///
/// Returns the `EnumMapAttr` handle holding the map (PORTING.md resolved question 6) when
/// `mapAttr.getMap(field)` is non-null; callers read the map through `get_map(field)`.
fn get_enum_map(root: &RootNode, field: FieldId) -> Option<AttrRef<EnumMapAttr>> {
	let synthetic_class: ClassId = FieldNode::get_parent_class(root, field);
	let map_attr: Option<AttrRef<EnumMapAttr>> =
		root.arenas.classes[synthetic_class].get::<EnumMapAttr>(&a_type::ENUM_MAP);
	let Some(map_attr) = map_attr else {
		return None;
	};
	let has_map = map_attr.get().get_map(root, field).is_some();
	if has_map {
		Some(map_attr)
	} else {
		None
	}
}

/// Java `private static void addToEnumMap(RootNode root, EnumMapAttr mapAttr, InsnNode aputInsn)`.
/// `root` is `cx.root`.
fn add_to_enum_map(cx: &mut Ctx<'_>, map_attr: &mut EnumMapAttr, aput_insn: InsnId) {
	let lit_arg: ArgId = InsnNode::get_arg(cx, aput_insn, 2);
	if !InsnArg::is_literal(cx, lit_arg) {
		return;
	}
	let map_info: Option<EnumMapInfo> = check_enum_map_access(cx, aput_insn);
	let Some(map_info) = map_info else {
		return;
	};
	let enum_arg: ArgId = map_info.get_arg();
	let field: FieldId = map_info.get_map_field();
	// JAVA: field == null unreachable — OWNERSHIP.tsv FixSwitchOverEnum.EnumMapInfo.mapField non-null
	if !InsnArg::is_insn_wrap(cx, enum_arg) {
		return;
	}
	let sget: InsnId = InsnWrapArg::get_wrap_insn(cx, enum_arg);
	if !matches!(cx.body().insns[sget].kind, InsnNodeKind::IndexInsnNode(..)) {
		return;
	}
	let index: InsnIndex = IndexInsnNode::get_index(cx, sget).clone();
	let InsnIndex::Field(index) = index else {
		return;
	};
	let field_node: Option<FieldId> = cx.root.resolve_field(index);
	let Some(field_node) = field_node else {
		return;
	};
	// JAVA: (int) long — narrowing keeps the low 32 bits.
	let literal: i32 = LiteralArg::get_literal(cx, lit_arg) as i32;
	map_attr.add(&*cx.root, field, literal, field_node);
}

/// Java `private static @Nullable EnumMapInfo checkEnumMapAccess(RootNode root, InsnNode checkInsn)`.
/// `root` is `cx.root`; `cx` is the body holding `checkInsn`.
fn check_enum_map_access(cx: &mut Ctx<'_>, check_insn: InsnId) -> Option<EnumMapInfo> {
	let sget_arg: ArgId = InsnNode::get_arg(cx, check_insn, 0);
	let inv_arg: ArgId = InsnNode::get_arg(cx, check_insn, 1);
	if !InsnArg::is_insn_wrap(cx, sget_arg) || !InsnArg::is_insn_wrap(cx, inv_arg) {
		return None;
	}
	let inv_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, inv_arg);
	let sget_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, sget_arg);
	if InsnNode::get_type(cx, inv_insn) != InsnType::INVOKE || InsnNode::get_type(cx, sget_insn) != InsnType::SGET {
		return None;
	}
	// JAVA: (InvokeNode) invInsn — same InsnId.
	let inv: InsnId = inv_insn;
	let call_mth = InvokeNode::get_call_mth(cx, inv);
	if *MethodInfo::get_short_id(&*cx.root, call_mth) != "ordinal()I" {
		return None;
	}
	let decl_class = MethodInfo::get_decl_class(&*cx.root, call_mth);
	let enum_cls: Option<ClassId> = cx.root.resolve_class_class_info(decl_class);
	match enum_cls {
		Some(c) if ClassNode::is_enum(&*cx.root, c) => {}
		_ => return None,
	}
	// JAVA: (IndexInsnNode) sgetInsn — SGET insns are IndexInsnNode.
	let index: InsnIndex = IndexInsnNode::get_index(cx, sget_insn).clone();
	let InsnIndex::Field(index) = index else {
		return None;
	};
	let enum_map_field: Option<FieldId> = cx.root.resolve_field(index);
	let enum_map_field = match enum_map_field {
		Some(f) if FieldNode::get_access_flags(&*cx.root, f).is_synthetic() => f,
		_ => return None,
	};
	Some(EnumMapInfo::new(InsnNode::get_arg(cx, inv, 0), enum_map_field))
}

/// Java `private static void checkAndHideClass(ClassNode cls)`.
/// If all static final synthetic fields have DONT_GENERATE => hide whole class
fn check_and_hide_class(root: &mut RootNode, cls: ClassId) {
	for &field in ClassNode::get_fields(&*root, cls).iter() {
		let af: AccessInfo = FieldNode::get_access_flags(&*root, field);
		if af.is_synthetic()
			&& af.is_static()
			&& af.is_final()
			&& !root.arenas.fields[field].contains_a_flag(AFlag::DONT_GENERATE)
		{
			return;
		}
	}
	root.arenas.classes[cls].add_a_flag(AFlag::DONT_GENERATE);
}

/// Java `private static class EnumMapInfo`.
struct EnumMapInfo {
	/// Java `private final InsnArg arg`.
	arg: ArgId,
	/// Java `private final FieldNode mapField`.
	map_field: FieldId,
}

impl EnumMapInfo {
	/// Java `public EnumMapInfo(InsnArg arg, FieldNode mapField)`.
	pub fn new(arg: ArgId, map_field: FieldId) -> EnumMapInfo {
		EnumMapInfo { arg, map_field }
	}

	/// Java `public InsnArg getArg()`.
	pub fn get_arg(&self) -> ArgId {
		self.arg
	}

	/// Java `public FieldNode getMapField()`.
	pub fn get_map_field(&self) -> FieldId {
		self.map_field
	}
}
