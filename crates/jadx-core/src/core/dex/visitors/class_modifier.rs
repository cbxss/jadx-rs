// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/ClassModifier.java

use jadx_input_api::api::plugins::input::data::access_flags;
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;

use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::field_replace_attr::{self, FieldReplaceAttr};
use crate::core::dex::attributes::nodes::method_replace_attr::MethodReplaceAttr;
use crate::core::dex::attributes::nodes::rename_reason_attr::RenameReasonAttr;
use crate::core::dex::attributes::nodes::skip_method_args_attr::SkipMethodArgsAttr;
use crate::core::dex::info::access_info::AccessInfo;
use crate::core::dex::info::class_info::{self, ClassInfo};
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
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
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::fixaccessmodifiers::fix_access_modifiers;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::usage::usage_info_visitor;
use crate::core::utils::block_utils;
use crate::core::utils::insn_remover;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{ArgId, AttrRef, BlockId, ClassId, ClassInfoId, FieldId, FieldInfoId, InsnId, MethodId, MethodInfoId, SsaVarId};
use crate::java::{JList, JResult, JStr, JStrBuilder};

/// Java:
/// ```java
/// @JadxVisitor(
/// 		name = "ClassModifier",
/// 		desc = "Remove synthetic classes, methods and fields",
/// 		runAfter = {
/// 				ModVisitor.class,
/// 				FixAccessModifiers.class,
/// 				ProcessAnonymous.class,
/// 				ExtractFieldInit.class
/// 		}
/// )
/// public class ClassModifier extends AbstractVisitor
/// ```
///
/// Value class (TYPES.tsv scope `value`, identity equality), no fields.
pub struct ClassModifier;

crate::java_object!(ClassModifier, "jadx.core.dex.visitors.ClassModifier");

impl ClassModifier {
	/// Implicit default constructor.
	pub fn new() -> ClassModifier {
		ClassModifier
	}

	/// Java `@Override public boolean visit(ClassNode cls) throws JadxException`
	/// (OVERLOADS.tsv: `visit_class_node`).
	pub fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		if cx.root.arenas.classes[cls].contains_a_flag(AFlag::PACKAGE_INFO) {
			return Ok(false);
		}
		// Snapshot of the ID list: the loop body does not change the inner classes list.
		let inner_classes: Vec<ClassId> = ClassNode::get_inner_classes(cx.root, cls).to_vec();
		for inner in inner_classes {
			self.visit_class_node(cx, inner)?;
		}
		if is_empty_synthetic_class(cx.root, cls) {
			cx.root.arenas.classes[cls].add_a_flag(AFlag::DONT_GENERATE);
			return Ok(false);
		}
		remove_synthetic_fields(cx, cls);
		// JAVA: cls.getMethods().forEach(ClassModifier::removeSyntheticMethods);
		let methods: Vec<MethodId> = ClassNode::get_methods(cx.root, cls).to_vec();
		for mth in methods {
			remove_synthetic_methods(cx, mth);
		}
		// JAVA: cls.getMethods().forEach(ClassModifier::removeEmptyMethods);
		let methods: Vec<MethodId> = ClassNode::get_methods(cx.root, cls).to_vec();
		for mth in methods {
			remove_empty_methods(cx, mth);
		}
		Ok(false)
	}
}

impl IDexTreeVisitor for ClassModifier {
	/// Inherited `AbstractVisitor.getName()`: `getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("ClassModifier")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// no op implementation
		Ok(())
	}

	/// Java `visit(ClassNode)` override: delegates to the inherent method.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		ClassModifier::visit_class_node(self, cx, cls)
	}

	/// Inherited `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&self, _cx: &mut Ctx<'_>, _mth: MethodId) -> JResult<()> {
		// no op implementation
		Ok(())
	}
}

/// Java `private static boolean isEmptySyntheticClass(ClassNode cls)`.
fn is_empty_synthetic_class(root: &RootNode, cls: ClassId) -> bool {
	ClassNode::get_access_flags(root, cls).is_synthetic()
		&& ClassNode::get_fields(root, cls).is_empty()
		&& ClassNode::get_methods(root, cls).is_empty()
		&& ClassNode::get_inner_classes(root, cls).is_empty()
}

