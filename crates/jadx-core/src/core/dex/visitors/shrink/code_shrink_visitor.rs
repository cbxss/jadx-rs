// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/shrink/CodeShrinkVisitor.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::named::Named;
use crate::core::dex::instructions::args::named_arg::NamedArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::abstract_visitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::shrink::args_info::ArgsInfo;
use crate::core::dex::visitors::shrink::wrap_info::WrapInfo;
use crate::core::utils::block_utils;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::insn_list::InsnList;
use crate::core::utils::insn_remover;
use crate::core::utils::region_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, ClassId, InsnId, MethodId, Shared, SsaVarId};
use crate::java::exceptions::throw;
use crate::java::util::BitSet;
use crate::java::{JList, JResult, JStr, JStrBuilder, JavaThrowable};

/// Java `@JadxVisitor(name = "CodeShrinkVisitor", desc = "Inline variables to make code smaller",
/// runAfter = { ModVisitor.class })`.
pub const JADX_VISITOR_NAME: &str = "CodeShrinkVisitor";
pub const JADX_VISITOR_DESC: &str = "Inline variables to make code smaller";
// JAVA: runAfter = { ModVisitor.class } (visitor ordering metadata; see jadx_visitor.rs).

/// Java `public class CodeShrinkVisitor extends AbstractVisitor`.
pub struct CodeShrinkVisitor;

crate::java_object!(CodeShrinkVisitor, "jadx.core.dex.visitors.shrink.CodeShrinkVisitor");

impl CodeShrinkVisitor {
	/// Java implicit `public CodeShrinkVisitor()`.
	pub fn new() -> CodeShrinkVisitor {
		CodeShrinkVisitor
	}

	/// Inherited `AbstractVisitor.toString()`: returns `getName()`.
	pub fn to_jstring(&self) -> JStr {
		abstract_visitor::to_jstring(self)
	}
}

impl IDexTreeVisitor for CodeShrinkVisitor {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("CodeShrinkVisitor")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		abstract_visitor::init(root)
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		abstract_visitor::visit_class_node(cx, cls)
	}

	/// Java `@Override public void visit(MethodNode mth)`.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		jadx_java::jframe!("jadx.core.dex.visitors.shrink.CodeShrinkVisitor", "visit", "CodeShrinkVisitor.java", 39; "shrinkMethod");
		shrink_method(cx, mth);
		Ok(())
	}
}

/// Java `public static void shrinkMethod(MethodNode mth)`.
pub fn shrink_method(cx: &mut Ctx<'_>, mth: MethodId) {
	// Callers (EnumVisitor, ExtractFieldInit) pass a method other than the current one; the body
	// helpers below read `cx.body()`, so re-scope to `mth`.
	let cx: &mut Ctx<'_> = &mut cx.for_mth(mth);
	if MethodNode::is_no_code(cx.root, mth) {
		return;
	}
	cx.root.arenas.methods[mth].remove_a_flag(AFlag::REQUEST_CODE_SHRINK);
	// JAVA: for-each over mth.getBasicBlocks(); the body changes block contents, not the block list.
	let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth)
		.expect("NPE: MethodNode.getBasicBlocks() is null")
		.to_vec();
	for block in blocks {
		{
			jadx_java::jframe!("jadx.core.dex.visitors.shrink.CodeShrinkVisitor", "shrinkMethod", "CodeShrinkVisitor.java", 48; "shrinkBlock");
			shrink_block(cx, mth, block);
		}
		simplify_move_insns(cx, mth, block);
	}
}

