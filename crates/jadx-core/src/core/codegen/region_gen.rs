// Ported from jadx-core/src/main/java/jadx/core/codegen/RegionGen.java

//! Java `public class RegionGen extends InsnGen`.
//!
//! TYPES.tsv: value class, chain `InsnGen`, equality `identity`. `InsnGen` has no `kind` field
//! (insn_gen.rs: "Subclasses `ConditionGen` and `RegionGen` override nothing, so they embed / copy
//! this struct"), and RegionGen overrides no InsnGen method, so `RegionGen` is a struct embedding
//! its base as the first field `insn_gen` (Java `super(mgen, false)`); inherited members are reached
//! through `self.insn_gen`. Its methods are instance methods in the shape every caller uses
//! (`i_container::generate`, the region `generate` overrides, `MethodGen.addRegionInsns`): those
//! callers hold `&mut RegionGen`, so methods that reach `makeRegion` (and through it
//! `i_container::generate(.., region_gen: &mut RegionGen, ..)`) take `&mut self`; RegionGen itself
//! has no mutable state.
//!
//! Inherited protected fields (`mgen`, `mth`, `fallback`) are read from the base; `root` is the
//! `RootNode` reached through `cx.root` (OWNERSHIP.tsv `InsnGen.root`: `&RootNode` param).
//!
//! `ICodeWriter` is passed as the handle `&Shared<dyn ICodeWriter>` (as MethodGen, ConditionGen and
//! the region `generate` functions do), with one short `code.get()` guard per statement. InsnGen
//! members take the handle too (insn_gen.rs), so no guard is held across them (they may re-enter
//! the writer). `ConditionGen.add` also takes the handle; `InsnCodeOffset.attach` and `CodeGenUtils.addCodeComments` take
//! `&mut dyn ICodeWriter`, via a guard held only for that call.

use crate::api::comments_level::CommentsLevel;
use crate::api::i_code_writer::ICodeWriter;
use crate::api::metadata::annotations::insn_code_offset::InsnCodeOffset;
use crate::api::metadata::annotations::var_node;
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::clsp::clsp_class::ClspClass;
use crate::core::codegen::condition_gen::ConditionGen;
use crate::core::codegen::insn_gen::{Flags, InsnGen};
use crate::core::codegen::method_gen::MethodGen;
use crate::core::codegen::type_gen;
use crate::core::codegen::utils::code_gen_utils;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::declare_variables_attr::DeclareVariablesAttr;
use crate::core::dex::attributes::nodes::force_return_attr::ForceReturnAttr;
use crate::core::dex::attributes::nodes::loop_info::LoopInfo;
use crate::core::dex::attributes::nodes::loop_label_attr::LoopLabelAttr;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::instructions::args::arg_type;
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::switch_insn::SwitchKey;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::i_container::{self, Container};
use crate::core::dex::nodes::i_field_info_ref::FieldInfoRef;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::regions::abstract_region::AbstractRegionKind;
use crate::core::dex::regions::conditions::condition_region::ConditionRegion;
use crate::core::dex::regions::conditions::if_condition::IfCondition;
use crate::core::dex::regions::conditions::if_region::IfRegion;
use crate::core::dex::regions::loops::loop_region::LoopRegion;
use crate::core::dex::regions::loops::loop_type::LoopTypeKind;
use crate::core::dex::regions::switch_region::SwitchRegion;
use crate::core::dex::regions::synchronized_region::SynchronizedRegion;
use crate::core::dex::regions::try_catch_region::TryCatchRegion;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::trycatch::try_catch_block_attr::TryCatchBlockAttr;
use crate::core::utils::block_utils;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::region_utils;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{ArgId, AttrRef, BlockId, CodeVarId, FieldId, FieldInfoId, HandlerId, InsnId, MethodId, RegionId, Shared};
use crate::java::{JResult, JStr};
use crate::jthrow;
use jadx_input_api::api::plugins::input::data::access_flags;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;

/// Java `public class RegionGen extends InsnGen`.
pub struct RegionGen<'a> {
	/// Java superclass part (`InsnGen`).
	pub(crate) insn_gen: InsnGen<'a>,
}

// Java `private static final Logger LOG = LoggerFactory.getLogger(RegionGen.class);` -> `tracing`.

