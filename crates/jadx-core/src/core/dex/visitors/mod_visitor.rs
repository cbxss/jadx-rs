// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/ModVisitor.java

//! Visitor for modify method instructions
//! (remove, replace, process exception handlers)
//!
//! Java `public class ModVisitor extends AbstractVisitor` (stateless). Static helpers are free
//! functions in this module; the private instance methods (annotation const replacement) are
//! methods on `ModVisitor` taking `&self` as in Java.

use jadx_input_api::api::plugins::input::data::annotations::annotation_visibility::AnnotationVisibility;
use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;
use jadx_input_api::api::plugins::input::data::attributes::types::annotation_method_params_attr::AnnotationMethodParamsAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::annotations_attr::AnnotationsAttr;

use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
use crate::core::dex::attributes::nodes::skip_method_args_attr::SkipMethodArgsAttr;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::code_var::CodeVar;
use crate::core::dex::instructions::args::insn_arg::{self, InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::literal_arg::{self, LiteralArg};
use crate::core::dex::instructions::args::named_arg::NamedArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::args::ssa_var::SSAVar;
use crate::core::dex::instructions::const_class_node::ConstClassNode;
use crate::core::dex::instructions::const_string_node::ConstStringNode;
use crate::core::dex::instructions::fill_array_insn::FillArrayInsn;
use crate::core::dex::instructions::filled_new_array_node::FilledNewArrayNode;
use crate::core::dex::instructions::if_node::IfNode;
use crate::core::dex::instructions::if_op::IfOp;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::mods::ternary_insn::TernaryInsn;
use crate::core::dex::instructions::new_array_node::NewArrayNode;
use crate::core::dex::instructions::switch_insn::{SwitchInsn, SwitchKey};
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::i_field_info_ref::FieldInfoRef;
use crate::core::dex::nodes::i_method_details::MethodDetails;
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::regions::conditions::if_condition;
use crate::core::dex::trycatch::exc_handler_attr::ExcHandlerAttr;
use crate::core::dex::trycatch::exception_handler::ExceptionHandler;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::dex::visitors::typeinference::type_compare_enum::TypeCompareEnum;
use crate::core::utils::block_utils;
use crate::core::utils::encoded_value_utils::ConstValue;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::insn_remover::{self, InsnRemover};
use crate::core::utils::insn_utils;
use crate::core::utils::list_utils::all_match;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, ArgId, BlockId, ClassId, FieldId, InsnId, MethodId, Shared};
use crate::java::exceptions::{throw, JavaThrowable};
use crate::java::{JList, JResult, JStr, JStrBuilder, JavaBoxed};

/// Java annotation on the class:
/// `@JadxVisitor(name = "ModVisitor", desc = "Modify method instructions",
/// runBefore = { CodeShrinkVisitor.class, ProcessVariables.class })`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runBefore = { CodeShrinkVisitor.class, ProcessVariables.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.shrink.CodeShrinkVisitor"),
		crate::java::JClass::of("jadx.core.dex.visitors.regions.variables.ProcessVariables"),
	];
	JadxVisitor::new(JStr::from("ModVisitor"), JStr::from("Modify method instructions"))
		.with_run_before(RUN_BEFORE)
}

// JAVA: private static final Logger LOG = LoggerFactory.getLogger(ModVisitor.class);
// → `tracing::warn!` at the use site.

/// Java `private static final long DOUBLE_TO_BITS = Double.doubleToLongBits(1);`
const DOUBLE_TO_BITS: i64 = 0x3FF0_0000_0000_0000;
/// Java `private static final long FLOAT_TO_BITS = Float.floatToIntBits(1);` (int widened to long)
const FLOAT_TO_BITS: i64 = 0x3F80_0000;

/// Java `public class ModVisitor extends AbstractVisitor` (stateless).
pub struct ModVisitor;

impl ModVisitor {
	/// Implicit default constructor.
	pub fn new() -> ModVisitor {
		ModVisitor
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		self.get_name()
	}
}

crate::java_object!(ModVisitor, "jadx.core.dex.visitors.ModVisitor");

impl Default for ModVisitor {
	fn default() -> Self {
		Self::new()
	}
}

impl IDexTreeVisitor for ModVisitor {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("ModVisitor")
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		Ok(())
	}

	/// Java `@Override public boolean visit(ClassNode cls) throws JadxException`.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		self.replace_const_in_annotations(&mut *cx.root, cls);
		Ok(true)
	}

	/// Java `@Override public void visit(MethodNode mth)` (no checked exception; wrapped in `Ok`).
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		if MethodNode::is_no_code(&*cx.root, mth) {
			return Ok(());
		}
		let mut remover = InsnRemover::new_method_node(mth);
		{
			jadx_java::jframe!("jadx.core.dex.visitors.ModVisitor", "visit", "ModVisitor.java", 96; "replaceStep");
			replace_step(cx, mth, &mut remover);
		}
		remove_step(cx, mth, &mut remover);
		iterative_remove_step(cx, mth);
		Ok(())
	}
}

/// Java `(LiteralArg) arg`: same `ArgId`, kind checked like the JVM cast.
fn cast_to_literal(cx: &Ctx<'_>, arg: ArgId) -> ArgId {
	match cx.body().args[arg].kind {
		InsnArgKind::LiteralArg(..) => arg,
		_ => panic!("ClassCastException: InsnArg cannot be cast to LiteralArg"),
	}
}

