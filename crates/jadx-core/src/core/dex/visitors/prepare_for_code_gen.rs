// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/PrepareForCodeGen.java

use jadx_input_api::api::plugins::input::data::annotations::annotation_visibility::AnnotationVisibility;
use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;
use jadx_input_api::api::plugins::input::data::attributes::types::annotations_attr::AnnotationsAttr;

use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::attributes::nodes::declare_variables_attr::DeclareVariablesAttr;
use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
use crate::core::dex::info::field_info;
use crate::core::dex::instructions::arith_node::ArithNode;
use crate::core::dex::instructions::arith_op::ArithOp;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg::{self, InsnArg};
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::register_arg::{RegisterArg, RegisterArgKey};
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::mods::constructor_insn::ConstructorInsn;
use crate::core::dex::instructions::mods::ternary_insn::TernaryInsn;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::insn_container::InsnContainer;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::regions::conditions::if_condition::IfCondition;
use crate::core::dex::regions::region::Region;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::utils::block_utils;
use crate::core::utils::insn_list;
use crate::core::utils::block_utils::LiveWalk;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, AttrRef, BlockId, ClassId, CondId, InsnId, MethodId};
use crate::java::util::HashSet;
use crate::java::{JList, JResult, JStr, JStrBuilder};

/// Java annotation on the class:
/// `@JadxVisitor(name = "PrepareForCodeGen", desc = "Prepare instructions for code generation pass",
/// runAfter = { CodeShrinkVisitor.class, ClassModifier.class, ProcessVariables.class })`.
/// Pass ordering depends on `runAfter`: this pass must run just before CodeGen.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { CodeShrinkVisitor.class, ClassModifier.class, ProcessVariables.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.shrink.CodeShrinkVisitor"),
		crate::java::JClass::of("jadx.core.dex.visitors.ClassModifier"),
		crate::java::JClass::of("jadx.core.dex.visitors.regions.variables.ProcessVariables"),
	];
	JadxVisitor::new(JStr::from("PrepareForCodeGen"), JStr::from("Prepare instructions for code generation pass"))
		.with_run_after(RUN_AFTER)
}

/// Prepare instructions for code generation pass,
/// most of this modification breaks register dependencies,
/// so this pass must be just before CodeGen.
///
/// Java `public class PrepareForCodeGen extends AbstractVisitor` (stateless).
pub struct PrepareForCodeGen;

crate::java_object!(PrepareForCodeGen, "jadx.core.dex.visitors.PrepareForCodeGen");