impl<'a> RegionGen<'a> {
	/// Java `public RegionGen(MethodGen mgen)`: `super(mgen, false)`.
	pub fn new(mgen: &'a MethodGen<'a>) -> RegionGen<'a> {
		RegionGen { insn_gen: InsnGen::new(mgen, false) }
	}

	/// Java `public void makeRegion(ICodeWriter code, IContainer cont) throws CodegenException`.
	pub fn make_region(&mut self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, cont: Container) -> JResult<()> {
		self.declare_vars(cx, code, cont);
		jadx_java::jframe!("jadx.core.codegen.RegionGen", "makeRegion", "RegionGen.java", 66; "generate");
		i_container::generate(cx, cont, self, code)
	}

	/// Java `private void declareVars(ICodeWriter code, IContainer cont)`.
	fn declare_vars(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, cont: Container) {
		let decl_vars: Option<AttrRef<DeclareVariablesAttr>> = container_get(cx, cont, &a_type::DECLARE_VARIABLES);
		if let Some(decl_vars) = decl_vars {
			// The attribute list is not modified while generating declarations; read it once
			// (the guard is not held across calls).
			let vars: Vec<CodeVarId> = decl_vars.get_ref().get_vars().to_vec();
			for v in vars {
				code.get().start_line();
				self.insn_gen.declare_var_i_code_writer_code_var(cx, code, v);
				code.get().add_char(';' as u16);
				// v.getAnySsaVar().getAssign(): the SSA var may live in another body of the unit
				// (CodeVar.ssaVars holds BodyRefs), so its assign arg is read in its own body.
				let any_ssa_var = CodeVar::get_any_ssa_var(cx, v);
				assert!(
					cx.body_of(any_ssa_var.mth).epoch == any_ssa_var.epoch,
					"stale BodyRef<SsaVarId> in CodeVar.ssaVars"
				);
				let mth = self.insn_gen.mth;
				let ssa_cx = cx.for_mth(any_ssa_var.mth);
				let assign: ArgId = SSAVar::get_assign(&ssa_cx, any_ssa_var.id);
				add_code_comments(&*ssa_cx.root, code, mth, Some(&ssa_cx.body().args[assign]));
			}
		}
	}

	/// Java `private void makeRegionIndent(ICodeWriter code, IContainer region) throws CodegenException`.
	fn make_region_indent(&mut self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, region: Container) -> JResult<()> {
		code.get().inc_indent();
		{
			jadx_java::jframe!("jadx.core.codegen.RegionGen", "makeRegionIndent", "RegionGen.java", 83; "makeRegion");
			self.make_region(cx, code, region)?;
		}
		code.get().dec_indent();
		Ok(())
	}

	/// Java `public void makeSimpleBlock(IBlock block, ICodeWriter code) throws CodegenException`.
	pub fn make_simple_block(&self, cx: &mut Ctx<'_>, block: BlockRef, code: &Shared<dyn ICodeWriter>) -> JResult<()> {
		if container_contains_a_flag(cx, block_as_container(block.clone()), AFlag::DONT_GENERATE) {
			return Ok(());
		}

		// JAVA: for-each over block.getInstructions(); codegen does not modify the list (Java would
		// throw ConcurrentModificationException), so a snapshot iterates the same elements.
		let insns: Vec<InsnId> = BlockRef::get_instructions(cx, block.clone()).to_vec();
		for insn in insns {
			if !cx.body().insns[insn].contains_a_flag(AFlag::DONT_GENERATE) {
				self.insn_gen.make_insn_insn_node_i_code_writer(cx, insn, code)?;
			}
		}
		let ret_attr: Option<AttrRef<ForceReturnAttr>> = container_get(cx, block_as_container(block), &a_type::FORCE_RETURN);
		if let Some(ret_attr) = ret_attr {
			let return_insn = ret_attr.get_ref().get_return_insn();
			self.insn_gen.make_insn_insn_node_i_code_writer(cx, return_insn, code)?;
		}
		Ok(())
	}

	/// Java `public void makeIf(IfRegion region, ICodeWriter code, boolean newLine) throws CodegenException`.
	pub fn make_if(
		&mut self,
		cx: &mut Ctx<'_>,
		region: RegionId,
		code: &Shared<dyn ICodeWriter>,
		new_line: bool,
	) -> JResult<()> {
		if new_line {
			let source_line = IfRegion::get_source_line(cx, region);
			code.get().start_line_with_num(source_line);
		} else {
			let source_line = IfRegion::get_source_line(cx, region);
			code.get().attach_source_line_int(source_line);
		}
		let comment = cx.body().regions[region].contains_a_flag(AFlag::COMMENT_OUT);
		if comment {
			code.get().add_string(&JStr::from("// "));
		}

		code.get().add_string(&JStr::from("if ("));
		{
			let condition = ConditionRegion::get_condition(cx, region).expect("NPE: IfRegion.getCondition() is null");
			let condition_gen = ConditionGen::new(&self.insn_gen);
			ConditionGen::add_i_code_writer_if_condition(&condition_gen, cx, code, condition)?;
		}
		code.get().add_string(&JStr::from(") {"));
		if code.get().is_metadata_supported() {
			let condition_blocks: &[BlockId] = ConditionRegion::get_condition_blocks(cx, region);
			if !condition_blocks.is_empty() {
				let block_node: BlockId = condition_blocks[0];
				let last_insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(block_node)));
				InsnCodeOffset::attach_i_code_writer_insn_node(cx, &mut *code.get(), last_insn);
				let cxr: &Ctx<'_> = cx;
				add_code_comments(&*cxr.root, code, self.insn_gen.mth, last_insn.map(|i| &cxr.body().insns[i]));
			}
		}
		let then_region = IfRegion::get_then_region(cx, region).expect("NPE: IfRegion.getThenRegion() is null");
		{
			jadx_java::jframe!("jadx.core.codegen.RegionGen", "makeIf", "RegionGen.java", 126; "makeRegionIndent", "getThenRegion");
			self.make_region_indent(cx, code, then_region)?;
		}
		if comment {
			code.get().start_line_string(&JStr::from("// }"));
		} else {
			code.get().start_line_char('}' as u16);
		}

		let els: Option<Container> = IfRegion::get_else_region(cx, region);
		if region_utils::not_empty(cx, els) {
			// notEmpty(null) is false, so `els` is non-null here
			let els = els.expect("NPE: else region");
			code.get().add_string(&JStr::from(" else "));
			if self.connect_else_if(cx, code, els)? {
				return Ok(());
			}
			code.get().add_char('{' as u16);
			self.make_region_indent(cx, code, els)?;
			if comment {
				code.get().start_line_string(&JStr::from("// }"));
			} else {
				code.get().start_line_char('}' as u16);
			}
		}
		Ok(())
	}

	/// Java `private boolean connectElseIf(ICodeWriter code, IContainer els) throws CodegenException`.
	///
	/// Connect if-else-if block
	fn connect_else_if(&mut self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, els: Container) -> JResult<bool> {
		if container_contains_a_flag(cx, els, AFlag::ELSE_IF_CHAIN) {
			let else_block: Option<Container> = region_utils::get_single_sub_block(cx, els);
			if let Some(Container::AbstractRegion(else_region)) = else_block {
				if matches!(cx.body().regions[else_region].kind, AbstractRegionKind::IfRegion(..)) {
					self.declare_vars(cx, code, Container::AbstractRegion(else_region));
					self.make_if(cx, else_region, code, false)?;
					return Ok(true);
				}
			}
		}
		Ok(false)
	}

	/// Java `public void makeLoop(LoopRegion region, ICodeWriter code) throws CodegenException`.
	pub fn make_loop(&mut self, cx: &mut Ctx<'_>, region: RegionId, code: &Shared<dyn ICodeWriter>) -> JResult<()> {
		let source_line = LoopRegion::get_source_line(cx, region);
		code.get().start_line_with_num(source_line);
		let loop_start: BlockId = LoopInfo::get_start(cx, LoopRegion::get_info(cx, region));
		let label_attr: Option<AttrRef<LoopLabelAttr>> = cx.body().blocks[loop_start].get::<LoopLabelAttr>(&a_type::LOOP_LABEL);
		if let Some(label_attr) = label_attr {
			// JAVA: code.add(mgen.getNameGen().getLoopLabel(labelAttr)).add(": ");
			let label = self.insn_gen.mgen.get_name_gen().borrow_mut().get_loop_label(cx, &label_attr);
			code.get().add_string(&label).add_string(&JStr::from(": "));
		}

		let condition: Option<_> = ConditionRegion::get_condition(cx, region);
		let condition = match condition {
			None => {
				// infinite loop
				code.get().add_string(&JStr::from("while (true) {"));
				let body = LoopRegion::get_body(cx, region).expect("NPE: LoopRegion.getBody() is null");
				self.make_region_indent(cx, code, Container::AbstractRegion(body))?;
				code.get().start_line_char('}' as u16);
				return Ok(());
			}
			Some(condition) => condition,
		};
		let cond_insn: Option<InsnId> = IfCondition::get_first_insn(cx, condition);
		InsnCodeOffset::attach_i_code_writer_insn_node(cx, &mut *code.get(), cond_insn);

		let condition_gen = ConditionGen::new(&self.insn_gen);
		/// Data read out of `region.getType()` (the `LoopType` borrow cannot be held across calls).
		enum LoopTypeData {
			ForLoop { init_insn: InsnId, incr_insn: InsnId },
			ForEachLoop { var_arg: ArgId, iterable_arg: ArgId },
		}
		let type_data: Option<LoopTypeData> = {
			let cxr: &Ctx<'_> = cx;
			LoopRegion::get_type(cxr, region).map(|t| match &t.kind {
				LoopTypeKind::ForLoop(for_loop) => LoopTypeData::ForLoop {
					init_insn: for_loop.get_init_insn(),
					incr_insn: for_loop.get_incr_insn(),
				},
				LoopTypeKind::ForEachLoop(for_each_loop) => LoopTypeData::ForEachLoop {
					var_arg: for_each_loop.get_var_arg(cxr),
					iterable_arg: for_each_loop.get_iterable_arg(cxr),
				},
			})
		};
		if let Some(type_data) = type_data {
			match type_data {
				LoopTypeData::ForLoop { init_insn, incr_insn } => {
					code.get().add_string(&JStr::from("for ("));
					self.insn_gen.make_insn_insn_node_i_code_writer_flags(cx, init_insn, code, Some(Flags::INLINE))?;
					code.get().add_string(&JStr::from("; "));
					ConditionGen::add_i_code_writer_if_condition(&condition_gen, cx, code, condition)?;
					code.get().add_string(&JStr::from("; "));
					self.insn_gen.make_insn_insn_node_i_code_writer_flags(cx, incr_insn, code, Some(Flags::INLINE))?;
					code.get().add_string(&JStr::from(") {"));
					{
						let cxr: &Ctx<'_> = cx;
						add_code_comments(&*cxr.root, code, self.insn_gen.mth, cond_insn.map(|i| &cxr.body().insns[i]));
					}
					let body = LoopRegion::get_body(cx, region).expect("NPE: LoopRegion.getBody() is null");
					self.make_region_indent(cx, code, Container::AbstractRegion(body))?;
					code.get().start_line_char('}' as u16);
					return Ok(());
				}
				LoopTypeData::ForEachLoop { var_arg, iterable_arg } => {
					code.get().add_string(&JStr::from("for ("));
					self.insn_gen.declare_var_i_code_writer_register_arg(cx, code, var_arg);
					code.get().add_string(&JStr::from(" : "));
					self.insn_gen.add_arg_i_code_writer_insn_arg_boolean(cx, code, iterable_arg, false)?;
					code.get().add_string(&JStr::from(") {"));
					{
						let cxr: &Ctx<'_> = cx;
						add_code_comments(&*cxr.root, code, self.insn_gen.mth, cond_insn.map(|i| &cxr.body().insns[i]));
					}
					let body = LoopRegion::get_body(cx, region).expect("NPE: LoopRegion.getBody() is null");
					self.make_region_indent(cx, code, Container::AbstractRegion(body))?;
					code.get().start_line_char('}' as u16);
					return Ok(());
				}
			}
			// JAVA: throw new JadxRuntimeException("Unknown loop type: " + type.getClass())
			// unreachable — LoopTypeKind is the closed set {ForLoop, ForEachLoop} (TYPES.tsv).
		}
		if LoopRegion::is_condition_at_end(cx, region) {
			code.get().add_string(&JStr::from("do {"));
			{
				let cxr: &Ctx<'_> = cx;
				add_code_comments(&*cxr.root, code, self.insn_gen.mth, cond_insn.map(|i| &cxr.body().insns[i]));
			}
			let body = LoopRegion::get_body(cx, region).expect("NPE: LoopRegion.getBody() is null");
			self.make_region_indent(cx, code, Container::AbstractRegion(body))?;
			let source_line = LoopRegion::get_source_line(cx, region);
			code.get().start_line_with_num(source_line);
			code.get().add_string(&JStr::from("} while ("));
			ConditionGen::add_i_code_writer_if_condition(&condition_gen, cx, code, condition)?;
			code.get().add_string(&JStr::from(");"));
		} else {
			code.get().add_string(&JStr::from("while ("));
			ConditionGen::add_i_code_writer_if_condition(&condition_gen, cx, code, condition)?;
			code.get().add_string(&JStr::from(") {"));
			{
				let cxr: &Ctx<'_> = cx;
				add_code_comments(&*cxr.root, code, self.insn_gen.mth, cond_insn.map(|i| &cxr.body().insns[i]));
			}
			let body = LoopRegion::get_body(cx, region).expect("NPE: LoopRegion.getBody() is null");
			self.make_region_indent(cx, code, Container::AbstractRegion(body))?;
			code.get().start_line_char('}' as u16);
		}
		Ok(())
	}

	/// Java `public void makeSynchronizedRegion(SynchronizedRegion cont, ICodeWriter code) throws CodegenException`.
	pub fn make_synchronized_region(
		&mut self,
		cx: &mut Ctx<'_>,
		cont: RegionId,
		code: &Shared<dyn ICodeWriter>,
	) -> JResult<()> {
		code.get().start_line_string(&JStr::from("synchronized ("));
		let monitor_enter_insn: InsnId = SynchronizedRegion::get_enter_insn(cx, cont);
		let arg0 = InsnNode::get_arg(cx, monitor_enter_insn, 0);
		self.insn_gen.add_arg_i_code_writer_insn_arg(cx, code, arg0)?;
		code.get().add_string(&JStr::from(") {"));

		InsnCodeOffset::attach_i_code_writer_insn_node(cx, &mut *code.get(), Some(monitor_enter_insn));
		{
			let cxr: &Ctx<'_> = cx;
			add_code_comments(&*cxr.root, code, self.insn_gen.mth, Some(&cxr.body().insns[monitor_enter_insn]));
		}

		let inner = SynchronizedRegion::get_region(cx, cont);
		self.make_region_indent(cx, code, Container::AbstractRegion(inner))?;
		code.get().start_line_char('}' as u16);
		Ok(())
	}

	/// Java `public void makeSwitch(SwitchRegion sw, ICodeWriter code) throws CodegenException`.
	pub fn make_switch(&mut self, cx: &mut Ctx<'_>, sw: RegionId, code: &Shared<dyn ICodeWriter>) -> JResult<()> {
		let header = SwitchRegion::get_header(cx, sw);
		let insn: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(header)));
		// (SwitchInsn) cast: a null reference casts fine; a non-switch insn throws ClassCastException
		if let Some(insn) = insn {
			if !matches!(cx.body().insns[insn].kind, InsnNodeKind::SwitchInsn(..)) {
				panic!("ClassCastException: insn is not a SwitchInsn");
			}
		}
		// Objects.requireNonNull(insn, "Switch insn not found in header")
		let insn: InsnId = insn.expect("NPE: Switch insn not found in header");
		let arg: ArgId = InsnNode::get_arg(cx, insn, 0);
		code.get().start_line_string(&JStr::from("switch ("));
		self.insn_gen.add_arg_i_code_writer_insn_arg_boolean(cx, code, arg, false)?;
		code.get().add_string(&JStr::from(") {"));
		InsnCodeOffset::attach_i_code_writer_insn_node(cx, &mut *code.get(), Some(insn));
		{
			let cxr: &Ctx<'_> = cx;
			add_code_comments(&*cxr.root, code, self.insn_gen.mth, Some(&cxr.body().insns[insn]));
		}
		code.get().inc_indent();

		// JAVA: for-each over sw.getCases(); codegen does not modify the cases list, so the keys and
		// containers are read before the calls that need `&mut cx`.
		let cases: Vec<(Vec<SwitchKey>, Container)> = SwitchRegion::get_cases(cx, sw)
			.iter()
			.map(|case_info| (case_info.get_keys().to_vec(), case_info.get_container()))
			.collect();
		for (keys, c) in cases {
			for k in &keys {
				if matches!(k, SwitchKey::Default) {
					// k == SwitchRegion.DEFAULT_CASE_KEY
					code.get().start_line_string(&JStr::from("default:"));
				} else {
					code.get().start_line_string(&JStr::from("case "));
					self.add_case_key(cx, code, arg, k)?;
					code.get().add_char(':' as u16);
				}
			}
			self.make_region_indent(cx, code, c)?;
		}
		code.get().dec_indent();
		code.get().start_line_char('}' as u16);
		Ok(())
	}

	/// Java `private void addCaseKey(ICodeWriter code, InsnArg arg, Object k) throws CodegenException`.
	///
	/// OWNERSHIP.tsv `SwitchRegion.CaseInfo.keys`: `Object` keys are `SwitchKey`
	/// (`Int | Field(FieldInfoRef) | Str | Default`).
	fn add_case_key(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, arg: ArgId, k: &SwitchKey) -> JResult<()> {
		match k {
			SwitchKey::Field(FieldInfoRef::FieldNode(fld)) => {
				// k instanceof FieldNode
				let fld: FieldId = *fld;
				let fld_info = FieldNode::get_field_info(&*cx.root, fld);
				self.use_field(cx, code, fld_info, Some(fld))?;
			}
			SwitchKey::Field(FieldInfoRef::FieldInfo(fld_info)) => {
				// k instanceof FieldInfo
				self.use_field(cx, code, *fld_info, None)?;
			}
			SwitchKey::Int(i) => {
				// k instanceof Integer
				let arg_type = InsnArg::get_type(cx, arg);
				let s = type_gen::literal_to_string_long_arg_type_i_dex_node_boolean::<MethodNode>(
					&*cx.root,
					*i as i64,
					arg_type.as_ref(),
					self.insn_gen.mth,
					self.insn_gen.fallback,
				);
				code.get().add_string(&s);
			}
			SwitchKey::Str(s) => {
				// k instanceof String
				code.get().add_char('"' as u16).add_string(s).add_char('"' as u16);
			}
			SwitchKey::Default => {
				// The DEFAULT_CASE_KEY sentinel is an anonymous `new Object() {..}` in SwitchRegion,
				// so `k.getClass()` prints as `class jadx.core.dex.regions.SwitchRegion$1`.
				jthrow!(JADX_RUNTIME_EXCEPTION, "Unexpected key in switch: {}", "class jadx.core.dex.regions.SwitchRegion$1");
			}
		}
		Ok(())
	}

	/// Java `private void useField(ICodeWriter code, FieldInfo fldInfo, @Nullable FieldNode fld)
	/// throws CodegenException`.
	fn use_field(
		&self,
		cx: &mut Ctx<'_>,
		code: &Shared<dyn ICodeWriter>,
		fld_info: FieldInfoId,
		fld: Option<FieldId>,
	) -> JResult<()> {
		let is_enum: bool;
		if let Some(fld) = fld {
			let root: &RootNode = &*cx.root;
			is_enum = ClassNode::is_enum(root, FieldNode::get_parent_class(root, fld));
		} else {
			let root: &RootNode = &*cx.root;
			let decl_type = ClassInfo::get_type(root, FieldInfo::get_decl_class(root, fld_info));
			let cls_details = root.get_clsp().get_cls_details(&decl_type);
			is_enum = match cls_details {
				Some(cls_details) => ClspClass::has_acc_flag(root, cls_details, access_flags::ENUM),
				None => false,
			};
		}
		if is_enum {
			if let Some(fld) = fld {
				code.get().attach_annotation_i_code_annotation(Shared::new(CodeNodeRef::Field(fld)).upcast(|a| a as _));
			}
			let alias = FieldInfo::get_alias(&*cx.root, fld_info);
			code.get().add_string(&alias);
			return Ok(());
		}
		self.insn_gen.static_field(cx, code, fld_info)?;
		if let Some(fld) = fld {
			let root: &RootNode = &*cx.root;
			if root.arenas.methods[self.insn_gen.mth].notification_attr_node.check_comments_level(root, CommentsLevel::INFO) {
				// print original value, sometimes replaced with incorrect field
				let const_val: Option<AttrRef<EncodedValue>> =
					root.arenas.fields[fld].get::<EncodedValue>(&jadx_attr_type::CONSTANT_VALUE);
				if let Some(const_val) = const_val {
					let value_str: Option<JStr> = {
						let guard = const_val.get_ref();
						match guard.get_value() {
							// constVal.getValue() != null
							EncodedVal::Null => None,
							value => Some(value.to_jstring()),
						}
					};
					if let Some(value_str) = value_str {
						code.get().add_string(&JStr::from(" /* ")).add_string(&value_str).add_string(&JStr::from(" */"));
					}
				}
			}
		}
		Ok(())
	}

	/// Java `public void makeTryCatch(TryCatchRegion region, ICodeWriter code) throws CodegenException`.
	pub fn make_try_catch(&mut self, cx: &mut Ctx<'_>, region: RegionId, code: &Shared<dyn ICodeWriter>) -> JResult<()> {
		code.get().start_line_string(&JStr::from("try {"));

		let try_catch_block =
			TryCatchRegion::get_try_catch_block(cx, region).expect("NPE: TryCatchRegion.getTryCatchBlock() is null");
		let first_block: Option<BlockId> = utils::first_list(TryCatchBlockAttr::get_blocks(cx, try_catch_block)).copied();
		let insn: Option<InsnId> = block_utils::get_first_insn(cx, first_block.map(BlockRef::BlockNode));
		InsnCodeOffset::attach_i_code_writer_insn_node(cx, &mut *code.get(), insn);
		{
			let cxr: &Ctx<'_> = cx;
			add_code_comments(&*cxr.root, code, self.insn_gen.mth, insn.map(|i| &cxr.body().insns[i]));
		}

		let try_region = TryCatchRegion::get_try_region(cx, region);
		self.make_region_indent(cx, code, try_region)?;
		// TODO: move search of 'allHandler' to 'TryCatchRegion'
		let mut all_handler: Option<HandlerId> = None;
		// JAVA: for-each over region.getCatchRegions().entrySet() (LinkedHashMap, insertion order);
		// codegen does not modify the map, so the keys are read before the loop.
		let handlers: Vec<HandlerId> = TryCatchRegion::get_catch_regions(cx, region).keys().map(|k| k.handler()).collect();
		for handler in handlers {
			if ExceptionHandler::is_catch_all(cx, handler) {
				if all_handler.is_some() {
					tracing::warn!(
						"Several 'all' handlers in try/catch block in {}",
						MethodNode::to_jstring(&*cx.root, self.insn_gen.mth)
					);
				}
				all_handler = Some(handler);
			} else {
				jadx_java::jframe!("jadx.core.codegen.RegionGen", "makeTryCatch", "RegionGen.java", 331; "makeCatchBlock");
				self.make_catch_block(cx, code, handler)?;
			}
		}
		if let Some(all_handler) = all_handler {
			jadx_java::jframe!("jadx.core.codegen.RegionGen", "makeTryCatch", "RegionGen.java", 335; "makeCatchBlock");
			self.make_catch_block(cx, code, all_handler)?;
		}
		let finally_region: Option<Container> = TryCatchRegion::get_finally_region(cx, region);
		if let Some(finally_region) = finally_region {
			code.get().start_line_string(&JStr::from("} finally {"));
			self.make_region_indent(cx, code, finally_region)?;
		}
		code.get().start_line_char('}' as u16);
		Ok(())
	}

	/// Java `private void makeCatchBlock(ICodeWriter code, ExceptionHandler handler) throws CodegenException`.
	fn make_catch_block(&mut self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, handler: HandlerId) -> JResult<()> {
		let region: Option<RegionId> = ExceptionHandler::get_handler_region(cx, handler);
		let region = match region {
			None => return Ok(()),
			Some(region) => region,
		};
		code.get().start_line_string(&JStr::from("} catch ("));
		if ExceptionHandler::is_catch_all(cx, handler) {
			self.insn_gen.use_class_i_code_writer_arg_type(cx, code, &arg_type::THROWABLE);
		} else {
			// JAVA: Iterator over handler.getCatchTypes(); the list is not modified while generating.
			let catch_types: Vec<_> = ExceptionHandler::get_catch_types(cx, handler).to_vec();
			let mut it = catch_types.into_iter();
			let mut next = it.next();
			if let Some(cls) = next {
				self.insn_gen.use_class_i_code_writer_class_info(cx, code, cls);
				next = it.next();
			}
			while let Some(cls) = next {
				code.get().add_string(&JStr::from(" | "));
				self.insn_gen.use_class_i_code_writer_class_info(cx, code, cls);
				next = it.next();
			}
		}
		code.get().add_char(' ' as u16);
		let arg: Option<ArgId> = ExceptionHandler::get_arg(cx, handler);
		match arg {
			None => {
				code.get().add_string(&JStr::from("unknown")); // throwing exception is too late at this point
			}
			Some(arg) if matches!(cx.body().args[arg].kind, InsnArgKind::RegisterArg(..)) => {
				let ssa_var = {
					// JAVA: a null ssaVar reaches `ssaVar.getCodeVar()` (VarNode.get returns null for it).
					jadx_java::jframe!("jadx.core.codegen.RegionGen", "makeCatchBlock", "RegionGen.java", 372; "add", "getNameGen", "assignArg", "getCodeVar", throws);
					RegisterArg::get_s_var(cx, arg).expect(
						"NullPointerException: Cannot invoke \"jadx.core.dex.instructions.args.SSAVar.getCodeVar()\" because \"ssaVar\" is null",
					)
				};
				if code.get().is_metadata_supported() {
					let var_node = var_node::get_method_node_ssa_var(cx, self.insn_gen.mth, ssa_var);
					// JAVA: attachDefinition(null) returns without attaching
					if let Some(var_node) = var_node {
						code.get().attach_definition(CodeNodeRef::Var(var_node));
					}
				}
				let code_var = SSAVar::get_code_var(cx, ssa_var);
				// JAVA: code.add(mgen.getNameGen().assignArg(var));
				let name = self.insn_gen.mgen.get_name_gen().borrow_mut().assign_arg(cx, code_var);
				code.get().add_string(&name);
			}
			Some(arg) if matches!(cx.body().args[arg].kind, InsnArgKind::NamedArg(..)) => {
				// JAVA: code.add(mgen.getNameGen().assignNamedArg((NamedArg) arg));
				let name = self.insn_gen.mgen.get_name_gen().borrow_mut().assign_named_arg(cx, arg);
				code.get().add_string(&name);
			}
			Some(arg) => {
				let arg_str = InsnArg::to_jstring(cx, arg);
				let simple_name = cx.body().args[arg].kind.simple_name();
				jthrow!(
					JADX_RUNTIME_EXCEPTION,
					"Unexpected arg type in catch block: {}, class: {}",
					arg_str,
					simple_name
				);
			}
		}
		code.get().add_string(&JStr::from(") {"));

		let handler_offset = ExceptionHandler::get_handler_offset(cx, handler);
		InsnCodeOffset::attach_i_code_writer_int(&mut *code.get(), handler_offset);
		{
			let cxr: &Ctx<'_> = cx;
			let handler_block: Option<BlockId> = ExceptionHandler::get_handler_block(cxr, handler);
			add_code_comments(&*cxr.root, code, self.insn_gen.mth, handler_block.map(|b| &cxr.body().blocks[b]));
		}

		self.make_region_indent(cx, code, Container::AbstractRegion(region))?;
		Ok(())
	}
}

