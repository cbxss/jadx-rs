// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/SimplifyVisitor.java

use crate::core::codegen::type_gen;
use crate::core::consts;
use crate::core::deobf::name_mapper;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info::{self, ClassInfo};
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::info::method_info::{self, MethodInfo};
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg::{self, InsnArg};
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::literal_arg::LiteralArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::arith_node::ArithNode;
use crate::core::dex::instructions::arith_op::ArithOp;
use crate::core::dex::instructions::const_string_node::ConstStringNode;
use crate::core::dex::instructions::filled_new_array_node::FilledNewArrayNode;
use crate::core::dex::instructions::if_node::IfNode;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::invoke_type::InvokeType;
use crate::core::dex::instructions::mods::constructor_insn::ConstructorInsn;
use crate::core::dex::instructions::mods::ternary_insn::TernaryInsn;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::insn_node::{self, InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::regions::conditions::compare::Compare;
use crate::core::dex::regions::conditions::if_condition::IfCondition;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::shrink::code_shrink_visitor;
use crate::core::dex::visitors::typeinference::type_compare_enum::TypeCompareEnum;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::insn_remover::{self, InsnRemover};
use crate::core::utils::{block_utils, insn_list, utils};
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, ClassId, InsnId, MethodId, MethodInfoId};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::io::{new_string, Charset};
use crate::java::object::JavaObject;
use crate::java::{ArrayListItr, JList, JResult, JStr, JStrBuilder};
use crate::jthrow;

/// Java:
/// ```java
/// public class SimplifyVisitor extends AbstractVisitor
/// ```
///
/// Value class (TYPES.tsv scope `value`, identity equality). The `AbstractVisitor` defaults
/// (`visit(ClassNode)`, `getName`, `toString`) are spelled out below with AbstractVisitor's
/// exact bodies. `LOG` is the `tracing` backend (no per-object state).
pub struct SimplifyVisitor {
	/// Java `private MethodInfo stringGetBytesMth;` (OWNERSHIP.tsv: `Option<MethodInfoId>`,
	/// default null until `init`).
	string_get_bytes_mth: Option<MethodInfoId>,
}

crate::java_object!(SimplifyVisitor, "jadx.core.dex.visitors.SimplifyVisitor");

impl SimplifyVisitor {
	/// Implicit default constructor.
	pub fn new() -> SimplifyVisitor {
		SimplifyVisitor { string_get_bytes_mth: None }
	}

	/// Java `@Override public void init(RootNode root)` (declares no checked exception).
	pub fn init(&mut self, root: &mut RootNode) {
		let decl_class = class_info::from_type(root, &arg_type::STRING);
		let ret_type = arg_type::array_arg_type(&arg_type::BYTE);
		self.string_get_bytes_mth =
			Some(method_info::from_details(root, decl_class, JStr::from("getBytes"), JList::empty_list(), ret_type));
	}