impl PrepareForCodeGen {
	pub fn new() -> PrepareForCodeGen {
		PrepareForCodeGen
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for PrepareForCodeGen {
	fn default() -> Self {
		Self::new()
	}
}

impl IDexTreeVisitor for PrepareForCodeGen {
	/// Java `@Override public String getName()`.
	fn get_name(&self) -> JStr {
		JStr::from("PrepareForCodeGen")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		Ok(())
	}

	/// Java `@Override public boolean visit(ClassNode cls) throws JadxException`.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		// JAVA: cls.root().getArgs().isDebugInfo()
		if cx.root.get_args().is_debug_info() {
			self.set_class_source_line(&mut *cx.root, cls);
		}
		self.collect_fields_usage_in_annotations_class_node(cx, cls);
		Ok(true)
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if MethodNode::is_no_code(&*cx.root, mth) {
			return Ok(());
		}
		// JAVA: for (BlockNode block : mth.getBasicBlocks()) — the block list is not modified by the
		// loop body (only block instruction lists and insn args are), so a snapshot is equivalent.
		// live list walked by index, not copied (24f C1): the body doesn't change it
		let mut w_block = LiveWalk::new();
		while let Some(block) = w_block.next(MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()")) {
			if cx.body().blocks[block].contains_a_flag(AFlag::DONT_GENERATE) {
				continue;
			}
			remove_instructions(cx, block);
			check_inline(cx, block);
			remove_parenthesis_block_node(cx, block);
			modify_arith(cx, block);
			check_const_usage(cx, block);
			self.add_null_casts(cx, mth, block);
		}
		self.move_constructor_in_constructor(cx, mth);
		self.collect_fields_usage_in_annotations_method_node_attr_node(&mut *cx.root, mth, CodeNodeRef::Method(mth));
		Ok(())
	}
}

/// Java `private static void removeInstructions(BlockNode block)`.
/// `Iterator.remove()` on the live list → explicit index cursor (the body only reads otherwise).
fn remove_instructions(cx: &mut Ctx<'_>, block: BlockId) {
	let mut i: usize = 0;
	while i < BlockNode::get_instructions(cx, block).len() {
		let insn: InsnId = BlockNode::get_instructions(cx, block)[i];
		let mut remove = false;
		match InsnNode::get_type(cx, insn) {
			InsnType::NOP | InsnType::MONITOR_ENTER | InsnType::MONITOR_EXIT | InsnType::MOVE_EXCEPTION => {
				remove = true;
			}

			InsnType::CONSTRUCTOR => {
				// JAVA: ConstructorInsn co = (ConstructorInsn) insn; — same InsnId.
				let co = insn;
				if ConstructorInsn::is_self(cx, co) {
					remove = true;
				}
			}

			InsnType::MOVE => {
				// remove redundant moves: unused result and same args names (a = a;)
				let result = InsnNode::get_result(cx, insn).expect("NPE: insn.getResult()");
				let s_var = RegisterArg::get_s_var(cx, result).expect("NPE: result.getSVar()");
				if SSAVar::get_use_count(cx, s_var) == 0 && {
					let arg0 = InsnNode::get_arg(cx, insn, 0);
					RegisterArg::is_name_equals(cx, result, arg0)
				} {
					remove = true;
				}
			}

			_ => {}
		}
		if remove {
			// JAVA: it.remove();
			BlockNode::get_instructions_mut(cx, block).remove_at(i);
		} else {
			i += 1;
		}
	}
}

/// Java `private static void checkInline(BlockNode block)`.
fn check_inline(cx: &mut Ctx<'_>, block: BlockId) {
	// JAVA: List<InsnNode> list = block.getInstructions(); re-read from the block each step.
	let mut i: usize = 0;
	while i < BlockNode::get_instructions(cx, block).len() {
		let insn: InsnId = BlockNode::get_instructions(cx, block)[i];
		// replace 'move' with inner wrapped instruction
		if InsnNode::get_type(cx, insn) == InsnType::MOVE && {
			let arg0 = InsnNode::get_arg(cx, insn, 0);
			InsnArg::is_insn_wrap(cx, arg0)
		} {
			let arg0 = InsnNode::get_arg(cx, insn, 0);
			let wrap_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, arg0);
			let result = InsnNode::get_result(cx, insn);
			InsnNode::set_result(cx, wrap_insn, result);
			InsnNode::copy_attributes_from_insn_node(cx, wrap_insn, insn);
			// JAVA: list.set(i, wrapInsn);
			BlockNode::get_instructions_mut(cx, block).set(i, wrap_insn);
		}
		i += 1;
	}
}

/// Add explicit type for non int constants
///
/// Java `private static void checkConstUsage(BlockNode block)`.
fn check_const_usage(cx: &mut Ctx<'_>, block: BlockId) {
	// JAVA: for-each over block.getInstructions(); the body never modifies the list.
	// live list walked by index, not copied (24f C1): the body doesn't change it
	let mut w_block_insn = LiveWalk::new();
	while let Some(block_insn) = w_block_insn.next(BlockNode::get_instructions(cx, block)) {
		InsnNode::visit_insns_consumer(cx, block_insn, &mut |cx: &mut Ctx<'_>, insn: InsnId| {
			if forbid_explicit_type(InsnNode::get_type(cx, insn)) {
				return;
			}
			// JAVA: for-each over insn.getArguments(); the body only adds flags to the args.
			// live list walked by index, not copied (24f C1): the body doesn't change it
			let mut w_arg = LiveWalk::new();
			while let Some(arg) = w_arg.next(InsnNode::get_arguments(cx, insn)) {
				// JAVA: arg.getType() != ArgType.INT — reference comparison (null != INT).
				if InsnArg::is_literal(cx, arg)
					&& !InsnArg::get_type(cx, arg).is_some_and(|t| ArgType::same(&t, &arg_type::INT))
				{
					cx.body_mut().args[arg].add_a_flag(AFlag::EXPLICIT_PRIMITIVE_TYPE);
				}
			}
		});
	}
}

