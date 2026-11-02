// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/debuginfo/DebugInfoApplyVisitor.java

use jadx_input_api::api::plugins::input::data::access_flags;
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;
use jadx_input_api::api::plugins::input::data::attributes::types::method_parameters_attr::MethodParametersAttr;
use jadx_input_api::api::plugins::input::data::i_local_var::ILocalVar;

use crate::core::consts;
use crate::core::deobf::name_mapper;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::attributes::nodes::local_vars_debug_info_attr::LocalVarsDebugInfoAttr;
use crate::core::dex::attributes::nodes::reg_debug_info_attr::RegDebugInfoAttr;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::named_arg::NamedArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::nodes::i_block::BlockRef;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::debuginfo::debug_info_attach_visitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::typeinference::type_update::TypeUpdate;
use crate::core::dex::visitors::typeinference::type_update_result::TypeUpdateResult;
use crate::core::utils::block_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, AttrRef, BlockId, ClassId, CodeVarId, InsnId, MethodId, SsaVarId};
use crate::java::exceptions::{java_try, JResult, EXCEPTION};
use crate::java::util::HashSet;
use crate::java::{JStr, JStrBuilder};

/// Java:
/// ```java
/// @JadxVisitor(
/// 		name = "Debug Info Apply",
/// 		desc = "Apply debug info to registers (type and names)",
/// 		runAfter = {
/// 				SSATransform.class,
/// 				TypeInferenceVisitor.class
/// 		}
/// )
/// ```
pub const JADX_VISITOR_NAME: &str = "Debug Info Apply";
pub const JADX_VISITOR_DESC: &str = "Apply debug info to registers (type and names)";
// JAVA: runAfter = { SSATransform.class, TypeInferenceVisitor.class } (visitor ordering metadata; see jadx_visitor.rs).

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(DebugInfoApplyVisitor.class);
// -> `tracing` macros.

/// Java `public class DebugInfoApplyVisitor extends AbstractVisitor`.
///
/// Value class (TYPES.tsv scope `value`, identity equality): no fields, no `PartialEq`.
pub struct DebugInfoApplyVisitor;

crate::java_object!(DebugInfoApplyVisitor, "jadx.core.dex.visitors.debuginfo.DebugInfoApplyVisitor");

