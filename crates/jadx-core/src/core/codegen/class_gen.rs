// Ported from jadx-core/src/main/java/jadx/core/codegen/ClassGen.java

//! Java `public class ClassGen`.
//!
//! Value-scope class (TYPES.tsv) borrowed by `MethodGen` (`&ClassGen`, OWNERSHIP.tsv
//! `MethodGen.classGen`), `AnnotationGen`, `InsnGen` and `JsonCodeGen`, and by child `ClassGen`s
//! (`parentGen: Option<&ClassGen>`). Every Java caller reaches it through such a shared reference,
//! so all methods take `&self`; the Java fields mutated through those references (`imports`,
//! `clsDeclOffset`, `bodyGenStarted`) are `RefCell` / `Cell`.
//!
//! `annotationGen`: Java builds it in the constructor with a back-reference to `this`
//! (`new AnnotationGen(cls, this)`), which a Rust struct cannot own. `AnnotationGen` has no state
//! besides `cls` and `classGen`, so `get_annotation_gen()` builds the same object on each use.
//!
//! `ICodeWriter` parameters: the body-generating methods (`add_class_code`, `add_class_body_*`,
//! `add_inner_cls_and_methods`, `add_inner_class`, `add_method`, `add_method_code`, `add_fields`,
//! `add_field`, `add_enum_fields`, `add_insn_body`) take the writer handle
//! `&Shared<dyn ICodeWriter>`, because they pass it on to `InsnGen` (which takes the handle) and
//! re-enter themselves for inlined anonymous classes; each write locks the handle only for that
//! statement. Leaf helpers (`use_type`, `use_class_*`, `add_cls_name`, declarations) take
//! `&mut dyn ICodeWriter` (as in `code_gen_utils.rs`; no Java codegen callee stores the writer,
//! PORTING rule 13h). Methods that touch only root data take `root`; methods that generate method
//! code (bodies) take `cx`.
//!
//! `use_type`, `use_class_*(ArgType/String)`, `add_generic_type_parameters` and
//! `add_class_declaration` take `root: &mut RootNode`: `class_info::from_type` / `from_name` intern
//! into the root (Java's `ClassInfo` cache). Callers pass `cx.root` (a `&mut` reborrow).

use std::cell::{Cell, RefCell};

use jadx_input_api::api::plugins::input::data::access_flags;
use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;

use crate::api::args::integer_format::IntegerFormat;
use crate::api::comments_level::CommentsLevel;
use crate::api::i_code_info::ICodeInfo;
use crate::api::i_code_writer::ICodeWriter;
use crate::api::jadx_args::JadxArgs;
use crate::api::metadata::annotations::node_end::NodeEnd;
use crate::api::metadata::i_code_annotation::ICodeAnnotation;
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::codegen::annotation_gen::AnnotationGen;
use crate::core::codegen::insn_gen::{self, InsnGen};
use crate::core::codegen::method_gen::{self, MethodGen};
use crate::core::codegen::name_gen::NameGen;
use crate::core::codegen::type_gen;
use crate::core::codegen::utils::code_gen_utils;
use crate::core::consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::field_init_insn_attr::FieldInitInsnAttr;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::attributes::nodes::enum_class_attr::EnumClassAttr;
use crate::core::dex::attributes::nodes::method_inline_attr::MethodInlineAttr;
use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
use crate::core::dex::attributes::nodes::skip_method_args_attr::SkipMethodArgsAttr;
use crate::core::dex::info::access_info::AccessInfo;
use crate::core::dex::info::class_info::{self, ClassInfo};
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType, WildcardBound};
use crate::core::dex::instructions::args::primitive_type::PrimitiveType;
use crate::core::dex::instructions::mods::constructor_insn::ConstructorInsn;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::android::android_resources_utils;
use crate::core::utils::exceptions::jadx_runtime_exception;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, ClassId, ClassInfoId, FieldId, MethodId, Shared};
use crate::java::exceptions::{java_try, throw, JResult, EXCEPTION};
use crate::java::hash::JavaHash;
use crate::java::util::HashSet;
use crate::java::{fmt, JStr, JStrBuilder};

/// Java `ClassNode` stored as an `ICodeAnnotation` (`code.attachAnnotation(classNode)`).
fn class_annotation(cls: ClassId) -> Shared<dyn ICodeAnnotation> {
	Shared::new(CodeNodeRef::Class(cls)).upcast(|a| a as _)
}

/// Java `String.equals` with a nullable receiver (`ClassInfo.getAliasPkg()` is `Option` in the
/// port): a null receiver is a NullPointerException, a null argument is `false`.
fn str_equals(this: &Option<JStr>, other: &Option<JStr>) -> bool {
	let this = this.as_ref().expect("NPE: String.equals on null");
	match other {
		Some(o) => this == o,
		None => false,
	}
}

/// Key of Java's `Set<ClassInfo> imports` (PORTING.md "XKey"): `ClassInfo.equals` compares
/// `type` and ClassInfo is interned, so equality is ID equality; `ClassInfo.hashCode()` is
/// `type.hashCode()` (`type` is final), cached here because hashing needs the root.
#[derive(Clone, Copy, Debug)]
struct ClassInfoKey {
	id: ClassInfoId,
	hash: i32,
}

impl PartialEq for ClassInfoKey {
	fn eq(&self, other: &Self) -> bool {
		self.id == other.id
	}
}

impl Eq for ClassInfoKey {}

impl JavaHash for ClassInfoKey {
	fn java_hash(&self) -> i32 {
		self.hash
	}
}

/// Java `HashSet<ClassInfo>` (the `imports` field), in Java's iteration order.
#[derive(Debug, Default)]
pub struct ImportSet {
	set: HashSet<ClassInfoKey>,
}

impl ImportSet {
	pub fn new() -> Self {
		ImportSet { set: HashSet::new() }
	}

	/// `Set.add`: true if newly added.
	pub fn add(&mut self, root: &RootNode, class_info: ClassInfoId) -> bool {
		self.set.add(ClassInfoKey { id: class_info, hash: ClassInfo::java_hash(root, class_info) })
	}

	pub fn len(&self) -> usize {
		self.set.len()
	}

	pub fn is_empty(&self) -> bool {
		self.set.is_empty()
	}

	pub fn clear(&mut self) {
		self.set.clear()
	}

	pub fn iter(&self) -> impl Iterator<Item = &ClassInfoId> {
		self.set.iter().map(|k| &k.id)
	}
}

/// Element of Java's `Stream.of(cls.getInnerClasses(), cls.getMethods())` in
/// `addInnerClsAndMethods` (a `NotificationAttrNode` that is a `ClassNode` or a `MethodNode`).
#[derive(Clone, Copy)]
enum InnerNode {
	Class(ClassId),
	Method(MethodId),
}

pub struct ClassGen<'a> {
	cls: ClassId,
	parent_gen: Option<&'a ClassGen<'a>>,
	// JAVA: `private final AnnotationGen annotationGen;` — built on use, see module docs.
	fallback: bool,
	use_imports: bool,
	show_inconsistent_code: bool,
	integer_format: IntegerFormat,

	imports: RefCell<ImportSet>,
	cls_decl_offset: Cell<i32>,

	body_gen_started: Cell<bool>,

	/// `@Nullable`
	outer_name_gen: Option<&'a NameGen>,
}