/// Java `private static void replaceStep(MethodNode mth, InsnRemover remover)`.
fn replace_step(cx: &mut Ctx<'_>, mth: MethodId, remover: &mut InsnRemover) {
	let parent_class: ClassId = MethodNode::get_parent_class(&*cx.root, mth);
	// Java for-each over mth.getBasicBlocks(): the block list is not modified by the body.
	let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
	for block in blocks {
		remover.set_block(block);
		// Java: List<InsnNode> insnsList = block.getInstructions(); (live list, re-read each step)
		let size = BlockNode::get_instructions(cx, block).len() as i32;
		let mut i: i32 = 0;
		while i < size {
			let insn: InsnId = BlockNode::get_instructions(cx, block)[i as usize];
			match InsnNode::get_type(cx, insn) {
				InsnType::CONSTRUCTOR => {
					// Java: (ConstructorInsn) insn — same InsnId
					jadx_java::jframe!("jadx.core.dex.visitors.ModVisitor", "replaceStep", "ModVisitor.java", 111; "processAnonymousConstructor");
					process_anonymous_constructor(cx, mth, insn);
				}

				InsnType::CONST | InsnType::CONST_STR | InsnType::CONST_CLASS => {
					replace_const(cx, mth, parent_class, block, i, insn);
				}

				InsnType::SWITCH => {
					// Java: (SwitchInsn) insn — same InsnId
					replace_const_keys(cx, mth, parent_class, insn);
				}

				InsnType::NEW_ARRAY => {
					// replace with filled array if 'fill-array' is next instruction
					// Java: NewArrayNode newArrInsn = (NewArrayNode) insn;
					let new_arr_insn = insn;
					let result = InsnNode::get_result(cx, insn).expect("NPE: insn.getResult()");
					let next_insn = get_first_use_skip_move(cx, result);
					if let Some(next_insn) = next_insn {
						if InsnNode::get_type(cx, next_insn) == InsnType::FILL_ARRAY {
							// Java: FillArrayInsn fillArrInsn = (FillArrayInsn) nextInsn;
							let fill_arr_insn = next_insn;
							if check_arr_sizes(cx, mth, new_arr_insn, fill_arr_insn) {
								let filled_arr = make_filled_array_insn(cx, mth, new_arr_insn, fill_arr_insn);
								block_utils::replace_insn_method_node_block_node_int_insn_node(cx, mth, block, i, filled_arr);
								remover.add_and_unbind(cx, next_insn);
							}
						}
					}
				}

				InsnType::MOVE_EXCEPTION => {
					process_move_exception(cx, mth, block, insn, remover);
				}

				InsnType::ARITH => {
					// Java: (ArithNode) insn — same InsnId
					process_arith(cx, mth, parent_class, insn);
				}

				InsnType::CMP_L | InsnType::CMP_G => {
					inline_cmp_insns(cx, mth, block, i, insn, remover);
				}

				InsnType::CHECK_CAST => {
					// Java: (IndexInsnNode) insn — same InsnId
					jadx_java::jframe!("jadx.core.dex.visitors.ModVisitor", "replaceStep", "ModVisitor.java", 152; "removeCheckCast");
					remove_check_cast(cx, mth, block, i, insn);
				}

				InsnType::CAST => {
					fix_primitive_cast(cx, mth, block, i, insn);
				}

				InsnType::IPUT | InsnType::IGET => {
					// Java: (IndexInsnNode) insn — same InsnId
					fix_field_usage(cx, mth, insn);
				}

				_ => {}
			}
			i = i.wrapping_add(1);
		}
		remover.perform(cx);
	}
}

/// If field is not visible from use site => cast to origin class
///
/// Java `private static void fixFieldUsage(MethodNode mth, IndexInsnNode insn)`.
fn fix_field_usage(cx: &mut Ctx<'_>, mth: MethodId, insn: InsnId) {
	let instance_arg: ArgId =
		InsnNode::get_arg(cx, insn, if InsnNode::get_type(cx, insn) == InsnType::IGET { 0 } else { 1 });
	if cx.body().args[instance_arg].contains_a_flag(AFlag::SUPER) {
		return;
	}
	if InsnArg::is_insn_wrap(cx, instance_arg)
		&& InsnNode::get_type(cx, InsnWrapArg::get_wrap_insn(cx, instance_arg)) == InsnType::CAST
	{
		return;
	}
	// Java: FieldInfo fieldInfo = (FieldInfo) insn.getIndex();
	let field_info = match IndexInsnNode::get_index(cx, insn) {
		InsnIndex::Field(f) => *f,
		InsnIndex::Type(_) => panic!("ClassCastException: ArgType cannot be cast to FieldInfo"),
	};
	let cls_type: ArgType = ClassInfo::get_type(&*cx.root, FieldInfo::get_decl_class(&*cx.root, field_info));
	let instance_type: Option<ArgType> = InsnArg::get_type(cx, instance_arg);
	// Java: Objects.equals(clsType, instanceType) — clsType.equals(instanceType) (receiver kept)
	if instance_type.as_ref().is_some_and(|t| cls_type == *t) {
		// cast not needed
		return;
	}

	let field_node: Option<FieldId> = cx.root.resolve_field(field_info);
	match field_node {
		None => {
			// unknown field
			let instance_type_ref = instance_type.as_ref().expect("NPE: instanceArg.getType()");
			let type_compare = cx.root.get_type_compare();
			let result: TypeCompareEnum =
				type_compare.get_ref().compare_types_arg_type_arg_type(&*cx.root, instance_type_ref, &cls_type);
			if result.is_equal()
				|| (result == TypeCompareEnum::NARROW_BY_GENERIC && !instance_type_ref.is_generic_type())
			{
				return;
			}
		}
		Some(field_node) => {
			if is_field_visible_in_method(&*cx.root, field_node, mth) {
				return;
			}
		}
	}
	// insert cast
	let cast_insn: InsnId = IndexInsnNode::new(cx, InsnType::CAST, InsnIndex::Type(cls_type.clone()), 1);
	let dup = InsnArg::duplicate(cx, instance_arg);
	InsnNode::add_arg(cx, cast_insn, dup);
	cx.body_mut().insns[cast_insn].add_a_flag(AFlag::SYNTHETIC);
	cx.body_mut().insns[cast_insn].add_a_flag(AFlag::EXPLICIT_CAST);

	let cast_arg: ArgId = insn_arg::wrap_insn_into_arg(cx, cast_insn);
	InsnArg::set_type(cx, cast_arg, Some(cls_type));
	InsnNode::replace_arg(cx, insn, instance_arg, cast_arg);
	insn_remover::unbind_arg_usage(cx, Some(mth), instance_arg);
}

