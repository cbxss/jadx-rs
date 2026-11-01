// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/ApplyVariableNames.java

use std::sync::LazyLock;

use crate::core::consts;
use crate::core::deobf::name_mapper;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info::{self, ClassInfo};
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::register_arg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::mods::constructor_insn::ConstructorInsn;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::utils::string_utils;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, ClassId, ClassInfoId, CodeVarId, InsnId, MethodId, SsaVarId};
use crate::java::util::HashMap;
use crate::java::{Character, JResult, JStr, JStrBuilder};

/// Java annotation on the class:
/// `@JadxVisitor(name = "ApplyVariableNames", desc = "Try to guess variable name from usage",
/// runAfter = { ProcessVariables.class })`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runAfter = { ProcessVariables.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.regions.variables.ProcessVariables"),
	];
	JadxVisitor::new(JStr::from("ApplyVariableNames"), JStr::from("Try to guess variable name from usage"))
		.with_run_after(RUN_AFTER)
}

/// Java `private static final Map<String, String> OBJ_ALIAS = Utils.newConstStringMap(...)`.
/// Lookup-only (never iterated).
static OBJ_ALIAS: LazyLock<HashMap<JStr, JStr>> = LazyLock::new(|| {
	utils::new_const_string_map(&[
		JStr::from(consts::CLASS_STRING),
		JStr::from("str"),
		JStr::from(consts::CLASS_CLASS),
		JStr::from("cls"),
		JStr::from(consts::CLASS_THROWABLE),
		JStr::from("th"),
		JStr::from(consts::CLASS_OBJECT),
		JStr::from("obj"),
		JStr::from("java.util.Iterator"),
		JStr::from("it"),
		JStr::from("java.util.HashMap"),
		JStr::from("map"),
		JStr::from("java.lang.Boolean"),
		JStr::from("bool"),
		JStr::from("java.lang.Short"),
		JStr::from("sh"),
		JStr::from("java.lang.Integer"),
		JStr::from("num"),
		JStr::from("java.lang.Character"),
		JStr::from("ch"),
		JStr::from("java.lang.Byte"),
		JStr::from("b"),
		JStr::from("java.lang.Float"),
		JStr::from("f"),
		JStr::from("java.lang.Long"),
		JStr::from("l"),
		JStr::from("java.lang.Double"),
		JStr::from("d"),
		JStr::from("java.lang.StringBuilder"),
		JStr::from("sb"),
		JStr::from("java.lang.Exception"),
		JStr::from("exc"),
	])
});

/// Java `private static final Set<String> GOOD_VAR_NAMES = Set.of(...)`: lookup-only → plain set.
const GOOD_VAR_NAMES: &[&str] = &["size", "length", "list", "map", "next"];

/// Java `private static final List<String> INVOKE_PREFIXES = List.of(...)` (iterated in order).
const INVOKE_PREFIXES: &[&str] = &["get", "set", "to", "parse", "read", "format"];

/// Java `public class ApplyVariableNames extends AbstractVisitor`.
/// Java field `private RootNode root` (OWNERSHIP.tsv: `Option</*&RootNode param*/>`): not stored;
/// every use reads `cx.root`.
pub struct ApplyVariableNames;

crate::java_object!(ApplyVariableNames, "jadx.core.dex.visitors.ApplyVariableNames");

