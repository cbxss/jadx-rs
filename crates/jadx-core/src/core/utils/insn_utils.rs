// Ported from jadx-core/src/main/java/jadx/core/utils/InsnUtils.java

//! Java `public class InsnUtils` (static helpers → free functions).
//!
//! Calling convention: every helper that reads instructions/args touches a method body, so it
//! takes `cx`. Java's `RootNode root` parameter (`getConstValueByArg` / `getConstValueByInsn`) is
//! always `mth.root()` at the call sites, i.e. `cx.root`; it can't be passed next to `cx` (borrow),
//! so it is dropped and `cx.root` is used. Java's `MethodNode mth` parameters stay explicit
//! `mth: MethodId` (body read via `MethodNode::get_basic_blocks(cx, mth)`, as other ported files do).
//! Precondition for the `mth`-taking helpers: `cx.mth == Some(mth)` (instruction/arg data is read
//! through `cx.body()`); checked with `debug_assert_eq!`.
//!
//! `Object` constant values ("LiteralArg, String, ArgType or null") are the
//! `encoded_value_utils::ConstValue` enum shared with `EncodedValueUtils.convertToConstValue`.

use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::instructions::args::insn_arg::{self, InsnArg};
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::const_class_node::ConstClassNode;
use crate::core::dex::instructions::const_string_node::ConstStringNode;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::utils::block_utils;
use crate::core::utils::encoded_value_utils;
// Re-exported: callers name the getConstValueBy* return type as `insn_utils::ConstValue`.
pub use crate::core::utils::encoded_value_utils::ConstValue;
use crate::core::utils::insn_remover;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, InsnId, MethodId};
use crate::java::{JStr, JStrBuilder};

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(InsnUtils.class);
// → `tracing::warn!` at the use site.

// JAVA: private InsnUtils() {} — no instances; static methods are free functions.

/// Java `public static String formatOffset(int offset)`.
pub fn format_offset(offset: i32) -> JStr {
	if offset < 0 {
		return JStr::from("?");
	}
	// Java `String.format("0x%04x", offset)`; offset is non-negative here.
	JStr::from(format!("0x{:04x}", offset))
}

/// Java `public static String insnTypeToString(InsnType type)`: `type + "  "`.
pub fn insn_type_to_string(type_: InsnType) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append(&type_.to_jstring());
	sb.append_str("  ");
	sb.build()
}

/// Java `public static String indexToString(Object index)`.
///
/// The only callers (`IndexInsnNode.toString`) pass `IndexInsnNode.index`, which is the
/// `InsnIndex` enum (an `ArgType` or a `FieldInfo`) and never null.
pub fn index_to_string(cx: &Ctx<'_>, index: &InsnIndex) -> JStr {
	// JAVA: `index == null` → return "" — unreachable: OWNERSHIP.tsv IndexInsnNode.index non-null
	// (InsnIndex has no null case).
	// JAVA: `index instanceof String` → "\"" + index + '"' — unreachable: InsnIndex holds only
	// ArgType / FieldInfo, never a String.
	index.to_jstring(cx)
}

/// Search constant assigned to provided arg.
///
/// Java `public static Object getConstValueByArg(RootNode root, InsnArg arg)`;
/// returns LiteralArg, String, ArgType or null.
pub fn get_const_value_by_arg(cx: &mut Ctx<'_>, arg: ArgId) -> Option<ConstValue> {
	if InsnArg::is_literal(cx, arg) {
		return Some(ConstValue::Literal(arg));
	}
	if InsnArg::is_register(cx, arg) {
		let reg = arg;
		let par_insn = RegisterArg::get_assign_insn(cx, reg);
		let Some(par_insn) = par_insn else {
			return None;
		};
		if InsnNode::get_type(cx, par_insn) == InsnType::MOVE {
			let a0 = InsnNode::get_arg(cx, par_insn, 0);
			return get_const_value_by_arg(cx, a0);
		}
		return get_const_value_by_insn(cx, par_insn);
	}
	if InsnArg::is_insn_wrap(cx, arg) {
		let insn = InsnWrapArg::get_wrap_insn(cx, arg);
		return get_const_value_by_insn(cx, insn);
	}
	None
}