impl<'a> ClassGen<'a> {
	/// Java `public ClassGen(ClassNode cls, JadxArgs jadxArgs)`.
	pub fn new_class_node_jadx_args(cls: ClassId, jadx_args: &JadxArgs) -> ClassGen<'a> {
		Self::new_class_node_class_gen_boolean_boolean_boolean_integer_format(
			cls,
			None,
			jadx_args.is_use_imports(),
			jadx_args.is_fallback_mode(),
			jadx_args.is_show_inconsistent_code(),
			jadx_args.get_integer_format(),
		)
	}

	/// Java `public ClassGen(ClassNode cls, ClassGen parentClsGen)`.
	pub fn new_class_node_class_gen(cls: ClassId, parent_cls_gen: &'a ClassGen<'a>) -> ClassGen<'a> {
		Self::new_class_node_class_gen_boolean_boolean_boolean_integer_format(
			cls,
			Some(parent_cls_gen),
			parent_cls_gen.use_imports,
			parent_cls_gen.fallback,
			parent_cls_gen.show_inconsistent_code,
			parent_cls_gen.integer_format,
		)
	}

	/// Java `public ClassGen(ClassNode cls, ClassGen parentClsGen, boolean useImports, boolean fallback,
	/// boolean showBadCode, IntegerFormat integerFormat)`.
	pub fn new_class_node_class_gen_boolean_boolean_boolean_integer_format(
		cls: ClassId,
		parent_cls_gen: Option<&'a ClassGen<'a>>,
		use_imports: bool,
		fallback: bool,
		show_bad_code: bool,
		integer_format: IntegerFormat,
	) -> ClassGen<'a> {
		// JAVA: `this.annotationGen = new AnnotationGen(cls, this);` — see `get_annotation_gen`.
		ClassGen {
			cls,
			parent_gen: parent_cls_gen,
			fallback,
			use_imports,
			show_inconsistent_code: show_bad_code,
			integer_format,
			imports: RefCell::new(ImportSet::new()),
			cls_decl_offset: Cell::new(0),
			body_gen_started: Cell::new(false),
			outer_name_gen: None,
		}
	}

	/// Java `public ClassNode getClassNode()`.
	pub fn get_class_node(&self) -> ClassId {
		self.cls
	}

	/// Java `public ICodeInfo makeClass() throws CodegenException`.
	pub fn make_class(&self, cx: &mut Ctx<'_>) -> JResult<Shared<dyn ICodeInfo>> {
		if cx.root.arenas.classes[self.cls].contains_a_flag(AFlag::PACKAGE_INFO) {
			return Ok(self.make_package_info(cx.root));
		}
		let cls_body = cx.root.make_code_writer();
		{
			jadx_java::jframe!("jadx.core.codegen.ClassGen", "makeClass", "ClassGen.java", 104; "addClassCode");
			self.add_class_code(cx, &cls_body)?;
		}

		let cls_code = cx.root.make_code_writer();
		let mut cls_code_w = cls_code.get();
		self.add_package(cx.root, &mut *cls_code_w);
		cls_code_w.new_line();
		self.add_imports(cx.root, &mut *cls_code_w);
		cls_code_w.add_i_code_writer(&cls_body);
		Ok(cls_code_w.finish())
	}

	/// Java `private void addPackage(ICodeWriter clsCode)`.
	fn add_package(&self, root: &RootNode, cls_code: &mut dyn ICodeWriter) {
		let pkg = ClassNode::get_package(root, self.cls).expect("NPE: ClassGen.java:115: cls.getPackage()");
		if pkg.is_empty() {
			cls_code.add_string(&JStr::from("// default package"));
		} else {
			cls_code.add_string(&JStr::from("package ")).add_string(&pkg).add_char(b';' as u16);
		}
	}

	/// Java `private void addImports(ICodeWriter clsCode)`.
	fn add_imports(&self, root: &RootNode, cls_code: &mut dyn ICodeWriter) {
		let imports_count = self.imports.borrow().len();
		if imports_count != 0 {
			// `.sorted(Comparator.comparing(ClassInfo::getAliasFullName))`: stable sort by Java
			// String order.
			let mut sorted: Vec<(JStr, ClassInfoId)> = self
				.imports
				.borrow()
				.iter()
				.map(|ci| (ClassInfo::get_alias_full_name(root, *ci), *ci))
				.collect();
			sorted.sort_by(|a, b| a.0.java_cmp(&b.0));
			for (_, class_info) in sorted {
				cls_code.start_line_string(&JStr::from("import "));
				let class_node = root.resolve_class_class_info(class_info);
				if let Some(class_node) = class_node {
					cls_code.attach_annotation_i_code_annotation(class_annotation(class_node));
				}
				cls_code.add_string(&ClassInfo::get_alias_full_name(root, class_info));
				cls_code.add_char(b';' as u16);
			}
			cls_code.new_line();
			self.imports.borrow_mut().clear();
		}
	}

	/// Java `private ICodeInfo makePackageInfo()`.
	fn make_package_info(&self, root: &mut RootNode) -> Shared<dyn ICodeInfo> {
		let code = root.make_code_writer();
		let mut w = code.get();
		self.get_annotation_gen().add_for_class(root, &mut *w);
		w.new_line();
		w.attach_definition(CodeNodeRef::Class(self.cls));
		self.add_package(root, &mut *w);
		w.new_line();
		self.add_imports(root, &mut *w);
		w.finish()
	}

	/// Java `public void addClassCode(ICodeWriter code) throws CodegenException`.
	pub fn add_class_code(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>) -> JResult<()> {
		if cx.root.arenas.classes[self.cls].contains_a_flag(AFlag::DONT_GENERATE) {
			return Ok(());
		}
		if consts::DEBUG_USAGE {
			// JAVA: addClassUsageInfo(code, cls);
			unreachable!("DEBUG-only (DEBUG_USAGE = false): ClassGen.java:157");
		}
		self.add_class_declaration(cx.root, &mut *code.get());
		jadx_java::jframe!("jadx.core.codegen.ClassGen", "addClassCode", "ClassGen.java", 160; "addClassBody");
		self.add_class_body_i_code_writer(cx, code)
	}

	/// Java `public void addClassDeclaration(ICodeWriter clsCode)`.
	pub fn add_class_declaration(&self, root: &mut RootNode, cls_code: &mut dyn ICodeWriter) {
		let cls = self.cls;
		let mut af: AccessInfo = ClassNode::get_access_flags(root, cls);
		if af.is_interface() {
			af = af.remove(access_flags::ABSTRACT).remove(access_flags::STATIC);
		}
		// 'static' and 'private' modifier not allowed for top classes (not inner)
		if !ClassInfo::is_inner(root, ClassNode::get_class_info(root, cls)) {
			af = af.remove(access_flags::STATIC).remove(access_flags::PRIVATE);
		}

		code_gen_utils::add_comments(root, cls_code, &root.arenas.classes[cls].notification_attr_node);
		code_gen_utils::add_class_renamed_comment(root, cls_code, cls);
		code_gen_utils::add_errors(root, cls_code, &root.arenas.classes[cls].notification_attr_node);
		code_gen_utils::add_source_file_info(root, cls_code, cls);
		code_gen_utils::add_input_file_info(root, cls_code, cls);

		self.get_annotation_gen().add_for_class(root, cls_code);
		let source_line = root.arenas.classes[cls].get_source_line();
		let show_hidden = root.arenas.classes[cls].notification_attr_node.check_comments_level(root, CommentsLevel::INFO);
		cls_code.start_line_with_num(source_line).add_string(&af.make_string(show_hidden));
		if af.is_interface() {
			if af.is_annotation() {
				cls_code.add_char(b'@' as u16);
			}
			cls_code.add_string(&JStr::from("interface "));
		} else if af.is_enum() {
			cls_code.add_string(&JStr::from("enum "));
		} else {
			cls_code.add_string(&JStr::from("class "));
		}
		cls_code.attach_definition(CodeNodeRef::Class(cls));
		cls_code.add_string(&ClassInfo::get_alias_short_name(root, ClassNode::get_class_info(root, cls)));

		let generics: Vec<ArgType> = ClassNode::get_generic_type_parameters(root, cls).to_vec();
		self.add_generic_type_parameters(root, cls_code, &generics, true);
		cls_code.add_char(b' ' as u16);

		let sup: Option<ArgType> = ClassNode::get_super_class(root, cls);
		if let Some(sup) = sup {
			if sup != *arg_type::OBJECT && !root.arenas.classes[cls].contains_a_flag(AFlag::REMOVE_SUPER_CLASS) {
				cls_code.add_string(&JStr::from("extends "));
				self.use_class_i_code_writer_arg_type(root, cls_code, &sup);
				cls_code.add_char(b' ' as u16);
			}
		}

		if !ClassNode::get_interfaces(root, cls).is_empty() && !af.is_annotation() {
			if ClassNode::get_access_flags(root, cls).is_interface() {
				cls_code.add_string(&JStr::from("extends "));
			} else {
				cls_code.add_string(&JStr::from("implements "));
			}
			let interfaces: Vec<ArgType> = ClassNode::get_interfaces(root, cls).to_vec();
			let mut it = interfaces.iter().peekable();
			while let Some(interf) = it.next() {
				self.use_class_i_code_writer_arg_type(root, cls_code, interf);
				if it.peek().is_some() {
					cls_code.add_string(&JStr::from(", "));
				}
			}
			if !ClassNode::get_interfaces(root, cls).is_empty() {
				cls_code.add_char(b' ' as u16);
			}
		}
	}

	/// Java `public boolean addGenericTypeParameters(ICodeWriter code, List<ArgType> generics,
	/// boolean classDeclaration)`.
	pub fn add_generic_type_parameters(
		&self,
		root: &mut RootNode,
		code: &mut dyn ICodeWriter,
		generics: &[ArgType],
		class_declaration: bool,
	) -> bool {
		// JAVA: `generics == null` unreachable — callers pass ClassNode.generics /
		// MethodNode type parameters, both non-null in OWNERSHIP.tsv.
		if generics.is_empty() {
			return false;
		}
		code.add_char(b'<' as u16);
		let mut i = 0;
		for generic_info in generics {
			if i != 0 {
				code.add_string(&JStr::from(", "));
			}
			if generic_info.is_generic_type() {
				code.add_string(&generic_info.get_object());
			} else {
				self.use_class_i_code_writer_arg_type(root, code, generic_info);
			}
			let list = generic_info.get_extend_types();
			// JAVA: `list != null` unreachable — getExtendTypes() returns a non-null list in the port.
			if !list.is_empty() {
				code.add_string(&JStr::from(" extends "));
				let mut it = list.iter().peekable();
				while let Some(g) = it.next() {
					if g.is_generic_type() {
						code.add_string(&g.get_object());
					} else {
						self.use_class_i_code_writer_arg_type(root, code, g);
						if class_declaration
							&& !ClassInfo::is_inner(root, ClassNode::get_class_info(root, self.cls))
							&& root.get_args().is_use_imports()
						{
							let ci = class_info::from_type(root, g);
							self.add_import(root, ci);
						}
					}
					if it.peek().is_some() {
						code.add_string(&JStr::from(" & "));
					}
				}
			}
			i += 1;
		}
		code.add_char(b'>' as u16);
		true
	}

	/// Java `public void addClassBody(ICodeWriter clsCode) throws CodegenException`.
	pub fn add_class_body_i_code_writer(&self, cx: &mut Ctx<'_>, cls_code: &Shared<dyn ICodeWriter>) -> JResult<()> {
		jadx_java::jframe!("jadx.core.codegen.ClassGen", "addClassBody", "ClassGen.java", 268; "addClassBody");
		self.add_class_body_i_code_writer_boolean(cx, cls_code, false)
	}

	/// @param printClassName allows to print the original class name as comment (e.g. for inlined
	///                       classes)
	///
	/// Java `public void addClassBody(ICodeWriter clsCode, boolean printClassName) throws CodegenException`.
	pub fn add_class_body_i_code_writer_boolean(
		&self,
		cx: &mut Ctx<'_>,
		cls_code: &Shared<dyn ICodeWriter>,
		print_class_name: bool,
	) -> JResult<()> {
		cls_code.get().add_char(b'{' as u16);
		if print_class_name
			&& cx.root.arenas.classes[self.cls].notification_attr_node.check_comments_level(cx.root, CommentsLevel::INFO)
		{
			let full_name = ClassInfo::get_full_name(cx.root, ClassNode::get_class_info(cx.root, self.cls));
			cls_code.get().add_string(&JStr::from(" // from class: ").concat(&full_name));
		}
		self.set_body_gen_started(true);
		self.cls_decl_offset.set(cls_code.get().get_length());
		cls_code.get().inc_indent();
		self.add_fields(cx, cls_code)?;
		{
			jadx_java::jframe!("jadx.core.codegen.ClassGen", "addClassBody", "ClassGen.java", 284; "addInnerClsAndMethods");
			self.add_inner_cls_and_methods(cx, cls_code);
		}
		{
			let mut w = cls_code.get();
			w.dec_indent();
			w.start_line_char(b'}' as u16);
			w.attach_annotation_i_code_annotation(Shared::new(NodeEnd::VALUE).upcast(|a| a as _));
		}
		Ok(())
	}

	/// Java `private void addInnerClsAndMethods(ICodeWriter clsCode)`.
	fn add_inner_cls_and_methods(&self, cx: &mut Ctx<'_>, cls_code: &Shared<dyn ICodeWriter>) {
		// `Stream.of(innerClasses, methods).flatMap(..).filter(..).sorted(..)`: the sort is a
		// barrier, so filtering and sorting complete before the first `forEach` call.
		let mut nodes: Vec<(i32, InnerNode)> = Vec::new();
		{
			let root: &RootNode = cx.root;
			for inner in ClassNode::get_inner_classes(root, self.cls) {
				if !self.skip_node(&root.arenas.classes[*inner].notification_attr_node) {
					nodes.push((root.arenas.classes[*inner].get_source_line(), InnerNode::Class(*inner)));
				}
			}
			for mth in ClassNode::get_methods(root, self.cls) {
				if !self.skip_node(&root.arenas.methods[*mth].notification_attr_node) {
					nodes.push((root.arenas.methods[*mth].get_source_line(), InnerNode::Method(*mth)));
				}
			}
		}
		// `Comparator.comparingInt(LineAttrNode::getSourceLine)`, stable.
		nodes.sort_by(|a, b| a.0.cmp(&b.0));
		// Java frames of `stream().sorted().forEach(lambda)` (JDK 21 stream internals).
		jadx_java::jframe!("jadx.core.codegen.ClassGen", "addInnerClsAndMethods", "ClassGen.java", 295; "forEach");
		jadx_java::jframe!(module "java.base", "java.util.stream.ReferencePipeline", "forEach", "ReferencePipeline.java", 632; "evaluate");
		jadx_java::jframe!(module "java.base", "java.util.stream.AbstractPipeline", "evaluate", "AbstractPipeline.java", 265; "evaluateSequential");
		jadx_java::jframe!(module "java.base", "java.util.stream.ForEachOps$ForEachOp$OfRef", "evaluateSequential", "ForEachOps.java", 176; "evaluateSequential");
		jadx_java::jframe!(module "java.base", "java.util.stream.ForEachOps$ForEachOp", "evaluateSequential", "ForEachOps.java", 153; "wrapAndCopyInto");
		jadx_java::jframe!(module "java.base", "java.util.stream.AbstractPipeline", "wrapAndCopyInto", "AbstractPipeline.java", 560; "copyInto");
		jadx_java::jframe!(module "java.base", "java.util.stream.AbstractPipeline", "copyInto", "AbstractPipeline.java", 571; "end");
		jadx_java::jframe!(module "java.base", "java.util.stream.ReferencePipeline$7$1FlatMap", "end", "ReferencePipeline.java", 284; "end");
		jadx_java::jframe!(module "java.base", "java.util.stream.Sink$ChainedReference", "end", "Sink.java", 261; "end");
		jadx_java::jframe!(module "java.base", "java.util.stream.SortedOps$RefSortingSink", "end", "SortedOps.java", 395; "forEach");
		jadx_java::jframe!(module "java.base", "java.util.ArrayList", "forEach", "ArrayList.java", 1604; "accept");
		jadx_java::jframe!(module "java.base", "java.util.stream.ForEachOps$ForEachOp$OfRef", "accept", "ForEachOps.java", 186; "lambda$addInnerClsAndMethods$2");
		for (_, node) in nodes {
			match node {
				InnerNode::Class(c) => {
					jadx_java::jframe!("jadx.core.codegen.ClassGen", "lambda$addInnerClsAndMethods$2", "ClassGen.java", 297; "addInnerClass");
					self.add_inner_class(cx, cls_code, c)
				}
				InnerNode::Method(m) => {
					jadx_java::jframe!("jadx.core.codegen.ClassGen", "lambda$addInnerClsAndMethods$2", "ClassGen.java", 299; "addMethod");
					self.add_method(cx, cls_code, m)
				}
			}
		}
	}

	/// Java `private boolean skipNode(NotificationAttrNode node)`.
	fn skip_node(&self, node: &NotificationAttrNode) -> bool {
		if self.fallback {
			return false;
		}
		if consts::DEBUG_ATTRIBUTES {
			// JAVA: if (node.contains(AType.JADX_COMMENTS)) { return false; }
			unreachable!("DEBUG-only (DEBUG_ATTRIBUTES = false): ClassGen.java:309");
		}
		node.contains_a_flag(AFlag::DONT_GENERATE)
	}

	/// Java `private void addInnerClass(ICodeWriter code, ClassNode innerCls)`.
	fn add_inner_class(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, inner_cls: ClassId) {
		let result = java_try(|| {
			let in_cl_gen = ClassGen::new_class_node_class_gen(inner_cls, self.get_parent_gen());
			code.get().new_line();
			{
				jadx_java::jframe!("jadx.core.codegen.ClassGen", "addInnerClass", "ClassGen.java", 320; "addClassCode");
				in_cl_gen.add_class_code(cx, code)?;
			}
			// `imports.addAll(inClGen.getImports())`: copied out first — `getImports()` may be
			// this very set (when `this` is the top generator).
			let inner_imports: Vec<ClassInfoId> = in_cl_gen.get_imports().borrow().iter().copied().collect();
			let mut imports = self.imports.borrow_mut();
			for ci in inner_imports {
				imports.add(cx.root, ci);
			}
			Ok(())
		});
		match result {
			Ok(()) => {}
			// JAVA: catch (Exception e)
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				NotificationAttrNode::add_error(cx.root, inner_cls, JStr::from("Inner class code generation error"), e);
			}
			Err(e) => throw(e),
		}
	}

	/// Java `private boolean isInnerClassesPresents()`.
	fn is_inner_classes_presents(&self, root: &RootNode) -> bool {
		for inner_cls in ClassNode::get_inner_classes(root, self.cls) {
			if !root.arenas.classes[*inner_cls].contains_i_jadx_attr_type(&a_type::ANONYMOUS_CLASS) {
				return true;
			}
		}
		false
	}

	/// Java `private void addMethod(ICodeWriter code, MethodNode mth)`.
	fn add_method(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, mth: MethodId) {
		if self.skip_method(cx, mth) {
			return;
		}
		if code.get().get_length() != self.cls_decl_offset.get() {
			code.get().new_line();
		}
		let saved_indent = code.get().get_indent();
		match java_try(|| {
			jadx_java::jframe!("jadx.core.codegen.ClassGen", "addMethod", "ClassGen.java", 345; "addMethodCode");
			self.add_method_code(cx, code, mth)
		}) {
			Ok(()) => {}
			// JAVA: catch (Exception e)
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let top = ClassNode::get_top_parent_class(cx.root, MethodNode::get_parent_class(cx.root, mth));
				if cx.root.arenas.classes[top].contains_a_flag(AFlag::RESTART_CODEGEN) {
					throw(jadx_runtime_exception::new_string_throwable(
						Some(JStr::from("Method generation error")),
						Some(e),
					));
				}
				NotificationAttrNode::add_error(cx.root, mth, JStr::from("Method generation error"), e);
				code_gen_utils::add_errors(cx.root, &mut *code.get(), &cx.root.arenas.methods[mth].notification_attr_node);
				code.get().set_indent(saved_indent);
			}
			Err(e) => throw(e),
		}
	}

	/// Additional checks for inlined methods
	///
	/// Java `private boolean skipMethod(MethodNode mth)`.
	fn skip_method(&self, cx: &mut Ctx<'_>, mth: MethodId) -> bool {
		if cx.root.get_args().get_decompilation_mode().is_special() {
			// show all methods for special decompilation modes
			return false;
		}
		let inline_attr = cx.root.arenas.methods[mth].get::<MethodInlineAttr>(&a_type::METHOD_INLINE);
		match &inline_attr {
			None => return false,
			Some(a) if a.get_ref().not_needed() => return false,
			Some(_) => {}
		}
		let result = java_try(|| {
			if MethodNode::get_use_in(cx.root, mth).is_empty() {
				cx.root.arenas.methods[mth].add_a_flag(AFlag::DONT_GENERATE);
				return Ok(true);
			}
			let use_in_completed: Vec<MethodId> = MethodNode::get_use_in(cx.root, mth)
				.iter()
				.copied()
				.filter(|m| {
					ClassNode::get_state(cx.root, MethodNode::get_top_parent_class(cx.root, *m)).is_process_complete()
				})
				.collect();
			if use_in_completed.is_empty() {
				cx.root.arenas.methods[mth].add_a_flag(AFlag::DONT_GENERATE);
				return Ok(true);
			}
			let mut sb = JStrBuilder::new();
			sb.append_str("Method not inlined, still used in: ");
			sb.append(&fmt::collection_to_string(use_in_completed.iter(), |m: &MethodId| {
				MethodNode::to_jstring(cx.root, *m)
			}));
			cx.root.arenas.methods[mth].notification_attr_node.add_debug_comment(sb.build());
			Ok(false)
		});
		match result {
			Ok(v) => v,
			// JAVA: catch (Exception e)
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				// check failed => keep method
				MethodNode::add_warn_comment_string_throwable(cx.root, mth, JStr::from("Failed to check method usage"), e);
				false
			}
			Err(e) => throw(e),
		}
	}

	/// Java `private boolean isMethodsPresents()`.
	fn is_methods_presents(&self, root: &RootNode) -> bool {
		for mth in ClassNode::get_methods(root, self.cls) {
			if !root.arenas.methods[*mth].contains_a_flag(AFlag::DONT_GENERATE) {
				return true;
			}
		}
		false
	}

	/// Java `public void addMethodCode(ICodeWriter code, MethodNode mth) throws CodegenException`.
	pub fn add_method_code(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, mth: MethodId) -> JResult<()> {
		code_gen_utils::add_errors_and_comments(cx.root, &mut *code.get(), &cx.root.arenas.methods[mth].notification_attr_node);
		// MethodGen / InsnGen read the method body through `cx.body()`.
		let mut mcx = cx.for_mth(mth);
		let cx = &mut mcx;
		if MethodNode::is_no_code(cx.root, mth) {
			let mut mth_gen = MethodGen::new(cx.root, self, mth);
			{
				jadx_java::jframe!("jadx.core.codegen.ClassGen", "addMethodCode", "ClassGen.java", 402; "addDefinition");
				mth_gen.add_definition(cx, code);
			}
			code.get().add_char(b';' as u16);
		} else {
			let mut bad_code = cx.root.arenas.methods[mth].contains_a_flag(AFlag::INCONSISTENT_CODE);
			if bad_code && self.show_inconsistent_code {
				bad_code = false;
			}
			let mut mth_gen: MethodGen<'_> = if bad_code
				|| self.fallback
				|| cx.root.arenas.methods[mth].contains_i_jadx_attr_type(&a_type::JADX_ERROR)
			{
				method_gen::get_fallback_method_gen(cx.root, mth)
			} else {
				MethodGen::new(cx.root, self, mth)
			};
			let has_definition = {
				jadx_java::jframe!("jadx.core.codegen.ClassGen", "addMethodCode", "ClassGen.java", 415; "addDefinition");
				mth_gen.add_definition(cx, code)
			};
			if has_definition {
				code.get().add_char(b' ' as u16);
			}
			code.get().add_char(b'{' as u16);
			code.get().inc_indent();
			{
				jadx_java::jframe!("jadx.core.codegen.ClassGen", "addMethodCode", "ClassGen.java", 420; "addInstructions");
				mth_gen.add_instructions(cx, code)?;
			}
			let mut w = code.get();
			w.dec_indent();
			w.start_line_char(b'}' as u16);
			w.attach_annotation_i_code_annotation(Shared::new(NodeEnd::VALUE).upcast(|a| a as _));
		}
		Ok(())
	}

	/// Java `private void addFields(ICodeWriter code) throws CodegenException`.
	fn add_fields(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>) -> JResult<()> {
		self.add_enum_fields(cx, code)?;
		let fields: Vec<FieldId> = ClassNode::get_fields(cx.root, self.cls).to_vec();
		for f in fields {
			self.add_field(cx, code, f);
		}
		Ok(())
	}

	/// Java `public void addField(ICodeWriter code, FieldNode f)`.
	pub fn add_field(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>, f: FieldId) {
		if cx.root.arenas.fields[f].contains_a_flag(AFlag::DONT_GENERATE) {
			return;
		}
		let field_has_alias = |root: &RootNode| FieldInfo::has_alias(root, FieldNode::get_field_info(root, f));
		if cx.root.arenas.fields[f].contains_i_jadx_attr_type(&jadx_attr_type::ANNOTATION_LIST)
			|| cx.root.arenas.fields[f].contains_i_jadx_attr_type(&a_type::JADX_COMMENTS)
			|| cx.root.arenas.fields[f].contains_i_jadx_attr_type(&a_type::CODE_COMMENTS)
			|| field_has_alias(cx.root)
		{
			code.get().new_line();
		}
		if consts::DEBUG_USAGE {
			// JAVA: addFieldUsageInfo(code, f);
			unreachable!("DEBUG-only (DEBUG_USAGE = false): ClassGen.java:445");
		}
		code_gen_utils::add_comments(cx.root, &mut *code.get(), &cx.root.arenas.fields[f].notification_attr_node);
		if field_has_alias(cx.root) {
			let name = FieldNode::get_name(cx.root, f);
			code_gen_utils::add_renamed_comment(
				cx.root,
				&mut *code.get(),
				&cx.root.arenas.fields[f].notification_attr_node,
				&name,
			);
		}
		self.get_annotation_gen().add_for_field(cx.root, &mut *code.get(), f);

		let show_hidden = cx.root.arenas.fields[f].notification_attr_node.check_comments_level(cx.root, CommentsLevel::INFO);
		let f_type = FieldNode::get_type(cx.root, f);
		{
			let mut w = code.get();
			w.start_line_string(&FieldNode::get_access_flags(cx.root, f).make_string(show_hidden));
			self.use_type(cx.root, &mut *w, &f_type);
			w.add_char(b' ' as u16);
			w.attach_definition(CodeNodeRef::Field(f));
			w.add_string(&FieldNode::get_alias(cx.root, f));
		}

		let init_insn_attr = cx.root.arenas.fields[f].get::<FieldInitInsnAttr>(&a_type::FIELD_INIT_INSN);
		if let Some(init_insn_attr) = init_insn_attr {
			let insn_mth = init_insn_attr.get_ref().get_insn_mth();
			let insn_mgen = self.make_insn_gen(cx.root, insn_mth);
			let insn_gen = InsnGen::new(&insn_mgen, false);
			code.get().add_string(&JStr::from(" = "));
			self.add_insn_body(cx, &insn_gen, code, insn_mth, &init_insn_attr);
		} else {
			let const_val = cx.root.arenas.fields[f].get::<EncodedValue>(&jadx_attr_type::CONSTANT_VALUE);
			if let Some(const_val) = const_val {
				code.get().add_string(&JStr::from(" = "));
				if const_val.get_ref().get_type() == EncodedType::ENCODED_NULL {
					code.get().add_string(&type_gen::literal_to_string_long_arg_type_i_dex_node_boolean::<ClassNode>(
						cx.root,
						0,
						Some(&f_type),
						self.cls,
						self.fallback,
					));
				} else {
					// JAVA: Object val = EncodedValueUtils.convertToConstValue(constVal);
					// JAVA: if (val instanceof LiteralArg) {
					// JAVA:     long lit = ((LiteralArg) val).getLiteral();
					// JAVA:     code.add(getIntegerString(lit, f.getType()));
					// JAVA: } else {
					// JAVA:     annotationGen.encodeValue(cls.root(), code, constVal);
					// JAVA: }
					// `convertToConstValue` allocates its `LiteralArg` in the current method body, which
					// class codegen does not have; only `getLiteral()` of the result is read here, so
					// `const_value_literal` yields the literal `convertToConstValue` would put in it
					// (`None` for the non-LiteralArg results).
					let const_val = const_val.get_ref().clone();
					if let Some(lit) = const_value_literal(&const_val) {
						let s = self.get_integer_string(cx.root, lit, &f_type);
						code.get().add_string(&s);
					} else {
						self.get_annotation_gen().encode_value(cx.root, &mut *code.get(), &const_val);
					}
				}
			}
		}
		code.get().add_char(b';' as u16);
	}

	/// Java `private String getIntegerString(long lit, ArgType type)`.
	fn get_integer_string(&self, root: &RootNode, lit: i64, type_: &ArgType) -> JStr {
		if self.integer_format != IntegerFormat::DECIMAL
			&& android_resources_utils::is_resource_field_value(root, self.cls, type_)
		{
			// `String.format("0x%08x", lit)` on a long: two's complement hex, zero-padded to 8.
			return JStr::from(format!("0x{:08x}", lit));
		}
		// force literal type to be same as field (java bytecode can use different type)
		type_gen::literal_to_string_long_arg_type_i_dex_node_boolean::<ClassNode>(root, lit, Some(type_), self.cls, self.fallback)
	}

	/// Java `private boolean isFieldsPresents()`.
	fn is_fields_presents(&self, root: &RootNode) -> bool {
		for field in ClassNode::get_fields(root, self.cls) {
			if !root.arenas.fields[*field].contains_a_flag(AFlag::DONT_GENERATE) {
				return true;
			}
		}
		false
	}

	/// Java `private void addEnumFields(ICodeWriter code) throws CodegenException`.
	fn add_enum_fields(&self, cx: &mut Ctx<'_>, code: &Shared<dyn ICodeWriter>) -> JResult<()> {
		let enum_fields = cx.root.arenas.classes[self.cls].get::<EnumClassAttr>(&a_type::ENUM_CLASS);
		let Some(enum_fields) = enum_fields else {
			return Ok(());
		};
		// Read out of the attribute once; the guard is not held across the calls below. Nothing in
		// this loop modifies the attribute's field list.
		let (fields, static_method) = {
			let attr = enum_fields.get_ref();
			let fields: Vec<_> = attr
				.get_fields()
				.iter()
				.map(|f| (f.get_field(), f.get_constr_insn(cx), f.get_cls()))
				.collect();
			(fields, attr.get_static_method())
		};
		// JAVA: `InsnGen igen = null;` created lazily. `InsnGen` borrows its `MethodGen`
		// (OWNERSHIP.tsv `InsnGen.mgen`), so the lazily made `MethodGen` is kept here and the
		// (stateless) `InsnGen` view over it is made at each use.
		let mut igen_mgen: Option<MethodGen<'_>> = None;
		let count = fields.len();
		for (idx, (field, constr_insn, f_cls)) in fields.into_iter().enumerate() {
			code_gen_utils::add_comments(cx.root, &mut *code.get(), &cx.root.arenas.fields[field].notification_attr_node);
			code.get().start_line_string(&FieldNode::get_alias(cx.root, field));
			// `constrInsn` lives in the body of the class' static init method.
			let (call_mth_info, constr_args_count) = {
				let cx2 = cx.for_mth(constr_insn.mth);
				(
					ConstructorInsn::get_call_mth(&cx2, constr_insn.id),
					InsnNode::get_args_count(&cx2, constr_insn.id),
				)
			};
			let call_mth = cx.root.resolve_method(call_mth_info);
			let skip_count = self.get_enum_ctr_skip_args_count(cx.root, call_mth);
			if constr_args_count > skip_count {
				if igen_mgen.is_none() {
					igen_mgen = Some(self.make_insn_gen(cx.root, static_method.expect("NPE: enum static method")));
				}
				let igen = InsnGen::new(igen_mgen.as_ref().expect("igen"), false);
				let mut cx2 = cx.for_mth(constr_insn.mth);
				igen.generate_method_arguments(&mut cx2, code, constr_insn.id, 0, call_mth)?;
			}
			if let Some(f_cls) = f_cls {
				code.get().add_char(b' ' as u16);
				ClassGen::new_class_node_class_gen(f_cls, self).add_class_body_i_code_writer_boolean(cx, code, true)?;
			}
			if idx + 1 < count {
				code.get().add_char(b',' as u16);
			}
		}
		if self.is_methods_presents(cx.root) || self.is_fields_presents(cx.root) || self.is_inner_classes_presents(cx.root) {
			if enum_fields.get_ref().get_fields().is_empty() {
				code.get().start_line();
			}
			code.get().add_char(b';' as u16);
			if self.is_fields_presents(cx.root) {
				code.get().new_line();
			}
		}
		Ok(())
	}

	/// Java `private int getEnumCtrSkipArgsCount(@Nullable MethodNode callMth)`.
	fn get_enum_ctr_skip_args_count(&self, root: &RootNode, call_mth: Option<MethodId>) -> i32 {
		if let Some(call_mth) = call_mth {
			let skip_args_attr = root.arenas.methods[call_mth].get::<SkipMethodArgsAttr>(&a_type::SKIP_MTH_ARGS);
			if let Some(skip_args_attr) = skip_args_attr {
				return skip_args_attr.get_ref().get_skip_count();
			}
		}
		0
	}

	/// Java `private InsnGen makeInsnGen(MethodNode mth)`.
	///
	/// `new InsnGen(mthGen, false)` borrows the `MethodGen` made here (OWNERSHIP.tsv
	/// `InsnGen.mgen: &MethodGen`), so this returns the `MethodGen` and callers wrap it with
	/// `InsnGen::new(&mgen, false)` (the `InsnGen` has no other state).
	fn make_insn_gen(&self, root: &RootNode, mth: MethodId) -> MethodGen<'_> {
		MethodGen::new(root, self, mth)
	}

	/// Java `private void addInsnBody(InsnGen insnGen, ICodeWriter code, InsnNode insn)`.
	///
	/// `insn` is the detached `InsnTree` held by `FieldInitInsnAttr` (OWNERSHIP.tsv), passed as the
	/// attribute handle; it is materialized in `insn_mth`'s body (`InsnTree::copy_into`, rule 17f).
	fn add_insn_body(
		&self,
		cx: &mut Ctx<'_>,
		insn_gen: &InsnGen<'_>,
		code: &Shared<dyn ICodeWriter>,
		insn_mth: MethodId,
		insn: &AttrRef<FieldInitInsnAttr>,
	) {
		let result = java_try(|| {
			let mut cx2 = cx.for_mth(insn_mth);
			let id = insn.get_ref().get_insn().copy_into(&mut cx2);
			insn_gen.make_insn_insn_node_i_code_writer_flags(&mut cx2, id, code, Some(insn_gen::Flags::BODY_ONLY_NOWRAP))
		});
		match result {
			Ok(()) => {}
			// JAVA: catch (Exception e)
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				NotificationAttrNode::add_error(cx.root, self.cls, JStr::from("Failed to generate init code"), e);
			}
			Err(e) => throw(e),
		}
	}

	/// Java `public void useType(ICodeWriter code, ArgType type)`.
	pub fn use_type(&self, root: &mut RootNode, code: &mut dyn ICodeWriter, type_: &ArgType) {
		let stype = type_.get_primitive_type();
		match stype {
			None => {
				code.add_string(&type_.to_jstring());
			}
			Some(PrimitiveType::OBJECT) => {
				if type_.is_generic_type() {
					code.add_string(&type_.get_object());
				} else {
					self.use_class_i_code_writer_arg_type(root, code, type_);
				}
			}
			Some(PrimitiveType::ARRAY) => {
				let el = type_.get_array_element().expect("NPE: getArrayElement()");
				self.use_type(root, code, &el);
				code.add_string(&JStr::from("[]"));
			}
			Some(stype) => {
				code.add_string(&stype.get_long_name());
			}
		}
	}

	/// Java `public void useClass(ICodeWriter code, String rawCls)`.
	pub fn use_class_i_code_writer_string(&self, root: &mut RootNode, code: &mut dyn ICodeWriter, raw_cls: &JStr) {
		self.use_class_i_code_writer_arg_type(root, code, &arg_type::object(raw_cls));
	}

	/// Java `public void useClass(ICodeWriter code, ArgType type)`.
	pub fn use_class_i_code_writer_arg_type(&self, root: &mut RootNode, code: &mut dyn ICodeWriter, type_: &ArgType) {
		let outer_type = type_.get_outer_type();
		if let Some(outer_type) = outer_type {
			self.use_class_i_code_writer_arg_type(root, code, &outer_type);
			code.add_char(b'.' as u16);
			self.add_inner_type(root, code, type_);
			return;
		}
		let ci = class_info::from_type(root, type_);
		self.use_class_i_code_writer_class_info(root, code, ci);
		self.add_generics(root, code, type_);
	}

	/// Java `private void addInnerType(ICodeWriter code, ArgType baseType)`.
	fn add_inner_type(&self, root: &mut RootNode, code: &mut dyn ICodeWriter, base_type: &ArgType) {
		let inner_type = base_type.get_inner_type().expect("NPE: getInnerType()");
		let outer_type = inner_type.get_outer_type();
		if let Some(outer_type) = outer_type {
			self.use_class_with_short_name(root, code, base_type, &outer_type);
			code.add_char(b'.' as u16);
			self.add_inner_type(root, code, &inner_type);
			return;
		}
		self.use_class_with_short_name(root, code, base_type, &inner_type);
	}

	/// Java `private void useClassWithShortName(ICodeWriter code, ArgType baseType, ArgType type)`.
	fn use_class_with_short_name(&self, root: &mut RootNode, code: &mut dyn ICodeWriter, base_type: &ArgType, type_: &ArgType) {
		let full_name_obj: JStr = if type_.get_object().contains(&JStr::from(".")) {
			type_.get_object()
		} else {
			base_type.get_object()
		};
		let class_info = class_info::from_name(root, &full_name_obj);
		let class_node = root.resolve_class_class_info(class_info);
		if let Some(class_node) = class_node {
			code.attach_annotation_i_code_annotation(class_annotation(class_node));
		}
		code.add_string(&ClassInfo::get_alias_short_name(root, class_info));
		self.add_generics(root, code, type_);
	}

	/// Java `private void addGenerics(ICodeWriter code, ArgType type)`.
	fn add_generics(&self, root: &mut RootNode, code: &mut dyn ICodeWriter, type_: &ArgType) {
		let generics = type_.get_generic_types();
		if let Some(generics) = generics {
			code.add_char(b'<' as u16);
			let len = generics.len();
			for i in 0..len {
				if i != 0 {
					code.add_string(&JStr::from(", "));
				}
				let gt = &generics[i];
				let wt = gt.get_wildcard_type();
				if let Some(wt) = wt {
					let bound = gt.get_wildcard_bound().expect("NPE: getWildcardBound()");
					code.add_string(&bound.get_str());
					if bound != WildcardBound::UNBOUND {
						self.use_type(root, code, &wt);
					}
				} else {
					self.use_type(root, code, gt);
				}
			}
			code.add_char(b'>' as u16);
		}
	}

	/// Java `public void useClass(ICodeWriter code, ClassInfo classInfo)`.
	pub fn use_class_i_code_writer_class_info(&self, root: &RootNode, code: &mut dyn ICodeWriter, class_info: ClassInfoId) {
		let class_node = root.resolve_class_class_info(class_info);
		if let Some(class_node) = class_node {
			self.use_class_i_code_writer_class_node(root, code, class_node);
		} else {
			self.add_cls_name(root, code, class_info);
		}
	}

	/// Java `public void useClass(ICodeWriter code, ClassNode classNode)`.
	pub fn use_class_i_code_writer_class_node(&self, root: &RootNode, code: &mut dyn ICodeWriter, class_node: ClassId) {
		code.attach_annotation_i_code_annotation(class_annotation(class_node));
		self.add_cls_name(root, code, ClassNode::get_class_info(root, class_node));
	}

	/// Java `public void addClsName(ICodeWriter code, ClassInfo classInfo)`.
	pub fn add_cls_name(&self, root: &RootNode, code: &mut dyn ICodeWriter, class_info: ClassInfoId) {
		let cls_name = self.use_class_internal(root, ClassNode::get_class_info(root, self.cls), class_info);
		code.add_string(&cls_name);
	}

	/// Java `public void addClsShortNameForced(ICodeWriter code, ClassInfo classInfo)`.
	pub fn add_cls_short_name_forced(&self, root: &RootNode, code: &mut dyn ICodeWriter, class_info: ClassInfoId) {
		code.add_string(&ClassInfo::get_alias_short_name(root, class_info));
		if !is_both_classes_in_one_top_class(root, ClassNode::get_class_info(root, self.cls), class_info) {
			self.add_import(root, class_info);
		}
	}

	/// Java `private String useClassInternal(ClassInfo useCls, ClassInfo extClsInfo)`.
	fn use_class_internal(&self, root: &RootNode, use_cls: ClassInfoId, ext_cls_info: ClassInfoId) -> JStr {
		let mut full_name = ClassInfo::get_alias_full_name(root, ext_cls_info);
		if self.fallback || !self.use_imports {
			return full_name;
		}
		let short_name = ClassInfo::get_alias_short_name(root, ext_cls_info);
		if ClassInfo::java_equals(root, use_cls, Some(ext_cls_info)) {
			return short_name;
		}
		if ClassInfo::get_alias_pkg(root, ext_cls_info).expect("NPE: getAliasPkg()").is_empty() {
			// omit import for default package
			return short_name;
		}
		if is_class_inner_for(root, use_cls, ext_cls_info) {
			return short_name;
		}
		if ClassInfo::is_inner(root, ext_cls_info) {
			return self.expand_inner_class_name(root, use_cls, ext_cls_info);
		}
		if check_inner_collision(root, Some(use_cls), ext_cls_info)
			|| check_in_package_collision(root, use_cls, ext_cls_info)
		{
			return full_name;
		}
		if is_both_classes_in_one_top_class(root, use_cls, ext_cls_info) {
			return short_name;
		}
		// don't add import for top classes from 'java.lang' package (subpackages excluded)
		if ClassInfo::get_package(root, ext_cls_info) == JStr::from("java.lang")
			&& ClassInfo::get_parent_class(root, ext_cls_info).is_none()
		{
			return short_name;
		}
		if str_equals(&ClassInfo::get_alias_pkg(root, ext_cls_info), &ClassInfo::get_alias_pkg(root, use_cls)) {
			if !ClassInfo::is_inner(root, ext_cls_info) {
				// don't add import if this class from same package
				return short_name;
			}
			full_name = ClassInfo::get_alias_name_without_package(root, ext_cls_info);
		}
		// Snapshot of `getImports()`: the loop returns right after the only call that can add to
		// the set, so iteration never continues over a modified set.
		let imports: Vec<ClassInfoId> = self.get_imports().borrow().iter().copied().collect();
		for import_cls in imports {
			if !ClassInfo::java_equals(root, import_cls, Some(ext_cls_info))
				&& ClassInfo::get_alias_short_name(root, import_cls) == short_name
			{
				if ClassInfo::is_inner(root, ext_cls_info) {
					let parent = self.use_class_internal(
						root,
						use_cls,
						ClassInfo::get_parent_class(root, ext_cls_info).expect("NPE: getParentClass()"),
					);
					let mut sb = JStrBuilder::new();
					sb.append(&parent).append_char(b'.' as u16).append(&short_name);
					return sb.build();
				} else {
					return full_name;
				}
			}
		}
		self.add_import(root, ext_cls_info);
		short_name
	}

	/// Java `private String expandInnerClassName(ClassInfo useCls, ClassInfo extClsInfo)`.
	fn expand_inner_class_name(&self, root: &RootNode, use_cls: ClassInfoId, ext_cls_info: ClassInfoId) -> JStr {
		let mut cls_list: Vec<ClassInfoId> = Vec::new();
		cls_list.push(ext_cls_info);
		let mut parent_cls = ClassInfo::get_parent_class(root, ext_cls_info);
		let mut add_import = true;
		while let Some(p) = parent_cls {
			if p == use_cls || is_class_inner_for(root, use_cls, p) {
				add_import = false;
				break;
			}
			cls_list.push(p);
			parent_cls = ClassInfo::get_parent_class(root, p);
		}
		cls_list.reverse();
		if add_import {
			let top = cls_list[0];
			if top != ext_cls_info {
				let used_name = self.use_class_internal(root, use_cls, top);
				if used_name != ClassInfo::get_alias_short_name(root, top) {
					// short top name can't be used, use full name as fallback
					return ClassInfo::get_alias_full_name(root, ext_cls_info);
				}
			} else {
				self.add_import(root, top);
			}
		}
		utils::list_to_string_iterable_string_function(cls_list.iter(), &JStr::from("."), |c: &ClassInfoId| {
			ClassInfo::get_alias_short_name(root, *c)
		})
	}

	/// Java `private void addImport(ClassInfo classInfo)`.
	fn add_import(&self, root: &RootNode, class_info: ClassInfoId) {
		if let Some(parent_gen) = self.parent_gen {
			parent_gen.add_import(root, class_info);
		} else {
			self.imports.borrow_mut().add(root, class_info);
		}
	}

	/// Java `public Set<ClassInfo> getImports()` (live set of the top generator).
	pub fn get_imports(&self) -> &RefCell<ImportSet> {
		if let Some(parent_gen) = self.parent_gen {
			parent_gen.get_imports()
		} else {
			&self.imports
		}
	}

	/// Java `public ClassGen getParentGen()`.
	pub fn get_parent_gen(&self) -> &ClassGen<'a> {
		match self.parent_gen {
			None => self,
			Some(parent_gen) => parent_gen,
		}
	}

	/// Java `public AnnotationGen getAnnotationGen()`.
	///
	/// Builds `new AnnotationGen(cls, this)` (Java's constructor-time field): the object holds only
	/// `cls` and this generator, so a fresh one is the same object for every use.
	pub fn get_annotation_gen(&self) -> AnnotationGen<'_> {
		AnnotationGen::new(self.cls, self)
	}

	/// Java `public boolean isFallbackMode()`.
	pub fn is_fallback_mode(&self) -> bool {
		self.fallback
	}

	/// Java `public boolean isBodyGenStarted()`.
	pub fn is_body_gen_started(&self) -> bool {
		self.body_gen_started.get()
	}

	/// Java `public void setBodyGenStarted(boolean bodyGenStarted)`.
	pub fn set_body_gen_started(&self, body_gen_started: bool) {
		self.body_gen_started.set(body_gen_started);
	}

	/// Java `@Nullable public NameGen getOuterNameGen()`.
	pub fn get_outer_name_gen(&self) -> Option<&'a NameGen> {
		self.outer_name_gen
	}

	/// Java `public void setOuterNameGen(@NotNull NameGen outerNameGen)`.
	/// Only called on a freshly created generator (InsnGen.java:844), so `&mut self`.
	pub fn set_outer_name_gen(&mut self, outer_name_gen: &'a NameGen) {
		self.outer_name_gen = Some(outer_name_gen);
	}
}