impl DebugInfoApplyVisitor {
	/// Implicit default constructor.
	pub fn new() -> DebugInfoApplyVisitor {
		DebugInfoApplyVisitor
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`
	/// (OVERLOADS.tsv: `visit_method_node`).
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		match java_try(|| {
			if cx.root.arenas.methods[mth].contains_i_jadx_attr_type(&a_type::LOCAL_VARS_DEBUG_INFO) {
				apply_debug_info_method_node(cx, mth);
				cx.root.arenas.methods[mth].remove_i_jadx_attr_type(&a_type::LOCAL_VARS_DEBUG_INFO);
			}
			self.process_method_parameters_attribute(cx, mth);
			Ok(())
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				MethodNode::add_warn_comment_string_throwable(
					&mut *cx.root,
					mth,
					JStr::from("Failed to apply debug info"),
					e,
				);
			}
			// not an Exception (an Error): unchecked, propagate
			Err(e) => return e.rethrow(),
		}
		Ok(())
	}

	/// Java `private void processMethodParametersAttribute(MethodNode mth)`.
	fn process_method_parameters_attribute(&self, cx: &mut Ctx<'_>, mth: MethodId) {
		let parameters_attr: Option<AttrRef<MethodParametersAttr>> =
			cx.root.arenas.methods[mth].get::<MethodParametersAttr>(&jadx_attr_type::METHOD_PARAMETERS);
		let parameters_attr: AttrRef<MethodParametersAttr> = match parameters_attr {
			None => return,
			Some(a) => a,
		};
		match java_try(|| {
			// JAVA: List<MethodParametersAttr.Info> params = parametersAttr.getList(); the list is
			// final and never mutated, so (name, accFlags) pairs are read out up front instead of
			// holding the attribute's lock across calls.
			let params: Vec<(Option<JStr>, i32)> = parameters_attr
				.get()
				.get_list()
				.iter()
				.map(|info| (info.get_name().cloned(), info.get_acc_flags()))
				.collect();
			let mth_info = MethodNode::get_method_info(&*cx.root, mth);
			if params.len() as i32 != MethodInfo::get_args_count(&*cx.root, mth_info) {
				return Ok(());
			}
			let mut i: usize = 0;
			// JAVA: for-each over mth.getArgRegs(); the body does not modify the list.
			let arg_regs: Vec<ArgId> = MethodNode::get_arg_regs(cx, mth).to_vec();
			for mth_arg in arg_regs {
				// Java: params.get(i++) -> IndexOutOfBoundsException if out of range.
				let (name, acc_flags): (Option<JStr>, i32) = params[i].clone();
				i += 1;
				// JAVA: NameMapper.isValidAndPrintable(null) is false, so a null name is skipped.
				if let Some(name) = name.filter(|n| name_mapper::is_valid_and_printable(n)) {
					let s_var: SsaVarId = RegisterArg::get_s_var(cx, mth_arg).expect("NPE: mthArg.getSVar()");
					let code_var: CodeVarId = SSAVar::get_code_var(cx, s_var);
					CodeVar::set_name(cx, code_var, Some(name));
					if access_flags::has_flag(acc_flags, access_flags::FINAL) {
						CodeVar::set_final(cx, code_var, true);
					}
				}
			}
			Ok(())
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				// JAVA: "..." + parametersAttr.getList() -> List.toString of Info elements.
				let mut msg = JStrBuilder::new();
				msg.append_str("Failed to process method parameters attribute: ");
				msg.append_str("[");
				{
					let attr = parameters_attr.get();
					for (idx, info) in attr.get_list().iter().enumerate() {
						if idx != 0 {
							msg.append_str(", ");
						}
						msg.append(&info.to_jstring());
					}
				}
				msg.append_str("]");
				MethodNode::add_warn_comment_string_throwable(&mut *cx.root, mth, msg.build(), e);
			}
			// not an Exception (an Error): unchecked, propagate
			Err(e) => crate::java::exceptions::throw(e),
		}
	}

	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from("DebugInfoApplyVisitor")
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

/// Java `private static void applyDebugInfo(MethodNode mth)`
/// (OVERLOADS.tsv: `apply_debug_info_method_node`).
fn apply_debug_info_method_node(cx: &mut Ctx<'_>, mth: MethodId) {
	if consts::DEBUG_TYPE_INFERENCE {
		tracing::info!("Apply debug info for method: {}", MethodNode::to_jstring(&*cx.root, mth));
	}
	// JAVA: mth.getSVars().forEach(..); applying debug info only updates types/names, the sVars
	// list itself is not modified.
	let s_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
	for ssa_var in s_vars {
		search_and_apply_var_debug_info(cx, mth, ssa_var);
	}

	fix_lines_for_return(cx, mth);
	fix_names_for_phi_insns(cx, mth);
}

/// Java `private static void searchAndApplyVarDebugInfo(MethodNode mth, SSAVar ssaVar)`.
fn search_and_apply_var_debug_info(cx: &mut Ctx<'_>, mth: MethodId, ssa_var: SsaVarId) {
	let assign: ArgId = SSAVar::get_assign(cx, ssa_var);
	if apply_debug_info_method_node_ssa_var_register_arg(cx, mth, ssa_var, assign) {
		return;
	}
	// JAVA: for-each over ssaVar.getUseList(); the body does not modify the list.
	let use_list: Vec<ArgId> = SSAVar::get_use_list(cx, ssa_var).to_vec();
	for use_arg in use_list {
		if apply_debug_info_method_node_ssa_var_register_arg(cx, mth, ssa_var, use_arg) {
			return;
		}
	}
	search_debug_info_by_offset(cx, mth, ssa_var);
}

/// Java `private static void searchDebugInfoByOffset(MethodNode mth, SSAVar ssaVar)`.
fn search_debug_info_by_offset(cx: &mut Ctx<'_>, mth: MethodId, ssa_var: SsaVarId) {
	let debug_info_attr: Option<AttrRef<LocalVarsDebugInfoAttr>> =
		cx.root.arenas.methods[mth].get::<LocalVarsDebugInfoAttr>(&a_type::LOCAL_VARS_DEBUG_INFO);
	let debug_info_attr: AttrRef<LocalVarsDebugInfoAttr> = match debug_info_attr {
		None => return,
		Some(a) => a,
	};
	let max: Option<i32> = SSAVar::get_use_list(cx, ssa_var)
		.iter()
		.map(|arg| get_insn_offset_by_arg(cx, Some(*arg)))
		.max();
	let max: i32 = match max {
		None => return,
		Some(m) => m,
	};
	let start_offset: i32 = get_insn_offset_by_arg(cx, Some(SSAVar::get_assign(cx, ssa_var)));
	let end_offset: i32 = max;
	let reg_num: i32 = SSAVar::get_reg_num(cx, ssa_var);
	// JAVA: for-each over debugInfoAttr.getLocalVars() (immutable list). The attribute lock is held
	// only while reading one local var and computing its type (getVarType touches the method's
	// comments, never this attribute); it is released before applyDebugInfo.
	let count: usize = debug_info_attr.get().get_local_vars().len();
	for idx in 0..count {
		let found: Option<(ArgType, Option<JStr>)> = {
			let attr = debug_info_attr.get();
			let local_var: &dyn ILocalVar = attr.get_local_vars()[idx].as_ref();
			if local_var.get_reg_num() == reg_num {
				let start_addr: i32 = local_var.get_start_offset();
				let end_addr: i32 = local_var.get_end_offset();
				if is_inside(start_offset, start_addr, end_addr) || is_inside(end_offset, start_addr, end_addr) {
					if consts::DEBUG_TYPE_INFERENCE {
						tracing::debug!(
							"Apply debug info by offset for: {} to {}",
							SSAVar::to_jstring(cx, ssa_var),
							local_var.to_jstring()
						);
					}
					let type_: ArgType = debug_info_attach_visitor::get_var_type(&mut *cx.root, mth, local_var);
					// OWNERSHIP: ILocalVar.getName() (DexLocalVar.name) is Option<JStr>: real null
					// for DBG_START_LOCAL with no name (resolved question 14c).
					Some((type_, local_var.get_name().cloned()))
				} else {
					None
				}
			} else {
				None
			}
		};
		if let Some((type_, name)) = found {
			apply_debug_info_method_node_ssa_var_arg_type_string(cx, mth, ssa_var, type_, name);
			break;
		}
	}
}

/// Java `private static boolean isInside(int var, int start, int end)`.
fn is_inside(var: i32, start: i32, end: i32) -> bool {
	start <= var && var <= end
}

/// Java `private static int getInsnOffsetByArg(InsnArg arg)`; `arg` is `None` for Java's null.
fn get_insn_offset_by_arg(cx: &Ctx<'_>, arg: Option<ArgId>) -> i32 {
	if let Some(arg) = arg {
		let insn: Option<InsnId> = InsnArg::get_parent_insn(cx, arg);
		if let Some(insn) = insn {
			return InsnNode::get_offset(cx, insn);
		}
	}
	-1
}

/// Java `public static boolean applyDebugInfo(MethodNode mth, SSAVar ssaVar, RegisterArg arg)`
/// (OVERLOADS.tsv: `apply_debug_info_method_node_ssa_var_register_arg`).
pub fn apply_debug_info_method_node_ssa_var_register_arg(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	ssa_var: SsaVarId,
	arg: ArgId,
) -> bool {
	let debug_info_attr: Option<AttrRef<RegDebugInfoAttr>> =
		cx.body().args[arg].typed.attr_node.get::<RegDebugInfoAttr>(&a_type::REG_DEBUG_INFO);
	let debug_info_attr: AttrRef<RegDebugInfoAttr> = match debug_info_attr {
		None => return false,
		Some(a) => a,
	};
	// OWNERSHIP: RegDebugInfoAttr.name is Option<JStr> (real null, DebugInfoAttachVisitor.java:110).
	let (reg_type, name): (ArgType, Option<JStr>) = {
		let attr = debug_info_attr.get();
		(attr.get_reg_type(), attr.get_name().cloned())
	};
	apply_debug_info_method_node_ssa_var_arg_type_string(cx, mth, ssa_var, reg_type, name)
}

/// Java `public static boolean applyDebugInfo(MethodNode mth, SSAVar ssaVar, ArgType type,
/// String varName)` (OVERLOADS.tsv: `apply_debug_info_method_node_ssa_var_arg_type_string`).
/// `var_name` is `None` where Java passes null (`RegisterArg.getName()` in `fixLinesForReturn`,
/// `ILocalVar.getName()` / `RegDebugInfoAttr.getName()` for unnamed debug locals).
pub fn apply_debug_info_method_node_ssa_var_arg_type_string(
	cx: &mut Ctx<'_>,
	mth: MethodId,
	ssa_var: SsaVarId,
	type_: ArgType,
	var_name: Option<JStr>,
) -> bool {
	// JAVA: mth.root().getTypeUpdate() — shared TypeUpdate object; cloned handle (see type_update.rs).
	let type_update: TypeUpdate = MethodNode::root(&*cx.root, mth).get_type_update().clone();
	let result: TypeUpdateResult = type_update.apply_debug_info(cx, mth, ssa_var, &type_);
	if result == TypeUpdateResult::REJECT {
		if consts::DEBUG_TYPE_INFERENCE {
			let name_str: JStr = match &var_name {
				Some(n) => n.clone(),
				None => JStr::from("null"),
			};
			tracing::debug!(
				"Reject debug info of type: {} and name: '{}' for {}, mth: {}",
				type_.to_jstring(),
				name_str,
				SSAVar::to_jstring(cx, ssa_var),
				MethodNode::to_jstring(&*cx.root, mth)
			);
		}
		return false;
	}
	// JAVA: NameMapper.isValidAndPrintable(null) is false (notEmpty(null) == false).
	let valid: bool = match &var_name {
		Some(n) => name_mapper::is_valid_and_printable(n),
		None => false,
	};
	if valid {
		SSAVar::set_name(cx, ssa_var, var_name);
	}
	true
}

/// Java `private static void fixLinesForReturn(MethodNode mth)`.
/// Fix debug info for splitter 'return' instructions
fn fix_lines_for_return(cx: &mut Ctx<'_>, mth: MethodId) {
	if MethodNode::is_void_return(&*cx.root, mth) {
		return;
	}
	let mut orig_return: Option<InsnId> = None;
	// JAVA: for-each over mth.getPreExitBlocks(); the body does not modify the list.
	let pre_exit_blocks: Vec<BlockId> = MethodNode::get_pre_exit_blocks(cx, mth).to_vec();
	let mut new_returns: Vec<InsnId> = Vec::with_capacity(pre_exit_blocks.len());
	for exit in pre_exit_blocks {
		let ret: Option<InsnId> = block_utils::get_last_insn(cx, Some(BlockRef::BlockNode(exit)));
		if let Some(ret) = ret {
			if cx.body().insns[ret].contains_a_flag(AFlag::ORIG_RETURN) {
				orig_return = Some(ret);
			} else {
				new_returns.push(ret);
			}
		}
	}
	if let Some(orig_return) = orig_return {
		for ret in new_returns {
			let old_arg: ArgId = InsnNode::get_arg(cx, orig_return, 0);
			let new_arg: ArgId = InsnNode::get_arg(cx, ret, 0);
			if InsnArg::is_register(cx, old_arg) && InsnArg::is_register(cx, new_arg) {
				let old_arg_reg: ArgId = old_arg;
				let new_arg_reg: ArgId = new_arg;
				// JAVA: newArgReg.getSVar() is passed through possibly-null; after SSATransform every
				// RegisterArg in a return insn has an sVar, so null is never produced (resolved question 3).
				let new_s_var: SsaVarId = RegisterArg::get_s_var(cx, new_arg_reg).expect("NPE: newArgReg.getSVar()");
				let old_type: ArgType = RegisterArg::get_type(cx, old_arg_reg);
				let old_name: Option<JStr> = RegisterArg::get_name(cx, old_arg_reg);
				apply_debug_info_method_node_ssa_var_arg_type_string(cx, mth, new_s_var, old_type, old_name);
			}
			let line: i32 = cx.body().insns[orig_return].get_source_line();
			cx.body_mut().insns[ret].set_source_line(line);
		}
	}
}

/// Java `private static void fixNamesForPhiInsns(MethodNode mth)`.
fn fix_names_for_phi_insns(cx: &mut Ctx<'_>, mth: MethodId) {
	// JAVA: mth.getSVars().forEach(..); the body only renames, the sVars list is not modified.
	let s_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
	for ssa_var in s_vars {
		// JAVA: for-each over ssaVar.getUsedInPhi(); the body only renames, the list is not modified.
		let used_in_phi: Vec<InsnId> = SSAVar::get_used_in_phi(cx, ssa_var).to_vec();
		for phi_insn in used_in_phi {
			let args_count: i32 = InsnNode::get_args_count(cx, phi_insn);
			let mut names: HashSet<JStr> = HashSet::with_capacity((1i32.wrapping_add(args_count)) as usize);
			add_arg_name(cx, InsnNode::get_result(cx, phi_insn), &mut names);
			// JAVA: phiInsn.getArguments().forEach(..); read-only.
			let arguments: Vec<ArgId> = InsnNode::get_arguments(cx, phi_insn).to_vec();
			for arg in arguments {
				add_arg_name(cx, Some(arg), &mut names);
			}
			if names.len() == 1 {
				let first: JStr = names.iter().next().expect("NoSuchElementException").clone();
				set_name_for_insn(cx, phi_insn, first);
			} else if names.len() > 1 {
				// JAVA: "..." + names -> AbstractCollection.toString in HashSet iteration order.
				let mut msg = JStrBuilder::new();
				msg.append_str("Different variable names in phi insn: ");
				msg.append_str("[");
				for (idx, n) in names.iter().enumerate() {
					if idx != 0 {
						msg.append_str(", ");
					}
					msg.append(n);
				}
				msg.append_str("]");
				msg.append_str(", use first");
				MethodNode::add_debug_comment(&mut *cx.root, mth, msg.build());
				let first: JStr = names.iter().next().expect("NoSuchElementException").clone();
				set_name_for_insn(cx, phi_insn, first);
			}
		}
	}
}

/// Java `private static void addArgName(InsnArg arg, Set<String> names)`; `arg` is `None` for
/// Java's null (`null instanceof Named` is false).
fn add_arg_name(cx: &Ctx<'_>, arg: Option<ArgId>, names: &mut HashSet<JStr>) {
	let arg: ArgId = match arg {
		None => return,
		Some(a) => a,
	};
	// JAVA: arg instanceof Named -> RegisterArg or NamedArg kind.
	let name: Option<JStr> = match cx.body().args[arg].kind {
		InsnArgKind::RegisterArg(..) => RegisterArg::get_name(cx, arg),
		InsnArgKind::NamedArg(..) => Some(NamedArg::get_name(cx, arg)),
		_ => return,
	};
	if let Some(name) = name {
		names.add(name);
	}
}

/// Java `private static void setNameForInsn(PhiInsn phiInsn, String name)`.
fn set_name_for_insn(cx: &mut Ctx<'_>, phi_insn: InsnId, name: JStr) {
	let result: ArgId = InsnNode::get_result(cx, phi_insn).expect("NPE: phiInsn.getResult()");
	RegisterArg::set_name(cx, result, Some(name.clone()));
	// JAVA: phiInsn.getArguments().forEach(..); renaming does not modify the list.
	let arguments: Vec<ArgId> = InsnNode::get_arguments(cx, phi_insn).to_vec();
	for arg in arguments {
		let is_reg: bool = matches!(cx.body().args[arg].kind, InsnArgKind::RegisterArg(..));
		let is_named: bool = matches!(cx.body().args[arg].kind, InsnArgKind::NamedArg(..));
		if is_reg {
			RegisterArg::set_name(cx, arg, Some(name.clone()));
		} else if is_named {
			NamedArg::set_name(cx, arg, name.clone());
		}
	}
}

impl Default for DebugInfoApplyVisitor {
	fn default() -> Self {
		DebugInfoApplyVisitor::new()
	}
}

impl IDexTreeVisitor for DebugInfoApplyVisitor {
	fn get_name(&self) -> JStr {
		DebugInfoApplyVisitor::get_name(self)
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
		DebugInfoApplyVisitor::visit_method_node(self, cx, mth)
	}
}

/// Java `@JadxVisitor` annotation on the class (elements as quoted in the class doc above);
/// read by `JadxVisitorsOrderTest` (see jadx_visitor.rs).
pub fn jadx_visitor() -> crate::core::dex::visitors::jadx_visitor::JadxVisitor {
	// JAVA: runAfter = { SSATransform.class, TypeInferenceVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.ssa.SSATransform"),
		crate::java::JClass::of("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor"),
	];
	crate::core::dex::visitors::jadx_visitor::JadxVisitor::new(JStr::from(JADX_VISITOR_NAME), JStr::from(JADX_VISITOR_DESC))
		.with_run_after(RUN_AFTER)
}
