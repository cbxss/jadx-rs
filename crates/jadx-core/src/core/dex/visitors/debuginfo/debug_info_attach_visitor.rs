// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/debuginfo/DebugInfoAttachVisitor.java

use jadx_input_api::api::plugins::input::data::i_debug_info::IDebugInfo;
use jadx_input_api::api::plugins::input::data::i_local_var::ILocalVar;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::attributes::nodes::local_vars_debug_info_attr::LocalVarsDebugInfoAttr;
use crate::core::dex::attributes::nodes::reg_debug_info_attr::RegDebugInfoAttr;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg::InsnArgKind;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::parser::signature_parser::SignatureParser;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::nodes::utils::type_utils::TypeUtils;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::utils::exceptions::invalid_data_exception::INVALID_DATA_EXCEPTION;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, AttrRef, ClassId, InsnId, MethodId};
use crate::java::exceptions::{java_try, throw, JResult, EXCEPTION};
use crate::java::lang::aget;
use crate::java::util::HashMap;
use crate::java::{JStr, JStrBuilder, JavaThrowable};

/// Java:
/// ```java
/// @JadxVisitor(
/// 		name = "Debug Info Parser",
/// 		desc = "Attach debug information (variable names and types, instruction lines)",
/// 		runBefore = {
/// 				BlockSplitter.class,
/// 				SSATransform.class
/// 		}
/// )
/// ```
pub const JADX_VISITOR_NAME: &str = "Debug Info Parser";
pub const JADX_VISITOR_DESC: &str = "Attach debug information (variable names and types, instruction lines)";
// JAVA: runBefore = { BlockSplitter.class, SSATransform.class } (visitor ordering metadata; see jadx_visitor.rs).

/// Java `public class DebugInfoAttachVisitor extends AbstractVisitor`.
///
/// Value class (TYPES.tsv scope `value`, identity equality): no fields, no `PartialEq`.
pub struct DebugInfoAttachVisitor;

impl DebugInfoAttachVisitor {
	/// Implicit default constructor.
	pub fn new() -> DebugInfoAttachVisitor {
		DebugInfoAttachVisitor
	}