/// Remove synthetic fields if type is outer class or class will be inlined (anonymous)
///
/// Java `private static void removeSyntheticFields(ClassNode cls)`.
fn remove_synthetic_fields(cx: &mut Ctx<'_>, cls: ClassId) {
	let inline: bool = ClassNode::is_anonymous(cx.root, cls);
	if inline || ClassInfo::is_inner(cx.root, ClassNode::get_class_info(cx.root, cls)) {
		// Snapshot of the ID list: the loop body does not change the fields list.
		let fields: Vec<FieldId> = ClassNode::get_fields(cx.root, cls).to_vec();
		for field in fields {
			let fld_type: ArgType = FieldNode::get_type(cx.root, field);
			if FieldNode::get_access_flags(cx.root, field).is_synthetic()
				&& fld_type.is_object()
				&& !fld_type.is_generic_type()
			{
				let cls_info: ClassInfoId = class_info::from_type(cx.root, &fld_type);
				let fields_cls: Option<ClassId> = cx.root.resolve_class_class_info(cls_info);
				let parent_class: Option<ClassInfoId> =
					ClassInfo::get_parent_class(cx.root, ClassNode::get_class_info(cx.root, cls));
				let fields_cls: ClassId = match fields_cls {
					None => continue,
					Some(c) => c,
				};
				// Java `Objects.equals(parentClass, fieldsCls.getClassInfo())`.
				let fields_cls_info: ClassInfoId = ClassNode::get_class_info(cx.root, fields_cls);
				let is_parent_inst: bool = match parent_class {
					None => false,
					Some(parent_class) => ClassInfo::java_equals(cx.root, parent_class, Some(fields_cls_info)),
				};
				if inline || is_parent_inst {
					let mut found: i32 = 0;
					let methods: Vec<MethodId> = ClassNode::get_methods(cx.root, cls).to_vec();
					for mth in methods {
						if remove_field_usage_from_constructor(cx, mth, field, fields_cls) {
							found = found.wrapping_add(1);
						}
					}
					if found != 0 {
						if is_parent_inst {
							let attr = AttrRef::new(FieldReplaceAttr::new_class_info(ClassNode::get_class_info(
								cx.root, fields_cls,
							)));
							field_replace_attr::release_replaced(cx, field);
							cx.root.arenas.fields[field].add_attr_i_jadx_attribute(attr.upcast(|a| a as _));
						}
						cx.root.arenas.fields[field].add_a_flag(AFlag::DONT_GENERATE);
					}
				}
			}
		}
	}
}

/// Java `private static boolean removeFieldUsageFromConstructor(MethodNode mth, FieldNode field,
/// ClassNode fieldsCls)`.
fn remove_field_usage_from_constructor(cx: &mut Ctx<'_>, mth: MethodId, field: FieldId, fields_cls: ClassId) -> bool {
	if MethodNode::is_no_code(cx.root, mth) || !MethodNode::get_access_flags(cx.root, mth).is_constructor() {
		return false;
	}
	let cx = &mut cx.for_mth(mth);
	let args: Vec<ArgId> = MethodNode::get_arg_regs(cx, mth).to_vec();
	if args.is_empty() || cx.root.arenas.methods[mth].contains_a_flag(AFlag::SKIP_FIRST_ARG) {
		return false;
	}
	let arg: ArgId = args[0];
	if RegisterArg::get_type(cx, arg) != *ClassInfo::get_type(cx.root, ClassNode::get_class_info(cx.root, fields_cls)) {
		return false;
	}
	let enter_block: BlockId = MethodNode::get_enter_block(cx, mth).expect("NPE: mth.getEnterBlock()");
	let block: BlockId = BlockNode::get_clean_successors(cx, enter_block)[0];
	let instructions: &[InsnId] = BlockNode::get_instructions(cx, block);
	if instructions.is_empty() {
		return false;
	}
	let insn: InsnId = instructions[0];
	if InsnNode::get_type(cx, insn) != InsnType::IPUT {
		return false;
	}
	// Java `(IndexInsnNode) insn`.
	if !matches!(cx.body().insns[insn].kind, InsnNodeKind::IndexInsnNode(..)) {
		panic!("ClassCastException: InsnNode cannot be cast to IndexInsnNode");
	}
	let put_insn: InsnId = insn;
	// Java `(FieldInfo) putInsn.getIndex()`.
	let field_info: FieldInfoId = match IndexInsnNode::get_index(cx, put_insn) {
		InsnIndex::Field(f) => *f,
		_ => panic!("ClassCastException: index cannot be cast to FieldInfo"),
	};
	if !FieldInfo::java_equals(cx.root, field_info, FieldNode::get_field_info(cx.root, field))
		|| !InsnArg::java_equals(cx, InsnNode::get_arg(cx, put_insn, 0), arg)
	{
		return false;
	}
	MethodNode::skip_first_argument(cx.root, mth);
	insn_remover::remove_method_node_block_node_insn_node(cx, mth, block, insn);
	// other arg usage -> wrap with IGET insn
	let s_var: SsaVarId = RegisterArg::get_s_var(cx, arg).expect("NPE: arg.getSVar()");
	if SSAVar::get_use_count(cx, s_var) != 0 {
		let iget: InsnId = IndexInsnNode::new(cx, InsnType::IGET, InsnIndex::Field(field_info), 1);
		let insn_arg1: ArgId = InsnNode::get_arg(cx, insn, 1);
		InsnNode::add_arg(cx, iget, insn_arg1);
		// Java `new ArrayList<>(arg.getSVar().getUseList())`.
		let s_var: SsaVarId = RegisterArg::get_s_var(cx, arg).expect("NPE: arg.getSVar()");
		let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, s_var).to_vec();
		for insn_arg in use_list {
			InsnArg::wrap_instruction_method_node_insn_node(cx, insn_arg, mth, iget);
		}
	}
	true
}