/// Java `private static boolean isBothClassesInOneTopClass(ClassInfo useCls, ClassInfo extClsInfo)`.
fn is_both_classes_in_one_top_class(root: &RootNode, use_cls: ClassInfoId, ext_cls_info: ClassInfoId) -> bool {
	let a = ClassInfo::get_top_parent_class(root, use_cls);
	let b = ClassInfo::get_top_parent_class(root, ext_cls_info);
	if let Some(a) = a {
		return ClassInfo::java_equals(root, a, b);
	}
	// useCls - is a top class
	ClassInfo::java_equals(root, use_cls, b)
}

/// Java `private static boolean isClassInnerFor(ClassInfo inner, ClassInfo parent)`.
fn is_class_inner_for(root: &RootNode, inner: ClassInfoId, parent: ClassInfoId) -> bool {
	if ClassInfo::is_inner(root, inner) {
		let p = ClassInfo::get_parent_class(root, inner).expect("NPE: getParentClass()");
		// `Objects.equals(p, parent)` with non-null `p` → `p.equals(parent)`.
		return ClassInfo::java_equals(root, p, Some(parent)) || is_class_inner_for(root, p, parent);
	}
	false
}

/// Java `private static boolean checkInnerCollision(RootNode root, @Nullable ClassInfo useCls,
/// ClassInfo searchCls)`.
fn check_inner_collision(root: &RootNode, use_cls: Option<ClassInfoId>, search_cls: ClassInfoId) -> bool {
	let Some(use_cls) = use_cls else {
		return false;
	};
	let short_name = ClassInfo::get_alias_short_name(root, search_cls);
	if ClassInfo::get_alias_short_name(root, use_cls) == short_name {
		return true;
	}
	let class_node = root.resolve_class_class_info(use_cls);
	if let Some(class_node) = class_node {
		for inner in ClassNode::get_inner_classes(root, class_node) {
			if ClassNode::get_short_name(root, *inner) == short_name
				&& ClassNode::get_full_name(root, *inner) != ClassInfo::get_alias_full_name(root, search_cls)
			{
				return true;
			}
		}
	}
	check_inner_collision(root, ClassInfo::get_parent_class(root, use_cls), search_cls)
}

