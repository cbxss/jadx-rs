// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/ReplaceNewArray.java

use std::collections::BTreeMap;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::code_features_attr::{self, CodeFeature};
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::{self, InsnArg};
use crate::core::dex::instructions::args::literal_arg::LiteralArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::filled_new_array_node::FilledNewArrayNode;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::new_array_node::NewArrayNode;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_field_info_ref::FieldInfoRef;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::dex::visitors::mod_visitor;
use crate::core::dex::visitors::shrink::code_shrink_visitor;
use crate::core::utils::insn_list;
use crate::core::utils::insn_remover::InsnRemover;
use crate::core::utils::encoded_value_utils::ConstValue;
use crate::core::utils::insn_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, ClassId, InsnId, MethodId};
use crate::java::util::IdentityMap;
use crate::java::{JResult, JStr};

/// Java annotation on the class:
/// `@JadxVisitor(name = "ReplaceNewArray", desc = "Replace new-array and sequence of array-put to
/// new filled-array instruction", runAfter = CodeShrinkVisitor.class)`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { CodeShrinkVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.shrink.CodeShrinkVisitor"),
	];
	JadxVisitor::new(
		JStr::from("ReplaceNewArray"),
		JStr::from("Replace new-array and sequence of array-put to new filled-array instruction"),
	)
		.with_run_after(RUN_AFTER)
}

/// Java `public class ReplaceNewArray extends AbstractVisitor` (stateless).
pub struct ReplaceNewArray;

crate::java_object!(ReplaceNewArray, "jadx.core.dex.visitors.ReplaceNewArray");