/// Java `private static void removeSyntheticMethods(MethodNode mth)`.
fn remove_synthetic_methods(cx: &mut Ctx<'_>, mth: MethodId) {
	if MethodNode::is_no_code(cx.root, mth) || cx.root.arenas.methods[mth].contains_a_flag(AFlag::DONT_GENERATE) {
		return;
	}
	let af: AccessInfo = MethodNode::get_access_flags(cx.root, mth);
	if !af.is_synthetic() {
		return;
	}
	let cls: ClassId = MethodNode::get_parent_class(cx.root, mth);
	if remove_bridge_method(cx, cls, mth) {
		if consts::DEBUG {
			cx.root.arenas.methods[mth]
				.notification_attr_node
				.add_debug_comment(JStr::from("Removed as synthetic bridge method"));
		} else {
			cx.root.arenas.methods[mth].add_a_flag(AFlag::DONT_GENERATE);
		}
		return;
	}
	// remove synthetic constructor for inner classes
	if MethodNode::is_constructor(cx.root, mth)
		&& (cx.root.arenas.methods[mth].contains_a_flag(AFlag::METHOD_CANDIDATE_FOR_INLINE)
			|| cx.root.arenas.methods[mth].contains_a_flag(AFlag::ANONYMOUS_CONSTRUCTOR))
	{
		let cx = &mut cx.for_mth(mth);
		let insn: Option<InsnId> = block_utils::get_only_one_insn_from_mth(cx, mth);
		if let Some(insn) = insn {
			// Snapshot of `mth.getArgRegs()`: callees add flags to the args, not to the list.
			let args: Vec<ArgId> = MethodNode::get_arg_regs(cx, mth).to_vec();
			if is_removed_class_in_args(cx, cls, &args) {
				modify_synthetic_method(cx, cls, mth, insn, &args);
			}
		}
	}
}

/// Java `private static boolean isRemovedClassInArgs(ClassNode cls, List<RegisterArg> mthArgs)`.
/// `cx` is set to the method owning `mth_args`.
fn is_removed_class_in_args(cx: &mut Ctx<'_>, cls: ClassId, mth_args: &[ArgId]) -> bool {
	let mut removed_found: bool = false;
	for &arg in mth_args {
		let arg_type: ArgType = RegisterArg::get_type(cx, arg);
		if !arg_type.is_object() {
			continue;
		}
		let mut remove: bool = false;
		let arg_cls: Option<ClassId> = cx.root.resolve_class_arg_type(&arg_type);
		match arg_cls {
			None => {
				// check if missing class from current top class
				let arg_cls_info: ClassInfoId = class_info::from_type(cx.root, &arg_type);
				if let Some(arg_parent) = ClassInfo::get_parent_class(cx.root, arg_cls_info) {
					if ClassNode::get_full_name(cx.root, cls)
						.starts_with(&ClassInfo::get_full_name(cx.root, arg_parent))
					{
						remove = true;
					}
				}
			}
			Some(arg_cls) => {
				if cx.root.arenas.classes[arg_cls].contains_a_flag(AFlag::DONT_GENERATE)
					|| is_empty_synthetic_class(cx.root, arg_cls)
				{
					remove = true;
				}
			}
		}
		if remove {
			cx.body_mut().args[arg].add_a_flag(AFlag::REMOVE);
			removed_found = true;
		}
	}
	removed_found
}

