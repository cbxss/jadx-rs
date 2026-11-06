// Ported from jadx-core/src/main/java/jadx/core/dex/instructions/args/InsnArg.java

use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::attr_node::forward_attribute_node;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::literal_arg::{self, LiteralArg};
use crate::core::dex::instructions::args::named_arg::NamedArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::args::typed::Typed;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::{insn_remover, insn_utils};
use crate::ir::context::{Ctx, JavaToString};
use crate::ir::insn_tree::{DetachedCopy, IdMap};
use crate::ir::{ArgId, InsnId, MethodId, SsaVarId};
use crate::java::exceptions::{throw, JavaThrowable};
use crate::java::{JStr, JStrBuilder};

/// Instruction argument: register, literal, wrapped instruction, or name.
/// All four subclasses occupy the same `MethodBody.args` arena and retain ArgId identity.
pub struct InsnArg {
	pub typed: Typed,
	// Java LOG uses the tracing backend; there is no per-object logger state.
	/// Java `@Nullable("Null for method arguments") protected InsnNode parentInsn`.
	pub(crate) parent_insn: Option<InsnId>,
	pub(crate) kind: InsnArgKind,
}

// PORTING.md 25 L3: 12M live args on Spotify. `RegisterArg`'s rare `ForeignSsaVar` lives in
// `MethodBody::s_var_view` and `NamedArg` is boxed, so the kind is 16 B.
const _: () = assert!(std::mem::size_of::<InsnArgKind>() == 16);
const _: () = assert!(std::mem::size_of::<InsnArg>() == 48);

/// Subclass data; the inherited InsnArg / Typed / AttrNode state stays in InsnArg.
pub enum InsnArgKind {
	RegisterArg(RegisterArg),
	LiteralArg(LiteralArg),
	InsnWrapArg(InsnWrapArg),
	NamedArg(Box<NamedArg>),
}

impl InsnArgKind {
	/// Java `arg.getClass().getSimpleName()`: the literal Java simple name.
	pub fn simple_name(&self) -> &'static str {
		match self {
			InsnArgKind::RegisterArg(_) => "RegisterArg",
			InsnArgKind::LiteralArg(_) => "LiteralArg",
			InsnArgKind::InsnWrapArg(_) => "InsnWrapArg",
			InsnArgKind::NamedArg(_) => "NamedArg",
		}
	}
}

/// Java `reg(int regNum, ArgType type)`.
pub fn reg_int_arg_type(cx: &mut Ctx, reg_num: i32, type_: Option<ArgType>) -> ArgId {
	RegisterArg::new(cx, reg_num, type_)
}

/// Java `reg(InsnData insn, int argNum, ArgType type)`.
pub fn reg_insn_data_int_arg_type(
	cx: &mut Ctx,
	insn: &dyn InsnData,
	arg_num: i32,
	type_: Option<ArgType>,
) -> ArgId {
	reg_int_arg_type(cx, insn.get_reg(arg_num), type_)
}

/// Java `typeImmutableIfKnownReg(InsnData insn, int argNum, ArgType type)`; `type_` is `Option`
/// to match `RegisterArg::new` (OWNERSHIP.tsv Typed.type nullable), Java NPEs on null.
pub fn type_immutable_if_known_reg(
	cx: &mut Ctx,
	insn: &dyn InsnData,
	arg_num: i32,
	type_: Option<ArgType>,
) -> ArgId {
	if type_.as_ref().expect("NPE: typeImmutableIfKnownReg type is null").is_type_known() {
		return type_immutable_reg_int_arg_type(cx, insn.get_reg(arg_num), type_);
	}
	reg_int_arg_type(cx, insn.get_reg(arg_num), type_)
}

/// Java `typeImmutableReg(InsnData insn, int argNum, ArgType type)`.
pub fn type_immutable_reg_insn_data_int_arg_type(
	cx: &mut Ctx,
	insn: &dyn InsnData,
	arg_num: i32,
	type_: Option<ArgType>,
) -> ArgId {
	type_immutable_reg_int_arg_type(cx, insn.get_reg(arg_num), type_)
}