/// Return constant value from insn or null if not constant.
///
/// Java `@Nullable public static Object getConstValueByInsn(RootNode root, InsnNode insn)`;
/// returns LiteralArg, String, ArgType or null.
pub fn get_const_value_by_insn(cx: &mut Ctx<'_>, insn: InsnId) -> Option<ConstValue> {
	match InsnNode::get_type(cx, insn) {
		InsnType::CONST => Some(ConstValue::Literal(InsnNode::get_arg(cx, insn, 0))),
		InsnType::CONST_STR => Some(ConstValue::Str(ConstStringNode::get_string(cx, insn))),
		InsnType::CONST_CLASS => Some(ConstValue::Type(ConstClassNode::get_cls_type(cx, insn))),
		InsnType::SGET => {
			let f = match IndexInsnNode::get_index(cx, insn) {
				InsnIndex::Field(f) => *f,
				_ => panic!("ClassCastException: IndexInsnNode index is not a FieldInfo"),
			};
			let field_node = cx.root.resolve_field(f);
			let Some(field_node) = field_node else {
				tracing::warn!("Field {} not found", FieldInfo::to_jstring(&*cx.root, f));
				return None;
			};
			let const_val = cx.root.arenas.fields[field_node].get::<EncodedValue>(&jadx_attr_type::CONSTANT_VALUE);
			if let Some(const_val) = const_val {
				let guard = const_val.get();
				return encoded_value_utils::convert_to_const_value(cx, Some(&*guard));
			}
			None
		}
		_ => None,
	}
}