/// Remove synthetic constructor and redirect calls to existing constructor
///
/// Java `private static void modifySyntheticMethod(ClassNode cls, MethodNode mth, InsnNode insn,
/// List<RegisterArg> args)`. `cx` is set to `mth`.
fn modify_synthetic_method(cx: &mut Ctx<'_>, cls: ClassId, mth: MethodId, insn: InsnId, args: &[ArgId]) {
	if InsnNode::get_type(cx, insn) == InsnType::CONSTRUCTOR {
		// Java `(ConstructorInsn) insn`.
		if !matches!(cx.body().insns[insn].kind, InsnNodeKind::ConstructorInsn(..)) {
			panic!("ClassCastException: InsnNode cannot be cast to ConstructorInsn");
		}
		let constr: InsnId = insn;
		if ConstructorInsn::is_this(cx, constr) && !args.is_empty() {
			// remove first arg for non-static class (references to outer class)
			let first_arg: ArgId = args[0];
			let outer_cls: ClassId = ClassNode::get_parent_class(cx.root, cls);
			if RegisterArg::get_type(cx, first_arg)
				== *ClassInfo::get_type(cx.root, ClassNode::get_class_info(cx.root, outer_cls))
			{
				SkipMethodArgsAttr::skip_arg_method_node_int(cx.root, mth, 0);
			}
			// remove unused args
			let args_count: i32 = args.len() as i32;
			let mut i: i32 = 0;
			while i < args_count {
				let arg: ArgId = args[i as usize];
				let s_var: Option<SsaVarId> = RegisterArg::get_s_var(cx, arg);
				if let Some(s_var) = s_var {
					if SSAVar::get_use_count(cx, s_var) == 0 {
						SkipMethodArgsAttr::skip_arg_method_node_int(cx.root, mth, i);
					}
				}
				i += 1;
			}
			let call_mth: MethodInfoId = ConstructorInsn::get_call_mth(cx, constr);
			let call_mth_node: Option<MethodId> = cx.root.resolve_method(call_mth);
			if let Some(call_mth_node) = call_mth_node {
				let attr: AttrRef<dyn Attr> = AttrRef::new(MethodReplaceAttr::new(call_mth_node)).upcast(|a| a as _);
				cx.root.arenas.methods[mth].add_attr_i_jadx_attribute(attr);
				cx.root.arenas.methods[mth].add_a_flag(AFlag::DONT_GENERATE);
				// code generation order should be already fixed for marked methods
				usage_info_visitor::replace_method_usage(cx.root, call_mth_node, mth);
			}
		}
	}
}

/// Java `private static boolean removeBridgeMethod(ClassNode cls, MethodNode mth)`.
fn remove_bridge_method(cx: &mut Ctx<'_>, _cls: ClassId, mth: MethodId) -> bool {
	// JAVA: cls.root() is the same RootNode as cx.root
	if cx.root.get_args().is_inline_methods() {
		// simple wrapper remove is same as inline
		let cx = &mut cx.for_mth(mth);
		let all_insns: JList<InsnId> = {
			let blocks = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()");
			block_utils::collect_all_insns(cx, blocks)
		};
		if all_insns.len() == 1 {
			let mut wrapped_insn: InsnId = all_insns[0];
			if InsnNode::get_type(cx, wrapped_insn) == InsnType::RETURN {
				let arg: ArgId = InsnNode::get_arg(cx, wrapped_insn, 0);
				if InsnArg::is_insn_wrap(cx, arg) {
					wrapped_insn = InsnWrapArg::get_wrap_insn(cx, arg);
				}
			}
			return check_synthetic_wrapper(cx, mth, wrapped_insn);
		}
	}
	false
}

