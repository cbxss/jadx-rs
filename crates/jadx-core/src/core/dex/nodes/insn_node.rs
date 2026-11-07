// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/InsnNode.java

//! Java `public class InsnNode extends LineAttrNode`.
//!
//! TYPES.tsv: scope `body`, Rust `InsnId`, equality `identity`. The object lives in
//! `MethodBody.insns`; instance methods are associated functions taking `cx` and the `InsnId`.
//!
//! PORTING.md resolved questions 2 and 5: every Java subclass is a variant of `InsnNodeKind`
//! (`InsnNodeKind::InsnNode` for the instantiable base). The subclass file holds the subclass
//! constructor and override bodies; the methods here that Java subclasses override match on the
//! kind and delegate. Each overridable method also has a `<name>_base` twin with the base body
//! for subclasses' `super.<name>(..)` calls (it never re-dispatches for `this`).
//!
//! Overrides (from the Java subclasses):
//! - `copy`: every concrete subclass except `SwitchData` (which reaches the base and throws).
//! - `isSame`: ArithNode, ConstClassNode, ConstStringNode, FillArrayData, FillArrayInsn,
//!   FilledNewArrayNode, IfNode, IndexInsnNode, InvokeCustomNode, InvokeCustomRawNode, InvokeNode,
//!   InvokePolymorphicNode, NewArrayNode, SwitchInsn, ConstructorInsn, TernaryInsn.
//! - `toString`: every subclass.
//! - `getArg`, `removeArg` (both), `addArg`, `setArg`: PhiInsn.
//! - `replaceArg`: PhiInsn, TernaryInsn.
//! - `getRegisterArgs`, `visitInsns(Consumer)`, `rebindArgs`: TernaryInsn.

use jadx_input_api::api::plugins::input::data::attributes::i_jadx_attr_type::AttrTypeKey;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::attr_node::{forward_attribute_node, AttrNode};
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::attributes::nodes::line_attr_node::LineAttrNode;
use crate::core::dex::instructions::arith_node::ArithNode;
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::instructions::args::insn_arg::{self, InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::const_class_node::ConstClassNode;
use crate::core::dex::instructions::const_string_node::ConstStringNode;
use crate::core::dex::instructions::fill_array_data::FillArrayData;
use crate::core::dex::instructions::fill_array_insn::FillArrayInsn;
use crate::core::dex::instructions::filled_new_array_node::FilledNewArrayNode;
use crate::core::dex::instructions::goto_node::GotoNode;
use crate::core::dex::instructions::if_node::IfNode;
use crate::core::dex::instructions::index_insn_node::IndexInsnNode;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_custom_node::InvokeCustomNode;
use crate::core::dex::instructions::invoke_custom_raw_node::InvokeCustomRawNode;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::invoke_polymorphic_node::InvokePolymorphicNode;
use crate::core::dex::instructions::java::jsr_node::JsrNode;
use crate::core::dex::instructions::mods::constructor_insn::ConstructorInsn;
use crate::core::dex::instructions::mods::ternary_insn::TernaryInsn;
use crate::core::dex::instructions::new_array_node::NewArrayNode;
use crate::core::dex::instructions::phi_insn::PhiInsn;
use crate::core::dex::instructions::switch_data::SwitchData;
use crate::core::dex::instructions::switch_insn::SwitchInsn;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::{insn_remover, insn_utils, utils};
use crate::ir::arena::ArenaId;
use crate::ir::context::{Ctx, JavaToString, MethodBody};
use crate::ir::insn_tree::{DetachedCopy, IdMap};
use crate::ir::{ArgId, InsnId, MethodId};
use crate::java::exceptions::{throw, JavaThrowable, ILLEGAL_ARGUMENT_EXCEPTION};
use crate::java::hash;
use crate::java::{ArrayListItr, JList, JStr, JStrBuilder};

/// Subclass data of an `InsnNode` arena object (Java runtime class). Payloads are the subclass
/// structs defined in the subclass files; abstract intermediates (`TargetInsnNode`,
/// `BaseInvokeNode`) have no instances and so no variant.
///
/// Layout only (PORTING.md 25 L3): payloads larger than 8 B (12 B for 4-byte-aligned ones) are
/// boxed so the kind stays 16 B, except `IndexInsnNode` (very common), which fits through
/// `InsnIndex`'s tag niche.
pub enum InsnNodeKind {
	InsnNode,
	ArithNode(ArithNode),
	ConstClassNode(ConstClassNode),
	ConstStringNode(Box<ConstStringNode>),
	FillArrayData(Box<FillArrayData>),
	FillArrayInsn(FillArrayInsn),
	FilledNewArrayNode(FilledNewArrayNode),
	GotoNode(GotoNode),
	IfNode(Box<IfNode>),
	IndexInsnNode(IndexInsnNode),
	InvokeCustomNode(Box<InvokeCustomNode>),
	InvokeCustomRawNode(Box<InvokeCustomRawNode>),
	InvokeNode(InvokeNode),
	InvokePolymorphicNode(Box<InvokePolymorphicNode>),
	NewArrayNode(NewArrayNode),
	PhiInsn(Box<PhiInsn>),
	SwitchData(Box<SwitchData>),
	SwitchInsn(Box<SwitchInsn>),
	JsrNode(JsrNode),
	ConstructorInsn(ConstructorInsn),
	TernaryInsn(TernaryInsn),
}

impl InsnNodeKind {
	/// Java `getClass().getSimpleName()` of the runtime class.
	pub fn simple_name(&self) -> &'static str {
		match self {
			InsnNodeKind::InsnNode => "InsnNode",
			InsnNodeKind::ArithNode(_) => "ArithNode",
			InsnNodeKind::ConstClassNode(_) => "ConstClassNode",
			InsnNodeKind::ConstStringNode(_) => "ConstStringNode",
			InsnNodeKind::FillArrayData(_) => "FillArrayData",
			InsnNodeKind::FillArrayInsn(_) => "FillArrayInsn",
			InsnNodeKind::FilledNewArrayNode(_) => "FilledNewArrayNode",
			InsnNodeKind::GotoNode(_) => "GotoNode",
			InsnNodeKind::IfNode(_) => "IfNode",
			InsnNodeKind::IndexInsnNode(_) => "IndexInsnNode",
			InsnNodeKind::InvokeCustomNode(_) => "InvokeCustomNode",
			InsnNodeKind::InvokeCustomRawNode(_) => "InvokeCustomRawNode",
			InsnNodeKind::InvokeNode(_) => "InvokeNode",
			InsnNodeKind::InvokePolymorphicNode(_) => "InvokePolymorphicNode",
			InsnNodeKind::NewArrayNode(_) => "NewArrayNode",
			InsnNodeKind::PhiInsn(_) => "PhiInsn",
			InsnNodeKind::SwitchData(_) => "SwitchData",
			InsnNodeKind::SwitchInsn(_) => "SwitchInsn",
			InsnNodeKind::JsrNode(_) => "JsrNode",
			InsnNodeKind::ConstructorInsn(_) => "ConstructorInsn",
			InsnNodeKind::TernaryInsn(_) => "TernaryInsn",
		}
	}
}

/// Java `public class InsnNode extends LineAttrNode`.
pub struct InsnNode {
	/// Java `extends LineAttrNode` (embedded base).
	pub(crate) line_attr_node: LineAttrNode,
	/// Java runtime class (subclass data).
	pub(crate) kind: InsnNodeKind,
	/// Java `protected final InsnType insnType;`
	pub(crate) insn_type: InsnType,
	/// Java `private RegisterArg result;` (OWNERSHIP.tsv: `Option<ArgId>`).
	result: Option<ArgId>,
	/// Java `private final List<InsnArg> arguments;` — `Collections.emptyList()` (immutable, its
	/// mutators throw UOE like the JDK) when constructed with `argsCount == 0`.
	pub(crate) arguments: JList<ArgId>,
	/// Java `protected int offset;`
	pub(crate) offset: i32,
}

// PORTING.md 25 L3: 6.8M live insns on Spotify.
const _: () = assert!(std::mem::size_of::<InsnNodeKind>() == 16);
const _: () = assert!(std::mem::size_of::<InsnNode>() == 80);

/// Java `new ArrayList<>(argsCount)`: negative capacity throws.
fn new_array_list(args_count: i32) -> JList<ArgId> {
	if args_count < 0 {
		let mut sb = JStrBuilder::new();
		sb.append_str("Illegal Capacity: ");
		sb.append_str(&args_count.to_string());
		throw(JavaThrowable::new(&ILLEGAL_ARGUMENT_EXCEPTION, sb.build()));
	}
	JList::with_capacity(args_count as usize)
}