/// Java `@Nullable public static InsnNode searchSingleReturnInsn(MethodNode mth, Predicate<InsnNode> test)`.
pub fn search_single_return_insn(
	cx: &Ctx<'_>,
	mth: MethodId,
	test: &mut dyn FnMut(&Ctx<'_>, InsnId) -> bool,
) -> Option<InsnId> {
	debug_assert_eq!(cx.mth, Some(mth));
	if !MethodNode::is_no_code(cx.root, mth) && MethodNode::get_pre_exit_blocks(cx, mth).len() == 1 {
		return search_insn(cx, mth, InsnType::RETURN, test);
	}
	None
}

/// Search instruction of specific type and condition in method.
/// This method support inlined instructions.
///
/// Java `@Nullable public static InsnNode searchInsn(MethodNode mth, InsnType insnType, Predicate<InsnNode> test)`.
pub fn search_insn(
	cx: &Ctx<'_>,
	mth: MethodId,
	insn_type: InsnType,
	test: &mut dyn FnMut(&Ctx<'_>, InsnId) -> bool,
) -> Option<InsnId> {
	debug_assert_eq!(cx.mth, Some(mth));
	if MethodNode::is_no_code(cx.root, mth) {
		return None;
	}
	let blocks: &[BlockId] = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()");
	for &block in blocks {
		for &insn in BlockNode::get_instructions(cx, block) {
			let found_insn = recursive_insn_check(cx, insn, insn_type, test);
			if found_insn.is_some() {
				return found_insn;
			}
		}
	}
	None
}

/// Java `public static void replaceInsns(MethodNode mth, Function<InsnNode, InsnNode> replaceFunction)`.
/// `replaceFunction` returning Java null → `None`.
pub fn replace_insns(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	replace_function: &mut dyn FnMut(&mut Ctx<'_>, InsnId) -> Option<InsnId>,
) {
	debug_assert_eq!(cx.mth, Some(mth));
	// JAVA: for-each over mth.getBasicBlocks() (a structural change would throw
	// ConcurrentModificationException). Snapshot is equivalent because nothing in the loop changes
	// the block list: BlockUtils.replaceInsn only replaces an instruction inside a block, and this
	// relies on every replaceFunction caller (EnumVisitor) not touching mth.getBasicBlocks().
	let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
	for block in blocks {
		// JAVA: `List<InsnNode> insns = block.getInstructions();` live view, re-read every step.
		let insns_count = BlockNode::get_instructions(cx, block).len() as i32;
		for i in 0..insns_count {
			let insn = BlockNode::get_instructions(cx, block)[i as usize];
			replace_insns_in_insn(cx, mth, insn, replace_function);
			let replace = replace_function(cx, insn);
			if let Some(replace) = replace {
				block_utils::replace_insn_method_node_block_node_int_insn_node(cx, mth, block, i, replace);
			}
		}
	}
}

/// Java `public static void replaceInsnsInInsn(MethodNode mth, InsnNode insn, Function<InsnNode, InsnNode> replaceFunction)`.
pub fn replace_insns_in_insn(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	insn: InsnId,
	replace_function: &mut dyn FnMut(&mut Ctx<'_>, InsnId) -> Option<InsnId>,
) {
	debug_assert_eq!(cx.mth, Some(mth));
	let args_count = InsnNode::get_args_count(cx, insn);
	for i in 0..args_count {
		let arg = InsnNode::get_arg(cx, insn, i);
		if InsnArg::is_insn_wrap(cx, arg) {
			let wrap_insn = InsnWrapArg::get_wrap_insn(cx, arg);
			replace_insns_in_insn(cx, mth, wrap_insn, replace_function);
			let replace = replace_function(cx, wrap_insn);
			if let Some(replace) = replace {
				insn_remover::unbind_arg_usage(cx, Some(mth), arg);
				let new_arg = insn_arg::wrap_insn_into_arg(cx, replace);
				InsnNode::set_arg(cx, insn, i, new_arg);
			}
		}
	}
}

/// Java `@Nullable public static RegisterArg getRegFromInsn(List<RegisterArg> regs, InsnType insnType)`.
pub fn get_reg_from_insn(cx: &Ctx<'_>, regs: &[ArgId], insn_type: InsnType) -> Option<ArgId> {
	for &reg in regs {
		let parent_insn = InsnArg::get_parent_insn(cx, reg);
		if let Some(parent_insn) = parent_insn {
			if InsnNode::get_type(cx, parent_insn) == insn_type {
				return Some(reg);
			}
		}
	}
	None
}

/// Java `private static InsnNode recursiveInsnCheck(InsnNode insn, InsnType insnType, Predicate<InsnNode> test)`.
fn recursive_insn_check(
	cx: &Ctx<'_>,
	insn: InsnId,
	insn_type: InsnType,
	test: &mut dyn FnMut(&Ctx<'_>, InsnId) -> bool,
) -> Option<InsnId> {
	if InsnNode::get_type(cx, insn) == insn_type && test(cx, insn) {
		return Some(insn);
	}
	for &arg in InsnNode::get_arguments(cx, insn) {
		if InsnArg::is_insn_wrap(cx, arg) {
			let wrap_insn = InsnWrapArg::get_wrap_insn(cx, arg);
			let found_insn = recursive_insn_check(cx, wrap_insn, insn_type, test);
			if found_insn.is_some() {
				return found_insn;
			}
		}
	}
	None
}

/// Java `@Nullable public static InsnArg getSingleArg(InsnNode insn)`.
/// Callers pass a possibly-null insn (`BlockUtils.getLastInsn(..)` in EnumVisitor).
pub fn get_single_arg(cx: &Ctx<'_>, insn: Option<InsnId>) -> Option<ArgId> {
	if let Some(insn) = insn {
		if InsnNode::get_args_count(cx, insn) == 1 {
			return Some(InsnNode::get_arg(cx, insn, 0));
		}
	}
	None
}

/// Java `@Nullable public static InsnNode checkInsnType(@Nullable InsnNode insn, InsnType insnType)`.
pub fn check_insn_type(cx: &Ctx<'_>, insn: Option<InsnId>, insn_type: InsnType) -> Option<InsnId> {
	if let Some(insn) = insn {
		if InsnNode::get_type(cx, insn) == insn_type {
			return Some(insn);
		}
	}
	None
}

/// Java `public static boolean isInsnType(@Nullable InsnNode insn, InsnType insnType)`.
pub fn is_insn_type(cx: &Ctx<'_>, insn: Option<InsnId>, insn_type: InsnType) -> bool {
	insn.is_some_and(|insn| InsnNode::get_type(cx, insn) == insn_type)
}

/// Java `@Nullable public static InsnNode getWrappedInsn(InsnArg arg)`.
/// Callers pass a possibly-null arg (`getSingleArg(..)` result).
pub fn get_wrapped_insn(cx: &Ctx<'_>, arg: Option<ArgId>) -> Option<InsnId> {
	if let Some(arg) = arg {
		if InsnArg::is_insn_wrap(cx, arg) {
			return Some(InsnWrapArg::get_wrap_insn(cx, arg));
		}
	}
	None
}

/// Java `public static boolean isWrapped(InsnArg arg, InsnType insnType)`.
pub fn is_wrapped(cx: &Ctx<'_>, arg: ArgId, insn_type: InsnType) -> bool {
	// JAVA: `arg != null` always true — the only caller (MethodInvokeVisitor) passes a use-list arg.
	if InsnArg::is_insn_wrap(cx, arg) {
		let wrap_insn = InsnWrapArg::get_wrap_insn(cx, arg);
		return InsnNode::get_type(cx, wrap_insn) == insn_type;
	}
	false
}

/// Java `public static boolean dontGenerateIfNotUsed(InsnNode insn)`.
pub fn dont_generate_if_not_used(cx: &mut Ctx<'_>, insn: InsnId) -> bool {
	let res_arg = InsnNode::get_result(cx, insn);
	if let Some(res_arg) = res_arg {
		let ssa_var = RegisterArg::get_s_var(cx, res_arg).expect("NPE: resArg.getSVar()");
		for &arg in SSAVar::get_use_list(cx, ssa_var).iter() {
			let parent_insn = InsnArg::get_parent_insn(cx, arg);
			if let Some(parent_insn) = parent_insn {
				if !cx.body().insns[parent_insn].contains_a_flag(AFlag::DONT_GENERATE) {
					return false;
				}
			}
		}
	}
	cx.body_mut().insns[insn].add_a_flag(AFlag::DONT_GENERATE);
	true
}

/// Java `public static <T extends InsnArg> boolean containsVar(List<T> list, RegisterArg arg)`.
pub fn contains_var_list_register_arg(cx: &Ctx<'_>, list: &[ArgId], arg: ArgId) -> bool {
	// JAVA: `list == null` unreachable — callers pass InsnNode.arguments / a local list (non-null).
	if list.is_empty() {
		return false;
	}
	for &insn_arg in list {
		if insn_arg == arg || RegisterArg::same_reg_and_s_var(cx, arg, insn_arg) {
			return true;
		}
	}
	false
}

/// Java `public static boolean containsVar(InsnNode insn, RegisterArg arg)`.
pub fn contains_var_insn_node_register_arg(cx: &Ctx<'_>, insn: InsnId, arg: ArgId) -> bool {
	// JAVA: `insn == null` → false — unreachable: the only caller passes
	// `InsnWrapArg.getWrapInsn()`, which is non-null.
	let result = InsnNode::get_result(cx, insn);
	if let Some(result) = result {
		if RegisterArg::same_reg_and_s_var(cx, result, arg) {
			return true;
		}
	}
	if InsnNode::get_args_count(cx, insn) == 0 {
		return false;
	}
	for &insn_arg in InsnNode::get_arguments(cx, insn) {
		if contains_var_insn_arg_register_arg(cx, insn_arg, arg) {
			return true;
		}
	}
	false
}

/// Java `public static boolean containsVar(InsnArg insnArg, RegisterArg arg)`.
pub fn contains_var_insn_arg_register_arg(cx: &Ctx<'_>, insn_arg: ArgId, arg: ArgId) -> bool {
	if InsnArg::is_register(cx, insn_arg) {
		return RegisterArg::same_reg_and_s_var(cx, insn_arg, arg);
	}
	if InsnArg::is_insn_wrap(cx, insn_arg) {
		let wrap_insn = InsnWrapArg::get_wrap_insn(cx, insn_arg);
		return contains_var_insn_node_register_arg(cx, wrap_insn, arg);
	}
	false
}

/// Java `public static boolean contains(InsnNode insn, AFlag flag)`.
/// Callers pass a possibly-null insn (`arg.getParentInsn()` in InsnRemover).
pub fn contains(cx: &Ctx<'_>, insn: Option<InsnId>, flag: AFlag) -> bool {
	insn.is_some_and(|insn| cx.body().insns[insn].contains_a_flag(flag))
}