/// Java `private static boolean isFieldVisibleInMethod(FieldNode field, MethodNode mth)`.
fn is_field_visible_in_method(root: &RootNode, field: FieldId, mth: MethodId) -> bool {
	let access_flags = FieldNode::get_access_flags(root, field);
	if access_flags.is_public() {
		return true;
	}
	let use_cls: ClassId = MethodNode::get_parent_class(root, mth);
	let field_cls: ClassId = FieldNode::get_parent_class(root, field);
	let same_scope =
		ClassNode::java_equals(root, use_cls, field_cls) && !MethodNode::get_access_flags(root, mth).is_static();
	if same_scope {
		return true;
	}
	if access_flags.is_private() {
		return false;
	}
	// package-private or protected
	if ClassInfo::get_package(root, ClassNode::get_class_info(root, use_cls))
		== ClassInfo::get_package(root, ClassNode::get_class_info(root, field_cls))
	{
		// same package
		return true;
	}
	if access_flags.is_package_private() {
		return false;
	}
	// protected
	let type_compare = root.get_type_compare();
	let result: TypeCompareEnum = type_compare.get_ref().compare_types_class_node_class_node(root, use_cls, field_cls);
	result == TypeCompareEnum::NARROW // true if use class is subclass of field class
}

/// Java `private static void replaceConstKeys(MethodNode mth, ClassNode parentClass, SwitchInsn insn)`.
fn replace_const_keys(cx: &mut Ctx<'_>, mth: MethodId, parent_class: ClassId, insn: InsnId) {
	// Java: int[] keys = insn.getKeys(); (array of the switch data, not modified by modifyKey)
	let keys: Vec<i32> = SwitchInsn::get_keys(cx, insn).to_vec();
	let len = keys.len() as i32;
	let mut k: i32 = 0;
	while k < len {
		let f: Option<FieldInfoRef> =
			ClassNode::get_const_field_object(&mut *cx.root, parent_class, &JavaBoxed::Integer(keys[k as usize]));
		if let Some(f) = f {
			SwitchInsn::modify_key(cx, insn, k, SwitchKey::Field(f));
			add_field_usage(&mut *cx.root, f, mth);
		}
		k = k.wrapping_add(1);
	}
}

/// Java `private static void fixPrimitiveCast(MethodNode mth, BlockNode block, int i, InsnNode insn)`.
fn fix_primitive_cast(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId, i: i32, insn: InsnId) {
	// replace boolean to (byte/char/short/long/double/float) cast with ternary
	let cast_arg: ArgId = InsnNode::get_arg(cx, insn, 0);
	// Java: castArg.getType() == ArgType.BOOLEAN (identity)
	if InsnArg::get_type(cx, cast_arg).is_some_and(|t| t.same(&arg_type::BOOLEAN)) {
		let result = InsnNode::get_result(cx, insn).expect("NPE: insn.getResult()");
		let type_: ArgType = RegisterArg::get_type(cx, result);
		if type_.is_primitive() {
			let ternary = make_boolean_convert_insn(cx, Some(result), cast_arg, &type_);
			block_utils::replace_insn_method_node_block_node_int_insn_node(cx, mth, block, i, ternary);
		}
	}
}

/// Java `public static TernaryInsn makeBooleanConvertInsn(RegisterArg result, InsnArg castArg,
/// ArgType type)`. `result` is passed through to the `TernaryInsn` constructor (nullable there).
pub fn make_boolean_convert_insn(cx: &mut Ctx<'_>, result: Option<ArgId>, cast_arg: ArgId, type_: &ArgType) -> InsnId {
	let zero: ArgId = literal_arg::make(cx, 0, Some(type_.clone()));
	let mut lit_val: i64 = 1;
	// Java: type == ArgType.DOUBLE / ArgType.FLOAT (identity)
	if type_.same(&arg_type::DOUBLE) {
		lit_val = DOUBLE_TO_BITS;
	} else if type_.same(&arg_type::FLOAT) {
		lit_val = FLOAT_TO_BITS;
	}
	let one: ArgId = literal_arg::make(cx, lit_val, Some(type_.clone()));

	let lit_true = literal_arg::lit_true(cx);
	let if_node: InsnId = IfNode::new_if_op_int_insn_arg_insn_arg(cx, IfOp::EQ, -1, cast_arg, lit_true);
	let condition = if_condition::from_if_node(cx, if_node);
	TernaryInsn::new_if_condition_register_arg_insn_arg_insn_arg(cx, condition, result, one, zero)
}

/// Java `ClassNode` / `FieldNode` / `MethodNode` passed as `AttrNode` to
/// `replaceConstsInAnnotationForAttrNode` (root arena nodes, resolved on use).
#[derive(Clone, Copy)]
enum AnnotatedNode {
	Cls(ClassId),
	Fld(FieldId),
	Mth(MethodId),
}

impl ModVisitor {
	/// Java `private void replaceConstInAnnotations(ClassNode cls)`.
	fn replace_const_in_annotations(&self, root: &mut RootNode, cls: ClassId) {
		if root.get_args().is_replace_consts() {
			self.replace_consts_in_annotation_for_attr_node(root, cls, AnnotatedNode::Cls(cls));
			// Java: cls.getFields().forEach(...) — the list is not modified by the body
			let fields: Vec<FieldId> = ClassNode::get_fields(root, cls).to_vec();
			for f in fields {
				self.replace_consts_in_annotation_for_attr_node(root, cls, AnnotatedNode::Fld(f));
			}
			// Java: cls.getMethods().forEach(...) — the list is not modified by the body
			let methods: Vec<MethodId> = ClassNode::get_methods(root, cls).to_vec();
			for m in methods {
				self.replace_consts_in_annotation_for_attr_node(root, cls, AnnotatedNode::Mth(m));
				self.replace_consts_in_annotation_for_method_params_attr(root, cls, m);
			}
		}
	}

	/// Java `private void replaceConstsInAnnotationForMethodParamsAttr(ClassNode cls, MethodNode m)`.
	fn replace_consts_in_annotation_for_method_params_attr(&self, root: &mut RootNode, cls: ClassId, m: MethodId) {
		let params_annotation: Option<AttrRef<AnnotationMethodParamsAttr>> =
			root.arenas.methods[m].get::<AnnotationMethodParamsAttr>(&jadx_attr_type::ANNOTATION_MTH_PARAMETERS);
		let Some(params_annotation) = params_annotation else {
			return;
		};
		// Java: paramsAnnotation.getParamList().forEach(...) — guard not held across the calls
		let param_list: Vec<Option<AttrRef<AnnotationsAttr>>> = params_annotation.get().get_param_list().to_vec();
		for annotations_list in param_list {
			self.replace_consts_in_annotations_attr(root, cls, annotations_list);
		}
	}