/// Java `Objects.equals(a, b)` on two `InsnArg` references (`a == b || (a != null && a.equals(b))`).
fn objects_equals_arg(cx: &Ctx<'_>, a: Option<ArgId>, b: Option<ArgId>) -> bool {
	if a == b {
		return true;
	}
	match (a, b) {
		(Some(a), Some(b)) => InsnArg::java_equals(cx, a, b),
		_ => false,
	}
}

/// Java `Objects.equals(list, otherList)` for two `List<InsnArg>` (`AbstractList.equals`).
fn list_equals_args(cx: &Ctx<'_>, a: &[ArgId], b: &[ArgId]) -> bool {
	if a.len() != b.len() {
		return false;
	}
	for i in 0..a.len() {
		if !InsnArg::java_equals(cx, a[i], b[i]) {
			return false;
		}
	}
	true
}

impl InsnNode {
	/// Java `super(type, argsCount)` of the subclass constructors (resolved question 5): builds the
	/// base part before arena allocation. No arguments are attached here.
	pub(crate) fn new_kind(kind: InsnNodeKind, type_: InsnType, args_count: i32) -> InsnNode {
		// Java: this(type, argsCount == 0 ? Collections.emptyList() : new ArrayList<>(argsCount));
		let arguments = if args_count == 0 { JList::empty_list() } else { new_array_list(args_count) };
		InsnNode {
			line_attr_node: LineAttrNode::new(),
			kind,
			insn_type: type_,
			result: None,
			arguments,
			offset: -1,
		}
	}

	/// Java `public InsnNode(InsnType type, int argsCount)`.
	pub fn new_insn_type_int(cx: &mut Ctx<'_>, type_: InsnType, args_count: i32) -> InsnId {
		let node = Self::new_kind(InsnNodeKind::InsnNode, type_, args_count);
		cx.body_mut().insns.alloc(node)
	}

	/// Java `public InsnNode(InsnType type, List<InsnArg> args)`. The caller's list is stored
	/// (PORTING.md: take ownership; no caller relies on the aliasing).
	pub fn new_insn_type_list(cx: &mut Ctx<'_>, type_: InsnType, args: JList<ArgId>) -> InsnId {
		let node = InsnNode {
			line_attr_node: LineAttrNode::new(),
			kind: InsnNodeKind::InsnNode,
			insn_type: type_,
			result: None,
			arguments: args,
			offset: -1,
		};
		let this = cx.body_mut().insns.alloc(node);
		let mut it = ArrayListItr::new(&cx.body().insns[this].arguments);
		while it.has_next(&cx.body().insns[this].arguments) {
			let arg = it.next(&cx.body().insns[this].arguments);
			Self::attach_arg(cx, this, arg);
		}
		this
	}
}

/// Java `public static InsnNode wrapArg(InsnArg arg)`.
pub fn wrap_arg(cx: &mut Ctx<'_>, arg: ArgId) -> InsnId {
	let insn = InsnNode::new_insn_type_int(cx, InsnType::ONE_ARG, 1);
	InsnNode::add_arg(cx, insn, arg);
	insn
}

impl InsnNode {
	/// Java `public void setResult(@Nullable RegisterArg res)`.
	pub fn set_result(cx: &mut Ctx<'_>, this: InsnId, res: Option<ArgId>) {
		cx.body_mut().insns[this].result = res;
		if let Some(res) = res {
			InsnArg::set_parent_insn(cx, res, Some(this));
			let ssa_var = RegisterArg::get_s_var(cx, res);
			if let Some(ssa_var) = ssa_var {
				SSAVar::set_assign(cx, ssa_var, res);
			}
		}
	}

	/// Java `public void addArg(InsnArg arg)` (overridden by PhiInsn).
	pub fn add_arg(cx: &mut Ctx<'_>, this: InsnId, arg: ArgId) {
		match &cx.body().insns[this].kind {
			InsnNodeKind::PhiInsn(_) => PhiInsn::add_arg(cx, this, arg),
			_ => Self::add_arg_base(cx, this, arg),
		}
	}

	/// Base `InsnNode.addArg` body (`super.addArg(arg)`).
	pub fn add_arg_base(cx: &mut Ctx<'_>, this: InsnId, arg: ArgId) {
		cx.body_mut().insns[this].arguments.add(arg);
		Self::attach_arg(cx, this, arg);
	}

	/// Java `public void setArg(int n, InsnArg arg)` (overridden by PhiInsn).
	pub fn set_arg(cx: &mut Ctx<'_>, this: InsnId, n: i32, arg: ArgId) {
		match &cx.body().insns[this].kind {
			InsnNodeKind::PhiInsn(_) => PhiInsn::set_arg(cx, this, n, arg),
			_ => Self::set_arg_base(cx, this, n, arg),
		}
	}

	/// Base `InsnNode.setArg` body (`super.setArg(n, arg)`).
	pub fn set_arg_base(cx: &mut Ctx<'_>, this: InsnId, n: i32, arg: ArgId) {
		cx.body_mut().insns[this].arguments.set(n as usize, arg);
		Self::attach_arg(cx, this, arg);
	}

	/// Java `protected void attachArg(InsnArg arg)`.
	pub fn attach_arg(cx: &mut Ctx<'_>, this: InsnId, arg: ArgId) {
		InsnArg::set_parent_insn(cx, arg, Some(this));
		if InsnArg::is_register(cx, arg) {
			let reg = arg;
			let ssa_var = RegisterArg::get_s_var(cx, reg);
			if let Some(ssa_var) = ssa_var {
				SSAVar::use_(cx, ssa_var, reg);
			}
		}
	}

	/// Read-only view of the subclass variant (no Java counterpart). This stands in for Java
	/// `instanceof` checks (e.g. Kotlin `is IndexInsnNode` / `is InvokeNode` in plugins), which
	/// cannot read the crate-internal `MethodBody.insns` from outside jadx-core.
	/// NOTE (guide gap): accessor added for out-of-crate plugin code; PORTING.md has no rule yet
	/// for exposing `InsnNodeKind` to other crates.
	pub fn get_kind<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a InsnNodeKind {
		&cx.body().insns[this].kind
	}

	/// Java `public InsnType getType()`.
	#[inline]
	pub fn get_type(cx: &Ctx<'_>, this: InsnId) -> InsnType {
		cx.body().insns[this].insn_type
	}

	/// Java `public RegisterArg getResult()`.
	#[inline]
	pub fn get_result(cx: &Ctx<'_>, this: InsnId) -> Option<ArgId> {
		cx.body().insns[this].result
	}

	/// Java `public Iterable<InsnArg> getArguments()` (live view).
	#[inline]
	pub fn get_arguments<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a [ArgId] {
		&cx.body().insns[this].arguments
	}

	/// Java `public List<InsnArg> getArgList()` (live list).
	pub fn get_arg_list<'a>(cx: &'a Ctx<'_>, this: InsnId) -> &'a JList<ArgId> {
		&cx.body().insns[this].arguments
	}

	/// Java `public int getArgsCount()`.
	pub fn get_args_count(cx: &Ctx<'_>, this: InsnId) -> i32 {
		cx.body().insns[this].arguments.len() as i32
	}

	/// Java `public InsnArg getArg(int n)` (overridden by PhiInsn).
	pub fn get_arg(cx: &Ctx<'_>, this: InsnId, n: i32) -> ArgId {
		let insn = &cx.body().insns[this];
		match &insn.kind {
			InsnNodeKind::PhiInsn(_) => PhiInsn::get_arg(cx, this, n),
			// JAVA: `arguments.get(n)`: IOOBE with the message of the list class (an insn built
			// with argsCount 0 holds `Collections.emptyList()`: `Index: n`)
			_ => *insn.arguments.java_get(n),
		}
	}

	/// Base `InsnNode.getArg` body (`super.getArg(n)`).
	pub fn get_arg_base(cx: &Ctx<'_>, this: InsnId, n: i32) -> ArgId {
		*cx.body().insns[this].arguments.java_get(n)
	}

	/// Java `public boolean containsArg(InsnArg arg)` (identity comparison).
	pub fn contains_arg(cx: &Ctx<'_>, this: InsnId, arg: ArgId) -> bool {
		let arguments = &cx.body().insns[this].arguments;
		if arguments.is_empty() {
			return false;
		}
		for &a in arguments.iter() {
			if a == arg {
				return true;
			}
		}
		false
	}

	/// Java `public boolean containsVar(RegisterArg arg)`.
	pub fn contains_var(cx: &Ctx<'_>, this: InsnId, arg: ArgId) -> bool {
		let arguments = &cx.body().insns[this].arguments;
		if arguments.is_empty() {
			return false;
		}
		insn_utils::contains_var_list_register_arg(cx, arguments, arg)
	}

