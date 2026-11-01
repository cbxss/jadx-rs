// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/ConstInlineVisitor.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg::{self, InsnArg};
use crate::core::dex::instructions::args::literal_arg::LiteralArg;
use crate::core::dex::instructions::args::primitive_type::PrimitiveType;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::base_invoke_node::BaseInvokeNode;
use crate::core::dex::instructions::const_string_node::ConstStringNode;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_field_info_ref::FieldInfoRef;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::dex::visitors::mod_visitor;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::insn_remover;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, ClassId, InsnId, MethodId, SsaVarId};
use crate::java::{JList, JResult, JStr, JavaBoxed};
use crate::jthrow;

/// Java annotation on the class:
/// `@JadxVisitor(name = "Constants Inline", desc = "Inline constant registers into instructions",
/// runAfter = { SSATransform.class, MarkFinallyVisitor.class }, runBefore = TypeInferenceVisitor.class)`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { SSATransform.class, MarkFinallyVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.ssa.SSATransform"),
		crate::java::JClass::of("jadx.core.dex.visitors.finaly.MarkFinallyVisitor"),
	];
	// JAVA: runBefore = { TypeInferenceVisitor.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor"),
	];
	JadxVisitor::new(JStr::from("Constants Inline"), JStr::from("Inline constant registers into instructions"))
		.with_run_after(RUN_AFTER)
		.with_run_before(RUN_BEFORE)
}

/// Java `public class ConstInlineVisitor extends AbstractVisitor` (stateless).
pub struct ConstInlineVisitor;

impl ConstInlineVisitor {
	pub fn new() -> ConstInlineVisitor {
		ConstInlineVisitor
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for ConstInlineVisitor {
	fn default() -> Self {
		Self::new()
	}
}

/// Java `Object.getClass()` for `ConstInlineVisitor`.
impl crate::java::JavaObject for ConstInlineVisitor {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.ConstInlineVisitor"
	}
}

impl IDexTreeVisitor for ConstInlineVisitor {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("ConstInlineVisitor")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&mut self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		Ok(true)
	}

	fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if MethodNode::is_no_code(cx.root, mth) {
			return Ok(());
		}
		process(cx, mth);
		Ok(())
	}
}

pub fn process(cx: &mut Ctx<'_>, mth: MethodId) {
	let mut to_remove: JList<InsnId> = JList::new();
	// JAVA: for-each over mth.getBasicBlocks(); the body does not modify the block list.
	let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
	for block in blocks {
		to_remove.clear();
		// JAVA: for-each over block.getInstructions(); removal is deferred to removeAllAndUnbind,
		// so the body does not modify the instruction list.
		let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
		for insn in insns {
			check_insn(cx, mth, insn, &mut to_remove);
		}
		insn_remover::remove_all_and_unbind_method_node_block_node_list(cx, mth, block, &to_remove);
	}
}

