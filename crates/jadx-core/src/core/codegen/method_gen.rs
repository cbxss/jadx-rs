// Ported from jadx-core/src/main/java/jadx/core/codegen/MethodGen.java

//! Java `public class MethodGen` — value type (`TYPES.tsv`).
//!
//! Fields per `OWNERSHIP.tsv`: `mth` is `MethodId`; `classGen` is a borrowed `&ClassGen`; `nameGen`
//! is an owned `NameGen`, in a `RefCell` because Java mutates it through every generator holding
//! this `MethodGen` (`InsnGen`/`RegionGen` keep `&MethodGen`). `annotationGen` is
//! `classGen.getAnnotationGen()`, which `ClassGen` builds on each call (`AnnotationGen<'_>`).
//!
//! `getFallbackMethodGen` builds a `ClassGen` that only the returned `MethodGen` refers to
//! (`ClassGenRef::Owned`; needs an `overrides.tsv` row, see guide gaps).
//!
//! The public entry points (`addDefinition`, `addInstructions`, `addRegionInsns`,
//! `dumpInstructions`, `addFallbackMethodCode`) take the writer handle `&Shared<dyn ICodeWriter>`,
//! like `RegionGen`, `InsnGen` and `addFallbackInsns`: these re-enter each other (inlined lambdas
//! and anonymous classes write through the same handle), so the handle is locked only for each
//! individual write, never across a call into another generator. Private helpers that never
//! re-enter (`addOverrideAnnotation`, `addMethodArguments`, `addCatchComment`) take
//! `&mut dyn ICodeWriter` from a short lock.
//!
//! Body reads go through `cx.body()`: callers run codegen of a method with `cx.mth == Some(mth)`.

use std::cell::RefCell;
use std::ops::Deref;

use jadx_input_api::api::plugins::input::data::access_flags;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::EncodedValue;
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;
use jadx_input_api::api::plugins::input::data::attributes::types::annotation_method_params_attr::AnnotationMethodParamsAttr;

use crate::api::args::integer_format::IntegerFormat;
use crate::api::comments_level::CommentsLevel;
use crate::api::decompilation_mode::DecompilationMode;
use crate::api::i_code_writer::ICodeWriter;
use crate::api::metadata::annotations::insn_code_offset::InsnCodeOffset;
use crate::api::metadata::annotations::var_node;
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::codegen::annotation_gen::AnnotationGen;
use crate::core::codegen::class_gen::ClassGen;
use crate::core::codegen::insn_gen::{Flags, InsnGen};
use crate::core::codegen::name_gen::NameGen;
use crate::core::codegen::region_gen::RegionGen;
use crate::core::codegen::simple_mode_helper::SimpleModeHelper;
use crate::core::codegen::utils::code_gen_utils;
use crate::core::consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::attributes::nodes::decompile_mode_override_attr::DecompileModeOverrideAttr;
use crate::core::dex::attributes::nodes::jadx_error::JadxError;
use crate::core::dex::attributes::nodes::jump_info::JumpInfo;
use crate::core::dex::attributes::nodes::method_override_attr::MethodOverrideAttr;
use crate::core::dex::attributes::nodes::method_replace_attr::MethodReplaceAttr;
use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
use crate::core::dex::attributes::nodes::skip_method_args_attr::SkipMethodArgsAttr;
use crate::core::dex::info::access_info::AccessInfo;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::code_var::{self, CodeVar};
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::const_string_node::ConstStringNode;
use crate::core::dex::instructions::if_node::IfNode;
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_container::Container;
use crate::core::dex::nodes::i_method_details::{self, MethodDetails};
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::trycatch::catch_attr::CatchAttr;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::visitors::depth_traversal;
use crate::core::jadx;
use crate::core::utils::exceptions::jadx_overflow_exception;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{BlockId, InsnId, MethodId, Shared};
use crate::java::exceptions::{java_try, throw, JResult, BOOTSTRAP_METHOD_ERROR, EXCEPTION, STACK_OVERFLOW_ERROR};
use crate::java::fmt::int_to_hex_string;
use crate::java::util::JavaEnum;
use crate::java::{value_of_nullable, JList, JStr, JStrBuilder};

use self::FallbackOption::{BLOCK_DUMP, COMMENTED_DUMP, FALLBACK_MODE};

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(MethodGen.class); -> `tracing`.

/// The `classGen` field: borrowed from the caller (`new MethodGen(classGen, mth)`), or owned when
/// `getFallbackMethodGen` created the `ClassGen` for this `MethodGen` alone.
enum ClassGenRef<'a> {
	Borrowed(&'a ClassGen<'a>),
	Owned(Box<ClassGen<'a>>),
}

impl<'a> Deref for ClassGenRef<'a> {
	type Target = ClassGen<'a>;

	fn deref(&self) -> &ClassGen<'a> {
		match self {
			ClassGenRef::Borrowed(c) => c,
			ClassGenRef::Owned(c) => c,
		}
	}
}

/// Java `public class MethodGen`.
pub struct MethodGen<'a> {
	mth: MethodId,
	class_gen: ClassGenRef<'a>,
	// JAVA: `private final AnnotationGen annotationGen = classGen.getAnnotationGen();` — see
	// `annotation_gen()`.
	name_gen: RefCell<NameGen<'a>>,
}