	/// Replace instruction arg with another using recursive search.
	/// Java `public boolean replaceArg(InsnArg from, InsnArg to)` (overridden by PhiInsn,
	/// TernaryInsn).
	pub fn replace_arg(cx: &mut Ctx<'_>, this: InsnId, from: ArgId, to: ArgId) -> bool {
		match &cx.body().insns[this].kind {
			InsnNodeKind::PhiInsn(_) => PhiInsn::replace_arg(cx, this, from, to),
			InsnNodeKind::TernaryInsn(_) => TernaryInsn::replace_arg(cx, this, from, to),
			_ => Self::replace_arg_base(cx, this, from, to),
		}
	}

	/// Base `InsnNode.replaceArg` body (`super.replaceArg(from, to)`).
	pub fn replace_arg_base(cx: &mut Ctx<'_>, this: InsnId, from: ArgId, to: ArgId) -> bool {
		let count = Self::get_args_count(cx, this);
		for i in 0..count {
			let arg = cx.body().insns[this].arguments[i as usize];
			if arg == from {
				insn_remover::unbind_arg_usage(cx, None, arg);
				Self::set_arg(cx, this, i, to);
				return true;
			}
			if InsnArg::is_insn_wrap(cx, arg) {
				let wrap_insn = InsnWrapArg::get_wrap_insn(cx, arg);
				if Self::replace_arg(cx, wrap_insn, from, to) {
					return true;
				}
			}
		}
		false
	}

	/// Java `protected boolean removeArg(InsnArg arg)` (overridden by PhiInsn).
	pub fn remove_arg_insn_arg(cx: &mut Ctx<'_>, this: InsnId, arg: ArgId) -> bool {
		match &cx.body().insns[this].kind {
			InsnNodeKind::PhiInsn(_) => PhiInsn::remove_arg_insn_arg(cx, this, arg),
			_ => Self::remove_arg_insn_arg_base(cx, this, arg),
		}
	}

	/// Base `InsnNode.removeArg(InsnArg)` body.
	pub fn remove_arg_insn_arg_base(cx: &mut Ctx<'_>, this: InsnId, arg: ArgId) -> bool {
		let index = Self::get_arg_index(cx, this, arg);
		if index == -1 {
			return false;
		}
		Self::remove_arg_int(cx, this, index);
		true
	}

	/// Java `public InsnArg removeArg(int index)` (overridden by PhiInsn).
	pub fn remove_arg_int(cx: &mut Ctx<'_>, this: InsnId, index: i32) -> ArgId {
		match &cx.body().insns[this].kind {
			InsnNodeKind::PhiInsn(_) => PhiInsn::remove_arg_int(cx, this, index),
			_ => Self::remove_arg_int_base(cx, this, index),
		}
	}

	/// Base `InsnNode.removeArg(int)` body (`super.removeArg(index)`).
	pub fn remove_arg_int_base(cx: &mut Ctx<'_>, this: InsnId, index: i32) -> ArgId {
		// JAVA: `arguments.get(index)` checks the index first (message of the list class)
		let arg = *cx.body().insns[this].arguments.java_get(index);
		cx.body_mut().insns[this].arguments.remove_at(index as usize);
		insn_remover::unbind_arg_usage(cx, None, arg);
		arg
	}

	/// Java `public int getArgIndex(InsnArg arg)` (identity comparison).
	pub fn get_arg_index(cx: &Ctx<'_>, this: InsnId, arg: ArgId) -> i32 {
		let arguments = &cx.body().insns[this].arguments;
		for (i, &a) in arguments.iter().enumerate() {
			if arg == a {
				return i as i32;
			}
		}
		-1
	}

	/// Java `protected void addReg(InsnData insn, int i, ArgType type)`.
	pub fn add_reg_insn_data_int_arg_type(cx: &mut Ctx<'_>, this: InsnId, insn: &dyn InsnData, i: i32, type_: ArgType) {
		let reg = insn_arg::reg_insn_data_int_arg_type(cx, insn, i, Some(type_));
		Self::add_arg(cx, this, reg);
	}

	/// Java `protected void addReg(int regNum, ArgType type)`.
	pub fn add_reg_int_arg_type(cx: &mut Ctx<'_>, this: InsnId, reg_num: i32, type_: ArgType) {
		let reg = insn_arg::reg_int_arg_type(cx, reg_num, Some(type_));
		Self::add_arg(cx, this, reg);
	}

	/// Java `protected void addLit(long literal, ArgType type)`.
	pub fn add_lit_long_arg_type(cx: &mut Ctx<'_>, this: InsnId, literal: i64, type_: ArgType) {
		let lit = insn_arg::lit_long_arg_type(cx, literal, Some(type_));
		Self::add_arg(cx, this, lit);
	}

	/// Java `protected void addLit(InsnData insn, ArgType type)`.
	pub fn add_lit_insn_data_arg_type(cx: &mut Ctx<'_>, this: InsnId, insn: &dyn InsnData, type_: ArgType) {
		let lit = insn_arg::lit_insn_data_arg_type(cx, insn, Some(type_));
		Self::add_arg(cx, this, lit);
	}

	/// Java `public int getOffset()`.
	pub fn get_offset(cx: &Ctx<'_>, this: InsnId) -> i32 {
		cx.body().insns[this].offset
	}

	/// Java `public void setOffset(int offset)`.
	pub fn set_offset(cx: &mut Ctx<'_>, this: InsnId, offset: i32) {
		cx.body_mut().insns[this].offset = offset;
	}

	/// Java `public void getRegisterArgs(Collection<RegisterArg> collection)` (overridden by
	/// TernaryInsn).
	///
	/// Elements are added in Java's order; duplicates are kept (Java `List` semantics). Callers
	/// that pass a Java `HashSet<RegisterArg>` (ExtractFieldInit, PrepareForCodeGen) collect into a
	/// `JList` first and then build a set keyed by `RegisterArg.equals`/`hashCode`
	/// (`RegisterArgKey`), removing by that key — never by identity or single occurrence.
	pub fn get_register_args(cx: &Ctx<'_>, this: InsnId, collection: &mut JList<ArgId>) {
		match &cx.body().insns[this].kind {
			InsnNodeKind::TernaryInsn(_) => TernaryInsn::get_register_args(cx, this, collection),
			_ => Self::get_register_args_base(cx, this, collection),
		}
	}

	/// Base `InsnNode.getRegisterArgs` body (`super.getRegisterArgs(list)`).
	pub fn get_register_args_base(cx: &Ctx<'_>, this: InsnId, collection: &mut JList<ArgId>) {
		for &arg in Self::get_arguments(cx, this) {
			if InsnArg::is_register(cx, arg) {
				collection.add(arg);
			} else if InsnArg::is_insn_wrap(cx, arg) {
				let wrap_insn = InsnWrapArg::get_wrap_insn(cx, arg);
				Self::get_register_args(cx, wrap_insn, collection);
			}
		}
	}

	/// Java `public boolean isConstInsn()`.
	pub fn is_const_insn(cx: &Ctx<'_>, this: InsnId) -> bool {
		match Self::get_type(cx, this) {
			InsnType::CONST | InsnType::CONST_STR | InsnType::CONST_CLASS => true,

			_ => false,
		}
	}

	/// Java `public boolean isExitEdgeInsn()`.
	pub fn is_exit_edge_insn(cx: &Ctx<'_>, this: InsnId) -> bool {
		match Self::get_type(cx, this) {
			InsnType::RETURN | InsnType::THROW | InsnType::CONTINUE | InsnType::BREAK => true,

			_ => false,
		}
	}

	/// Java `public boolean canRemoveResult()`.
	pub fn can_remove_result(cx: &Ctx<'_>, this: InsnId) -> bool {
		match Self::get_type(cx, this) {
			InsnType::INVOKE | InsnType::CONSTRUCTOR => true,

			_ => false,
		}
	}

	/// Java `public boolean canReorder()`.
	pub fn can_reorder(cx: &Ctx<'_>, this: InsnId) -> bool {
		if cx.body().insns[this].contains_a_flag(AFlag::DONT_GENERATE) {
			if Self::get_type(cx, this) == InsnType::MONITOR_EXIT {
				return false;
			}
			return true;
		}
		for &arg in Self::get_arguments(cx, this) {
			if InsnArg::is_insn_wrap(cx, arg) {
				let wrap_insn = InsnWrapArg::get_wrap_insn(cx, arg);
				if !Self::can_reorder(cx, wrap_insn) {
					return false;
				}
			}
		}

		match Self::get_type(cx, this) {
			InsnType::CONST
			| InsnType::CONST_STR
			| InsnType::CONST_CLASS
			| InsnType::CAST
			| InsnType::MOVE
			| InsnType::ARITH
			| InsnType::NEG
			| InsnType::CMP_L
			| InsnType::CMP_G
			| InsnType::CHECK_CAST
			| InsnType::INSTANCE_OF
			| InsnType::FILL_ARRAY
			| InsnType::FILLED_NEW_ARRAY
			| InsnType::NEW_ARRAY
			| InsnType::STR_CONCAT => true,

			InsnType::SGET | InsnType::IGET => {
				// TODO: allow to move final fields
				false
			}

			_ => false,
		}
	}