impl ApplyVariableNames {
	pub fn new() -> ApplyVariableNames {
		ApplyVariableNames
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

impl Default for ApplyVariableNames {
	fn default() -> Self {
		Self::new()
	}
}

impl IDexTreeVisitor for ApplyVariableNames {
	/// Java `@Override public void init(RootNode root)`: `this.root = root;`
	/// (the root is passed as `cx.root` at each use instead of being stored).
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&mut self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		Ok(true)
	}

	fn visit_method_node(&mut self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		// Java has a single `mth` object; scope the context to it so `cx.body()` is `mth`'s body.
		let cx = &mut cx.for_mth(mth);
		// JAVA: for-each over mth.getSVars(); the body does not modify the list.
		let s_vars: Vec<SsaVarId> = MethodNode::get_s_vars(cx, mth).to_vec();
		for ssa_var in s_vars {
			let code_var = SSAVar::get_code_var(cx, ssa_var);
			let new_name = self.guess_name(cx, code_var);
			if let Some(new_name) = new_name {
				CodeVar::set_name(cx, code_var, Some(new_name));
			}
		}
		Ok(())
	}

	/// Java `@Override public String getName()` (declared last in the Java class, after the
	/// private helpers; trait methods must stay in this impl block).
	fn get_name(&self) -> JStr {
		JStr::from("ApplyVariableNames")
	}
}

impl ApplyVariableNames {
	fn guess_name(&self, cx: &mut Ctx<'_>, var: CodeVarId) -> Option<JStr> {
		if CodeVar::is_this(cx, var) {
			return Some(register_arg::THIS_ARG_NAME.clone());
		}
		if !CodeVar::is_declared(cx, var) {
			// name is not used in code
			return None;
		}
		// JAVA: getName() is null for an unnamed var; isValidAndPrintable(null) is false (notEmpty(null)).
		if CodeVar::get_name(cx, var).as_ref().is_some_and(name_mapper::is_valid_and_printable) {
			// the current name is valid, keep it
			return None;
		}
		let ssa_vars = CodeVar::get_ssa_vars(cx, var).to_vec();
		if utils::not_empty_collection(Some(&ssa_vars[..])) {
			// JAVA: ssaVars.stream().anyMatch(ssaVar -> ssaVar.getAssign().contains(AFlag.METHOD_ARGUMENT))
			let mth_arg = ssa_vars.iter().any(|ssa_var| {
				let scx = cx.for_mth(ssa_var.mth);
				assert_eq!(scx.body().epoch, ssa_var.epoch, "stale SSA variable body reference");
				let assign: ArgId = SSAVar::get_assign(&scx, ssa_var.id);
				scx.body().args[assign].typed.attr_node.contains_a_flag(AFlag::METHOD_ARGUMENT)
			});
			if mth_arg {
				// for method args use defined type and ignore usage
				let type_ = CodeVar::get_type(cx, var).expect("NPE: CodeVar.type");
				return Some(self.make_name_for_type(cx, &type_));
			}
			for ssa_var in &ssa_vars {
				let mut scx = cx.for_mth(ssa_var.mth);
				assert_eq!(scx.body().epoch, ssa_var.epoch, "stale SSA variable body reference");
				let name = self.make_name_for_ssa_var(&mut scx, ssa_var.id);
				if name.is_some() {
					return name;
				}
			}
		}
		let type_ = CodeVar::get_type(cx, var).expect("NPE: CodeVar.type");
		Some(self.make_name_for_type(cx, &type_))
	}

	fn make_name_for_ssa_var(&self, cx: &mut Ctx<'_>, ssa_var: SsaVarId) -> Option<JStr> {
		let ssa_var_name = SSAVar::get_name(cx, ssa_var);
		if ssa_var_name.is_some() {
			return ssa_var_name;
		}
		let assign_insn = SSAVar::get_assign_insn(cx, ssa_var);
		if let Some(assign_insn) = assign_insn {
			let name = self.make_name_from_insn(cx, ssa_var, assign_insn);
			// JAVA: makeNameFromInsn may return null; isValidAndPrintable(null) is false.
			if name.as_ref().is_some_and(name_mapper::is_valid_and_printable) {
				return name;
			}
		}
		None
	}

	fn make_name_from_insn(&self, cx: &mut Ctx<'_>, ssa_var: SsaVarId, insn: InsnId) -> Option<JStr> {
		match InsnNode::get_type(cx, insn) {
			InsnType::INVOKE => {
				// JAVA: (InvokeNode) insn
				return self.make_name_from_invoke(cx, ssa_var, insn);
			}

			InsnType::CONSTRUCTOR => {
				// JAVA: ConstructorInsn co = (ConstructorInsn) insn;
				let co = insn;
				let call_mth: Option<MethodId> = {
					// JAVA: root.getMethodUtils().resolveMethod(co); MethodUtils is stateless, clone to release the root borrow.
					let method_utils = cx.root.get_method_utils().clone();
					method_utils.resolve_method(cx, co)
				};
				if let Some(call_mth) = call_mth {
					if cx.root.arenas.methods[call_mth].contains_a_flag(AFlag::ANONYMOUS_CONSTRUCTOR) {
						// don't use name of anonymous class
						return None;
					}
				}
				let class_type = ConstructorInsn::get_class_type(cx, co);
				return Some(self.make_name_for_class(cx, class_type));
			}

			InsnType::ARRAY_LENGTH => {
				return Some(JStr::from("length"));
			}

			InsnType::ARITH | InsnType::TERNARY | InsnType::CAST => {
				// JAVA: for-each over insn.getArguments(); the body does not modify the list.
				let args: Vec<ArgId> = InsnNode::get_arguments(cx, insn).to_vec();
				for arg in args {
					if InsnArg::is_insn_wrap(cx, arg) {
						let wrap_insn = InsnWrapArg::get_wrap_insn(cx, arg);
						let w_name = self.make_name_from_insn(cx, ssa_var, wrap_insn);
						if w_name.is_some() {
							return w_name;
						}
					}
				}
			}

			_ => {}
		}
		None
	}

