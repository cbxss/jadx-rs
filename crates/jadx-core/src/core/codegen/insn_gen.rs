// Ported from jadx-core/src/main/java/jadx/core/codegen/InsnGen.java

//! Java `public class InsnGen`.
//!
//! TYPES.tsv: scope `value`, equality `identity`. Subclasses `ConditionGen` and `RegionGen`
//! (PORTING.md resolved questions 2 and 5): one struct with `kind: InsnGenKind`; the subclass files
//! hold their constructors (`InsnGen::new_kind(..)`) and their own members as associated functions
//! taking `this: &InsnGen`. Neither subclass overrides an `InsnGen` method, so nothing here
//! dispatches on `kind`.
//!
//! Fields (OWNERSHIP.tsv): `mgen: &MethodGen` (borrowed), `mth: MethodId`, `root` is the
//! `/*&RootNode param*/` (reached through `cx.root`), `fallback: bool`.
//!
//! Every method touches the method body, so it takes `cx: &mut Ctx` first. `cx.mth` must be
//! `self.mth`: instructions and args are read from `cx.body()`. Objects of other method bodies of
//! the same unit (anonymous constructor args, lambda method args, `FieldReplaceAttr` var refs) are
//! reached through `cx.for_mth(..)`.
//!
//! `ICodeWriter` parameters of `InsnGen` members are the handle `&Shared<dyn ICodeWriter>`, as in
//! `ConditionGen`, `RegionGen`, `MethodGen` and `InsnCodeOffset.attach`: `makeTernary` passes the
//! writer on to `ConditionGen` and `makeInlinedLambdaMethod` to `MethodGen.addInstructions`, and
//! those re-enter `InsnGen`, so no caller may hold a `get()` guard across an `InsnGen` call. Direct
//! writes take a statement-long `code.get()` guard; callees that take `&mut dyn ICodeWriter`
//! (`CodeGenUtils`, `ClassGen`, the static `makeStaticFieldAccess`) get `&mut *code.get()` for the
//! call. The static `makeStaticFieldAccess` keeps `&mut dyn ICodeWriter` (its other caller,
//! `AnnotationGen`, has only a `&mut dyn`).
//! Java `attachAnnotation(null)` / `attachDefinition(null)` are no-ops in every implementor, so a
//! nullable annotation is attached only when present.
//!
//! TODO(phase 4): `NameGen.assignArg` / `getLoopLabel` / `inheritUsedNames` mutate the `NameGen`
//! owned by `mgen`, but OWNERSHIP.tsv gives `InsnGen.mgen` as `&MethodGen` and `MethodGen.nameGen`
//! as an owned `NameGen` (also aliased by `ClassGen.outerNameGen`). The calls below are written as
//! Java has them; making `NameGen` an aliased mutable object (`Shared<NameGen>`) needs an
//! `overrides.tsv` row and regenerated tables.

use std::sync::LazyLock;

use jadx_input_api::api::plugins::input::data::method_handle_type::MethodHandleType;

use crate::api::comments_level::CommentsLevel;
use crate::api::i_code_writer::ICodeWriter;
use crate::api::metadata::annotations::insn_code_offset::InsnCodeOffset;
use crate::api::metadata::annotations::var_node;
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::codegen::class_gen::ClassGen;
use crate::core::codegen::condition_gen::ConditionGen;
use crate::core::codegen::method_gen::{self, MethodGen};
use crate::core::codegen::type_gen;
use crate::core::codegen::utils::code_gen_utils;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::field_init_insn_attr::FieldInitInsnAttr;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::attributes::nodes::anonymous_class_attr::AnonymousClassAttr;
use crate::core::dex::attributes::nodes::field_replace_attr::{FieldReplaceAttr, ReplaceWith};
use crate::core::dex::attributes::nodes::generic_info_attr::GenericInfoAttr;
use crate::core::dex::attributes::nodes::loop_label_attr::LoopLabelAttr;
use crate::core::dex::attributes::nodes::method_replace_attr::MethodReplaceAttr;
use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
use crate::core::dex::attributes::nodes::skip_method_args_attr::SkipMethodArgsAttr;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::arith_node::ArithNode;
use crate::core::dex::instructions::arith_op::ArithOp;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::insn_arg::{InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::literal_arg::LiteralArg;
use crate::core::dex::instructions::args::named_arg::NamedArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::const_class_node::ConstClassNode;
use crate::core::dex::instructions::const_string_node::ConstStringNode;
use crate::core::dex::instructions::fill_array_insn::FillArrayInsn;
use crate::core::dex::instructions::filled_new_array_node::FilledNewArrayNode;
use crate::core::dex::instructions::goto_node::GotoNode;
use crate::core::dex::instructions::if_node::IfNode;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::invoke_custom_node::InvokeCustomNode;
use crate::core::dex::instructions::invoke_custom_raw_node::InvokeCustomRawNode;
use crate::core::dex::instructions::invoke_node::InvokeNode;
use crate::core::dex::instructions::invoke_type::InvokeType;
use crate::core::dex::instructions::java::jsr_node::JsrNode;
use crate::core::dex::instructions::mods::constructor_insn::ConstructorInsn;
use crate::core::dex::instructions::mods::ternary_insn::TernaryInsn;
use crate::core::dex::instructions::new_array_node::NewArrayNode;
use crate::core::dex::instructions::switch_insn::SwitchInsn;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::i_method_details::{MethodDetails, MethodDetailsAttr};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::android::android_resources_utils::handle_app_res_field;
use crate::core::utils::exceptions::codegen_exception;
use crate::core::utils::exceptions::jadx_runtime_exception::{self, JADX_RUNTIME_EXCEPTION};
use crate::core::utils::region_utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, BlockId, ClassId, ClassInfoId, CodeVarId, FieldId, FieldInfoId, InsnId, InsnTree, MethodId, MethodInfoId, Shared, UnitId};
use crate::java::exceptions::{java_try, throw, EXCEPTION};
use crate::java::util::{EnumSet, JavaEnum};
use crate::java::{JResult, JStr, JStrBuilder};
use crate::jthrow;

// Java: private static final Logger LOG = LoggerFactory.getLogger(InsnGen.class);
// (unused in this class)

/// Java `protected enum Flags`.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Flags {
	BODY_ONLY,
	BODY_ONLY_NOWRAP,
	INLINE,
}

impl JavaEnum for Flags {
	const VALUES: &'static [Self] = &[Flags::BODY_ONLY, Flags::BODY_ONLY_NOWRAP, Flags::INLINE];

	fn ordinal(self) -> usize {
		match self {
			Flags::BODY_ONLY => 0,
			Flags::BODY_ONLY_NOWRAP => 1,
			Flags::INLINE => 2,
		}
	}
}

impl Flags {
	/// Java `name()`.
	pub fn name(self) -> &'static str {
		match self {
			Flags::BODY_ONLY => "BODY_ONLY",
			Flags::BODY_ONLY_NOWRAP => "BODY_ONLY_NOWRAP",
			Flags::INLINE => "INLINE",
		}
	}
}

/// HotSpot's helpful NPE for `MethodGen.getLabelName((BlockNode) null)` (MethodGen.java:547).
const NPE_LABEL_NAME_BLOCK: &str =
	"NullPointerException: Cannot invoke \"jadx.core.dex.nodes.BlockNode.getCId()\" because \"block\" is null";

/// Java `private static final Set<Flags> EMPTY_FLAGS = EnumSet.noneOf(Flags.class);`
static EMPTY_FLAGS: LazyLock<EnumSet<Flags>> = LazyLock::new(EnumSet::none_of);
/// Java `private static final Set<Flags> BODY_ONLY_FLAG = EnumSet.of(Flags.BODY_ONLY);`
static BODY_ONLY_FLAG: LazyLock<EnumSet<Flags>> = LazyLock::new(|| {
	let mut s = EnumSet::none_of();
	s.add(Flags::BODY_ONLY);
	s
});
/// Java `private static final Set<Flags> BODY_ONLY_NOWRAP_FLAGS = EnumSet.of(Flags.BODY_ONLY_NOWRAP);`
static BODY_ONLY_NOWRAP_FLAGS: LazyLock<EnumSet<Flags>> = LazyLock::new(|| {
	let mut s = EnumSet::none_of();
	s.add(Flags::BODY_ONLY_NOWRAP);
	s
});

/// Java `code.attachAnnotation(node)` with a `ClassNode` / `MethodNode` / `FieldNode` as the
/// `ICodeAnnotation`. Divergence: Java attaches the node object itself, so two attaches of the same
/// node are `==`; here each attach wraps a fresh `Shared<CodeNodeRef>` (the convention every
/// codegen file uses), so `ptr_eq` between them is false. Annotation consumers compare
/// `CodeNodeRef` values, not handles.
fn attach_node_annotation(code: &mut dyn ICodeWriter, obj: CodeNodeRef) {
	code.attach_annotation_i_code_annotation(Shared::new(obj).upcast(|a| a as _));
}

/// Java `code.attachAnnotation(node)` where Java can pass `null` (`makeConstructor`: `refMth`,
/// `resolveClass(..)`): `null` is a no-op in every implementor (`AnnotatedCodeWriter` returns
/// early, `SimpleCodeWriter` ignores all).
fn attach_annotation_opt(code: &mut dyn ICodeWriter, obj: Option<CodeNodeRef>) {
	if let Some(obj) = obj {
		attach_node_annotation(code, obj);
	}
}

/// Java `(LiteralArg) arg`.
fn cast_literal_arg(cx: &Ctx<'_>, arg: ArgId) -> ArgId {
	match &cx.body().args[arg].kind {
		InsnArgKind::LiteralArg(_) => arg,
		other => panic!("ClassCastException: {} cannot be cast to LiteralArg", other.simple_name()),
	}
}

/// Java `(ArgType) ((IndexInsnNode) insn).getIndex()`.
fn index_as_arg_type(cx: &Ctx<'_>, insn: InsnId) -> ArgType {
	match IndexInsnNode::get_index(cx, insn) {
		InsnIndex::Type(t) => t.clone(),
		InsnIndex::Field(_) => panic!("ClassCastException: FieldInfo cannot be cast to ArgType"),
	}
}

/// Java `(FieldInfo) ((IndexInsnNode) insn).getIndex()`.
fn index_as_field_info(cx: &Ctx<'_>, insn: InsnId) -> FieldInfoId {
	match IndexInsnNode::get_index(cx, insn) {
		InsnIndex::Field(f) => *f,
		InsnIndex::Type(_) => panic!("ClassCastException: ArgType cannot be cast to FieldInfo"),
	}
}

/// Java `x instanceof ConstructorInsn`.
fn is_constructor_insn(cx: &Ctx<'_>, insn: InsnId) -> bool {
	matches!(cx.body().insns[insn].kind, InsnNodeKind::ConstructorInsn(..))
}

/// Subclass kinds of `InsnGen` (PORTING.md resolved question 2). The subclasses have no fields.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InsnGenKind {
	InsnGen,
	ConditionGen,
	RegionGen,
}

/// Java `public class InsnGen`.
pub struct InsnGen<'a> {
	/// Subclass kind (resolved question 5).
	pub(crate) kind: InsnGenKind,
	/// Java `protected final MethodGen mgen;`
	pub(crate) mgen: &'a MethodGen<'a>,
	/// Java `protected final MethodNode mth;`
	pub(crate) mth: MethodId,
	// Java `protected final RootNode root;` -> `cx.root` (OWNERSHIP.tsv `/*&RootNode param*/`).
	/// Java `protected final boolean fallback;`
	pub(crate) fallback: bool,
}