impl<'a> MethodGen<'a> {
	/// Java `public MethodGen(ClassGen classGen, MethodNode mth)`.
	pub fn new(root: &RootNode, class_gen: &'a ClassGen<'a>, mth: MethodId) -> MethodGen<'a> {
		Self::from_class_gen_ref(root, ClassGenRef::Borrowed(class_gen), mth)
	}

	fn from_class_gen_ref(root: &RootNode, class_gen: ClassGenRef<'a>, mth: MethodId) -> MethodGen<'a> {
		// JAVA: this.annotationGen = classGen.getAnnotationGen(); (see `annotation_gen`)
		let name_gen = RefCell::new(NameGen::new(root, mth, &class_gen));
		MethodGen { mth, class_gen, name_gen }
	}

	/// Java `this.annotationGen` (`classGen.getAnnotationGen()`, built by `ClassGen` per call).
	fn annotation_gen(&self) -> AnnotationGen<'_> {
		self.class_gen.get_annotation_gen()
	}

	/// Java `public ClassGen getClassGen()`.
	pub fn get_class_gen(&self) -> &ClassGen<'a> {
		&self.class_gen
	}

	/// Java `public NameGen getNameGen()`. Callers borrow it for one call
	/// (`borrow_mut()` for `assignArg`/`assignNamedArg`/`getLoopLabel`).
	pub fn get_name_gen(&self) -> &RefCell<NameGen<'a>> {
		&self.name_gen
	}

	/// Java `public MethodNode getMethodNode()`.
	pub fn get_method_node(&self) -> MethodId {
		self.mth
	}

	/// Java `public boolean addDefinition(ICodeWriter code)`.
	pub fn add_definition(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>) -> bool {
		// nothing called here re-enters the writer handle, so it stays locked for the whole definition
		let mut code_guard = code.get();
		let code: &mut dyn ICodeWriter = &mut *code_guard;
		let mth = self.mth;
		if MethodInfo::is_class_init(cx.root, MethodNode::get_method_info(cx.root, mth)) {
			code.start_line();
			code.attach_definition(CodeNodeRef::Method(mth));
			code.add_string(&JStr::from("static"));
			return true;
		}
		if cx.root.arenas.methods[mth].contains_a_flag(AFlag::ANONYMOUS_CONSTRUCTOR) {
			// don't add method name and arguments
			code.start_line();
			code.attach_definition(CodeNodeRef::Method(mth));
			return false;
		}
		if consts::DEBUG_USAGE {
			// JAVA: ClassGen.addMthUsageInfo(code, mth);
			unreachable!("DEBUG-only (DEBUG_USAGE = false): MethodGen.java:95");
		}
		self.add_override_annotation(&*cx.root, code, mth);
		self.annotation_gen().add_for_method(cx.root, code, mth);

		let cls_acc_flags: AccessInfo =
			ClassNode::get_access_flags(cx.root, MethodNode::get_parent_class(cx.root, mth));
		let mut ai: AccessInfo = MethodNode::get_access_flags(cx.root, mth);
		// don't add 'abstract' and 'public' to methods in interface
		if cls_acc_flags.is_interface() {
			ai = ai.remove(access_flags::ABSTRACT);
			ai = ai.remove(access_flags::PUBLIC);
		}
		// don't add 'public' for annotations
		if cls_acc_flags.is_annotation() {
			ai = ai.remove(access_flags::PUBLIC);
		}
		{
			let root: &RootNode = &*cx.root;
			let node: &NotificationAttrNode = &root.arenas.methods[mth].notification_attr_node;
			if MethodInfo::has_alias(root, MethodNode::get_method_info(root, mth)) && !ai.is_constructor() {
				let name = MethodNode::get_name(root, mth);
				code_gen_utils::add_renamed_comment(root, code, node, &name);
			}
			if root.arenas.methods[mth].contains_a_flag(AFlag::INCONSISTENT_CODE)
				&& node.check_comments_level(root, CommentsLevel::ERROR)
			{
				code.start_line_string(&JStr::from("/*"));
				code.inc_indent();
				code.start_line_string(&JStr::from("Code decompiled incorrectly, please refer to instructions dump."));
				if !root.get_args().is_show_inconsistent_code() {
					let metadata_supported = code.is_metadata_supported();
					if metadata_supported {
						code.start_line_string(&JStr::from(
							"To view partially-correct code enable 'Show inconsistent code' option in preferences",
						));
					} else {
						code.start_line_string(&JStr::from("To view partially-correct add '--show-bad-code' argument"));
					}
				}
				code.dec_indent();
				code.start_line_string(&JStr::from("*/"));
			}

			let source_line = root.arenas.methods[mth].get_source_line();
			code.start_line_with_num(source_line);
			let acc_str = ai.make_string(node.check_comments_level(root, CommentsLevel::INFO));
			code.add_string(&acc_str);
			if cls_acc_flags.is_interface()
				&& !MethodNode::is_no_code(root, mth)
				&& !MethodNode::get_access_flags(root, mth).is_static()
			{
				// add 'default' for method with code in interface
				code.add_string(&JStr::from("default "));
			}
		}

		// JAVA: mth.getTypeParameters() list passed by reference; addGenericTypeParameters only reads it.
		let type_parameters: Vec<ArgType> = MethodNode::get_type_parameters(cx.root, mth).to_vec();
		if self.class_gen.add_generic_type_parameters(cx.root, code, &type_parameters, false) {
			code.add_char(' ' as u16);
		}
		if ai.is_constructor() {
			code.attach_definition(CodeNodeRef::Method(mth));
			let short_name = ClassNode::get_short_name(cx.root, self.class_gen.get_class_node());
			code.add_string(&short_name); // constructor
		} else {
			let return_type: ArgType = MethodNode::get_return_type(cx.root, mth);
			self.class_gen.use_type(cx.root, code, &return_type);
			code.add_char(' ' as u16);
			let def_mth: MethodId = self.get_method_for_definition(&*cx.root);
			code.attach_definition(CodeNodeRef::Method(def_mth));
			let alias = MethodNode::get_alias(cx.root, def_mth);
			code.add_string(&alias);
		}
		code.add_char('(' as u16);
		self.add_method_arguments(cx, code);
		code.add_char(')' as u16);

		self.annotation_gen().add_throws(cx.root, mth, code);

		// add default value for annotation class
		if ClassNode::get_access_flags(cx.root, MethodNode::get_parent_class(cx.root, mth)).is_annotation() {
			let def: Option<EncodedValue> = self.annotation_gen().get_annotation_default_value(&*cx.root, mth);
			if let Some(def) = def {
				code.add_string(&JStr::from(" default "));
				// JAVA: annotationGen.encodeValue(mth.root(), code, def) — mth.root() is this root.
				self.annotation_gen().encode_value(cx.root, code, &def);
			}
		}
		true
	}

	/// Java `private MethodNode getMethodForDefinition()`.
	fn get_method_for_definition(&self, root: &RootNode) -> MethodId {
		let replace_attr = root.arenas.methods[self.mth].get::<MethodReplaceAttr>(&a_type::METHOD_REPLACE);
		if let Some(replace_attr) = replace_attr {
			return replace_attr.get().get_replace_mth();
		}
		self.mth
	}

	/// Java `private void addOverrideAnnotation(ICodeWriter code, MethodNode mth)`.
	fn add_override_annotation(&self, root: &RootNode, code: &mut dyn ICodeWriter, mth: MethodId) {
		let override_attr = root.arenas.methods[mth].get::<MethodOverrideAttr>(&a_type::METHOD_OVERRIDE);
		let override_attr = match override_attr {
			None => return,
			Some(a) => a,
		};
		// JAVA: baseMethods.contains(mth) — HashSet lookup by MethodNode.equals: same class
		// (MethodNode) and `mthInfo.equals(other.mthInfo)`; MethodInfo is interned, so ID equality.
		let mth_info = MethodNode::get_method_info(root, mth);
		let contains = override_attr.get().get_base_methods().iter().any(|md| match md.details() {
			MethodDetails::Mth(m) => MethodNode::get_method_info(root, *m) == mth_info,
			_ => false,
		});
		if !contains {
			code.start_line_string(&JStr::from("@Override"));
			if root.arenas.methods[mth].notification_attr_node.check_comments_level(root, CommentsLevel::INFO) {
				code.add_string(&JStr::from(" // "));
				let s = {
					let attr = override_attr.get();
					utils::list_to_string_iterable_string_function(attr.get_override_list(), &JStr::from(", "), |md| {
						ClassInfo::get_alias_full_name(
							root,
							MethodInfo::get_decl_class(root, i_method_details::get_method_info(root, md)),
						)
					})
				};
				code.add_string(&s);
			}
		}
		if consts::DEBUG {
			// JAVA: code.startLine("// related by override: ");
			// JAVA: code.add(Utils.listToString(overrideAttr.getRelatedMthNodes(), ", ", m -> m.getParentClass().getFullName()));
			unreachable!("DEBUG-only (DEBUG = false): MethodGen.java:188");
		}
	}

	/// Java `private void addMethodArguments(ICodeWriter code)`.
	fn add_method_arguments(&self, cx: &mut Ctx<'_>, code: &mut dyn ICodeWriter) {
		let mth = self.mth;
		// JAVA: for-each over mth.getArgRegs(); the loop body never changes the argument list.
		let args: Vec<_> = MethodNode::get_arg_regs(cx, mth).to_vec();
		let params_annotation = cx.root.arenas.methods[mth]
			.get::<AnnotationMethodParamsAttr>(&jadx_attr_type::ANNOTATION_MTH_PARAMETERS);
		let mut arg_num: i32 = -1;
		let last_arg_num: i32 = (args.len() as i32).wrapping_sub(1);
		let mut first = true;
		for mth_arg in args {
			arg_num = arg_num.wrapping_add(1);
			if SkipMethodArgsAttr::is_skip_method_node_int(cx.root, Some(mth), arg_num) {
				continue;
			}
			if first {
				first = false;
			} else {
				code.add_string(&JStr::from(", "));
			}
			let ssa_var = RegisterArg::get_s_var(cx, mth_arg);
			let var = match ssa_var {
				None => {
					// abstract or interface methods
					code_var::from_mth_arg(cx, mth_arg, self.class_gen.is_fallback_mode())
				}
				Some(ssa_var) => SSAVar::get_code_var(cx, ssa_var),
			};

			// add argument annotation
			if let Some(params_annotation) = &params_annotation {
				self.annotation_gen().add_for_parameter(cx.root, code, params_annotation, arg_num);
			}
			if CodeVar::is_final(cx, var) {
				code.add_string(&JStr::from("final "));
			}
			let arg_type: ArgType;
			let var_type: Option<ArgType> = CodeVar::get_type(cx, var);
			match var_type {
				Some(var_type) if !var_type.same(&arg_type::UNKNOWN) => {
					arg_type = var_type;
				}
				_ => {
					// occur on decompilation errors
					arg_type = RegisterArg::get_init_type(cx, mth_arg).expect("NPE: RegisterArg.getInitType() is null");
				}
			}
			if arg_num == last_arg_num && MethodNode::get_access_flags(cx.root, mth).is_var_args() {
				// change last array argument to varargs
				if arg_type.is_array() {
					let el_type: ArgType = arg_type.get_array_element().expect("NPE: ArgType.getArrayElement() is null");
					self.class_gen.use_type(cx.root, code, &el_type);
					code.add_string(&JStr::from("..."));
				} else {
					let mut msg = JStr::from("Last argument in varargs method is not array: ");
					msg = msg.concat(&CodeVar::to_jstring(cx, var));
					cx.root.arenas.methods[mth].notification_attr_node.add_warn_comment_string(msg);
					self.class_gen.use_type(cx.root, code, &arg_type);
				}
			} else {
				self.class_gen.use_type(cx.root, code, &arg_type);
			}
			code.add_char(' ' as u16);
			let var_name: JStr = self.name_gen.borrow_mut().assign_arg(cx, var);
			let metadata_supported = code.is_metadata_supported();
			if metadata_supported && ssa_var.is_some() /* for fallback mode */ {
				// JAVA: attachDefinition(null) is a no-op (AnnotatedCodeWriter returns early).
				if let Some(var_node) = var_node::get_method_node_code_var(cx, mth, var) {
					code.attach_definition(CodeNodeRef::Var(var_node));
				}
			}
			code.add_string(&var_name);
		}
	}

	/// Java `public void addInstructions(ICodeWriter code) throws CodegenException`.
	pub fn add_instructions(&'a self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>) -> JResult<()> {
		let mode: DecompilationMode = {
			let root: &RootNode = &*cx.root;
			let args = root.get_args();
			let top = MethodNode::get_top_parent_class(root, self.mth);
			let mode_override_attr =
				root.arenas.classes[top].get::<DecompileModeOverrideAttr>(&a_type::DECOMPILE_MODE_OVERRIDE);
			if let Some(mode_override_attr) = mode_override_attr {
				mode_override_attr.get().get_mode()
			} else {
				args.get_decompilation_mode()
			}
		};
		match mode {
			DecompilationMode::AUTO => {
				if self.class_gen.is_fallback_mode() || MethodNode::get_region(cx, self.mth).is_none() {
					// TODO: try simple mode first
					self.dump_instructions(cx, code);
				} else {
					self.add_region_insns(cx, code)?;
				}
			}

			DecompilationMode::RESTRUCTURE => {
				self.add_region_insns(cx, code)?;
			}

			DecompilationMode::SIMPLE => {
				self.add_simple_method_code(cx, code);
			}

			DecompilationMode::FALLBACK => {
				self.add_fallback_method_code(cx, code, FALLBACK_MODE);
			}
		}
		Ok(())
	}

	/// Java `public void addRegionInsns(ICodeWriter code) throws CodegenException`.
	pub fn add_region_insns(&'a self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>) -> JResult<()> {
		let mth = self.mth;
		let r = java_try(|| {
			let mut region_gen = RegionGen::new(self);
			// JAVA: makeRegion(code, null) throws NPE inside the try when the region is missing.
			let region = MethodNode::get_region(cx, mth).expect("NPE: mth.getRegion() is null");
			RegionGen::make_region(&mut region_gen, cx, code, Container::AbstractRegion(region))?;
			Ok(())
		});
		match r {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&STACK_OVERFLOW_ERROR) || e.is_instance_of(&BOOTSTRAP_METHOD_ERROR) => {
				let _ = e;
				NotificationAttrNode::add_error(
					cx.root,
					mth,
					JStr::from("Method code generation error"),
					jadx_overflow_exception::new(Some(JStr::from("StackOverflow"))),
				);
				{
					let root: &RootNode = &*cx.root;
					code_gen_utils::add_errors(root, &mut *code.get(), &root.arenas.methods[mth].notification_attr_node);
				}
				self.dump_instructions(cx, code);
			}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				{
					let root: &RootNode = &*cx.root;
					let top = ClassNode::get_top_parent_class(root, MethodNode::get_parent_class(root, mth));
					if root.arenas.classes[top].contains_a_flag(AFlag::RESTART_CODEGEN) {
						return e.rethrow();
					}
				}
				NotificationAttrNode::add_error(cx.root, mth, JStr::from("Method code generation error"), e);
				{
					let root: &RootNode = &*cx.root;
					code_gen_utils::add_errors(root, &mut *code.get(), &root.arenas.methods[mth].notification_attr_node);
				}
				self.dump_instructions(cx, code);
			}
			Err(e) => return e.rethrow(),
		}
		Ok(())
	}

	/// Java `private void addSimpleMethodCode(ICodeWriter code)`.
	fn add_simple_method_code(&'a self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>) {
		let mth = self.mth;
		if MethodNode::get_basic_blocks(cx, mth).is_none() {
			code.get().start_line_string(&JStr::from("// Blocks not ready for simple mode, using fallback"));
			self.add_fallback_method_code(cx, code, FALLBACK_MODE);
			return;
		}
		let tmp_code: Shared<dyn ICodeWriter> = {
			let args = cx.root.get_args();
			(args.get_code_writer_provider())(&args)
		};
		let r = java_try(|| {
			let indent = code.get().get_indent();
			tmp_code.get().set_indent(indent);
			self.generate_simple_code(cx, &tmp_code)?;
			code.get().add_i_code_writer(&tmp_code);
			Ok(())
		});
		match r {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				NotificationAttrNode::add_error(
					cx.root,
					mth,
					JStr::from("Simple mode code generation failed"),
					e.clone(),
				);
				code_gen_utils::add_error(&mut *code.get(), &JStr::from("Simple mode code generation failed"), Some(&e));
				self.dump_instructions(cx, code);
			}
			Err(e) => throw(e),
		}
	}

	/// Java `private void generateSimpleCode(ICodeWriter code) throws CodegenException`.
	fn generate_simple_code(&'a self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>) -> JResult<()> {
		let mut helper = SimpleModeHelper::new(cx, self.mth);
		let blocks: JList<BlockId> = helper.prepare_blocks(cx);
		let insn_gen = InsnGen::new(self, true);
		for &block in blocks.iter() {
			if cx.body().blocks[block].contains_a_flag(AFlag::DONT_GENERATE) {
				continue;
			}
			if helper.is_need_start_label(cx, block) {
				code.get().dec_indent();
				let label = get_label_name_block_node(cx, block);
				code.get().start_line_string(&label).add_char(':' as u16);
				code.get().inc_indent();
			}
			// JAVA: for-each over block.getInstructions(); makeInsn does not modify the block's list.
			let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
			for insn in insns {
				if !cx.body().insns[insn].contains_a_flag(AFlag::DONT_GENERATE) {
					if let Some(result) = InsnNode::get_result(cx, insn) {
						let s_var = RegisterArg::get_s_var(cx, result).expect("NPE: RegisterArg.getSVar() is null");
						let code_var = SSAVar::get_code_var(cx, s_var);
						if !CodeVar::is_declared(cx, code_var) {
							cx.body_mut().insns[insn].add_a_flag(AFlag::DECLARE_VAR);
							CodeVar::set_declared(cx, code_var, true);
						}
					}
					InsnCodeOffset::attach_i_code_writer_insn_node(cx, &mut *code.get(), Some(insn));
					insn_gen.make_insn_insn_node_i_code_writer(cx, insn, code)?;
					self.add_catch_comment(cx, &mut *code.get(), insn, false);
					{
						let root: &RootNode = &*cx.root;
						code_gen_utils::add_code_comments_i_code_writer_notification_attr_node_i_attribute_node(
							root,
							&mut *code.get(),
							&root.arenas.methods[self.mth].notification_attr_node,
							Some(&cx.body().insns[insn]),
						);
					}
				}
			}
			if helper.is_need_end_goto(cx, block) {
				let succ0: BlockId = BlockNode::get_successors(cx, block)[0];
				let label = get_label_name_block_node(cx, succ0);
				code.get().start_line_string(&JStr::from("goto ")).add_string(&label);
			}
		}
		Ok(())
	}

	/// Java `public void dumpInstructions(ICodeWriter code)`.
	pub fn dump_instructions(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>) {
		let mth = self.mth;
		let check_error = {
			let root: &RootNode = &*cx.root;
			root.arenas.methods[mth].notification_attr_node.check_comments_level(root, CommentsLevel::ERROR)
		};
		if check_error {
			code.get().start_line_string(&JStr::from("/*"));
			self.add_fallback_method_code(cx, code, COMMENTED_DUMP);
			code.get().start_line_string(&JStr::from("*/"));
		}
		let cxr: &Ctx<'_> = cx;
		let root: &RootNode = &*cxr.root;
		let cls_alias_full_name =
			ClassInfo::get_alias_full_name(root, ClassNode::get_class_info(root, MethodNode::get_parent_class(root, mth)));
		let mth_alias = MethodNode::get_alias(root, mth);
		let mth_info = MethodNode::get_method_info(root, mth);
		// JAVA: Utils.listToString(mthInfo.getArgumentsTypes()) -> ArgType.toString() per element
		let args_str =
			utils::list_to_string_iterable_function(MethodInfo::get_arguments_types(root, mth_info), |t| t.to_jstring());
		let ret_type_str = MethodInfo::get_return_type(root, mth_info).to_jstring();
		code
			.get()
			.start_line_string(&JStr::from("throw new UnsupportedOperationException(\"Method not decompiled: "))
			.add_string(&cls_alias_full_name)
			.add_char('.' as u16)
			.add_string(&mth_alias)
			.add_char('(' as u16)
			.add_string(&args_str)
			.add_string(&JStr::from("):"))
			.add_string(&ret_type_str)
			.add_string(&JStr::from("\");"));
	}

	/// Java `public void addFallbackMethodCode(ICodeWriter code, FallbackOption fallbackOption)`.
	pub fn add_fallback_method_code(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, fallback_option: FallbackOption) {
		let mth = self.mth;
		let not_debug_level = |cx: &Ctx<'_>| -> bool {
			let root: &RootNode = &*cx.root;
			root.arenas.methods[mth].notification_attr_node.get_comments_level(root) != CommentsLevel::DEBUG
		};
		if fallback_option == COMMENTED_DUMP && not_debug_level(&*cx) {
			let insn_count_estimate: i64 = MethodNode::get_insns_count(cx.root, mth) as i64;
			if insn_count_estimate > 200 {
				code.get().inc_indent();
				let msg = JStrBuilder::new()
					.append_str("Method dump skipped, instruction units count: ")
					.append_str(&insn_count_estimate.to_string())
					.build();
				code.get().start_line_string(&msg);
				let metadata_supported = code.get().is_metadata_supported();
				if metadata_supported {
					code.get().start_line_string(&JStr::from("To view this dump change 'Code comments level' option to 'DEBUG'"));
				} else {
					code.get().start_line_string(&JStr::from("To view this dump add '--comments-level debug' option"));
				}
				code.get().dec_indent();
				return;
			}
		}
		if fallback_option != FALLBACK_MODE {
			// preserve error before unload
			// JAVA: `getAll` returns `Collections.unmodifiableList(..)` or `Collections.emptyList()`;
			// `JadxError` is not `Clone`, so each (immutable) element is copied with its constructor.
			let errors: JList<JadxError> = match cx.root.arenas.methods[mth].get_all::<JadxError>(&a_type::JADX_ERROR) {
				None => JList::empty_list(),
				Some(list) => {
					let guard = list.get();
					let items: Vec<JadxError> = guard
						.get_list()
						.iter()
						.map(|err| JadxError::new(err.get_error().clone(), err.get_cause().cloned()))
						.collect();
					JList::unmodifiable(items)
				}
			};
			let r = java_try(|| {
				// load original instructions
				MethodNode::unload(cx, mth);
				MethodNode::load(cx, mth)?;
				for visitor in jadx::get_fallback_passes_list() {
					depth_traversal::visit_i_dex_tree_visitor_method_node(&*visitor.get_ref(), cx, mth);
				}
				Ok(())
			});
			match r {
				Ok(()) => {
					// finally
					restore_errors(cx, mth, errors);
				}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					tracing::error!(error = %e, "Error reload instructions in fallback mode:");
					let msg = JStrBuilder::new()
						.append_str("// Can't load method instructions: ")
						.append(&value_of_nullable(e.get_message()))
						.build();
					code.get().start_line_string(&msg);
					// finally
					restore_errors(cx, mth, errors);
					return;
				}
				Err(e) => {
					// finally
					restore_errors(cx, mth, errors);
					throw(e);
				}
			}
		}
		// JAVA: the array reference is iterated by addFallbackInsns; codegen of fallback insns
		// does not replace its elements, so a copy of the slots is iterated.
		let insn_arr: Option<Vec<Option<InsnId>>> = MethodNode::get_instructions(cx, mth).map(|a| a.to_vec());
		let insn_arr = match insn_arr {
			None => {
				code.get().start_line_string(&JStr::from("// Can't load method instructions."));
				return;
			}
			Some(a) => a,
		};
		code.get().inc_indent();
		if MethodNode::get_this_arg(cx, mth).is_some() {
			let this_arg = MethodNode::get_this_arg(cx, mth).expect("checked above");
			let name = self.name_gen.borrow().use_arg(cx, this_arg);
			code.get().start_line_string(&name).add_string(&JStr::from(" = this;"));
		}
		add_fallback_insns(cx, code, mth, &insn_arr, fallback_option);
		code.get().dec_indent();
	}

	/// Java `private boolean dumpInsn(ICodeWriter code, InsnGen insnGen, FallbackOption option,
	/// int startIndent, @Nullable InsnNode prevInsn, InsnNode insn)`.
	fn dump_insn(
		&self,
		cx: &mut Ctx<'_>,
		code: &Shared<dyn ICodeWriter>,
		insn_gen: &InsnGen,
		option: FallbackOption,
		start_indent: i32,
		prev_insn: Option<InsnId>,
		insn: InsnId,
	) -> bool {
		if cx.body().insns[insn].contains_i_jadx_attr_type(&a_type::JADX_ERROR) {
			let errors = cx.body().insns[insn].get_all::<JadxError>(&a_type::JADX_ERROR);
			if let Some(errors) = errors {
				let guard = errors.get();
				for error in guard.get_list().iter() {
					code.get().start_line_string(&JStr::from("// ")).add_string(error.get_error());
				}
			}
			return true;
		}
		if option != BLOCK_DUMP && need_label(cx, insn, prev_insn) {
			code.get().dec_indent();
			let label = get_label_name_int(InsnNode::get_offset(cx, insn)).concat(&JStr::from(":"));
			code.get().start_line_string(&label);
			code.get().inc_indent();
		}
		if InsnNode::get_type(cx, insn) == InsnType::NOP {
			return true;
		}
		let r = java_try(|| {
			let escape_comment = is_comment_escape_needed(cx, insn, option);
			if escape_comment {
				code.get().dec_indent();
				code.get().start_line_string(&JStr::from("*/"));
				code.get().start_line_string(&JStr::from("//  "));
			} else {
				let source_line = cx.body().insns[insn].get_source_line();
				code.get().start_line_with_num(source_line);
			}
			InsnCodeOffset::attach_i_code_writer_insn_node(cx, &mut *code.get(), Some(insn));
			let res_arg = InsnNode::get_result(cx, insn);
			if let Some(res_arg) = res_arg {
				let var_type: ArgType =
					RegisterArg::get_init_type(cx, res_arg).expect("NPE: RegisterArg.getInitType() is null");
				if var_type.is_type_known() {
					code.get().add_string(&var_type.to_jstring()).add_char(' ' as u16);
				}
			}
			insn_gen.make_insn_insn_node_i_code_writer_flags(cx, insn, code, Some(Flags::INLINE))?;
			if escape_comment {
				code.get().start_line_string(&JStr::from("/*"));
				code.get().inc_indent();
			}
			self.add_catch_comment(cx, &mut *code.get(), insn, true);
			{
				let root: &RootNode = &*cx.root;
				code_gen_utils::add_code_comments_i_code_writer_notification_attr_node_i_attribute_node(
					root,
					&mut *code.get(),
					&root.arenas.methods[self.mth].notification_attr_node,
					Some(&cx.body().insns[insn]),
				);
			}
			Ok(())
		});
		match r {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				match &e.cause {
					Some(cause) => tracing::debug!("Error generate fallback instruction: {}", cause),
					None => tracing::debug!("Error generate fallback instruction: "),
				}
				code.get().set_indent(start_indent);
				let msg = JStr::from("// error: ").concat(&InsnNode::to_jstring(cx, insn));
				code.get().start_line_string(&msg);
			}
			Err(e) => throw(e),
		}
		false
	}

	/// Java `private void addCatchComment(ICodeWriter code, InsnNode insn, boolean raw)`.
	fn add_catch_comment(&self, cx: &mut Ctx<'_>, code: &mut dyn ICodeWriter, insn: InsnId, raw: bool) {
		let catch_attr = cx.body().insns[insn].get::<CatchAttr>(&a_type::EXC_CATCH);
		let catch_attr = match catch_attr {
			None => return,
			Some(a) => a,
		};
		code.add_string(&JStr::from("     // Catch:"));
		if let Some(foreign) = catch_attr.get().get_foreign_handlers() {
			// Stored insn materialized from another method (InsnTree): the source handlers' data.
			for handler in foreign {
				code.add_char(' ' as u16);
				let handler_type: ArgType = handler.get_arg_type(cx);
				self.class_gen.use_class_i_code_writer_arg_type(cx.root, code, &handler_type);
				code.add_string(&JStr::from(" -> "));
				if raw {
					code.add_string(&get_label_name_int(handler.get_handler_offset()));
				} else {
					let c_id =
						handler.get_handler_block_c_id().expect("NPE: ExceptionHandler.getHandlerBlock() is null");
					// getLabelName(BlockNode): "L" + getCId()
					code.add_string(&JStrBuilder::new().append_str("L").append_str(&c_id.to_string()).build());
				}
			}
			return;
		}
		// JAVA: for-each over catchAttr.getHandlers() (the attribute's own list, not modified here).
		let handlers = catch_attr.get().get_handlers().to_vec();
		for handler in handlers {
			code.add_char(' ' as u16);
			let handler_type: ArgType = ExceptionHandler::get_arg_type(cx, handler);
			self.class_gen.use_class_i_code_writer_arg_type(cx.root, code, &handler_type);
			code.add_string(&JStr::from(" -> "));
			if raw {
				let label = get_label_name_int(ExceptionHandler::get_handler_offset(cx, handler));
				code.add_string(&label);
			} else {
				let handler_block = ExceptionHandler::get_handler_block(cx, handler)
					.expect("NPE: ExceptionHandler.getHandlerBlock() is null");
				let label = get_label_name_block_node(cx, handler_block);
				code.add_string(&label);
			}
		}
	}
}