	/// Java `@Override public void visit(MethodNode mth)` (OVERLOADS.tsv: `visit_method_node`).
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		if MethodNode::is_no_code(cx.root, mth) {
			return;
		}
		let mut changed = false;
		// The block list itself is not modified by simplifyBlock (only block instruction lists),
		// so iterating a snapshot is equivalent to Java's for-each.
		let blocks: Vec<BlockId> =
			MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
		for block in blocks {
			if self.simplify_block(cx, mth, block) {
				changed = true;
			}
		}
		if changed || cx.root.arenas.methods[mth].contains_a_flag(AFlag::REQUEST_CODE_SHRINK) {
			code_shrink_visitor::shrink_method(cx, mth);
		}
	}

	/// Java `private boolean simplifyBlock(MethodNode mth, BlockNode block)`.
	/// `list` is the block's live instruction list: re-read from the block at every access.
	fn simplify_block(&self, cx: &mut Ctx<'_>, mth: MethodId, block: BlockId) -> bool {
		let mut changed = false;
		let mut i: i32 = 0;
		while (i as usize) < BlockNode::get_instructions(cx, block).len() {
			let insn: InsnId = BlockNode::get_instructions(cx, block)[i as usize];
			let insn_count: i32 = BlockNode::get_instructions(cx, block).len() as i32;
			let mod_insn: Option<InsnId> = self.simplify_insn(cx, mth, insn, None);
			if let Some(mod_insn) = mod_insn {
				let list_size = BlockNode::get_instructions(cx, block).len();
				if (i as usize) < list_size && BlockNode::get_instructions(cx, block)[i as usize] == insn {
					BlockNode::get_instructions_mut(cx, block).set(i as usize, mod_insn);
				} else {
					let idx: i32 = insn_list::get_index_list_insn_node(BlockNode::get_instructions(cx, block), insn);
					if idx == -1 {
						jthrow!(JADX_RUNTIME_EXCEPTION, "Failed to replace insn");
					}
					BlockNode::get_instructions_mut(cx, block).set(idx as usize, mod_insn);
				}
				insn_remover::unbind_insn(cx, Some(mth), insn);
				InsnNode::rebind_args(cx, mod_insn);
				if (BlockNode::get_instructions(cx, block).len() as i32) < insn_count {
					// some insns removed => restart block processing
					self.simplify_block(cx, mth, block);
					return true;
				}
				changed = true;
			}
			i = i.wrapping_add(1);
		}
		changed
	}

	/// Java `private void simplifyArgs(MethodNode mth, InsnNode insn)`.
	/// For-each over the live argument list (`ArrayListItr`: the body replaces elements through
	/// `wrapInstruction` → `setArg`).
	fn simplify_args(&self, cx: &mut Ctx<'_>, mth: MethodId, insn: InsnId) {
		let mut changed = false;
		let mut it = ArrayListItr::new(InsnNode::get_arg_list(cx, insn));
		while it.has_next(InsnNode::get_arg_list(cx, insn)) {
			let arg: ArgId = it.next(InsnNode::get_arg_list(cx, insn));
			if InsnArg::is_insn_wrap(cx, arg) {
				let wrap_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, arg);
				let replace_insn: Option<InsnId> = self.simplify_insn(cx, mth, wrap_insn, Some(insn));
				if let Some(replace_insn) = replace_insn {
					InsnArg::wrap_instruction_method_node_insn_node(cx, arg, mth, replace_insn);
					changed = true;
				}
			}
		}
		if changed {
			InsnNode::rebind_args(cx, insn);
			cx.root.arenas.methods[mth].add_a_flag(AFlag::REQUEST_CODE_SHRINK);
		}
	}

	/// Java `private InsnNode simplifyInsn(MethodNode mth, InsnNode insn, @Nullable InsnNode parentInsn)`.
	fn simplify_insn(&self, cx: &mut Ctx<'_>, mth: MethodId, insn: InsnId, parent_insn: Option<InsnId>) -> Option<InsnId> {
		if cx.body().insns[insn].contains_a_flag(AFlag::DONT_GENERATE) {
			return None;
		}
		self.simplify_args(cx, mth, insn);
		match InsnNode::get_type(cx, insn) {
			InsnType::ARITH => {
				return simplify_arith(cx, insn);
			}

			InsnType::IF => {
				simplify_if(cx, mth, insn);
			}
			InsnType::TERNARY => {
				simplify_ternary(cx, mth, insn);
			}

			InsnType::INVOKE => {
				return convert_invoke(cx, mth, insn);
			}

			InsnType::IPUT | InsnType::SPUT => {
				return convert_field_arith(cx, mth, insn);
			}

			InsnType::CAST | InsnType::CHECK_CAST => {
				return process_cast(cx, mth, insn, parent_insn);
			}

			InsnType::MOVE => {
				let first_arg: ArgId = InsnNode::get_arg(cx, insn, 0);
				if InsnArg::is_literal(cx, first_arg) {
					let const_insn: InsnId = InsnNode::new_insn_type_int(cx, InsnType::CONST, 1);
					let result = InsnNode::get_result(cx, insn);
					InsnNode::set_result(cx, const_insn, result);
					InsnNode::add_arg(cx, const_insn, first_arg);
					InsnNode::copy_attributes_from_insn_node(cx, const_insn, insn);
					return Some(const_insn);
				}
			}

			InsnType::CONSTRUCTOR => {
				return self.simplify_string_constructor(cx, mth, insn);
			}

			_ => {}
		}
		None
	}

	/// Java `private InsnNode simplifyStringConstructor(MethodNode mth, ConstructorInsn insn)`.
	fn simplify_string_constructor(&self, cx: &mut Ctx<'_>, mth: MethodId, insn: InsnId) -> Option<InsnId> {
		let call_mth: MethodInfoId = ConstructorInsn::get_call_mth(cx, insn);
		let decl_class = MethodInfo::get_decl_class(cx.root, call_mth);
		if *ClassInfo::get_type(cx.root, decl_class) == *arg_type::STRING
			&& InsnNode::get_args_count(cx, insn) != 0
			&& InsnArg::is_insn_wrap(cx, InsnNode::get_arg(cx, insn, 0))
		{
			let arr_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, InsnNode::get_arg(cx, insn, 0));
			if InsnNode::get_type(cx, arr_insn) == InsnType::FILLED_NEW_ARRAY && InsnNode::get_args_count(cx, arr_insn) != 0 {
				let elem_type: Option<ArgType> = FilledNewArrayNode::get_elem_type(cx, arr_insn);
				// JAVA: `elemType == ArgType.BYTE || elemType == ArgType.CHAR` (false for null)
				if elem_type.as_ref().is_some_and(|t| t.same(&arg_type::BYTE) || t.same(&arg_type::CHAR)) {
					let mut printable: i32 = 0;
					let mut arr: Vec<i8> = vec![0i8; InsnNode::get_args_count(cx, arr_insn) as usize];
					for i in 0..arr.len() {
						let arr_arg: ArgId = InsnNode::get_arg(cx, arr_insn, i as i32);
						if !InsnArg::is_literal(cx, arr_arg) {
							return None;
						}
						arr[i] = LiteralArg::get_literal(cx, arr_arg) as i8;
						// Java `(char) arr[i]`: byte → char sign-extends.
						if name_mapper::is_printable_char(arr[i] as u16) {
							printable = printable.wrapping_add(1);
						}
					}
					if printable >= (arr.len() as i32).wrapping_sub(printable) {
						// Java `new String(arr)`: decode with the default charset (UTF-8, JDK 18+),
						// malformed input replaced by U+FFFD as the JDK decoder does.
						let decoded: JStr = new_string(&arr, Charset::UTF_8);
						let const_str: InsnId = ConstStringNode::new(cx, Some(decoded));
						if InsnNode::get_args_count(cx, insn) == 1 {
							let result = InsnNode::get_result(cx, insn);
							InsnNode::set_result(cx, const_str, result);
							InsnNode::copy_attributes_from_insn_node(cx, const_str, insn);
							let arg0 = InsnNode::get_arg(cx, insn, 0);
							insn_remover::unbind_arg_usage(cx, Some(mth), arg0);
							return Some(const_str);
						} else {
							let get_bytes_mth: MethodInfoId = self.string_get_bytes_mth.expect("NPE: stringGetBytesMth");
							let in_: InsnId =
								InvokeNode::new_method_info_invoke_type_int(cx, get_bytes_mth, InvokeType::VIRTUAL, 1);
							let const_str_arg: ArgId = insn_arg::wrap_arg(cx, const_str);
							InsnNode::add_arg(cx, in_, const_str_arg);
							let bytes_arg: ArgId = insn_arg::wrap_arg(cx, in_);
							let ret_type = MethodInfo::get_return_type(cx.root, get_bytes_mth);
							InsnArg::set_type(cx, bytes_arg, Some(ret_type));
							InsnNode::set_arg(cx, insn, 0, bytes_arg);
							return None;
						}
					}
				}
			}
		}
		None
	}

	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	/// PORTING "Identity hash and class names": `JStr::from(self.java_simple_name())`
	/// (`abstract_visitor::get_name` is still a `todo!` taking no receiver, so it is spelled out here).
	pub fn get_name(&self) -> JStr {
		JStr::from(self.java_simple_name())
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for SimplifyVisitor {
	fn default() -> Self {
		SimplifyVisitor::new()
	}
}

impl IDexTreeVisitor for SimplifyVisitor {
	fn get_name(&self) -> JStr {
		SimplifyVisitor::get_name(self)
	}

	/// Java `init(RootNode)` override: delegates to the inherent method above.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		SimplifyVisitor::init(self, root);
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Java `visit(MethodNode)` override: delegates to the inherent method above.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		SimplifyVisitor::visit_method_node(self, cx, mth);
		Ok(())
	}
}