	/// Java `public boolean containsWrappedInsn()`.
	pub fn contains_wrapped_insn(cx: &Ctx<'_>, this: InsnId) -> bool {
		for &arg in Self::get_arguments(cx, this) {
			if InsnArg::is_insn_wrap(cx, arg) {
				return true;
			}
		}
		false
	}

	/// Visit this instruction and all inner (wrapped) instructions.
	/// Java `public void visitInsns(Consumer<InsnNode> visitor)` (overridden by TernaryInsn).
	pub fn visit_insns_consumer(cx: &mut Ctx<'_>, this: InsnId, visitor: &mut dyn FnMut(&mut Ctx<'_>, InsnId)) {
		match &cx.body().insns[this].kind {
			InsnNodeKind::TernaryInsn(_) => TernaryInsn::visit_insns_consumer(cx, this, visitor),
			_ => Self::visit_insns_consumer_base(cx, this, visitor),
		}
	}

	/// Base `InsnNode.visitInsns(Consumer)` body (`super.visitInsns(visitor)`).
	pub fn visit_insns_consumer_base(cx: &mut Ctx<'_>, this: InsnId, visitor: &mut dyn FnMut(&mut Ctx<'_>, InsnId)) {
		visitor(cx, this);
		// for-each over the live list: the visitor may modify it (ArrayListItr semantics).
		let mut it = ArrayListItr::new(&cx.body().insns[this].arguments);
		while let Some((_, wrap)) = next_arg_and_wrap(cx.body(), this, &mut it) {
			if let Some(wrap_insn) = wrap {
				Self::visit_insns_consumer(cx, wrap_insn, visitor);
			}
		}
	}

	/// Visit this instruction and all inner (wrapped) instructions.
	/// To terminate visiting return non-null value.
	/// Java `@Nullable public <R> R visitInsns(Function<InsnNode, R> visitor)`.
	pub fn visit_insns_function<R>(
		cx: &mut Ctx<'_>,
		this: InsnId,
		visitor: &mut dyn FnMut(&mut Ctx<'_>, InsnId) -> Option<R>,
	) -> Option<R> {
		let result = visitor(cx, this);
		if result.is_some() {
			return result;
		}
		let mut it = ArrayListItr::new(&cx.body().insns[this].arguments);
		while let Some((_, wrap)) = next_arg_and_wrap(cx.body(), this, &mut it) {
			if let Some(inner_insn) = wrap {
				let res = Self::visit_insns_function(cx, inner_insn, visitor);
				if res.is_some() {
					return res;
				}
			}
		}
		None
	}

	/// Visit all args recursively (including inner instructions), but excluding wrapped args.
	/// Java `public void visitArgs(Consumer<InsnArg> visitor)`.
	pub fn visit_args_consumer(cx: &mut Ctx<'_>, this: InsnId, visitor: &mut dyn FnMut(&mut Ctx<'_>, ArgId)) {
		let mut it = ArrayListItr::new(&cx.body().insns[this].arguments);
		while let Some((arg, wrap)) = next_arg_and_wrap(cx.body(), this, &mut it) {
			if let Some(wrap_insn) = wrap {
				Self::visit_args_consumer(cx, wrap_insn, visitor);
			} else {
				visitor(cx, arg);
			}
		}
	}

	/// Visit all args recursively (including inner instructions), but excluding wrapped args.
	/// To terminate visiting return non-null value.
	/// Java `@Nullable public <R> R visitArgs(Function<InsnArg, R> visitor)`.
	pub fn visit_args_function<R>(
		cx: &mut Ctx<'_>,
		this: InsnId,
		visitor: &mut dyn FnMut(&mut Ctx<'_>, ArgId) -> Option<R>,
	) -> Option<R> {
		let mut it = ArrayListItr::new(&cx.body().insns[this].arguments);
		while let Some((arg, wrap)) = next_arg_and_wrap(cx.body(), this, &mut it) {
			let result: Option<R>;
			if let Some(wrap_insn) = wrap {
				result = Self::visit_args_function(cx, wrap_insn, visitor);
			} else {
				result = visitor(cx, arg);
			}
			if result.is_some() {
				return result;
			}
		}
		None
	}

	/// 'Soft' equals, don't compare arguments, only instruction specific parameters.
	/// Java `public boolean isSame(InsnNode other)` (overridden by most subclasses).
	pub fn is_same(cx: &Ctx<'_>, this: InsnId, other: InsnId) -> bool {
		match &cx.body().insns[this].kind {
			InsnNodeKind::ArithNode(_) => ArithNode::is_same(cx, this, other),
			InsnNodeKind::ConstClassNode(_) => ConstClassNode::is_same(cx, this, other),
			InsnNodeKind::ConstStringNode(_) => ConstStringNode::is_same(cx, this, other),
			InsnNodeKind::FillArrayData(_) => FillArrayData::is_same(cx, this, other),
			InsnNodeKind::FillArrayInsn(_) => FillArrayInsn::is_same(cx, this, other),
			InsnNodeKind::FilledNewArrayNode(_) => FilledNewArrayNode::is_same(cx, this, other),
			InsnNodeKind::IfNode(_) => IfNode::is_same(cx, this, other),
			InsnNodeKind::IndexInsnNode(_) => IndexInsnNode::is_same(cx, this, other),
			InsnNodeKind::InvokeCustomNode(_) => InvokeCustomNode::is_same(cx, this, other),
			InsnNodeKind::InvokeCustomRawNode(_) => InvokeCustomRawNode::is_same(cx, this, other),
			InsnNodeKind::InvokeNode(_) => InvokeNode::is_same(cx, this, other),
			InsnNodeKind::InvokePolymorphicNode(_) => InvokePolymorphicNode::is_same(cx, this, other),
			InsnNodeKind::NewArrayNode(_) => NewArrayNode::is_same(cx, this, other),
			InsnNodeKind::SwitchInsn(_) => SwitchInsn::is_same(cx, this, other),
			InsnNodeKind::ConstructorInsn(_) => ConstructorInsn::is_same(cx, this, other),
			InsnNodeKind::TernaryInsn(_) => TernaryInsn::is_same(cx, this, other),
			InsnNodeKind::InsnNode
			| InsnNodeKind::GotoNode(_)
			| InsnNodeKind::PhiInsn(_)
			| InsnNodeKind::SwitchData(_)
			| InsnNodeKind::JsrNode(_) => Self::is_same_base(cx, this, other),
		}
	}

	/// Base `InsnNode.isSame` body (`super.isSame(other)`).
	pub fn is_same_base(cx: &Ctx<'_>, this: InsnId, other: InsnId) -> bool {
		if this == other {
			return true;
		}
		let body = cx.body();
		let (this_insn, other_insn) = (&body.insns[this], &body.insns[other]);
		if this_insn.insn_type != other_insn.insn_type {
			return false;
		}
		let size = this_insn.arguments.len();
		if size != other_insn.arguments.len() {
			return false;
		}
		// check wrapped instructions
		for i in 0..size {
			let arg = this_insn.arguments[i];
			let other_arg = other_insn.arguments[i];
			if let Some(wrap_insn) = wrap_insn_in(body, arg) {
				let other_wrap_insn = match wrap_insn_in(body, other_arg) {
					Some(other_wrap_insn) => other_wrap_insn,
					None => return false,
				};
				if !Self::is_same(cx, wrap_insn, other_wrap_insn) {
					return false;
				}
			}
		}
		true
	}

	/// 'Hard' equals, compare all arguments.
	/// Java `public boolean isDeepEquals(InsnNode other)`.
	pub fn is_deep_equals(cx: &Ctx<'_>, this: InsnId, other: InsnId) -> bool {
		if this == other {
			return true;
		}
		if !Self::is_same(cx, this, other) {
			return false;
		}
		let body = cx.body();
		let (this_insn, other_insn) = (&body.insns[this], &body.insns[other]);
		objects_equals_arg(cx, this_insn.result, other_insn.result)
			&& list_equals_args(cx, &this_insn.arguments, &other_insn.arguments)
	}

	/// Java `isSame(InsnNode other)` where `this` and `other` live in two different method bodies
	/// (Java has one heap; here each insn is read from its own `MethodBody`). Used by
	/// `ExtractFieldInit.compareFieldInits` (`baseInsn.isSame(otherInsn)` across constructors).
	/// The identity shortcut `this == other` holds only when both ids index the same body.
	pub fn is_same_cross_body(cx: &Ctx<'_>, this_mth: MethodId, this: InsnId, other_mth: MethodId, other: InsnId) -> bool {
		if this_mth == other_mth && cx.mth == Some(this_mth) {
			// Both insns in the current body: exactly the virtual `isSame`.
			return Self::is_same(cx, this, other);
		}
		match &cx.body_of(this_mth).insns[this].kind {
			InsnNodeKind::ArithNode(_) => ArithNode::is_same_cross_body(cx, this_mth, this, other_mth, other),
			InsnNodeKind::ConstClassNode(_) => ConstClassNode::is_same_cross_body(cx, this_mth, this, other_mth, other),
			InsnNodeKind::ConstStringNode(_) => ConstStringNode::is_same_cross_body(cx, this_mth, this, other_mth, other),
			InsnNodeKind::FillArrayData(_) => FillArrayData::is_same_cross_body(cx, this_mth, this, other_mth, other),
			InsnNodeKind::FillArrayInsn(_) => FillArrayInsn::is_same_cross_body(cx, this_mth, this, other_mth, other),
			InsnNodeKind::FilledNewArrayNode(_) => FilledNewArrayNode::is_same_cross_body(cx, this_mth, this, other_mth, other),
			InsnNodeKind::IfNode(_) => IfNode::is_same_cross_body(cx, this_mth, this, other_mth, other),
			InsnNodeKind::IndexInsnNode(_) => IndexInsnNode::is_same_cross_body(cx, this_mth, this, other_mth, other),
			InsnNodeKind::InvokeCustomNode(_) => InvokeCustomNode::is_same_cross_body(cx, this_mth, this, other_mth, other),
			InsnNodeKind::InvokeCustomRawNode(_) => InvokeCustomRawNode::is_same_cross_body(cx, this_mth, this, other_mth, other),
			InsnNodeKind::InvokeNode(_) => InvokeNode::is_same_cross_body(cx, this_mth, this, other_mth, other),
			InsnNodeKind::InvokePolymorphicNode(_) => InvokePolymorphicNode::is_same_cross_body(cx, this_mth, this, other_mth, other),
			InsnNodeKind::NewArrayNode(_) => NewArrayNode::is_same_cross_body(cx, this_mth, this, other_mth, other),
			InsnNodeKind::SwitchInsn(_) => SwitchInsn::is_same_cross_body(cx, this_mth, this, other_mth, other),
			InsnNodeKind::ConstructorInsn(_) => ConstructorInsn::is_same_cross_body(cx, this_mth, this, other_mth, other),
			InsnNodeKind::TernaryInsn(_) => TernaryInsn::is_same_cross_body(cx, this_mth, this, other_mth, other),
			InsnNodeKind::InsnNode
			| InsnNodeKind::GotoNode(_)
			| InsnNodeKind::PhiInsn(_)
			| InsnNodeKind::SwitchData(_)
			| InsnNodeKind::JsrNode(_) => Self::is_same_base_cross_body(cx, this_mth, this, other_mth, other),
		}
	}

	/// Base `InsnNode.isSame` body (`super.isSame(other)`) for two insns in different bodies
	/// (see `is_same_cross_body`).
	pub fn is_same_base_cross_body(
		cx: &Ctx<'_>,
		this_mth: MethodId,
		this: InsnId,
		other_mth: MethodId,
		other: InsnId,
	) -> bool {
		if this_mth == other_mth && this == other {
			return true;
		}
		let this_body = cx.body_of(this_mth);
		let other_body = cx.body_of(other_mth);
		let this_insn = &this_body.insns[this];
		let other_insn = &other_body.insns[other];
		if this_insn.insn_type != other_insn.insn_type {
			return false;
		}
		let size = this_insn.arguments.len();
		if size != other_insn.arguments.len() {
			return false;
		}
		// check wrapped instructions
		for i in 0..size {
			let arg = this_insn.arguments[i];
			let other_arg = other_insn.arguments[i];
			// Java `arg.isInsnWrap()`: only InsnWrapArg overrides it (with true).
			if let InsnArgKind::InsnWrapArg(wrap) = &this_body.args[arg].kind {
				let other_wrap = match &other_body.args[other_arg].kind {
					InsnArgKind::InsnWrapArg(other_wrap) => other_wrap,
					_ => return false,
				};
				let wrap_insn = wrapped_insn_of(wrap);
				let other_wrap_insn = wrapped_insn_of(other_wrap);
				if !Self::is_same_cross_body(cx, this_mth, wrap_insn, other_mth, other_wrap_insn) {
					return false;
				}
			}
		}
		true
	}
}

