// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/InitCodeVariables.java

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::insn_arg::InsnArgKind;
use crate::core::dex::instructions::args::register_arg::{self, RegisterArg};
use crate::core::dex::instructions::args::ssa_var::{SSAVar, SSAVarKey};
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, ClassId, CodeVarId, InsnId, MethodId, SsaVarId};
use crate::java::exceptions::{throw, JResult, JavaThrowable};
use crate::java::util::LinkedHashMap;
use crate::java::{JList, JStr, JStrBuilder};

/// Java `@JadxVisitor(name = "InitCodeVariables", desc = "Initialize code variables",
/// runAfter = SSATransform.class)`.
pub const JADX_VISITOR_NAME: &str = "InitCodeVariables";
pub const JADX_VISITOR_DESC: &str = "Initialize code variables";
// JAVA: runAfter = SSATransform.class (visitor ordering metadata; see jadx_visitor.rs).

/// Java `public class InitCodeVariables extends AbstractVisitor`.
pub struct InitCodeVariables;

crate::java_object!(InitCodeVariables, "jadx.core.dex.visitors.InitCodeVariables");

impl IDexTreeVisitor for InitCodeVariables {
	/// Java `AbstractVisitor.getName()`: `getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("InitCodeVariables")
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

	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		jadx_java::jframe!("jadx.core.dex.visitors.InitCodeVariables", "visit", "InitCodeVariables.java", 29; "initCodeVars");
		init_code_vars(cx, mth);
		Ok(())
	}
}

pub fn rerun(cx: &mut Ctx<'_>, mth: MethodId) {
	// JAVA: for-each over mth.getSVars(); the body does not modify the list.
	let s_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
	for s_var in s_vars {
		SSAVar::reset_type_and_code_var(cx, s_var);
	}
	init_code_vars(cx, mth);
}

fn init_code_vars(cx: &mut Ctx<'_>, mth: MethodId) {
	let this_arg = MethodNode::get_this_arg(cx, mth);
	if let Some(this_arg) = this_arg {
		jadx_java::jframe!("jadx.core.dex.visitors.InitCodeVariables", "initCodeVars", "InitCodeVariables.java", 42; "initCodeVar");
		init_code_var_method_node_register_arg(cx, mth, this_arg);
	}
	// JAVA: for-each over mth.getArgRegs(); the body does not modify the list.
	let arg_regs: Vec<ArgId> = MethodNode::get_arg_regs(cx, mth).to_vec();
	for mth_arg in arg_regs {
		jadx_java::jframe!("jadx.core.dex.visitors.InitCodeVariables", "initCodeVars", "InitCodeVariables.java", 45; "initCodeVar");
		init_code_var_method_node_register_arg(cx, mth, mth_arg);
	}
	// JAVA: for-each over mth.getSVars(); initCodeVar(SSAVar) does not add SSA vars.
	let s_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
	for ssa_var in s_vars {
		jadx_java::jframe!("jadx.core.dex.visitors.InitCodeVariables", "initCodeVars", "InitCodeVariables.java", 48; "initCodeVar");
		init_code_var_ssa_var(cx, ssa_var);
	}
}

pub fn init_code_var_method_node_register_arg(cx: &mut Ctx<'_>, mth: MethodId, reg_arg: ArgId) {
	let mut ssa_var = RegisterArg::get_s_var(cx, reg_arg);
	if ssa_var.is_none() {
		ssa_var = Some(MethodNode::make_new_s_var_register_arg(cx, mth, reg_arg));
	}
	jadx_java::jframe!("jadx.core.dex.visitors.InitCodeVariables", "initCodeVar", "InitCodeVariables.java", 57; "initCodeVar");
	init_code_var_ssa_var(cx, ssa_var.expect("NPE: ssaVar"));
}

pub fn init_code_var_ssa_var(cx: &mut Ctx<'_>, ssa_var: SsaVarId) {
	if SSAVar::is_code_var_set(cx, ssa_var) {
		return;
	}
	let code_var = CodeVar::new(cx);
	let assign_arg = SSAVar::get_assign(cx, ssa_var);
	if cx.body().args[assign_arg].typed.attr_node.contains_a_flag(AFlag::THIS) {
		CodeVar::set_name(cx, code_var, Some(register_arg::THIS_ARG_NAME.clone()));
		CodeVar::set_this(cx, code_var, true);
	}
	if cx.body().args[assign_arg].typed.attr_node.contains_a_flag(AFlag::METHOD_ARGUMENT)
		|| cx.body().args[assign_arg].typed.attr_node.contains_a_flag(AFlag::CUSTOM_DECLARE)
	{
		CodeVar::set_declared(cx, code_var, true);
	}

	jadx_java::jframe!("jadx.core.dex.visitors.InitCodeVariables", "initCodeVar", "InitCodeVariables.java", 74; "setCodeVar");
	set_code_var(cx, ssa_var, code_var);
}

/// Java `Set<SSAVar> vars = new LinkedHashSet<>()`: keyed by SSAVar's Java equals/hashCode
/// (`SSAVarKey`), keeping the first-inserted element and insertion order.
type SsaVarSet = LinkedHashMap<SSAVarKey, SsaVarId>;

/// Java `Set.add(e)`: inserts only if no Java-equal element is present; returns whether it did.
fn vars_add(cx: &Ctx<'_>, vars: &mut SsaVarSet, var: SsaVarId) -> bool {
	let key = SSAVarKey::of(cx, var);
	if vars.contains_key(&key) {
		return false;
	}
	vars.insert(key, var);
	true
}