/// Java `typeImmutableReg(int regNum, ArgType type)`.
pub fn type_immutable_reg_int_arg_type(cx: &mut Ctx, reg_num: i32, type_: Option<ArgType>) -> ArgId {
	reg_int_arg_type_boolean(cx, reg_num, type_, true)
}

/// Java `reg(int regNum, ArgType type, boolean typeImmutable)`.
pub fn reg_int_arg_type_boolean(
	cx: &mut Ctx,
	reg_num: i32,
	type_: Option<ArgType>,
	type_immutable: bool,
) -> ArgId {
	let reg = RegisterArg::new(cx, reg_num, type_);
	if type_immutable {
		cx.body_mut().args[reg].typed.attr_node.add_a_flag(AFlag::IMMUTABLE_TYPE);
	}
	reg
}

/// Java `lit(long literal, ArgType type)`.
pub fn lit_long_arg_type(cx: &mut Ctx, literal: i64, type_: Option<ArgType>) -> ArgId {
	literal_arg::make_with_fixed_type(cx, literal, type_)
}

/// Java `lit(InsnData insn, ArgType type)`.
pub fn lit_insn_data_arg_type(cx: &mut Ctx, insn: &dyn InsnData, type_: Option<ArgType>) -> ArgId {
	lit_long_arg_type(cx, insn.get_literal(), type_)
}

fn wrap(cx: &mut Ctx, insn: InsnId) -> ArgId {
	cx.body_mut().insns[insn].add_a_flag(AFlag::WRAPPED);
	InsnWrapArg::new(cx, insn)
}

impl InsnArg {
	/// Java base implementation returns false; RegisterArg overrides it with true.
	#[inline]
	pub fn is_register(cx: &Ctx, this: ArgId) -> bool {
		match &cx.body().args[this].kind {
			InsnArgKind::RegisterArg(_) => RegisterArg::is_register(cx, this),
			_ => false,
		}
	}

	/// Java base implementation returns false; LiteralArg overrides it with true.
	pub fn is_literal(cx: &Ctx, this: ArgId) -> bool {
		match &cx.body().args[this].kind {
			InsnArgKind::LiteralArg(_) => LiteralArg::is_literal(cx, this),
			_ => false,
		}
	}

	/// Java base implementation returns false; InsnWrapArg overrides it with true.
	pub fn is_insn_wrap(cx: &Ctx, this: ArgId) -> bool {
		match &cx.body().args[this].kind {
			InsnArgKind::InsnWrapArg(_) => InsnWrapArg::is_insn_wrap(cx, this),
			_ => false,
		}
	}

	/// Java base implementation returns false; NamedArg overrides it with true.
	pub fn is_named(cx: &Ctx, this: ArgId) -> bool {
		match &cx.body().args[this].kind {
			InsnArgKind::NamedArg(_) => NamedArg::is_named(cx, this),
			_ => false,
		}
	}

	pub fn get_parent_insn(cx: &Ctx, this: ArgId) -> Option<InsnId> {
		cx.body().args[this].parent_insn
	}

	pub fn set_parent_insn(cx: &mut Ctx, this: ArgId, parent_insn: Option<InsnId>) {
		if matches!(&cx.body().args[this].kind, InsnArgKind::InsnWrapArg(_)) {
			InsnWrapArg::set_parent_insn(cx, this, parent_insn);
		} else {
			cx.body_mut().args[this].parent_insn = parent_insn;
		}
	}

	/// Java `wrapInstruction(MethodNode mth, InsnNode insn)`.
	pub fn wrap_instruction_method_node_insn_node(
		cx: &mut Ctx,
		this: ArgId,
		mth: MethodId,
		insn: InsnId,
	) -> Option<ArgId> {
		Self::wrap_instruction_method_node_insn_node_boolean(cx, this, mth, insn, true)
	}