/// Java `private static boolean checkSyntheticWrapper(MethodNode mth, InsnNode insn)`.
/// `cx` is set to `mth`.
fn check_synthetic_wrapper(cx: &mut Ctx<'_>, mth: MethodId, insn: InsnId) -> bool {
	let insn_type: InsnType = InsnNode::get_type(cx, insn);
	if insn_type != InsnType::INVOKE {
		return false;
	}
	// Java `(InvokeNode) insn`: InvokeNode and its subclasses.
	match &cx.body().insns[insn].kind {
		InsnNodeKind::InvokeNode(..)
		| InsnNodeKind::InvokeCustomNode(..)
		| InsnNodeKind::InvokeCustomRawNode(..)
		| InsnNodeKind::InvokePolymorphicNode(..) => {}
		_ => panic!("ClassCastException: InsnNode cannot be cast to InvokeNode"),
	}
	let invoke_insn: InsnId = insn;
	if InvokeNode::get_invoke_type(cx, invoke_insn) == InvokeType::SUPER {
		return false;
	}
	let call_mth: MethodInfoId = InvokeNode::get_call_mth(cx, invoke_insn);
	let wrapped_mth: Option<MethodId> = cx.root.resolve_method(call_mth);
	let wrapped_mth: MethodId = match wrapped_mth {
		None => return false,
		Some(w) => w,
	};
	let wrapped_acc_flags: AccessInfo = MethodNode::get_access_flags(cx.root, wrapped_mth);
	if wrapped_acc_flags.is_static() {
		return false;
	}
	if MethodInfo::get_args_count(cx.root, call_mth)
		!= MethodInfo::get_args_count(cx.root, MethodNode::get_method_info(cx.root, mth))
	{
		return false;
	}
	// rename method only from current class
	if !ClassNode::java_equals(
		cx.root,
		MethodNode::get_parent_class(cx.root, mth),
		MethodNode::get_parent_class(cx.root, wrapped_mth),
	) {
		return false;
	}
	// all args must be registers passed from method args (allow only casts insns)
	let arguments: Vec<ArgId> = InsnNode::get_arguments(cx, insn).to_vec();
	for arg in arguments {
		if !registers_and_casts_only(cx, arg) {
			return false;
		}
	}
	// remove confirmed, change visibility and name if needed
	if !wrapped_acc_flags.is_public() && !cx.root.get_args().is_respect_bytecode_acc_modifiers() {
		// must be public
		fix_access_modifiers::change_visibility(cx.root, CodeNodeRef::Method(wrapped_mth), access_flags::PUBLIC);
	}
	let alias: JStr = MethodNode::get_alias(cx.root, mth);
	// Java `Objects.equals(wrappedMth.getAlias(), alias)`: both non-null.
	if MethodNode::get_alias(cx.root, wrapped_mth) != alias {
		MethodNode::rename(cx.root, wrapped_mth, alias);
		let rename_reason: AttrRef<RenameReasonAttr> = RenameReasonAttr::for_node(
			&mut cx.root.arenas.methods[wrapped_mth].notification_attr_node.line_attr_node.attr_node,
		);
		rename_reason.get().append(&JStr::from("merged with bridge method [inline-methods]"));
	}
	let replace_attr: AttrRef<dyn Attr> = AttrRef::new(MethodReplaceAttr::new(mth)).upcast(|a| a as _);
	cx.root.arenas.methods[wrapped_mth].add_attr_i_jadx_attribute(replace_attr);
	if wrapped_mth == mth {
		// JAVA: copyAttributeFrom(this, type) re-adds the same attribute handle under its own key: no-op.
	} else {
		let (wrapped_node, mth_node) = cx.root.arenas.methods.get2_mut(wrapped_mth, mth);
		wrapped_node.copy_attribute_from(
			&mth_node.notification_attr_node.line_attr_node.attr_node,
			&a_type::METHOD_OVERRIDE,
		);
	}
	let mut msg = JStrBuilder::new();
	msg.append_str("Method merged with bridge method: ");
	msg.append(&MethodInfo::get_short_id(cx.root, MethodNode::get_method_info(cx.root, mth)));
	cx.root.arenas.methods[wrapped_mth].notification_attr_node.add_debug_comment(msg.build());
	true
}

