// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/EnumVisitor.java

use jadx_input_api::api::plugins::input::data::access_flags;

use crate::core::codegen::type_gen;
use crate::core::deobf::name_mapper;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::enum_class_attr::{EnumClassAttr, EnumField};
use crate::core::dex::attributes::nodes::rename_reason_attr::RenameReasonAttr;
use crate::core::dex::attributes::nodes::skip_method_args_attr::SkipMethodArgsAttr;
use crate::core::dex::info::access_info::{self, AccessInfo};
use crate::core::dex::info::class_info::{self, ClassInfo};
use crate::core::dex::info::field_info::{self, FieldInfo};
use crate::core::dex::info::method_info::{self, MethodInfo};
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg::{self, InsnArg};
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::invoke_type::InvokeType;
use crate::core::dex::instructions::mods::constructor_insn::ConstructorInsn;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::regions::region::Region;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::dex::visitors::shrink::code_shrink_visitor;
use crate::core::utils::block_insn_pair::BlockInsnPair;
use crate::core::utils::block_utils;
use crate::core::utils::encoded_value_utils::ConstValue;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::insn_remover;
use crate::core::utils::insn_utils;
use crate::core::utils::insn_utils::{check_insn_type, get_single_arg, get_wrapped_insn};
use crate::core::utils::list_utils;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{
	ArgId, AttrRef, BlockId, BodyRef, ClassId, FieldId, FieldInfoId, InsnId, MethodId, MethodInfoId, RegionId, Shared,
	SsaVarId,
};
use crate::java::exceptions::{java_try, EXCEPTION};
use crate::java::{JList, JResult, JStr, JStrBuilder};
use crate::jthrow;

/// Java annotation on the class:
/// `@JadxVisitor(name = "EnumVisitor", desc = "Restore enum classes",
/// runAfter = { CodeShrinkVisitor.class, ModVisitor.class, ReplaceNewArray.class,
/// IfRegionVisitor.class, CheckRegions.class }, runBefore = { ExtractFieldInit.class })`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { CodeShrinkVisitor.class, ModVisitor.class, ReplaceNewArray.class, IfRegionVisitor.class, CheckRegions.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.shrink.CodeShrinkVisitor"),
		crate::java::JClass::of("jadx.core.dex.visitors.ModVisitor"),
		crate::java::JClass::of("jadx.core.dex.visitors.ReplaceNewArray"),
		crate::java::JClass::of("jadx.core.dex.visitors.regions.IfRegionVisitor"),
		crate::java::JClass::of("jadx.core.dex.visitors.regions.CheckRegions"),
	];
	// JAVA: runBefore = { ExtractFieldInit.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.ExtractFieldInit"),
	];
	JadxVisitor::new(JStr::from("EnumVisitor"), JStr::from("Restore enum classes"))
		.with_run_after(RUN_AFTER)
		.with_run_before(RUN_BEFORE)
}

/// Java `private static final String ENUM_SUPER_CONSTRUCTOR_ID`.
const ENUM_SUPER_CONSTRUCTOR_ID: &str = "java.lang.Enum.<init>(Ljava/lang/String;I)V";

/// Java `public class EnumVisitor extends AbstractVisitor`.
pub struct EnumVisitor {
	/// Java `private MethodInfo enumValueOfMth;` (null until `init`).
	enum_value_of_mth: Option<MethodInfoId>,
	/// Java `private MethodInfo cloneMth;` (null until `init`).
	clone_mth: Option<MethodInfoId>,
}

crate::java_object!(EnumVisitor, "jadx.core.dex.visitors.EnumVisitor");

impl Default for EnumVisitor {
	fn default() -> Self {
		Self::new()
	}
}

impl IDexTreeVisitor for EnumVisitor {
	/// Java `@Override public String getName()`.
	fn get_name(&self) -> JStr {
		JStr::from("EnumVisitor")
	}

	/// Java `@Override public void init(RootNode root)`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		let enum_cls = class_info::from_type(root, &arg_type::ENUM);
		self.enum_value_of_mth = Some(method_info::from_details(
			root,
			enum_cls,
			JStr::from("valueOf"),
			// Java `Arrays.asList(ArgType.CLASS, ArgType.STRING)`
			JList::from(vec![arg_type::CLASS.clone(), arg_type::STRING.clone()]),
			arg_type::ENUM.clone(),
		));

		let object_cls = class_info::from_type(root, &arg_type::OBJECT);
		self.clone_mth = Some(method_info::from_details(
			root,
			object_cls,
			JStr::from("clone"),
			JList::empty_list(),
			arg_type::OBJECT.clone(),
		));
		Ok(())
	}

	/// Java `@Override public boolean visit(ClassNode cls) throws JadxException`.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		if ClassNode::is_enum(cx.root, cls) {
			let converted: bool;
			let this: &EnumVisitor = self;
			match java_try(|| Ok(this.convert_to_enum(&mut *cx, cls))) {
				Ok(v) => converted = v,
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					ClassNode::add_warn_comment_string_throwable(cx.root, cls, JStr::from("Enum visitor error"), e);
					converted = false;
				}
				Err(e) => return e.rethrow(),
			}
			if !converted {
				let access_flags: AccessInfo = ClassNode::get_access_flags(cx.root, cls);
				if access_flags.is_enum() {
					ClassNode::set_access_flags(cx.root, cls, access_flags.remove(access_flags::ENUM));
					cx.root.arenas.classes[cls].notification_attr_node.add_warn_comment_string(JStr::from(
						"Failed to restore enum class, 'enum' modifier and super class removed",
					));
				}
			}
		}
		Ok(true)
	}

	/// Inherited `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&self, _cx: &mut Ctx<'_>, _mth: MethodId) -> JResult<()> {
		Ok(())
	}
}

/// Java `private static class EnumData`.
///
/// `toRemove`: OWNERSHIP.tsv gives `Vec<InsnId>` (body), but Java collects instructions from two
/// bodies into it: `<clinit>` and the values-array method followed by `extractEnumFieldsFromInvoke`
/// (Java 15+ `$values()`; EnumVisitor.java:303-324, 358, 396). Each entry therefore carries its body
/// as a `BodyRef` (`JList<BodyRef<InsnId>>`; needs a matching `tools/ownership/overrides.tsv` row).
struct EnumData {
	cls: ClassId,
	class_init_mth: MethodId,
	/// Blocks of `classInitMth`.
	static_blocks: JList<BlockId>,
	to_remove: JList<BodyRef<InsnId>>,
	values_field: Option<FieldId>,
	/// Instruction in the `classInitMth` body.
	values_init_insn: Option<InsnId>,
}

impl EnumData {
	/// Java `public EnumData(ClassNode cls, MethodNode classInitMth, List<BlockNode> staticBlocks)`.
	fn new(cls: ClassId, class_init_mth: MethodId, static_blocks: JList<BlockId>) -> EnumData {
		EnumData {
			cls,
			class_init_mth,
			static_blocks,
			to_remove: JList::new(),
			values_field: None,
			values_init_insn: None,
		}
	}
}

/// `insn` of the body `cx` is scoped to, as a `BodyRef`.
fn body_ref(cx: &Ctx<'_>, insn: InsnId) -> BodyRef<InsnId> {
	BodyRef {
		mth: cx.mth.expect("NPE: no current method"),
		epoch: cx.body().epoch,
		id: insn,
	}
}

/// Not a Java member: run `f` in the unit holding `mth`'s body. Use the current unit if the body is
/// there, else the outer (already checked-out) unit if the body is there or `mth`'s class maps to
/// it, else re-enter that class's unit via `Ctx::with_unit`. Java reads any method's body directly.
fn with_body_unit<R>(cx: &mut Ctx<'_>, mth: MethodId, f: impl FnOnce(&mut Ctx<'_>) -> R) -> R {
	if !cx.unit.has_body(cx.root, mth) {
		let cls: ClassId = MethodNode::get_parent_class(cx.root, mth);
		let u = cx.root.get_class_unit(cls);
		// JAVA: reads `mth`'s body directly; the parked outer unit is asked live (it may have gained
		// bodies while parked, through `with_outer_unit` / `with_chain_unit`).
		let in_outer = cx
			.outer_unit()
			.is_some_and(|o| o.id == u || cx.root.peek_unit(o.id).is_some_and(|ou| ou.has_body(cx.root, mth)));
		if in_outer {
			return cx.with_outer_unit(f).expect("outer unit checked above");
		}
		if u != cx.unit.id {
			return cx.with_unit(u, f);
		}
		// JAVA: same unit but no body (not loaded / no code): the body read fails like Java's NPE.
	}
	f(cx)
}