/// Java `(ArgType) insn.getIndex()` on an `IndexInsnNode`.
fn index_as_arg_type(cx: &Ctx<'_>, insn: InsnId) -> ArgType {
	match IndexInsnNode::get_index(cx, insn) {
		InsnIndex::Type(t) => t.clone(),
		_ => panic!("ClassCastException: FieldInfo cannot be cast to ArgType"),
	}
}

/// Java `private static InsnNode processCast(MethodNode mth, IndexInsnNode castInsn, @Nullable InsnNode parentInsn)`.
fn process_cast(cx: &mut Ctx<'_>, _mth: MethodId, cast_insn: InsnId, parent_insn: Option<InsnId>) -> Option<InsnId> {
	if cx.body().insns[cast_insn].contains_a_flag(AFlag::EXPLICIT_CAST) {
		return None;
	}
	let cast_arg: ArgId = InsnNode::get_arg(cx, cast_insn, 0);
	let mut arg_type: Option<ArgType> = InsnArg::get_type(cx, cast_arg);

	// Don't removes CHECK_CAST for wrapped INVOKE if invoked method returns different type
	if InsnArg::is_insn_wrap(cx, cast_arg) {
		let wrap_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, cast_arg);
		if InsnNode::get_type(cx, wrap_insn) == InsnType::INVOKE {
			let call_mth = InvokeNode::get_call_mth(cx, wrap_insn);
			arg_type = Some(MethodInfo::get_return_type(cx.root, call_mth));
		}
	}

	let cast_to_type: ArgType = index_as_arg_type(cx, cast_insn);
	if is_arith_wide_up_cast(cx, parent_insn, arg_type.as_ref(), &cast_to_type) {
		return None;
	}
	// JAVA: `mth.root()` is the same RootNode as cx.root.
	if !arg_type::is_cast_needed(cx.root, arg_type.as_ref().expect("NPE: argType"), &cast_to_type)
		|| is_cast_duplicate(cx, cast_insn)
		|| shadowed_by_outer_cast(cx, &cast_to_type, parent_insn)
	{
		let insn_node: InsnId = InsnNode::new_insn_type_int(cx, InsnType::MOVE, 1);
		let offset = InsnNode::get_offset(cx, cast_insn);
		InsnNode::set_offset(cx, insn_node, offset);
		let cast_result = InsnNode::get_result(cx, cast_insn);
		let dup_result = insn_node::duplicate_arg(cx, cast_result);
		InsnNode::set_result(cx, insn_node, dup_result);
		let dup_arg = InsnArg::duplicate(cx, cast_arg);
		InsnNode::add_arg(cx, insn_node, dup_arg);
		return Some(insn_node);
	}
	None
}

/// Keep cast to wide types in arith instructions,
/// because arguments type determine instruction used in result bytecode.
/// Example: (long) i << 32 - without 'long' cast will be used 'int shift' instruction and result
/// will be incorrect
///
/// Java `private static boolean isArithWideUpCast(@Nullable InsnNode parentInsn, ArgType argType, ArgType castToType)`.
/// `argType` comes from `InsnArg.getType()` (nullable); Java dereferences it only inside the branch.
fn is_arith_wide_up_cast(cx: &Ctx<'_>, parent_insn: Option<InsnId>, arg_type: Option<&ArgType>, cast_to_type: &ArgType) -> bool {
	if let Some(parent_insn) = parent_insn {
		if InsnNode::get_type(cx, parent_insn) == InsnType::ARITH
			&& arg_type.expect("NPE: argType").is_primitive()
			&& cast_to_type.is_primitive()
		{
			return cast_to_type.get_reg_count() > arg_type.expect("NPE: argType").get_reg_count();
		}
	}
	false
}