/// Re-attach the errors saved before reload (Java `finally { mth.addAttr(AType.JADX_ERROR, errors); }`).
fn restore_errors(cx: &mut Ctx<'_>, mth: MethodId, errors: JList<JadxError>) {
	cx.root.arenas.methods[mth]
		.notification_attr_node
		.line_attr_node
		.attr_node
		.add_attr_i_jadx_attr_type_list(&a_type::JADX_ERROR, errors);
}

/// Java `public enum FallbackOption` (nested in `MethodGen`).
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FallbackOption {
	FALLBACK_MODE,
	BLOCK_DUMP,
	COMMENTED_DUMP,
}

impl JavaEnum for FallbackOption {
	const VALUES: &'static [Self] =
		&[FallbackOption::FALLBACK_MODE, FallbackOption::BLOCK_DUMP, FallbackOption::COMMENTED_DUMP];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl FallbackOption {
	/// Java `Enum.name()`.
	pub fn name(self) -> &'static str {
		match self {
			FallbackOption::FALLBACK_MODE => "FALLBACK_MODE",
			FallbackOption::BLOCK_DUMP => "BLOCK_DUMP",
			FallbackOption::COMMENTED_DUMP => "COMMENTED_DUMP",
		}
	}

	/// Java `Enum.toString()` (not overridden in FallbackOption, so it equals `name()`).
	pub fn to_jstring(self) -> JStr {
		JStr::from(self.name())
	}
}