/// Java `private static void shrinkBlock(MethodNode mth, BlockNode block)`.
fn shrink_block(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId) {
	if BlockNode::get_instructions(cx, block).is_empty() {
		return;
	}
	// JAVA: `new InsnList(block.getInstructions())` aliases the block list; this block's list is
	// not modified until the inline loop below, after the last use of `insnList`. In checkInline the
	// cross-block inline only runs when `assignPos == -1`, i.e. assignInsn is not in this block, so
	// `assignBlock != block` and only other blocks change; the snapshot is equivalent.
	let insn_list = InsnList::new(BlockNode::get_instructions(cx, block).to_vec());
	let insn_count = insn_list.size();
	let args_list: Shared<JList<Shared<ArgsInfo>>> = Shared::new(JList::with_capacity(insn_count as usize));
	for i in 0..insn_count {
		let args_info = ArgsInfo::new(cx, insn_list.get(i), args_list.clone(), i);
		args_list.get().add(Shared::new(args_info));
	}
	let mut wrap_list: JList<WrapInfo> = JList::new();
	// JAVA: for-each over argsList; checkInline doesn't add to or remove from the list.
	let args_infos: Vec<Shared<ArgsInfo>> = args_list.get().to_vec();
	for args_info in &args_infos {
		let args: Vec<ArgId> = args_info.get().get_args().to_vec();
		let mut i = args.len() as i32 - 1;
		while i >= 0 {
			let arg = args[i as usize];
			check_inline(cx, mth, block, &insn_list, &mut wrap_list, args_info, arg);
			i -= 1;
		}
	}
	if !wrap_list.is_empty() {
		for wrap_info in wrap_list.iter() {
			jadx_java::jframe!("jadx.core.dex.visitors.shrink.CodeShrinkVisitor", "shrinkBlock", "CodeShrinkVisitor.java", 73; "inline", "getArg", "getInsn");
			inline(cx, mth, wrap_info.get_arg(), wrap_info.get_insn(), block);
		}
	}
}

/// Java `private static void checkInline(MethodNode mth, BlockNode block, InsnList insnList,
/// List<WrapInfo> wrapList, ArgsInfo argsInfo, RegisterArg arg)`.
fn check_inline(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	block: BlockId,
	insn_list: &InsnList,
	wrap_list: &mut JList<WrapInfo>,
	args_info: &Shared<ArgsInfo>,
	arg: ArgId,
) {
	if cx.body().args[arg].contains_a_flag(AFlag::DONT_INLINE)
		|| InsnArg::get_parent_insn(cx, arg).is_none()
		|| cx.body().insns[InsnArg::get_parent_insn(cx, arg).expect("NPE: arg.getParentInsn()")]
			.contains_a_flag(AFlag::DONT_GENERATE)
	{
		return;
	}
	let s_var = RegisterArg::get_s_var(cx, arg);
	let s_var: SsaVarId = match s_var {
		None => return,
		Some(s_var) => s_var,
	};
	if cx.body().args[SSAVar::get_assign(cx, s_var)].contains_a_flag(AFlag::DONT_INLINE) {
		return;
	}
	let assign_insn = InsnArg::get_parent_insn(cx, SSAVar::get_assign(cx, s_var));
	let assign_insn: InsnId = match assign_insn {
		None => return,
		Some(assign_insn) => assign_insn,
	};
	if cx.body().insns[assign_insn].contains_a_flag(AFlag::DONT_INLINE)
		|| cx.body().insns[assign_insn].contains_a_flag(AFlag::WRAPPED)
	{
		return;
	}
	let assign_inline = cx.body().insns[assign_insn].contains_a_flag(AFlag::FORCE_ASSIGN_INLINE);
	if !assign_inline && SSAVar::is_used_in_phi(cx, s_var) {
		return;
	}
	// allow inline only one use arg
	let mut use_count: i32 = 0;
	// JAVA: for-each over sVar.getUseList(); the body doesn't modify the list.
	let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, s_var).to_vec();
	for use_arg in use_list {
		let parent_insn = InsnArg::get_parent_insn(cx, use_arg);
		if let Some(parent_insn) = parent_insn {
			if cx.body().insns[parent_insn].contains_a_flag(AFlag::DONT_GENERATE) {
				continue;
			}
		}
		if !assign_inline && cx.body().args[use_arg].contains_a_flag(AFlag::DONT_INLINE_CONST) {
			return;
		}
		use_count = use_count.wrapping_add(1);
	}
	if !assign_inline && use_count != 1 {
		return;
	}
	if !assign_inline && SSAVar::get_name(cx, s_var).is_some() {
		let s_var_name = SSAVar::get_name(cx, s_var).expect("NPE: sVar.getName()");
		if search_arg_with_name(cx, assign_insn, &s_var_name) {
			// allow inline if name is reused in result
		} else if var_with_same_name_exists(cx, mth, s_var) {
			// allow inline if var name is duplicated
		} else {
			// reject inline of named variable
			return;
		}
	}
	if !check_lambda_inline(cx, arg, assign_insn) {
		return;
	}

	let assign_pos = insn_list.get_index_insn_node(assign_insn);
	if assign_pos != -1 {
		let wrap_info = ArgsInfo::check_inline(args_info, cx, assign_pos, arg);
		if let Some(wrap_info) = wrap_info {
			wrap_list.add(wrap_info);
		}
	} else {
		// another block
		let assign_block = block_utils::get_block_by_insn_method_node_insn_node(cx, mth, Some(assign_insn));
		if let Some(assign_block) = assign_block {
			let use_insn = args_info.get().get_insn();
			if Some(assign_insn) != InsnArg::get_parent_insn(cx, arg)
				&& can_move_between_blocks(cx, mth, assign_insn, assign_block, block, use_insn)
			{
				if assign_inline {
					assign_inline_fn(cx, mth, arg, assign_insn, assign_block);
				} else {
					jadx_java::jframe!("jadx.core.dex.visitors.shrink.CodeShrinkVisitor", "checkInline", "CodeShrinkVisitor.java", 143; "inline");
					inline(cx, mth, arg, assign_insn, assign_block);
				}
			}
		}
	}
}