/// Java `private static boolean isCastDuplicate(IndexInsnNode castInsn)`.
fn is_cast_duplicate(cx: &Ctx<'_>, cast_insn: InsnId) -> bool {
	let arg: ArgId = InsnNode::get_arg(cx, cast_insn, 0);
	if InsnArg::is_register(cx, arg) {
		let s_var = RegisterArg::get_s_var(cx, arg);
		if let Some(s_var) = s_var {
			if SSAVar::get_use_count(cx, s_var) == 1 && !SSAVar::is_used_in_phi(cx, s_var) {
				let assign_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, SSAVar::get_assign(cx, s_var));
				if let Some(assign_insn) = assign_insn {
					if InsnNode::get_type(cx, assign_insn) == InsnType::CHECK_CAST {
						let assign_cast_type: ArgType = index_as_arg_type(cx, assign_insn);
						// Java `ArgType.equals(Object)` against the raw index object.
						return match IndexInsnNode::get_index(cx, cast_insn) {
							InsnIndex::Type(t) => assign_cast_type.java_equals(Some(t)),
							_ => false,
						};
					}
				}
			}
		}
	}
	false
}

/// Java `private static boolean shadowedByOuterCast(RootNode root, ArgType castType, @Nullable InsnNode parentInsn)`.
/// Reads `parentInsn` (body), so it takes `cx`; Java's `root` is `cx.root`.
fn shadowed_by_outer_cast(cx: &Ctx<'_>, cast_type: &ArgType, parent_insn: Option<InsnId>) -> bool {
	if let Some(parent_insn) = parent_insn {
		if InsnNode::get_type(cx, parent_insn) == InsnType::CAST {
			let parent_cast_type: ArgType = index_as_arg_type(cx, parent_insn);
			let root: &RootNode = &*cx.root;
			let type_compare = root.get_type_compare();
			let result: TypeCompareEnum =
				type_compare.get_ref().compare_types_arg_type_arg_type(root, &parent_cast_type, cast_type);
			return result.is_narrow();
		}
	}
	false
}

/// Simplify 'cmp' instruction in if condition
///
/// Java `private static void simplifyIf(MethodNode mth, IfNode insn)`.
fn simplify_if(cx: &mut Ctx<'_>, mth: MethodId, insn: InsnId) {
	let f: ArgId = InsnNode::get_arg(cx, insn, 0);
	if InsnArg::is_insn_wrap(cx, f) {
		let wi: InsnId = InsnWrapArg::get_wrap_insn(cx, f);
		if InsnNode::get_type(cx, wi) == InsnType::CMP_L || InsnNode::get_type(cx, wi) == InsnType::CMP_G {
			if InsnArg::is_zero_literal(cx, InsnNode::get_arg(cx, insn, 1)) {
				let op = IfNode::get_op(cx, insn);
				let wi_arg0 = InsnNode::get_arg(cx, wi, 0);
				let arg1 = InsnArg::duplicate(cx, wi_arg0);
				let wi_arg1 = InsnNode::get_arg(cx, wi, 1);
				let arg2 = InsnArg::duplicate(cx, wi_arg1);
				IfNode::change_condition(cx, insn, op, arg1, arg2);
				insn_remover::unbind_insn(cx, Some(mth), wi);
			} else {
				tracing::warn!("TODO: cmp {}", InsnNode::to_jstring(cx, insn));
			}
		}
	}
}

/// Simplify condition in ternary operation
///
/// Java `private static void simplifyTernary(MethodNode mth, TernaryInsn insn)`.
fn simplify_ternary(cx: &mut Ctx<'_>, mth: MethodId, insn: InsnId) {
	let condition = TernaryInsn::get_condition(cx, insn);
	if IfCondition::is_compare(cx, condition) {
		let compare = IfCondition::get_compare(cx, condition).expect("NPE: condition.getCompare()");
		let cmp_insn = Compare::get_insn(cx, compare);
		simplify_if(cx, mth, cmp_insn);
	} else {
		TernaryInsn::simplify_condition(cx, insn);
	}
}

/// Simplify chains of calls to StringBuilder#append() plus constructor of StringBuilder.
/// Those chains are usually automatically generated by the Java compiler when you create String
/// concatenations like <code>"text " + 1 + " text"</code>.
///
/// Java `private static InsnNode convertInvoke(MethodNode mth, InvokeNode insn)`.
fn convert_invoke(cx: &mut Ctx<'_>, mth: MethodId, insn: InsnId) -> Option<InsnId> {
	let call_mth: MethodInfoId = InvokeNode::get_call_mth(cx, insn);

	let decl_class = MethodInfo::get_decl_class(cx.root, call_mth);
	if ClassInfo::get_full_name(cx.root, decl_class) == JStr::from(consts::CLASS_STRING_BUILDER)
		&& *MethodInfo::get_short_id(cx.root, call_mth) == consts::MTH_TOSTRING_SIGNATURE
	{
		let instance_arg: ArgId = InsnNode::get_arg(cx, insn, 0);
		if InsnArg::is_insn_wrap(cx, instance_arg) {
			// Convert 'new StringBuilder(xxx).append(yyy).append(zzz).toString() to STRING_CONCAT insn
			let call_chain: JList<InsnId> = flatten_insn_chain_until(cx, insn, InsnType::CONSTRUCTOR);
			return convert_string_builder_chain(cx, mth, insn, call_chain);
		}
		if InsnArg::is_register(cx, instance_arg) {
			// Convert 'StringBuilder sb = new StringBuilder(xxx); sb.append(yyy); String str = sb.toString();'
			let use_chain: JList<InsnId> = collect_use_chain(cx, mth, insn, instance_arg);
			return convert_string_builder_chain(cx, mth, insn, use_chain);
		}
	}
	None
}