fn set_code_var(cx: &mut Ctx<'_>, ssa_var: SsaVarId, code_var: CodeVarId) {
	let phi_list: JList<InsnId> = SSAVar::get_phi_list(cx, ssa_var);
	if !phi_list.is_empty() {
		let mut vars: SsaVarSet = LinkedHashMap::new();
		vars_add(cx, &mut vars, ssa_var);
		{
			jadx_java::jframe!("jadx.core.dex.visitors.InitCodeVariables", "setCodeVar", "InitCodeVariables.java", 82; "collectConnectedVars");
			collect_connected_vars(cx, &phi_list, &mut vars);
		}
		set_code_var_type(cx, code_var, &vars);
		let vars_list: Vec<SsaVarId> = vars.values().copied().collect();
		for var in vars_list {
			if SSAVar::is_code_var_set(cx, var) {
				let other = SSAVar::get_code_var(cx, var);
				CodeVar::merge_flags_from(cx, code_var, other);
			}
			SSAVar::set_code_var(cx, var, code_var);
		}
	} else {
		SSAVar::set_code_var(cx, ssa_var, code_var);
	}
}

fn set_code_var_type(cx: &mut Ctx<'_>, code_var: CodeVarId, vars: &SsaVarSet) {
	if vars.len() > 1 {
		let mut im_types: Vec<ArgType> = Vec::new();
		for var in vars.values() {
			let im_type = SSAVar::get_immutable_type(cx, *var);
			let Some(im_type) = im_type else { continue };
			if !im_type.is_type_known() {
				continue;
			}
			// JAVA: .distinct() keeps the first occurrence by ArgType.equals
			if im_types.iter().any(|t| *t == im_type) {
				continue;
			}
			im_types.push(im_type);
		}
		let im_count = im_types.len() as i32;
		if im_count == 1 {
			CodeVar::set_type(cx, code_var, Some(im_types[0].clone()));
		} else if im_count > 1 {
			let mut msg = JStrBuilder::new();
			msg.append_str("Several immutable types in one variable: ");
			// JAVA: AbstractCollection.toString of List<ArgType>
			msg.append_char('[' as u16);
			for (i, t) in im_types.iter().enumerate() {
				if i > 0 {
					msg.append_str(", ");
				}
				msg.append(&t.to_jstring());
			}
			msg.append_char(']' as u16);
			msg.append_str(", vars: ");
			// JAVA: AbstractCollection.toString of Set<SSAVar>
			msg.append_char('[' as u16);
			for (i, v) in vars.values().enumerate() {
				if i > 0 {
					msg.append_str(", ");
				}
				msg.append(&SSAVar::to_jstring(cx, *v));
			}
			msg.append_char(']' as u16);
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
		}
	}
}

fn collect_connected_vars(cx: &Ctx<'_>, phi_insn_list: &[InsnId], vars: &mut SsaVarSet) {
	if phi_insn_list.is_empty() {
		return;
	}
	for &phi_insn in phi_insn_list {
		let result = InsnNode::get_result(cx, phi_insn).expect("NPE: phiInsn.getResult()");
		let result_var = RegisterArg::get_s_var(cx, result);
		// JAVA: a null resultVar is added to the set, then `resultVar.getPhiList()` throws.
		let result_var = {
			jadx_java::jframe!("jadx.core.dex.visitors.InitCodeVariables", "collectConnectedVars", "InitCodeVariables.java", 119; "collectConnectedVars", "getPhiList", throws);
			result_var.expect(
				"NullPointerException: Cannot invoke \"jadx.core.dex.instructions.args.SSAVar.getPhiList()\" because \"resultVar\" is null",
			)
		};
		if vars_add(cx, vars, result_var) {
			let phi_list = SSAVar::get_phi_list(cx, result_var);
			jadx_java::jframe!("jadx.core.dex.visitors.InitCodeVariables", "collectConnectedVars", "InitCodeVariables.java", 119; "collectConnectedVars", "getPhiList", throws);
			collect_connected_vars(cx, &phi_list, vars);
		}
		let args: Vec<ArgId> = InsnNode::get_arguments(cx, phi_insn).to_vec();
		for arg in args {
			jadx_java::jframe!("jadx.core.dex.visitors.InitCodeVariables", "collectConnectedVars", "InitCodeVariables.java", 121; "getArguments", "forEach");
			jadx_java::jframe!(module "java.base", "java.util.ArrayList", "forEach", "ArrayList.java", 1604; "lambda$collectConnectedVars$0");
			let reg_arg: ArgId = match cx.body().args[arg].kind {
				InsnArgKind::RegisterArg(..) => arg,
				_ => panic!("ClassCastException: InsnArg cannot be cast to RegisterArg"),
			};
			let s_var = RegisterArg::get_s_var(cx, reg_arg).expect("NPE: getSVar()");
			if vars_add(cx, vars, s_var) {
				let phi_list = SSAVar::get_phi_list(cx, s_var);
				jadx_java::jframe!("jadx.core.dex.visitors.InitCodeVariables", "lambda$collectConnectedVars$0", "InitCodeVariables.java", 124; "collectConnectedVars", "getPhiList");
				collect_connected_vars(cx, &phi_list, vars);
			}
		}
	}
}