	/// Java `@Override public void visit(MethodNode mth) throws JadxException`
	/// (OVERLOADS.tsv: `visit_method_node`).
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		match java_try(|| {
			let debug_info: Option<Box<dyn IDebugInfo>> = MethodNode::get_debug_info(cx.root, mth);
			if let Some(debug_info) = debug_info {
				self.process_debug_info(cx, mth, debug_info);
			}
			Ok(())
		}) {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&INVALID_DATA_EXCEPTION) => {
				// JAVA: mth.addWarnComment(e.getMessage()); a null message is passed as null in
				// Java (rendered as "null" by string concatenation downstream).
				let msg: JStr = match e.get_message() {
					Some(m) => m.clone(),
					None => JStr::from("null"),
				};
				MethodNode::add_warn_comment_string(cx.root, mth, msg);
			}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				MethodNode::add_warn_comment_string_throwable(cx.root, mth, JStr::from("Failed to parse debug info"), e);
			}
			// not an Exception (an Error): unchecked, propagate
			Err(e) => return e.rethrow(),
		}
		Ok(())
	}

	/// Java `private void processDebugInfo(MethodNode mth, IDebugInfo debugInfo)`.
	///
	/// `debugInfo` is owned (`MethodNode.getDebugInfo()` builds a fresh object per call), so the
	/// local vars list is moved out with `IDebugInfo::into_local_vars` after the line mapping was
	/// used (Java order: source lines, then local vars).
	fn process_debug_info(&self, cx: &mut Ctx<'_>, mth: MethodId, debug_info: Box<dyn IDebugInfo>) {
		// JAVA: InsnNode[] insnArr = mth.getInstructions(); the array itself is not modified by this
		// visitor (only the instructions it points to), so a snapshot is equivalent.
		let insn_arr: Option<Vec<Option<InsnId>>> = MethodNode::get_instructions(cx, mth).map(|a| a.to_vec());
		self.attach_source_lines(cx, mth, debug_info.get_source_line_mapping(), insn_arr.as_deref());
		let local_vars: Vec<Box<dyn ILocalVar>> = debug_info.into_local_vars();
		self.attach_debug_info_method_node_list_insn_node_arr(cx, mth, local_vars, insn_arr.as_deref());
		self.set_method_source_line(cx, mth, insn_arr.as_deref());
	}

	/// Java `private void attachSourceLines(MethodNode mth, Map<Integer, Integer> lineMapping,
	/// InsnNode[] insnArr)`. `insn_arr` is `None` where Java's array is null.
	fn attach_source_lines(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		line_mapping: &HashMap<i32, i32>,
		insn_arr: Option<&[Option<InsnId>]>,
	) {
		if line_mapping.is_empty() {
			return;
		}
		for (key, value) in line_mapping.iter() {
			let key: i32 = *key;
			let value: i32 = *value;
			match java_try(|| {
				// Java: insnArr[entry.getKey()] -> NPE (null array) or AIOOBE, both caught below.
				let insn: Option<InsnId> = *aget(insn_arr.expect("NPE: insnArr"), key);
				if let Some(insn) = insn {
					cx.body_mut().insns[insn].set_source_line(value);
				}
				Ok(())
			}) {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					MethodNode::add_warn_comment_string_throwable(cx.root, mth, JStr::from("Error attach source line"), e);
					return;
				}
				// not an Exception (an Error): unchecked, propagate
				Err(e) => throw(e),
			}
		}
		let ignore_reason: Option<JStr> = self.verify_debug_lines(line_mapping);
		if let Some(ignore_reason) = ignore_reason {
			let mut msg = JStrBuilder::new();
			msg.append_str("Don't trust debug lines info. ");
			msg.append(&ignore_reason);
			MethodNode::add_debug_comment(cx.root, mth, msg.build());
		} else {
			cx.root.arenas.methods[mth].add_a_flag(AFlag::USE_LINES_HINTS);
		}
	}

	/// Java `private String verifyDebugLines(Map<Integer, Integer> lineMapping)`; `None` for Java's
	/// `null`.
	fn verify_debug_lines(&self, line_mapping: &HashMap<i32, i32>) -> Option<JStr> {
		// search min line in method
		let min_line: i32 = line_mapping.values().copied().min().unwrap_or(i32::MAX);
		if min_line < 3 {
			let mut msg = JStrBuilder::new();
			msg.append_str("Lines numbers was adjusted: min line is ");
			msg.append_str(&min_line.to_string());
			return Some(msg.build());
		}

		// count repeating lines
		// 3 here is allowed maximum for line repeat count
		// can occur in indexed 'for' loops (3 instructions with the same line)
		// JAVA: Collectors.toMap(l -> l, l -> 1, Integer::sum) collects into a java.util.HashMap.
		let mut counts: HashMap<i32, i32> = HashMap::new();
		for l in line_mapping.values() {
			let l: i32 = *l;
			let merged: i32 = match counts.get(&l) {
				Some(old) => old.wrapping_add(1),
				None => 1,
			};
			counts.insert(l, merged);
		}
		let repeating_lines: Vec<(i32, i32)> =
			counts.iter().filter(|(_, v)| **v > 3).map(|(k, v)| (*k, *v)).collect();
		if !repeating_lines.is_empty() {
			// JAVA: "Repeating lines: " + repeatingLines -> List.toString of Map.Entry ("k=v").
			let mut msg = JStrBuilder::new();
			msg.append_str("Repeating lines: ");
			msg.append_str("[");
			for (i, (k, v)) in repeating_lines.iter().enumerate() {
				if i != 0 {
					msg.append_str(", ");
				}
				msg.append_str(&k.to_string());
				msg.append_str("=");
				msg.append_str(&v.to_string());
			}
			msg.append_str("]");
			return Some(msg.build());
		}
		None
	}

	/// Java `private void attachDebugInfo(MethodNode mth, List<ILocalVar> localVars,
	/// InsnNode[] insnArr)` (OVERLOADS.tsv: `attach_debug_info_method_node_list_insn_node_arr`).
	/// The list is taken by value: Java stores it by reference in `LocalVarsDebugInfoAttr`.
	fn attach_debug_info_method_node_list_insn_node_arr(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		local_vars: Vec<Box<dyn ILocalVar>>,
		insn_arr: Option<&[Option<InsnId>]>,
	) {
		if local_vars.is_empty() {
			return;
		}
		for var in local_vars.iter() {
			let var: &dyn ILocalVar = var.as_ref();
			let reg_num: i32 = var.get_reg_num();
			let mut start: i32 = var.get_start_offset();
			let end: i32 = var.get_end_offset();

			let type_: ArgType = get_var_type(cx.root, mth, var);
			let debug_info_attr: AttrRef<RegDebugInfoAttr> =
				AttrRef::new(RegDebugInfoAttr::new(type_, var.get_name().cloned()));
			if start <= 0 {
				// attach to method arguments
				let this_arg: Option<ArgId> = MethodNode::get_this_arg(cx, mth);
				if let Some(this_arg) = this_arg {
					self.attach_debug_info_insn_arg_reg_debug_info_attr_int(cx, Some(this_arg), &debug_info_attr, reg_num);
				}
				// JAVA: for-each over mth.getArgRegs(); the body does not modify the list.
				let arg_regs: Vec<ArgId> = MethodNode::get_arg_regs(cx, mth).to_vec();
				for arg in arg_regs {
					self.attach_debug_info_insn_arg_reg_debug_info_attr_int(cx, Some(arg), &debug_info_attr, reg_num);
				}
				start = 0;
			}
			let mut i: i32 = start;
			while i <= end {
				// Java: insnArr[i] -> NPE (null array) or AIOOBE, propagated to visit().
				let insn: Option<InsnId> = *aget(insn_arr.expect("NPE: insnArr"), i);
				let insn: InsnId = match insn {
					Some(insn) => insn,
					None => {
						i = i.wrapping_add(1);
						continue;
					}
				};
				let mut count: i32 = 0;
				// JAVA: for-each over insn.getArguments(); the body does not modify the list.
				let args: Vec<ArgId> = InsnNode::get_arguments(cx, insn).to_vec();
				for arg in args {
					count = count.wrapping_add(self.attach_debug_info_insn_arg_reg_debug_info_attr_int(
						cx,
						Some(arg),
						&debug_info_attr,
						reg_num,
					));
				}
				if count != 0 {
					// don't apply same info for result if applied to args
					i = i.wrapping_add(1);
					continue;
				}
				let result: Option<ArgId> = InsnNode::get_result(cx, insn);
				self.attach_debug_info_insn_arg_reg_debug_info_attr_int(cx, result, &debug_info_attr, reg_num);
				i = i.wrapping_add(1);
			}
		}

		cx.root.arenas.methods[mth]
			.add_attr_i_jadx_attribute(AttrRef::new(LocalVarsDebugInfoAttr::new(local_vars)).upcast(|a| a as _));
	}

	/// Java `private int attachDebugInfo(InsnArg arg, RegDebugInfoAttr debugInfoAttr, int regNum)`
	/// (OVERLOADS.tsv: `attach_debug_info_insn_arg_reg_debug_info_attr_int`). `arg` is `None` where
	/// Java passes a null `insn.getResult()`. The same attribute object is attached to every
	/// matching register (Java aliasing): each gets a clone of the handle.
	fn attach_debug_info_insn_arg_reg_debug_info_attr_int(
		&self,
		cx: &mut Ctx<'_>,
		arg: Option<ArgId>,
		debug_info_attr: &AttrRef<RegDebugInfoAttr>,
		reg_num: i32,
	) -> i32 {
		if let Some(arg) = arg {
			if matches!(cx.body().args[arg].kind, InsnArgKind::RegisterArg(..)) {
				let reg: ArgId = arg;
				if reg_num == RegisterArg::get_reg_num(cx, reg) {
					cx.body_mut().args[reg].add_attr_i_jadx_attribute(debug_info_attr.clone().upcast(|a| a as _));
					return 1;
				}
			}
		}
		0
	}

	/// Java `private void setMethodSourceLine(MethodNode mth, InsnNode[] insnArr)`.
	/// Set method source line from first instruction
	fn set_method_source_line(&self, cx: &mut Ctx<'_>, mth: MethodId, insn_arr: Option<&[Option<InsnId>]>) {
		// Java: for-each over a null array -> NPE, propagated to visit().
		for insn in insn_arr.expect("NPE: insnArr").iter() {
			if let Some(insn) = *insn {
				let line: i32 = cx.body().insns[insn].get_source_line();
				if line != 0 {
					cx.root.arenas.methods[mth].set_source_line(line.wrapping_sub(1));
					return;
				}
			}
		}
	}

	/// Java `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from("DebugInfoAttachVisitor")
	}

	/// Java `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