	/// Java `wrapInstruction(MethodNode mth, InsnNode insn, boolean unbind)`.
	pub fn wrap_instruction_method_node_insn_node_boolean(
		cx: &mut Ctx,
		this: ArgId,
		mth: MethodId,
		insn: InsnId,
		unbind: bool,
	) -> Option<ArgId> {
		let parent = cx.body().args[this].parent_insn;
		let parent = match parent {
			Some(parent) => parent,
			None => return None,
		};
		if parent == insn {
			tracing::debug!("Can't wrap instruction info itself: {}", InsnNode::to_jstring(cx, insn));
			return None;
		}
		let i = get_arg_index(cx, parent, this);
		if i == -1 {
			return None;
		}
		if InsnNode::get_type(cx, insn) == InsnType::MOVE && Self::is_register(cx, this) {
			// Preserve the variable name for a move (for-each iteration variable).
			let name = RegisterArg::get_name(cx, this);
			if let Some(name) = name {
				let arg = InsnNode::get_arg(cx, insn, 0);
				if Self::is_register(cx, arg) {
					RegisterArg::set_name_if_unknown(cx, arg, Some(name));
				} else if Self::is_insn_wrap(cx, arg) {
					let wrap_insn = InsnWrapArg::get_wrap_insn(cx, arg);
					let register_arg = InsnNode::get_result(cx, wrap_insn);
					if let Some(register_arg) = register_arg {
						RegisterArg::set_name_if_unknown(cx, register_arg, Some(name));
					}
				}
			}
		}
		let res_arg = InsnNode::get_result(cx, insn);
		let arg = wrap_insn_into_arg(cx, insn);
		let old_arg = InsnNode::get_arg(cx, parent, i);
		if Self::get_type(cx, arg).as_ref().is_some_and(|type_| ArgType::same(type_, &arg_type::UNKNOWN)) {
			// Restore the argument type if the wrapped instruction is missing a result.
			let old_type = Self::get_type(cx, old_arg);
			Self::set_type(cx, arg, old_type);
		}
		InsnNode::set_arg(cx, parent, i, arg);
		insn_remover::unbind_arg_usage(cx, Some(mth), old_arg);
		if unbind {
			insn_remover::unbind_arg_usage(cx, Some(mth), this);
		}
		if res_arg.is_some() && !cx.body().insns[insn].contains_a_flag(AFlag::FORCE_ASSIGN_INLINE) {
			// Result is not needed in the wrapped instruction.
			insn_remover::unbind_result(cx, Some(mth), insn);
			InsnNode::set_result(cx, insn, None);
		}
		Some(arg)
	}
}

fn get_arg_index(cx: &Ctx, parent: InsnId, arg: ArgId) -> i32 {
	let count = InsnNode::get_args_count(cx, parent);
	let mut i: i32 = 0;
	while i < count {
		// Java `==`: identity, not the argument subclass's equals().
		if InsnNode::get_arg(cx, parent, i) == arg {
			return i;
		}
		i = i.wrapping_add(1);
	}
	-1
}

pub fn wrap_insn_into_arg(cx: &mut Ctx, insn: InsnId) -> ArgId {
	let type_ = InsnNode::get_type(cx, insn);
	if type_ == InsnType::CONST || type_ == InsnType::MOVE {
		if cx.body().insns[insn].contains_a_flag(AFlag::FORCE_ASSIGN_INLINE) {
			let res_arg = InsnNode::get_result(cx, insn);
			let arg = wrap(cx, insn);
			if let Some(res_arg) = res_arg {
				let res_type = InsnArg::get_type(cx, res_arg);
				InsnArg::set_type(cx, arg, res_type);
			}
			return arg;
		} else {
			let arg = InsnNode::get_arg(cx, insn, 0);
			cx.body_mut().insns[insn].add_a_flag(AFlag::DONT_GENERATE);
			return arg;
		}
	}
	wrap_arg(cx, insn)
}