impl<'a> InsnGen<'a> {
	/// Java `public InsnGen(MethodGen mgen, boolean fallback)`.
	pub fn new(mgen: &'a MethodGen<'a>, fallback: bool) -> InsnGen<'a> {
		InsnGen::new_kind(InsnGenKind::InsnGen, mgen, fallback)
	}

	/// Java `super(mgen, fallback)` from a subclass constructor (resolved question 5).
	pub(crate) fn new_kind(kind: InsnGenKind, mgen: &'a MethodGen<'a>, fallback: bool) -> InsnGen<'a> {
		InsnGen {
			kind,
			mgen,
			mth: mgen.get_method_node(),
			// Java: this.root = mth.root(); -> cx.root
			fallback,
		}
	}

	/// Java `private boolean isFallback()`.
	fn is_fallback(&self) -> bool {
		self.fallback
	}

	/// Java `public void addArgDot(ICodeWriter code, InsnArg arg) throws CodegenException`.
	pub fn add_arg_dot(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, arg: ArgId) -> JResult<()> {
		let len = code.get().get_length();
		self.add_arg_i_code_writer_insn_arg_boolean(cx, code, arg, true)?;
		if len != code.get().get_length() {
			code.get().add_char('.' as u16);
		}
		Ok(())
	}

	/// Java `public void addArg(ICodeWriter code, InsnArg arg) throws CodegenException`.
	pub fn add_arg_i_code_writer_insn_arg(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, arg: ArgId) -> JResult<()> {
		self.add_arg_i_code_writer_insn_arg_boolean(cx, code, arg, true)
	}

	/// Java `public void addArg(ICodeWriter code, InsnArg arg, boolean wrap) throws CodegenException`.
	pub fn add_arg_i_code_writer_insn_arg_boolean(
		&self,
		cx: &mut Ctx<'_>,
		code: &Shared<dyn ICodeWriter>,
		arg: ArgId,
		wrap: bool,
	) -> JResult<()> {
		self.add_arg_i_code_writer_insn_arg_set(cx, code, arg, if wrap { *BODY_ONLY_FLAG } else { *BODY_ONLY_NOWRAP_FLAGS })
	}

	/// Java `public void addArg(ICodeWriter code, InsnArg arg, Set<Flags> flags) throws CodegenException`.
	pub fn add_arg_i_code_writer_insn_arg_set(
		&self,
		cx: &mut Ctx<'_>,
		code: &Shared<dyn ICodeWriter>,
		arg: ArgId,
		flags: EnumSet<Flags>,
	) -> JResult<()> {
		if InsnArg::is_register(cx, arg) {
			let reg = arg;
			if code.get().is_metadata_supported() {
				// Java attachAnnotation(null) is a no-op
				if let Some(ann) = var_node::get_ref(cx, self.mth, reg) {
					code.get().attach_annotation_i_code_annotation(ann);
				}
			}
			let name = self.mgen.get_name_gen().borrow().use_arg(cx, reg);
			code.get().add_string(&name);
		} else if InsnArg::is_literal(cx, arg) {
			self.add_literal_arg(cx, code, arg, flags);
		} else if InsnArg::is_insn_wrap(cx, arg) {
			self.add_wrapped_arg(cx, code, arg, flags)?;
		} else if InsnArg::is_named(cx, arg) {
			// Java: ((Named) arg).getName() -- isNamed() is true only for NamedArg
			let name = NamedArg::get_name(cx, arg);
			code.get().add_string(&name);
		} else {
			let mut sb = JStrBuilder::new();
			sb.append_str("Unknown arg type ");
			sb.append(&InsnArg::to_jstring(cx, arg));
			return Err(codegen_exception::new_string(sb.build()));
		}
		Ok(())
	}

	/// Java `private void addLiteralArg(ICodeWriter code, LiteralArg litArg, Set<Flags> flags)`.
	fn add_literal_arg(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, lit_arg: ArgId, flags: EnumSet<Flags>) {
		let literal_str = self.lit(cx, lit_arg);
		if !flags.contains(Flags::BODY_ONLY_NOWRAP) && literal_str.starts_with(&JStr::from("-")) {
			code.get().add_char('(' as u16).add_string(&literal_str).add_char(')' as u16);
		} else {
			code.get().add_string(&literal_str);
		}
	}

	/// Java `private void addWrappedArg(ICodeWriter code, InsnWrapArg arg, Set<Flags> flags) throws CodegenException`.
	fn add_wrapped_arg(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, arg: ArgId, flags: EnumSet<Flags>) -> JResult<()> {
		let wrap_insn = InsnWrapArg::get_wrap_insn(cx, arg);
		if cx.body().insns[wrap_insn].contains_a_flag(AFlag::FORCE_ASSIGN_INLINE) {
			code.get().add_char('(' as u16);
			self.make_insn_insn_node_i_code_writer_flags(cx, wrap_insn, code, Some(Flags::INLINE))?;
			code.get().add_char(')' as u16);
		} else {
			self.make_insn_body(cx, code, wrap_insn, flags)?;
		}
		Ok(())
	}

	/// Java `public void assignVar(ICodeWriter code, InsnNode insn) throws CodegenException`.
	pub fn assign_var(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, insn: InsnId) -> JResult<()> {
		let arg = InsnNode::get_result(cx, insn);
		if cx.body().insns[insn].contains_a_flag(AFlag::DECLARE_VAR) {
			self.declare_var_i_code_writer_register_arg(cx, code, arg.expect("NPE: insn.getResult() is null"));
		} else {
			self.add_arg_i_code_writer_insn_arg_boolean(cx, code, arg.expect("NPE: insn.getResult() is null"), false)?;
		}
		Ok(())
	}

	/// Java `public void declareVar(ICodeWriter code, RegisterArg arg)`.
	pub fn declare_var_i_code_writer_register_arg(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, arg: ArgId) {
		let s_var = RegisterArg::get_s_var(cx, arg).expect("NPE: arg.getSVar() is null");
		let code_var = SSAVar::get_code_var(cx, s_var);
		self.declare_var_i_code_writer_code_var(cx, code, code_var);
	}

	/// Java `public void declareVar(ICodeWriter code, CodeVar codeVar)`.
	pub fn declare_var_i_code_writer_code_var(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, code_var: CodeVarId) {
		if CodeVar::is_final(cx, code_var) {
			code.get().add_string(&JStr::from("final "));
		}
		let type_ = CodeVar::get_type(cx, code_var).expect("NPE: codeVar.getType() is null");
		self.use_type(cx, code, &type_);
		code.get().add_char(' ' as u16);
		self.def_var(cx, code, code_var);
	}

	/// Variable definition without type, only var name
	///
	/// Java `private void defVar(ICodeWriter code, CodeVar codeVar)`.
	fn def_var(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, code_var: CodeVarId) {
		// TODO(phase 4): NameGen.assignArg needs a mutable NameGen (see module doc).
		let var_name = self.mgen.get_name_gen().borrow_mut().assign_arg(cx, code_var);
		if code.get().is_metadata_supported() {
			// Java attachDefinition(null) is a no-op
			if let Some(var_node) = var_node::get_method_node_code_var(cx, self.mth, code_var) {
				code.get().attach_definition(CodeNodeRef::Var(var_node));
			}
		}
		code.get().add_string(&var_name);
	}

	/// Java `private String lit(LiteralArg arg)`.
	fn lit(&self, cx: &Ctx<'_>, arg: ArgId) -> JStr {
		type_gen::literal_to_string_literal_arg_i_dex_node_boolean::<MethodNode>(cx, arg, self.mth, self.fallback)
	}

	/// Java `private void instanceField(ICodeWriter code, FieldInfo field, InsnArg arg) throws CodegenException`.
	fn instance_field(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, field: FieldInfoId, arg: ArgId) -> JResult<()> {
		let _p_cls: ClassId = MethodNode::get_parent_class(&*cx.root, self.mth);
		// Java: pCls.root().resolveField(field) -- pCls.root() is the same RootNode
		let field_node: Option<FieldId> = cx.root.resolve_field(field);
		if let Some(field_node) = field_node {
			let replace = cx.root.arenas.fields[field_node].get::<FieldReplaceAttr>(&a_type::FIELD_REPLACE);
			if let Some(replace) = replace {
				let replace_type = replace.get_ref().get_replace_type();
				match replace_type {
					ReplaceWith::CLASS_INSTANCE => {
						let cls_ref = replace.get_ref().get_cls_ref();
						self.use_class_i_code_writer_class_info(cx, code, cls_ref);
						code.get().add_string(&JStr::from(".this"));
					}
					ReplaceWith::VAR => {
						// The var ref is an InsnArg of the method body it was taken from (BodyRef): that version
						// of the body, even if the method was reloaded since (Java keeps the old object).
						let var_ref = replace.get_ref().get_var_ref();
						cx.with_body_at(var_ref.mth, var_ref.epoch, |var_cx| {
							self.add_arg_i_code_writer_insn_arg(var_cx, code, var_ref.id)
						})?;
					}
				}
				return Ok(());
			}
		}
		self.add_arg_dot(cx, code, arg)?;
		if let Some(field_node) = field_node {
			attach_node_annotation(&mut *code.get(), CodeNodeRef::Field(field_node));
		}
		match field_node {
			None => {
				let alias = FieldInfo::get_alias(&*cx.root, field);
				code.get().add_string(&alias);
			}
			Some(field_node) => {
				let alias = FieldNode::get_alias(&*cx.root, field_node);
				code.get().add_string(&alias);
			}
		}
		Ok(())
	}

	/// Java `protected void staticField(ICodeWriter code, FieldInfo field) throws CodegenException`.
	pub(crate) fn static_field(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, field: FieldInfoId) -> JResult<()> {
		let field_node: Option<FieldId> = cx.root.resolve_field(field);
		if let Some(fnode) = field_node {
			if cx.root.arenas.fields[fnode].contains_a_flag(AFlag::INLINE_INSTANCE_FIELD) && {
				let parent = FieldNode::get_parent_class(&*cx.root, fnode);
				cx.root.arenas.classes[parent].contains_i_jadx_attr_type(&a_type::ANONYMOUS_CLASS)
			} {
				let init_insn_attr = cx.root.arenas.fields[fnode].get::<FieldInitInsnAttr>(&a_type::FIELD_INIT_INSN);
				if let Some(init_insn_attr) = init_insn_attr {
					// Java: InsnNode insn = initInsnAttr.getInsn();
					// The attribute holds a detached InsnTree (resolved question 17f): the instanceof test
					// reads the root insn; only the codegen call gets a copy in the current body.
					let is_ctor = {
						let guard = init_insn_attr.get_ref();
						let tree: &InsnTree = guard.get_insn();
						matches!(tree.root_insn().kind, InsnNodeKind::ConstructorInsn(..))
					};
					if is_ctor {
						cx.root.arenas.fields[fnode].add_a_flag(AFlag::DONT_GENERATE);
						let parent = FieldNode::get_parent_class(&*cx.root, fnode);
						let insn: InsnId = {
							// shared guard: copy_into only clones attribute handles
							let guard = init_insn_attr.get_ref();
							guard.get_insn().copy_into(cx)
						};
						self.inline_anonymous_constructor(cx, code, parent, insn)?;
						return Ok(());
					}
				}
			}
		}
		make_static_field_access_i_code_writer_field_info_field_node_class_gen(
			cx.root,
			&mut *code.get(),
			field,
			field_node,
			self.mgen.get_class_gen(),
		);
		Ok(())
	}

	/// Java `public void useClass(ICodeWriter code, ArgType type)`.
	pub fn use_class_i_code_writer_arg_type(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, type_: &ArgType) {
		self.mgen.get_class_gen().use_class_i_code_writer_arg_type(cx.root, &mut *code.get(), type_);
	}

	/// Java `public void useClass(ICodeWriter code, ClassInfo cls)`.
	pub fn use_class_i_code_writer_class_info(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, cls: ClassInfoId) {
		self.mgen.get_class_gen().use_class_i_code_writer_class_info(&*cx.root, &mut *code.get(), cls);
	}

	/// Java `protected void useType(ICodeWriter code, ArgType type)`.
	pub(crate) fn use_type(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, type_: &ArgType) {
		self.mgen.get_class_gen().use_type(cx.root, &mut *code.get(), type_);
	}

	/// Java `public void makeInsn(InsnNode insn, ICodeWriter code) throws CodegenException`.
	pub fn make_insn_insn_node_i_code_writer(&self, cx: &mut Ctx<'_>, insn: InsnId, code: &Shared<dyn ICodeWriter>) -> JResult<()> {
		self.make_insn_insn_node_i_code_writer_flags(cx, insn, code, None)
	}

	/// Java `protected void makeInsn(InsnNode insn, ICodeWriter code, Flags flag) throws CodegenException`.
	/// `flag` is nullable (`makeInsn(insn, code, null)`).
	pub(crate) fn make_insn_insn_node_i_code_writer_flags(
		&self,
		cx: &mut Ctx<'_>,
		insn: InsnId,
		code: &Shared<dyn ICodeWriter>,
		flag: Option<Flags>,
	) -> JResult<()> {
		if InsnNode::get_type(cx, insn) == InsnType::REGION_ARG {
			return Ok(());
		}
		let result = java_try(|| {
			if flag == Some(Flags::BODY_ONLY) || flag == Some(Flags::BODY_ONLY_NOWRAP) {
				self.make_insn_body(
					cx,
					code,
					insn,
					if flag == Some(Flags::BODY_ONLY) { *BODY_ONLY_FLAG } else { *BODY_ONLY_NOWRAP_FLAGS },
				)?;
			} else {
				if flag != Some(Flags::INLINE) {
					let source_line = cx.body().insns[insn].get_source_line();
					code.get().start_line_with_num(source_line);
					InsnCodeOffset::attach_i_code_writer_insn_node(cx, &mut *code.get(), Some(insn));
					if cx.body().insns[insn].contains_a_flag(AFlag::COMMENT_OUT) {
						code.get().add_string(&JStr::from("// "));
					}
				}
				let res_arg = InsnNode::get_result(cx, insn);
				if let Some(res_arg) = res_arg {
					let var = RegisterArg::get_s_var(cx, res_arg);
					if var.is_none()
						|| SSAVar::get_use_count(cx, var.expect("checked")) != 0
						|| InsnNode::get_type(cx, insn) != InsnType::CONSTRUCTOR
					{
						self.assign_var(cx, code, insn)?;
						code.get().add_string(&JStr::from(" = "));
					}
				}
				self.make_insn_body(cx, code, insn, *EMPTY_FLAGS)?;
				if flag != Some(Flags::INLINE) {
					code.get().add_char(';' as u16);
					let root: &RootNode = &*cx.root;
					let insn_node: &InsnNode = &cx.body().insns[insn];
					code_gen_utils::add_code_comments_i_code_writer_notification_attr_node_i_attribute_node(
						root,
						&mut *code.get(),
						&root.arenas.methods[self.mth].notification_attr_node,
						Some(insn_node),
					);
				}
			}
			Ok(())
		});
		match result {
			Ok(()) => Ok(()),
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let mut sb = JStrBuilder::new();
				sb.append_str("Error generate insn: ");
				sb.append(&InsnNode::to_jstring(cx, insn));
				Err(codegen_exception::new_method_node_string_throwable(&*cx.root, self.mth, sb.build(), Some(e)))
			}
			Err(e) => e.rethrow(),
		}
	}

	/// Java `private void makeInsnBody(ICodeWriter code, InsnNode insn, Set<Flags> state) throws CodegenException`.
	fn make_insn_body(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, insn: InsnId, state: EnumSet<Flags>) -> JResult<()> {
		match InsnNode::get_type(cx, insn) {
			InsnType::CONST_STR => {
				let str = ConstStringNode::get_string(cx, insn).expect("NPE: StringUtils.unescapeString(null)");
				let unescaped = cx.root.get_string_utils().unescape_string(&str);
				code.get().add_string(&unescaped);
			}

			InsnType::CONST_CLASS => {
				let cls_type = ConstClassNode::get_cls_type(cx, insn);
				self.use_type(cx, code, &cls_type);
				code.get().add_string(&JStr::from(".class"));
			}

			InsnType::CONST => {
				let arg = cast_literal_arg(cx, InsnNode::get_arg(cx, insn, 0));
				let s = self.lit(cx, arg);
				code.get().add_string(&s);
			}

			InsnType::MOVE => {
				let a0 = InsnNode::get_arg(cx, insn, 0);
				self.add_arg_i_code_writer_insn_arg_boolean(cx, code, a0, false)?;
			}

			InsnType::CHECK_CAST | InsnType::CAST => {
				let wrap = state.contains(Flags::BODY_ONLY);
				if wrap {
					code.get().add_char('(' as u16);
				}
				code.get().add_char('(' as u16);
				let t = index_as_arg_type(cx, insn);
				self.use_type(cx, code, &t);
				code.get().add_string(&JStr::from(") "));
				let a0 = InsnNode::get_arg(cx, insn, 0);
				self.add_arg_i_code_writer_insn_arg_boolean(cx, code, a0, true)?;
				if wrap {
					code.get().add_char(')' as u16);
				}
			}

			InsnType::ARITH => {
				self.make_arith(cx, insn, code, state)?;
			}

			InsnType::NEG => {
				self.one_arg_insn(cx, code, insn, state, '-' as u16)?;
			}

			InsnType::NOT => {
				let a0 = InsnNode::get_arg(cx, insn, 0);
				// Java `==` on ArgType -> identity
				let is_bool = InsnArg::get_type(cx, a0).map_or(false, |t| t.same(&arg_type::BOOLEAN));
				let op = if is_bool { '!' as u16 } else { '~' as u16 };
				self.one_arg_insn(cx, code, insn, state, op)?;
			}

			InsnType::RETURN => {
				if InsnNode::get_args_count(cx, insn) != 0 {
					code.get().add_string(&JStr::from("return "));
					let a0 = InsnNode::get_arg(cx, insn, 0);
					self.add_arg_i_code_writer_insn_arg_boolean(cx, code, a0, false)?;
				} else {
					code.get().add_string(&JStr::from("return"));
				}
			}

			InsnType::BREAK => {
				code.get().add_string(&JStr::from("break"));
				let label_attr = cx.body().insns[insn].get::<LoopLabelAttr>(&a_type::LOOP_LABEL);
				if let Some(label_attr) = label_attr {
					// TODO(phase 4): NameGen.getLoopLabel needs a mutable NameGen (see module doc).
					let label = self.mgen.get_name_gen().borrow_mut().get_loop_label(cx, &label_attr);
					code.get().add_char(' ' as u16).add_string(&label);
				}
			}

			InsnType::CONTINUE => {
				code.get().add_string(&JStr::from("continue"));
			}

			InsnType::THROW => {
				code.get().add_string(&JStr::from("throw "));
				let a0 = InsnNode::get_arg(cx, insn, 0);
				self.add_arg_i_code_writer_insn_arg_boolean(cx, code, a0, true)?;
			}

			InsnType::CMP_L | InsnType::CMP_G => {
				let a0 = InsnNode::get_arg(cx, insn, 0);
				let a1 = InsnNode::get_arg(cx, insn, 1);
				code.get().add_char('(' as u16);
				self.add_arg_i_code_writer_insn_arg(cx, code, a0)?;
				code.get().add_string(&JStr::from(" > "));
				self.add_arg_i_code_writer_insn_arg(cx, code, a1)?;
				code.get().add_string(&JStr::from(" ? 1 : ("));
				let a0 = InsnNode::get_arg(cx, insn, 0);
				let a1 = InsnNode::get_arg(cx, insn, 1);
				self.add_arg_i_code_writer_insn_arg(cx, code, a0)?;
				code.get().add_string(&JStr::from(" == "));
				self.add_arg_i_code_writer_insn_arg(cx, code, a1)?;
				code.get().add_string(&JStr::from(" ? 0 : -1))"));
			}

			InsnType::INSTANCE_OF => {
				let wrap = state.contains(Flags::BODY_ONLY);
				if wrap {
					code.get().add_char('(' as u16);
				}
				let a0 = InsnNode::get_arg(cx, insn, 0);
				self.add_arg_i_code_writer_insn_arg(cx, code, a0)?;
				code.get().add_string(&JStr::from(" instanceof "));
				let t = index_as_arg_type(cx, insn);
				self.use_type(cx, code, &t);
				if wrap {
					code.get().add_char(')' as u16);
				}
			}
			InsnType::CONSTRUCTOR => {
				// Java: (ConstructorInsn) insn
				self.make_constructor(cx, insn, code)?;
			}

			InsnType::INVOKE => {
				// Java: (InvokeNode) insn
				self.make_invoke(cx, insn, code)?;
			}

			InsnType::NEW_ARRAY => {
				let array_type = NewArrayNode::get_array_type(cx, insn);
				code.get().add_string(&JStr::from("new "));
				self.use_type(cx, code, &array_type.get_array_root_element());
				let mut k: i32 = 0;
				let args_count = InsnNode::get_args_count(cx, insn);
				while k < args_count {
					code.get().add_char('[' as u16);
					let ak = InsnNode::get_arg(cx, insn, k);
					self.add_arg_i_code_writer_insn_arg_boolean(cx, code, ak, false)?;
					code.get().add_char(']' as u16);
					k += 1;
				}
				let dim = array_type.get_array_dimension();
				while k < dim {
					code.get().add_string(&JStr::from("[]"));
					k += 1;
				}
			}

			InsnType::ARRAY_LENGTH => {
				let a0 = InsnNode::get_arg(cx, insn, 0);
				self.add_arg_i_code_writer_insn_arg(cx, code, a0)?;
				code.get().add_string(&JStr::from(".length"));
			}

			InsnType::FILLED_NEW_ARRAY => {
				self.filled_new_array(cx, insn, code)?;
			}

			InsnType::FILL_ARRAY => {
				let array_node = insn; // Java: (FillArrayInsn) insn
				if self.fallback {
					let arr_str = FillArrayInsn::data_to_string(cx, array_node);
					let a0 = InsnNode::get_arg(cx, insn, 0);
					self.add_arg_i_code_writer_insn_arg(cx, code, a0)?;
					code.get().add_string(&JStr::from(" = {"))
						.add_string(&arr_str.substring(1, arr_str.len_utf16() as i32 - 1))
						.add_string(&JStr::from("} // fill-array"));
				} else {
					self.fill_array(cx, code, array_node)?;
				}
			}

			InsnType::AGET => {
				let a0 = InsnNode::get_arg(cx, insn, 0);
				self.add_arg_i_code_writer_insn_arg(cx, code, a0)?;
				code.get().add_char('[' as u16);
				let a1 = InsnNode::get_arg(cx, insn, 1);
				self.add_arg_i_code_writer_insn_arg_boolean(cx, code, a1, false)?;
				code.get().add_char(']' as u16);
			}

			InsnType::APUT => {
				let a0 = InsnNode::get_arg(cx, insn, 0);
				self.add_arg_i_code_writer_insn_arg(cx, code, a0)?;
				code.get().add_char('[' as u16);
				let a1 = InsnNode::get_arg(cx, insn, 1);
				self.add_arg_i_code_writer_insn_arg_boolean(cx, code, a1, false)?;
				code.get().add_string(&JStr::from("] = "));
				let a2 = InsnNode::get_arg(cx, insn, 2);
				self.add_arg_i_code_writer_insn_arg_boolean(cx, code, a2, false)?;
			}

			InsnType::IGET => {
				let field_info = index_as_field_info(cx, insn);
				let a0 = InsnNode::get_arg(cx, insn, 0);
				self.instance_field(cx, code, field_info, a0)?;
			}
			InsnType::IPUT => {
				let field_info = index_as_field_info(cx, insn);
				let a1 = InsnNode::get_arg(cx, insn, 1);
				self.instance_field(cx, code, field_info, a1)?;
				code.get().add_string(&JStr::from(" = "));
				let a0 = InsnNode::get_arg(cx, insn, 0);
				self.add_arg_i_code_writer_insn_arg_boolean(cx, code, a0, false)?;
			}

			InsnType::SGET => {
				let field = index_as_field_info(cx, insn);
				self.static_field(cx, code, field)?;
			}
			InsnType::SPUT => {
				let field = index_as_field_info(cx, insn);
				self.static_field(cx, code, field)?;
				code.get().add_string(&JStr::from(" = "));
				let a0 = InsnNode::get_arg(cx, insn, 0);
				self.add_arg_i_code_writer_insn_arg_boolean(cx, code, a0, false)?;
			}

			InsnType::STR_CONCAT => {
				let wrap = state.contains(Flags::BODY_ONLY);
				if wrap {
					code.get().add_char('(' as u16);
				}
				// JAVA: iterator over insn.getArguments(); addArg does not modify the list
				let args: Vec<ArgId> = InsnNode::get_arguments(cx, insn).to_vec();
				let mut it = args.into_iter().peekable();
				while let Some(a) = it.next() {
					self.add_arg_i_code_writer_insn_arg(cx, code, a)?;
					if it.peek().is_some() {
						code.get().add_string(&JStr::from(" + "));
					}
				}
				if wrap {
					code.get().add_char(')' as u16);
				}
			}

			InsnType::MONITOR_ENTER => {
				if self.is_fallback() {
					code.get().add_string(&JStr::from("monitor-enter("));
					let a0 = InsnNode::get_arg(cx, insn, 0);
					self.add_arg_i_code_writer_insn_arg(cx, code, a0)?;
					code.get().add_char(')' as u16);
				}
			}

			InsnType::MONITOR_EXIT => {
				if self.is_fallback() {
					code.get().add_string(&JStr::from("monitor-exit("));
					if InsnNode::get_args_count(cx, insn) == 1 {
						let a0 = InsnNode::get_arg(cx, insn, 0);
						self.add_arg_i_code_writer_insn_arg(cx, code, a0)?;
					}
					code.get().add_char(')' as u16);
				}
			}

			InsnType::TERNARY => {
				// Java: (TernaryInsn) insn
				self.make_ternary(cx, insn, code, state)?;
			}

			InsnType::ONE_ARG => {
				let a0 = InsnNode::get_arg(cx, insn, 0);
				self.add_arg_i_code_writer_insn_arg_set(cx, code, a0, state)?;
			}

			/* fallback mode instructions */
			InsnType::IF => {
				self.fallback_only_insn(cx, insn)?;
				let if_insn = insn; // Java: (IfNode) insn
				code.get().add_string(&JStr::from("if ("));
				let a0 = InsnNode::get_arg(cx, insn, 0);
				self.add_arg_i_code_writer_insn_arg(cx, code, a0)?;
				code.get().add_char(' ' as u16);
				let symbol = IfNode::get_op(cx, if_insn).get_symbol();
				code.get().add_string(&symbol).add_char(' ' as u16);
				let a1 = InsnNode::get_arg(cx, insn, 1);
				self.add_arg_i_code_writer_insn_arg(cx, code, a1)?;
				let label = method_gen::get_label_name_if_node(cx, if_insn);
				code.get().add_string(&JStr::from(") goto ")).add_string(&label);
			}

			InsnType::GOTO => {
				self.fallback_only_insn(cx, insn)?;
				let label = method_gen::get_label_name_int(GotoNode::get_target(cx, insn));
				code.get().add_string(&JStr::from("goto ")).add_string(&label);
			}

			InsnType::MOVE_EXCEPTION => {
				self.fallback_only_insn(cx, insn)?;
				code.get().add_string(&JStr::from("move-exception"));
			}

			InsnType::SWITCH => {
				self.fallback_only_insn(cx, insn)?;
				let sw = insn; // Java: (SwitchInsn) insn
				code.get().add_string(&JStr::from("switch("));
				let a0 = InsnNode::get_arg(cx, insn, 0);
				self.add_arg_i_code_writer_insn_arg(cx, code, a0)?;
				code.get().add_string(&JStr::from(") {"));
				code.get().inc_indent();
				let keys: Vec<i32> = SwitchInsn::get_keys(cx, sw).to_vec();
				let size = keys.len();
				let target_blocks: Option<Vec<Option<BlockId>>> = SwitchInsn::get_target_blocks(cx, sw).map(|b| b.to_vec());
				if let Some(target_blocks) = target_blocks {
					for i in 0..size {
						code.get().start_line_string(&JStr::from("case "))
							.add_string(&JStr::from(keys[i].to_string()))
							.add_string(&JStr::from(": goto "));
						// JAVA: MethodGen.getLabelName(null) NPEs on `block.getCId()` (a slot left null by
						// a throwing SwitchInsn.initBlocks)
						let label = method_gen::get_label_name_block_node(cx, target_blocks[i].expect(NPE_LABEL_NAME_BLOCK));
						code.get().add_string(&label).add_char(';' as u16);
					}
					code.get().start_line_string(&JStr::from("default: goto "));
					let def_block = SwitchInsn::get_def_target_block(cx, sw).expect(NPE_LABEL_NAME_BLOCK);
					let label = method_gen::get_label_name_block_node(cx, def_block);
					code.get().add_string(&label).add_char(';' as u16);
				} else {
					let targets: Vec<i32> = SwitchInsn::get_targets(cx, sw).to_vec();
					for i in 0..size {
						code.get().start_line_string(&JStr::from("case "))
							.add_string(&JStr::from(keys[i].to_string()))
							.add_string(&JStr::from(": goto "));
						let label = method_gen::get_label_name_int(targets[i]);
						code.get().add_string(&label).add_char(';' as u16);
					}
					code.get().start_line_string(&JStr::from("default: goto "));
					let label = method_gen::get_label_name_int(SwitchInsn::get_default_case_offset(cx, sw));
					code.get().add_string(&label).add_char(';' as u16);
				}
				code.get().dec_indent();
				code.get().start_line_char('}' as u16);
			}

			InsnType::NEW_INSTANCE => {
				// only fallback - make new instance in constructor invoke
				self.fallback_only_insn(cx, insn)?;
				let res = InsnNode::get_result(cx, insn).expect("NPE: insn.getResult() is null");
				let init_type = RegisterArg::get_init_type(cx, res).expect("NPE: getInitType() is null");
				code.get().add_string(&JStr::from("new ")).add_string(&init_type.to_jstring());
			}

			InsnType::PHI => {
				self.fallback_only_insn(cx, insn)?;
				code.get().add_string(&InsnNode::get_type(cx, insn).to_jstring()).add_char('(' as u16);
				let args: Vec<ArgId> = InsnNode::get_arguments(cx, insn).to_vec();
				for insn_arg in args {
					self.add_arg_i_code_writer_insn_arg(cx, code, insn_arg)?;
					code.get().add_char(' ' as u16);
				}
				code.get().add_char(')' as u16);
			}

			InsnType::MOVE_RESULT => {
				self.fallback_only_insn(cx, insn)?;
				code.get().add_string(&JStr::from("move-result"));
			}

			InsnType::FILL_ARRAY_DATA => {
				self.fallback_only_insn(cx, insn)?;
				let mut sb = JStrBuilder::new();
				sb.append_str("fill-array ");
				sb.append(&InsnNode::to_jstring(cx, insn));
				code.get().add_string(&sb.build());
			}

			InsnType::SWITCH_DATA => {
				self.fallback_only_insn(cx, insn)?;
				code.get().add_string(&InsnNode::to_jstring(cx, insn));
			}

			InsnType::MOVE_MULTI => {
				self.fallback_only_insn(cx, insn)?;
				let len = InsnNode::get_args_count(cx, insn);
				let mut i: i32 = 0;
				while i < len.wrapping_sub(1) {
					let ai = InsnNode::get_arg(cx, insn, i);
					self.add_arg_i_code_writer_insn_arg(cx, code, ai)?;
					code.get().add_string(&JStr::from(" = "));
					let ai1 = InsnNode::get_arg(cx, insn, i + 1);
					self.add_arg_i_code_writer_insn_arg(cx, code, ai1)?;
					code.get().add_string(&JStr::from("; "));
					i += 2;
				}
			}

			InsnType::JAVA_JSR => {
				self.fallback_only_insn(cx, insn)?;
				let label = method_gen::get_label_name_int(JsrNode::get_target(cx, insn));
				code.get().add_string(&JStr::from("jsr -> ")).add_string(&label);
			}

			InsnType::JAVA_RET => {
				self.fallback_only_insn(cx, insn)?;
				code.get().add_string(&JStr::from("ret "));
				let a0 = InsnNode::get_arg(cx, insn, 0);
				self.add_arg_i_code_writer_insn_arg(cx, code, a0)?;
			}

			other => {
				let mut sb = JStrBuilder::new();
				sb.append_str("Unknown instruction: ");
				sb.append(&other.to_jstring());
				return Err(codegen_exception::new_method_node_string(&*cx.root, self.mth, sb.build()));
			}
		}
		Ok(())
	}

	/// In most cases must be combined with new array instructions.
	/// Use one by one array fill (can be replaced with System.arrayCopy)
	///
	/// Java `private void fillArray(ICodeWriter code, FillArrayInsn arrayNode) throws CodegenException`.
	fn fill_array(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, array_node: InsnId) -> JResult<()> {
		let check = {
			let root: &RootNode = &*cx.root;
			root.arenas.methods[self.mth].notification_attr_node.check_comments_level(root, CommentsLevel::INFO)
		};
		if check {
			code.get().add_string(&JStr::from("// fill-array-data instruction"));
		}
		code.get().start_line();
		let arr_arg = InsnNode::get_arg(cx, array_node, 0);
		let array_type = InsnArg::get_type(cx, arr_arg).expect("NPE: arrArg.getType() is null");
		let elem_type: ArgType;
		if array_type.is_type_known() && array_type.is_array() {
			elem_type = array_type.get_array_element().expect("NPE: getArrayElement() is null");
		} else {
			let element_type = FillArrayInsn::get_element_type(cx, array_node); // unknown type
			elem_type = element_type.select_first().expect("NPE: selectFirst() is null");
		}
		let args = FillArrayInsn::get_literal_args(cx, array_node, &elem_type);
		let len = args.len();
		for i in 0..len {
			if i != 0 {
				code.get().add_char(';' as u16);
				code.get().start_line();
			}
			self.add_arg_i_code_writer_insn_arg(cx, code, arr_arg)?;
			let lit = self.lit(cx, args[i]);
			code.get().add_char('[' as u16)
				.add_string(&JStr::from((i as i32).to_string()))
				.add_string(&JStr::from("] = "))
				.add_string(&lit);
		}
		Ok(())
	}

	/// Java `private void oneArgInsn(ICodeWriter code, InsnNode insn, Set<Flags> state, char op) throws CodegenException`.
	fn one_arg_insn(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, insn: InsnId, state: EnumSet<Flags>, op: u16) -> JResult<()> {
		let wrap = state.contains(Flags::BODY_ONLY);
		if wrap {
			code.get().add_char('(' as u16);
		}
		code.get().add_char(op);
		let a0 = InsnNode::get_arg(cx, insn, 0);
		self.add_arg_i_code_writer_insn_arg(cx, code, a0)?;
		if wrap {
			code.get().add_char(')' as u16);
		}
		Ok(())
	}

	/// Java `private void fallbackOnlyInsn(InsnNode insn) throws CodegenException`.
	fn fallback_only_insn(&self, cx: &mut Ctx<'_>, insn: InsnId) -> JResult<()> {
		if !self.fallback {
			let mut sb = JStrBuilder::new();
			sb.append(&InsnNode::get_type(cx, insn).to_jstring());
			sb.append_str(" instruction can be used only in fallback mode");
			let msg = sb.build();
			let e = codegen_exception::new_string(msg.clone());
			NotificationAttrNode::add_error(cx.root, self.mth, msg, e.clone());
			let parent = MethodNode::get_parent_class(&*cx.root, self.mth);
			let top = ClassNode::get_top_parent_class(&*cx.root, parent);
			cx.root.arenas.classes[top].add_a_flag(AFlag::RESTART_CODEGEN);
			return Err(e);
		}
		Ok(())
	}

	/// Java `private void filledNewArray(FilledNewArrayNode insn, ICodeWriter code) throws CodegenException`.
	fn filled_new_array(&self, cx: &mut Ctx<'_>, insn: InsnId, code: &Shared<dyn ICodeWriter>) -> JResult<()> {
		if !cx.body().insns[insn].contains_a_flag(AFlag::DECLARE_VAR) {
			code.get().add_string(&JStr::from("new "));
			let array_type = FilledNewArrayNode::get_array_type(cx, insn);
			self.use_type(cx, code, &array_type);
		}
		code.get().add_char('{' as u16);
		let c = InsnNode::get_args_count(cx, insn);
		let mut wrap: i32 = 0;
		for i in 0..c {
			let ai = InsnNode::get_arg(cx, insn, i);
			self.add_arg_i_code_writer_insn_arg_boolean(cx, code, ai, false)?;
			if i + 1 < c {
				code.get().add_string(&JStr::from(", "));
			}
			wrap += 1;
			if wrap == 1000 {
				code.get().start_line();
				wrap = 0;
			}
		}
		code.get().add_char('}' as u16);
		Ok(())
	}

	/// Java `private void makeConstructor(ConstructorInsn insn, ICodeWriter code) throws CodegenException`.
	fn make_constructor(&self, cx: &mut Ctx<'_>, insn: InsnId, code: &Shared<dyn ICodeWriter>) -> JResult<()> {
		let class_type = ConstructorInsn::get_class_type(cx, insn);
		let cls: Option<ClassId> = cx.root.resolve_class_class_info(class_type);
		if let Some(cls) = cls {
			if ClassNode::is_anonymous(&*cx.root, cls) && !self.fallback {
				self.inline_anonymous_constructor(cx, code, cls, insn)?;
				return Ok(());
			}
		}
		if ConstructorInsn::is_self(cx, insn) {
			jthrow!(JADX_RUNTIME_EXCEPTION, "Constructor 'self' invoke must be removed!");
		}
		let call_mth_info = ConstructorInsn::get_call_mth(cx, insn);
		let call_mth: Option<MethodId> = cx.root.resolve_method(call_mth_info);
		let mut ref_mth: Option<MethodId> = call_mth;
		if let Some(call_mth) = call_mth {
			let replace_attr = cx.root.arenas.methods[call_mth].get::<MethodReplaceAttr>(&a_type::METHOD_REPLACE);
			if let Some(replace_attr) = replace_attr {
				ref_mth = Some(replace_attr.get_ref().get_replace_mth());
			}
		}

		if ConstructorInsn::is_super(cx, insn) {
			attach_annotation_opt(&mut *code.get(), ref_mth.map(CodeNodeRef::Method));
			code.get().add_string(&JStr::from("super"));
		} else if ConstructorInsn::is_this(cx, insn) {
			attach_annotation_opt(&mut *code.get(), ref_mth.map(CodeNodeRef::Method));
			code.get().add_string(&JStr::from("this"));
		} else {
			let force_short_name = self.add_outer_class_instance(cx, insn, code, call_mth)?;
			code.get().add_string(&JStr::from("new "));
			if ref_mth.is_none() || cx.root.arenas.methods[ref_mth.expect("checked")].contains_a_flag(AFlag::DONT_GENERATE) {
				// use class reference if constructor method is missing (default constructor)
				let decl_class = MethodInfo::get_decl_class(&*cx.root, ConstructorInsn::get_call_mth(cx, insn));
				let decl_cls_node = cx.root.resolve_class_class_info(decl_class);
				attach_annotation_opt(&mut *code.get(), decl_cls_node.map(CodeNodeRef::Class));
			} else {
				attach_annotation_opt(&mut *code.get(), ref_mth.map(CodeNodeRef::Method));
			}
			let class_type = ConstructorInsn::get_class_type(cx, insn);
			if force_short_name {
				self.mgen.get_class_gen().add_cls_short_name_forced(&*cx.root, &mut *code.get(), class_type);
			} else {
				self.mgen.get_class_gen().add_cls_name(&*cx.root, &mut *code.get(), class_type);
			}
			let generic_info_attr = cx.body().insns[insn].get::<GenericInfoAttr>(&a_type::GENERIC_INFO);
			if let Some(generic_info_attr) = generic_info_attr {
				code.get().add_char('<' as u16);
				let (explicit, generic_types) = {
					let g = generic_info_attr.get_ref();
					(g.is_explicit(), g.get_generic_types().to_vec())
				};
				if explicit {
					let mut first = true;
					for type_ in generic_types.iter() {
						if !first {
							code.get().add_char(',' as u16);
						} else {
							first = false;
						}
						self.mgen.get_class_gen().use_type(cx.root, &mut *code.get(), type_);
					}
				}
				code.get().add_char('>' as u16);
			}
		}
		self.generate_method_arguments(cx, code, insn, 0, call_mth)
	}

	/// Java `private boolean addOuterClassInstance(ConstructorInsn insn, ICodeWriter code, MethodNode callMth) throws CodegenException`.
	fn add_outer_class_instance(
		&self,
		cx: &mut Ctx<'_>,
		insn: InsnId,
		code: &Shared<dyn ICodeWriter>,
		call_mth: Option<MethodId>,
	) -> JResult<bool> {
		let call_mth = match call_mth {
			Some(m) if cx.root.arenas.methods[m].contains_a_flag(AFlag::SKIP_FIRST_ARG) => m,
			_ => return Ok(false),
		};
		let ctr_cls: ClassId = MethodNode::get_declaring_class(&*cx.root, call_mth);
		if !ClassNode::is_inner(&*cx.root, ctr_cls) || InsnNode::get_args_count(cx, insn) == 0 {
			return Ok(false);
		}
		let inst_arg = InsnNode::get_arg(cx, insn, 0);
		if InsnArg::is_this(cx, inst_arg) {
			return Ok(false);
		}
		// instance arg should be of an outer class type
		let inst_type = InsnArg::get_type(cx, inst_arg).expect("NPE: instArg.getType() is null");
		let outer_cls =
			ClassNode::get_declaring_class(&*cx.root, ctr_cls).expect("NPE: ctrCls.getDeclaringClass() is null");
		if !(inst_type == ClassNode::get_type(&*cx.root, outer_cls)) {
			return Ok(false);
		}
		self.add_arg_dot(cx, code, inst_arg)?;
		// can't use another dot, force short name of class
		Ok(true)
	}

	/// Java `private void inlineAnonymousConstructor(ICodeWriter code, ClassNode cls, ConstructorInsn insn) throws CodegenException`.
	fn inline_anonymous_constructor(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, cls: ClassId, insn: InsnId) -> JResult<()> {
		ClassNode::ensure_processed(&*cx.root, cls);
		if MethodNode::get_parent_class(&*cx.root, self.mth) == cls {
			cx.root.arenas.classes[cls].remove_i_jadx_attr_type(&a_type::ANONYMOUS_CLASS);
			cx.root.arenas.classes[cls].remove_a_flag(AFlag::DONT_GENERATE);
			let parent = MethodNode::get_parent_class(&*cx.root, self.mth);
			let top = ClassNode::get_top_parent_class(&*cx.root, parent);
			cx.root.arenas.classes[top].add_a_flag(AFlag::RESTART_CODEGEN);
			let mut sb = JStrBuilder::new();
			sb.append_str("Anonymous inner class unlimited recursion detected.");
			sb.append_str(" Convert class to inner: ");
			sb.append(&ClassInfo::get_full_name(&*cx.root, ClassNode::get_class_info(&*cx.root, cls)));
			return Err(codegen_exception::new_string(sb.build()));
		}
		let parent: ArgType = cx.root.arenas.classes[cls]
			.get::<AnonymousClassAttr>(&a_type::ANONYMOUS_CLASS)
			.expect("NPE: cls.get(AType.ANONYMOUS_CLASS) is null")
			.get_ref()
			.get_base_type()
			.clone();
		// Not Java: the bodies of `cls` live in the unit of its own outer class
		// (`AnonymousClassAttr.outerCls`, linked by ProcessAnonymous). When the constructor is used
		// from a class of another unit (R8 moved the usage, e.g. an `$$ExternalSyntheticLambda` or a
		// factory inlined into another top-level class), the reads and the class body generation run
		// on that unit, as Java reads the (already processed) anonymous class wherever it is.
		let anon_unit: Option<UnitId> = if cx.root.unit_top_class(cls) != cx.unit.top {
			Some(cx.root.get_class_unit(cls))
		} else {
			None
		};
		// hide empty anonymous constructors
		let methods: Vec<MethodId> = ClassNode::get_methods(&*cx.root, cls).to_vec();
		with_anon_unit(cx, anon_unit, |cx| {
			for ctor in methods {
				if cx.root.arenas.methods[ctor].contains_a_flag(AFlag::ANONYMOUS_CONSTRUCTOR) && {
					let ctor_cx = cx.for_mth(ctor);
					let region = MethodNode::get_region(&ctor_cx, ctor);
					region_utils::is_empty(&ctor_cx, region.map(Container::AbstractRegion))
				} {
					cx.root.arenas.methods[ctor].add_a_flag(AFlag::DONT_GENERATE);
				}
			}
		});
		code.get().attach_definition(CodeNodeRef::Class(cls));
		code.get().add_string(&JStr::from("new "));
		self.use_class_i_code_writer_arg_type(cx, code, &parent);
		let call_mth: Option<MethodId> = {
			let call_mth_info = ConstructorInsn::get_call_mth(cx, insn);
			cx.root.resolve_method(call_mth_info)
		};
		// Not Java: (outer CodeVar, stand-in CodeVar in `anon_unit`) pairs, see `CodeVarState`.
		let mut shared_vars: Vec<(CodeVarId, CodeVarId)> = Vec::new();
		// Not Java: the unit of `callMth` (it can be a constructor of a super class of `cls`, which
		// `resolveMethod` finds when `cls` does not declare the called signature).
		let call_unit: Option<UnitId> = call_mth.and_then(|call_mth| {
			let call_cls = MethodNode::get_parent_class(&*cx.root, call_mth);
			if cx.root.unit_top_class(call_cls) != cx.unit.top {
				Some(cx.root.get_class_unit(call_cls))
			} else {
				None
			}
		});
		if let Some(call_mth) = call_mth {
			// copy var names
			let insn_args_count = InsnNode::get_args_count(cx, insn);
			let mth_args: Vec<ArgId> =
				with_anon_unit(cx, call_unit, |cx| MethodNode::get_arg_regs(cx, call_mth).to_vec());
			let args_count = std::cmp::min(insn_args_count, mth_args.len() as i32);
			// (mthArg, insnArg's CodeVar, its state when `call_unit` is another unit)
			let mut copies: Vec<(ArgId, CodeVarId, Option<CodeVarState>)> = Vec::new();
			for i in 0..args_count {
				let arg = InsnNode::get_arg(cx, insn, i);
				if InsnArg::is_register(cx, arg) {
					let mth_arg = mth_args[i as usize];
					let insn_arg = arg;
					let insn_s_var = RegisterArg::get_s_var(cx, insn_arg).expect("NPE: insnArg.getSVar() is null");
					let code_var = SSAVar::get_code_var(cx, insn_s_var);
					let state = call_unit.map(|_| CodeVarState::read(cx, code_var));
					copies.push((mth_arg, code_var, state));
				}
			}
			with_anon_unit(cx, call_unit, |cx| {
				for (mth_arg, code_var, state) in copies {
					let code_var = match state {
						// a stand-in for the CodeVar of the other unit
						Some(state) => {
							let proxy = CodeVar::new(cx);
							state.write(cx, proxy);
							shared_vars.push((code_var, proxy));
							proxy
						}
						None => code_var,
					};
					// mthArg belongs to the body of callMth (an inlined anonymous class joins the unit of its
					// outer class, RootNode::unit_top_class; else `call_unit`)
					let mut call_cx = cx.for_mth(call_mth);
					let mth_s_var = RegisterArg::get_s_var(&call_cx, mth_arg).expect("NPE: mthArg.getSVar() is null");
					SSAVar::set_code_var(&mut call_cx, mth_s_var, code_var);
				}
			});
			sync_shared_vars(cx, call_unit, &shared_vars, false);
		}
		self.generate_method_arguments(cx, code, insn, 0, call_mth)?;
		code.get().add_char(' ' as u16);

		// the outer NameGen is borrowed for the whole lifetime of the anonymous class generator
		let outer_name_gen = self.mgen.get_name_gen().borrow();
		let mut class_gen = ClassGen::new_class_node_class_gen(cls, self.mgen.get_class_gen().get_parent_gen());
		class_gen.set_outer_name_gen(&outer_name_gen);
		sync_shared_vars(cx, call_unit, &shared_vars, true);
		let r = with_anon_unit(cx, anon_unit, |cx| class_gen.add_class_body_i_code_writer_boolean(cx, code, true));
		sync_shared_vars(cx, call_unit, &shared_vars, false);
		r?;

		let parent_class = MethodNode::get_parent_class(&*cx.root, self.mth);
		if anon_unit.is_some() {
			// Not Java: no unit link, the bodies of `cls` (and of its unit) stay in their unit.
			ClassNode::add_inlined_class_keep_units(cx.root, parent_class, cls);
		} else {
			ClassNode::add_inlined_class(cx.root, parent_class, cls);
		}
		Ok(())
	}

	/// Java `private void makeInvoke(InvokeNode insn, ICodeWriter code) throws CodegenException`.
	fn make_invoke(&self, cx: &mut Ctx<'_>, insn: InsnId, code: &Shared<dyn ICodeWriter>) -> JResult<()> {
		let type_ = InvokeNode::get_invoke_type(cx, insn);
		if type_ == InvokeType::CUSTOM {
			// Java: (InvokeCustomNode) insn
			self.make_invoke_lambda(cx, code, insn)?;
			return Ok(());
		}
		let call_mth: MethodInfoId = InvokeNode::get_call_mth(cx, insn);
		let call_mth_node: Option<MethodId> = cx.root.resolve_method(call_mth);

		if type_ == InvokeType::CUSTOM_RAW {
			// Java: (InvokeCustomRawNode) insn
			self.make_invoke_custom_raw(cx, insn, call_mth_node, code)?;
			return Ok(());
		}
		if InvokeNode::is_polymorphic_call(cx, insn) {
			// add missing cast
			code.get().add_char('(' as u16);
			let ret = MethodInfo::get_return_type(&*cx.root, call_mth);
			self.use_type(cx, code, &ret);
			code.get().add_string(&JStr::from(") "));
		}

		let mut k: i32 = 0;
		match type_ {
			InvokeType::DIRECT | InvokeType::VIRTUAL | InvokeType::INTERFACE | InvokeType::POLYMORPHIC => {
				let arg = InsnNode::get_arg(cx, insn, 0);
				if self.need_invoke_arg(cx, arg) {
					self.add_arg_dot(cx, code, arg)?;
				}
				k += 1;
			}

			InvokeType::SUPER => {
				self.call_super(cx, code, call_mth);
				k += 1; // use 'super' instead 'this' in 0 arg
				code.get().add_char('.' as u16);
			}

			InvokeType::STATIC => {
				let insn_cls =
					ClassNode::get_class_info(&*cx.root, MethodNode::get_parent_class(&*cx.root, self.mth));
				let decl_class = MethodInfo::get_decl_class(&*cx.root, call_mth);
				if !ClassInfo::java_equals(&*cx.root, insn_cls, Some(decl_class)) {
					self.use_class_i_code_writer_class_info(cx, code, decl_class);
					code.get().add_char('.' as u16);
				}
			}

			_ => {}
		}
		if let Some(call_mth_node) = call_mth_node {
			attach_node_annotation(&mut *code.get(), CodeNodeRef::Method(call_mth_node));
		}
		if cx.body().insns[insn].contains_a_flag(AFlag::FORCE_RAW_NAME) {
			// JAVA: code.add(String) with a null name: SimpleCodeWriter appends "null"
			// (StringBuilder.append); AnnotatedCodeWriter appends "null" and then NPEs on
			// `str.length()`. SimpleCodeWriter (kind AnnotatedCodeWriter <=> metadata supported)
			// is the only ICodeWriter.
			match MethodInfo::get_name_nullable(&*cx.root, call_mth) {
				Some(name) => {
					code.get().add_string(name);
				}
				None => {
					let mut w = code.get();
					w.add_string(&JStr::from("null"));
					if w.is_metadata_supported() {
						panic!("NullPointerException: Cannot invoke \"String.length()\" because \"str\" is null");
					}
				}
			};
		} else {
			match call_mth_node {
				Some(call_mth_node) => {
					code.get().add_string(&MethodNode::get_alias(&*cx.root, call_mth_node));
				}
				None => {
					code.get().add_string(&MethodInfo::get_alias(&*cx.root, call_mth));
				}
			}
		}
		self.generate_method_arguments(cx, code, insn, k, call_mth_node)
	}

	/// Java `private void makeInvokeCustomRaw(InvokeCustomRawNode insn, @Nullable MethodNode callMthNode, ICodeWriter code) throws CodegenException`.
	fn make_invoke_custom_raw(
		&self,
		cx: &mut Ctx<'_>,
		insn: InsnId,
		call_mth_node: Option<MethodId>,
		code: &Shared<dyn ICodeWriter>,
	) -> JResult<()> {
		if self.is_fallback() {
			code.get().add_string(&JStr::from("call_site("));
			code.get().inc_indent();
			let values: Vec<JStr> = InvokeCustomRawNode::get_call_site_values(cx, insn)
				.expect("NPE: insn.getCallSiteValues() is null")
				.iter()
				.map(|value| value.to_jstring())
				.collect();
			for value in values.iter() {
				code.get().start_line_string(value);
			}
			code.get().dec_indent();
			code.get().start_line_string(&JStr::from(").invoke"));
			self.generate_method_arguments(cx, code, insn, 0, call_mth_node)?;
		} else {
			let return_type = MethodInfo::get_return_type(&*cx.root, InvokeNode::get_call_mth(cx, insn));
			if !return_type.is_void() {
				code.get().add_char('(' as u16);
				self.use_type(cx, code, &return_type);
				code.get().add_string(&JStr::from(") "));
			}
			let resolve_invoke = InvokeCustomRawNode::get_resolve_invoke(cx, insn);
			self.make_invoke(cx, resolve_invoke, code)?;
			code.get().add_string(&JStr::from(".dynamicInvoker().invoke"));
			self.generate_method_arguments(cx, code, insn, 0, call_mth_node)?;
			code.get().add_string(&JStr::from(" /* invoke-custom */"));
		}
		Ok(())
	}

	// FIXME: add 'this' for equals methods in scope
	/// Java `private boolean needInvokeArg(InsnArg arg)`.
	fn need_invoke_arg(&self, cx: &mut Ctx<'_>, arg: ArgId) -> bool {
		if InsnArg::is_any_this(cx, arg) {
			if InsnArg::is_this(cx, arg) {
				return false;
			}
			let arg_type = InsnArg::get_type(cx, arg).expect("NPE: arg.getType() is null");
			let cls_node: Option<ClassId> = cx.root.resolve_class_arg_type(&arg_type);
			if let Some(cls_node) = cls_node {
				if cx.root.arenas.classes[cls_node].contains_a_flag(AFlag::DONT_GENERATE) {
					return false;
				}
			}
		}
		true
	}

	/// Java `private void makeInvokeLambda(ICodeWriter code, InvokeCustomNode customNode) throws CodegenException`.
	fn make_invoke_lambda(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, custom_node: InsnId) -> JResult<()> {
		if InvokeCustomNode::is_use_ref(cx, custom_node) {
			self.make_ref_lambda(cx, code, custom_node)?;
			return Ok(());
		}
		if self.fallback || !InvokeCustomNode::is_inline_insn(cx, custom_node) {
			self.make_simple_lambda(cx, code, custom_node);
			return Ok(());
		}
		let call_insn = InvokeCustomNode::get_call_insn(cx, custom_node).expect("NPE: customNode.getCallInsn() is null");
		// Java: MethodNode callMth = (MethodNode) customNode.getCallInsn().get(AType.METHOD_DETAILS);
		// (resolved question 17g)
		let md: Option<MethodDetails> = cx.body().insns[call_insn]
			.get::<MethodDetailsAttr>(&a_type::METHOD_DETAILS)
			.map(|a| a.get_ref().0.clone());
		let call_mth: MethodId = match md {
			Some(MethodDetails::Mth(id)) => id,
			Some(MethodDetails::Clsp(_)) => panic!("ClassCastException: ClspMethod cannot be cast to MethodNode"),
			Some(MethodDetails::Simple(_)) => {
				panic!("ClassCastException: SimpleMethodDetails cannot be cast to MethodNode")
			}
			Some(MethodDetails::Mutable(_)) => {
				panic!("ClassCastException: MutableMethodDetails cannot be cast to MethodNode")
			}
			// Java: the null cast succeeds and makeInlinedLambdaMethod NPEs on callMth
			None => panic!("NPE: InsnGen.java:962: callMth is null"),
		};
		self.make_inlined_lambda_method(cx, code, custom_node, call_mth)
	}

	/// Java `private void makeRefLambda(ICodeWriter code, InvokeCustomNode customNode) throws CodegenException`.
	fn make_ref_lambda(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, custom_node: InsnId) -> JResult<()> {
		let call_insn = InvokeCustomNode::get_call_insn(cx, custom_node).expect("NPE: customNode.getCallInsn() is null");
		if is_constructor_insn(cx, call_insn) {
			let call_mth = ConstructorInsn::get_call_mth(cx, call_insn);
			let decl_class = MethodInfo::get_decl_class(&*cx.root, call_mth);
			self.use_class_i_code_writer_class_info(cx, code, decl_class);
			code.get().add_string(&JStr::from("::new"));
			return Ok(());
		}
		// Java: callInsn instanceof InvokeNode (InvokePolymorphicNode extends InvokeNode)
		if matches!(
			cx.body().insns[call_insn].kind,
			InsnNodeKind::InvokeNode(_) | InsnNodeKind::InvokePolymorphicNode(_)
		) {
			let invoke_insn = call_insn;
			let call_mth = InvokeNode::get_call_mth(cx, invoke_insn);
			if InvokeCustomNode::get_handle_type(cx, custom_node) == Some(MethodHandleType::INVOKE_STATIC) {
				let decl_class = MethodInfo::get_decl_class(&*cx.root, call_mth);
				self.use_class_i_code_writer_class_info(cx, code, decl_class);
			} else {
				let a0 = InsnNode::get_arg(cx, custom_node, 0);
				self.add_arg_i_code_writer_insn_arg(cx, code, a0)?;
			}
			code.get().add_string(&JStr::from("::")).add_string(&MethodInfo::get_alias(&*cx.root, call_mth));
		}
		Ok(())
	}

	/// Java `private void makeSimpleLambda(ICodeWriter code, InvokeCustomNode customNode)`.
	fn make_simple_lambda(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, custom_node: InsnId) {
		let result = java_try(|| {
			let call_insn = InvokeCustomNode::get_call_insn(cx, custom_node).expect("NPE: customNode.getCallInsn() is null");
			let impl_mth_info =
				InvokeCustomNode::get_impl_mth_info(cx, custom_node).expect("NPE: customNode.getImplMthInfo() is null");
			let impl_args_count = MethodInfo::get_args_count(&*cx.root, impl_mth_info);
			if impl_args_count == 0 {
				code.get().add_string(&JStr::from("()"));
			} else {
				code.get().add_char('(' as u16);
				let call_args_count = InsnNode::get_args_count(cx, call_insn);
				let start_arg = call_args_count.wrapping_sub(impl_args_count);
				if InvokeCustomNode::get_handle_type(cx, custom_node) != Some(MethodHandleType::INVOKE_STATIC)
					&& InsnNode::get_args_count(cx, custom_node) > 0
					&& InsnArg::is_this(cx, InsnNode::get_arg(cx, custom_node, 0))
				{
					let a0 = InsnNode::get_arg(cx, call_insn, 0);
					cx.body_mut().args[a0].add_a_flag(AFlag::THIS);
				}
				if start_arg >= 0 {
					for i in start_arg..call_args_count {
						if i != start_arg {
							code.get().add_string(&JStr::from(", "));
						}
						let ai = InsnNode::get_arg(cx, call_insn, i);
						self.add_arg_i_code_writer_insn_arg(cx, code, ai)?;
					}
				} else {
					let mut sb = JStrBuilder::new();
					sb.append_str("/* ERROR: ");
					sb.append_str(&start_arg.to_string());
					sb.append_str(" */");
					code.get().add_string(&sb.build());
				}
				code.get().add_char(')' as u16);
			}
			code.get().add_string(&JStr::from(" -> {"));
			if self.fallback {
				code.get().add_string(&JStr::from(" // ")).add_string(&MethodInfo::to_jstring(&*cx.root, impl_mth_info));
			}
			code.get().inc_indent();
			code.get().start_line();
			if !MethodInfo::get_return_type(&*cx.root, impl_mth_info).is_void() {
				code.get().add_string(&JStr::from("return "));
			}
			self.make_insn_insn_node_i_code_writer_flags(cx, call_insn, code, Some(Flags::INLINE))?;
			code.get().add_string(&JStr::from(";"));

			code.get().dec_indent();
			code.get().start_line_char('}' as u16);
			Ok(())
		});
		match result {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let mut sb = JStrBuilder::new();
				sb.append_str("Failed to generate 'invoke-custom' instruction: ");
				match e.get_message() {
					Some(m) => sb.append(m),
					None => sb.append_str("null"),
				};
				throw(jadx_runtime_exception::new_string_throwable(Some(sb.build()), Some(e)));
			}
			Err(e) => throw(e),
		}
	}

	/// Java `private void makeInlinedLambdaMethod(ICodeWriter code, InvokeCustomNode customNode, MethodNode callMth) throws CodegenException`.
	fn make_inlined_lambda_method(
		&self,
		cx: &mut Ctx<'_>,
		code: &Shared<dyn ICodeWriter>,
		custom_node: InsnId,
		call_mth: MethodId,
	) -> JResult<()> {
		let call_mth_gen = MethodGen::new(&*cx.root, self.mgen.get_class_gen(), call_mth);
		let name_gen = call_mth_gen.get_name_gen();
		name_gen.borrow_mut().inherit_used_names(&self.mgen.get_name_gen().borrow());

		let impl_mth_info =
			InvokeCustomNode::get_impl_mth_info(cx, custom_node).expect("NPE: customNode.getImplMthInfo() is null");
		let impl_args: Vec<ArgType> = MethodInfo::get_arguments_types(&*cx.root, impl_mth_info).to_vec();
		// Not Java: the unit of `callMth` when it is not the current one. The lambda body is a method of
		// the class that creates the lambda, but InlineMethods can move the creating insn into another
		// class (Scala 3: a synthetic static accessor that returns the lambda). The lambda body is then
		// read and generated on its own unit, with stand-ins for the CodeVars both share.
		let call_cls = MethodNode::get_parent_class(&*cx.root, call_mth);
		let call_unit: Option<UnitId> = if cx.root.unit_top_class(call_cls) != cx.unit.top {
			Some(cx.root.get_class_unit(call_cls))
		} else {
			None
		};
		let call_args: Vec<ArgId> =
			with_anon_unit(cx, call_unit, |cx| MethodNode::get_arg_regs(cx, call_mth).to_vec());
		if impl_args.is_empty() {
			code.get().add_string(&JStr::from("()"));
		} else {
			let call_args_count = call_args.len() as i32;
			let start_arg = call_args_count.wrapping_sub(impl_args.len() as i32);
			if call_args_count.wrapping_sub(start_arg) > 1 {
				code.get().add_char('(' as u16);
			}
			with_anon_unit(cx, call_unit, |cx| {
				for i in start_arg..call_args_count {
					if i != start_arg {
						code.get().add_string(&JStr::from(", "));
					}
					let arg_code_var: CodeVarId = {
						let call_cx = cx.for_mth(call_mth);
						let s_var = RegisterArg::get_s_var(&call_cx, call_args[i as usize])
							.expect("NPE: callArg.getSVar() is null");
						SSAVar::get_code_var(&call_cx, s_var)
					};
					self.def_var(cx, code, arg_code_var);
				}
			});
			if call_args_count.wrapping_sub(start_arg) > 1 {
				code.get().add_char(')' as u16);
			}
		}
		// Not Java: (outer CodeVar, stand-in CodeVar in `call_unit`) pairs, see `CodeVarState`.
		let mut shared_vars: Vec<(CodeVarId, CodeVarId)> = Vec::new();
		// force set external arg names into call method args
		let ext_args_count = InsnNode::get_args_count(cx, custom_node);
		let start_arg: i32 =
			if InvokeCustomNode::get_handle_type(cx, custom_node) == Some(MethodHandleType::INVOKE_STATIC) { 0 } else { 1 }; // skip 'this' arg
		let mut call_arg: usize = 0;
		for i in start_arg..ext_args_count {
			let arg = InsnNode::get_arg(cx, custom_node, i);
			if InsnArg::is_register(cx, arg) {
				let ext_arg = arg;
				let call_reg_arg = call_args[call_arg];
				call_arg += 1;
				let ext_s_var = RegisterArg::get_s_var(cx, ext_arg).expect("NPE: extArg.getSVar() is null");
				let code_var = SSAVar::get_code_var(cx, ext_s_var);
				let known_proxy = shared_vars.iter().find(|&&(outer, _)| outer == code_var).map(|&(_, proxy)| proxy);
				let state =
					if call_unit.is_some() && known_proxy.is_none() { Some(CodeVarState::read(cx, code_var)) } else { None };
				let call_code_var = with_anon_unit(cx, call_unit, |cx| {
					let call_code_var = match state {
						Some(state) => {
							let proxy = CodeVar::new(cx);
							state.write(cx, proxy);
							proxy
						}
						None => known_proxy.unwrap_or(code_var),
					};
					let mut call_cx = cx.for_mth(call_mth);
					let call_s_var =
						RegisterArg::get_s_var(&call_cx, call_reg_arg).expect("NPE: callRegArg.getSVar() is null");
					SSAVar::set_code_var(&mut call_cx, call_s_var, call_code_var);
					call_code_var
				});
				if call_unit.is_some() && known_proxy.is_none() {
					shared_vars.push((code_var, call_code_var));
				}
			} else {
				let simple_name = cx.body().args[arg].kind.simple_name();
				jthrow!(JADX_RUNTIME_EXCEPTION, "Unexpected argument type in lambda call: {}", simple_name);
			}
		}
		// `SSAVar.setCodeVar` can change the shared CodeVar
		sync_shared_vars(cx, call_unit, &shared_vars, false);
		code.get().add_string(&JStr::from(" -> {"));
		code.get().inc_indent();
		let r = with_anon_unit(cx, call_unit, |cx| call_mth_gen.add_instructions(&mut cx.for_mth(call_mth), code));
		sync_shared_vars(cx, call_unit, &shared_vars, false);
		r?;

		code.get().dec_indent();
		code.get().start_line_char('}' as u16);
		Ok(())
	}

	/// Java `private void callSuper(ICodeWriter code, MethodInfo callMth)`.
	fn call_super(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, call_mth: MethodInfoId) {
		let super_call_cls: Option<ClassInfoId> = self.get_class_for_super_call(cx, call_mth);
		let super_call_cls = match super_call_cls {
			None => {
				// unknown class, add comment to keep that info
				let decl = MethodInfo::get_decl_class(&*cx.root, call_mth);
				code.get().add_string(&JStr::from("super/*"))
					.add_string(&ClassInfo::get_full_name(&*cx.root, decl))
					.add_string(&JStr::from("*/"));
				return;
			}
			Some(c) => c,
		};
		let cur_class = ClassNode::get_class_info(&*cx.root, MethodNode::get_parent_class(&*cx.root, self.mth));
		if ClassInfo::java_equals(&*cx.root, super_call_cls, Some(cur_class)) {
			code.get().add_string(&JStr::from("super"));
			return;
		}
		// use custom class
		self.use_class_i_code_writer_class_info(cx, code, super_call_cls);
		code.get().add_string(&JStr::from(".super"));
	}

	/// Search call class in super types of this
	/// and all parent classes (needed for inlined synthetic calls)
	///
	/// Java `@Nullable private ClassInfo getClassForSuperCall(MethodInfo callMth)`.
	fn get_class_for_super_call(&self, cx: &Ctx<'_>, call_mth: MethodInfoId) -> Option<ClassInfoId> {
		let root: &RootNode = &*cx.root;
		let decl_cls_type = ClassInfo::get_type(root, MethodInfo::get_decl_class(root, call_mth));
		let mut parent_node: ClassId = MethodNode::get_parent_class(root, self.mth);
		loop {
			let parent_cls = ClassNode::get_class_info(root, parent_node);
			if arg_type::is_instance_of(root, &ClassInfo::get_type(root, parent_cls), &decl_cls_type) {
				return Some(parent_cls);
			}
			let next_parent = ClassNode::get_parent_class(root, parent_node);
			if next_parent == parent_node {
				// no parent, class not found
				return None;
			}
			parent_node = next_parent;
		}
	}

	/// Java `void generateMethodArguments(ICodeWriter code, BaseInvokeNode insn, int startArgNum, @Nullable MethodNode mthNode) throws CodegenException`.
	pub(crate) fn generate_method_arguments(
		&self,
		cx: &mut Ctx<'_>,
		code: &Shared<dyn ICodeWriter>,
		insn: InsnId,
		start_arg_num: i32,
		mth_node: Option<MethodId>,
	) -> JResult<()> {
		let mut k = start_arg_num;
		if let Some(m) = mth_node {
			if cx.root.arenas.methods[m].contains_a_flag(AFlag::SKIP_FIRST_ARG) {
				k += 1;
			}
		}
		let args_count = InsnNode::get_args_count(cx, insn);
		code.get().add_char('(' as u16);
		let skip_attr = match mth_node {
			None => None,
			Some(m) => cx.root.arenas.methods[m].get::<SkipMethodArgsAttr>(&a_type::SKIP_MTH_ARGS),
		};
		let mut first_arg = true;
		if k < args_count {
			for i in k..args_count {
				let arg = InsnNode::get_arg(cx, insn, i);
				if cx.body().args[arg].contains_a_flag(AFlag::SKIP_ARG)
					|| skip_attr.as_ref().map_or(false, |s| s.get_ref().is_skip_int(i.wrapping_sub(start_arg_num)))
				{
					continue;
				}
				if first_arg {
					first_arg = false;
				} else {
					code.get().add_string(&JStr::from(", "));
				}
				if i == args_count - 1 && self.process_var_arg(cx, code, insn, arg)? {
					continue;
				}
				self.add_arg_i_code_writer_insn_arg_boolean(cx, code, arg, false)?;
			}
		}
		code.get().add_char(')' as u16);
		Ok(())
	}

	/// Expand varArgs from filled array.
	///
	/// Java `private boolean processVarArg(ICodeWriter code, BaseInvokeNode invokeInsn, InsnArg lastArg) throws CodegenException`.
	fn process_var_arg(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, invoke_insn: InsnId, last_arg: ArgId) -> JResult<bool> {
		if !cx.body().insns[invoke_insn].contains_a_flag(AFlag::VARARG_CALL) {
			return Ok(false);
		}
		if !InsnArg::get_type(cx, last_arg).expect("NPE: lastArg.getType() is null").is_array()
			|| !InsnArg::is_insn_wrap(cx, last_arg)
		{
			return Ok(false);
		}
		let insn = InsnWrapArg::get_wrap_insn(cx, last_arg);
		if InsnNode::get_type(cx, insn) != InsnType::FILLED_NEW_ARRAY {
			return Ok(false);
		}
		let count = InsnNode::get_args_count(cx, insn);
		for i in 0..count {
			let elem_arg = InsnNode::get_arg(cx, insn, i);
			self.add_arg_i_code_writer_insn_arg_boolean(cx, code, elem_arg, false)?;
			if i < count - 1 {
				code.get().add_string(&JStr::from(", "));
			}
		}
		Ok(true)
	}

	/// Java `private void makeTernary(TernaryInsn insn, ICodeWriter code, Set<Flags> state) throws CodegenException`.
	fn make_ternary(&self, cx: &mut Ctx<'_>, insn: InsnId, code: &Shared<dyn ICodeWriter>, state: EnumSet<Flags>) -> JResult<()> {
		let wrap = state.contains(Flags::BODY_ONLY);
		if wrap {
			code.get().add_char('(' as u16);
		}
		let first = InsnNode::get_arg(cx, insn, 0);
		let second = InsnNode::get_arg(cx, insn, 1);
		let cond_gen = ConditionGen::new(self);
		if InsnArg::is_true(cx, first) && InsnArg::is_false(cx, second) {
			let cond = TernaryInsn::get_condition(cx, insn);
			ConditionGen::add_i_code_writer_if_condition(&cond_gen, cx, code, cond)?;
		} else {
			let cond = TernaryInsn::get_condition(cx, insn);
			ConditionGen::wrap_i_code_writer_if_condition(&cond_gen, cx, code, cond)?;
			code.get().add_string(&JStr::from(" ? "));
			self.add_arg_i_code_writer_insn_arg_boolean(cx, code, first, false)?;
			code.get().add_string(&JStr::from(" : "));
			self.add_arg_i_code_writer_insn_arg_boolean(cx, code, second, false)?;
		}
		if wrap {
			code.get().add_char(')' as u16);
		}
		Ok(())
	}

	/// Java `private void makeArith(ArithNode insn, ICodeWriter code, Set<Flags> state) throws CodegenException`.
	fn make_arith(&self, cx: &mut Ctx<'_>, insn: InsnId, code: &Shared<dyn ICodeWriter>, state: EnumSet<Flags>) -> JResult<()> {
		if cx.body().insns[insn].contains_a_flag(AFlag::ARITH_ONEARG) {
			self.make_arith_one_arg(cx, insn, code)?;
			return Ok(());
		}
		// wrap insn in brackets for save correct operation order
		let wrap = state.contains(Flags::BODY_ONLY) && !cx.body().insns[insn].contains_a_flag(AFlag::DONT_WRAP);
		if wrap {
			code.get().add_char('(' as u16);
		}
		let a0 = InsnNode::get_arg(cx, insn, 0);
		self.add_arg_i_code_writer_insn_arg(cx, code, a0)?;
		code.get().add_char(' ' as u16);
		code.get().add_string(&ArithNode::get_op(cx, insn).get_symbol());
		code.get().add_char(' ' as u16);
		let a1 = InsnNode::get_arg(cx, insn, 1);
		self.add_arg_i_code_writer_insn_arg(cx, code, a1)?;
		if wrap {
			code.get().add_char(')' as u16);
		}
		Ok(())
	}

	/// Java `private void makeArithOneArg(ArithNode insn, ICodeWriter code) throws CodegenException`.
	fn make_arith_one_arg(&self, cx: &mut Ctx<'_>, insn: InsnId, code: &Shared<dyn ICodeWriter>) -> JResult<()> {
		let op: ArithOp = ArithNode::get_op(cx, insn);
		let res_arg = InsnNode::get_arg(cx, insn, 0);
		let arg = InsnNode::get_arg(cx, insn, 1);

		// "++" or "--"
		if InsnArg::is_literal(cx, arg) && (op == ArithOp::ADD || op == ArithOp::SUB) {
			let lit = arg; // Java: (LiteralArg) arg
			if LiteralArg::get_literal(cx, lit) == 1 && LiteralArg::is_integer(cx, lit) {
				self.add_arg_i_code_writer_insn_arg_boolean(cx, code, res_arg, false)?;
				let op_symbol = op.get_symbol();
				code.get().add_string(&op_symbol).add_string(&op_symbol);
				return Ok(());
			}
		}

		// +=, -=, ...
		self.add_arg_i_code_writer_insn_arg_boolean(cx, code, res_arg, false)?;
		code.get().add_char(' ' as u16).add_string(&op.get_symbol()).add_string(&JStr::from("= "));
		self.add_arg_i_code_writer_insn_arg_boolean(cx, code, arg, false)?;
		Ok(())
	}
}

