// Ported from jadx-plugins/jadx-rename-mappings/src/main/java/jadx/plugins/mappings/utils/DalvikToJavaBytecodeUtils.java
//
// Java `public class DalvikToJavaBytecodeUtils`: static methods only → free functions (overload
// names from OVERLOADS.tsv). `Integer` results → `Option<i32>`; unboxing a null `Integer` → NPE
// (`expect("NPE…")`).
//
// SSA variables and register args are arena objects of `mth`'s body, which need not be the
// current method of `cx`: their fields are read through `Ctx::with_body_view(mth, ..)`, and only
// after `MethodNode::get_s_vars(cx, mth)` was found non-empty (an unloaded method has an empty
// `sVars` list in Java, and `get_s_vars` returns `&[]` for it).

use jadx_core::api::metadata::annotations::var_node::VarNodeData;
use jadx_core::core::dex::instructions::args::register_arg::RegisterArg;
use jadx_core::core::dex::instructions::args::ssa_var::SSAVar;
use jadx_core::core::dex::nodes::method_node::MethodNode;
use jadx_core::ir::context::Ctx;
use jadx_core::ir::{ArgId, MethodId, SsaVarId};

// ****************************
// Local variable index
// ****************************

// Method args

/// Java `public static Integer getMethodArgLvIndex(VarNode methodArg)`.
pub fn get_method_arg_lv_index_var_node(cx: &mut Ctx<'_>, method_arg: &VarNodeData) -> Option<i32> {
	let mth: MethodId = method_arg.get_mth();
	let mut lv_index: Option<i32> = get_method_arg_lv_index_via_ssa_vars(cx, method_arg.get_reg(), mth);
	if lv_index.is_some() {
		return lv_index;
	}
	let args = MethodNode::collect_arg_nodes(cx, mth);
	for arg in args.iter() {
		let is_static = MethodNode::get_access_flags(&*cx.root, mth).is_static();
		lv_index = Some(arg.get_reg().wrapping_sub(args[0].get_reg()).wrapping_add(if is_static { 0 } else { 1 }));
		if arg.java_equals(&*cx.root, method_arg) {
			break;
		}
	}
	lv_index
}

/// Java `public static Integer getMethodArgLvIndex(SSAVar methodArgSsaVar, MethodNode mth)`.
pub fn get_method_arg_lv_index_ssa_var_method_node(
	cx: &Ctx<'_>,
	method_arg_ssa_var: SsaVarId,
	mth: MethodId,
) -> Option<i32> {
	let reg_num = cx.with_body_view(mth, |v| SSAVar::get_reg_num(v, method_arg_ssa_var));
	get_method_arg_lv_index_via_ssa_vars(cx, reg_num, mth)
}

/// Java `private static Integer getMethodArgLvIndexViaSsaVars(int regNum, MethodNode mth)`.
fn get_method_arg_lv_index_via_ssa_vars(cx: &Ctx<'_>, reg_num: i32, mth: MethodId) -> Option<i32> {
	let ssa_vars: &[SsaVarId] = MethodNode::get_s_vars(cx, mth);
	if !ssa_vars.is_empty() {
		let first: SsaVarId = ssa_vars[0];
		let first_reg_num = cx.with_body_view(mth, |v| SSAVar::get_reg_num(v, first));
		return Some(reg_num.wrapping_sub(first_reg_num));
	}
	None
}

// Method vars

/// Java `public static int getMethodVarLvIndex(VarNode methodVar)`.
pub fn get_method_var_lv_index_var_node(cx: &mut Ctx<'_>, method_var: &VarNodeData) -> i32 {
	let mth: MethodId = method_var.get_mth();
	let lv_index: Option<i32> = get_method_var_lv_index_via_ssa_vars(cx, method_var.get_reg(), mth);
	if let Some(lv_index) = lv_index {
		return lv_index;
	}
	let mut last_arg_lv_index: Option<i32> =
		Some(if MethodNode::get_access_flags(&*cx.root, mth).is_static() { -1 } else { 0 });
	let args = MethodNode::collect_arg_nodes(cx, mth);
	if !args.is_empty() {
		let last = args[args.len() - 1].clone();
		last_arg_lv_index = get_method_arg_lv_index_var_node(cx, &last);
	}
	let is_static = MethodNode::get_access_flags(&*cx.root, mth).is_static();
	last_arg_lv_index
		.expect("NPE: unboxing null Integer lastArgLvIndex")
		.wrapping_add(method_var.get_reg())
		.wrapping_add(if is_static { 0 } else { 1 })
}

/// Java `public static Integer getMethodVarLvIndex(SSAVar methodVarSsaVar, MethodNode mth)`.
pub fn get_method_var_lv_index_ssa_var_method_node(
	cx: &Ctx<'_>,
	method_var_ssa_var: SsaVarId,
	mth: MethodId,
) -> Option<i32> {
	let reg_num = cx.with_body_view(mth, |v| SSAVar::get_reg_num(v, method_var_ssa_var));
	get_method_var_lv_index_via_ssa_vars(cx, reg_num, mth)
}