/// Prefer wrap_insn_into_arg; this method does not support MOVE or CONST instructions.
pub fn wrap_arg(cx: &mut Ctx, insn: InsnId) -> ArgId {
	let res_arg = InsnNode::get_result(cx, insn);
	let arg = wrap(cx, insn);
	match InsnNode::get_type(cx, insn) {
		InsnType::CONST | InsnType::MOVE => {
			let mut message = JStrBuilder::new();
			message.append_str("Don't wrap MOVE or CONST insns: ");
			message.append(&InsnNode::to_jstring(cx, insn));
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message.build()));
		}
		InsnType::CONST_STR => {
			InsnArg::set_type(cx, arg, Some(arg_type::STRING.clone()));
			if let Some(res_arg) = res_arg {
				InsnArg::set_type(cx, res_arg, Some(arg_type::STRING.clone()));
			}
		}
		InsnType::CONST_CLASS => {
			InsnArg::set_type(cx, arg, Some(arg_type::CLASS.clone()));
			if let Some(res_arg) = res_arg {
				InsnArg::set_type(cx, res_arg, Some(arg_type::CLASS.clone()));
			}
		}
		_ => {
			if let Some(res_arg) = res_arg {
				let res_type = InsnArg::get_type(cx, res_arg);
				InsnArg::set_type(cx, arg, res_type);
			}
		}
	}
	arg
}

impl InsnArg {
	/// Java base implementation returns false; LiteralArg supplies the override.
	pub fn is_zero_literal(cx: &Ctx, this: ArgId) -> bool {
		match &cx.body().args[this].kind {
			InsnArgKind::LiteralArg(_) => LiteralArg::is_zero_literal(cx, this),
			_ => false,
		}
	}

	pub fn is_zero_const(cx: &Ctx, this: ArgId) -> bool {
		if Self::is_zero_literal(cx, this) {
			return true;
		}
		if Self::is_insn_wrap(cx, this) {
			let wrap_insn = InsnWrapArg::get_wrap_insn(cx, this);
			if InsnNode::get_type(cx, wrap_insn) == InsnType::CONST {
				let arg = InsnNode::get_arg(cx, wrap_insn, 0);
				return Self::is_zero_literal(cx, arg);
			}
		}
		false
	}

	pub fn is_false(cx: &Ctx, this: ArgId) -> bool {
		if Self::is_literal(cx, this) {
			return LiteralArg::get_literal(cx, this) == 0
				&& Self::get_type(cx, this).as_ref().is_some_and(|type_| type_ == &*arg_type::BOOLEAN);
		}
		false
	}

	pub fn is_true(cx: &Ctx, this: ArgId) -> bool {
		if Self::is_literal(cx, this) {
			return LiteralArg::get_literal(cx, this) == 1
				&& Self::get_type(cx, this).as_ref().is_some_and(|type_| type_ == &*arg_type::BOOLEAN);
		}
		false
	}

	pub fn is_this(cx: &Ctx, this: ArgId) -> bool {
		cx.body().args[this].typed.attr_node.contains_a_flag(AFlag::THIS)
	}

	/// Includes 'this' from other classes, often found in anonymous classes.
	pub fn is_any_this(cx: &Ctx, this: ArgId) -> bool {
		if cx.body().args[this].typed.attr_node.contains_a_flag(AFlag::THIS) {
			return true;
		}
		let wrapped_insn = Self::unwrap(cx, this);
		if let Some(wrapped_insn) = wrapped_insn {
			if InsnNode::get_type(cx, wrapped_insn) == InsnType::IGET {
				let arg = InsnNode::get_arg(cx, wrapped_insn, 0);
				return Self::is_any_this(cx, arg);
			}
		}
		false
	}