	/// Java `private void replaceConstsInAnnotationForAttrNode(ClassNode parentCls, AttrNode attrNode)`.
	fn replace_consts_in_annotation_for_attr_node(&self, root: &mut RootNode, parent_cls: ClassId, attr_node: AnnotatedNode) {
		let annotations_list: Option<AttrRef<AnnotationsAttr>> = match attr_node {
			AnnotatedNode::Cls(c) => root.arenas.classes[c].get::<AnnotationsAttr>(&jadx_attr_type::ANNOTATION_LIST),
			AnnotatedNode::Fld(f) => root.arenas.fields[f].get::<AnnotationsAttr>(&jadx_attr_type::ANNOTATION_LIST),
			AnnotatedNode::Mth(m) => root.arenas.methods[m].get::<AnnotationsAttr>(&jadx_attr_type::ANNOTATION_LIST),
		};
		self.replace_consts_in_annotations_attr(root, parent_cls, annotations_list);
	}

	/// Java `private void replaceConstsInAnnotationsAttr(ClassNode parentCls, AnnotationsAttr annotationsList)`.
	fn replace_consts_in_annotations_attr(
		&self,
		root: &mut RootNode,
		parent_cls: ClassId,
		annotations_list: Option<AttrRef<AnnotationsAttr>>,
	) {
		let Some(annotations_list) = annotations_list else {
			return;
		};
		// Java: for (IAnnotation annotation : annotationsList.getAll()) — the collection is not
		// modified by the body; the guard is not held across the calls.
		let all: Vec<Shared<dyn IAnnotation>> = annotations_list.get().get_all().cloned().collect();
		for annotation in all {
			if annotation.get().get_visibility() == Some(AnnotationVisibility::SYSTEM) {
				continue;
			}
			self.replace_annotation_values(root, parent_cls, &annotation);
		}
	}

	/// Java loop shared by `replaceConstsInAnnotationsAttr` and `replaceConstValue`:
	/// `for (Map.Entry<String, EncodedValue> entry : annotation.getValues().entrySet())
	/// { entry.setValue(replaceConstValue(parentCls, entry.getValue())); }`.
	/// Mutates the annotation's internal map through `get_values_mut` (resolved question 1).
	/// guide_gaps / cross-file: `IAnnotation` (and `JadxAnnotation`) need the `_mut` twin
	/// `fn get_values_mut(&mut self) -> &mut LinkedHashMap<JStr, EncodedValue>` for `entry.setValue`.
	fn replace_annotation_values(&self, root: &mut RootNode, parent_cls: ClassId, annotation: &Shared<dyn IAnnotation>) {
		let mut guard = annotation.get();
		for (_key, value) in guard.get_values_mut().iter_mut() {
			let new_value = self.replace_const_value(root, parent_cls, value);
			*value = new_value;
		}
	}

	/// Java `@SuppressWarnings("unchecked") private EncodedValue replaceConstValue(ClassNode
	/// parentCls, EncodedValue encodedValue)`. `EncodedValue` is a value type: returning
	/// `encodedValue` returns a copy.
	fn replace_const_value(&self, root: &mut RootNode, parent_cls: ClassId, encoded_value: &EncodedValue) -> EncodedValue {
		if encoded_value.get_type() == EncodedType::ENCODED_ANNOTATION {
			// Java: IAnnotation annotation = (IAnnotation) encodedValue.getValue();
			let annotation: Shared<dyn IAnnotation> = match encoded_value.get_value() {
				EncodedVal::Annotation(a) => a.clone(),
				_ => panic!("ClassCastException: value cannot be cast to IAnnotation"),
			};
			self.replace_annotation_values(root, parent_cls, &annotation);
			return encoded_value.clone();
		}
		if encoded_value.get_type() == EncodedType::ENCODED_ARRAY {
			// Java: List<EncodedValue> listVal = (List<EncodedValue>) encodedValue.getValue();
			// Java replaces the elements in place and wraps the same list in a new EncodedValue.
			// EncodedVal::Array owns its Vec (EncodedValue clones deep-copy it), so the list cannot be
			// aliased in Rust and building the new list from a copy is unobservable.
			let mut list_val: Vec<EncodedValue> = match encoded_value.get_value() {
				EncodedVal::Array(l) => l.clone(),
				_ => panic!("ClassCastException: value cannot be cast to List"),
			};
			if !list_val.is_empty() {
				// Java: listVal.replaceAll(v -> replaceConstValue(parentCls, v));
				for v in list_val.iter_mut() {
					let new_v = self.replace_const_value(root, parent_cls, v);
					*v = new_v;
				}
			}
			return EncodedValue::new(EncodedType::ENCODED_ARRAY, EncodedVal::Array(list_val));
		}
		// Java: IFieldInfoRef constField = parentCls.getConstField(encodedValue.getValue());
		let const_field: Option<FieldInfoRef> = match encoded_val_as_boxed(encoded_value.get_value()) {
			Some(boxed) => ClassNode::get_const_field_object(root, parent_cls, &boxed),
			None => {
				if matches!(encoded_value.get_value(), EncodedVal::Null) {
					// JAVA: ConstStorage.getConstField(cls, null, true): after the replaceEnabled check,
					// ValueStorage.contains(null) reaches ConcurrentHashMap.containsKey(null) → NPE.
					if root.get_const_values().is_replace_enabled() {
						panic!("NPE: ConcurrentHashMap.containsKey(null)");
					}
					None
				} else {
					// JAVA: IFieldRef / IMethodRef / IMethodProto / IMethodHandle payloads: ConstStorage
					// keys are only boxed primitives and Strings (JavaBoxed, from
					// CollectConstValues.getFieldConstValue / resource ids), so no key equals them and
					// getConstField returns null without side effects (not an Integer: no resource lookup).
					None
				}
			}
		};
		if let Some(const_field) = const_field {
			// JAVA: new EncodedValue(EncodedType.ENCODED_FIELD, constField.getFieldInfo()) -- the core
			// FieldInfo is carried as `EncodedVal::CoreFieldInfo` (raw `FieldInfoId` index).
			let field_info = const_field.get_field_info(root);
			return EncodedValue::new(EncodedType::ENCODED_FIELD, EncodedVal::CoreFieldInfo(field_info.0));
		}
		encoded_value.clone()
	}
}

