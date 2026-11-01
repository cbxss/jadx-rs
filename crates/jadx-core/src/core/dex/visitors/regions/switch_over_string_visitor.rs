// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/regions/SwitchOverStringVisitor.java

//! Java `public class SwitchOverStringVisitor extends AbstractVisitor implements IRegionIterativeVisitor`.
//!
//! A switch(string) java code will be compiled to two switches in class code.
//! Sometimes, android's d8/r8 will make some further modification.
//! 1st switch could be changed to ifs to reduce size of dex.
//! 2nd switch could be flattened and removed if there are many cases using a same block.
//!
//! Value class (TYPES.tsv scope `value`, identity equality) with no fields. Java statics are free
//! functions of this module. The nested `SwitchData`, `CaseData` and `SwitchStringType` stay here.
//!
//! `IRegion` / `SwitchRegion` / `IfRegion` are `RegionId` with the subclass named by
//! `AbstractRegionKind` (PORTING.md resolved question 2). `IfNode` / `SwitchInsn` / `InvokeNode`
//! are `InsnId` with the subclass in `InsnNodeKind`. `IContainer` is the `Container` ref-enum.
//! Switch keys (`List<Object>` in `CaseInfo`) are `SwitchKey` (OWNERSHIP.tsv
//! `SwitchRegion.CaseInfo.keys`).

use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::code_features_attr::{self, CodeFeature};
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::literal_arg::LiteralArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::if_node::IfNode;
use crate::core::dex::instructions::if_op::IfOp;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::switch_insn::{SwitchInsn, SwitchKey};
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_condition_region;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::i_field_info_ref::FieldInfoRef;
use crate::core::dex::nodes::i_region;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::regions::abstract_region::{AbstractRegion, AbstractRegionKind};
use crate::core::dex::regions::switch_region::{self, CaseInfo, SwitchRegion};
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::dex::visitors::regions::depth_region_traversal;
use crate::core::dex::visitors::regions::i_region_iterative_visitor::IRegionIterativeVisitor;
use crate::core::utils::block_utils;
use crate::core::utils::insn_remover;
use crate::core::utils::insn_utils::{self, ConstValue};
use crate::core::utils::region_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, ClassId, InsnId, MethodId, RegionId};
use crate::java::exceptions::{java_try, throw, EXCEPTION, STACK_OVERFLOW_ERROR, UNSUPPORTED_OPERATION_EXCEPTION};
use crate::java::hash::JavaHash;
use crate::java::util::{HashMap, JavaEnum, LinkedHashMap};
use crate::java::{JList, JResult, JStr, JStrBuilder, JavaThrowable};

/// Java `@JadxVisitor(name = "SwitchOverStringVisitor", desc = "Restore switch over string",
/// runAfter = IfRegionVisitor.class, runBefore = ReturnVisitor.class)`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { IfRegionVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.regions.IfRegionVisitor"),
	];
	// JAVA: runBefore = { ReturnVisitor.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.regions.ReturnVisitor"),
	];
	JadxVisitor::new(JStr::from("SwitchOverStringVisitor"), JStr::from("Restore switch over string"))
		.with_run_after(RUN_AFTER)
		.with_run_before(RUN_BEFORE)
}

/// Java `private static final Integer DEFAULT_NUM_VALUE = -1;`
const DEFAULT_NUM_VALUE: i32 = -1;

/// Java `public class SwitchOverStringVisitor extends AbstractVisitor implements IRegionIterativeVisitor`.
pub struct SwitchOverStringVisitor;

