// Ported from jadx-core/src/main/java/jadx/core/dex/regions/loops/LoopRegion.java

//! Java `public final class LoopRegion extends ConditionRegion`.
//!
//! TYPES.tsv: scope `body`, Rust type `RegionId`, equality `identity`; chain
//! `ConditionRegion > AbstractRegion > AttrNode`. PORTING.md resolved questions 2/5: every region is
//! one `AbstractRegion` arena object whose `kind: AbstractRegionKind` names the concrete subclass;
//! `AbstractRegionKind::LoopRegion(LoopRegion)` carries this file's fields. Inherited
//! `ConditionRegion` state (`condition`, `conditionBlocks`) is reached only through
//! `ConditionRegion`'s associated functions taking the region ID. Instance methods are associated
//! functions taking `cx` and `this: RegionId`.

use crate::api::i_code_writer::ICodeWriter;
use crate::core::codegen::region_gen::RegionGen;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::attributes::nodes::loop_info::LoopInfo;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::{self, Container};
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::regions::conditions::condition_region::ConditionRegion;
use crate::core::dex::regions::conditions::if_condition::IfCondition;
use crate::core::dex::regions::loops::loop_type::LoopType;
use crate::core::utils::block_utils;
use crate::core::utils::insn_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, CondId, InsnId, LoopId, RegionId, Shared};
use crate::java::{JList, JResult, JStr, JStrBuilder};

/// Subclass payload of `AbstractRegion` for Java `LoopRegion` (OWNERSHIP.tsv rows).
pub struct LoopRegion {
	/// Inherited Java `ConditionRegion` state (`condition`, `conditionBlocks`); reached through
	/// `ConditionRegion`'s associated functions.
	pub(crate) condition_region: ConditionRegion,
	/// Java `private final LoopInfo info`.
	info: LoopId,
	/// Java `private final boolean conditionAtEnd`.
	condition_at_end: bool,
	/// Java `private final @Nullable BlockNode header`.
	header: Option<BlockId>,
	/// Java `private @Nullable BlockNode preCondition`:
	/// instruction which must be executed before condition in every loop.
	pre_condition: Option<BlockId>,
	/// Java `private IRegion body` (null until `setBody`).
	body: Option<RegionId>,
	/// Java `private LoopType type` (null until `setType`).
	type_: Option<LoopType>,
}

impl LoopRegion {
	/// Read this region's `LoopRegion` payload (Java: the implicit `this` of a `LoopRegion` method).
	fn data<'a>(cx: &'a Ctx<'_>, this: RegionId) -> &'a LoopRegion {
		match &cx.body().regions[this].kind {
			AbstractRegionKind::LoopRegion(data) => data,
			_ => panic!("ClassCastException: region is not a LoopRegion"),
		}
	}

	/// Mutable twin of `data`.
	fn data_mut<'a>(cx: &'a mut Ctx<'_>, this: RegionId) -> &'a mut LoopRegion {
		match &mut cx.body_mut().regions[this].kind {
			AbstractRegionKind::LoopRegion(data) => data,
			_ => panic!("ClassCastException: region is not a LoopRegion"),
		}
	}

	/// Java `public LoopRegion(IRegion parent, LoopInfo info, @Nullable BlockNode header, boolean reversed)`.
	/// `super(parent)` is `ConditionRegion::new_kind`; the region is allocated before
	/// `updateCondition(header)` runs, since that call needs `this`.
	pub fn new(cx: &mut Ctx<'_>, parent: RegionId, info: LoopId, header: Option<BlockId>, reversed: bool) -> RegionId {
		let region = ConditionRegion::new_kind(
			AbstractRegionKind::LoopRegion(Box::new(LoopRegion {
				condition_region: ConditionRegion::new(),
				info,
				condition_at_end: reversed,
				header,
				pre_condition: None,
				body: None,
				type_: None,
			})),
			Some(parent),
		);
		let this = cx.body_mut().regions.alloc(region);
		if let Some(header) = header {
			ConditionRegion::update_condition_block_node(cx, this, header);
		}
		this
	}

	/// Java `public LoopInfo getInfo()`.
	pub fn get_info(cx: &Ctx<'_>, this: RegionId) -> LoopId {
		LoopRegion::data(cx, this).info
	}