/// Java `public static void makeStaticFieldAccess(ICodeWriter code, FieldInfo field, ClassGen clsGen)`.
/// Touches only root data, so it takes `root` (its other caller, `AnnotationGen`, has only `root`).
pub fn make_static_field_access_i_code_writer_field_info_class_gen(
	root: &mut RootNode,
	code: &mut dyn ICodeWriter,
	field: FieldInfoId,
	cls_gen: &ClassGen,
) {
	// Java: clsGen.getClassNode().root().resolveField(field) -- the same RootNode
	let _cls = cls_gen.get_class_node();
	let field_node: Option<FieldId> = root.resolve_field(field);
	make_static_field_access_i_code_writer_field_info_field_node_class_gen(root, code, field, field_node, cls_gen);
}

/// Java `private static void makeStaticFieldAccess(ICodeWriter code, FieldInfo field, @Nullable FieldNode fieldNode, ClassGen clsGen)`.
fn make_static_field_access_i_code_writer_field_info_field_node_class_gen(
	root: &mut RootNode,
	code: &mut dyn ICodeWriter,
	field: FieldInfoId,
	field_node: Option<FieldId>,
	cls_gen: &ClassGen,
) {
	let decl_class: ClassInfoId = FieldInfo::get_decl_class(&*root, field);
	// TODO
	let field_from_this_class =
		ClassInfo::java_equals(&*root, ClassNode::get_class_info(&*root, cls_gen.get_class_node()), Some(decl_class));
	if !field_from_this_class || !cls_gen.is_body_gen_started() {
		// Android specific resources class handler (static, root data only)
		if !handle_app_res_field(&*root, code, cls_gen, decl_class) {
			cls_gen.use_class_i_code_writer_class_info(&*root, code, decl_class);
		}
		code.add_char('.' as u16);
	}
	if let Some(field_node) = field_node {
		attach_node_annotation(code, CodeNodeRef::Field(field_node));
	}
	match field_node {
		None => {
			code.add_string(&FieldInfo::get_alias(&*root, field));
		}
		Some(field_node) => {
			code.add_string(&FieldNode::get_alias(&*root, field_node));
		}
	}
}