/// Not a Java member: run `f` scoped to `class_init_mth`'s body. The `<clinit>` body is in whichever
/// unit holds its class (e.g. the outer unit after `extract_enum_fields_from_invoke` re-entered the
/// values method's unit); `Ctx::with_unit` parks every ancestor unit in `RootNode`, so it is
/// reachable at any depth. Java reads the body directly.
fn with_class_init_body<R>(cx: &mut Ctx<'_>, class_init_mth: MethodId, f: impl FnOnce(&mut Ctx<'_>) -> R) -> R {
	if !cx.unit.has_body(cx.root, class_init_mth) {
		let cls: ClassId = MethodNode::get_parent_class(cx.root, class_init_mth);
		let u = cx.root.get_class_unit(cls);
		if u != cx.unit.id {
			return cx.with_unit(u, |c| f(&mut c.for_mth(class_init_mth)));
		}
	}
	f(&mut cx.for_mth(class_init_mth))
}

/// Java `(FieldInfo) ((IndexInsnNode) insn).getIndex()` (both casts).
/// Java `Objects.equals(cls.searchField(f), enumFieldNode)` in `searchFieldPutInsn`, given that
/// `enumFieldNode` (with `fieldInfo` `enum_field_info`) is an element of `cls.fields`
/// (PORTING.md 29 H4). `searchField` returns the first `F` with `F.fieldInfo.equals(f)` and
/// `FieldNode.equals` compares `fieldInfo`; `FieldInfo.equals` (identity, or name `String.equals`
/// and `ArgType.equals` and `ClassInfo.equals`, each an equivalence relation) is reflexive,
/// symmetric and transitive. So `F ~ f` and `F ~ E` give `E ~ f`; and `E ~ f` makes the scan
/// stop at some `F ~ f` (at the latest at `E`), with `F ~ f ~ E`.
fn sput_targets_field(root: &RootNode, enum_field_info: FieldInfoId, f: FieldInfoId) -> bool {
	FieldInfo::java_equals(root, enum_field_info, f)
}

fn index_as_field_info(cx: &Ctx<'_>, insn: InsnId) -> FieldInfoId {
	if !matches!(cx.body().insns[insn].kind, InsnNodeKind::IndexInsnNode(..)) {
		panic!("ClassCastException: InsnNode cannot be cast to IndexInsnNode");
	}
	match IndexInsnNode::get_index(cx, insn) {
		InsnIndex::Field(fi) => *fi,
		_ => panic!("ClassCastException: ArgType cannot be cast to FieldInfo"),
	}
}

/// Java `(IndexInsnNode) insn` on a nullable reference.
fn cast_index_insn(cx: &Ctx<'_>, insn: Option<InsnId>) -> Option<InsnId> {
	if let Some(i) = insn {
		if !matches!(cx.body().insns[i].kind, InsnNodeKind::IndexInsnNode(..)) {
			panic!("ClassCastException: InsnNode cannot be cast to IndexInsnNode");
		}
	}
	insn
}

/// Java `(InvokeNode) insn` on a nullable reference (`InvokeNode` and its subclasses).
fn cast_invoke_node(cx: &Ctx<'_>, insn: Option<InsnId>) -> Option<InsnId> {
	if let Some(i) = insn {
		if !matches!(
			cx.body().insns[i].kind,
			InsnNodeKind::InvokeNode(..)
				| InsnNodeKind::InvokeCustomNode(..)
				| InsnNodeKind::InvokeCustomRawNode(..)
				| InsnNodeKind::InvokePolymorphicNode(..)
		) {
			panic!("ClassCastException: InsnNode cannot be cast to InvokeNode");
		}
	}
	insn
}

/// Java `(ConstructorInsn) insn`.
fn cast_to_constructor_insn(cx: &Ctx<'_>, insn: InsnId) -> InsnId {
	if !matches!(cx.body().insns[insn].kind, InsnNodeKind::ConstructorInsn(..)) {
		panic!("ClassCastException: InsnNode cannot be cast to ConstructorInsn");
	}
	insn
}

impl EnumVisitor {
	/// Java implicit default constructor.
	pub fn new() -> EnumVisitor {
		EnumVisitor { enum_value_of_mth: None, clone_mth: None }
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}

	fn convert_to_enum(&self, cx: &mut Ctx<'_>, cls: ClassId) -> bool {
		let super_type: Option<ArgType> = ClassNode::get_super_class(cx.root, cls);
		if let Some(super_type) = &super_type {
			if super_type.get_object() == arg_type::ENUM.get_object() {
				cx.root.arenas.classes[cls].add_a_flag(AFlag::REMOVE_SUPER_CLASS);
			}
		}
		let class_init_mth: MethodId = match ClassNode::get_class_init_mth(cx.root, cls) {
			None => {
				cx.root.arenas.classes[cls]
					.notification_attr_node
					.add_warn_comment_string(JStr::from("Enum class init method not found"));
				return false;
			}
			Some(m) => m,
		};
		let cx: &mut Ctx<'_> = &mut cx.for_mth(class_init_mth);
		let static_region: Option<RegionId> = MethodNode::get_region(cx, class_init_mth);
		let static_region: RegionId = match static_region {
			Some(r) if !MethodNode::get_basic_blocks(cx, class_init_mth).expect("NPE: getBasicBlocks()").is_empty() => r,
			_ => return false,
		};
		// collect blocks on linear part of static method (ignore branching on method end)
		let mut static_blocks: JList<BlockId> = JList::new();
		for sub_block in Region::get_sub_blocks(cx, static_region).iter() {
			if let Container::BlockNode(b) = sub_block {
				static_blocks.add(*b);
			} else {
				break;
			}
		}
		if static_blocks.is_empty() {
			cx.root.arenas.classes[cls]
				.notification_attr_node
				.add_warn_comment_string(JStr::from("Unexpected branching in enum static init block"));
			return false;
		}
		let mut data = EnumData::new(cls, class_init_mth, static_blocks);
		if !self.search_values_field(cx, &mut data) {
			return false;
		}
		let mut enum_fields: Option<Vec<EnumField>> = None;
		let values_init_insn: InsnId = data.values_init_insn.expect("NPE: valuesInitInsn");
		let arr_arg: ArgId = InsnNode::get_arg(cx, values_init_insn, 0);
		if InsnArg::is_insn_wrap(cx, arr_arg) {
			let wrapped_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, arr_arg);
			enum_fields = self.extract_enum_fields_from_insn(cx, &mut data, wrapped_insn);
		} else if InsnArg::is_register(cx, arr_arg) {
			// Kotlin 1.9+ $ENTRIES pattern: array register has multiple uses,
			// preventing CodeShrinkVisitor from inlining into the SPUT
			let reg_arg: ArgId = arr_arg;
			let assign_insn: Option<InsnId> = RegisterArg::get_assign_insn(cx, reg_arg);
			if let Some(assign_insn) = assign_insn {
				enum_fields = self.extract_enum_fields_from_insn(cx, &mut data, assign_insn);
			}
		}
		let enum_fields: Vec<EnumField> = match enum_fields {
			None => {
				cx.root.arenas.classes[cls]
					.notification_attr_node
					.add_warn_comment_string(JStr::from("Unknown enum class pattern. Please report as an issue!"));
				return false;
			}
			Some(f) => f,
		};
		data.to_remove.add(body_ref(cx, values_init_insn));

		// all checks complete, perform transform
		let mut attr_obj = EnumClassAttr::new(enum_fields);
		attr_obj.set_static_method(class_init_mth);
		let attr: AttrRef<EnumClassAttr> = Shared::new(attr_obj);
		cx.root.arenas.classes[cls].add_attr_i_jadx_attribute(attr.clone().upcast(|a| a as _));