/// Call-site adapter only (no logic of its own) for Java `CodeGenUtils.addCodeComments(code, mth,
/// node)` as called from this class: resolves `parent` to the generator's `MethodNode` (its embedded
/// `NotificationAttrNode`) and calls the ported `code_gen_utils` function. The `code.get()` guard is
/// held only across that call, which touches nothing but `code`.
fn add_code_comments<N: IAttributeNode + 'static>(
	root: &RootNode,
	code: &Shared<dyn ICodeWriter>,
	mth: MethodId,
	node: Option<&N>,
) {
	let parent = &root.arenas.methods[mth].notification_attr_node;
	code_gen_utils::add_code_comments_i_code_writer_notification_attr_node_i_attribute_node(root, &mut *code.get(), parent, node);
}

// The three helpers below are IContainer / IAttributeNode dispatch on the `Container` ref-enum.
// i_container.rs / i_block.rs do not provide them yet; they belong there (guide gap), and this
// file switches to them once they exist.

/// Java `IBlock` -> `IContainer` widening (`IBlock extends IContainer`).
fn block_as_container(block: BlockRef) -> Container {
	match block {
		BlockRef::BlockNode(b) => Container::BlockNode(b),
		BlockRef::InsnContainer(c) => Container::InsnContainer(c),
	}
}

/// Java `container.contains(AFlag)`: `IAttributeNode.contains` on the resolved implementor
/// (`BlockNode`, `InsnContainer` or a region kind).
fn container_contains_a_flag(cx: &Ctx<'_>, container: Container, flag: AFlag) -> bool {
	match container {
		Container::BlockNode(block) => cx.body().blocks[block].contains_a_flag(flag),
		Container::InsnContainer(insn_container) => cx.body().insn_containers[insn_container].contains_a_flag(flag),
		Container::AbstractRegion(region) => cx.body().regions[region].contains_a_flag(flag),
	}
}

/// Java `container.get(AType<T>)`: `IAttributeNode.get` on the resolved implementor.
fn container_get<T: Attr>(cx: &Ctx<'_>, container: Container, type_: &AttrTypeKey) -> Option<AttrRef<T>> {
	match container {
		Container::BlockNode(block) => cx.body().blocks[block].get::<T>(type_),
		Container::InsnContainer(insn_container) => cx.body().insn_containers[insn_container].get::<T>(type_),
		Container::AbstractRegion(region) => cx.body().regions[region].get::<T>(type_),
	}
}