/// Java `private static List<InsnNode> collectUseChain(MethodNode mth, InvokeNode insn, RegisterArg instanceArg)`.
fn collect_use_chain(cx: &Ctx<'_>, mth: MethodId, insn: InsnId, instance_arg: ArgId) -> JList<InsnId> {
	let s_var = RegisterArg::get_s_var(cx, instance_arg).expect("NPE: instanceArg.getSVar()");
	if SSAVar::is_used_in_phi(cx, s_var) || SSAVar::get_use_count(cx, s_var) == 0 {
		return JList::empty_list();
	}
	let mut use_chain: JList<InsnId> =
		JList::with_capacity(SSAVar::get_use_count(cx, s_var).wrapping_add(1) as usize);
	let assign_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, SSAVar::get_assign(cx, s_var));
	let assign_insn = match assign_insn {
		Some(assign_insn) => assign_insn,
		None => return JList::empty_list(),
	};
	use_chain.add(assign_insn);
	for reg in SSAVar::get_use_list(cx, s_var).iter().copied() {
		let parent_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, reg);
		match parent_insn {
			None => return JList::empty_list(),
			Some(parent_insn) => use_chain.add(parent_insn),
		}
	}
	let to_str_idx: i32 = insn_list::get_index_list_insn_node(&use_chain, insn);
	if (use_chain.len() as i32).wrapping_sub(1) != to_str_idx {
		return JList::empty_list();
	}
	use_chain.remove_at(to_str_idx as usize);

	// all insns must be in one block and sequential
	let assign_block: Option<BlockId> = block_utils::get_block_by_insn_method_node_insn_node(cx, mth, Some(assign_insn));
	let assign_block = match assign_block {
		Some(assign_block) => assign_block,
		None => return JList::empty_list(),
	};
	let block_insns: &[InsnId] = BlockNode::get_instructions(cx, assign_block);
	let assign_idx: i32 = insn_list::get_index_list_insn_node(block_insns, assign_insn);
	let chain_size: i32 = use_chain.len() as i32;
	let last_insn: i32 = (block_insns.len() as i32).wrapping_sub(assign_idx);
	if last_insn < chain_size {
		return JList::empty_list();
	}
	let mut i: i32 = 1;
	while i < chain_size {
		if block_insns[assign_idx.wrapping_add(i) as usize] != use_chain[i as usize] {
			return JList::empty_list();
		}
		i = i.wrapping_add(1);
	}
	use_chain
}