/// Not Java: runs `f` on the unit of an inlined anonymous class or lambda method when it is not the
/// current unit (see `InsnGen::inline_anonymous_constructor`, `make_inlined_lambda_method`), else
/// on `cx`.
fn with_anon_unit<R>(cx: &mut Ctx<'_>, anon_unit: Option<UnitId>, f: impl FnOnce(&mut Ctx<'_>) -> R) -> R {
	match anon_unit {
		None => f(cx),
		Some(unit) => cx.with_unit(unit, f),
	}
}

/// Not Java: the mutable state of a `CodeVar`. Java shares one `CodeVar` object between the
/// constructor call arg and the anonymous constructor arg (`mthArg.getSVar().setCodeVar(..)`); when
/// the anonymous class lives in another unit, a stand-in `CodeVar` in that unit carries this state
/// and both are kept in sync around each step that can change it. Its `ssaVars` stay per unit.
struct CodeVarState {
	name: Option<JStr>,
	type_: Option<ArgType>,
	is_final: bool,
	is_this: bool,
	is_declared: bool,
	cached_var_node: Option<var_node::VarNodeRef>,
}

impl CodeVarState {
	fn read(cx: &Ctx<'_>, var: CodeVarId) -> CodeVarState {
		CodeVarState {
			name: CodeVar::get_name(cx, var),
			type_: CodeVar::get_type(cx, var),
			is_final: CodeVar::is_final(cx, var),
			is_this: CodeVar::is_this(cx, var),
			is_declared: CodeVar::is_declared(cx, var),
			cached_var_node: CodeVar::get_cached_var_node(cx, var),
		}
	}