/// `InsnWrapArg.getWrapInsn()` on a payload read from an explicit body.
fn wrapped_insn_of(wrap: &InsnWrapArg) -> InsnId {
	wrap.wrapped_insn()
}

/// Java `public static <T extends InsnArg> @Nullable T duplicateArg(@Nullable T arg)`.
pub fn duplicate_arg(cx: &mut Ctx<'_>, arg: Option<ArgId>) -> Option<ArgId> {
	match arg {
		None => None,
		Some(arg) => Some(InsnArg::duplicate(cx, arg)),
	}
}

impl InsnNode {
	/// Java `protected final <T extends InsnNode> T copyCommonParams(T copy)`.
	pub fn copy_common_params(cx: &mut Ctx<'_>, this: InsnId, copy: InsnId) -> InsnId {
		if Self::get_args_count(cx, copy) == 0 {
			let mut it = ArrayListItr::new(&cx.body().insns[this].arguments);
			while it.has_next(&cx.body().insns[this].arguments) {
				let arg = it.next(&cx.body().insns[this].arguments);
				let dup = InsnArg::duplicate(cx, arg);
				Self::add_arg(cx, copy, dup);
			}
		}
		Self::copy_attributes_from_insn_node(cx, copy, this);
		Self::copy_lines_insn(cx, copy, this);
		let offset = Self::get_offset(cx, this);
		Self::set_offset(cx, copy, offset);
		copy
	}

	/// Java `public void copyAttributesFrom(InsnNode attrNode)`:
	/// `super.copyAttributesFrom(attrNode); this.addSourceLineFrom(attrNode);`.
	pub fn copy_attributes_from_insn_node(cx: &mut Ctx<'_>, this: InsnId, attr_node: InsnId) {
		if this != attr_node {
			let (dst, src) = cx.body_mut().insns.get2_mut(this, attr_node);
			dst.line_attr_node.attr_node.copy_attributes_from_attr_node(&src.line_attr_node.attr_node);
		} else {
			// JAVA: x.copyAttributesFrom(x) — source is the same object; read it before writing.
			let node = &mut cx.body_mut().insns[this];
			let source = node.line_attr_node.attr_node.detached_clone();
			node.line_attr_node.attr_node.copy_attributes_from_attr_node(&source);
		}
		Self::add_source_line_from_insn(cx, this, attr_node);
	}

	/// Java `this.addSourceLineFrom(insn)` (inherited `LineAttrNode.addSourceLineFrom`) with both
	/// nodes insns of this body: the base method through `get2_mut` on the embedded `line_attr_node`.
	/// Public so every `insnA.addSourceLineFrom(insnB)` site shares this one wrapper.
	pub fn add_source_line_from_insn(cx: &mut Ctx<'_>, this: InsnId, other: InsnId) {
		if this != other {
			let (dst, src) = cx.body_mut().insns.get2_mut(this, other);
			dst.line_attr_node.add_source_line_from(&src.line_attr_node);
		} else {
			// JAVA: x.addSourceLineFrom(x) — source is the same object; read it before writing.
			let node = &mut cx.body_mut().insns[this];
			let mut source = LineAttrNode::new();
			source.copy_lines(&node.line_attr_node);
			node.line_attr_node.add_source_line_from(&source);
		}
	}

	/// Java `this.copyLines(insn)` (inherited `LineAttrNode.copyLines`) with both nodes insns of
	/// this body: the base method through `get2_mut` on the embedded `line_attr_node`.
	/// Public so every `insnA.copyLines(insnB)` site shares this one wrapper.
	pub fn copy_lines_insn(cx: &mut Ctx<'_>, this: InsnId, other: InsnId) {
		if this != other {
			let (dst, src) = cx.body_mut().insns.get2_mut(this, other);
			dst.line_attr_node.copy_lines(&src.line_attr_node);
		} else {
			// JAVA: x.copyLines(x) — source is the same object; read it before writing.
			let node = &mut cx.body_mut().insns[this];
			let mut source = LineAttrNode::new();
			source.copy_lines(&node.line_attr_node);
			node.line_attr_node.copy_lines(&source);
		}
	}