/// Check if class with same name exists in current package
///
/// Java `private static boolean checkInPackageCollision(RootNode root, ClassInfo useCls, ClassInfo searchCls)`.
fn check_in_package_collision(root: &RootNode, use_cls: ClassInfoId, search_cls: ClassInfoId) -> bool {
	let current_pkg = ClassInfo::get_alias_pkg(root, use_cls);
	if str_equals(&current_pkg, &ClassInfo::get_alias_pkg(root, search_cls)) {
		// search class already from current package
		return false;
	}
	let short_name = ClassInfo::get_alias_short_name(root, search_cls);
	let mut sb = JStrBuilder::new();
	sb.append(current_pkg.as_ref().expect("NPE: currentPkg"))
		.append_char(b'.' as u16)
		.append(&short_name);
	// JAVA: root.getClsp() (RootNode::get_clsp panics with NPE when unset)
	root.get_clsp().is_cls_known(&sb.build())
}

/// Java `private static void addClassUsageInfo(ICodeWriter code, ClassNode cls)`.
fn add_class_usage_info(root: &RootNode, code: &mut dyn ICodeWriter, cls: ClassId) {
	let deps = ClassNode::get_dependencies(root, cls);
	code.start_line_string(&JStr::from("// deps - ")).add_string(&JStr::from(deps.len().to_string()));
	for dep_cls in deps {
		code.start_line_string(&JStr::from("//  "))
			.add_string(&ClassInfo::get_full_name(root, ClassNode::get_class_info(root, *dep_cls)));
	}
	let use_in = ClassNode::get_use_in(root, cls);
	code.start_line_string(&JStr::from("// use in - ")).add_string(&JStr::from(use_in.len().to_string()));
	for use_cls in use_in {
		code.start_line_string(&JStr::from("//  "))
			.add_string(&ClassInfo::get_full_name(root, ClassNode::get_class_info(root, *use_cls)));
	}
	let use_in_mths = ClassNode::get_use_in_mth(root, cls);
	code.start_line_string(&JStr::from("// use in methods - "))
		.add_string(&JStr::from(use_in_mths.len().to_string()));
	for use_mth in use_in_mths {
		code.start_line_string(&JStr::from("//  ")).add_string(&MethodNode::to_jstring(root, *use_mth));
	}
}