crate::java_to_string_no_cx!(FallbackOption);

/// Java `public static void addFallbackInsns(ICodeWriter code, MethodNode mth, InsnNode[] insnArr,
/// FallbackOption option)`. Array slots are nullable (`mth.getInstructions()`).
pub fn add_fallback_insns(
	cx: &mut Ctx<'_>,
	code: &Shared<dyn ICodeWriter>,
	mth: MethodId,
	insn_arr: &[Option<InsnId>],
	option: FallbackOption,
) {
	let start_indent: i32 = code.get().get_indent();
	let method_gen = get_fallback_method_gen(&*cx.root, mth);
	let insn_gen = InsnGen::new(&method_gen, true);
	let mut prev_insn: Option<InsnId> = None;
	for &insn in insn_arr {
		let insn = match insn {
			None => continue,
			Some(i) => i,
		};
		method_gen.dump_insn(cx, code, &insn_gen, option, start_indent, prev_insn, insn);
		prev_insn = Some(insn);
	}
}

/// Java `private static boolean isCommentEscapeNeeded(InsnNode insn, FallbackOption option)`.
fn is_comment_escape_needed(cx: &Ctx<'_>, insn: InsnId, option: FallbackOption) -> bool {
	if option == COMMENTED_DUMP {
		if InsnNode::get_type(cx, insn) == InsnType::CONST_STR {
			// JAVA: (ConstStringNode) insn
			if !matches!(cx.body().insns[insn].kind, InsnNodeKind::ConstStringNode(..)) {
				panic!("ClassCastException: InsnNode cannot be cast to ConstStringNode");
			}
			let str: JStr = ConstStringNode::get_string(cx, insn).expect("NPE: ConstStringNode.getString() is null");
			return str.contains(&JStr::from("*/"));
		}
	}
	false
}