impl ReplaceNewArray {
	pub fn new() -> ReplaceNewArray {
		ReplaceNewArray
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for ReplaceNewArray {
	fn default() -> Self {
		Self::new()
	}
}

impl IDexTreeVisitor for ReplaceNewArray {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("ReplaceNewArray")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		Ok(true)
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if !code_features_attr::contains(&*cx.root, mth, CodeFeature::NEW_ARRAY) {
			return Ok(());
		}
		let mut remover = InsnRemover::new_method_node(mth);
		let mut k: i32 = 0;
		loop {
			let mut changed = false;
			// JAVA: for (BlockNode block : mth.getBasicBlocks()) — the block list is not modified
			// by the loop body (only block instruction lists are), so a snapshot is equivalent.
			let blocks: Vec<BlockId> =
				MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
			for block in blocks {
				// JAVA: List<InsnNode> insnList = block.getInstructions(); the live list is
				// re-read from the block on each step (processInsn inserts into it).
				let size = BlockNode::get_instructions(cx, block).len() as i32;
				let mut i: i32 = 0;
				while i < size {
					changed |= process_insn(cx, mth, block, i, &mut remover);
					i += 1;
				}
				remover.perform_for_block(cx, block);
			}
			if changed {
				code_shrink_visitor::shrink_method(cx, mth);
			} else {
				break;
			}
			let prev_k = k;
			k = k.wrapping_add(1);
			if prev_k > 100 {
				MethodNode::add_warn_comment_string(
					&mut *cx.root,
					mth,
					JStr::from("Reached limit for ReplaceNewArray iterations"),
				);
				break;
			}
		}
		Ok(())
	}
}

/// Java `private static boolean processInsn(MethodNode mth, List<InsnNode> instructions, int i,
/// InsnRemover remover)`. `instructions` is the live instruction list of `block`, re-read by ID.
fn process_insn(cx: &mut Ctx<'_>, mth: MethodId, instructions: BlockId, i: i32, remover: &mut InsnRemover) -> bool {
	let insn: InsnId = BlockNode::get_instructions(cx, instructions)[i as usize];
	if InsnNode::get_type(cx, insn) == InsnType::NEW_ARRAY && !cx.body().insns[insn].contains_a_flag(AFlag::REMOVE) {
		// JAVA: (NewArrayNode) insn — same InsnId; the kind is NEW_ARRAY.
		return process_new_array(cx, mth, insn, instructions, remover);
	}
	false
}

/// Java `private static boolean processNewArray(MethodNode mth, NewArrayNode newArrayInsn,
/// List<InsnNode> instructions, InsnRemover remover)`. `instructions` is the live instruction list
/// of the block, re-read by ID.
fn process_new_array(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	new_array_insn: InsnId,
	instructions: BlockId,
	remover: &mut InsnRemover,
) -> bool {
	let len_arg = InsnNode::get_arg(cx, new_array_insn, 0);
	let array_len_const: Option<ConstValue> = insn_utils::get_const_value_by_arg(cx, len_arg);
	let Some(ConstValue::Literal(array_len_const)) = array_len_const else {
		return false;
	};
	// JAVA: (int) long — narrowing keeps the low 32 bits.
	let len: i32 = LiteralArg::get_literal(cx, array_len_const) as i32;
	if len == 0 {
		return false;
	}
	let arr_type = NewArrayNode::get_array_type(cx, new_array_insn);
	// JAVA: null for a non-array `arrType` (a malformed `new-array`); dimension 0 then
	// short-circuits the `&&`, and the null goes on into FilledNewArrayNode and the zero literals.
	let elem_type: Option<ArgType> = arr_type.get_array_element();
	let allow_missing_keys = arr_type.get_array_dimension() == 1
		&& elem_type
			.as_ref()
			.expect("NullPointerException: Cannot invoke \"jadx.core.dex.instructions.args.ArgType.isPrimitive()\" because \"elemType\" is null")
			.is_primitive();
	let min_len: i32 = if allow_missing_keys { len / 2 } else { len };

	let arr_arg: ArgId = InsnNode::get_result(cx, new_array_insn).expect("NPE: newArrayInsn.getResult()");
	let s_var = RegisterArg::get_s_var(cx, arr_arg).expect("NPE: arrArg.getSVar()");
	// JAVA: the use list is iterated live; nothing below modifies it before the iteration ends.
	let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, s_var).to_vec();
	if (use_list.len() as i32) < min_len {
		return false;
	}
	// quick check if APUT is used
	let mut found_put = false;
	for &register_arg in &use_list {
		let parent_insn = InsnArg::get_parent_insn(cx, register_arg);
		if let Some(parent_insn) = parent_insn {
			if InsnNode::get_type(cx, parent_insn) == InsnType::APUT {
				found_put = true;
				break;
			}
		}
	}
	if !found_put {
		return false;
	}
	// collect put instructions sorted by array index
	// JAVA: SortedMap<Long, InsnNode> arrPuts = new TreeMap<>() — Long natural order = i64 Ord.
	let mut arr_puts: BTreeMap<i64, InsnId> = BTreeMap::new();
	// JAVA: InsnNode firstNotAPutUsage = null; it may be assigned a null parentInsn, which leaves
	// it null and lets a later usage set it.
	let mut first_not_a_put_usage: Option<InsnId> = None;
	for &register_arg in &use_list {
		let parent_insn = InsnArg::get_parent_insn(cx, register_arg);
		let is_arr_put = match parent_insn {
			None => false,
			Some(p) => {
				InsnNode::get_type(cx, p) == InsnType::APUT && {
					let arg0 = InsnNode::get_arg(cx, p, 0);
					RegisterArg::same_reg_and_s_var(cx, arr_arg, arg0)
				}
			}
		};
		if !is_arr_put {
			if first_not_a_put_usage.is_none() {
				first_not_a_put_usage = parent_insn;
			}
			continue;
		}
		let parent_insn = parent_insn.expect("checked above");
		let index_arg = InsnNode::get_arg(cx, parent_insn, 1);
		let const_val: Option<ConstValue> = insn_utils::get_const_value_by_arg(cx, index_arg);
		let Some(ConstValue::Literal(const_val)) = const_val else {
			return false;
		};
		let index: i64 = LiteralArg::get_literal(cx, const_val);
		if index >= len as i64 {
			return false;
		}
		if arr_puts.contains_key(&index) {
			// stop on index rewrite
			break;
		}
		arr_puts.insert(index, parent_insn);
	}
	if (arr_puts.len() as i32) < min_len {
		return false;
	}
	{
		let cxr: &Ctx<'_> = cx;
		if !verify_put_insns(cxr, arr_arg, BlockNode::get_instructions(cxr, instructions), &arr_puts) {
			return false;
		}
	}

	// checks complete, apply
	let filled_arr: InsnId = FilledNewArrayNode::new(cx, elem_type.clone(), len);
	let dup = RegisterArg::duplicate(cx, arr_arg);
	InsnNode::set_result(cx, filled_arr, Some(dup));
	InsnNode::copy_attributes_from_insn_node(cx, filled_arr, new_array_insn);
	InsnNode::inherit_metadata(cx, filled_arr, new_array_insn);
	let offset = InsnNode::get_offset(cx, new_array_insn);
	InsnNode::set_offset(cx, filled_arr, offset);