	fn write(self, cx: &mut Ctx<'_>, var: CodeVarId) {
		CodeVar::set_name(cx, var, self.name);
		CodeVar::set_type(cx, var, self.type_);
		CodeVar::set_final(cx, var, self.is_final);
		CodeVar::set_this(cx, var, self.is_this);
		CodeVar::set_declared(cx, var, self.is_declared);
		CodeVar::set_cached_var_node(cx, var, self.cached_var_node);
	}
}

/// Not Java: copies the state of each (outer, stand-in) pair: to the stand-ins in `anon_unit`
/// (`to_anon`) or back to the outer `CodeVar`s of the current unit.
fn sync_shared_vars(cx: &mut Ctx<'_>, anon_unit: Option<UnitId>, shared_vars: &[(CodeVarId, CodeVarId)], to_anon: bool) {
	let Some(unit) = anon_unit else {
		return;
	};
	if shared_vars.is_empty() {
		return;
	}
	if to_anon {
		let states: Vec<CodeVarState> = shared_vars.iter().map(|&(outer, _)| CodeVarState::read(cx, outer)).collect();
		cx.with_unit(unit, |cx| {
			for (state, &(_, proxy)) in states.into_iter().zip(shared_vars) {
				state.write(cx, proxy);
			}
		});
	} else {
		let states: Vec<CodeVarState> =
			cx.with_unit(unit, |cx| shared_vars.iter().map(|&(_, proxy)| CodeVarState::read(cx, proxy)).collect());
		for (state, &(outer, _)) in states.into_iter().zip(shared_vars) {
			state.write(cx, outer);
		}
	}
}