/// Java passes `encodedValue.getValue()` (an `Object`) to `ClassNode.getConstField(Object)`:
/// boxed primitives and `String`s (incl. `ENCODED_TYPE`, a `String` in Java) as `JavaBoxed`.
/// `None` for payloads that are not boxed primitives/strings.
fn encoded_val_as_boxed(value: &EncodedVal) -> Option<JavaBoxed> {
	match value {
		EncodedVal::Bool(v) => Some(JavaBoxed::Boolean(*v)),
		EncodedVal::Byte(v) => Some(JavaBoxed::Byte(*v)),
		EncodedVal::Short(v) => Some(JavaBoxed::Short(*v)),
		EncodedVal::Char(v) => Some(JavaBoxed::Character(*v)),
		EncodedVal::Int(v) => Some(JavaBoxed::Integer(*v)),
		EncodedVal::Long(v) => Some(JavaBoxed::Long(*v)),
		EncodedVal::Float(v) => Some(JavaBoxed::Float(*v)),
		EncodedVal::Double(v) => Some(JavaBoxed::Double(*v)),
		EncodedVal::String(s) => Some(JavaBoxed::String(s.clone())),
		EncodedVal::Type(s) => Some(JavaBoxed::String(s.clone())),
		_ => None,
	}
}

/// Java `private static void replaceConst(MethodNode mth, ClassNode parentClass, BlockNode block,
/// int i, InsnNode insn)`.
fn replace_const(cx: &mut Ctx<'_>, mth: MethodId, parent_class: ClassId, block: BlockId, i: i32, insn: InsnId) {
	let f: Option<FieldInfoRef>;
	if InsnNode::get_type(cx, insn) == InsnType::CONST_STR {
		// Java: String s = ((ConstStringNode) insn).getString();
		let s: Option<JStr> = ConstStringNode::get_string(cx, insn);
		// JAVA: parentClass.getConstField(null) finds no ConstStorage key -> null.
		f = match s {
			Some(s) => ClassNode::get_const_field_object(&mut *cx.root, parent_class, &JavaBoxed::String(s)),
			None => None,
		};
	} else if InsnNode::get_type(cx, insn) == InsnType::CONST_CLASS {
		// Java: ArgType t = ((ConstClassNode) insn).getClsType(); f = parentClass.getConstField(t);
		let _t: ArgType = ConstClassNode::get_cls_type(cx, insn);
		// JAVA: getConstField(ArgType) — ConstStorage keys are JavaBoxed (boxed primitives / String
		// from CollectConstValues.getFieldConstValue, Integer resource ids); an ArgType never equals
		// a key and is not an Integer (no resource lookup), so Java always gets null here.
		// guide_gaps: JavaBoxed has no ArgType variant; the outcome is ported, not the lookup.
		f = None;
	} else {
		let lit = cast_to_literal(cx, InsnNode::get_arg(cx, insn, 0));
		f = ClassNode::get_const_field_by_literal_arg(cx, parent_class, lit);
	}
	if let Some(f) = f {
		let field_info = f.get_field_info(&*cx.root);
		let inode: InsnId = IndexInsnNode::new(cx, InsnType::SGET, InsnIndex::Field(field_info), 0);
		let res = InsnNode::get_result(cx, insn);
		InsnNode::set_result(cx, inode, res);
		block_utils::replace_insn_method_node_block_node_int_insn_node(cx, mth, block, i, inode);
		add_field_usage(&mut *cx.root, f, mth);
	}
}

/// Java `private static void processArith(MethodNode mth, ClassNode parentClass, ArithNode arithNode)`.
fn process_arith(cx: &mut Ctx<'_>, mth: MethodId, parent_class: ClassId, arith_node: InsnId) {
	if InsnNode::get_args_count(cx, arith_node) != 2 {
		let mut msg = JStrBuilder::new();
		msg.append_str("Invalid args count in insn: ");
		msg.append(&InsnNode::to_jstring(cx, arith_node));
		throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
	}
	let lit_arg: ArgId = InsnNode::get_arg(cx, arith_node, 1);
	if InsnArg::is_literal(cx, lit_arg) {
		// Java: (LiteralArg) litArg — same ArgId; isLiteral() checked the kind
		let f: Option<FieldInfoRef> = ClassNode::get_const_field_by_literal_arg(cx, parent_class, lit_arg);
		if let Some(f) = f {
			let field_info = f.get_field_info(&*cx.root);
			let f_get: InsnId = IndexInsnNode::new(cx, InsnType::SGET, InsnIndex::Field(field_info), 0);
			let wrapped = insn_arg::wrap_arg(cx, f_get);
			if InsnNode::replace_arg(cx, arith_node, lit_arg, wrapped) {
				add_field_usage(&mut *cx.root, f, mth);
			}
		}
	}
}

/// Inline CMP instructions into 'if' to help conditions merging
///
/// Java `private static void inlineCMPInsns(MethodNode mth, BlockNode block, int i, InsnNode insn,
/// InsnRemover remover)`.
fn inline_cmp_insns(cx: &mut Ctx<'_>, mth: MethodId, _block: BlockId, _i: i32, insn: InsnId, remover: &mut InsnRemover) {
	let res_arg: ArgId = InsnNode::get_result(cx, insn).expect("NPE: insn.getResult()");
	let s_var = RegisterArg::get_s_var(cx, res_arg).expect("NPE: resArg.getSVar()");
	let all_if = {
		let cx_ref: &Ctx<'_> = cx;
		let use_list: &JList<ArgId> = SSAVar::get_use_list(cx_ref, s_var);
		all_match(use_list.iter(), |use_: &ArgId| {
			insn_utils::is_insn_type(cx_ref, InsnArg::get_parent_insn(cx_ref, *use_), InsnType::IF)
		})
	};
	if all_if {
		// Java: for (RegisterArg useArg : new ArrayList<>(useList))
		let use_list_copy: Vec<ArgId> = SSAVar::get_use_list(cx, s_var).to_vec();
		for use_arg in use_list_copy {
			let use_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, use_arg);
			if let Some(use_insn) = use_insn {
				let copy = InsnNode::copy_without_result(cx, insn);
				let wrap_arg: ArgId = insn_arg::wrap_insn_into_arg(cx, copy);
				if !InsnNode::replace_arg(cx, use_insn, use_arg, wrap_arg) {
					let mut msg = JStrBuilder::new();
					msg.append_str("Failed to inline CMP insn: ");
					msg.append(&InsnNode::to_jstring(cx, insn));
					msg.append_str(" into ");
					msg.append(&InsnNode::to_jstring(cx, use_insn));
					cx.root.arenas.methods[mth].notification_attr_node.add_warn_comment_string(msg.build());
					return;
				}
			}
		}
		remover.add_and_unbind(cx, insn);
	}
}