	pub fn unwrap(cx: &Ctx, this: ArgId) -> Option<InsnId> {
		if Self::is_insn_wrap(cx, this) {
			return Some(InsnWrapArg::get_wrap_insn(cx, this));
		}
		None
	}

	pub fn is_const(cx: &Ctx, this: ArgId) -> bool {
		Self::is_literal(cx, this)
			|| (Self::is_insn_wrap(cx, this)
				&& InsnNode::is_const_insn(cx, InsnWrapArg::get_wrap_insn(cx, this)))
	}

	pub fn is_same_const(cx: &Ctx, this: ArgId, other: ArgId) -> bool {
		if Self::is_const(cx, this) && Self::is_const(cx, other) {
			return Self::java_equals(cx, this, other);
		}
		false
	}

	/// Java `isSameVar(RegisterArg arg)`; `Option` because callers pass the nullable
	/// `InsnNode.getResult()` (MarkMethodsForInline.java:104).
	pub fn is_same_var_register_arg(cx: &Ctx, this: ArgId, arg: Option<ArgId>) -> bool {
		let arg = match arg {
			Some(arg) => arg,
			None => return false,
		};
		if Self::is_register(cx, this) {
			return RegisterArg::same_reg_and_s_var(cx, this, arg);
		}
		false
	}

	/// Java `isSameVar(SSAVar ssaVar)`; Objects.equals uses SSAVar's Java equality.
	pub fn is_same_var_ssa_var(cx: &Ctx, this: ArgId, ssa_var: Option<SsaVarId>) -> bool {
		let ssa_var = match ssa_var {
			Some(ssa_var) => ssa_var,
			None => return false,
		};
		if Self::is_register(cx, this) {
			let this_ssa_var = RegisterArg::get_s_var(cx, this);
			return match this_ssa_var {
				Some(this_ssa_var) => SSAVar::java_equals(cx, this_ssa_var, ssa_var),
				None => false,
			};
		}
		false
	}

	pub fn is_same_code_var(cx: &Ctx, this: ArgId, arg: ArgId) -> bool {
		// JAVA: arg == null unreachable — isSameCodeVar has no Java caller passing null (guide Q3).
		if Self::is_register(cx, this) {
			return RegisterArg::same_code_var(cx, this, arg);
		}
		false
	}

	pub fn is_use_var(cx: &Ctx, this: ArgId, arg: ArgId) -> bool {
		insn_utils::contains_var_insn_arg_register_arg(cx, this, arg)
	}

	/// Java protected final generic method: an ArgId retains the subclass of the copy.
	pub(crate) fn copy_common_params(cx: &mut Ctx, this: ArgId, copy: ArgId) -> ArgId {
		// JAVA: copy == this unreachable — copyCommonParams is only called from duplicate() with a fresh arg.
		let (copy_data, this_data) = cx.body_mut().args.get2_mut(copy, this);
		copy_data.typed.attr_node.copy_attributes_from_attr_node(&this_data.typed.attr_node);
		let parent_insn = cx.body().args[this].parent_insn;
		Self::set_parent_insn(cx, copy, parent_insn);
		copy
	}

	/// Java abstract duplicate(): virtual dispatch to the concrete argument class.
	pub fn duplicate(cx: &mut Ctx, this: ArgId) -> ArgId {
		match &cx.body().args[this].kind {
			InsnArgKind::RegisterArg(_) => RegisterArg::duplicate(cx, this),
			InsnArgKind::LiteralArg(_) => LiteralArg::duplicate(cx, this),
			InsnArgKind::InsnWrapArg(_) => InsnWrapArg::duplicate(cx, this),
			InsnArgKind::NamedArg(_) => NamedArg::duplicate(cx, this),
		}
	}

	/// Java base returns this.toString(); every concrete class overrides toShortString().
	pub fn to_short_string(cx: &Ctx, this: ArgId) -> JStr {
		match &cx.body().args[this].kind {
			InsnArgKind::RegisterArg(_) => RegisterArg::to_short_string(cx, this),
			InsnArgKind::LiteralArg(_) => LiteralArg::to_short_string(cx, this),
			InsnArgKind::InsnWrapArg(_) => InsnWrapArg::to_short_string(cx, this),
			InsnArgKind::NamedArg(_) => NamedArg::to_short_string(cx, this),
		}
	}