/// Java `private static boolean forbidExplicitType(InsnType type)`.
fn forbid_explicit_type(type_: InsnType) -> bool {
	match type_ {
		InsnType::CONST
		| InsnType::CAST
		| InsnType::IF
		| InsnType::FILLED_NEW_ARRAY
		| InsnType::APUT
		| InsnType::ARITH => true,
		_ => false,
	}
}

/// Java `private static void removeParenthesis(BlockNode block)`.
fn remove_parenthesis_block_node(cx: &mut Ctx<'_>, block: BlockId) {
	// JAVA: for-each over block.getInstructions(); the body never modifies the list.
	// live list walked by index, not copied (24f C1): the body doesn't change it
	let mut w_insn = LiveWalk::new();
	while let Some(insn) = w_insn.next(BlockNode::get_instructions(cx, block)) {
		remove_parenthesis_insn_node(cx, insn);
	}
}

/// Remove parenthesis for wrapped insn in arith '+' or '-'
/// ('(a + b) +c' => 'a + b + c')
///
/// Java `private static void removeParenthesis(InsnNode insn)`.
fn remove_parenthesis_insn_node(cx: &mut Ctx<'_>, insn: InsnId) {
	if InsnNode::get_type(cx, insn) == InsnType::ARITH {
		// JAVA: ArithNode arith = (ArithNode) insn; — same InsnId.
		let arith = insn;
		let op: ArithOp = ArithNode::get_op(cx, arith);
		if op == ArithOp::ADD || op == ArithOp::MUL || op == ArithOp::AND || op == ArithOp::OR {
			for i in 0..2 {
				let arg = InsnNode::get_arg(cx, arith, i);
				if InsnArg::is_insn_wrap(cx, arg) {
					let wrap_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, arg);
					// JAVA: ((ArithNode) wrapInsn).getOp() — evaluated only when the type is ARITH.
					if InsnNode::get_type(cx, wrap_insn) == InsnType::ARITH && ArithNode::get_op(cx, wrap_insn) == op {
						cx.body_mut().insns[wrap_insn].add_a_flag(AFlag::DONT_WRAP);
					}
					remove_parenthesis_insn_node(cx, wrap_insn);
				}
			}
		}
	} else {
		if InsnNode::get_type(cx, insn) == InsnType::TERNARY {
			// JAVA: ((TernaryInsn) insn).getCondition()
			let condition = TernaryInsn::get_condition(cx, insn);
			remove_parenthesis_if_condition(cx, condition);
		}
		// JAVA: for-each over insn.getArguments(); the body does not modify this insn's args.
		// live list walked by index, not copied (24f C1): the body doesn't change it
		let mut w_arg = LiveWalk::new();
		while let Some(arg) = w_arg.next(InsnNode::get_arguments(cx, insn)) {
			if InsnArg::is_insn_wrap(cx, arg) {
				let wrap_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, arg);
				remove_parenthesis_insn_node(cx, wrap_insn);
			}
		}
	}
}

/// Java `private static void removeParenthesis(IfCondition cond)`.
fn remove_parenthesis_if_condition(cx: &mut Ctx<'_>, cond: CondId) {
	let mode = IfCondition::get_mode(cx, cond);
	// JAVA: for-each over cond.getArgs(); the body only adds flags to the children.
	// live list walked by index, not copied (24f C1): the body doesn't change it
	let mut w_c = LiveWalk::new();
	while let Some(c) = w_c.next(IfCondition::get_args(cx, cond)) {
		if IfCondition::get_mode(cx, c) == mode {
			cx.body_mut().conds[c].add_a_flag(AFlag::DONT_WRAP);
		}
	}
}