/// Java `static void addMthUsageInfo(ICodeWriter code, MethodNode mth)` (package-private).
pub(crate) fn add_mth_usage_info(root: &RootNode, code: &mut dyn ICodeWriter, mth: MethodId) {
	let use_in_mths = MethodNode::get_use_in(root, mth);
	code.start_line_string(&JStr::from("// use in methods - "))
		.add_string(&JStr::from(use_in_mths.len().to_string()));
	for use_mth in use_in_mths {
		code.start_line_string(&JStr::from("//  ")).add_string(&MethodNode::to_jstring(root, *use_mth));
	}
}

/// Java `private static void addFieldUsageInfo(ICodeWriter code, FieldNode fieldNode)`.
fn add_field_usage_info(root: &RootNode, code: &mut dyn ICodeWriter, field_node: FieldId) {
	let use_in_mths = FieldNode::get_use_in(root, field_node);
	code.start_line_string(&JStr::from("// use in methods - "))
		.add_string(&JStr::from(use_in_mths.len().to_string()));
	for use_mth in use_in_mths {
		code.start_line_string(&JStr::from("//  ")).add_string(&MethodNode::to_jstring(root, *use_mth));
	}
}

/// The `LiteralArg.getLiteral()` of `EncodedValueUtils.convertToConstValue(encodedValue)` when that
/// result is a `LiteralArg` (NULL, BOOLEAN, BYTE, SHORT, CHAR, INT, LONG, FLOAT, DOUBLE), `None`
/// for its String / ArgType / null results. Same values and same unboxing failures as
/// `encoded_value_utils::convert_to_const_value`, without allocating the arg in a method body
/// (`addField` runs at class scope; see the call site).
fn const_value_literal(encoded_value: &EncodedValue) -> Option<i64> {
	let value = encoded_value.get_value();
	match encoded_value.get_type() {
		EncodedType::ENCODED_NULL => Some(0),
		// Java `Boolean.TRUE.equals(value)`: false for any non-Boolean payload.
		EncodedType::ENCODED_BOOLEAN => Some(if matches!(value, EncodedVal::Bool(true)) { 1 } else { 0 }),
		EncodedType::ENCODED_BYTE => match value {
			EncodedVal::Byte(v) => Some(*v as i64),
			EncodedVal::Null => panic!("NPE: (Byte) null unboxed"),
			_ => panic!("ClassCastException: EncodedValue value is not a Byte"),
		},
		EncodedType::ENCODED_SHORT => match value {
			EncodedVal::Short(v) => Some(*v as i64),
			EncodedVal::Null => panic!("NPE: (Short) null unboxed"),
			_ => panic!("ClassCastException: EncodedValue value is not a Short"),
		},
		EncodedType::ENCODED_CHAR => match value {
			EncodedVal::Char(v) => Some(*v as i64),
			EncodedVal::Null => panic!("NPE: (Character) null unboxed"),
			_ => panic!("ClassCastException: EncodedValue value is not a Character"),
		},
		EncodedType::ENCODED_INT => match value {
			EncodedVal::Int(v) => Some(*v as i64),
			EncodedVal::Null => panic!("NPE: (Integer) null unboxed"),
			_ => panic!("ClassCastException: EncodedValue value is not an Integer"),
		},
		EncodedType::ENCODED_LONG => match value {
			EncodedVal::Long(v) => Some(*v),
			EncodedVal::Null => panic!("NPE: (Long) null unboxed"),
			_ => panic!("ClassCastException: EncodedValue value is not a Long"),
		},
		// Java `Float.floatToIntBits` (canonical NaN), widened to long with sign extension.
		EncodedType::ENCODED_FLOAT => match value {
			EncodedVal::Float(v) => Some((if v.is_nan() { 0x7fc0_0000i32 } else { v.to_bits() as i32 }) as i64),
			EncodedVal::Null => panic!("NPE: (Float) null unboxed"),
			_ => panic!("ClassCastException: EncodedValue value is not a Float"),
		},
		// Java `Double.doubleToLongBits` (canonical NaN).
		EncodedType::ENCODED_DOUBLE => match value {
			EncodedVal::Double(v) => Some(if v.is_nan() { 0x7ff8_0000_0000_0000i64 } else { v.to_bits() as i64 }),
			EncodedVal::Null => panic!("NPE: (Double) null unboxed"),
			_ => panic!("ClassCastException: EncodedValue value is not a Double"),
		},
		_ => None,
	}
}