	// Inherited virtual entry points for the closed argument hierarchy.

	/// Java `super()` of the subclass constructors (guide v2.2 Q5): builds the embedded base
	/// before arena allocation; `parentInsn` and `Typed.type` start null.
	pub(crate) fn new_kind(kind: InsnArgKind) -> InsnArg {
		InsnArg { typed: Typed::new(), parent_insn: None, kind }
	}

	/// Same as `new_kind` (the Java implicit `super()` of the subclass constructors).
	pub(crate) fn new(kind: InsnArgKind) -> InsnArg {
		Self::new_kind(kind)
	}

	pub fn get_type(cx: &Ctx, this: ArgId) -> Option<ArgType> {
		let body = cx.body();
		let arg = &body.args[this];
		match &arg.kind {
			InsnArgKind::RegisterArg(_) => Some(RegisterArg::get_type_in(body, this)),
			_ => arg.typed.get_type(),
		}
	}

	pub fn set_type(cx: &mut Ctx, this: ArgId, type_: Option<ArgType>) {
		match &cx.body().args[this].kind {
			InsnArgKind::RegisterArg(_) => match type_ {
				Some(type_) => RegisterArg::set_type(cx, this, type_),
				None => {
					// RegisterArg.setType(null): same checks as RegisterArg.setType / SSAVar.setType.
					let s_var = match RegisterArg::get_s_var(cx, this) {
						Some(s_var) => s_var,
						None => {
							let mut message = JStrBuilder::new();
							message.append_str("Can't change type for register without SSA variable: ");
							message.append(&RegisterArg::to_jstring(cx, this));
							throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message.build()));
						}
					};
					// JAVA: `imType != null && !imType.equals(null)` always throws when imType is set.
					if let Some(im_type) = SSAVar::get_immutable_type(cx, s_var) {
						let mut message = JStrBuilder::new();
						message.append_str("Can't change immutable type ");
						message.append(&im_type.to_jstring());
						message.append_str(" to null for ");
						message.append(&SSAVar::to_jstring(cx, s_var));
						throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, message.build()));
					}
					// JAVA: updateType(null) -> typeInfo.setType(null) / codeVar.setType(null). Only the
					// static type is nullable here (PORTING.md resolved question 14a): TypeInfo.type and
					// CodeVar.type are non-null (OWNERSHIP.tsv), and the Java readers of the stored null
					// (`getType().isTypeKnown()`, `ArgType.equals`, codegen) dereference it, so the NPE
					// is raised at the store instead of at the next read.
					panic!("NPE: InsnArg.java:139 / SSAVar.java:124: RegisterArg.setType(null) stores a null type")
				}
			},
			InsnArgKind::LiteralArg(_) => LiteralArg::set_type(cx, this, type_),
			_ => cx.body_mut().args[this].typed.set_type(type_),
		}
	}

	pub fn is_type_immutable(cx: &Ctx, this: ArgId) -> bool {
		let body = cx.body();
		let arg = &body.args[this];
		match &arg.kind {
			InsnArgKind::RegisterArg(_) => RegisterArg::is_type_immutable_in(body, this),
			_ => arg.typed.is_type_immutable(),
		}
	}

	/// Java `equals(Object)`: virtual dispatch; no caller passes null (guide v2.1 question 4).
	pub fn java_equals(cx: &Ctx, this: ArgId, other: ArgId) -> bool {
		let body = cx.body();
		match &body.args[this].kind {
			InsnArgKind::RegisterArg(_) => RegisterArg::java_equals_in(body, this, other),
			InsnArgKind::LiteralArg(_) => LiteralArg::java_equals(cx, this, other),
			InsnArgKind::InsnWrapArg(_) => InsnWrapArg::java_equals(cx, this, other),
			InsnArgKind::NamedArg(_) => NamedArg::java_equals(cx, this, other),
		}
	}

	pub fn hash_code(cx: &Ctx, this: ArgId) -> i32 {
		match &cx.body().args[this].kind {
			InsnArgKind::RegisterArg(_) => RegisterArg::hash_code(cx, this),
			InsnArgKind::LiteralArg(_) => LiteralArg::hash_code(cx, this),
			InsnArgKind::InsnWrapArg(_) => InsnWrapArg::hash_code(cx, this),
			InsnArgKind::NamedArg(_) => NamedArg::hash_code(cx, this),
		}
	}

	pub fn to_jstring(cx: &Ctx, this: ArgId) -> JStr {
		match &cx.body().args[this].kind {
			InsnArgKind::RegisterArg(_) => RegisterArg::to_jstring(cx, this),
			InsnArgKind::LiteralArg(_) => LiteralArg::to_jstring(cx, this),
			InsnArgKind::InsnWrapArg(_) => InsnWrapArg::to_jstring(cx, this),
			InsnArgKind::NamedArg(_) => NamedArg::to_jstring(cx, this),
		}
	}
}