/// Replace arithmetic operation with short form
/// ('a = a + 2' => 'a += 2')
///
/// Java `private static void modifyArith(BlockNode block)`.
fn modify_arith(cx: &mut Ctx<'_>, block: BlockId) {
	// JAVA: for-each over block.getInstructions(); the body never modifies the list.
	// live list walked by index, not copied (24f C1): the body doesn't change it
	let mut w_insn = LiveWalk::new();
	while let Some(insn) = w_insn.next(BlockNode::get_instructions(cx, block)) {
		if InsnNode::get_type(cx, insn) == InsnType::ARITH
			&& !cx.body().insns[insn].contains_a_flag(AFlag::ARITH_ONEARG)
			&& !cx.body().insns[insn].contains_a_flag(AFlag::DECLARE_VAR)
		{
			let res = InsnNode::get_result(cx, insn);
			let arg = InsnNode::get_arg(cx, insn, 0);
			let mut replace = false;
			// JAVA: res.equals(arg) — NPE when res is null.
			let res_arg = res.expect("NPE: insn.getResult()");
			if RegisterArg::java_equals(cx, res_arg, arg) {
				replace = true;
			} else if InsnArg::is_register(cx, arg) {
				// JAVA: RegisterArg regArg = (RegisterArg) arg; — same ArgId.
				let reg_arg = arg;
				replace = RegisterArg::same_code_var(cx, res_arg, reg_arg);
			}
			if replace {
				InsnNode::set_result(cx, insn, None);
				cx.body_mut().insns[insn].add_a_flag(AFlag::ARITH_ONEARG);
			}
		}
	}
}

impl PrepareForCodeGen {
	/// Check that 'super' or 'this' call in constructor is a first instruction.
	/// Otherwise, move to the top and add a warning.
	///
	/// Java `private void moveConstructorInConstructor(MethodNode mth)`.
	fn move_constructor_in_constructor(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		if !MethodNode::is_constructor(&*cx.root, mth) {
			return;
		}
		let ctr_insn: Option<InsnId> = self.search_constructor_call(cx, mth);
		let ctr_insn = match ctr_insn {
			None => return,
			Some(c) if cx.body().insns[c].contains_a_flag(AFlag::DONT_GENERATE) => return,
			Some(c) => c,
		};
		let first_insn = block_utils::is_first_insn(cx, mth, ctr_insn);
		// JAVA: mth.getRegion().get(AType.DECLARE_VARIABLES) — NPE when the region is null.
		let region = MethodNode::get_region(cx, mth).expect("NPE: mth.getRegion()");
		let decl_vars_attr: Option<AttrRef<DeclareVariablesAttr>> =
			cx.body().regions[region].get::<DeclareVariablesAttr>(&a_type::DECLARE_VARIABLES);
		if first_insn && decl_vars_attr.is_none() {
			// move not needed
			return;
		}
		// JAVA: ctrInsn.getCallType().toString().toLowerCase() — enum toString() is name(); the
		// constant names are ASCII, so ASCII lower-casing is exact.
		let call_type: JStr = JStr::from(
			ConstructorInsn::get_call_type(cx, ctr_insn).name().to_ascii_lowercase().as_str(),
		);
		let block_by_insn: Option<BlockId> =
			block_utils::get_block_by_insn_method_node_insn_node(cx, mth, Some(ctr_insn));
		let block_by_insn = match block_by_insn {
			Some(b) => b,
			None => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Failed to move ");
				msg.append(&call_type);
				msg.append_str(" instruction to top");
				// JAVA: mth.addWarn(..) (NotificationAttrNode.addWarn, MethodNode has no forwarder)
				NotificationAttrNode::add_warn(&mut *cx.root, mth, msg.build());
				return;
			}
		};