	/// Java `@Nullable public BlockNode getHeader()`.
	pub fn get_header(cx: &Ctx<'_>, this: RegionId) -> Option<BlockId> {
		LoopRegion::data(cx, this).header
	}

	/// Java `public boolean isEndless()`.
	pub fn is_endless(cx: &Ctx<'_>, this: RegionId) -> bool {
		LoopRegion::data(cx, this).header.is_none()
	}

	/// Java `public IRegion getBody()` (null before `setBody`).
	pub fn get_body(cx: &Ctx<'_>, this: RegionId) -> Option<RegionId> {
		LoopRegion::data(cx, this).body
	}

	/// Java `public void setBody(IRegion body)`.
	pub fn set_body(cx: &mut Ctx<'_>, this: RegionId, body: RegionId) {
		LoopRegion::data_mut(cx, this).body = Some(body);
	}

	/// Java `public boolean isConditionAtEnd()`.
	pub fn is_condition_at_end(cx: &Ctx<'_>, this: RegionId) -> bool {
		LoopRegion::data(cx, this).condition_at_end
	}

	/// Java `public void setPreCondition(BlockNode preCondition)`:
	/// set instructions which must be executed before condition in every loop.
	pub fn set_pre_condition(cx: &mut Ctx<'_>, this: RegionId, pre_condition: BlockId) {
		LoopRegion::data_mut(cx, this).pre_condition = Some(pre_condition);
	}

	/// Java `public boolean checkPreCondition()`:
	/// check if pre-conditions can be inlined into loop condition.
	pub fn check_pre_condition(cx: &Ctx<'_>, this: RegionId) -> bool {
		let pre_condition: BlockId = LoopRegion::data(cx, this).pre_condition.expect("NPE: preCondition");
		let insns: Vec<InsnId> = BlockNode::get_instructions(cx, pre_condition).to_vec();
		if insns.is_empty() {
			return true;
		}
		let condition: Option<CondId> = ConditionRegion::get_condition(cx, this);
		let condition: CondId = match condition {
			None => return false,
			Some(c) => c,
		};
		let condition_args: JList<ArgId> = IfCondition::get_register_args(cx, condition);
		if condition_args.is_empty() {
			return false;
		}
		let size = insns.len();
		for i in 0..size {
			let insn: InsnId = insns[i];
			if InsnNode::get_result(cx, insn).is_none() {
				return false;
			}
			let res: ArgId = InsnNode::get_result(cx, insn).expect("NPE: insn.getResult()");
			let s_var = RegisterArg::get_s_var(cx, res).expect("NPE: res.getSVar()");
			if SSAVar::get_use_count(cx, s_var) > 1 {
				return false;
			}
			let mut found = false;
			// search result arg in other insns
			for _j in (i + 1)..size {
				// JAVA: reads insns.get(i), not insns.get(j) (kept as in Java)
				if InsnNode::contains_var(cx, insns[i], res) {
					found = true;
				}
			}
			// or in if insn
			if !found && insn_utils::contains_var_list_register_arg(cx, &condition_args, res) {
				found = true;
			}
			if !found {
				return false;
			}
		}
		true
	}

	/// Java `public void mergePreCondition()`:
	/// move all preCondition block instructions before conditionBlock instructions.
	pub fn merge_pre_condition(cx: &mut Ctx<'_>, this: RegionId) {
		let pre_condition = LoopRegion::data(cx, this).pre_condition;
		let header = LoopRegion::data(cx, this).header;
		if let (Some(pre_condition), Some(header)) = (pre_condition, header) {
			// preCondInsns.addAll(condInsns)
			let cond_insns: Vec<InsnId> = BlockNode::get_instructions(cx, header).to_vec();
			BlockNode::get_instructions_mut(cx, pre_condition).add_all(cond_insns);
			// condInsns.clear()
			BlockNode::get_instructions_mut(cx, header).clear();
			// condInsns.addAll(preCondInsns)
			let pre_cond_insns: Vec<InsnId> = BlockNode::get_instructions(cx, pre_condition).to_vec();
			BlockNode::get_instructions_mut(cx, header).add_all(pre_cond_insns);
			cx.body_mut().blocks[header].attr_node.add_a_flag(AFlag::ALLOW_MULTIPLE_INSNS_LOOP_COND);
			// preCondInsns.clear()
			BlockNode::get_instructions_mut(cx, pre_condition).clear();
			LoopRegion::data_mut(cx, this).pre_condition = None;
		}
	}