/// Java `private static boolean checkArrSizes(MethodNode mth, NewArrayNode newArrInsn,
/// FillArrayInsn fillArrInsn)`.
fn check_arr_sizes(cx: &mut Ctx<'_>, _mth: MethodId, new_arr_insn: InsnId, fill_arr_insn: InsnId) -> bool {
	let data_size: i32 = FillArrayInsn::get_size(cx, fill_arr_insn);
	let arr_size_arg: ArgId = InsnNode::get_arg(cx, new_arr_insn, 0);
	// Java: Object value = InsnUtils.getConstValueByArg(mth.root(), arrSizeArg);
	let value: Option<ConstValue> = insn_utils::get_const_value_by_arg(cx, arr_size_arg);
	if let Some(ConstValue::Literal(lit)) = value {
		let literal: i64 = LiteralArg::get_literal(cx, lit);
		// JAVA: (int) literal — narrowing keeps the low 32 bits
		return data_size == literal as i32;
	}
	false
}

/// Java `private static void removeCheckCast(MethodNode mth, BlockNode block, int i, IndexInsnNode insn)`.
fn remove_check_cast(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId, i: i32, insn: InsnId) {
	let cast_arg: ArgId = InsnNode::get_arg(cx, insn, 0);
	if InsnArg::is_zero_literal(cx, cast_arg) {
		// always keep cast for 'null'
		cx.body_mut().insns[insn].add_a_flag(AFlag::EXPLICIT_CAST);
		return;
	}
	// Java: ArgType castType = (ArgType) insn.getIndex();
	let cast_type: ArgType = IndexInsnNode::get_index_as_type(cx, insn);
	let cast_arg_type: ArgType = InsnArg::get_type(cx, cast_arg).expect("NPE: castArg.getType()");
	if !arg_type::is_cast_needed(&*cx.root, &cast_arg_type, &cast_type) {
		let result: ArgId = InsnNode::get_result(cx, insn).expect("NPE: insn.getResult()");
		let t = InsnArg::get_type(cx, cast_arg).expect("NPE: castArg.getType()");
		{
			jadx_java::jframe!("jadx.core.dex.visitors.ModVisitor", "removeCheckCast", "ModVisitor.java", 417; "setType", "getType");
			RegisterArg::set_type(cx, result, t);
		}

		let move_: InsnId = InsnNode::new_insn_type_int(cx, InsnType::MOVE, 1);
		InsnNode::set_result(cx, move_, Some(result));
		InsnNode::add_arg(cx, move_, cast_arg);
		block_utils::replace_insn_method_node_block_node_int_insn_node(cx, mth, block, i, move_);
		return;
	}
	let prev_cast: Option<InsnId> = is_cast_duplicate(cx, insn);
	if let Some(prev_cast) = prev_cast {
		// replace previous cast with move
		let move_: InsnId = InsnNode::new_insn_type_int(cx, InsnType::MOVE, 1);
		let prev_res = InsnNode::get_result(cx, prev_cast);
		InsnNode::set_result(cx, move_, prev_res);
		let prev_arg = InsnNode::get_arg(cx, prev_cast, 0);
		InsnNode::add_arg(cx, move_, prev_arg);
		block_utils::replace_insn_method_node_block_node_insn_node_insn_node(cx, mth, block, prev_cast, move_);
	}
}

/// Java `private static @Nullable InsnNode isCastDuplicate(IndexInsnNode castInsn)`.
fn is_cast_duplicate(cx: &Ctx<'_>, cast_insn: InsnId) -> Option<InsnId> {
	let arg: ArgId = InsnNode::get_arg(cx, cast_insn, 0);
	if InsnArg::is_register(cx, arg) {
		let s_var = RegisterArg::get_s_var(cx, arg);
		if let Some(s_var) = s_var {
			if SSAVar::get_use_count(cx, s_var) == 1 && !SSAVar::is_used_in_phi(cx, s_var) {
				let assign_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, SSAVar::get_assign(cx, s_var));
				if let Some(assign_insn) = assign_insn {
					if InsnNode::get_type(cx, assign_insn) == InsnType::CHECK_CAST {
						// Java: ArgType assignCastType = (ArgType) ((IndexInsnNode) assignInsn).getIndex();
						let assign_cast_type: ArgType = IndexInsnNode::get_index_as_type(cx, assign_insn);
						// Java: assignCastType.equals(castInsn.getIndex()) — ArgType.equals(Object)
						let equal = match IndexInsnNode::get_index(cx, cast_insn) {
							InsnIndex::Type(t) => assign_cast_type == *t,
							InsnIndex::Field(_) => false,
						};
						if equal {
							return Some(assign_insn);
						}
					}
				}
			}
		}
	}
	None
}

/// Remove unnecessary instructions
///
/// Java `private static void removeStep(MethodNode mth, InsnRemover remover)`.
fn remove_step(cx: &mut Ctx<'_>, mth: MethodId, remover: &mut InsnRemover) {
	let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
	for block in blocks {
		remover.set_block(block);
		// Java for-each over block.getInstructions(): removal is deferred to remover.perform()
		let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
		for insn in insns {
			match InsnNode::get_type(cx, insn) {
				InsnType::NOP | InsnType::GOTO | InsnType::NEW_INSTANCE => {
					remover.add_and_unbind(cx, insn);
				}

				_ => {
					if cx.body().insns[insn].contains_a_flag(AFlag::REMOVE) {
						remover.add_and_unbind(cx, insn);
					}
				}
			}
		}
		remover.perform(cx);
	}
}