/// Forbid inline lambda into invoke as an instance arg, i.e. this will not compile:
/// `() -> { ... }.apply();`
///
/// Java `private static boolean checkLambdaInline(RegisterArg arg, InsnNode assignInsn)`.
fn check_lambda_inline(cx: &Ctx<'_>, arg: ArgId, assign_insn: InsnId) -> bool {
	if InsnNode::get_type(cx, assign_insn) == InsnType::INVOKE
		&& matches!(cx.body().insns[assign_insn].kind, InsnNodeKind::InvokeCustomNode(..))
	{
		let s_var = RegisterArg::get_s_var(cx, arg).expect("NPE: arg.getSVar()");
		// JAVA: for-each over getUseList(); the body doesn't modify the list.
		let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, s_var).to_vec();
		for use_arg in use_list {
			let parent_insn = InsnArg::get_parent_insn(cx, use_arg);
			if let Some(parent_insn) = parent_insn {
				if InsnNode::get_type(cx, parent_insn) == InsnType::INVOKE {
					// JAVA: (InvokeNode) parentInsn
					match cx.body().insns[parent_insn].kind {
						InsnNodeKind::InvokeNode(..)
						| InsnNodeKind::InvokeCustomNode(..)
						| InsnNodeKind::InvokeCustomRawNode(..)
						| InsnNodeKind::InvokePolymorphicNode(..) => {}
						_ => panic!("ClassCastException: parentInsn cannot be cast to InvokeNode"),
					}
					let inst_arg = InvokeNode::get_instance_arg(cx, parent_insn);
					if let Some(inst_arg) = inst_arg {
						if inst_arg == use_arg {
							return false;
						}
					}
				}
			}
		}
	}
	true
}

/// Java `private static boolean varWithSameNameExists(MethodNode mth, SSAVar inlineVar)`.
fn var_with_same_name_exists(cx: &Ctx<'_>, mth: MethodId, inline_var: SsaVarId) -> bool {
	// JAVA: for-each over mth.getSVars(); the body doesn't modify the list.
	let s_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
	for ssa_var in s_vars {
		if ssa_var == inline_var || SSAVar::get_code_var(cx, ssa_var) == SSAVar::get_code_var(cx, inline_var) {
			continue;
		}
		// JAVA: Objects.equals(ssaVar.getName(), inlineVar.getName())
		if SSAVar::get_name(cx, ssa_var) == SSAVar::get_name(cx, inline_var) {
			return SSAVar::get_use_count(cx, ssa_var) > SSAVar::get_use_count(cx, inline_var);
		}
	}
	false
}