	let mut prev_index: i64 = -1;
	for (&index, &put) in arr_puts.iter() {
		if index != prev_index {
			// use zero for missing keys
			let mut i: i64 = prev_index.wrapping_add(1);
			while i < index {
				let zero = insn_arg::lit_long_arg_type(cx, 0, elem_type.clone());
				InsnNode::add_arg(cx, filled_arr, zero);
				i = i.wrapping_add(1);
			}
		}
		let put_arg = InsnNode::get_arg(cx, put, 2);
		let value = replace_const_in_arg(cx, mth, put_arg);
		InsnNode::add_arg(cx, filled_arr, value);
		remover.add_and_unbind(cx, put);
		prev_index = index;
	}
	// add missing trailing zeros
	let mut i: i64 = prev_index.wrapping_add(1);
	while i < len as i64 {
		let zero = insn_arg::lit_long_arg_type(cx, 0, elem_type.clone());
		InsnNode::add_arg(cx, filled_arr, zero);
		i = i.wrapping_add(1);
	}
	remover.add_and_unbind(cx, new_array_insn);

	// place new insn at last array put or before first usage
	// JAVA: arrPuts.get(arrPuts.lastKey()): `TreeMap.lastKey()` on an empty map throws
	// NoSuchElementException with no message. The map can be empty: with minLen 0 (`new int[1]`)
	// a found put whose arg0 is not the array (it stores the array as a value) passes the checks.
	let last_put: InsnId = *arr_puts.values().next_back().unwrap_or_else(|| panic!("NoSuchElementException"));
	let mut new_insn_pos: i32 = insn_list::get_index_list_insn_node(BlockNode::get_instructions(cx, instructions), last_put);
	if let Some(first_not_a_put_usage) = first_not_a_put_usage {
		let idx = insn_list::get_index_list_insn_node(BlockNode::get_instructions(cx, instructions), first_not_a_put_usage);
		if idx != -1 {
			// TODO: check that all args already assigned
			new_insn_pos = std::cmp::min(idx, new_insn_pos);
		}
	}
	// JAVA: instructions.add(newInsnPos, filledArr) — a negative index throws
	// IndexOutOfBoundsException; the `as usize` cast of -1 panics in `insert` likewise.
	BlockNode::get_instructions_mut(cx, instructions).insert(new_insn_pos as usize, filled_arr);
	true
}

/// Java `private static boolean verifyPutInsns(RegisterArg arrReg, List<InsnNode> insnList,
/// SortedMap<Long, InsnNode> arrPuts)`.
fn verify_put_insns(cx: &Ctx<'_>, arr_reg: ArgId, insn_list: &[InsnId], arr_puts: &BTreeMap<i64, InsnId>) -> bool {
	let puts: Vec<InsnId> = arr_puts.values().copied().collect();
	let puts_count = puts.len() as i32;
	// expect all puts to be in the same block
	if (insn_list.len() as i32) < puts_count {
		return false;
	}
	// JAVA: Collections.newSetFromMap(new IdentityHashMap<>()) — membership only.
	let mut insn_set: IdentityMap<InsnId, ()> = IdentityMap::default();
	for &insn in insn_list {
		insn_set.insert(insn, ());
	}
	if !puts.iter().all(|p| insn_set.contains_key(p)) {
		return false;
	}
	// array arg shouldn't be used in puts insns
	for &put in &puts {
		let put_arg = InsnNode::get_arg(cx, put, 2);
		if InsnArg::is_use_var(cx, put_arg, arr_reg) {
			return false;
		}
	}
	true
}

/// Java `private static InsnArg replaceConstInArg(MethodNode mth, InsnArg valueArg)`.
fn replace_const_in_arg(cx: &mut Ctx<'_>, mth: MethodId, value_arg: ArgId) -> ArgId {
	if InsnArg::is_literal(cx, value_arg) {
		let parent_class: ClassId = MethodNode::get_parent_class(&*cx.root, mth);
		// JAVA: (LiteralArg) valueArg — same ArgId; isLiteral() checked the kind.
		let f: Option<FieldInfoRef> = ClassNode::get_const_field_by_literal_arg(cx, parent_class, value_arg);
		if let Some(f) = f {
			let field_info = f.get_field_info(&*cx.root);
			let f_get: InsnId = IndexInsnNode::new(cx, InsnType::SGET, InsnIndex::Field(field_info), 0);
			let arg = insn_arg::wrap_arg(cx, f_get);
			mod_visitor::add_field_usage(&mut *cx.root, f, mth);
			return arg;
		}
	}
	InsnArg::duplicate(cx, value_arg)
}