fn check_insn(cx: &mut Ctx<'_>, mth: MethodId, insn: InsnId, to_remove: &mut JList<InsnId>) {
	if cx.body().insns[insn].contains_a_flag(AFlag::DONT_INLINE)
		|| cx.body().insns[insn].contains_a_flag(AFlag::DONT_GENERATE)
		|| InsnNode::get_result(cx, insn).is_none()
	{
		return;
	}
	let result: ArgId = InsnNode::get_result(cx, insn).expect("NPE: insn.getResult()");
	let s_var: Option<SsaVarId> = RegisterArg::get_s_var(cx, result);
	let const_arg: ArgId;
	// JAVA: Runnable onSuccess
	let mut on_success: Option<Box<dyn FnOnce(&mut Ctx<'_>)>> = None;
	match InsnNode::get_type(cx, insn) {
		InsnType::CONST | InsnType::MOVE => {
			const_arg = InsnNode::get_arg(cx, insn, 0);
			if !InsnArg::is_literal(cx, const_arg) {
				return;
			}
			if InsnArg::is_zero_literal(cx, const_arg) && forbid_null_inlines(cx, s_var.expect("NPE: sVar")) {
				// all usages forbids inlining
				return;
			}
		}
		InsnType::CONST_STR => {
			// JAVA: ((ConstStringNode) insn).getString()
			let s: Option<JStr> = ConstStringNode::get_string(cx, insn);
			let parent_class: ClassId = MethodNode::get_parent_class(cx.root, mth);
			// JAVA: parentClass.getConstField(s); ConstStorage returns null for a null value.
			let f: Option<FieldInfoRef> = match s {
				Some(s) => ClassNode::get_const_field_object(&mut *cx.root, parent_class, &JavaBoxed::String(s)),
				None => None,
			};
			match f {
				None => {
					let copy: InsnId = InsnNode::copy_without_result(cx, insn);
					const_arg = insn_arg::wrap_arg(cx, copy);
				}
				Some(f) => {
					let field_info = f.get_field_info(cx.root);
					let const_get: InsnId = IndexInsnNode::new(cx, InsnType::SGET, InsnIndex::Field(field_info), 0);
					const_arg = insn_arg::wrap_arg(cx, const_get);
					InsnArg::set_type(cx, const_arg, Some(arg_type::STRING.clone()));
					on_success = Some(Box::new(move |cx: &mut Ctx<'_>| mod_visitor::add_field_usage(&mut *cx.root, f, mth)));
				}
			}
		}
		InsnType::CONST_CLASS => {
			if SSAVar::is_used_in_phi(cx, s_var.expect("NPE: sVar.isUsedInPhi()")) {
				return;
			}
			let copy: InsnId = InsnNode::copy_without_result(cx, insn);
			const_arg = insn_arg::wrap_arg(cx, copy);
			InsnArg::set_type(cx, const_arg, Some(arg_type::CLASS.clone()));
		}
		_ => return,
	}

	// all check passed, run replace
	if replace_const(cx, mth, insn, const_arg) {
		to_remove.add(insn);
		if let Some(on_success) = on_success {
			on_success(cx);
		}
	}
}

/// Don't inline null object
fn forbid_null_inlines(cx: &mut Ctx<'_>, s_var: SsaVarId) -> bool {
	// JAVA: for-each over sVar.getUseList(); the body only adds flags, it does not modify the list.
	let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, s_var).to_vec();
	if use_list.is_empty() {
		return false;
	}
	let mut k: i32 = 0;
	for &use_arg in &use_list {
		let insn: Option<InsnId> = InsnArg::get_parent_insn(cx, use_arg);
		if let Some(insn) = insn {
			if forbid_null_arg_inline(cx, insn, use_arg) {
				k += 1;
			}
		}
	}
	k == use_list.len() as i32
}

fn forbid_null_arg_inline(cx: &mut Ctx<'_>, insn: InsnId, use_arg: ArgId) -> bool {
	if InsnNode::get_type(cx, insn) == InsnType::MOVE {
		// result is null, chain checks
		let result: ArgId = InsnNode::get_result(cx, insn).expect("NPE: insn.getResult()");
		let s_var: SsaVarId = RegisterArg::get_s_var(cx, result).expect("NPE: insn.getResult().getSVar()");
		return forbid_null_inlines(cx, s_var);
	}
	if !can_use_null(cx, insn, use_arg) {
		cx.body_mut().args[use_arg].typed.attr_node.add_a_flag(AFlag::DONT_INLINE_CONST);
		return true;
	}
	false
}

fn can_use_null(cx: &Ctx<'_>, insn: InsnId, use_arg: ArgId) -> bool {
	match InsnNode::get_type(cx, insn) {
		InsnType::INVOKE => {
			// JAVA: ((InvokeNode) insn).getInstanceArg() — virtual call (InvokeCustomNode etc. override it).
			match &cx.body().insns[insn].kind {
				InsnNodeKind::InvokeNode(_)
				| InsnNodeKind::InvokeCustomNode(_)
				| InsnNodeKind::InvokeCustomRawNode(_)
				| InsnNodeKind::InvokePolymorphicNode(_) => {}
				_ => panic!("ClassCastException: insn is not an InvokeNode"),
			}
			BaseInvokeNode::get_instance_arg(cx, insn) != Some(use_arg)
		}

		InsnType::ARRAY_LENGTH
		| InsnType::AGET
		| InsnType::APUT
		| InsnType::IGET
		| InsnType::SWITCH
		| InsnType::MONITOR_ENTER
		| InsnType::MONITOR_EXIT
		| InsnType::INSTANCE_OF => InsnNode::get_arg(cx, insn, 0) != use_arg,

		InsnType::IPUT => InsnNode::get_arg(cx, insn, 1) != use_arg,

		_ => true,
	}
}

fn replace_const(cx: &mut Ctx<'_>, mth: MethodId, const_insn: InsnId, const_arg: ArgId) -> bool {
	let result: ArgId = InsnNode::get_result(cx, const_insn).expect("NPE: constInsn.getResult()");
	let ssa_var: SsaVarId = RegisterArg::get_s_var(cx, result).expect("NPE: constInsn.getResult().getSVar()");
	if SSAVar::get_use_count(cx, ssa_var) == 0 {
		return true;
	}
	// JAVA: new ArrayList<>(ssaVar.getUseList()) — a snapshot copy.
	let use_list: JList<ArgId> = {
		let mut l = JList::new();
		l.add_all(SSAVar::get_use_list(cx, ssa_var).iter().copied());
		l
	};
	let use_list_size: i32 = use_list.len() as i32;
	let mut replace_count: i32 = 0;
	for arg in use_list.into_iter() {
		if can_inline(cx, mth, arg) && replace_arg(cx, mth, arg, const_arg, const_insn) {
			replace_count += 1;
		}
	}
	if replace_count == use_list_size {
		return true;
	}
	// hide insn if used only in not generated insns
	let all_ignore: bool = {
		let uses: Vec<ArgId> = SSAVar::get_use_list(cx, ssa_var).to_vec();
		uses.into_iter().all(|reg| can_ignore_insn(cx, reg))
	};
	if all_ignore {
		cx.body_mut().insns[const_insn].add_a_flag(AFlag::DONT_GENERATE);
	}
	false
}

fn can_ignore_insn(cx: &Ctx<'_>, reg: ArgId) -> bool {
	let parent_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, reg);
	let parent_insn = match parent_insn {
		Some(p) if InsnNode::get_type(cx, p) != InsnType::PHI => p,
		_ => return false,
	};
	if RegisterArg::is_linked_to_other_ssa_vars(cx, reg) {
		return false;
	}
	cx.body().insns[parent_insn].contains_a_flag(AFlag::DONT_GENERATE)
}

#[allow(clippy::needless_bool)]
fn can_inline(cx: &mut Ctx<'_>, _mth: MethodId, arg: ArgId) -> bool {
	if cx.body().args[arg].typed.attr_node.contains_a_flag(AFlag::DONT_INLINE_CONST)
		|| cx.body().args[arg].typed.attr_node.contains_a_flag(AFlag::DONT_INLINE)
	{
		return false;
	}
	let parent_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, arg);
	let parent_insn = match parent_insn {
		Some(p) => p,
		None => return false,
	};
	if cx.body().insns[parent_insn].contains_a_flag(AFlag::DONT_GENERATE) {
		return false;
	}
	if RegisterArg::is_linked_to_other_ssa_vars(cx, arg)
		&& !SSAVar::is_used_in_phi(cx, RegisterArg::get_s_var(cx, arg).expect("NPE: arg.getSVar()"))
	{
		// don't inline vars used in finally block
		return false;
	}
	if InsnNode::get_type(cx, parent_insn) == InsnType::CONSTRUCTOR {
		// don't inline into anonymous call if it can be inlined later
		// JAVA: mth.root().getMethodUtils().resolveMethod((ConstructorInsn) parentInsn)
		if !matches!(cx.body().insns[parent_insn].kind, InsnNodeKind::ConstructorInsn(_)) {
			panic!("ClassCastException: parentInsn is not a ConstructorInsn");
		}
		let ctr_mth: Option<MethodId> = {
			let method_utils = cx.root.get_method_utils().clone();
			method_utils.resolve_method(cx, parent_insn)
		};
		if let Some(ctr_mth) = ctr_mth {
			if cx.root.arenas.methods[ctr_mth].contains_a_flag(AFlag::METHOD_CANDIDATE_FOR_INLINE)
				|| cx.root.arenas.methods[ctr_mth].contains_a_flag(AFlag::ANONYMOUS_CONSTRUCTOR)
			{
				return false;
			}
		}
	}
	true
}