/// Java `private static InsnNode convertStringBuilderChain(MethodNode mth, InvokeNode toStrInsn, List<InsnNode> chain)`.
fn convert_string_builder_chain(cx: &mut Ctx<'_>, mth: MethodId, to_str_insn: InsnId, chain: JList<InsnId>) -> Option<InsnId> {
	let r: JResult<Option<InsnId>> = java_try(|| {
		let chain_size: i32 = chain.len() as i32;
		if chain_size < 2 {
			return Ok(None);
		}
		let mut args: JList<ArgId> = JList::with_capacity(chain_size as usize);
		let first_insn: InsnId = chain[0];
		if InsnNode::get_type(cx, first_insn) != InsnType::CONSTRUCTOR {
			return Ok(None);
		}
		// Java `(ConstructorInsn) firstInsn`: CONSTRUCTOR insns are always ConstructorInsn.
		let constr_insn: InsnId = first_insn;
		if InsnNode::get_args_count(cx, constr_insn) == 1 {
			let constr_call_mth = ConstructorInsn::get_call_mth(cx, constr_insn);
			let arg_type: ArgType = MethodInfo::get_arguments_types(cx.root, constr_call_mth)[0].clone();
			if !arg_type.is_object() {
				return Ok(None);
			}
			args.add(InsnNode::get_arg(cx, constr_insn, 0));
		}
		let mut i: i32 = 1;
		while i < chain_size {
			let chain_insn: InsnId = chain[i as usize];
			let arg: Option<ArgId> = get_arg_from_append(cx, chain_insn);
			match arg {
				None => return Ok(None),
				Some(arg) => args.add(arg),
			}
			i = i.wrapping_add(1);
		}

		let mut string_arg_found = false;
		for arg in args.iter().copied() {
			if InsnArg::get_type(cx, arg).expect("NPE: arg.getType()") == *arg_type::STRING {
				string_arg_found = true;
				break;
			}
		}
		if !string_arg_found {
			let arg_str: JStr = {
				let cx_ref: &Ctx<'_> = &*cx;
				utils::list_to_string_iterable_function(args.iter(), |a| InsnArg::to_short_string(cx_ref, *a))
			};
			let mut msg = JStrBuilder::new();
			msg.append_str("TODO: convert one arg to string using `String.valueOf()`, args: ");
			msg.append(&arg_str);
			cx.root.arenas.methods[mth].notification_attr_node.add_debug_comment(msg.build());
			return Ok(None);
		}

		// all check passed
		let dup_args: JList<ArgId> = utils::collection_map(&args, |a| InsnArg::duplicate(cx, *a));
		let simplified_args: JList<ArgId> = concat_const_args(cx, dup_args);
		let concat_insn: InsnId = InsnNode::new_insn_type_list(cx, InsnType::STR_CONCAT, simplified_args);
		cx.body_mut().insns[concat_insn].add_a_flag(AFlag::SYNTHETIC);
		if InsnNode::get_result(cx, to_str_insn).is_none() && !cx.body().insns[to_str_insn].contains_a_flag(AFlag::WRAPPED) {
			// string concat without assign to variable will cause compilation error
			let res = MethodNode::make_synthetic_reg_arg_arg_type(cx, mth, arg_type::STRING.clone());
			InsnNode::set_result(cx, concat_insn, Some(res));
		} else {
			let res = InsnNode::get_result(cx, to_str_insn);
			InsnNode::set_result(cx, concat_insn, res);
		}
		InsnNode::copy_attributes_from_insn_node(cx, concat_insn, to_str_insn);
		remove_string_builder_insns(cx, mth, to_str_insn, &chain);
		Ok(Some(concat_insn))
	});
	match r {
		Ok(v) => return v,
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			// Java `mth.addWarnComment(String, Throwable)` (inherited from NotificationAttrNode).
			// MethodNode has no forwarder; same shape as ClassNode's: the base reads `root` while
			// writing the node, so it is moved out of the slot for the call and put back.
			let mut base = std::mem::take(&mut cx.root.arenas.methods[mth].notification_attr_node);
			base.add_warn_comment_string_throwable(&*cx.root, JStr::from("String concatenation convert failed"), e);
			cx.root.arenas.methods[mth].notification_attr_node = base;
		}
		// not an Exception (an Error): the try body throws no checked exception, so this unwinds
		Err(e) => return e.rethrow().unwrap_or_else(|e| throw(e)),
	}
	None
}

/// Java `private static boolean isConstConcatNeeded(List<InsnArg> args)`.
fn is_const_concat_needed(cx: &Ctx<'_>, args: &[ArgId]) -> bool {
	let mut prev_const = false;
	for arg in args.iter().copied() {
		let cur_const = InsnArg::is_const(cx, arg);
		if cur_const && prev_const {
			// found 2 consecutive constants
			return true;
		}
		prev_const = cur_const;
	}
	false
}

/// Java `private static List<InsnArg> concatConstArgs(List<InsnArg> args)`.
/// Returns the caller's list itself when no concat is needed (Java returns `args`).
fn concat_const_args(cx: &mut Ctx<'_>, args: JList<ArgId>) -> JList<ArgId> {
	if !is_const_concat_needed(cx, &args) {
		return args;
	}
	let size: i32 = args.len() as i32;
	let mut new_args: JList<ArgId> = JList::with_capacity(size as usize);
	let mut concat_list: JList<JStr> = JList::with_capacity(size as usize);
	let mut i: i32 = 0;
	while i < size {
		let arg: ArgId = args[i as usize];
		let const_str: Option<JStr> = get_const_string(cx, arg);
		if let Some(const_str) = const_str {
			concat_list.add(const_str);
		} else {
			if !concat_list.is_empty() {
				let concat_arg = get_concat_arg(cx, &concat_list, &args, i);
				new_args.add(concat_arg);
				concat_list.clear();
			}
			new_args.add(arg);
		}
		i = i.wrapping_add(1);
	}
	if !concat_list.is_empty() {
		let concat_arg = get_concat_arg(cx, &concat_list, &args, size);
		new_args.add(concat_arg);
	}
	new_args
}

/// Java `private static InsnArg getConcatArg(List<String> concatList, List<InsnArg> args, int idx)`.
fn get_concat_arg(cx: &mut Ctx<'_>, concat_list: &[JStr], args: &[ArgId], idx: i32) -> ArgId {
	if concat_list.len() == 1 {
		return args[idx.wrapping_sub(1) as usize];
	}
	let str: JStr = utils::concat_strings(concat_list);
	let const_str = ConstStringNode::new(cx, Some(str));
	insn_arg::wrap_arg(cx, const_str)
}

/// Java `@Nullable private static String getConstString(InsnArg arg)`.
fn get_const_string(cx: &Ctx<'_>, arg: ArgId) -> Option<JStr> {
	if InsnArg::is_literal(cx, arg) {
		return type_gen::literal_to_raw_string(cx, arg);
	}
	if InsnArg::is_insn_wrap(cx, arg) {
		let wrap_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, arg);
		if matches!(cx.body().insns[wrap_insn].kind, InsnNodeKind::ConstStringNode(..)) {
			return ConstStringNode::get_string(cx, wrap_insn);
		}
	}
	None
}