/// `ir::insn_tree::DetachedCopy` (PORTING.md resolved question 11f/17f): field-for-field copy of
/// the embedded `Typed`/`AttrNode` base (attribute handles shared, as `AttributeStorage.addAll`),
/// `parentInsn` through `m.parent_insn`, subclass payload through its own `DetachedCopy`
/// (RegisterArg maps `sVar` via `m.ssa_var`, InsnWrapArg maps `wrappedInsn` via `m.insn`).
/// Registers no SSA uses.
impl DetachedCopy for InsnArg {
	fn detached_copy(&self, m: &mut dyn IdMap) -> Self {
		let mut typed = Typed::new();
		typed.attr_node.copy_attributes_from_attr_node(&self.typed.attr_node);
		typed.type_ = self.typed.type_.clone();
		let parent_insn = self.parent_insn.map(|id| m.parent_insn(id));
		let kind = self.kind.detached_copy(m);
		InsnArg { typed, parent_insn, kind }
	}
}

/// Subclass payload copy: each payload implements `DetachedCopy` in its own file
/// (register_arg.rs, literal_arg.rs, insn_wrap_arg.rs, named_arg.rs), since their fields are private.
impl DetachedCopy for InsnArgKind {
	fn detached_copy(&self, m: &mut dyn IdMap) -> Self {
		match self {
			InsnArgKind::RegisterArg(p) => InsnArgKind::RegisterArg(p.detached_copy(m)),
			InsnArgKind::LiteralArg(p) => InsnArgKind::LiteralArg(p.detached_copy(m)),
			InsnArgKind::InsnWrapArg(p) => InsnArgKind::InsnWrapArg(p.detached_copy(m)),
			InsnArgKind::NamedArg(p) => InsnArgKind::NamedArg(Box::new(p.detached_copy(m))),
		}
	}
}

/// Java `Object.toString()` on an InsnArg held generically (`Utils.listToString(arguments)`).
impl JavaToString for ArgId {
	fn java_to_string(&self, cx: &Ctx) -> JStr {
		InsnArg::to_jstring(cx, *self)
	}
}

// Java `InsnArg extends Typed extends AttrNode`: IAttributeNode through the embedded base.
forward_attribute_node!(InsnArg, typed, attr_node);

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for InsnArg {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.typed.attr_node.trace(m);
		self.parent_insn.trace(m);
		match &self.kind {
			InsnArgKind::RegisterArg(r) => r.trace(m),
			InsnArgKind::InsnWrapArg(w) => w.trace(m),
			InsnArgKind::LiteralArg(_) | InsnArgKind::NamedArg(_) => {}
		}
	}
}