	/// Java `this.copyAttributeFrom(insn, attrType)` (inherited `AttrNode.copyAttributeFrom`) with
	/// both nodes insns of this body. Public so every such site shares this one wrapper.
	/// `T` is dropped (IAttributeNode erasure rule).
	pub fn copy_attribute_from_insn(cx: &mut Ctx<'_>, this: InsnId, other: InsnId, attr_type: &AttrTypeKey) {
		if this != other {
			let (dst, src) = cx.body_mut().insns.get2_mut(this, other);
			dst.line_attr_node.attr_node.copy_attribute_from(&src.line_attr_node.attr_node, attr_type);
		} else {
			// JAVA: x.copyAttributeFrom(x, type) — read the source attribute before writing.
			let node = &mut cx.body_mut().insns[this];
			let mut source = AttrNode::new();
			source.copy_attribute_from(&node.line_attr_node.attr_node, attr_type);
			node.line_attr_node.attr_node.copy_attribute_from(&source, attr_type);
		}
	}

	/// Java `this.rewriteAttributeFrom(insn, attrType)` (inherited `AttrNode.rewriteAttributeFrom`)
	/// with both nodes insns of this body. Public so every such site shares this one wrapper.
	/// `T` is dropped (IAttributeNode erasure rule).
	pub fn rewrite_attribute_from_insn(cx: &mut Ctx<'_>, this: InsnId, other: InsnId, attr_type: &AttrTypeKey) {
		if this != other {
			let (dst, src) = cx.body_mut().insns.get2_mut(this, other);
			dst.line_attr_node.attr_node.rewrite_attribute_from(&src.line_attr_node.attr_node, attr_type);
		} else {
			// JAVA: x.rewriteAttributeFrom(x, type) = remove(type) then copyAttributeFrom(x, type),
			// which then finds nothing to copy.
			cx.body_mut().insns[this].line_attr_node.attr_node.remove_i_jadx_attr_type(attr_type);
			Self::copy_attribute_from_insn(cx, this, this, attr_type);
		}
	}

	/// Make copy of InsnNode object.
	/// NOTE: can't copy instruction with result argument
	/// (SSA variable can't be used in two different assigns).
	/// Prefer `copy_without_result`, `copy_register_arg` or `copy_with_new_ssa_var`.
	/// Java `public InsnNode copy()` (overridden by every concrete subclass except SwitchData).
	pub fn copy(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		match &cx.body().insns[this].kind {
			InsnNodeKind::ArithNode(_) => ArithNode::copy(cx, this),
			InsnNodeKind::ConstClassNode(_) => ConstClassNode::copy(cx, this),
			InsnNodeKind::ConstStringNode(_) => ConstStringNode::copy(cx, this),
			InsnNodeKind::FillArrayData(_) => FillArrayData::copy(cx, this),
			InsnNodeKind::FillArrayInsn(_) => FillArrayInsn::copy(cx, this),
			InsnNodeKind::FilledNewArrayNode(_) => FilledNewArrayNode::copy(cx, this),
			InsnNodeKind::GotoNode(_) => GotoNode::copy(cx, this),
			InsnNodeKind::IfNode(_) => IfNode::copy(cx, this),
			InsnNodeKind::IndexInsnNode(_) => IndexInsnNode::copy(cx, this),
			InsnNodeKind::InvokeCustomNode(_) => InvokeCustomNode::copy(cx, this),
			InsnNodeKind::InvokeCustomRawNode(_) => InvokeCustomRawNode::copy(cx, this),
			InsnNodeKind::InvokeNode(_) => InvokeNode::copy(cx, this),
			InsnNodeKind::InvokePolymorphicNode(_) => InvokePolymorphicNode::copy(cx, this),
			InsnNodeKind::NewArrayNode(_) => NewArrayNode::copy(cx, this),
			InsnNodeKind::PhiInsn(_) => PhiInsn::copy(cx, this),
			InsnNodeKind::SwitchInsn(_) => SwitchInsn::copy(cx, this),
			InsnNodeKind::JsrNode(_) => JsrNode::copy(cx, this),
			InsnNodeKind::ConstructorInsn(_) => ConstructorInsn::copy(cx, this),
			InsnNodeKind::TernaryInsn(_) => TernaryInsn::copy(cx, this),
			InsnNodeKind::InsnNode | InsnNodeKind::SwitchData(_) => Self::copy_base(cx, this),
		}
	}

	/// Base `InsnNode.copy` body.
	pub fn copy_base(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		if !matches!(cx.body().insns[this].kind, InsnNodeKind::InsnNode) {
			let mut sb = JStrBuilder::new();
			sb.append_str("Copy method not implemented in insn class ");
			sb.append_str(cx.body().insns[this].kind.simple_name());
			throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
		}
		let insn_type = cx.body().insns[this].insn_type;
		let args_count = Self::get_args_count(cx, this);
		let copy = Self::new_insn_type_int(cx, insn_type, args_count);
		Self::copy_common_params(cx, this, copy)
	}

	/// See `copy`. Java `public <T extends InsnNode> T copyWithoutResult()`.
	pub fn copy_without_result(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		Self::copy(cx, this)
	}