/// Java `private static Integer getMethodVarLvIndexViaSsaVars(int regNum, MethodNode mth)`.
fn get_method_var_lv_index_via_ssa_vars(cx: &Ctx<'_>, reg_num: i32, mth: MethodId) -> Option<i32> {
	let ssa_vars: &[SsaVarId] = MethodNode::get_s_vars(cx, mth);
	if ssa_vars.is_empty() {
		return None;
	}
	let mut last_arg_lv_index: Option<i32> =
		Some(if MethodNode::get_access_flags(&*cx.root, mth).is_static() { -1 } else { 0 });
	let args: &[ArgId] = MethodNode::get_arg_regs(cx, mth);
	if !args.is_empty() {
		let last_arg: ArgId = args[args.len() - 1];
		let last_reg_num = cx.with_body_view(mth, |v| {
			let s_var = RegisterArg::get_s_var(v, last_arg).expect("NPE: RegisterArg.getSVar() is null");
			SSAVar::get_reg_num(v, s_var)
		});
		last_arg_lv_index = get_method_arg_lv_index_via_ssa_vars(cx, last_reg_num, mth);
	}
	let is_static = MethodNode::get_access_flags(&*cx.root, mth).is_static();
	Some(
		last_arg_lv_index
			.expect("NPE: unboxing null Integer lastArgLvIndex")
			.wrapping_add(reg_num)
			.wrapping_add(if is_static { 0 } else { 1 }),
	)
}

// ****************************
// Local variable table index
// ****************************

// Method args

/// Java `public static Integer getMethodArgLvtIndex(VarNode methodArg)`.
pub fn get_method_arg_lvt_index_var_node(cx: &mut Ctx<'_>, method_arg: &VarNodeData) -> Option<i32> {
	let mth: MethodId = method_arg.get_mth();
	let mut lvt_index: i32 = if MethodNode::get_access_flags(&*cx.root, mth).is_static() { 0 } else { 1 };
	let args = MethodNode::collect_arg_nodes(cx, mth);
	for arg in args.iter() {
		if arg.java_equals(&*cx.root, method_arg) {
			return Some(lvt_index);
		}
		lvt_index = lvt_index.wrapping_add(1);
	}
	None
}

/// Java `public static Integer getMethodArgLvtIndex(SSAVar methodArgSsaVar, MethodNode mth)`.
pub fn get_method_arg_lvt_index_ssa_var_method_node(
	cx: &Ctx<'_>,
	method_arg_ssa_var: SsaVarId,
	mth: MethodId,
) -> Option<i32> {
	let ssa_vars: &[SsaVarId] = MethodNode::get_s_vars(cx, mth);
	if ssa_vars.is_empty() {
		return None;
	}
	let args: &[ArgId] = MethodNode::get_arg_regs(cx, mth);
	let mut lvt_index: i32 = if MethodNode::get_access_flags(&*cx.root, mth).is_static() { 0 } else { 1 };
	for &arg in args {
		let found = cx.with_body_view(mth, |v| {
			let s_var = RegisterArg::get_s_var(v, arg).expect("NPE: RegisterArg.getSVar() is null");
			SSAVar::java_equals(v, s_var, method_arg_ssa_var)
		});
		if found {
			return Some(lvt_index);
		}
		lvt_index = lvt_index.wrapping_add(1);
	}
	None
}

// Method vars

// TODO: public static Integer getMethodVarLvtIndex(VarNode methodVar) {}

/// Java `public static Integer getMethodVarLvtIndex(SSAVar methodVarSsaVar, MethodNode mth)`.
pub fn get_method_var_lvt_index(cx: &Ctx<'_>, method_var_ssa_var: SsaVarId, mth: MethodId) -> Option<i32> {
	let mut ssa_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
	if ssa_vars.is_empty() {
		return None;
	}
	let mut lvt_index: Option<i32> = get_method_arg_lvt_index_ssa_var_method_node(cx, method_var_ssa_var, mth);
	if lvt_index.is_some() {
		return lvt_index;
	}

	lvt_index = Some(if MethodNode::get_access_flags(&*cx.root, mth).is_static() { 0 } else { 1 });
	lvt_index = Some(
		lvt_index
			.expect("NPE: unboxing null Integer lvtIndex")
			.wrapping_add(MethodNode::get_arg_types(&*cx.root, mth).len() as i32),
	);

	// JAVA: `getMethodArgLvtIndex(methodVarSsaVar, mth)` returned null just above (same arguments,
	// nothing changed), so unboxing it here throws NullPointerException, as in Java.
	lvt_index = Some(
		get_method_arg_lvt_index_ssa_var_method_node(cx, method_var_ssa_var, mth)
			.expect("NPE: unboxing null Integer getMethodArgLvtIndex(methodVarSsaVar, mth)")
			.wrapping_add(1),
	);
	// `ssaVars.subList(0, ssaVars.indexOf(methodVarSsaVar) + 1).clear()`: `indexOf` is the first
	// index by `SSAVar.equals`, -1 if absent.
	let index_of: i32 = cx.with_body_view(mth, |v| {
		match ssa_vars.iter().position(|&s| SSAVar::java_equals(v, s, method_var_ssa_var)) {
			Some(i) => i as i32,
			None => -1,
		}
	});
	ssa_vars.drain(0..(index_of + 1) as usize);

	let mut last_reg_num: i32 = -1;
	for &ssa_var in ssa_vars.iter() {
		let reg_num = cx.with_body_view(mth, |v| SSAVar::get_reg_num(v, ssa_var));
		if reg_num == last_reg_num {
			// Not present in bytecode
			// System.out.println("Duplicate RegNum: " + ssaVar.getRegNum());
			continue;
		}
		lvt_index = Some(lvt_index.expect("NPE: unboxing null Integer lvtIndex").wrapping_add(1));
		if cx.with_body_view(mth, |v| SSAVar::java_equals(v, ssa_var, method_var_ssa_var)) {
			return lvt_index;
		}
		last_reg_num = reg_num;
	}
	None
}