		if !first_insn {
			// JAVA: Set<RegisterArg> regArgs = new HashSet<>(); keyed by RegisterArg.equals/hashCode.
			// The args' sVars are not reassigned while keyed (read-only section).
			let mut collected: JList<_> = JList::new();
			InsnNode::get_register_args(cx, ctr_insn, &mut collected);
			let mut reg_args: HashSet<RegisterArgKey> = HashSet::new();
			for &reg in collected.iter() {
				reg_args.add(RegisterArgKey::of(cx, reg));
			}
			// JAVA: regArgs.remove(mth.getThisArg()) — remove(null) is a no-op.
			if let Some(this_arg) = MethodNode::get_this_arg(cx, mth) {
				reg_args.remove(&RegisterArgKey::of(cx, this_arg));
			}
			let arg_regs: Vec<_> = MethodNode::get_arg_regs(cx, mth).to_vec();
			for a in arg_regs {
				reg_args.remove(&RegisterArgKey::of(cx, a));
			}
			if !reg_args.is_empty() {
				// JAVA: mth.addWarnComment(..) (NotificationAttrNode.addWarnComment)
				cx.root.arenas.methods[mth]
					.notification_attr_node
					.add_warn_comment_string(JStr::from("Illegal instructions before constructor call"));
				return;
			}
			let mut msg = JStrBuilder::new();
			msg.append_str("'");
			msg.append(&call_type);
			msg.append_str("' call moved to the top of the method (can break code semantics)");
			cx.root.arenas.methods[mth].notification_attr_node.add_warn_comment_string(msg.build());
		}