	/// Java `public InsnNode copyWithoutSsa()`.
	pub fn copy_without_ssa(cx: &mut Ctx<'_>, this: InsnId) -> InsnId {
		let copy = Self::copy_without_result(cx, this);
		let result = cx.body().insns[this].result;
		if let Some(result) = result {
			if RegisterArg::get_s_var(cx, result).is_none() {
				let dup = RegisterArg::duplicate(cx, result);
				Self::set_result(cx, copy, Some(dup));
			} else {
				throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, "Can't copy if SSA var is set"));
			}
		}
		copy
	}

	/// See `copy`. Java `public InsnNode copy(RegisterArg newReturnArg)`.
	pub fn copy_register_arg(cx: &mut Ctx<'_>, this: InsnId, new_return_arg: ArgId) -> InsnId {
		let copy = Self::copy(cx, this);
		Self::set_result(cx, copy, Some(new_return_arg));
		copy
	}

	/// See `copy`. Java `public InsnNode copyWithNewSsaVar(MethodNode mth)`.
	pub fn copy_with_new_ssa_var(cx: &mut Ctx<'_>, this: InsnId, mth: MethodId) -> InsnId {
		let result = Self::get_result(cx, this);
		let result = match result {
			None => throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, "Result in null")),
			Some(result) => result,
		};
		let reg_num = RegisterArg::get_reg_num(cx, result);
		let res_dup_arg = RegisterArg::duplicate_int_ssa_var(cx, result, reg_num, None);
		MethodNode::make_new_s_var_register_arg(cx, mth, res_dup_arg);
		Self::copy_register_arg(cx, this, res_dup_arg)
	}

	/// Fix SSAVar info in register arguments.
	/// Must be used after altering instructions.
	/// Java `public void rebindArgs()` (overridden by TernaryInsn).
	pub fn rebind_args(cx: &mut Ctx<'_>, this: InsnId) {
		// JVM StackOverflowError: TernaryInsn.rebindArgs recurses without bound when a condition
		// register's parent is the ternary itself (PORTING.md 26 B1).
		crate::java::stack::check();
		match &cx.body().insns[this].kind {
			InsnNodeKind::TernaryInsn(_) => TernaryInsn::rebind_args(cx, this),
			_ => Self::rebind_args_base(cx, this),
		}
	}

	/// Base `InsnNode.rebindArgs` body (`super.rebindArgs()`).
	pub fn rebind_args_base(cx: &mut Ctx<'_>, this: InsnId) {
		let res_arg = Self::get_result(cx, this);
		if let Some(res_arg) = res_arg {
			let ssa_var = RegisterArg::get_s_var(cx, res_arg);
			let ssa_var = match ssa_var {
				Some(ssa_var) => ssa_var,
				None => {
					let mut sb = JStrBuilder::new();
					sb.append_str("No SSA var for result arg: ");
					sb.append(&InsnArg::to_jstring(cx, res_arg));
					sb.append_str(" from ");
					match InsnArg::get_parent_insn(cx, res_arg) {
						Some(parent) => {
							sb.append(&Self::to_jstring(cx, parent));
						}
						None => {
							sb.append_str("null");
						}
					}
					throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, sb.build()));
				}
			};
			SSAVar::set_assign(cx, ssa_var, res_arg);
		}
		let mut it = ArrayListItr::new(&cx.body().insns[this].arguments);
		while it.has_next(&cx.body().insns[this].arguments) {
			let arg = it.next(&cx.body().insns[this].arguments);
			if matches!(cx.body().args[arg].kind, InsnArgKind::RegisterArg(_)) {
				let reg = arg;
				let ssa_var = RegisterArg::get_s_var(cx, reg).expect("NPE: RegisterArg.getSVar() is null");
				SSAVar::use_(cx, ssa_var, reg);
				SSAVar::update_used_in_phi_list(cx, ssa_var);
			} else if matches!(cx.body().args[arg].kind, InsnArgKind::InsnWrapArg(_)) {
				let wrap_insn = InsnWrapArg::get_wrap_insn(cx, arg);
				Self::rebind_args(cx, wrap_insn);
			}
		}
	}

	/// Java `public boolean canThrowException()`.
	pub fn can_throw_exception(cx: &Ctx<'_>, this: InsnId) -> bool {
		match Self::get_type(cx, this) {
			InsnType::RETURN
			| InsnType::IF
			| InsnType::GOTO
			| InsnType::MOVE
			| InsnType::MOVE_EXCEPTION
			| InsnType::NEG
			| InsnType::CONST
			| InsnType::CONST_STR
			| InsnType::CONST_CLASS
			| InsnType::CMP_L
			| InsnType::CMP_G
			| InsnType::NOP => false,

			_ => true,
		}
	}

	/// Java `public void inheritMetadata(InsnNode sourceInsn)`.
	pub fn inherit_metadata(cx: &mut Ctx<'_>, this: InsnId, source_insn: InsnId) {
		if cx.body().insns[this].insn_type == InsnType::RETURN {
			Self::copy_lines_insn(cx, this, source_insn);
			if cx.body().insns[this].contains_a_flag(AFlag::SYNTHETIC) {
				let offset = Self::get_offset(cx, source_insn);
				Self::set_offset(cx, this, offset);
				Self::rewrite_attribute_from_insn(cx, this, source_insn, &a_type::CODE_COMMENTS);
			} else {
				Self::copy_attribute_from_insn(cx, this, source_insn, &a_type::CODE_COMMENTS);
			}
		} else {
			Self::copy_attribute_from_insn(cx, this, source_insn, &a_type::CODE_COMMENTS);
			Self::add_source_line_from_insn(cx, this, source_insn);
		}
	}

	/// Compare instruction only by identity.
	/// Java `public final int hashCode()` = `Object.hashCode()` (identity hash stand-in).
	pub fn hash_code(_cx: &Ctx<'_>, this: InsnId) -> i32 {
		hash::identity_hash_stand_in(this.index())
	}

	/// Compare instruction only by identity.
	/// Java `public final boolean equals(Object obj)` = `Object.equals` (`==`).
	pub fn java_equals(_cx: &Ctx<'_>, this: InsnId, obj: InsnId) -> bool {
		this == obj
	}

	/// Append arguments type, wrap line if too long.
	/// Returns true if args wrapped.
	/// Java `protected boolean appendArgs(StringBuilder sb)`.
	pub fn append_args(cx: &Ctx<'_>, this: InsnId, sb: &mut JStrBuilder) -> bool {
		let arguments: &[ArgId] = &cx.body().insns[this].arguments;
		if arguments.is_empty() {
			return false;
		}
		let args_str = utils::list_to_string_iterable(cx, arguments.iter());
		if args_str.len_utf16() < 120 {
			sb.append(&args_str);
			return false;
		}
		// wrap args
		let separator = JStr::from("\n  ");
		sb.append(&separator);
		sb.append(&utils::list_to_string_iterable_string(cx, arguments.iter(), &separator));
		sb.append_char(u16::from(b'\n'));
		true
	}

	/// Java `protected String attributesString()`.
	pub fn attributes_string(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		Self::append_attributes(cx, this, &mut sb);
		sb.build()
	}

	/// Java `protected void appendAttributes(StringBuilder sb)`.
	pub fn append_attributes(cx: &Ctx<'_>, this: InsnId, sb: &mut JStrBuilder) {
		let node = &cx.body().insns[this];
		if !node.line_attr_node.attr_node.is_attr_storage_empty() {
			sb.append_char(u16::from(b' '));
			sb.append(&node.line_attr_node.attr_node.get_attributes_string(cx));
		}
		if node.line_attr_node.get_source_line() != 0 {
			sb.append_str(" (LINE:");
			sb.append_str(&node.line_attr_node.get_source_line().to_string());
			sb.append_char(u16::from(b')'));
		}
	}

	/// Java `protected String baseString()`.
	pub fn base_string(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		let offset = cx.body().insns[this].offset;
		if offset != -1 {
			sb.append(&insn_utils::format_offset(offset));
			sb.append_str(": ");
		}
		sb.append(&cx.body().insns[this].insn_type.to_jstring());
		sb.append_char(u16::from(b' '));
		if let Some(result) = cx.body().insns[this].result {
			sb.append(&InsnArg::to_jstring(cx, result));
			sb.append_str(" = ");
		}
		Self::append_args(cx, this, &mut sb);
		sb.build()
	}

	/// Java `@Override public String toString()` (overridden by every subclass).
	pub fn to_jstring(cx: &Ctx<'_>, this: InsnId) -> JStr {
		match &cx.body().insns[this].kind {
			InsnNodeKind::InsnNode => Self::to_jstring_base(cx, this),
			InsnNodeKind::ArithNode(_) => ArithNode::to_jstring(cx, this),
			InsnNodeKind::ConstClassNode(_) => ConstClassNode::to_jstring(cx, this),
			InsnNodeKind::ConstStringNode(_) => ConstStringNode::to_jstring(cx, this),
			InsnNodeKind::FillArrayData(_) => FillArrayData::to_jstring(cx, this),
			InsnNodeKind::FillArrayInsn(_) => FillArrayInsn::to_jstring(cx, this),
			InsnNodeKind::FilledNewArrayNode(_) => FilledNewArrayNode::to_jstring(cx, this),
			InsnNodeKind::GotoNode(_) => GotoNode::to_jstring(cx, this),
			InsnNodeKind::IfNode(_) => IfNode::to_jstring(cx, this),
			InsnNodeKind::IndexInsnNode(_) => IndexInsnNode::to_jstring(cx, this),
			InsnNodeKind::InvokeCustomNode(_) => InvokeCustomNode::to_jstring(cx, this),
			InsnNodeKind::InvokeCustomRawNode(_) => InvokeCustomRawNode::to_jstring(cx, this),
			InsnNodeKind::InvokeNode(_) => InvokeNode::to_jstring(cx, this),
			InsnNodeKind::InvokePolymorphicNode(_) => InvokePolymorphicNode::to_jstring(cx, this),
			InsnNodeKind::NewArrayNode(_) => NewArrayNode::to_jstring(cx, this),
			InsnNodeKind::PhiInsn(_) => PhiInsn::to_jstring(cx, this),
			InsnNodeKind::SwitchData(_) => SwitchData::to_jstring(cx, this),
			InsnNodeKind::SwitchInsn(_) => SwitchInsn::to_jstring(cx, this),
			InsnNodeKind::JsrNode(_) => JsrNode::to_jstring(cx, this),
			InsnNodeKind::ConstructorInsn(_) => ConstructorInsn::to_jstring(cx, this),
			InsnNodeKind::TernaryInsn(_) => TernaryInsn::to_jstring(cx, this),
		}
	}

	/// Base `InsnNode.toString` body: `baseString() + attributesString()`.
	pub fn to_jstring_base(cx: &Ctx<'_>, this: InsnId) -> JStr {
		let mut sb = JStrBuilder::new();
		sb.append(&Self::base_string(cx, this));
		sb.append(&Self::attributes_string(cx, this));
		sb.build()
	}
}

/// Java `Object.toString()` on an `InsnNode` held generically (`"" + insn`, `listToString`).
impl JavaToString for InsnId {
	fn java_to_string(&self, cx: &Ctx<'_>) -> JStr {
		InsnNode::to_jstring(cx, *self)
	}
}

/// Java `extends LineAttrNode`: `ILineAttributeNode` through the embedded base.
impl ILineAttributeNode for InsnNode {
	fn get_source_line(&self) -> i32 {
		self.line_attr_node.get_source_line()
	}

	fn set_source_line(&mut self, source_line: i32) {
		self.line_attr_node.set_source_line(source_line);
	}

	fn get_def_position(&self) -> i32 {
		self.line_attr_node.get_def_position()
	}

	fn set_def_position(&mut self, pos: i32) {
		self.line_attr_node.set_def_position(pos);
	}
}

// Java `InsnNode extends LineAttrNode extends AttrNode`: IAttributeNode through the embedded base.
forward_attribute_node!(InsnNode, line_attr_node, attr_node);