fn replace_arg(cx: &mut Ctx<'_>, mth: MethodId, arg: ArgId, const_arg: ArgId, const_insn: InsnId) -> bool {
	let use_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, arg);
	let use_insn = match use_insn {
		Some(u) => u,
		None => return false,
	};
	let insn_type: InsnType = InsnNode::get_type(cx, use_insn);
	if insn_type == InsnType::PHI {
		return false;
	}

	if InsnArg::is_literal(cx, const_arg) {
		// JAVA: ((LiteralArg) constArg).getLiteral()
		let literal: i64 = LiteralArg::get_literal(cx, const_arg);
		let mut arg_type: ArgType = RegisterArg::get_type(cx, arg);
		if arg_type.same(&arg_type::UNKNOWN) {
			arg_type = RegisterArg::get_init_type(cx, arg).expect("NPE: arg.getInitType()");
		}
		if arg_type.is_object() && literal != 0 {
			arg_type = arg_type::NARROW_NUMBERS.clone();
		}
		let lit_arg: ArgId = insn_arg::lit_long_arg_type(cx, literal, Some(arg_type));
		{
			// JAVA: litArg is a fresh literal, never the same object as constArg.
			let (lit_data, const_data) = cx.body_mut().args.get2_mut(lit_arg, const_arg);
			lit_data.typed.attr_node.copy_attributes_from_attr_node(&const_data.typed.attr_node);
		}
		if !InsnNode::replace_arg(cx, use_insn, arg, lit_arg) {
			return false;
		}
		// arg replaced, made some optimizations
		let mut field_node: Option<FieldInfoRef> = None;
		let lit_arg_type: ArgType = InsnArg::get_type(cx, lit_arg).expect("NPE: litArg.getType()");
		let parent_class: ClassId = MethodNode::get_parent_class(cx.root, mth);
		if lit_arg_type.is_type_known() {
			field_node = ClassNode::get_const_field_by_literal_arg(cx, parent_class, lit_arg);
		} else if lit_arg_type.contains(PrimitiveType::INT) {
			field_node = ClassNode::get_const_field_object_boolean(
				&mut *cx.root,
				parent_class,
				&JavaBoxed::Integer(literal as i32),
				false,
			);
		}
		if let Some(field_node) = field_node {
			let field_info = field_node.get_field_info(cx.root);
			let sget_insn: InsnId = IndexInsnNode::new(cx, InsnType::SGET, InsnIndex::Field(field_info), 0);
			if InsnArg::wrap_instruction_method_node_insn_node(cx, lit_arg, mth, sget_insn).is_some() {
				mod_visitor::add_field_usage(&mut *cx.root, field_node, mth);
			}
		} else {
			add_explicit_cast(cx, use_insn, lit_arg);
		}
	} else {
		let dup: ArgId = InsnArg::duplicate(cx, const_arg);
		if !InsnNode::replace_arg(cx, use_insn, arg, dup) {
			return false;
		}
	}
	InsnNode::inherit_metadata(cx, use_insn, const_insn);
	true
}