		// move confirmed
		insn_list::remove_block_node_insn_node(cx, block_by_insn, ctr_insn);
		let container = InsnContainer::new_insn_node(cx, ctr_insn);
		Region::get_sub_blocks_mut(cx, region).insert(0, Container::InsnContainer(container));
	}

	/// Java `private @Nullable ConstructorInsn searchConstructorCall(MethodNode mth)`.
	fn search_constructor_call(&self, cx: &Ctx<'_>, mth: MethodId) -> Option<InsnId> {
		let blocks = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()");
		for &block in blocks {
			for &insn in BlockNode::get_instructions(cx, block).iter() {
				if InsnNode::get_type(cx, insn) == InsnType::CONSTRUCTOR {
					// JAVA: ConstructorInsn ctrInsn = (ConstructorInsn) insn; — same InsnId.
					let ctr_insn = insn;
					if ConstructorInsn::is_super(cx, ctr_insn) || ConstructorInsn::is_this(cx, ctr_insn) {
						return Some(ctr_insn);
					}
					return None;
				}
			}
		}
		None
	}

	/// Use source line from top method
	///
	/// Java `private void setClassSourceLine(ClassNode cls)`.
	fn set_class_source_line(&self, root: &mut RootNode, cls: ClassId) {
		// JAVA: for-each over cls.getInnerClasses(); the recursion does not modify the list.
		let inner: Vec<ClassId> = ClassNode::get_inner_classes(&*root, cls).to_vec();
		for inner_class in inner {
			self.set_class_source_line(root, inner_class);
		}
		// JAVA: Stream.of(cls.getMethods(), cls.getInnerClasses(), cls.getFields()).flatMap(..)
		//   .filter(!DONT_GENERATE).filter(sourceLine != 0).mapToInt(getSourceLine).min().orElse(0)
		let mut min: Option<i32> = None;
		let mut accept = |dont_generate: bool, line: i32| {
			if !dont_generate && line != 0 {
				min = Some(match min {
					Some(m) if m <= line => m,
					_ => line,
				});
			}
		};
		for &m in ClassNode::get_methods(&*root, cls).iter() {
			let node = &root.arenas.methods[m];
			accept(node.contains_a_flag(AFlag::DONT_GENERATE), node.get_source_line());
		}
		for &c in ClassNode::get_inner_classes(&*root, cls).iter() {
			let node = &root.arenas.classes[c];
			accept(node.contains_a_flag(AFlag::DONT_GENERATE), node.get_source_line());
		}
		for &f in ClassNode::get_fields(&*root, cls).iter() {
			let node = &root.arenas.fields[f];
			accept(node.contains_a_flag(AFlag::DONT_GENERATE), node.get_source_line());
		}
		let min_line: i32 = min.unwrap_or(0);
		if min_line != 0 {
			root.arenas.classes[cls].set_source_line(min_line.wrapping_sub(1));
		}
	}

	/// Java `private void collectFieldsUsageInAnnotations(ClassNode cls)`.
	/// Takes `cx` because `getDefaultConstructor` reads method bodies (`isDefaultConstructor`).
	fn collect_fields_usage_in_annotations_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) {
		let mut use_mth: Option<MethodId> = ClassNode::get_default_constructor(&*cx, cls);
		if use_mth.is_none() && !ClassNode::get_methods(&*cx.root, cls).is_empty() {
			use_mth = Some(ClassNode::get_methods(&*cx.root, cls)[0]);
		}
		let root: &mut RootNode = &mut *cx.root;
		let use_mth = match use_mth {
			Some(m) => m,
			None => return,
		};
		self.collect_fields_usage_in_annotations_method_node_attr_node(root, use_mth, CodeNodeRef::Class(cls));
		let final_use_mth = use_mth;
		// JAVA: cls.getFields().forEach(..); the body does not modify the field list.
		let fields: Vec<_> = ClassNode::get_fields(&*root, cls).to_vec();
		for f in fields {
			self.collect_fields_usage_in_annotations_method_node_attr_node(root, final_use_mth, CodeNodeRef::Field(f));
		}
	}

	/// Java `private void collectFieldsUsageInAnnotations(MethodNode mth, AttrNode attrNode)`.
	/// `attrNode` is always a root node addressed by ID: the only callers pass a `ClassNode` or a
	/// `FieldNode` (Java `AttrNode` has no Rust type in TYPES.tsv; `CodeNodeRef` is reused as the ID
	/// sum, so the `Var` arm below is unreachable from the Java callers).
	fn collect_fields_usage_in_annotations_method_node_attr_node(
		&self,
		root: &mut RootNode,
		mth: MethodId,
		attr_node: CodeNodeRef,
	) {
		let annotations_list: Option<AttrRef<AnnotationsAttr>> = match attr_node {
			CodeNodeRef::Method(m) => root.arenas.methods[m].get::<AnnotationsAttr>(&jadx_attr_type::ANNOTATION_LIST),
			CodeNodeRef::Class(c) => root.arenas.classes[c].get::<AnnotationsAttr>(&jadx_attr_type::ANNOTATION_LIST),
			CodeNodeRef::Field(f) => root.arenas.fields[f].get::<AnnotationsAttr>(&jadx_attr_type::ANNOTATION_LIST),
			CodeNodeRef::Pkg(p) => root.arenas.packages[p].get::<AnnotationsAttr>(&jadx_attr_type::ANNOTATION_LIST),
			CodeNodeRef::Var(_) => panic!("ClassCastException: VarNode cannot be cast to AttrNode"),
		};
		let annotations_list = match annotations_list {
			Some(a) => a,
			None => return,
		};
		// The attribute handle is detached from `root` (shared handle), so the guard does not
		// borrow `root`.
		// Read-only: shared `get_ref` guards (they may nest if a handle is reached again).
		let annotations_guard = annotations_list.get_ref();
		for annotation in annotations_guard.get_all() {
			let annotation = annotation.get_ref();
			if annotation.get_visibility() == Some(AnnotationVisibility::SYSTEM) {
				continue;
			}
			for (_key, value) in annotation.get_values().iter() {
				self.check_encoded_value(root, mth, value);
			}
		}
	}

	/// Java `@SuppressWarnings("unchecked") private void checkEncodedValue(MethodNode mth,
	/// EncodedValue encodedValue)`.
	fn check_encoded_value(&self, root: &mut RootNode, mth: MethodId, encoded_value: &EncodedValue) {
		match encoded_value.get_type() {
			EncodedType::ENCODED_FIELD => {
				let field_data = encoded_value.get_value();
				let field_info = match field_data {
					// JAVA: fieldData instanceof IFieldRef → FieldInfo.fromRef(mth.root(), (IFieldRef) fieldData)
					EncodedVal::Field(field_ref) => {
						let field_ref = field_ref.get_ref();
						field_info::from_ref(root, &*field_ref)
					}
					// JAVA: else fieldInfo = (FieldInfo) fieldData;
					// `ModVisitor.java:335` stores a core `FieldInfo`, carried as
					// `EncodedVal::CoreFieldInfo` (raw `FieldInfoId` index; OWNERSHIP.tsv
					// EncodedValue.value `IFieldRef|FieldInfoId`).
					EncodedVal::CoreFieldInfo(idx) => crate::ir::FieldInfoId(*idx),
					_ => panic!("ClassCastException: EncodedValue value cannot be cast to FieldInfo"),
				};
				let field_node = root.resolve_field(field_info);
				if let Some(field_node) = field_node {
					FieldNode::add_use_in(root, field_node, mth);
				}
			}

			EncodedType::ENCODED_ANNOTATION => {
				// JAVA: IAnnotation annotation = (IAnnotation) encodedValue.getValue();
				let annotation = match encoded_value.get_value() {
					EncodedVal::Annotation(a) => a.clone(),
					_ => panic!("ClassCastException: EncodedValue value cannot be cast to IAnnotation"),
				};
				let annotation = annotation.get_ref();
				for (_k, v) in annotation.get_values().iter() {
					self.check_encoded_value(root, mth, v);
				}
			}

			EncodedType::ENCODED_ARRAY => {
				// JAVA: List<EncodedValue> valueList = (List<EncodedValue>) encodedValue.getValue();
				let value_list = match encoded_value.get_value() {
					EncodedVal::Array(l) => l,
					_ => panic!("ClassCastException: EncodedValue value cannot be cast to List"),
				};
				for v in value_list.iter() {
					self.check_encoded_value(root, mth, v);
				}
			}

			_ => {}
		}
	}

	/// Java `private void addNullCasts(MethodNode mth, BlockNode block)`.
	fn add_null_casts(&self, cx: &mut Ctx<'_>, mth: MethodId, block: BlockId) {
		// JAVA: for-each over block.getInstructions(); verifyNullCast only rewrites insn args.
		// live list walked by index, not copied (24f C1): the body doesn't change it
		let mut w_insn = LiveWalk::new();
		while let Some(insn) = w_insn.next(BlockNode::get_instructions(cx, block)) {
			match InsnNode::get_type(cx, insn) {
				InsnType::INVOKE => {
					// JAVA: ((InvokeNode) insn).getInstanceArg()
					let instance_arg = InvokeNode::get_instance_arg(cx, insn);
					self.verify_null_cast(cx, mth, instance_arg);
				}

				InsnType::ARRAY_LENGTH => {
					let arg0 = InsnNode::get_arg(cx, insn, 0);
					self.verify_null_cast(cx, mth, Some(arg0));
				}

				_ => {}
			}
		}
	}

	/// Java `private void verifyNullCast(MethodNode mth, InsnArg arg)`.
	fn verify_null_cast(&self, cx: &mut Ctx<'_>, mth: MethodId, arg: Option<ArgId>) {
		if let Some(arg) = arg {
			if InsnArg::is_zero_const(cx, arg) {
				let cast_type: Option<ArgType> = InsnArg::get_type(cx, arg);
				// JAVA: castType null unreachable — isZeroConst() holds only for LiteralArg (constructor
				// always sets the type) or InsnWrapArg (constructor falls back to ArgType.UNKNOWN).
				let index = InsnIndex::Type(
					cast_type.clone().expect("NPE: PrepareForCodeGen.java:401: arg.getType()"),
				);
				let cast_insn: InsnId = IndexInsnNode::new(cx, InsnType::CAST, index, 1);
				let lit = insn_arg::lit_long_arg_type(cx, 0, cast_type);
				InsnNode::add_arg(cx, cast_insn, lit);
				InsnArg::wrap_instruction_method_node_insn_node(cx, arg, mth, cast_insn);
			}
		}
	}
}