/// Java `private static boolean needLabel(InsnNode insn, InsnNode prevInsn)`.
fn need_label(cx: &Ctx<'_>, insn: InsnId, prev_insn: Option<InsnId>) -> bool {
	if cx.body().insns[insn].contains_i_jadx_attr_type(&a_type::EXC_HANDLER) {
		return true;
	}
	if cx.body().insns[insn].contains_i_jadx_attr_type(&a_type::JUMP) {
		// don't add label for ifs else branch
		if let Some(prev_insn) = prev_insn {
			if InsnNode::get_type(cx, prev_insn) == InsnType::IF {
				let jumps = cx.body().insns[insn].get_all::<JumpInfo>(&a_type::JUMP);
				// JAVA: getAll returns Collections.emptyList() when absent (size 0).
				let single_jump: Option<(i32, i32)> = jumps.and_then(|jumps| {
					let guard = jumps.get();
					let list = guard.get_list();
					if list.len() == 1 {
						let jump: &JumpInfo = &list[0];
						Some((jump.get_src(), jump.get_dest()))
					} else {
						None
					}
				});
				if let Some((src, dest)) = single_jump {
					if src == InsnNode::get_offset(cx, prev_insn) && dest == InsnNode::get_offset(cx, insn) {
						// JAVA: ((IfNode) prevInsn).getTarget()
						if !matches!(cx.body().insns[prev_insn].kind, InsnNodeKind::IfNode(..)) {
							panic!("ClassCastException: InsnNode cannot be cast to IfNode");
						}
						let target: i32 = IfNode::get_target(cx, prev_insn);
						return InsnNode::get_offset(cx, insn) == target;
					}
				}
			}
		}
		return true;
	}
	false
}