		// JAVA: for-each over attr.getFields(); the body never changes the list (only setCls on elements).
		let fields_count = attr.get().get_fields().len();
		for i in 0..fields_count {
			let (field_node, name): (FieldId, Option<JStr>) = {
				let g = attr.get();
				let enum_field = &g.get_fields()[i];
				(enum_field.get_field(), enum_field.get_name_str().cloned())
			};
			if let Some(name) = name {
				if !(FieldNode::get_alias(cx.root, field_node) == name)
					&& name_mapper::is_valid_and_printable(&name)
					&& cx.root.get_args().is_rename_valid()
				{
					let fi = FieldNode::get_field_info(cx.root, field_node);
					FieldInfo::set_alias(cx.root, fi, name);
				}
			}
			cx.root.arenas.fields[field_node].add_a_flag(AFlag::DONT_GENERATE);
			self.process_constructor_insn(cx, &mut data, &attr, i, class_init_mth);
		}
		let values_field: FieldId = data.values_field.expect("NPE: valuesField");
		cx.root.arenas.fields[values_field].add_a_flag(AFlag::DONT_GENERATE);
		// Java `InsnRemover.removeAllAndUnbind(classInitMth, data.toRemove)`, inlined because the list
		// spans two bodies: `unbindInsns(classInitMth, toRemove)` (all args first, then all results,
		// in list order), then `removeAll` on every classInitMth block.
		// DIVERGENCE (needs a DIVERGENCES.md entry): for a values-method entry Java still passes
		// `classInitMth`, so `removeSsaVar` ends in `classInitMth.removeSVar(var)` (drops an
		// equal-by-regNum/version var of <clinit>, if any, and leaves the values method's sVars
		// alone). A foreign SSA var can't be looked up in the <clinit> arena; Rust passes the entry's
		// own body, so only that final sVars-list removal differs.
		let to_remove: Vec<BodyRef<InsnId>> = data.to_remove.to_vec();
		// remove all usage first so on result unbind we can remove unused ssa vars
		// Entries of a values method in another unit (see extractEnumFieldsFromInvoke) are reached
		// through Ctx::with_unit; Java touches them directly.
		for r in to_remove.iter() {
			with_body_unit(cx, r.mth, |rcx| {
				insn_remover::unbind_all_args(&mut rcx.for_mth(r.mth), Some(r.mth), r.id);
			});
		}
		for r in to_remove.iter() {
			with_body_unit(cx, r.mth, |ucx| {
				let rcx: &mut Ctx<'_> = &mut ucx.for_mth(r.mth);
				insn_remover::unbind_result(rcx, Some(r.mth), r.id);
				rcx.body_mut().insns[r.id].add_a_flag(AFlag::DONT_GENERATE);
			});
		}
		// Java `removeAll(block.getInstructions(), toRemove)`: values-method insns are never found in
		// classInitMth's blocks (identity search); their IDs belong to another arena, so skip them.
		let cls_init_insns: Vec<InsnId> =
			to_remove.iter().filter(|r| r.mth == class_init_mth).map(|r| r.id).collect();
		let blocks: Vec<BlockId> =
			MethodNode::get_basic_blocks(cx, class_init_mth).expect("NPE: mth.getBasicBlocks()").to_vec();
		for block in blocks {
			insn_remover::remove_all_without_unbind(cx, block, &cls_init_insns);
		}
		if MethodNode::count_insns(cx, class_init_mth) == 0 {
			cx.root.arenas.methods[class_init_mth].add_a_flag(AFlag::DONT_GENERATE);
		} else if !data.to_remove.is_empty() {
			code_shrink_visitor::shrink_method(cx, class_init_mth);
		}
		self.remove_enum_methods(cx, cls, values_field);
		fix_access_flags(cx.root, cls);
		cx.root.arenas.classes[cls].add_a_flag(AFlag::CONVERTED_ENUM);
		true
	}

	/// Search "$VALUES" field (holds all enum values)
	///
	/// `cx` is scoped to `data.classInitMth`.
	fn search_values_field(&self, cx: &mut Ctx<'_>, data: &mut EnumData) -> bool {
		let cls_type: ArgType = ClassInfo::get_type(cx.root, ClassNode::get_class_info(cx.root, data.cls)).clone();
		let mut values_candidates: JList<FieldId> = {
			let root: &RootNode = &*cx.root;
			let mut list: JList<FieldId> = JList::new();
			for &f in ClassNode::get_fields(root, data.cls) {
				if !FieldNode::get_access_flags(root, f).is_static() {
					continue;
				}
				if !FieldNode::get_type(root, f).is_array() {
					continue;
				}
				// Java `Objects.equals(f.getType().getArrayRootElement(), clsType)`
				if !(FieldNode::get_type(root, f).get_array_root_element() == cls_type) {
					continue;
				}
				list.add(f);
			}
			list
		};

		if values_candidates.is_empty() {
			cx.root.arenas.classes[data.cls]
				.notification_attr_node
				.add_warn_comment_string(JStr::from("$VALUES field not found"));
			return false;
		}
		if values_candidates.len() > 1 {
			let root: &RootNode = &*cx.root;
			values_candidates.remove_if(|&f| !FieldNode::get_access_flags(root, f).is_synthetic());
		}
		if values_candidates.len() > 1 {
			// Java `stream().filter(..).findAny()` on a sequential stream: the first match.
			let values_opt: Option<FieldId> = {
				let root: &RootNode = &*cx.root;
				values_candidates.iter().copied().find(|&f| FieldNode::get_name(root, f) == "$VALUES")
			};
			if let Some(values) = values_opt {
				values_candidates.clear();
				values_candidates.add(values);
			}
		}
		if values_candidates.len() != 1 {
			let mut msg = JStrBuilder::new();
			msg.append_str("Found several \"values\" enum fields: ");
			// Java `List.toString()`
			msg.append(&crate::java::fmt::collection_to_string(values_candidates.iter(), |f: &FieldId| {
				FieldNode::to_jstring(cx.root, *f)
			}));
			let msg = msg.build();
			cx.root.arenas.classes[data.cls].notification_attr_node.add_warn_comment_string(msg);
			return false;
		}
		data.values_field = Some(values_candidates[0]);

		// search "$VALUES" array init and collect enum fields
		let values_init_pair: Option<BlockInsnPair> = self.get_values_init_insn(cx, data);
		let values_init_pair = match values_init_pair {
			None => return false,
			Some(p) => p,
		};
		data.values_init_insn = Some(values_init_pair.get_insn());
		true
	}

	/// `cx` may be scoped to any method of the unit; it is re-scoped to the body of the enum field's
	/// constructor insn.
	fn process_constructor_insn(
		&self,
		cx: &mut Ctx<'_>,
		data: &mut EnumData,
		attr: &AttrRef<EnumClassAttr>,
		enum_field_idx: usize,
		class_init_mth: MethodId,
	) {
		let co_ref: BodyRef<InsnId> = {
			let g = attr.get();
			g.get_fields()[enum_field_idx].get_constr_insn(&*cx)
		};
		// The constructor insn may sit in a values method of another unit (extractEnumFieldsFromInvoke);
		// Java touches it directly, Rust re-enters that unit.
		with_body_unit(cx, co_ref.mth, |ucx| {
			self.process_constructor_insn_in_unit(ucx, data, attr, enum_field_idx, class_init_mth, co_ref)
		});
	}

	/// Rest of Java `processConstructorInsn`; `cx` is scoped to the unit holding `co_ref`'s body.
	fn process_constructor_insn_in_unit(
		&self,
		cx: &mut Ctx<'_>,
		data: &mut EnumData,
		attr: &AttrRef<EnumClassAttr>,
		enum_field_idx: usize,
		class_init_mth: MethodId,
		co_ref: BodyRef<InsnId>,
	) {
		let enum_field_node: FieldId = attr.get().get_fields()[enum_field_idx].get_field();
		let cx: &mut Ctx<'_> = &mut cx.for_mth(co_ref.mth);
		let co: InsnId = co_ref.id;
		let enum_cls_info = ConstructorInsn::get_class_type(cx, co);
		let data_cls_info = ClassNode::get_class_info(cx.root, data.cls);
		if !ClassInfo::java_equals(cx.root, enum_cls_info, Some(data_cls_info)) {
			let enum_cls: Option<ClassId> = cx.root.resolve_class_class_info(enum_cls_info);
			if let Some(enum_cls) = enum_cls {
				let mut g = attr.get();
				process_enum_cls(cx.root, data.cls, &mut g.get_fields_mut()[enum_field_idx], enum_cls);
			}
		}
		let call_mth = ConstructorInsn::get_call_mth(cx, co);
		let ctr_mth: Option<MethodId> = cx.root.resolve_method(call_mth);
		if let Some(ctr_mth) = ctr_mth {
			self.mark_args_for_skip(cx.root, ctr_mth);
		}
		let co_res_arg: Option<ArgId> = InsnNode::get_result(cx, co);
		let small_use = match co_res_arg {
			None => true,
			Some(r) => {
				let s_var: SsaVarId = RegisterArg::get_s_var(cx, r).expect("NPE: getSVar()");
				SSAVar::get_use_list(cx, s_var).len() <= 2
			}
		};
		if small_use {
			data.to_remove.add(body_ref(cx, co));
		} else {
			let co_res_arg: ArgId = co_res_arg.expect("NPE: coResArg");
			let s_var: SsaVarId = RegisterArg::get_s_var(cx, co_res_arg).expect("NPE: getSVar()");
			let mth = cx.mth.expect("NPE: no current method");
			let epoch = cx.body().epoch;
			let var_use_found = SSAVar::get_use_list(cx, s_var).iter().any(|&use_arg| {
				// Java `!data.toRemove.contains(useArg.getParentInsn())` (contains(null) is false)
				match InsnArg::get_parent_insn(cx, use_arg) {
					None => true,
					Some(p) => !data.to_remove.contains(&BodyRef { mth, epoch, id: p }),
				}
			});
			if var_use_found {
				// constructor result used in other places -> replace constructor with enum field get (SGET)
				let fi = FieldNode::get_field_info(cx.root, enum_field_node);
				let enum_get: InsnId = IndexInsnNode::new(cx, InsnType::SGET, InsnIndex::Field(fi), 0);
				let dup: ArgId = RegisterArg::duplicate(cx, co_res_arg);
				InsnNode::set_result(cx, enum_get, Some(dup));
				if co_ref.mth == class_init_mth {
					block_utils::replace_insn_method_node_insn_node_insn_node(cx, class_init_mth, co, enum_get);
				}
				// JAVA: else co is not in classInitMth's blocks; BlockUtils.replaceInsn finds nothing.
			}
		}
	}

	/// `cx` is scoped to the body holding `wrapped_insn`.
	fn extract_enum_fields_from_insn(
		&self,
		cx: &mut Ctx<'_>,
		enum_data: &mut EnumData,
		wrapped_insn: InsnId,
	) -> Option<Vec<EnumField>> {
		match InsnNode::get_type(cx, wrapped_insn) {
			InsnType::FILLED_NEW_ARRAY => self.extract_enum_fields_from_filled_array(cx, enum_data, wrapped_insn),

			InsnType::INVOKE => {
				// handle redirection of values array fill (added in java 15)
				let invoke = cast_invoke_node(cx, Some(wrapped_insn)).expect("NPE");
				self.extract_enum_fields_from_invoke(cx, enum_data, invoke)
			}

			InsnType::NEW_ARRAY => {
				let arg: ArgId = InsnNode::get_arg(cx, wrapped_insn, 0);
				if InsnArg::is_zero_literal(cx, arg) {
					// empty enum
					// Java `Collections.emptyList()` (taken by ownership by EnumClassAttr)
					return Some(Vec::new());
				}
				None
			}

			_ => None,
		}
	}

	/// `cx` is scoped to the body holding `invoke_node`.
	fn extract_enum_fields_from_invoke(
		&self,
		cx: &mut Ctx<'_>,
		enum_data: &mut EnumData,
		invoke_node: InsnId,
	) -> Option<Vec<EnumField>> {
		let call_mth: MethodInfoId = InvokeNode::get_call_mth(cx, invoke_node);
		let values_mth: Option<MethodId> = cx.root.resolve_method(call_mth);
		let values_mth: MethodId = match values_mth {
			Some(m) if !MethodNode::is_void_return(cx.root, m) => m,
			_ => return None,
		};
		// valuesMth's body may live in another decompilation unit (Java reads it directly): run the
		// rest of this method in the unit holding it. JAVA: same unit but no body (not loaded / no
		// code): the body read below fails like Java's NPE on a null exitBlock.
		with_body_unit(cx, values_mth, |ucx| self.extract_enum_fields_from_values_mth(ucx, enum_data, values_mth))
	}

	/// Tail of Java `extractEnumFieldsFromInvoke` after `valuesMth` is resolved (split so it can run
	/// inside `Ctx::with_unit` when `valuesMth` is in another unit). `cx` is scoped to the unit
	/// holding `values_mth`'s body.
	fn extract_enum_fields_from_values_mth(
		&self,
		cx: &mut Ctx<'_>,
		enum_data: &mut EnumData,
		values_mth: MethodId,
	) -> Option<Vec<EnumField>> {
		let cx: &mut Ctx<'_> = &mut cx.for_mth(values_mth);
		let return_block: Option<BlockId> =
			utils::get_one_list(Some(MethodNode::get_pre_exit_blocks(cx, values_mth))).copied();
		let return_insn: Option<InsnId> = block_utils::get_last_insn(cx, return_block.map(BlockRef::BlockNode));
		let wrapped_insn: Option<InsnId> = get_wrapped_insn(cx, get_single_arg(cx, return_insn));
		let wrapped_insn: InsnId = match wrapped_insn {
			None => return None,
			Some(w) => w,
		};
		let enum_fields: Option<Vec<EnumField>> = self.extract_enum_fields_from_insn(cx, enum_data, wrapped_insn);
		if enum_fields.is_some()
			&& list_utils::is_single_element(MethodNode::get_use_in(cx.root, values_mth), &enum_data.class_init_mth)
		{
			cx.root.arenas.methods[values_mth].add_a_flag(AFlag::DONT_GENERATE);
			if MethodNode::get_name(cx.root, values_mth) == "$values" {
				// Kotlin synthetic method used for init values
				// rename to actual values method to use in $ENTRIES init code
				let mi = MethodNode::get_method_info(cx.root, values_mth);
				MethodInfo::set_alias(cx.root, mi, JStr::from("values"));
			}
		}
		enum_fields
	}

	/// `cx` is scoped to `data.classInitMth` (the blocks in `data.staticBlocks`).
	fn get_values_init_insn(&self, cx: &mut Ctx<'_>, data: &EnumData) -> Option<BlockInsnPair> {
		let search_field: FieldInfoId =
			FieldNode::get_field_info(cx.root, data.values_field.expect("NPE: valuesField"));
		for &block_node in data.static_blocks.iter() {
			for &insn in BlockNode::get_instructions(cx, block_node) {
				if InsnNode::get_type(cx, insn) == InsnType::SPUT {
					let index_insn_node: InsnId = insn;
					let f: FieldInfoId = index_as_field_info(cx, index_insn_node);
					if FieldInfo::java_equals(cx.root, f, search_field) {
						return Some(BlockInsnPair::new(BlockRef::BlockNode(block_node), index_insn_node));
					}
				}
			}
		}
		None
	}

	/// `cx` is scoped to the body holding `arr_fill_insn`.
	fn extract_enum_fields_from_filled_array(
		&self,
		cx: &mut Ctx<'_>,
		enum_data: &mut EnumData,
		arr_fill_insn: InsnId,
	) -> Option<Vec<EnumField>> {
		let mut enum_fields: Vec<EnumField> = Vec::new();
		// JAVA: for-each over arrFillInsn.getArguments(); the body never changes this insn's args.
		let args: Vec<ArgId> = InsnNode::get_arguments(cx, arr_fill_insn).to_vec();
		for arg in args {
			let mut field: Option<EnumField> = None;
			if InsnArg::is_insn_wrap(cx, arg) {
				let wrapped_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, arg);
				field = self.process_enum_field_by_wrapped_insn(cx, enum_data, wrapped_insn);
			} else if InsnArg::is_register(cx, arg) {
				field = self.process_enum_field_by_register(cx, enum_data, arg);
			}
			match field {
				None => return None,
				Some(f) => enum_fields.push(f),
			}
		}
		enum_data.to_remove.add(body_ref(cx, arr_fill_insn));
		Some(enum_fields)
	}

	/// `cx` is scoped to the body holding `wrapped_insn`.
	fn process_enum_field_by_wrapped_insn(
		&self,
		cx: &mut Ctx<'_>,
		data: &mut EnumData,
		wrapped_insn: InsnId,
	) -> Option<EnumField> {
		if InsnNode::get_type(cx, wrapped_insn) == InsnType::SGET {
			return self.process_enum_field_by_field(cx, data, wrapped_insn);
		}
		let constructor_insn: Option<InsnId> = self.cast_constructor_insn(cx, Some(wrapped_insn));
		if let Some(constructor_insn) = constructor_insn {
			let mut name = JStrBuilder::new();
			name.append_str("EF");
			name.append_str(&InsnNode::get_offset(cx, constructor_insn).to_string());
			let enum_field_node: FieldId = self.create_fake_field(cx.root, data.cls, name.build());
			ClassNode::add_field(cx.root, data.cls, enum_field_node);
			return self.create_enum_field_by_constructor(cx, data, enum_field_node, constructor_insn);
		}
		None
	}

	/// `cx` is scoped to the body holding `sget_insn` (the classInitMth or the values method); the
	/// SPUT and its constructor are searched in `data.staticBlocks` (classInitMth body).
	fn process_enum_field_by_field(&self, cx: &mut Ctx<'_>, data: &mut EnumData, sget_insn: InsnId) -> Option<EnumField> {
		if InsnNode::get_type(cx, sget_insn) != InsnType::SGET {
			return None;
		}
		let field_info: FieldInfoId = index_as_field_info(cx, sget_insn);
		let enum_field_node: Option<FieldId> = ClassNode::search_field(cx.root, data.cls, field_info);
		let enum_field_node: FieldId = enum_field_node?;
		let class_init_mth: MethodId = data.class_init_mth;
		let sput_insn: Option<InsnId> =
			with_class_init_body(cx, class_init_mth, |ccx| self.search_field_put_insn(ccx, data, enum_field_node));
		let sput_insn: InsnId = sput_insn?;

		let co: Option<InsnId> = with_class_init_body(cx, class_init_mth, |ccx| self.get_constructor_insn(ccx, sput_insn));
		let co: InsnId = co?;
		let sget_result: Option<ArgId> = InsnNode::get_result(cx, sget_insn);
		let remove_sget = match sget_result {
			None => true,
			Some(r) => {
				let s_var: SsaVarId = RegisterArg::get_s_var(cx, r).expect("NPE: getSVar()");
				SSAVar::get_use_count(cx, s_var) == 1
			}
		};
		if remove_sget {
			data.to_remove.add(body_ref(cx, sget_insn));
		}
		with_class_init_body(cx, class_init_mth, |ccx| {
			data.to_remove.add(body_ref(ccx, sput_insn));
			self.create_enum_field_by_constructor(ccx, data, enum_field_node, co)
		})
	}

	/// `cx` is scoped to the body holding `arg`.
	fn process_enum_field_by_register(&self, cx: &mut Ctx<'_>, data: &mut EnumData, arg: ArgId) -> Option<EnumField> {
		let assign_insn: Option<InsnId> = RegisterArg::get_assign_insn(cx, arg);
		if let Some(assign_insn) = assign_insn {
			if InsnNode::get_type(cx, assign_insn) == InsnType::SGET {
				return self.process_enum_field_by_field(cx, data, assign_insn);
			}
		}

		let ssa_var: SsaVarId = RegisterArg::get_s_var(cx, arg).expect("NPE: getSVar()");
		if SSAVar::get_use_count(cx, ssa_var) == 0 {
			return None;
		}
		let assign: ArgId = SSAVar::get_assign(cx, ssa_var);
		let constr_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, assign);
		let constr_insn: InsnId = match constr_insn {
			Some(c) if InsnNode::get_type(cx, c) == InsnType::CONSTRUCTOR => c,
			_ => return None,
		};
		let mut enum_field_node: Option<FieldId> = self.search_enum_field(cx, data, ssa_var);
		if enum_field_node.is_none() {
			let mut name = JStrBuilder::new();
			name.append_str("EF");
			name.append_str(&RegisterArg::get_reg_num(cx, arg).to_string());
			let f: FieldId = self.create_fake_field(cx.root, data.cls, name.build());
			ClassNode::add_field(cx.root, data.cls, f);
			enum_field_node = Some(f);
		}
		let enum_field_node: FieldId = enum_field_node.expect("NPE: enumFieldNode");
		let co: InsnId = cast_to_constructor_insn(cx, constr_insn);
		self.create_enum_field_by_constructor(cx, data, enum_field_node, co)
	}

	/// Java `new FieldNode(cls, fldInfo, 0)`: allocated in `root.arenas.fields`.
	fn create_fake_field(&self, root: &mut RootNode, cls: ClassId, name: JStr) -> FieldId {
		let enum_field_node: FieldId;
		let cls_info = ClassNode::get_class_info(root, cls);
		let cls_type: ArgType = ClassNode::get_type(root, cls);
		let fld_info: FieldInfoId = field_info::from(root, cls_info, name, cls_type);
		let node: FieldNode = FieldNode::new(root, cls, fld_info, 0);
		enum_field_node = root.arenas.fields.alloc(node);
		root.arenas.fields[enum_field_node].add_a_flag(AFlag::SYNTHETIC);
		root.arenas.fields[enum_field_node]
			.notification_attr_node
			.add_info_comment(JStr::from("Fake field, exist only in values array"));
		enum_field_node
	}

	/// `cx` is scoped to the body holding `ssa_var`.
	fn search_enum_field(&self, cx: &mut Ctx<'_>, data: &mut EnumData, ssa_var: SsaVarId) -> Option<FieldId> {
		let first_use: ArgId = SSAVar::get_use_list(cx, ssa_var)[0];
		let sput_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, first_use);
		let sput_insn: InsnId = match sput_insn {
			Some(s) if InsnNode::get_type(cx, s) == InsnType::SPUT => s,
			_ => return None,
		};
		let field_info: FieldInfoId = index_as_field_info(cx, sput_insn);
		let enum_field_node: Option<FieldId> = ClassNode::search_field(cx.root, data.cls, field_info);
		let enum_field_node: FieldId = enum_field_node?;
		data.to_remove.add(body_ref(cx, sput_insn));
		Some(enum_field_node)
	}

	/// `cx` is scoped to the body holding `co`.
	fn create_enum_field_by_constructor(
		&self,
		cx: &mut Ctx<'_>,
		data: &mut EnumData,
		enum_field_node: FieldId,
		co: InsnId,
	) -> Option<EnumField> {
		let mut co: InsnId = co;
		// usually constructor signature is '<init>(Ljava/lang/String;I)V', sometimes one or both args can
		// be omitted
		let cls: ClassId = data.cls;
		let cls_info = ConstructorInsn::get_class_type(cx, co);
		let constr_cls: Option<ClassId> = cx.root.resolve_class_class_info(cls_info);
		let constr_cls: ClassId = constr_cls?;
		if ClassNode::java_equals(cx.root, constr_cls, cls) {
			// allow same class
		} else if cx.root.arenas.classes[constr_cls].contains_i_jadx_attr_type(&a_type::ANONYMOUS_CLASS) {
			// allow external class already marked as anonymous
		} else {
			return None;
		}
		let call_mth = ConstructorInsn::get_call_mth(cx, co);
		let ctr_mth: Option<MethodId> = cx.root.resolve_method(call_mth);
		let ctr_mth: MethodId = ctr_mth?;
		// usually constructor signature is '<init>(Ljava/lang/String;I)V'
		// sometimes one or both args can be inlined or omitted
		// JAVA: `String nameStr = null;` -- both branches assign it, so no initializer here.
		let name_str: Option<JStr>;
		if InsnNode::get_args_count(cx, co) == 0 {
			// ctrInsn and its args live in the ctrMth body
			let read_name = |mcx: &mut Ctx<'_>| -> Option<JStr> {
				let mcx: &mut Ctx<'_> = &mut mcx.for_mth(ctr_mth);
				let ctr_insn: Option<InsnId> = self.search_enum_super_ctr_insn(mcx, ctr_mth);
				if let Some(ctr_insn) = ctr_insn {
					if InsnNode::get_args_count(mcx, ctr_insn) != 0 {
						let arg0: ArgId = InsnNode::get_arg(mcx, ctr_insn, 0);
						return self.get_const_string(mcx, arg0);
					}
				}
				None
			};
			// e.g. an external (not inner) class already marked ANONYMOUS_CLASS: its constructor body
			// may be in another (possibly outer) unit; Java reads it directly.
			name_str = with_body_unit(cx, ctr_mth, read_name);
		} else {
			let arg0: ArgId = InsnNode::get_arg(cx, co, 0);
			name_str = self.get_const_string(cx, arg0);
			// verify and try to inline additional constructor args
			let mut regs: JList<ArgId> = JList::new();
			InsnNode::get_register_args(cx, co, &mut regs);
			if !regs.is_empty() {
				let replaced_co: Option<InsnId> = self.inline_external_regs(cx, data, co);
				let replaced_co: InsnId = match replaced_co {
					None => jthrow!(
						JADX_RUNTIME_EXCEPTION,
						"Init of enum field '{}' uses external variables",
						FieldNode::get_name(cx.root, enum_field_node)
					),
					Some(r) => r,
				};
				data.to_remove.add(body_ref(cx, co));
				co = replaced_co;
			}
		}
		Some(EnumField::new(enum_field_node, body_ref(cx, co), name_str))
	}

	/// `cx` is scoped to `ctr_mth`.
	fn search_enum_super_ctr_insn(&self, cx: &mut Ctx<'_>, ctr_mth: MethodId) -> Option<InsnId> {
		let blocks: &[BlockId] = MethodNode::get_basic_blocks(cx, ctr_mth).expect("NPE: getBasicBlocks()");
		for &block in blocks {
			for &insn in BlockNode::get_instructions(cx, block) {
				if InsnNode::get_type(cx, insn) == InsnType::CONSTRUCTOR {
					let ctr_call: InsnId = cast_to_constructor_insn(cx, insn);
					if ConstructorInsn::is_super(cx, ctr_call)
						&& InsnNode::get_args_count(cx, ctr_call) != 0
						&& MethodInfo::raw_full_id_equals(
							cx.root,
							ConstructorInsn::get_call_mth(cx, ctr_call),
							ENUM_SUPER_CONSTRUCTOR_ID,
						)
					{
						return Some(ctr_call);
					}
				}
			}
		}
		None
	}

	/// `cx` is scoped to the body holding `co`.
	fn inline_external_regs(&self, cx: &mut Ctx<'_>, data: &mut EnumData, co: InsnId) -> Option<InsnId> {
		let res_co: InsnId = InsnNode::copy_without_result(cx, co);
		let mut regs: JList<ArgId> = JList::new();
		InsnNode::get_register_args(cx, res_co, &mut regs);
		for reg in regs.iter().copied() {
			let enum_field: Option<FieldInfoId> = check_external_reg_usage(cx, data, reg);
			let enum_field: FieldInfoId = enum_field?;
			let enum_use: InsnId = IndexInsnNode::new(cx, InsnType::SGET, InsnIndex::Field(enum_field), 0);
			let wrapped: ArgId = insn_arg::wrap_arg(cx, enum_use);
			let replaced: bool = InsnNode::replace_arg(cx, res_co, reg, wrapped);
			if !replaced {
				return None;
			}
		}
		Some(res_co)
	}

	/// `cx` is scoped to `data.classInitMth` (the blocks in `data.staticBlocks`).
	///
	/// Not Java in form (PORTING.md 29 H4): Java tests `Objects.equals(data.cls.searchField(f),
	/// enumFieldNode)` per SPUT, a scan of the whole field list each time. Here that is one
	/// `enumFieldNode.fieldInfo.equals(f)` per SPUT ([`sput_targets_field`]). Same result:
	/// `FieldInfo.equals` is an equivalence relation, and `enumFieldNode` is in `data.cls.fields`
	/// (the only caller got it from `searchField` on that list just before).
	fn search_field_put_insn(&self, cx: &mut Ctx<'_>, data: &EnumData, enum_field_node: FieldId) -> Option<InsnId> {
		let enum_field_info: FieldInfoId = FieldNode::get_field_info(cx.root, enum_field_node);
		for &block in data.static_blocks.iter() {
			for &sput_insn in BlockNode::get_instructions(cx, block) {
				// JAVA: `sputInsn != null` always true (block instruction lists hold no nulls).
				if InsnNode::get_type(cx, sput_insn) == InsnType::SPUT {
					let f: FieldInfoId = index_as_field_info(cx, sput_insn);
					// Java `Objects.equals(data.cls.searchField(f), enumFieldNode)` (see the doc comment)
					if sput_targets_field(cx.root, enum_field_info, f) {
						return Some(sput_insn);
					}
				}
			}
		}
		None
	}

	/// `cx` may be scoped to any method of the class; each method's body is reached via `for_mth`.
	fn remove_enum_methods(&self, cx: &mut Ctx<'_>, cls: ClassId, values_field: FieldId) {
		let cls_type: ArgType = ClassInfo::get_type(cx.root, ClassNode::get_class_info(cx.root, cls)).clone();
		let values_method_short_id: JStr = {
			let mut sb = JStrBuilder::new();
			sb.append_str("values()");
			sb.append(&type_gen::signature(&arg_type::array_arg_type(&cls_type)));
			sb.build()
		};
		let mut values_method: Option<MethodId> = None;
		// remove compiler generated methods
		// JAVA: for-each over cls.getMethods(); the body does not change the method list.
		let methods: Vec<MethodId> = ClassNode::get_methods(cx.root, cls).to_vec();
		for &mth in methods.iter() {
			let mi: MethodInfoId = MethodNode::get_method_info(cx.root, mth);
			if MethodInfo::is_class_init(cx.root, mi) || MethodNode::is_no_code(cx.root, mth) {
				continue;
			}
			let short_id: JStr = MethodInfo::get_short_id(cx.root, mi).clone();
			let mcx: &mut Ctx<'_> = &mut cx.for_mth(mth);
			if MethodInfo::is_constructor(mcx.root, mi) {
				self.mark_args_for_skip(mcx.root, mth);
				// remove super constructor call
				let super_ctr_insn: Option<InsnId> = self.search_enum_super_ctr_insn(mcx, mth);
				if let Some(super_ctr_insn) = super_ctr_insn {
					mcx.body_mut().insns[super_ctr_insn].add_a_flag(AFlag::DONT_GENERATE);
					insn_remover::remove_method_node_insn_node(mcx, mth, Some(super_ctr_insn));
				}
				if self.is_default_constructor(mcx, mth, &short_id) {
					mcx.root.arenas.methods[mth].add_a_flag(AFlag::DONT_GENERATE);
				}
			} else if *MethodInfo::get_short_id(mcx.root, mi) == values_method_short_id {
				if self.is_values_method(mcx, mth, &cls_type) {
					values_method = Some(mth);
					mcx.root.arenas.methods[mth].add_a_flag(AFlag::DONT_GENERATE);
				} else {
					// custom values method => rename to resolve conflict with enum method
					let mi = MethodNode::get_method_info(mcx.root, mth);
					MethodInfo::set_alias(mcx.root, mi, JStr::from("valuesCustom"));
					let mut reason = RenameReasonAttr::new_attr_node(
						&mcx.root.arenas.methods[mth].notification_attr_node.line_attr_node.attr_node,
					);
					reason.append(&JStr::from("to resolve conflict with enum method"));
					let reason: AttrRef<dyn Attr> = Shared::new(reason).upcast(|a| a as _);
					mcx.root.arenas.methods[mth].add_attr_i_jadx_attribute(reason);
				}
			} else if self.is_values_method(mcx, mth, &cls_type) {
				let mi = MethodNode::get_method_info(mcx.root, mth);
				if !(MethodInfo::get_alias(mcx.root, mi) == "values") && !MethodNode::get_use_in(mcx.root, mth).is_empty() {
					// rename to use default values method
					MethodInfo::set_alias(mcx.root, mi, JStr::from("values"));
					let mut reason = RenameReasonAttr::new_attr_node(
						&mcx.root.arenas.methods[mth].notification_attr_node.line_attr_node.attr_node,
					);
					reason.append(&JStr::from("to match enum method name"));
					let reason: AttrRef<dyn Attr> = Shared::new(reason).upcast(|a| a as _);
					mcx.root.arenas.methods[mth].add_attr_i_jadx_attribute(reason);
					mcx.root.arenas.methods[mth].add_a_flag(AFlag::DONT_RENAME);
				}
				values_method = Some(mth);
				mcx.root.arenas.methods[mth].add_a_flag(AFlag::DONT_GENERATE);
			} else if self.simple_value_of_mth(mcx, mth, &cls_type) {
				mcx.root.arenas.methods[mth].add_a_flag(AFlag::DONT_GENERATE);
			}
		}
		let values_field_info: FieldInfoId = FieldNode::get_field_info(cx.root, values_field);
		// JAVA: for-each over cls.getMethods(); fixValuesAccess does not change the method list.
		let methods: Vec<MethodId> = ClassNode::get_methods(cx.root, cls).to_vec();
		for mth in methods {
			// fix access to 'values' field and 'values()' method
			self.fix_values_access(&mut cx.for_mth(mth), mth, values_field_info, &cls_type, values_method);
		}
	}

	fn mark_args_for_skip(&self, root: &mut RootNode, mth: MethodId) {
		// skip first and second args
		SkipMethodArgsAttr::skip_arg_method_node_int(root, mth, 0);
		if MethodInfo::get_args_count(root, MethodNode::get_method_info(root, mth)) > 1 {
			SkipMethodArgsAttr::skip_arg_method_node_int(root, mth, 1);
		}
	}

	/// `cx` is scoped to `mth`.
	fn is_default_constructor(&self, cx: &mut Ctx<'_>, mth: MethodId, short_id: &JStr) -> bool {
		let default_id = *short_id == "<init>(Ljava/lang/String;I)V" || *short_id == "<init>(Ljava/lang/String;)V";
		if default_id {
			// check content
			return MethodNode::count_insns(cx, mth) == 0;
		}
		false
	}

	// TODO: support other method patterns ???
	/// `cx` is scoped to `mth`.
	fn is_values_method(&self, cx: &mut Ctx<'_>, mth: MethodId, cls_type: &ArgType) -> bool {
		let ret_type: ArgType = MethodNode::get_return_type(cx.root, mth);
		if !ret_type.is_array() || !(ret_type.get_array_element().expect("NPE: getArrayElement()") == *cls_type) {
			return false;
		}
		let return_insn: Option<InsnId> = block_utils::get_only_one_insn_from_mth(cx, mth);
		let return_insn: InsnId = match return_insn {
			Some(r) if InsnNode::get_type(cx, r) == InsnType::RETURN && InsnNode::get_args_count(cx, r) == 1 => r,
			_ => return false,
		};
		let wrapped_insn: Option<InsnId> = get_wrapped_insn(cx, get_single_arg(cx, Some(return_insn)));
		let cast_insn: Option<InsnId> = cast_index_insn(cx, check_insn_type(cx, wrapped_insn, InsnType::CHECK_CAST));
		if let Some(cast_insn) = cast_insn {
			let arr_type: ArgType = arg_type::array_arg_type(cls_type);
			// Java `Objects.equals(castInsn.getIndex(), ArgType.array(clsType))`
			if matches!(IndexInsnNode::get_index(cx, cast_insn), InsnIndex::Type(t) if *t == arr_type) {
				let invoke_insn: Option<InsnId> = cast_invoke_node(
					cx,
					check_insn_type(cx, get_wrapped_insn(cx, get_single_arg(cx, Some(cast_insn))), InsnType::INVOKE),
				);
				return match invoke_insn {
					Some(inv) => MethodInfo::java_equals(cx.root, InvokeNode::get_call_mth(cx, inv), self.clone_mth),
					None => false,
				};
			}
		}
		false
	}

	/// `cx` is scoped to `mth`.
	fn simple_value_of_mth(&self, cx: &mut Ctx<'_>, mth: MethodId, cls_type: &ArgType) -> bool {
		let return_insn: Option<InsnId> = insn_utils::search_single_return_insn(cx, mth, &mut |cx: &Ctx<'_>, insn: InsnId| {
			InsnNode::get_args_count(cx, insn) == 1
		});
		let return_insn: InsnId = match return_insn {
			None => return false,
			Some(r) => r,
		};
		let wrapped_insn: Option<InsnId> = get_wrapped_insn(cx, get_single_arg(cx, Some(return_insn)));
		let cast_insn: Option<InsnId> = cast_index_insn(cx, check_insn_type(cx, wrapped_insn, InsnType::CHECK_CAST));
		if let Some(cast_insn) = cast_insn {
			// Java `Objects.equals(castInsn.getIndex(), clsType)`
			if matches!(IndexInsnNode::get_index(cx, cast_insn), InsnIndex::Type(t) if *t == *cls_type) {
				let invoke_insn: Option<InsnId> = cast_invoke_node(
					cx,
					check_insn_type(cx, get_wrapped_insn(cx, get_single_arg(cx, Some(cast_insn))), InsnType::INVOKE),
				);
				return match invoke_insn {
					Some(inv) => {
						MethodInfo::java_equals(cx.root, InvokeNode::get_call_mth(cx, inv), self.enum_value_of_mth)
					}
					None => false,
				};
			}
		}
		false
	}

	/// `cx` is scoped to `mth` (its body is only read after the no-code check).
	fn fix_values_access(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		values_field_info: FieldInfoId,
		cls_type: &ArgType,
		values_method: Option<MethodId>,
	) {
		let mi: MethodInfoId = MethodNode::get_method_info(cx.root, mth);
		if MethodInfo::is_constructor(cx.root, mi)
			|| MethodInfo::is_class_init(cx.root, mi)
			|| MethodNode::is_no_code(cx.root, mth)
			|| Some(mth) == values_method
		{
			return;
		}
		// search value field usage
		let insn_test = |cx: &Ctx<'_>, insn: InsnId| -> bool {
			if !matches!(cx.body().insns[insn].kind, InsnNodeKind::IndexInsnNode(..)) {
				panic!("ClassCastException: InsnNode cannot be cast to IndexInsnNode");
			}
			// Java `Objects.equals(((IndexInsnNode) insn).getIndex(), valuesFieldInfo)`
			match IndexInsnNode::get_index(cx, insn) {
				InsnIndex::Field(f) => FieldInfo::java_equals(&*cx.root, *f, values_field_info),
				InsnIndex::Type(_) => false,
			}
		};
		let use_insn: Option<InsnId> =
			insn_utils::search_insn(cx, mth, InsnType::SGET, &mut |cx: &Ctx<'_>, insn: InsnId| insn_test(cx, insn));
		if use_insn.is_none() {
			return;
		}
		// replace 'values' field with 'values()' method
		insn_utils::replace_insns(cx, mth, &mut |cx: &mut Ctx<'_>, insn: InsnId| -> Option<InsnId> {
			if InsnNode::get_type(cx, insn) == InsnType::SGET && insn_test(&*cx, insn) {
				let value_mth: MethodInfoId = match values_method {
					None => self.get_value_mth_info(cx.root, cls_type),
					Some(values_method) => MethodNode::get_method_info(cx.root, values_method),
				};
				let invoke_node: InsnId =
					InvokeNode::new_method_info_invoke_type_int(cx, value_mth, InvokeType::STATIC, 0);
				let res: Option<ArgId> = InsnNode::get_result(cx, insn);
				InsnNode::set_result(cx, invoke_node, res);
				if values_method.is_none() {
					// forcing enum method (can overlap and get renamed by custom method)
					cx.body_mut().insns[invoke_node].add_a_flag(AFlag::FORCE_RAW_NAME);
				}
				let mut msg = JStrBuilder::new();
				msg.append_str("Replace access to removed values field (");
				msg.append(&FieldInfo::get_name(cx.root, values_field_info));
				msg.append_str(") with 'values()' method");
				cx.root.arenas.methods[mth].notification_attr_node.add_debug_comment(msg.build());
				return Some(invoke_node);
			}
			None
		});
	}

	fn get_value_mth_info(&self, root: &mut RootNode, cls_type: &ArgType) -> MethodInfoId {
		let decl_class = class_info::from_type(root, cls_type);
		method_info::from_details(
			root,
			decl_class,
			JStr::from("values"),
			JList::empty_list(),
			arg_type::array_arg_type(cls_type),
		)
	}

	/// `cx` is scoped to the body holding `insn`.
	fn get_constructor_insn(&self, cx: &mut Ctx<'_>, insn: InsnId) -> Option<InsnId> {
		if InsnNode::get_args_count(cx, insn) != 1 {
			return None;
		}
		let arg: ArgId = InsnNode::get_arg(cx, insn, 0);
		if InsnArg::is_insn_wrap(cx, arg) {
			let wrap_insn = InsnWrapArg::get_wrap_insn(cx, arg);
			return self.cast_constructor_insn(cx, Some(wrap_insn));
		}
		if InsnArg::is_register(cx, arg) {
			let assign_insn = RegisterArg::get_assign_insn(cx, arg);
			return self.cast_constructor_insn(cx, assign_insn);
		}
		None
	}

	fn cast_constructor_insn(&self, cx: &Ctx<'_>, co_candidate: Option<InsnId>) -> Option<InsnId> {
		if let Some(co_candidate) = co_candidate {
			if InsnNode::get_type(cx, co_candidate) == InsnType::CONSTRUCTOR {
				return Some(cast_to_constructor_insn(cx, co_candidate));
			}
		}
		None
	}

	/// Java `getConstString(RootNode root, InsnArg arg)`: `root` is `cx.root`
	/// (`InsnUtils.getConstValueByInsn` takes `cx`). `cx` is scoped to the body holding `arg`.
	fn get_const_string(&self, cx: &mut Ctx<'_>, arg: ArgId) -> Option<JStr> {
		if InsnArg::is_insn_wrap(cx, arg) {
			let const_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, arg);
			let const_value: Option<ConstValue> = insn_utils::get_const_value_by_insn(cx, const_insn);
			if let Some(ConstValue::Str(s)) = const_value {
				return Some(s);
			}
		}
		None
	}
}