	fn make_name_for_type(&self, cx: &mut Ctx<'_>, type_: &ArgType) -> JStr {
		if type_.is_primitive() {
			let short_name = type_.get_primitive_type().expect("NPE: getPrimitiveType()").get_short_name();
			return short_name.to_lower_case();
		}
		if type_.is_array() {
			let root_name = self.make_name_for_type(cx, &type_.get_array_root_element());
			return root_name.concat(&JStr::from("Arr"));
		}
		self.make_name_for_object(cx, type_)
	}

	fn make_name_for_object(&self, cx: &mut Ctx<'_>, type_: &ArgType) -> JStr {
		if type_.is_generic_type() {
			return string_utils::escape(&type_.get_object().to_lower_case());
		}
		if type_.is_object() {
			let alias = get_alias_for_object(&type_.get_object());
			if let Some(alias) = alias {
				return alias;
			}
			let class_info = class_info::from_type(cx.root, type_);
			return self.make_name_for_checked_class(cx, class_info);
		}
		string_utils::escape(&type_.to_jstring())
	}

	fn make_name_for_checked_class(&self, cx: &Ctx<'_>, class_info: ClassInfoId) -> JStr {
		let short_name = ClassInfo::get_alias_short_name(cx.root, class_info);
		let v_name = from_name(&short_name);
		if let Some(v_name) = v_name {
			return v_name;
		}
		let lower = string_utils::escape(&short_name.to_lower_case());
		if short_name == lower {
			return lower.concat(&JStr::from("Var"));
		}
		lower
	}

	fn make_name_for_class(&self, cx: &Ctx<'_>, class_info: ClassInfoId) -> JStr {
		let alias = get_alias_for_object(&ClassInfo::get_full_name(cx.root, class_info));
		if let Some(alias) = alias {
			return alias;
		}
		self.make_name_for_checked_class(cx, class_info)
	}

	fn make_name_from_invoke(&self, cx: &mut Ctx<'_>, ssa_var: SsaVarId, inv: InsnId) -> Option<JStr> {
		let call_mth = InvokeNode::get_call_mth(cx, inv);
		let name = MethodInfo::get_alias(cx.root, call_mth);
		let decl_class = MethodInfo::get_decl_class(cx.root, call_mth);
		if name == "getInstance" {
			// e.g. Cipher.getInstance
			return Some(self.make_name_for_class(cx, decl_class));
		}
		let short_name = self.cut_prefix(&name);
		if let Some(short_name) = short_name {
			return from_name(&short_name);
		}
		if name == "iterator" {
			return Some(JStr::from("it"));
		}
		if name == "toString" {
			return Some(self.make_name_for_class(cx, decl_class));
		}
		if name == "forName" && ClassInfo::get_type(cx.root, decl_class) == *arg_type::CLASS {
			return OBJ_ALIAS.get(&JStr::from(consts::CLASS_CLASS)).cloned();
		}
		// use method name as a variable name not the best idea in most cases
		if !GOOD_VAR_NAMES.iter().any(|good| name == *good) {
			let code_var = SSAVar::get_code_var(cx, ssa_var);
			let type_ = CodeVar::get_type(cx, code_var).expect("NPE: CodeVar.type");
			let type_name = self.make_name_for_type(cx, &type_);
			if !type_name.equals_ignore_case(&name) {
				return Some(type_name.concat(&string_utils::capitalize_first_char(&name)));
			}
		}
		Some(name)
	}

	fn cut_prefix(&self, name: &JStr) -> Option<JStr> {
		for prefix in INVOKE_PREFIXES {
			let prefix = JStr::from(*prefix);
			if name.starts_with(&prefix) {
				return Some(name.substring_from(prefix.len_utf16() as i32));
			}
		}
		None
	}
}

/// Java `private static String fromName(String name)`.
fn from_name(name: &JStr) -> Option<JStr> {
	// JAVA: `name == null` unreachable: both callers pass non-null (getAliasShortName() is
	// non-null; cutPrefix's result is null-checked before the call).
	if name.is_empty() {
		return None;
	}
	if name.to_upper_case() == *name {
		// all characters are upper case
		return Some(name.to_lower_case());
	}
	// JAVA: Character.toLowerCase(name.charAt(0)) + name.substring(1)
	let mut v1 = JStrBuilder::new();
	v1.append_char(Character::to_lower_case(name.char_at(0)));
	v1.append(&name.substring_from(1));
	let v1 = v1.build();
	if v1 != *name {
		return Some(v1);
	}
	if name.len_utf16() < 3 {
		return Some(name.concat(&JStr::from("Var")));
	}
	None
}

/// Java `private static String getAliasForObject(String name)`.
fn get_alias_for_object(name: &JStr) -> Option<JStr> {
	OBJ_ALIAS.get(name).cloned()
}