/// Remove and unbind all instructions with StringBuilder
///
/// Java `private static void removeStringBuilderInsns(MethodNode mth, InvokeNode toStrInsn, List<InsnNode> chain)`.
fn remove_string_builder_insns(cx: &mut Ctx<'_>, mth: MethodId, to_str_insn: InsnId, chain: &[InsnId]) {
	insn_remover::unbind_all_args(cx, Some(mth), to_str_insn);
	for insn_node in chain.iter().copied() {
		insn_remover::unbind_all_args(cx, Some(mth), insn_node);
	}
	let mut insn_remover = InsnRemover::new_method_node(mth);
	for insn_node in chain.iter().copied() {
		if insn_node != to_str_insn {
			insn_remover.add_and_unbind(cx, insn_node);
		}
	}
	insn_remover.perform(cx);
}

/// Java `private static List<InsnNode> flattenInsnChainUntil(InsnNode insn, InsnType insnType)`.
fn flatten_insn_chain_until(cx: &Ctx<'_>, insn: InsnId, insn_type: InsnType) -> JList<InsnId> {
	let mut chain: JList<InsnId> = JList::new();
	let mut arg: ArgId = InsnNode::get_arg(cx, insn, 0);
	while InsnArg::is_insn_wrap(cx, arg) {
		let wrap_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, arg);
		chain.add(wrap_insn);
		if InsnNode::get_type(cx, wrap_insn) == insn_type || InsnNode::get_args_count(cx, wrap_insn) == 0 {
			break;
		}
		arg = InsnNode::get_arg(cx, wrap_insn, 0);
	}
	// Collections.reverse(chain): swaps via set (no structural modification).
	let size = chain.len();
	let mut i = 0usize;
	while i < size / 2 {
		let j = size - 1 - i;
		let a = chain[i];
		let b = chain[j];
		chain.set(i, b);
		chain.set(j, a);
		i += 1;
	}
	chain
}

/// Java `private static InsnArg getArgFromAppend(InsnNode chainInsn)`.
fn get_arg_from_append(cx: &Ctx<'_>, chain_insn: InsnId) -> Option<ArgId> {
	if InsnNode::get_type(cx, chain_insn) == InsnType::INVOKE && InsnNode::get_args_count(cx, chain_insn) == 2 {
		let call_mth: MethodInfoId = InvokeNode::get_call_mth(cx, chain_insn);
		let decl_class = MethodInfo::get_decl_class(cx.root, call_mth);
		if ClassInfo::get_full_name(cx.root, decl_class) == JStr::from(consts::CLASS_STRING_BUILDER)
			&& MethodInfo::get_name(cx.root, call_mth) == JStr::from("append")
		{
			return Some(InsnNode::get_arg(cx, chain_insn, 1));
		}
	}
	None
}

/// Java `private static InsnNode simplifyArith(ArithNode arith)`.
fn simplify_arith(cx: &mut Ctx<'_>, arith: InsnId) -> Option<InsnId> {
	if InsnNode::get_args_count(cx, arith) != 2 {
		return None;
	}
	let mut lit_arg: Option<ArgId> = None;
	let second_arg: ArgId = InsnNode::get_arg(cx, arith, 1);
	if InsnArg::is_insn_wrap(cx, second_arg) {
		let wr: InsnId = InsnWrapArg::get_wrap_insn(cx, second_arg);
		if InsnNode::get_type(cx, wr) == InsnType::CONST {
			let arg: ArgId = InsnNode::get_arg(cx, wr, 0);
			if InsnArg::is_literal(cx, arg) {
				lit_arg = Some(arg);
			}
		}
	} else if InsnArg::is_literal(cx, second_arg) {
		lit_arg = Some(second_arg);
	}
	let lit_arg: ArgId = match lit_arg {
		Some(lit_arg) => lit_arg,
		None => return None,
	};
	match ArithNode::get_op(cx, arith) {
		ArithOp::ADD => {
			// fix 'c + (-1)' to 'c - (1)'
			if LiteralArg::is_negative(cx, lit_arg) {
				let neg_lit_arg: Option<ArgId> = LiteralArg::negate(cx, lit_arg);
				if let Some(neg_lit_arg) = neg_lit_arg {
					let arith_result = InsnNode::get_result(cx, arith);
					let res_arg: Option<ArgId> = insn_node::duplicate_arg(cx, arith_result);
					let arg0 = InsnNode::get_arg(cx, arith, 0);
					let dup_arg0 = InsnArg::duplicate(cx, arg0);
					let new_insn: InsnId = ArithNode::new(cx, ArithOp::SUB, res_arg, dup_arg0, neg_lit_arg);
					InsnNode::copy_attributes_from_insn_node(cx, new_insn, arith);
					let offset = InsnNode::get_offset(cx, arith);
					InsnNode::set_offset(cx, new_insn, offset);
					return Some(new_insn);
				}
			}
		}

		ArithOp::XOR => {
			// simplify xor on boolean
			let first_arg: ArgId = InsnNode::get_arg(cx, arith, 0);
			let lit: i64 = LiteralArg::get_literal(cx, lit_arg);
			if InsnArg::get_type(cx, first_arg).is_some_and(|t| t.same(&arg_type::BOOLEAN)) && (lit == 0 || lit == 1) {
				let new_insn: InsnId =
					InsnNode::new_insn_type_int(cx, if lit == 0 { InsnType::MOVE } else { InsnType::NOT }, 1);
				let arith_result = InsnNode::get_result(cx, arith);
				let dup_result = insn_node::duplicate_arg(cx, arith_result);
				InsnNode::set_result(cx, new_insn, dup_result);
				let dup_first = InsnArg::duplicate(cx, first_arg);
				InsnNode::add_arg(cx, new_insn, dup_first);
				InsnNode::copy_attributes_from_insn_node(cx, new_insn, arith);
				let offset = InsnNode::get_offset(cx, arith);
				InsnNode::set_offset(cx, new_insn, offset);
				return Some(new_insn);
			}
		}

		_ => {}
	}
	None
}