/// Java `private static boolean searchArgWithName(InsnNode assignInsn, String varName)`.
fn search_arg_with_name(cx: &mut Ctx<'_>, assign_insn: InsnId, var_name: &JStr) -> bool {
	let result: Option<ArgId> = InsnNode::visit_args_function(cx, assign_insn, &mut |cx, insn_arg| {
		// JAVA: insnArg instanceof Named
		let arg_name: Option<Option<JStr>> = match cx.body().args[insn_arg].kind {
			InsnArgKind::RegisterArg(..) => Some(<RegisterArg as Named>::get_name(cx, insn_arg)),
			InsnArgKind::NamedArg(..) => Some(<NamedArg as Named>::get_name(cx, insn_arg)),
			_ => None,
		};
		if let Some(arg_name) = arg_name {
			// JAVA: Objects.equals(argName, varName)
			if arg_name.as_ref() == Some(var_name) {
				return Some(insn_arg);
			}
		}
		None
	});
	result.is_some()
}

/// Java `private static boolean assignInline(MethodNode mth, RegisterArg arg, InsnNode assignInsn,
/// BlockNode assignBlock)`. Named `assign_inline_fn` because `check_inline` has a local
/// `assign_inline` (Java's local of the same name).
fn assign_inline_fn(cx: &mut Ctx<'_>, mth: MethodId, arg: ArgId, assign_insn: InsnId, assign_block: BlockId) -> bool {
	let s_var = RegisterArg::get_s_var(cx, arg).expect("NPE: arg.getSVar()");
	let use_arg: ArgId = SSAVar::get_use_list(cx, s_var)[0];
	let use_insn = InsnArg::get_parent_insn(cx, use_arg);
	match use_insn {
		None => return false,
		Some(use_insn) => {
			if cx.body().insns[use_insn].contains_a_flag(AFlag::DONT_GENERATE) {
				return false;
			}
		}
	}
	if !insn_remover::remove_without_unbind(cx, mth, assign_block, assign_insn) {
		return false;
	}
	InsnArg::wrap_instruction_method_node_insn_node(cx, use_arg, mth, assign_insn);
	true
}

/// Java `private static boolean inline(MethodNode mth, RegisterArg arg, InsnNode insn, BlockNode block)`.
fn inline(cx: &mut Ctx<'_>, mth: MethodId, arg: ArgId, insn: InsnId, block: BlockId) -> bool {
	if cx.body().insns[insn].contains_a_flag(AFlag::FORCE_ASSIGN_INLINE) {
		return assign_inline_fn(cx, mth, arg, insn, block);
	}
	// just move instruction into arg, don't unbind/copy/duplicate
	let wrapped_arg = {
		jadx_java::jframe!("jadx.core.dex.visitors.shrink.CodeShrinkVisitor", "inline", "CodeShrinkVisitor.java", 212; "wrapInstruction");
		InsnArg::wrap_instruction_method_node_insn_node_boolean(cx, arg, mth, insn, false)
	};
	let replaced = wrapped_arg.is_some();
	if replaced {
		let parent_insn = InsnArg::get_parent_insn(cx, arg);
		if let Some(parent_insn) = parent_insn {
			InsnNode::inherit_metadata(cx, parent_insn, insn);
		}
		insn_remover::unbind_result(cx, Some(mth), insn);
		insn_remover::remove_without_unbind(cx, mth, block, insn);
	}
	replaced
}