impl SwitchOverStringVisitor {
	/// Implicit default constructor.
	pub fn new() -> SwitchOverStringVisitor {
		SwitchOverStringVisitor
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`
	/// (OVERLOADS.tsv: `visit_method_node`).
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if !code_features_attr::contains(cx.root, mth, CodeFeature::SWITCH) {
			return Ok(());
		}
		// JAVA: DepthRegionTraversal.traverseIterative(mth, this);
		// The visitor is stateless (unit struct), so a fresh instance is equivalent to `this`
		// and avoids needing `&mut self` under the `&self` visit contract (rule 13e).
		jadx_java::jframe!("jadx.core.dex.visitors.regions.SwitchOverStringVisitor", "visit", "SwitchOverStringVisitor.java", 66; "traverseIterative");
		depth_region_traversal::traverse_iterative(cx, mth, &mut SwitchOverStringVisitor::new());
		Ok(())
	}

	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from("SwitchOverStringVisitor")
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for SwitchOverStringVisitor {
	fn default() -> Self {
		SwitchOverStringVisitor::new()
	}
}

impl crate::java::JavaObject for SwitchOverStringVisitor {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.regions.SwitchOverStringVisitor"
	}
}

impl IDexTreeVisitor for SwitchOverStringVisitor {
	fn get_name(&self) -> JStr {
		SwitchOverStringVisitor::get_name(self)
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// no op implementation
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Java `visit(MethodNode)`: delegates to the inherent override above.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		SwitchOverStringVisitor::visit_method_node(self, cx, mth)
	}
}

impl IRegionIterativeVisitor for SwitchOverStringVisitor {
	/// Java `@Override public boolean visitRegion(MethodNode mth, IRegion region)`.
	fn visit_region(&mut self, cx: &mut Ctx<'_>, mth: MethodId, region: RegionId) -> bool {
		if matches!(
			cx.body().regions[region].kind,
			AbstractRegionKind::SwitchRegion(..) | AbstractRegionKind::IfRegion(..)
		) {
			jadx_java::jframe!("jadx.core.dex.visitors.regions.SwitchOverStringVisitor", "visitRegion", "SwitchOverStringVisitor.java", 72; "restoreSwitchOverString");
			return restore_switch_over_string(cx, mth, region);
		}
		false
	}
}

/// Java `private boolean restoreSwitchOverString(MethodNode mth, IRegion part1Region)`.
fn restore_switch_over_string(cx: &mut Ctx<'_>, mth: MethodId, part1_region: RegionId) -> bool {
	match java_try(|| {
		let first_block: Option<BlockId> =
			region_utils::get_first_block_node_i_container(cx, Container::AbstractRegion(part1_region));
		let str_hash_insn: Option<InsnId> = block_utils::get_last_insn(cx, first_block.map(BlockRef::BlockNode));
		let hashcode_inv: Option<InsnId> = match str_hash_insn {
			None => None,
			Some(str_hash_insn) => {
				let arg0 = InsnNode::get_arg(cx, str_hash_insn, 0);
				get_str_hashcode_invoke_insn(cx, arg0)
			}
		};
		let str_arg: Option<ArgId> = match hashcode_inv {
			None => None,
			Some(hashcode_inv) => InvokeNode::get_instance_arg(cx, hashcode_inv),
		};
		let str_arg: ArgId = match str_arg {
			Some(a) if InsnArg::is_register(cx, a) => a,
			_ => return Ok(false),
		};

		let mut data = SwitchData::new(mth, part1_region);
		data.set_hashcode_invoke_insn(hashcode_inv);
		data.set_str_arg(str_arg);

		let next_container: Option<Container> = region_utils::get_next_container(cx, mth, part1_region);
		let is_part1_switch = matches!(cx.body().regions[part1_region].kind, AbstractRegionKind::SwitchRegion(..));
		let part2_switch: Option<RegionId> = match next_container {
			Some(Container::AbstractRegion(r))
				if matches!(cx.body().regions[r].kind, AbstractRegionKind::SwitchRegion(..)) =>
			{
				Some(r)
			}
			_ => None,
		};
		let is_part2_switch = part2_switch.is_some();
		if is_part2_switch {
			let part2_region: RegionId = part2_switch.expect("isPart2Switch");
			let part2_header = SwitchRegion::get_header(cx, part2_region);
			let part2_sw_insn: Option<InsnId> =
				block_utils::get_last_insn_with_type(cx, BlockRef::BlockNode(part2_header), InsnType::SWITCH);
			let part2_sw_insn: InsnId = match part2_sw_insn {
				Some(i) if InsnArg::is_register(cx, InsnNode::get_arg(cx, i, 0)) => i,
				_ => return Ok(false),
			};
			data.set_type(if is_part1_switch { SwitchStringType::SWITCH_SWITCH } else { SwitchStringType::IF_SWITCH });
			data.set_part2_region(Some(part2_region));
			data.set_num_arg(InsnNode::get_arg(cx, part2_sw_insn, 0));
		} else if is_part1_switch {
			data.set_type(SwitchStringType::SINGLE_SWITCH);
		} else {
			return Ok(false);
		}

		if !collect_part1_region_cases(cx, &mut data) {
			return Ok(false);
		}
		if !prepare_merged_switch_cases(cx, &mut data) || !{
			jadx_java::jframe!("jadx.core.dex.visitors.regions.SwitchOverStringVisitor", "restoreSwitchOverString", "SwitchOverStringVisitor.java", 111; "prepareMergedSwitchCases", "replaceWithMergedSwitch");
			replace_with_merged_switch(cx, &mut data)
		} {
			MethodNode::add_warn_comment_string(
				cx.root,
				mth,
				JStr::from("Failed to restore switch over string. Please report as a decompilation issue"),
			);
			return Ok(false);
		}
		Ok(true)
	}) {
		Ok(v) => v,
		Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&EXCEPTION) => {
			MethodNode::add_warn_comment_string_throwable(
				cx.root,
				mth,
				JStr::from("Failed to restore switch over string. Please report as a decompilation issue"),
				e,
			);
			false
		}
		// Java: not caught by the multi-catch (an Error other than StackOverflowError): propagates.
		Err(e) => throw(e),
	}
}

/// store str and num/caseBlock in switchData
/// validate:
/// - case key is hashcode of strValue
/// - case block is str.equals compare
/// - str compare thenBlock is num assign (SWITCH_SWITCH and IF_SWITCH)
///
/// Java `private static boolean collectPart1RegionCases(SwitchData data)`.
fn collect_part1_region_cases(cx: &mut Ctx<'_>, data: &mut SwitchData) -> bool {
	// a map of hashcode keys and case blocks
	let mut hash_cases: LinkedHashMap<i32, Option<BlockId>> = LinkedHashMap::new();
	if data.get_type() == SwitchStringType::IF_SWITCH {
		let part1_if: RegionId = data.get_part1_region();
		let part2_header: BlockId =
			SwitchRegion::get_header(cx, data.get_part2_region().expect("NPE: Objects.requireNonNull(part2Region)"));
		let mut str_hash_arg: Option<ArgId> = None;
		let if_start_block: BlockId = i_condition_region::get_condition_blocks(cx, part1_if)[0];
		let mut hash_cmp_block: Option<BlockId> = get_only_one_insn_block(cx, Some(if_start_block));
		loop {
			let if_node: Option<InsnId> =
				hash_cmp_block.and_then(|b| block_utils::get_last_insn_with_type(cx, BlockRef::BlockNode(b), InsnType::IF));
			let if_node: InsnId = match if_node {
				Some(n) if IfNode::get_op(cx, n) == IfOp::NE || IfNode::get_op(cx, n) == IfOp::EQ => n,
				_ => return false,
			};
			let is_ne = IfNode::get_op(cx, if_node) == IfOp::NE;
			let then_src = if is_ne { IfNode::get_else_block(cx, if_node) } else { IfNode::get_then_block(cx, if_node) };
			let then_block: Option<BlockId> = get_only_one_insn_block(cx, then_src);
			let else_src = if is_ne { IfNode::get_then_block(cx, if_node) } else { IfNode::get_else_block(cx, if_node) };
			let else_block: Option<BlockId> = get_only_one_insn_block(cx, else_src);
			if then_block.is_none()
				|| else_block.is_none()
				|| !InsnArg::is_register(cx, InsnNode::get_arg(cx, if_node, 0))
				|| !InsnArg::is_literal(cx, InsnNode::get_arg(cx, if_node, 1))
			{
				return false;
			}
			let tmp_str_hash_arg: ArgId = InsnNode::get_arg(cx, if_node, 0);
			let literal_arg: ArgId = InsnNode::get_arg(cx, if_node, 1);
			match str_hash_arg {
				None => str_hash_arg = Some(tmp_str_hash_arg),
				Some(s) => {
					if !RegisterArg::same_code_var(cx, s, tmp_str_hash_arg) {
						return false;
					}
				}
			}
			hash_cases.insert(LiteralArg::get_literal(cx, literal_arg) as i32, then_block);
			hash_cmp_block = else_block;
			let hash_cmp: BlockId = hash_cmp_block.expect("elseBlock checked non-null");
			// end of part1If: no further hash compare, next block is part2switch
			let last = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(hash_cmp)));
			let fallback_num: Option<i32> = extract_const_number(cx, data, last);
			let next_block: Option<BlockId> = block_utils::get_next_block(cx, hash_cmp);
			if else_block == Some(part2_header) || (fallback_num == Some(DEFAULT_NUM_VALUE) && next_block == Some(part2_header)) {
				break;
			}
		}
	} else {
		let part1_switch: RegionId = data.get_part1_region();
		let header = SwitchRegion::get_header(cx, part1_switch);
		let sw_insn: Option<InsnId> =
			block_utils::get_last_insn_with_type(cx, BlockRef::BlockNode(header), InsnType::SWITCH);
		let sw_insn: InsnId = sw_insn.expect("NPE: Objects.requireNonNull(swInsn)");
		let keys: Vec<i32> = SwitchInsn::get_keys(cx, sw_insn).to_vec();
		for i in 0..keys.len() {
			let target: BlockId =
				SwitchInsn::get_target_blocks(cx, sw_insn).expect("NPE: SwitchInsn.getTargetBlocks() is null")[i];
			let case_block: Option<BlockId> = get_only_one_insn_block(cx, Some(target));
			if case_block.is_none() {
				return false;
			}
			hash_cases.insert(keys[i], case_block);
		}
	}

	// save to switchData
	data.set_cases(Some(Vec::with_capacity(hash_cases.len())));
	let entries: Vec<(i32, Option<BlockId>)> = hash_cases.iter().map(|(k, v)| (*k, *v)).collect();
	for (hashcode, case_block) in entries {
		let mut if_str_equals_insn: Option<InsnId> =
			case_block.and_then(|b| block_utils::get_last_insn_with_type(cx, BlockRef::BlockNode(b), InsnType::IF));
		if !is_if_string_equals_insn(cx, if_str_equals_insn) {
			return false;
		}
		loop {
			let if_insn: InsnId = if_str_equals_insn.expect("isIfStringEqualsInsn checked non-null");
			let str_equals_insn: Option<InsnId> = insn_utils::get_wrapped_insn(cx, Some(InsnNode::get_arg(cx, if_insn, 0)));
			let str_equals_insn: InsnId = str_equals_insn.expect("NPE: Objects.requireNonNull(strEqualsInsn)");
			let str_arg: ArgId = InsnNode::get_arg(cx, str_equals_insn, 0);
			let val_arg: ArgId = InsnNode::get_arg(cx, str_equals_insn, 1);
			// Java `data.getMth().root()` is the same RootNode as `cx.root`.
			let str_value: Option<ConstValue> = insn_utils::get_const_value_by_arg(cx, val_arg);
			let data_str_arg: ArgId = data.get_str_arg().expect("NPE: SwitchData.strArg");
			let str_value: JStr = match str_value {
				Some(ConstValue::Str(s)) if RegisterArg::java_equals(cx, data_str_arg, str_arg) && s.java_hash() == hashcode => s,
				_ => return false,
			};
			let is_cmp_ne = (IfNode::get_op(cx, if_insn) == IfOp::EQ) != InsnArg::is_true(cx, InsnNode::get_arg(cx, if_insn, 1));
			let then_block: Option<BlockId> =
				if is_cmp_ne { IfNode::get_else_block(cx, if_insn) } else { IfNode::get_then_block(cx, if_insn) };
			let else_block: Option<BlockId> =
				if is_cmp_ne { IfNode::get_then_block(cx, if_insn) } else { IfNode::get_else_block(cx, if_insn) };
			let mut num_value: Option<i32> = None;
			if data.get_type() == SwitchStringType::SWITCH_SWITCH || data.get_type() == SwitchStringType::IF_SWITCH {
				let only_then = get_only_one_insn_block(cx, then_block);
				let num_insn: Option<InsnId> = block_utils::get_last_insn(cx, only_then.map(BlockRef::BlockNode));
				let num_arg: ArgId = data.get_num_arg().expect("NPE: Objects.requireNonNull(numArg)");
				if then_block.is_some()
					&& (num_insn.is_none() || InsnNode::get_type(cx, num_insn.expect("checked")) == InsnType::SWITCH)
				{
					// num is assigned before 1st region. find nearest assign
					let mut i_dom: Option<BlockId> = BlockNode::get_i_dom(cx, then_block.expect("checked"));
					while let Some(dom) = i_dom {
						if num_value.is_some() {
							break;
						}
						let insns: Vec<InsnId> = BlockNode::get_instructions(cx, dom).to_vec();
						for insn in insns {
							num_value = extract_const_number(cx, data, Some(insn));
						}
						i_dom = BlockNode::get_i_dom(cx, dom);
					}
					if num_value.is_none() {
						return false;
					}
				} else if num_insn.is_some()
					&& RegisterArg::same_code_var(
						cx,
						num_arg,
						InsnNode::get_result(cx, num_insn.expect("checked")).expect("NPE: numInsn.getResult() is null"),
					) {
					num_value = extract_const_number(cx, data, num_insn);
				} else {
					return false;
				}
			}
			// store str and num assign in switchData
			data.get_cases_mut()
				.as_mut()
				.expect("NPE: SwitchData.cases")
				.push(CaseData::new(SwitchKey::Str(str_value), num_value, then_block));
			// there may be more string compare (same hashcode)
			let next_if_block: Option<BlockId> = get_only_one_insn_block(cx, else_block);
			if_str_equals_insn = next_if_block.and_then(|b| block_utils::get_last_insn_with_type(cx, BlockRef::BlockNode(b), InsnType::IF));
			if !is_if_string_equals_insn(cx, if_str_equals_insn) {
				break;
			}
		}
	}
	true
}

/// Key of Java's `Map<Integer, List<Object>> casesMap`: a boxed `Integer` that can be null
/// (`CaseData.codeNum` is null when `extractConstNumber` found no constant). Java `HashMap`
/// hashes a null key to 0 and `Integer.hashCode()` is the value.
#[derive(Clone, Copy, PartialEq, Eq)]
struct NumKey(Option<i32>);

impl JavaHash for NumKey {
	fn java_hash(&self) -> i32 {
		match self.0 {
			Some(v) => v.java_hash(),
			None => 0,
		}
	}
}

/// Java `String.valueOf(Object)` of a `SwitchKey` element (`StringBuilder.append(Object)`).
/// No `JavaToString for SwitchKey` exists in `switch_insn.rs`; this reproduces each case's Java
/// `toString`.
fn switch_key_to_string(cx: &Ctx<'_>, key: &SwitchKey) -> JStr {
	match key {
		// String.toString(): the raw value
		SwitchKey::Str(s) => s.clone(),
		// Integer.toString(): decimal
		SwitchKey::Int(i) => {
			let mut sb = JStrBuilder::new();
			sb.append_str(&i.to_string());
			sb.build()
		}
		// SwitchRegion.DEFAULT_CASE_KEY anonymous toString()
		SwitchKey::Default => JStr::from("default"),
		// IFieldInfoRef.toString(): FieldInfo.toString() or FieldNode.toString()
		SwitchKey::Field(FieldInfoRef::FieldInfo(id)) => crate::core::dex::info::field_info::FieldInfo::to_jstring(&*cx.root, *id),
		SwitchKey::Field(FieldInfoRef::FieldNode(id)) => crate::core::dex::nodes::field_node::FieldNode::to_jstring(&*cx.root, *id),
	}
}

/// Java `AbstractCollection.toString()` of `casesMap.values()` (a collection of `List<Object>`).
fn cases_map_values_to_string(cx: &Ctx<'_>, cases_map: &HashMap<NumKey, Vec<SwitchKey>>) -> JStr {
	let mut sb = JStrBuilder::new();
	sb.append_char('[' as u16);
	let mut first = true;
	for strings in cases_map.values() {
		if !first {
			sb.append_str(", ");
		}
		first = false;
		sb.append_char('[' as u16);
		let mut first_str = true;
		for s in strings {
			if !first_str {
				sb.append_str(", ");
			}
			first_str = false;
			sb.append(&switch_key_to_string(cx, s));
		}
		sb.append_char(']' as u16);
	}
	sb.append_char(']' as u16);
	sb.build()
}

/// create cases according to part2Region (part1Region if is SINGLE_SWITCH).
/// replace keys with strings.
///
/// Java `private static boolean prepareMergedSwitchCases(SwitchData data)`.
fn prepare_merged_switch_cases(cx: &mut Ctx<'_>, data: &mut SwitchData) -> bool {
	let part2_region: Option<RegionId> = data.get_part2_region();
	data.set_new_cases(Some(Vec::new()));
	if data.get_type() == SwitchStringType::SWITCH_SWITCH || data.get_type() == SwitchStringType::IF_SWITCH {
		let cases: &Vec<CaseData> = data.cases.as_ref().expect("NPE: SwitchData.cases");
		// group by num
		let mut cases_map: HashMap<NumKey, Vec<SwitchKey>> = HashMap::with_capacity(cases.len());
		for case_data in cases.iter() {
			cases_map
				.compute_if_absent(NumKey(case_data.get_code_num()), |_v| Vec::new())
				.push(case_data.get_str_value().clone());
		}
		let part2_region: RegionId = part2_region.expect("NPE: Objects.requireNonNull(part2Region)");
		let part2_cases: Vec<(Vec<SwitchKey>, Container)> = SwitchRegion::get_cases(cx, part2_region)
			.iter()
			.map(|ci| (ci.get_keys().to_vec(), ci.get_container()))
			.collect();
		for (case_keys, case_container) in part2_cases {
			let mut new_case = CaseInfo::new(Vec::new(), case_container);
			for key in case_keys.iter() {
				let int_key: Option<i32> = unwrap_int_key(cx.root, key);
				if !matches!(key, SwitchKey::Default) {
					let strings: Option<Vec<SwitchKey>> =
						cases_map.remove(&NumKey(Some(int_key.expect("NPE: Objects.requireNonNull(intKey)"))));
					let strings: Vec<SwitchKey> = match strings {
						Some(s) if !s.is_empty() => s,
						_ => return false,
					};
					new_case.get_keys_mut().extend(strings);
				} else {
					// last case. add all remaining strings
					for strings in cases_map.values() {
						new_case.get_keys_mut().extend(strings.iter().cloned());
					}
					cases_map.clear();
					new_case.get_keys_mut().push(switch_region::DEFAULT_CASE_KEY);
				}
			}
			data.new_cases.as_mut().expect("newCases set above").push(new_case);
		}
		if !cases_map.is_empty() {
			let mut msg = JStrBuilder::new();
			msg.append_str("switch over string: strings are not added: ");
			msg.append(&cases_map_values_to_string(cx, &cases_map));
			MethodNode::add_warn_comment_string(cx.root, data.get_mth(), msg.build());
		}
	} else if data.get_type() == SwitchStringType::SINGLE_SWITCH {
		let part1_region: RegionId = data.get_part1_region();
		let header = SwitchRegion::get_header(cx, part1_region);
		let sw_insn: Option<InsnId> =
			block_utils::get_last_insn_with_type(cx, BlockRef::BlockNode(header), InsnType::SWITCH);
		let def_block: Option<BlockId> =
			SwitchInsn::get_def_target_block(cx, sw_insn.expect("NPE: Objects.requireNonNull(swInsn)"));
		if let Some(def_block) = def_block {
			data.cases.as_mut().expect("NPE: SwitchData.cases").push(CaseData::new(
				switch_region::DEFAULT_CASE_KEY,
				Some(DEFAULT_NUM_VALUE),
				Some(def_block),
			));
		}
		let cases: &Vec<CaseData> = data.cases.as_ref().expect("NPE: SwitchData.cases");
		let new_cases: &mut Vec<CaseInfo> = data.new_cases.as_mut().expect("newCases set above");
		let mut last_case_data: Option<&CaseData> = None;
		for case_data in cases.iter() {
			if last_case_data.is_some() && last_case_data.expect("checked").get_code() == case_data.get_code() {
				// combine cases whose blocks are the same
				let last_info: &mut CaseInfo = new_cases.last_mut().expect("NPE: Objects.requireNonNull(ListUtils.last(newCases))");
				last_info.get_keys_mut().push(case_data.get_str_value().clone());
			} else {
				// JAVA: getBlockContainer(part1Region, null) never matches a block and returns null.
				let container: Option<Container> = match case_data.get_code() {
					Some(code) => {
						region_utils::get_block_container(cx, Container::AbstractRegion(part1_region), BlockRef::BlockNode(code))
					}
					None => None,
				};
				let container: Container = match container {
					Some(c) => c,
					None => return false,
				};
				let mut new_info = CaseInfo::new(Vec::new(), container);
				new_info.get_keys_mut().push(case_data.get_str_value().clone());
				new_cases.push(new_info);
			}
			last_case_data = Some(case_data);
		}
	}
	true
}

/// replace with new switch. remove original code
///
/// Java `private static boolean replaceWithMergedSwitch(SwitchData data)`.
fn replace_with_merged_switch(cx: &mut Ctx<'_>, data: &mut SwitchData) -> bool {
	let mth: MethodId = data.get_mth();
	let part1_region: RegionId = data.get_part1_region();
	let part1_parent: Option<RegionId> = i_region::get_parent(cx, part1_region);
	let part2_region: Option<RegionId> = data.get_part2_region();
	let mut kept_insns: JList<InsnId> = JList::new();
	let new_header: BlockId =
		if data.get_type() == SwitchStringType::SWITCH_SWITCH || data.get_type() == SwitchStringType::SINGLE_SWITCH {
			SwitchRegion::get_header(cx, part1_region)
		} else {
			SwitchRegion::get_header(cx, part2_region.expect("NPE: Objects.requireNonNull(part2Region)"))
		};
	// use string arg directly in switch
	let sw_insn: Option<InsnId> =
		block_utils::get_last_insn_with_type(cx, BlockRef::BlockNode(new_header), InsnType::SWITCH);
	let sw_insn: InsnId = sw_insn.expect("NPE: Objects.requireNonNull(swInsn)");
	let new_sw_insn: InsnId = InsnNode::copy_without_result(cx, sw_insn);
	let from: ArgId = InsnNode::get_arg(cx, sw_insn, 0);
	let to: ArgId = RegisterArg::duplicate(cx, data.get_str_arg().expect("NPE: SwitchData.strArg"));
	InsnNode::replace_arg(cx, new_sw_insn, from, to);
	block_utils::replace_insn_method_node_block_node_insn_node_insn_node(cx, mth, new_header, sw_insn, new_sw_insn);
	kept_insns.add(new_sw_insn);

	// JAVA: `new SwitchRegion(part1Parent, newHeader)` stores a null parent, the case loop below runs
	// (addCase + updateParent re-parent the containers), and only then `part1Parent.replaceSubBlock(..)`
	// throws NPE. The Rust constructor takes a non-null parent, so the NPE is raised here, before the
	// loop's re-parenting side effects. Known divergence, unreachable in practice: regions visited by
	// DepthRegionTraversal below the root always have a parent.
	let part1_parent: RegionId = part1_parent.expect("NPE: part1Region.getParent() is null");
	let replace_region: RegionId = SwitchRegion::new(cx, part1_parent, new_header);
	let new_cases: Vec<(Vec<SwitchKey>, Container)> = data
		.get_new_cases()
		.as_ref()
		.expect("NPE: SwitchData.newCases")
		.iter()
		.map(|ci| (ci.get_keys().to_vec(), ci.get_container()))
		.collect();
	for (case_keys, container) in new_cases {
		region_utils::visit_blocks(cx, mth, container, |cx, b| {
			kept_insns.add_all(BlockRef::get_instructions(cx, b).iter().copied());
		});
		// JAVA: Collections.unmodifiableList(caseInfo.getKeys()) — the keys passed here are a plain mutable
		// Vec copy, so a later mutation (FixSwitchOverEnum replaceAll) no longer throws UOE. If CaseInfo.keys
		// becomes a JList, pass `JList::unmodifiable(..)`.
		SwitchRegion::add_case(cx, replace_region, case_keys, container);
		AbstractRegion::update_parent(cx, container, replace_region);
	}
	if !i_region::replace_sub_block(
		cx,
		part1_parent,
		Container::AbstractRegion(part1_region),
		Container::AbstractRegion(replace_region),
	) {
		return false;
	}

	// remove original code
	match java_try(|| {
		let mut remove_insns: JList<InsnId> = region_utils::collect_insns(cx, mth, Container::AbstractRegion(part1_region));
		if let Some(part2_region) = part2_region {
			remove_insns.add_all(region_utils::collect_insns(cx, mth, Container::AbstractRegion(part2_region)));
			let part2_parent: RegionId =
				i_region::get_parent(cx, part2_region).expect("NPE: part2Region.getParent() is null");
			// JAVA: `getSubBlocks().remove(part2Region)` — the result depends on the parent kind.
			match cx.body().regions[part2_parent].kind {
				AbstractRegionKind::Region(..) | AbstractRegionKind::SynchronizedRegion(..) => {
					i_region::get_sub_blocks_mut(cx, part2_parent)
						.remove_first(|c| *c == Container::AbstractRegion(part2_region));
				}
				// JAVA: IfRegion/LoopRegion.getSubBlocks() return a fresh ArrayList; the remove mutates a
				// discarded copy (no-op).
				AbstractRegionKind::IfRegion(..) | AbstractRegionKind::LoopRegion(..) => {}
				// JAVA: SwitchRegion/TryCatchRegion.getSubBlocks() return Collections.unmodifiableList;
				// remove(Object) always throws UnsupportedOperationException (no message).
				AbstractRegionKind::SwitchRegion(..) | AbstractRegionKind::TryCatchRegion(..) => {
					throw(JavaThrowable::without_message(&UNSUPPORTED_OPERATION_EXCEPTION));
				}
			}
		}
		remove_insns.remove_if(|i| kept_insns.contains(i));
		for i in remove_insns.iter() {
			cx.body_mut().insns[*i].add_a_flag(AFlag::REMOVE);
		}
		// may be assigned before 1st region
		let num_arg: Option<ArgId> = data.get_num_arg();
		if let Some(num_arg) = num_arg {
			let s_var = RegisterArg::get_s_var(cx, num_arg).expect("NPE: numArg.getSVar() is null");
			let code_var = SSAVar::get_code_var(cx, s_var);
			let ssa_vars = CodeVar::get_ssa_vars(cx, code_var).to_vec();
			for ssa_var in ssa_vars {
				let mut scx = cx.for_mth(ssa_var.mth);
				assert_eq!(scx.body().epoch, ssa_var.epoch, "stale SSA variable body reference");
				let assign_insn: Option<InsnId> = SSAVar::get_assign_insn(&scx, ssa_var.id);
				if let Some(assign_insn) = assign_insn {
					scx.body_mut().insns[assign_insn].add_a_flag(AFlag::REMOVE);
				}
				let use_list: Vec<ArgId> = SSAVar::get_use_list(&scx, ssa_var.id).to_vec();
				for use_arg in use_list {
					let parent_insn: Option<InsnId> = InsnArg::get_parent_insn(&scx, use_arg);
					if let Some(parent_insn) = parent_insn {
						scx.body_mut().insns[parent_insn].add_a_flag(AFlag::REMOVE);
					}
				}
				if ssa_var.mth == mth {
					MethodNode::remove_s_var(&mut scx, mth, ssa_var.id);
				} else {
					// JAVA: mth.removeSVar(ssaVar) with an SSAVar of another body: `sVars.remove` uses
					// SSAVar.equals (regNum + version), so the first var of `mth` equal by those is removed.
					let reg_num: i32 = SSAVar::get_reg_num(&scx, ssa_var.id);
					let version: i32 = SSAVar::get_version(&scx, ssa_var.id);
					drop(scx);
					let mcx: &mut Ctx<'_> = &mut cx.for_mth(mth);
					let target: Option<usize> = MethodNode::get_s_vars(mcx, mth)
						.iter()
						.position(|&e| SSAVar::get_reg_num(mcx, e) == reg_num && SSAVar::get_version(mcx, e) == version);
					if let Some(target) = target {
						mcx.body_of_mut(mth).s_vars.remove_at(target);
					}
				}
			}
		}
		insn_remover::remove_all_marked(cx, mth);
		jadx_java::jframe!("jadx.core.dex.visitors.regions.SwitchOverStringVisitor", "replaceWithMergedSwitch", "SwitchOverStringVisitor.java", 355; "remove", "getHashcodeInvokeInsn");
		insn_remover::remove_method_node_insn_node(cx, mth, data.get_hashcode_invoke_insn());
		Ok(())
	}) {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&EXCEPTION) => {
			MethodNode::add_warn_comment_string_throwable(
				cx.root,
				mth,
				JStr::from("Failed to clean up code after switch over string restore"),
				e,
			);
		}
		// Java: not caught by the multi-catch (an Error other than StackOverflowError): propagates.
		Err(e) => throw(e),
	}
	true
}

/// Java `private static @Nullable Integer extractConstNumber(SwitchData switchData, @Nullable InsnNode numInsn)`.
fn extract_const_number(cx: &mut Ctx<'_>, switch_data: &SwitchData, num_insn: Option<InsnId>) -> Option<i32> {
	let num_insn: InsnId = match num_insn {
		Some(i) if InsnNode::get_args_count(cx, i) == 1 => i,
		_ => return None,
	};
	// Java `switchData.getMth().root()` is the same RootNode as `cx.root`.
	let arg0 = InsnNode::get_arg(cx, num_insn, 0);
	let const_val: Option<ConstValue> = insn_utils::get_const_value_by_arg(cx, arg0);
	if let Some(ConstValue::Literal(lit)) = const_val {
		let num_arg: Option<ArgId> = switch_data.get_num_arg();
		if let Some(num_arg) = num_arg {
			let result = InsnNode::get_result(cx, num_insn).expect("NPE: numInsn.getResult() is null");
			if RegisterArg::same_code_var(cx, num_arg, result) {
				return Some(LiteralArg::get_literal(cx, lit) as i32);
			}
		}
	}
	None
}

/// Java `private static Integer unwrapIntKey(Object key)`.
fn unwrap_int_key(root: &RootNode, key: &SwitchKey) -> Option<i32> {
	if let SwitchKey::Int(i) = key {
		return Some(*i);
	}
	if let SwitchKey::Field(FieldInfoRef::FieldNode(fld)) = key {
		let encoded_value = root.arenas.fields[*fld].get::<EncodedValue>(&jadx_attr_type::CONSTANT_VALUE);
		if let Some(encoded_value) = encoded_value {
			if encoded_value.get().get_type() == EncodedType::ENCODED_INT {
				return match encoded_value.get().get_value() {
					EncodedVal::Int(v) => Some(*v),
					_ => panic!("ClassCastException: constant value is not a java.lang.Integer"),
				};
			}
		}
		return None;
	}
	None
}

/// Java `private static @Nullable InvokeNode getStrHashcodeInvokeInsn(InsnArg arg)`.
fn get_str_hashcode_invoke_insn(cx: &Ctx<'_>, arg: ArgId) -> Option<InsnId> {
	let mut insn: Option<InsnId> = None;
	if InsnArg::is_register(cx, arg) {
		insn = RegisterArg::get_assign_insn(cx, arg);
	} else if InsnArg::is_insn_wrap(cx, arg) {
		insn = Some(InsnWrapArg::get_wrap_insn(cx, arg));
	}
	if let Some(insn) = insn {
		if InsnNode::get_type(cx, insn) == InsnType::INVOKE {
			let inv_insn: InsnId = insn;
			let call_mth = InvokeNode::get_call_mth(cx, inv_insn);
			if MethodInfo::get_raw_full_id(cx.root, call_mth) == JStr::from("java.lang.String.hashCode()I") {
				return Some(inv_insn);
			}
		}
	}
	None
}

/// Java `private static boolean isIfStringEqualsInsn(InsnNode ifInsn)`.
fn is_if_string_equals_insn(cx: &Ctx<'_>, if_insn: Option<InsnId>) -> bool {
	if let Some(if_insn) = if_insn {
		if InsnNode::get_type(cx, if_insn) == InsnType::IF && InsnNode::get_args_count(cx, if_insn) == 2 {
			let wrapped: Option<InsnId> = insn_utils::get_wrapped_insn(cx, Some(InsnNode::get_arg(cx, if_insn, 0)));
			return match wrapped {
				Some(w) => {
					InsnNode::get_type(cx, w) == InsnType::INVOKE
						&& MethodInfo::get_raw_full_id(cx.root, InvokeNode::get_call_mth(cx, w))
							== JStr::from("java.lang.String.equals(Ljava/lang/Object;)Z")
				}
				None => false,
			};
		}
	}
	false
}

/// Java `private static @Nullable BlockNode getOnlyOneInsnBlock(BlockNode b)`.
fn get_only_one_insn_block(cx: &Ctx<'_>, mut b: Option<BlockId>) -> Option<BlockId> {
	while let Some(blk) = b {
		let size = BlockNode::get_instructions(cx, blk).len();
		if size == 0 {
			b = block_utils::get_next_block(cx, blk);
			continue;
		}
		return if size == 1 { Some(blk) } else { None };
	}
	None
}

/// Java `private static final class SwitchData` (OWNERSHIP.tsv rows).
struct SwitchData {
	mth: MethodId,
	type_: SwitchStringType,
	// first switch/if region
	part1_region: RegionId,
	// second switch region, null if type is SINGLE_SWITCH
	part2_region: Option<RegionId>,
	// each case is a str in part1Region, with its num or code block
	cases: Option<Vec<CaseData>>,
	new_cases: Option<Vec<CaseInfo>>,
	num_arg: Option<ArgId>,
	str_arg: Option<ArgId>,
	hashcode_invoke_insn: Option<InsnId>,
}

impl SwitchData {
	/// Java `private SwitchData(MethodNode mth, IRegion part1Region)`.
	fn new(mth: MethodId, part1_region: RegionId) -> SwitchData {
		SwitchData {
			mth,
			type_: SwitchStringType::SWITCH_SWITCH,
			part1_region,
			part2_region: None,
			cases: None,
			new_cases: None,
			num_arg: None,
			str_arg: None,
			hashcode_invoke_insn: None,
		}
	}

	fn get_type(&self) -> SwitchStringType {
		self.type_
	}

	fn set_type(&mut self, type_: SwitchStringType) {
		self.type_ = type_;
	}

	#[allow(dead_code)]
	fn get_cases(&self) -> &Option<Vec<CaseData>> {
		&self.cases
	}

	/// Mutating twin of `getCases()` (callers add to the returned list).
	fn get_cases_mut(&mut self) -> &mut Option<Vec<CaseData>> {
		&mut self.cases
	}

	fn set_cases(&mut self, cases: Option<Vec<CaseData>>) {
		self.cases = cases;
	}

	fn get_new_cases(&self) -> &Option<Vec<CaseInfo>> {
		&self.new_cases
	}

	fn set_new_cases(&mut self, cases: Option<Vec<CaseInfo>>) {
		self.new_cases = cases;
	}

	fn get_mth(&self) -> MethodId {
		self.mth
	}

	fn get_part1_region(&self) -> RegionId {
		self.part1_region
	}

	fn get_part2_region(&self) -> Option<RegionId> {
		self.part2_region
	}

	fn set_part2_region(&mut self, part2_region: Option<RegionId>) {
		self.part2_region = part2_region;
	}

	fn get_num_arg(&self) -> Option<ArgId> {
		self.num_arg
	}

	fn set_num_arg(&mut self, num_arg: ArgId) {
		self.num_arg = Some(num_arg);
	}

	fn get_str_arg(&self) -> Option<ArgId> {
		self.str_arg
	}

	fn set_str_arg(&mut self, str_arg: ArgId) {
		self.str_arg = Some(str_arg);
	}

	fn get_hashcode_invoke_insn(&self) -> Option<InsnId> {
		self.hashcode_invoke_insn
	}

	fn set_hashcode_invoke_insn(&mut self, hashcode_invoke_insn: Option<InsnId>) {
		self.hashcode_invoke_insn = hashcode_invoke_insn;
	}
}

/// Java `private static final class CaseData`.
///
/// `strValue` is `SwitchKey`, not the table's `JStr`: Java also stores
/// `SwitchRegion.DEFAULT_CASE_KEY` in it (`prepareMergedSwitchCases`, SINGLE_SWITCH branch).
struct CaseData {
	str_value: SwitchKey,
	code: Option<BlockId>,
	code_num: Option<i32>,
}

impl CaseData {
	/// Java `private CaseData(Object strValue, Integer codeNum, BlockNode code)`.
	fn new(str_value: SwitchKey, code_num: Option<i32>, code: Option<BlockId>) -> CaseData {
		CaseData { str_value, code, code_num }
	}

	fn get_str_value(&self) -> &SwitchKey {
		&self.str_value
	}

	fn get_code(&self) -> Option<BlockId> {
		self.code
	}

	fn get_code_num(&self) -> Option<i32> {
		self.code_num
	}

	/// Java `@Override public String toString()`: `"CaseData{" + strValue + '}'`.
	#[allow(dead_code)]
	fn to_jstring(&self, cx: &Ctx<'_>) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append_str("CaseData{");
		sb.append(&switch_key_to_string(cx, &self.str_value));
		sb.append_char('}' as u16);
		sb.build()
	}
}

/// Java `private enum SwitchStringType`.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SwitchStringType {
	SINGLE_SWITCH,
	IF_SWITCH,
	SWITCH_SWITCH,
}

impl JavaEnum for SwitchStringType {
	const VALUES: &'static [Self] =
		&[SwitchStringType::SINGLE_SWITCH, SwitchStringType::IF_SWITCH, SwitchStringType::SWITCH_SWITCH];

	fn ordinal(self) -> usize {
		self as usize
	}
}

impl SwitchStringType {
	/// Java `Enum.name()`.
	#[allow(dead_code)]
	fn name(self) -> &'static str {
		match self {
			SwitchStringType::SINGLE_SWITCH => "SINGLE_SWITCH",
			SwitchStringType::IF_SWITCH => "IF_SWITCH",
			SwitchStringType::SWITCH_SWITCH => "SWITCH_SWITCH",
		}
	}
}