fn fix_access_flags(root: &mut RootNode, cls: ClassId) {
	// remove invalid access flags
	let flags: AccessInfo = ClassNode::get_access_flags(root, cls)
		.remove(access_flags::FINAL)
		.remove(access_flags::ABSTRACT)
		.remove(access_flags::STATIC);
	ClassNode::set_access_flags(root, cls, flags);
	// JAVA: for-each over cls.getMethods(); the body does not change the method list.
	let methods: Vec<MethodId> = ClassNode::get_methods(root, cls).to_vec();
	for mth in methods {
		if MethodInfo::is_constructor(root, MethodNode::get_method_info(root, mth)) {
			let new_flags = MethodNode::get_access_flags(root, mth).remove(access_info::VISIBILITY_FLAGS);
			MethodNode::set_access_flags(root, mth, new_flags);
		}
	}
}

/// `cx` is scoped to the body holding `reg`.
fn check_external_reg_usage(cx: &mut Ctx<'_>, data: &mut EnumData, reg: ArgId) -> Option<FieldInfoId> {
	let cls: ClassId = data.cls;
	let cls_info = ClassNode::get_class_info(cx.root, cls);
	let ssa_var: SsaVarId = RegisterArg::get_s_var(cx, reg).expect("NPE: getSVar()");
	let assign_insn: Option<InsnId> =
		check_insn_type(cx, SSAVar::get_assign_insn(cx, ssa_var), InsnType::CONSTRUCTOR);
	let assign_insn: InsnId = match assign_insn {
		Some(a)
			if ClassInfo::java_equals(
				cx.root,
				ConstructorInsn::get_class_type(cx, cast_to_constructor_insn(cx, a)),
				Some(cls_info),
			) =>
		{
			a
		}
		_ => return None,
	};
	let mut enum_field: Option<FieldInfoId> = None;
	// JAVA: for-each over ssaVar.getUseList(); the body does not change the use list.
	let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, ssa_var).to_vec();
	for use_arg in use_list {
		let use_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, use_arg);
		let use_insn: InsnId = use_insn?;
		match InsnNode::get_type(cx, use_insn) {
			InsnType::SPUT => {
				let field: FieldInfoId = index_as_field_info(cx, use_insn);
				if !ClassInfo::java_equals(cx.root, FieldInfo::get_decl_class(cx.root, field), Some(cls_info))
					|| !(FieldInfo::get_type(cx.root, field) == ClassNode::get_type(cx.root, cls))
				{
					return None;
				}
				enum_field = Some(field);
			}
			InsnType::CONSTRUCTOR => {
				let use_co: InsnId = cast_to_constructor_insn(cx, use_insn);
				if !ClassInfo::java_equals(cx.root, ConstructorInsn::get_class_type(cx, use_co), Some(cls_info)) {
					return None;
				}
			}
			InsnType::FILLED_NEW_ARRAY => {
				// allow usage in values init instruction
				// valuesInitInsn lives in the classInitMth body; Java `!=` against an insn of another
				// body is always true.
				let class_init_mth: MethodId = data.class_init_mth;
				let same_body: bool = cx.mth == Some(class_init_mth);
				let ccx: &mut Ctx<'_> = &mut cx.for_mth(class_init_mth);
				let values_arg: ArgId =
					InsnNode::get_arg(ccx, data.values_init_insn.expect("NPE: valuesInitInsn"), 0);
				let unwrapped: Option<InsnId> = InsnArg::unwrap(ccx, values_arg);
				if let Some(unwrapped) = unwrapped {
					if !(same_body && unwrapped == use_insn) {
						return None;
					}
				} else if InsnArg::is_register(ccx, values_arg) {
					let values_assign: Option<InsnId> = RegisterArg::get_assign_insn(ccx, values_arg);
					if !(same_body && values_assign == Some(use_insn)) {
						return None;
					}
				} else {
					return None;
				}
			}
			_ => return None,
		}
	}
	if enum_field.is_some() {
		data.to_remove.add(body_ref(cx, assign_insn));
	}
	enum_field
}