fn add_explicit_cast(cx: &mut Ctx<'_>, insn: InsnId, arg: ArgId) {
	// JAVA: insn instanceof BaseInvokeNode
	let is_base_invoke = matches!(
		cx.body().insns[insn].kind,
		InsnNodeKind::InvokeNode(_)
			| InsnNodeKind::ConstructorInsn(_)
			| InsnNodeKind::InvokeCustomNode(_)
			| InsnNodeKind::InvokeCustomRawNode(_)
			| InsnNodeKind::InvokePolymorphicNode(_)
	);
	if is_base_invoke {
		let call_insn: InsnId = insn;
		let call_mth = BaseInvokeNode::get_call_mth(cx, call_insn);
		if BaseInvokeNode::get_instance_arg(cx, call_insn) == Some(arg) {
			// instance arg is null, force cast
			if !InsnArg::is_zero_literal(cx, arg) {
				jthrow!(JADX_RUNTIME_EXCEPTION, "Unexpected instance arg in invoke");
			}
			let cast_type: ArgType = ClassInfo::get_type(cx.root, MethodInfo::get_decl_class(cx.root, call_mth));
			let cast_insn: InsnId = IndexInsnNode::new(cx, InsnType::CAST, InsnIndex::Type(cast_type.clone()), 1);
			InsnNode::add_arg(cx, cast_insn, arg);
			cx.body_mut().insns[cast_insn].add_a_flag(AFlag::EXPLICIT_CAST);
			let wrap_cast: ArgId = insn_arg::wrap_arg(cx, cast_insn);
			InsnArg::set_type(cx, wrap_cast, Some(cast_type));
			InsnNode::replace_arg(cx, insn, arg, wrap_cast);
		} else {
			let offset: i32 = BaseInvokeNode::get_first_arg_offset(cx, call_insn);
			let arg_index: i32 = InsnNode::get_arg_index(cx, insn, arg);
			let arg_type: ArgType =
				MethodInfo::get_arguments_types(cx.root, call_mth)[(arg_index.wrapping_sub(offset)) as usize].clone();
			if arg_type.is_primitive() {
				LiteralArg::set_type(cx, arg, Some(arg_type.clone()));
				if arg_type == *arg_type::BYTE {
					cx.body_mut().args[arg].typed.attr_node.add_a_flag(AFlag::EXPLICIT_PRIMITIVE_TYPE);
				}
			}
		}
	}
}