/// Copy of the embedded `LineAttrNode` for a detached copy (`ir::insn_tree::DetachedCopy`):
/// attribute handles are cloned (shared, `AttributeStorage.addAll` copies the handles), flags and
/// lines are copied.
fn detached_line_attr_node(src: &LineAttrNode) -> LineAttrNode {
	let mut copy = LineAttrNode::new();
	copy.attr_node.copy_attributes_from_attr_node(&src.attr_node);
	copy.copy_lines(src);
	copy
}

/// `arguments` through `m.arg`, keeping the list class (`Collections.emptyList()` / ArrayList /
/// caller-supplied immutable list).
fn detached_arguments(src: &JList<ArgId>, m: &mut dyn IdMap) -> JList<ArgId> {
	if !src.is_immutable() {
		let mut copy = src.clone();
		for i in 0..copy.len() {
			let id = copy[i];
			*copy.get_mut(i) = m.arg(id);
		}
		return copy;
	}
	if src.is_empty() {
		// emptyList (or an empty unmodifiable list): nothing to map, same list class.
		return src.clone();
	}
	// Non-empty immutable list (only reachable through `new_insn_type_list` with an immutable
	// caller list): still immutable after the copy.
	let mapped: Vec<ArgId> = src.iter().map(|&id| m.arg(id)).collect();
	JList::unmodifiable(mapped)
}

/// `ir::insn_tree::DetachedCopy` (PORTING.md resolved question 11f/17f): field-for-field copy, insn
/// and arg IDs through `m`; registers no SSA uses.
impl DetachedCopy for InsnNode {
	fn detached_copy(&self, m: &mut dyn IdMap) -> Self {
		let result = self.result.map(|id| m.arg(id));
		let arguments = detached_arguments(&self.arguments, m);
		let kind = self.kind.detached_copy(m);
		InsnNode {
			line_attr_node: detached_line_attr_node(&self.line_attr_node),
			kind,
			insn_type: self.insn_type,
			result,
			arguments,
			offset: self.offset,
		}
	}
}

/// `GotoNode` payload: only the `int target` offset (no body ID).
fn detached_goto_node(p: &GotoNode) -> GotoNode {
	GotoNode { target: p.target }
}

/// `IfNode` payload: `thenBlock`/`elseBlock` are kept body IDs.
fn detached_if_node(p: &IfNode, m: &mut dyn IdMap) -> IfNode {
	m.body_ref("IfNode.thenBlock");
	m.body_ref("IfNode.elseBlock");
	IfNode {
		goto_node: detached_goto_node(&p.goto_node),
		op: p.op,
		then_block: p.then_block,
		else_block: p.else_block,
	}
}

/// Per-variant payload copy. Payloads with crate-visible fields and no owned/body IDs are copied
/// here; the others implement `DetachedCopy` in their own files.
impl DetachedCopy for InsnNodeKind {
	fn detached_copy(&self, m: &mut dyn IdMap) -> Self {
		match self {
			InsnNodeKind::InsnNode => InsnNodeKind::InsnNode,
			InsnNodeKind::ArithNode(p) => InsnNodeKind::ArithNode(p.detached_copy(m)),
			InsnNodeKind::ConstClassNode(p) => InsnNodeKind::ConstClassNode(p.detached_copy(m)),
			InsnNodeKind::ConstStringNode(p) => InsnNodeKind::ConstStringNode(Box::new(p.detached_copy(m))),
			InsnNodeKind::FillArrayData(p) => InsnNodeKind::FillArrayData(Box::new(p.detached_copy(m))),
			InsnNodeKind::FillArrayInsn(p) => InsnNodeKind::FillArrayInsn(p.detached_copy(m)),
			InsnNodeKind::FilledNewArrayNode(p) => InsnNodeKind::FilledNewArrayNode(p.detached_copy(m)),
			InsnNodeKind::GotoNode(p) => InsnNodeKind::GotoNode(detached_goto_node(p)),
			InsnNodeKind::IfNode(p) => InsnNodeKind::IfNode(Box::new(detached_if_node(p, m))),
			InsnNodeKind::IndexInsnNode(p) => InsnNodeKind::IndexInsnNode(p.detached_copy(m)),
			InsnNodeKind::InvokeCustomNode(p) => InsnNodeKind::InvokeCustomNode(Box::new(p.detached_copy(m))),
			InsnNodeKind::InvokeCustomRawNode(p) => InsnNodeKind::InvokeCustomRawNode(Box::new(p.detached_copy(m))),
			// InvokeNode: `type` and `mth` (MethodInfo, not a body ID).
			InsnNodeKind::InvokeNode(p) => InsnNodeKind::InvokeNode(p.clone()),
			InsnNodeKind::InvokePolymorphicNode(p) => InsnNodeKind::InvokePolymorphicNode(Box::new(p.detached_copy(m))),
			InsnNodeKind::NewArrayNode(p) => InsnNodeKind::NewArrayNode(p.detached_copy(m)),
			InsnNodeKind::PhiInsn(p) => InsnNodeKind::PhiInsn(Box::new(p.detached_copy(m))),
			InsnNodeKind::SwitchData(p) => InsnNodeKind::SwitchData(Box::new(p.detached_copy(m))),
			InsnNodeKind::SwitchInsn(p) => InsnNodeKind::SwitchInsn(Box::new(p.detached_copy(m))),
			InsnNodeKind::JsrNode(p) => InsnNodeKind::JsrNode(p.detached_copy(m)),
			// ConstructorInsn: `callMth` (MethodInfo) and `callType` (enum), no body ID.
			InsnNodeKind::ConstructorInsn(p) => InsnNodeKind::ConstructorInsn(p.clone()),
			InsnNodeKind::TernaryInsn(p) => InsnNodeKind::TernaryInsn(p.detached_copy(m)),
		}
	}
}

/// The wrapped insn of `arg` when it is an `InsnWrapArg` (Java `arg.isInsnWrap()` +
/// `((InsnWrapArg) arg).getWrapInsn()`), read from a body the caller already borrowed.
#[inline]
fn wrap_insn_in(body: &MethodBody, arg: ArgId) -> Option<InsnId> {
	match &body.args[arg].kind {
		InsnArgKind::InsnWrapArg(wrap) => Some(wrap.wrapped_insn()),
		_ => None,
	}
}

/// One step of a for-each over `this`'s live argument list (`ArrayListItr` semantics): the next
/// argument and, if it is an `InsnWrapArg`, its wrapped insn. `None` when the iteration ends.
#[inline]
fn next_arg_and_wrap(body: &MethodBody, this: InsnId, it: &mut ArrayListItr) -> Option<(ArgId, Option<InsnId>)> {
	let arguments = &body.insns[this].arguments;
	if !it.has_next(arguments) {
		return None;
	}
	let arg = it.next(arguments);
	Some((arg, wrap_insn_in(body, arg)))
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for InsnNode {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		self.line_attr_node.attr_node.trace(m);
		self.result.trace(m);
		self.arguments.trace(m);
		self.kind.trace(m);
	}
}

/// PORTING.md 25 L1: the body IDs this object holds (sweep of retained bodies).
impl crate::ir::sweep::Trace for InsnNodeKind {
	fn trace(&self, m: &mut crate::ir::sweep::Marker) {
		use crate::ir::sweep::Trace as _;
		match self {
			InsnNodeKind::FillArrayInsn(x) => x.trace(m),
			InsnNodeKind::IfNode(x) => x.trace(m),
			InsnNodeKind::InvokeCustomNode(x) => x.trace(m),
			InsnNodeKind::InvokeCustomRawNode(x) => x.trace(m),
			InsnNodeKind::PhiInsn(x) => x.trace(m),
			InsnNodeKind::SwitchInsn(x) => x.trace(m),
			InsnNodeKind::TernaryInsn(x) => x.trace(m),
			// No body IDs in these payloads.
			InsnNodeKind::InsnNode
			| InsnNodeKind::ArithNode(_)
			| InsnNodeKind::ConstClassNode(_)
			| InsnNodeKind::ConstStringNode(_)
			| InsnNodeKind::FillArrayData(_)
			| InsnNodeKind::FilledNewArrayNode(_)
			| InsnNodeKind::GotoNode(_)
			| InsnNodeKind::IndexInsnNode(_)
			| InsnNodeKind::InvokeNode(_)
			| InsnNodeKind::InvokePolymorphicNode(_)
			| InsnNodeKind::NewArrayNode(_)
			| InsnNodeKind::SwitchData(_)
			| InsnNodeKind::JsrNode(_)
			| InsnNodeKind::ConstructorInsn(_) => {}
		}
	}
}