fn process_enum_cls(root: &mut RootNode, cls: ClassId, field: &mut EnumField, inner_cls: ClassId) {
	// remove constructor, because it is anonymous class
	// JAVA: for-each over innerCls.getMethods(); the body does not change the method list.
	let inner_methods: Vec<MethodId> = ClassNode::get_methods(root, inner_cls).to_vec();
	for inner_mth in inner_methods {
		if MethodNode::get_access_flags(root, inner_mth).is_constructor() {
			root.arenas.methods[inner_mth].add_a_flag(AFlag::DONT_GENERATE);
		}
	}
	field.set_cls(inner_cls);
	if !ClassNode::java_equals(root, ClassNode::get_parent_class(root, inner_cls), cls) {
		// not inner
		ClassNode::add_inlined_class(root, cls, inner_cls);
		root.arenas.classes[inner_cls].add_a_flag(AFlag::DONT_GENERATE);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::api::jadx_args::JadxArgs;

	/// The original `searchFieldPutInsn` test, ported directly: `Objects.equals(cls.searchField(f),
	/// enumFieldNode)`.
	fn old_form(root: &RootNode, cls: ClassId, enum_field_node: FieldId, f: FieldInfoId) -> bool {
		match ClassNode::search_field(root, cls, f) {
			Some(field_node) => FieldNode::java_equals(root, field_node, enum_field_node),
			None => false,
		}
	}

	/// PORTING.md 29 H4: for every field `E` of the class (the precondition: the caller found it
	/// with `searchField` on the same list) and every queried `FieldInfo`, the one-compare form
	/// gives the same answer as the field-list scan. The class mixes duplicate field infos, the
	/// same name with object / generic-object / generic-type / array / primitive types, other
	/// declaring classes, and queries that match no field.
	#[test]
	#[allow(deprecated)]
	fn sput_targets_field_matches_search_field_form() {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let cls_info = class_info::from_name(&mut root, &JStr::from("a.b.En"));
		let other_info = class_info::from_name(&mut root, &JStr::from("a.b.Other"));
		let cls = crate::core::dex::nodes::class_node::add_synthetic_class_root_node_class_info_int(&mut root, cls_info, 0);
		let x = arg_type::object(&JStr::from("a.b.X"));
		let types: Vec<ArgType> = vec![
			x.clone(),
			arg_type::generic_string_arg_type(&JStr::from("a.b.X"), &arg_type::STRING),
			arg_type::generic_string_arg_type(&JStr::from("a.b.X"), &arg_type::OBJECT),
			arg_type::generic_type_string(&JStr::from("a.b.X")),
			arg_type::array_arg_type(&x),
			arg_type::INT.clone(),
			arg_type::object(&JStr::from("a.b.En")),
		];
		let names = ["A", "B", "$VALUES"];
		let mut infos: Vec<FieldInfoId> = Vec::new();
		for decl in [cls_info, other_info] {
			for name in names {
				for t in types.iter() {
					infos.push(field_info::from(&mut root, decl, JStr::from(name), t.clone()));
				}
			}
		}
		// Fields of `cls`: a deterministic spread over the infos (both declaring classes), with
		// duplicates (two FieldNodes sharing one FieldInfo).
		let mut fields: Vec<FieldId> = Vec::new();
		let mut seed: u32 = 0x9e37_79b9;
		for i in 0..infos.len() * 2 {
			seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
			if (seed >> 28) < 9 || i % 7 == 0 {
				let info = infos[(seed as usize >> 8) % infos.len()];
				let node = FieldNode::new(&root, cls, info, 0);
				let fld = root.arenas.fields.alloc(node);
				ClassNode::add_field(&mut root, cls, fld);
				fields.push(fld);
			}
		}
		assert!(fields.len() > 10);
		let mut matches = 0usize;
		for &e in fields.iter() {
			let e_info = FieldNode::get_field_info(&root, e);
			for &f in infos.iter() {
				let new = sput_targets_field(&root, e_info, f);
				assert_eq!(old_form(&root, cls, e, f), new);
				matches += new as usize;
			}
		}
		assert!(matches >= fields.len());
	}
}