/// Java `public static ArgType getVarType(MethodNode mth, ILocalVar var)`.
/// Touches only root data (method attributes / comments, type utils), so it takes `root`.
pub fn get_var_type(root: &mut RootNode, mth: MethodId, var: &dyn ILocalVar) -> ArgType {
	// JAVA: ArgType.parse(var.getType()); getType() is real null for DexLocalVar (OWNERSHIP.tsv:183),
	// and ArgType.parse(null) throws JadxRuntimeException("Failed to parse type string: " + null).
	let type_: ArgType = match var.get_type() {
		Some(t) => arg_type::parse_string(t),
		None => throw(JavaThrowable::new(
			&JADX_RUNTIME_EXCEPTION,
			JStr::from("Failed to parse type string: null"),
		)),
	};
	let sign: Option<JStr> = var.get_signature().cloned();
	let sign: JStr = match sign {
		None => return type_,
		Some(sign) => sign,
	};
	match java_try(|| {
		let g_type: Option<ArgType> = SignatureParser::new(sign.clone()).consume_type();
		// Java: expandTypeVariables(mth, null) -> NPE on type.containsTypeVariable(), caught below.
		let g_type: ArgType = g_type.expect("NPE: gType");
		// JAVA: mth.root().getTypeUtils().expandTypeVariables(mth, gType)
		let type_utils: TypeUtils = *root.get_type_utils(); // Copy value: frees the root borrow
		let expanded_type: ArgType = type_utils.expand_type_variables_method_node_arg_type(root, mth, g_type);
		if check_signature(root, mth, &type_, &expanded_type) {
			return Ok(Some(expanded_type));
		}
		Ok(None)
	}) {
		Ok(Some(expanded_type)) => return expanded_type,
		Ok(None) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			let mut msg = JStrBuilder::new();
			msg.append_str("Can't parse signature for local variable: ");
			msg.append(&sign);
			MethodNode::add_warn_comment_string_throwable(root, mth, msg.build(), e);
		}
		// not an Exception (an Error): unchecked, propagate
		Err(e) => throw(e),
	}
	type_
}