/// Java `private static boolean canMoveBetweenBlocks(MethodNode mth, InsnNode assignInsn,
/// BlockNode assignBlock, BlockNode useBlock, InsnNode useInsn)`.
fn can_move_between_blocks(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	assign_insn: InsnId,
	assign_block: BlockId,
	use_block: BlockId,
	use_insn: InsnId,
) -> bool {
	if !block_utils::is_path_exists_block_node_block_node(cx, assign_block, use_block) {
		return false;
	}

	let args_list = ArgsInfo::get_args_insn_node(cx, assign_insn);
	// JAVA: BitSet args = new BitSet(); for (RegisterArg arg : argsList) args.set(arg.getRegNum());
	let mut args = BitSet::new();
	for arg in args_list.iter() {
		args.set_int(RegisterArg::get_reg_num(cx, *arg));
	}
	let mut start_check = false;
	// JAVA: for-each over assignBlock.getInstructions(); the body doesn't modify the list.
	let assign_block_insns: Vec<InsnId> = BlockNode::get_instructions(cx, assign_block).to_vec();
	for insn in assign_block_insns {
		if start_check && (!InsnNode::can_reorder(cx, insn) || ArgsInfo::used_arg_assign(cx, insn, &args)) {
			return false;
		}
		if insn == assign_insn {
			start_check = true;
		}
	}
	let mut paths_blocks = block_utils::get_all_paths_blocks(cx, assign_block, use_block);
	paths_blocks.remove(&assign_block);
	paths_blocks.remove(&use_block);
	// JAVA: for-each over a HashSet<BlockNode>; every branch either continues or returns false, so
	// the iteration order does not change the result.
	let paths_blocks: Vec<BlockId> = paths_blocks.iter().copied().collect();
	for block in paths_blocks {
		if cx.body().blocks[block].contains_a_flag(AFlag::DONT_GENERATE) {
			if block_utils::check_last_insn_type(cx, BlockRef::BlockNode(block), InsnType::MONITOR_EXIT) {
				if region_utils::is_blocks_in_same_region(cx, mth, assign_block, use_block) {
					// allow move inside same synchronized region
				} else {
					// don't move from synchronized block
					return false;
				}
			}
			// skip checks for not generated blocks
			continue;
		}
		// JAVA: for-each over block.getInstructions(); the body doesn't modify the list.
		let block_insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
		for insn in block_insns {
			if !InsnNode::can_reorder(cx, insn) || ArgsInfo::used_arg_assign(cx, insn, &args) {
				return false;
			}
		}
	}
	// JAVA: for-each over useBlock.getInstructions(); the body doesn't modify the list.
	let use_block_insns: Vec<InsnId> = BlockNode::get_instructions(cx, use_block).to_vec();
	for insn in use_block_insns {
		if insn == use_insn {
			return true;
		}
		if !InsnNode::can_reorder(cx, insn) || ArgsInfo::used_arg_assign(cx, insn, &args) {
			return false;
		}
	}
	let mut msg = JStrBuilder::new();
	msg.append_str("Can't process instruction move : ");
	msg.append(&BlockNode::to_jstring(cx, assign_block));
	throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()))
}

/// Java `private static void simplifyMoveInsns(MethodNode mth, BlockNode block)`.
fn simplify_move_insns(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId) {
	// JAVA: `List<InsnNode> insns = block.getInstructions()` is the live list; `size` is read once
	// and elements are re-read from the block each step.
	let size = BlockNode::get_instructions(cx, block).len() as i32;
	for i in 0..size {
		let insn: InsnId = BlockNode::get_instructions(cx, block)[i as usize];
		if InsnNode::get_type(cx, insn) == InsnType::MOVE {
			// replace 'move' with wrapped insn
			let arg = InsnNode::get_arg(cx, insn, 0);
			if InsnArg::is_insn_wrap(cx, arg) {
				let wrap_insn = InsnWrapArg::get_wrap_insn(cx, arg);
				insn_remover::unbind_result(cx, Some(mth), wrap_insn);
				let result = InsnNode::get_result(cx, insn).expect("NPE: insn.getResult()");
				let dup = RegisterArg::duplicate(cx, result);
				InsnNode::set_result(cx, wrap_insn, Some(dup));
				InsnNode::inherit_metadata(cx, wrap_insn, insn);
				let offset = InsnNode::get_offset(cx, insn);
				InsnNode::set_offset(cx, wrap_insn, offset);
				cx.body_mut().insns[wrap_insn].remove_a_flag(AFlag::WRAPPED);
				BlockNode::get_instructions_mut(cx, block).set(i as usize, wrap_insn);
			}
		}
	}
}