/// Java `private static void iterativeRemoveStep(MethodNode mth)`.
fn iterative_remove_step(cx: &mut Ctx<'_>, mth: MethodId) {
	let mut changed: bool;
	loop {
		changed = false;
		let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
		for block in blocks {
			// Java for-each over block.getInstructions(); the loop breaks right after the removal
			let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
			for insn in insns {
				if InsnNode::get_type(cx, insn) == InsnType::MOVE
					&& cx.body().insns[insn].is_attr_storage_empty()
					&& is_result_arg_not_used(cx, insn)
				{
					insn_remover::remove_method_node_block_node_insn_node(cx, mth, block, insn);
					changed = true;
					break;
				}
			}
		}
		if !changed {
			break;
		}
	}
}

/// Java `private static boolean isResultArgNotUsed(InsnNode insn)`.
fn is_result_arg_not_used(cx: &Ctx<'_>, insn: InsnId) -> bool {
	let result: Option<ArgId> = InsnNode::get_result(cx, insn);
	if let Some(result) = result {
		let ssa_var = RegisterArg::get_s_var(cx, result).expect("NPE: result.getSVar()");
		return SSAVar::get_use_count(cx, ssa_var) == 0;
	}
	false
}

/// For args in anonymous constructor invoke apply:
/// - forbid inline into constructor call
/// - make variables final (compiler require this implicitly)
///
/// Java `private static void processAnonymousConstructor(MethodNode mth, ConstructorInsn co)`.
fn process_anonymous_constructor(cx: &mut Ctx<'_>, _mth: MethodId, co: InsnId) {
	let method_utils = cx.root.get_method_utils().clone();
	let call_mth_details: Option<MethodDetails> = method_utils.get_method_details_base_invoke_node(cx, co);
	// Java: if (!(callMthDetails instanceof MethodNode)) return;
	let call_mth: MethodId = match call_mth_details {
		Some(MethodDetails::Mth(m)) => m,
		_ => return,
	};
	if !cx.root.arenas.methods[call_mth].contains_a_flag(AFlag::ANONYMOUS_CONSTRUCTOR)
		|| cx.root.arenas.methods[call_mth].contains_a_flag(AFlag::NO_SKIP_ARGS)
	{
		return;
	}
	let attr: Option<AttrRef<SkipMethodArgsAttr>> =
		cx.root.arenas.methods[call_mth].get::<SkipMethodArgsAttr>(&a_type::SKIP_MTH_ARGS);
	if let Some(attr) = attr {
		let mth_args_count = MethodInfo::get_args_count(&*cx.root, MethodNode::get_method_info(&*cx.root, call_mth));
		let args_count = std::cmp::min(mth_args_count, InsnNode::get_args_count(cx, co));
		let mut i: i32 = 0;
		while i < args_count {
			let skip = attr.get().is_skip_int(i);
			if skip {
				let arg = InsnNode::get_arg(cx, co, i);
				jadx_java::jframe!("jadx.core.dex.visitors.ModVisitor", "processAnonymousConstructor", "ModVisitor.java", 523; "anonymousCallArgMod", "getArg");
				anonymous_call_arg_mod(cx, arg);
			}
			i = i.wrapping_add(1);
		}
	} else {
		// additional info not available apply mods to all args (the safest solution)
		// Java: co.getArguments().forEach(ModVisitor::anonymousCallArgMod); — list not modified
		let args: Vec<ArgId> = InsnNode::get_arguments(cx, co).to_vec();
		for arg in args {
			jadx_java::jframe!("jadx.core.dex.visitors.ModVisitor", "processAnonymousConstructor", "ModVisitor.java", 528; "getArguments", "forEach");
			jadx_java::jframe!(module "java.base", "java.util.ArrayList", "forEach", "ArrayList.java", 1604; "anonymousCallArgMod");
			anonymous_call_arg_mod(cx, arg);
		}
	}
}

/// Java `private static void anonymousCallArgMod(InsnArg arg)`.
fn anonymous_call_arg_mod(cx: &mut Ctx<'_>, arg: ArgId) {
	cx.body_mut().args[arg].add_a_flag(AFlag::DONT_INLINE);
	if InsnArg::is_register(cx, arg) {
		// Java: ((RegisterArg) arg).getSVar().getCodeVar().setFinal(true);
		let s_var = RegisterArg::get_s_var(cx, arg).expect("NPE: getSVar()");
		let code_var = {
			jadx_java::jframe!("jadx.core.dex.visitors.ModVisitor", "anonymousCallArgMod", "ModVisitor.java", 535; "getSVar", "getCodeVar", "setFinal");
			SSAVar::get_code_var(cx, s_var)
		};
		CodeVar::set_final(cx, code_var, true);
	}
}

/// Return first usage instruction for arg.
/// If used only once try to follow move chain
///
/// Java `@Nullable private static InsnNode getFirstUseSkipMove(RegisterArg arg)`.
fn get_first_use_skip_move(cx: &Ctx<'_>, arg: ArgId) -> Option<InsnId> {
	let s_var = RegisterArg::get_s_var(cx, arg).expect("NPE: arg.getSVar()");
	let use_count = SSAVar::get_use_count(cx, s_var);
	if use_count == 0 {
		return None;
	}
	let use_arg: ArgId = SSAVar::get_use_list(cx, s_var)[0];
	let parent_insn: Option<InsnId> = InsnArg::get_parent_insn(cx, use_arg);
	let Some(parent_insn) = parent_insn else {
		return None;
	};
	if use_count == 1 && InsnNode::get_type(cx, parent_insn) == InsnType::MOVE {
		let res = InsnNode::get_result(cx, parent_insn).expect("NPE: parentInsn.getResult()");
		return get_first_use_skip_move(cx, res);
	}
	Some(parent_insn)
}