/// Return fallback variant of method codegen
/// Java `public static MethodGen getFallbackMethodGen(MethodNode mth)`.
pub fn get_fallback_method_gen<'a>(root: &RootNode, mth: MethodId) -> MethodGen<'a> {
	let cls_gen = ClassGen::new_class_node_class_gen_boolean_boolean_boolean_integer_format(
		MethodNode::get_parent_class(root, mth),
		None,
		false,
		true,
		true,
		IntegerFormat::AUTO,
	);
	MethodGen::from_class_gen_ref(root, ClassGenRef::Owned(Box::new(cls_gen)), mth)
}

/// Java `public static String getLabelName(BlockNode block)`: `String.format("L%d", block.getCId())`.
pub fn get_label_name_block_node(cx: &Ctx<'_>, block: BlockId) -> JStr {
	JStrBuilder::new().append_str("L").append_str(&BlockNode::get_c_id(cx, block).to_string()).build()
}

/// Java `public static String getLabelName(IfNode insn)`.
pub fn get_label_name_if_node(cx: &Ctx<'_>, insn: InsnId) -> JStr {
	let then_block: Option<BlockId> = IfNode::get_then_block(cx, insn);
	if let Some(then_block) = then_block {
		return get_label_name_block_node(cx, then_block);
	}
	get_label_name_int(IfNode::get_target(cx, insn))
}

/// Java `public static String getLabelName(int offset)`.
pub fn get_label_name_int(offset: i32) -> JStr {
	if offset < 0 {
		// JAVA: String.format("LB_%x", -offset) — `-Integer.MIN_VALUE` wraps; `%x` of an int is its
		// unsigned two's-complement hex (Integer.toHexString).
		return JStrBuilder::new().append_str("LB_").append_str(&int_to_hex_string(offset.wrapping_neg())).build();
	}
	JStrBuilder::new().append_str("L").append_str(&int_to_hex_string(offset)).build()
}