/// Convert field arith operation to arith instruction
/// (IPUT (ARITH (IGET, lit)) -> ARITH ((IGET)) <op>= lit))
///
/// Java `private static ArithNode convertFieldArith(MethodNode mth, InsnNode insn)`.
fn convert_field_arith(cx: &mut Ctx<'_>, mth: MethodId, insn: InsnId) -> Option<InsnId> {
	let arg: ArgId = InsnNode::get_arg(cx, insn, 0);
	if !InsnArg::is_insn_wrap(cx, arg) {
		return None;
	}
	let wrap: InsnId = InsnWrapArg::get_wrap_insn(cx, arg);
	let wrap_type: InsnType = InsnNode::get_type(cx, wrap);
	if wrap_type != InsnType::ARITH && wrap_type != InsnType::STR_CONCAT
		|| !InsnArg::is_insn_wrap(cx, InsnNode::get_arg(cx, wrap, 0))
	{
		return None;
	}
	let get_wrap: ArgId = InsnNode::get_arg(cx, wrap, 0);
	let get: InsnId = InsnWrapArg::get_wrap_insn(cx, get_wrap);
	let get_type: InsnType = InsnNode::get_type(cx, get);
	if get_type != InsnType::IGET && get_type != InsnType::SGET {
		return None;
	}
	let field = match IndexInsnNode::get_index(cx, insn) {
		InsnIndex::Field(f) => *f,
		_ => panic!("ClassCastException: ArgType cannot be cast to FieldInfo"),
	};
	let inner_field = match IndexInsnNode::get_index(cx, get) {
		InsnIndex::Field(f) => *f,
		_ => panic!("ClassCastException: ArgType cannot be cast to FieldInfo"),
	};
	if !FieldInfo::java_equals(cx.root, field, inner_field) {
		return None;
	}
	let r: JResult<Option<InsnId>> = java_try(|| {
		if get_type == InsnType::IGET && InsnNode::get_type(cx, insn) == InsnType::IPUT {
			let reg: ArgId = InsnNode::get_arg(cx, get, 0);
			let put_reg: ArgId = InsnNode::get_arg(cx, insn, 1);
			if !InsnArg::java_equals(cx, reg, put_reg) {
				return Ok(None);
			}
		}
		let f_arg: ArgId = InsnArg::duplicate(cx, get_wrap);
		insn_remover::unbind_insn(cx, Some(mth), get);
		if InsnNode::get_type(cx, insn) == InsnType::IPUT {
			let put_arg = InsnNode::get_arg(cx, insn, 1);
			insn_remover::unbind_arg_usage(cx, Some(mth), put_arg);
		}
		if wrap_type == InsnType::ARITH {
			// Java `(ArithNode) wrap`: ARITH insns are always ArithNode.
			let ar: InsnId = wrap;
			let op = ArithNode::get_op(cx, ar);
			let ar_arg1 = InsnNode::get_arg(cx, ar, 1);
			let dup_arg1 = InsnArg::duplicate(cx, ar_arg1);
			let new_insn: InsnId = ArithNode::one_arg_op(cx, op, f_arg, dup_arg1);
			InsnNode::copy_attributes_from_insn_node(cx, new_insn, insn);
			let offset = InsnNode::get_offset(cx, insn);
			InsnNode::set_offset(cx, new_insn, offset);
			return Ok(Some(new_insn));
		}
		let args_count: i32 = InsnNode::get_args_count(cx, wrap);
		let concat: InsnId = InsnNode::new_insn_type_int(cx, InsnType::STR_CONCAT, args_count.wrapping_sub(1));
		let mut i: i32 = 1;
		while i < args_count {
			let wrap_arg = InsnNode::get_arg(cx, wrap, i);
			let dup = InsnArg::duplicate(cx, wrap_arg);
			InsnNode::add_arg(cx, concat, dup);
			i = i.wrapping_add(1);
		}
		let concat_arg: ArgId = insn_arg::wrap_arg(cx, concat);
		InsnArg::set_type(cx, concat_arg, Some(arg_type::STRING.clone()));
		let new_insn: InsnId = ArithNode::one_arg_op(cx, ArithOp::ADD, f_arg, concat_arg);
		InsnNode::copy_attributes_from_insn_node(cx, new_insn, wrap);
		let offset = InsnNode::get_offset(cx, wrap);
		InsnNode::set_offset(cx, new_insn, offset);
		Ok(Some(new_insn))
	});
	match r {
		Ok(v) => return v,
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			// slf4j appends the exception's stack trace after the message.
			tracing::debug!(
				"Can't convert field arith insn: {}, mth: {}\n{}",
				InsnNode::to_jstring(cx, insn),
				MethodNode::to_jstring(cx.root, mth),
				utils::get_stack_trace_throwable(&e)
			);
		}
		// not an Exception (an Error): the try body throws no checked exception, so this unwinds
		Err(e) => return e.rethrow().unwrap_or_else(|e| throw(e)),
	}
	None
}