	/// Java `public int getSourceLine()`.
	pub fn get_source_line(cx: &Ctx<'_>, this: RegionId) -> i32 {
		let header = LoopRegion::data(cx, this).header;
		let last_insn: Option<InsnId> = block_utils::get_last_insn(cx, header.map(BlockRef::BlockNode));
		let header_line = match last_insn {
			None => 0,
			Some(insn) => cx.body().insns[insn].get_source_line(),
		};
		if header_line != 0 {
			return header_line;
		}
		ConditionRegion::get_condition_source_line(cx, this)
	}

	/// Java `public LoopType getType()` (null before `setType`).
	pub fn get_type<'a>(cx: &'a Ctx<'_>, this: RegionId) -> Option<&'a LoopType> {
		LoopRegion::data(cx, this).type_.as_ref()
	}

	/// Java `public void setType(LoopType type)`.
	pub fn set_type(cx: &mut Ctx<'_>, this: RegionId, type_: LoopType) {
		LoopRegion::data_mut(cx, this).type_ = Some(type_);
	}

	/// The parts `getSubBlocks()` concatenates, borrowed: `preCondition`, condition blocks, then
	/// `body` (each only if non-null). PORTING.md 24f C1, `i_region::sub_blocks`.
	pub fn sub_blocks_parts<'a>(cx: &'a Ctx<'_>, this: RegionId) -> (Option<Container>, &'a [BlockId], Option<Container>) {
		let data = LoopRegion::data(cx, this);
		(
			data.pre_condition.map(Container::BlockNode),
			ConditionRegion::get_condition_blocks(cx, this),
			data.body.map(Container::AbstractRegion),
		)
	}

	/// Java `@Override public List<IContainer> getSubBlocks()`: a fresh `ArrayList`.
	pub fn get_sub_blocks(cx: &Ctx<'_>, this: RegionId) -> JList<Container> {
		let condition_blocks: &[BlockId] = ConditionRegion::get_condition_blocks(cx, this);
		let mut all: JList<Container> = JList::with_capacity(2 + condition_blocks.len());
		let data = LoopRegion::data(cx, this);
		if let Some(pre_condition) = data.pre_condition {
			all.add(Container::BlockNode(pre_condition));
		}
		all.add_all(condition_blocks.iter().map(|b| Container::BlockNode(*b)));
		if let Some(body) = data.body {
			all.add(Container::AbstractRegion(body));
		}
		all
	}

	/// Java `@Override public boolean replaceSubBlock(IContainer oldBlock, IContainer newBlock)`.
	pub fn replace_sub_block(_cx: &mut Ctx<'_>, _this: RegionId, _old_block: Container, _new_block: Container) -> bool {
		false
	}

	/// Java `@Override public void generate(RegionGen regionGen, ICodeWriter code) throws CodegenException`.
	pub fn generate(
		cx: &mut Ctx<'_>,
		this: RegionId,
		region_gen: &mut RegionGen,
		code: &Shared<dyn ICodeWriter>,
	) -> JResult<()> {
		region_gen.make_loop(cx, this, code)
	}

	/// Java `@Override public String baseString()`.
	pub fn base_string(cx: &Ctx<'_>, this: RegionId) -> JStr {
		match LoopRegion::data(cx, this).body {
			None => JStr::from("-"),
			Some(body) => i_container::base_string(cx, Container::AbstractRegion(body)),
		}
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(cx: &Ctx<'_>, this: RegionId) -> JStr {
		let info = LoopRegion::data(cx, this).info;
		let mut sb = JStrBuilder::new();
		sb.append_str("LOOP:");
		sb.append_str(&LoopInfo::get_id(cx, info).to_string());
		sb.append_str(": ");
		sb.append(&LoopRegion::base_string(cx, this));
		sb.build()
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for LoopRegion {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.condition_region.trace(m);
		self.info.trace(m);
		self.header.trace(m);
		self.pre_condition.trace(m);
		self.body.trace(m);
		self.type_.trace(m);
	}
}