/// Java `private static boolean checkSignature(MethodNode mth, ArgType type, ArgType gType)`.
fn check_signature(root: &mut RootNode, mth: MethodId, type_: &ArgType, g_type: &ArgType) -> bool {
	let apply: bool;
	let el: ArgType = g_type.get_array_root_element();
	if el.is_generic() {
		if !(type_.get_array_root_element().get_object() == el.get_object()) {
			let mut msg = JStrBuilder::new();
			msg.append_str("Generic types in debug info not equals: ");
			msg.append(&type_.to_jstring());
			msg.append_str(" != ");
			msg.append(&g_type.to_jstring());
			MethodNode::add_warn_comment_string(root, mth, msg.build());
		}
		apply = true;
	} else {
		apply = el.is_generic_type();
	}
	apply
}

impl Default for DebugInfoAttachVisitor {
	fn default() -> Self {
		DebugInfoAttachVisitor::new()
	}
}

/// Java `Object.getClass()` for `DebugInfoAttachVisitor`.
impl crate::java::JavaObject for DebugInfoAttachVisitor {
	fn java_class_name(&self) -> &'static str {
		"jadx.core.dex.visitors.debuginfo.DebugInfoAttachVisitor"
	}
}

impl IDexTreeVisitor for DebugInfoAttachVisitor {
	fn get_name(&self) -> JStr {
		DebugInfoAttachVisitor::get_name(self)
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
		DebugInfoAttachVisitor::visit_method_node(self, cx, mth)
	}
}

/// Java `@JadxVisitor` annotation on the class (elements as quoted in the class doc above);
/// read by `JadxVisitorsOrderTest` (see jadx_visitor.rs).
pub fn jadx_visitor() -> crate::core::dex::visitors::jadx_visitor::JadxVisitor {
	// JAVA: runBefore = { BlockSplitter.class, SSATransform.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.blocks.BlockSplitter"),
		crate::java::JClass::of("jadx.core.dex.visitors.ssa.SSATransform"),
	];
	crate::core::dex::visitors::jadx_visitor::JadxVisitor::new(JStr::from(JADX_VISITOR_NAME), JStr::from(JADX_VISITOR_DESC))
		.with_run_before(RUN_BEFORE)
}