/// Java `private static boolean registersAndCastsOnly(InsnArg arg)`.
fn registers_and_casts_only(cx: &Ctx<'_>, arg: ArgId) -> bool {
	if InsnArg::is_register(cx, arg) {
		return true;
	}
	if InsnArg::is_insn_wrap(cx, arg) {
		let wrap_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, arg);
		if InsnNode::get_type(cx, wrap_insn) == InsnType::CHECK_CAST {
			return registers_and_casts_only(cx, InsnNode::get_arg(cx, wrap_insn, 0));
		}
	}
	false
}

/// Remove public empty constructors (static or default)
///
/// Java `private static void removeEmptyMethods(MethodNode mth)`.
fn remove_empty_methods(cx: &mut Ctx<'_>, mth: MethodId) {
	let cx = &mut cx.for_mth(mth);
	if !MethodNode::get_arg_regs(cx, mth).is_empty() {
		return;
	}
	let af: AccessInfo = MethodNode::get_access_flags(cx.root, mth);
	let public_constructor: bool = MethodNode::is_constructor(cx.root, mth) && af.is_public();
	let enum_def_constructor: bool = MethodNode::is_constructor(cx.root, mth)
		&& cx.root.arenas.classes[MethodNode::get_parent_class(cx.root, mth)].contains_a_flag(AFlag::CONVERTED_ENUM);
	let cls_init: bool =
		MethodInfo::is_class_init(cx.root, MethodNode::get_method_info(cx.root, mth)) && af.is_static();
	if public_constructor || enum_def_constructor || cls_init {
		// Java `Utils.isEmpty(mth.getBasicBlocks())`: a null list counts as empty.
		let blocks: &[BlockId] = MethodNode::get_basic_blocks(cx, mth).unwrap_or(&[]);
		if !block_utils::is_all_blocks_empty(cx, blocks) {
			return;
		}
		if cls_init {
			cx.root.arenas.methods[mth].add_a_flag(AFlag::DONT_GENERATE);
		} else {
			// don't remove default constructor if other constructors exists or constructor has annotations
			if MethodNode::is_default_constructor(cx, mth)
				&& !is_non_default_constructor_exists(cx, mth)
				&& !cx.root.arenas.methods[mth].contains_i_jadx_attr_type(&jadx_attr_type::ANNOTATION_LIST)
			{
				cx.root.arenas.methods[mth].add_a_flag(AFlag::DONT_GENERATE);
			}
		}
	}
}

/// Java `private static boolean isNonDefaultConstructorExists(MethodNode defCtor)`.
fn is_non_default_constructor_exists(cx: &mut Ctx<'_>, def_ctor: MethodId) -> bool {
	let parent_class: ClassId = MethodNode::get_parent_class(cx.root, def_ctor);
	// snapshot: each iteration re-targets cx at `mth` so isDefaultConstructor reads mth's own body
	let methods: Vec<MethodId> = ClassNode::get_methods(cx.root, parent_class).to_vec();
	for mth in methods {
		if mth != def_ctor
			&& MethodNode::is_constructor(cx.root, mth)
			&& !MethodNode::is_default_constructor(&cx.for_mth(mth), mth)
		{
			return true;
		}
	}
	false
}

/// Java `@JadxVisitor` annotation on the class (elements as quoted in the class doc above);
/// read by `JadxVisitorsOrderTest` (see jadx_visitor.rs).
pub fn jadx_visitor() -> crate::core::dex::visitors::jadx_visitor::JadxVisitor {
	// JAVA: runAfter = { ModVisitor.class, FixAccessModifiers.class, ProcessAnonymous.class, ExtractFieldInit.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.ModVisitor"),
		crate::java::JClass::of("jadx.core.dex.visitors.fixaccessmodifiers.FixAccessModifiers"),
		crate::java::JClass::of("jadx.core.dex.visitors.ProcessAnonymous"),
		crate::java::JClass::of("jadx.core.dex.visitors.ExtractFieldInit"),
	];
	crate::core::dex::visitors::jadx_visitor::JadxVisitor::new(JStr::from("ClassModifier"), JStr::from("Remove synthetic classes, methods and fields"))
		.with_run_after(RUN_AFTER)
}