/// Java `private static InsnNode makeFilledArrayInsn(MethodNode mth, NewArrayNode newArrayNode,
/// FillArrayInsn insn)`.
fn make_filled_array_insn(cx: &mut Ctx<'_>, mth: MethodId, new_array_node: InsnId, insn: InsnId) -> InsnId {
	let insn_array_type: ArgType = NewArrayNode::get_array_type(cx, new_array_node);
	let insn_element_type: Option<ArgType> = insn_array_type.get_array_element();
	let mut el_type: ArgType = FillArrayInsn::get_element_type(cx, insn);
	if !el_type.is_type_known()
		&& insn_element_type.as_ref().expect("NPE: insnElementType").is_primitive()
		&& el_type.contains(
			insn_element_type
				.as_ref()
				.expect("NPE: insnElementType")
				.get_primitive_type()
				.expect("NPE: insnElementType.getPrimitiveType()"),
		) {
		el_type = insn_element_type.clone().expect("NPE: insnElementType");
	}
	// Java: !elType.equals(insnElementType) && !insnArrayType.equals(ArgType.OBJECT)
	if insn_element_type.as_ref() != Some(&el_type) && insn_array_type != *arg_type::OBJECT {
		let mut msg = JStrBuilder::new();
		msg.append_str("Incorrect type for fill-array insn ");
		msg.append(&insn_utils::format_offset(InsnNode::get_offset(cx, insn)));
		msg.append_str(", element type: ");
		msg.append(&el_type.to_jstring());
		msg.append_str(", insn element type: ");
		match &insn_element_type {
			Some(t) => {
				msg.append(&t.to_jstring());
			}
			None => {
				msg.append_str("null");
			}
		}
		NotificationAttrNode::add_warn(&mut *cx.root, mth, msg.build());
	}
	if !el_type.is_type_known() {
		tracing::warn!(
			"Unknown array element type: {} in mth: {}",
			el_type.to_jstring(),
			MethodNode::to_jstring(&*cx.root, mth)
		);
		let insn_element_type_ref = insn_element_type.as_ref().expect("NPE: insnElementType");
		let selected: Option<ArgType> =
			if insn_element_type_ref.is_type_known() { Some(insn_element_type_ref.clone()) } else { el_type.select_first() };
		match selected {
			Some(t) => el_type = t,
			None => throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, JStr::from("Null array element type"))),
		}
	}

	let list: JList<ArgId> = FillArrayInsn::get_literal_args(cx, insn, &el_type);
	let filled_arr: InsnId = FilledNewArrayNode::new(cx, el_type.clone(), list.len() as i32);
	let new_res = InsnNode::get_result(cx, new_array_node).expect("NPE: newArrayNode.getResult()");
	let dup_res = RegisterArg::duplicate(cx, new_res);
	InsnNode::set_result(cx, filled_arr, Some(dup_res));
	let parent_class: ClassId = MethodNode::get_parent_class(&*cx.root, mth);
	for arg in list.into_items() {
		let f: Option<FieldInfoRef> = ClassNode::get_const_field_by_literal_arg(cx, parent_class, arg);
		if let Some(f) = f {
			let field_info = f.get_field_info(&*cx.root);
			let f_get: InsnId = IndexInsnNode::new(cx, InsnType::SGET, InsnIndex::Field(field_info), 0);
			let wrapped = insn_arg::wrap_arg(cx, f_get);
			InsnNode::add_arg(cx, filled_arr, wrapped);
			add_field_usage(&mut *cx.root, f, mth);
		} else {
			let dup = InsnArg::duplicate(cx, arg);
			InsnNode::add_arg(cx, filled_arr, dup);
		}
	}
	filled_arr
}

/// Java `private static void processMoveException(MethodNode mth, BlockNode block, InsnNode insn,
/// InsnRemover remover)`.
fn process_move_exception(cx: &mut Ctx<'_>, mth: MethodId, block: BlockId, insn: InsnId, remover: &mut InsnRemover) {
	let exc_handler_attr: Option<AttrRef<ExcHandlerAttr>> =
		cx.body().blocks[block].get::<ExcHandlerAttr>(&a_type::EXC_HANDLER);
	let Some(exc_handler_attr) = exc_handler_attr else {
		return;
	};
	let exc_handler = exc_handler_attr.get().get_handler();

	// result arg used both in this insn and exception handler,
	let res_arg: ArgId = InsnNode::get_result(cx, insn).expect("NPE: insn.getResult()");
	let type_: ArgType = ExceptionHandler::get_arg_type(cx, exc_handler);
	let name: JStr = if ExceptionHandler::is_catch_all(cx, exc_handler) { JStr::from("th") } else { JStr::from("e") };
	if RegisterArg::get_name(cx, res_arg).is_none() {
		RegisterArg::set_name(cx, res_arg, Some(name.clone()));
	}
	let res = InsnNode::get_result(cx, insn).expect("NPE: insn.getResult()");
	let s_var = RegisterArg::get_s_var(cx, res).expect("NPE: getSVar()");
	if SSAVar::get_use_count(cx, s_var) == 0 {
		let named = NamedArg::new(cx, name.clone(), type_.clone());
		ExceptionHandler::set_arg(cx, exc_handler, named);
		remover.add_and_unbind(cx, insn);
	} else if SSAVar::is_used_in_phi(cx, s_var) {
		// exception var moved to external variable => replace with 'move' insn
		let move_insn: InsnId = InsnNode::new_insn_type_int(cx, InsnType::MOVE, 1);
		let r = InsnNode::get_result(cx, insn);
		InsnNode::set_result(cx, move_insn, r);
		let named_arg: ArgId = NamedArg::new(cx, name.clone(), type_.clone());
		InsnNode::add_arg(cx, move_insn, named_arg);
		ExceptionHandler::set_arg(cx, exc_handler, named_arg);
		block_utils::replace_insn_method_node_block_node_int_insn_node(cx, mth, block, 0, move_insn);
	}
	// Java: block.copyAttributeFrom(insn, AType.CODE_COMMENTS); // save comment
	let body = cx.body_mut();
	let src = &body.insns[insn].line_attr_node.attr_node;
	// Java's static type AType<AttrList<CodeComment>>; the inherent (erased) AttrNode method
	// takes no type argument.
	body.blocks[block].attr_node.copy_attribute_from(src, &a_type::CODE_COMMENTS); // save comment
}

/// Java `public static void addFieldUsage(IFieldInfoRef fieldData, MethodNode mth)`.
pub fn add_field_usage(root: &mut RootNode, field_data: FieldInfoRef, mth: MethodId) {
	if let FieldInfoRef::FieldNode(fld) = field_data {
		FieldNode::add_use_in(root, fld, mth);
	}
}
