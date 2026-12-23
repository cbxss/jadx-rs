// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/usage/UsageInfoVisitor.java

use jadx_input_api::api::plugins::input::data::annotations::encoded_type::EncodedType;
use jadx_input_api::api::plugins::input::data::annotations::encoded_value::{EncodedVal, EncodedValue};
use jadx_input_api::api::plugins::input::data::annotations::i_annotation::IAnnotation;
use jadx_input_api::api::plugins::input::data::attributes::jadx_attr_type;
use jadx_input_api::api::plugins::input::data::attributes::types::annotation_method_params_attr::AnnotationMethodParamsAttr;
use jadx_input_api::api::plugins::input::data::attributes::types::annotations_attr::AnnotationsAttr;
use jadx_input_api::api::plugins::input::data::i_call_site::ICallSite;
use jadx_input_api::api::plugins::input::data::i_code_reader::ICodeReader;
use jadx_input_api::api::plugins::input::data::i_method_handle::IMethodHandle;
use jadx_input_api::api::plugins::input::data::i_method_ref::IMethodRef;
use jadx_input_api::api::plugins::input::insns::custom::i_custom_payload::ICustomPayload;
use jadx_input_api::api::plugins::input::insns::insn_data::InsnData;
use jadx_input_api::api::plugins::input::insns::insn_index_type::InsnIndexType;
use jadx_input_api::api::plugins::input::insns::opcode::Opcode;

use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::api::usage::i_usage_info_cache::IUsageInfoCache;
use crate::api::usage::i_usage_info_data::IUsageInfoData;
use crate::core::dex::info::field_info;
use crate::core::dex::info::method_info;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::usage::usage_info::{ClassList, UsageInfoBuilder};
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::input::insn_data_utils;
use crate::core::utils::list_utils;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, ClassId, FieldId, FieldInfoId, MethodId, MethodInfoId, Shared};
use crate::java::exceptions::{java_try, throw, JResult, EXCEPTION};
use crate::java::object;
use crate::java::{JList, JStr, JStrBuilder, JavaThrowable};
use crate::java::lang::System;
use crate::java::util::FxHashMap;

// JAVA:
// @JadxVisitor(
// 		name = "UsageInfoVisitor",
// 		desc = "Scan class and methods to collect usage info and class dependencies",
// 		runAfter = {
// 				SignatureProcessor.class, // use types with generics
// 				OverrideMethodVisitor.class, // add method override as use
// 				RenameVisitor.class // sort by alias name
// 		}
// )
/// Java `public class UsageInfoVisitor extends AbstractVisitor`.
///
/// Value class (TYPES.tsv scope `value`, identity equality) with no instance fields.
/// `private static final Logger LOG` → `tracing` macros.
pub struct UsageInfoVisitor;

crate::java_object!(UsageInfoVisitor, "jadx.core.dex.visitors.usage.UsageInfoVisitor");

impl UsageInfoVisitor {
	/// Implicit default constructor.
	pub fn new() -> UsageInfoVisitor {
		UsageInfoVisitor
	}
}

impl IDexTreeVisitor for UsageInfoVisitor {
	/// Java `@Override public String getName()`: `"UsageInfoVisitor"`.
	fn get_name(&self) -> JStr {
		JStr::from("UsageInfoVisitor")
	}

	/// Java `@Override public void init(RootNode root)`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		let usage_cache: Shared<dyn IUsageInfoCache> = root.get_args().get_usage_info_cache();
		let usage_info_data: Option<Shared<dyn IUsageInfoData>> = usage_cache.get_ref().get(root);
		if let Some(usage_info_data) = usage_info_data {
			match java_try(|| {
				apply(root, &usage_info_data);
				Ok(())
			}) {
				Ok(()) => {
					return Ok(());
				}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					tracing::error!(error = %e, "Failed to apply cached usage data");
				}
				Err(e) => return e.rethrow(),
			}
		}
		let collected_info_data: Shared<dyn IUsageInfoData> = build_usage_data(root);
		usage_cache.get().set(root, collected_info_data.clone());
		apply(root, &collected_info_data);
		Ok(())
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Inherited `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&self, _cx: &mut Ctx<'_>, _mth: MethodId) -> JResult<()> {
		// no op implementation
		Ok(())
	}
}

/// Java `private static void apply(IUsageInfoData usageInfoData)`.
///
/// `IUsageInfoData.apply()` writes into the root's nodes, so the root is passed in.
fn apply(root: &mut RootNode, usage_info_data: &Shared<dyn IUsageInfoData>) {
	let start: i64 = System::current_time_millis();
	usage_info_data.get_ref().apply(root);
	if tracing::enabled!(tracing::Level::DEBUG) {
		tracing::debug!("Apply usage data in {}ms", System::current_time_millis().wrapping_sub(start));
	}
}

/// Java `private static IUsageInfoData buildUsageData(RootNode root)`.
fn build_usage_data(root: &mut RootNode) -> Shared<dyn IUsageInfoData> {
	let mut usage_info: UsageInfoBuilder = UsageInfoBuilder::new();
	let mut operands: Operands = Operands::default();
	// Snapshot of the ID list: the loop body mutates the root (info interning).
	let classes: Vec<ClassId> = root.get_classes().to_vec();
	for cls in classes {
		process_class(root, cls, &mut usage_info, &mut operands);
	}
	drop(operands);
	Shared::new(usage_info.build(root)).upcast(|a| a as _)
}

/// Java `private static void processClass(ClassNode cls, UsageInfo usageInfo)`.
fn process_class(root: &mut RootNode, cls: ClassId, usage_info: &mut UsageInfoBuilder, operands: &mut Operands) {
	// JAVA: cls.getSuperClass() is @Nullable (java.lang.Object); UsageInfo.clsUse takes Option.
	let super_class: Option<ArgType> = ClassNode::get_super_class(root, cls);
	usage_info.cls_use_class_node_arg_type(root, cls, super_class.as_ref());
	let interfaces: Vec<ArgType> = ClassNode::get_interfaces(root, cls).to_vec();
	for interface_type in interfaces.iter() {
		usage_info.cls_use_class_node_arg_type(root, cls, Some(interface_type));
	}
	let generic_type_parameters: Vec<ArgType> = ClassNode::get_generic_type_parameters(root, cls).to_vec();
	for generic_type_parameter in generic_type_parameters.iter() {
		usage_info.cls_use_class_node_arg_type(root, cls, Some(generic_type_parameter));
	}
	let fields: Vec<FieldId> = ClassNode::get_fields(root, cls).to_vec();
	for field_node in fields {
		let field_type: ArgType = FieldNode::get_type(root, field_node);
		usage_info.cls_use_class_node_arg_type(root, cls, Some(&field_type));
		process_annotations(root, &CodeNodeRef::Field(field_node), usage_info);
		// TODO: process types from field 'constant value'
	}
	process_annotations(root, &CodeNodeRef::Class(cls), usage_info);
	let methods: Vec<MethodId> = ClassNode::get_methods(root, cls).to_vec();
	for method_node in methods {
		process_method(root, method_node, usage_info, operands);
	}
}

/// Java `private static void processMethod(MethodNode mth, UsageInfo usageInfo)`.
fn process_method(root: &mut RootNode, mth: MethodId, usage_info: &mut UsageInfoBuilder, operands: &mut Operands) {
	process_method_annotations(root, mth, usage_info);
	let return_type: ArgType = MethodNode::get_return_type(root, mth);
	usage_info.cls_use_method_node_arg_type(root, mth, Some(&return_type));
	let arg_types: Vec<ArgType> = MethodNode::get_arg_types(root, mth).to_vec();
	for arg_type in arg_types.iter() {
		usage_info.cls_use_method_node_arg_type(root, mth, Some(arg_type));
	}
	// TODO: process exception classes from 'throws'
	match java_try(|| {
		process_instructions(root, mth, usage_info, operands);
		Ok(())
	}) {
		Ok(()) => {}
		Err(e) if e.is_instance_of(&EXCEPTION) => {
			NotificationAttrNode::add_error(root, mth, JStr::from("Dependency scan failed"), e);
		}
		Err(e) => throw(e),
	}
}

/// Java `private static void processInstructions(MethodNode mth, UsageInfo usageInfo)`.
fn process_instructions(root: &mut RootNode, mth: MethodId, usage_info: &mut UsageInfoBuilder, operands: &mut Operands) {
	if MethodNode::is_no_code(root, mth) {
		return;
	}
	// JAVA: ICodeReader codeReader = mth.getCodeReader();
	// The reader is taken out of the method node for the visit (processInsn mutates the root) and
	// put back afterwards, also when the visit throws.
	let mut code_reader: Box<dyn ICodeReader> = match root.arenas.methods[mth].code_reader.take() {
		Some(r) => r,
		None => return,
	};
	// JAVA: RootNode root = mth.root(); — the same root.
	let result: JResult<()> = java_try(|| {
		code_reader.visit_instructions(&mut |insn_data: &mut dyn InsnData| {
			match java_try(|| {
				process_insn(root, mth, &mut *insn_data, usage_info, operands);
				Ok(())
			}) {
				Ok(()) => {}
				Err(e) if e.is_instance_of(&EXCEPTION) => {
					let mut msg = JStrBuilder::new();
					msg.append_str("Usage info collection failed with error: ");
					match e.get_message() {
						Some(m) => {
							msg.append(m);
						}
						None => {
							msg.append_str("null");
						}
					}
					msg.append_str(" at insn: ");
					let insn_str: JStr = insn_data.to_jstring();
					msg.append(&insn_str);
					throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()).with_cause(e));
				}
				Err(e) => throw(e),
			}
		});
		Ok(())
	});
	root.arenas.methods[mth].code_reader = Some(code_reader);
	if let Err(e) = result {
		throw(e);
	}
}

/// Not Java: what the operands of type, field and method instructions stand for, by
/// `InsnData.getIndexKey`, so that each constant pool entry is read and resolved once.
#[derive(Default)]
struct Operands {
	types: FxHashMap<u64, ClassList>,
	fields: FxHashMap<u64, Option<FieldId>>,
	methods: FxHashMap<u64, MethodOperand>,
}

#[derive(Clone, Copy)]
enum MethodOperand {
	Resolved(MethodId),
	Unresolved(MethodInfoId),
}

impl MethodOperand {
	fn of(root: &mut RootNode, mth_ref: &Shared<dyn IMethodRef>) -> MethodOperand {
		let mth_info: MethodInfoId = method_info::from_ref(root, &mut *mth_ref.get());
		match root.resolve_method(mth_info) {
			Some(method_node) => MethodOperand::Resolved(method_node),
			None => MethodOperand::Unresolved(mth_info),
		}
	}

	fn add_use(self, root: &mut RootNode, mth: MethodId, usage_info: &mut UsageInfoBuilder) {
		match self {
			MethodOperand::Resolved(method_node) => usage_info.method_use(root, mth, method_node),
			MethodOperand::Unresolved(mth_info) => usage_info.unresolved_method_use(root, mth, mth_info),
		}
	}
}

/// The value of `key` in `cache`; `f` finds it if it is not there yet, or if there is no key.
fn cached<T: Copy>(cache: &mut FxHashMap<u64, T>, key: Option<u64>, f: impl FnOnce() -> T) -> T {
	match key {
		Some(key) => match cache.get(&key) {
			Some(v) => *v,
			None => {
				let v = f();
				cache.insert(key, v);
				v
			}
		},
		None => f(),
	}
}

/// Java `private static void processInsn(RootNode root, MethodNode mth, InsnData insnData, UsageInfo usageInfo)`.
fn process_insn(
	root: &mut RootNode,
	mth: MethodId,
	insn_data: &mut dyn InsnData,
	usage_info: &mut UsageInfoBuilder,
	operands: &mut Operands,
) {
	if insn_data.get_opcode() == Opcode::UNKNOWN {
		return;
	}
	match insn_data.get_index_type() {
		InsnIndexType::TYPE_REF => {
			insn_data.decode();
			let classes: ClassList = cached(&mut operands.types, insn_data.get_index_key(), || {
				let used_type: ArgType = arg_type::parse_string(&insn_data.get_index_as_type());
				usage_info.collect_classes(root, &[used_type])
			});
			usage_info.cls_use_list(root, mth, classes);
		}

		InsnIndexType::FIELD_REF => {
			insn_data.decode();
			let field_node: Option<FieldId> = cached(&mut operands.fields, insn_data.get_index_key(), || {
				let field_ref = insn_data.get_index_as_field();
				let field_info: FieldInfoId = field_info::from_ref(root, &*field_ref.get());
				root.resolve_field(field_info)
			});
			if let Some(field_node) = field_node {
				usage_info.field_use_method_node_field_node(root, mth, field_node);
			}
		}

		InsnIndexType::METHOD_REF => {
			insn_data.decode();
			let payload: Option<Shared<dyn ICustomPayload>> = insn_data.get_payload();
			let operand: MethodOperand = if let Some(payload) = payload {
				// JAVA: mthRef = (IMethodRef) payload;
				let mth_ref: Shared<dyn IMethodRef> = payload
					.get_ref()
					.as_method_ref(&payload)
					.expect("ClassCastException: payload is not IMethodRef in UsageInfoVisitor");
				MethodOperand::of(root, &mth_ref)
			} else {
				cached(&mut operands.methods, insn_data.get_index_key(), || {
					MethodOperand::of(root, &insn_data.get_index_as_method())
				})
			};
			operand.add_use(root, mth, usage_info);
		}

		InsnIndexType::CALL_SITE => {
			insn_data.decode();
			let call_site: Option<Shared<dyn ICallSite>> = insn_data_utils::get_call_site(&*insn_data);
			let method_handle: Option<Shared<dyn IMethodHandle>> =
				insn_data_utils::get_method_handle_at(call_site.as_ref(), 4);
			if let Some(method_handle) = method_handle {
				let mth_ref: Option<Shared<dyn IMethodRef>> = method_handle.get().get_method_ref();
				if let Some(mth_ref) = mth_ref {
					MethodOperand::of(root, &mth_ref).add_use(root, mth, usage_info);
				}
			}
		}

		_ => {}
	}
}

/// Java `private static void processAnnotations(ICodeNode node, UsageInfo usageInfo)`.
///
/// `ICodeNode` implementors are `ClassNode`, `MethodNode`, `FieldNode`; the node is the closed-sum
/// `CodeNodeRef`.
fn process_annotations(root: &mut RootNode, node: &CodeNodeRef, usage_info: &mut UsageInfoBuilder) {
	let ann_attr: Option<AttrRef<AnnotationsAttr>> = match node {
		CodeNodeRef::Class(c) => root.arenas.classes[*c].get::<AnnotationsAttr>(&jadx_attr_type::ANNOTATION_LIST),
		CodeNodeRef::Method(m) => root.arenas.methods[*m].get::<AnnotationsAttr>(&jadx_attr_type::ANNOTATION_LIST),
		CodeNodeRef::Field(f) => root.arenas.fields[*f].get::<AnnotationsAttr>(&jadx_attr_type::ANNOTATION_LIST),
		CodeNodeRef::Pkg(_) | CodeNodeRef::Var(_) => panic!("ClassCastException: node is not an ICodeNode"),
	};
	process_annotation_attr(root, node, ann_attr, usage_info);
}

/// Java `private static void processMethodAnnotations(MethodNode mth, UsageInfo usageInfo)`.
fn process_method_annotations(root: &mut RootNode, mth: MethodId, usage_info: &mut UsageInfoBuilder) {
	let node = CodeNodeRef::Method(mth);
	process_annotations(root, &node, usage_info);
	let params_attr: Option<AttrRef<AnnotationMethodParamsAttr>> =
		root.arenas.methods[mth].get::<AnnotationMethodParamsAttr>(&jadx_attr_type::ANNOTATION_MTH_PARAMETERS);
	if let Some(params_attr) = params_attr {
		// Snapshot of the handles; the guard is not held across the calls below.
		let param_list: Vec<Option<AttrRef<AnnotationsAttr>>> = params_attr.get_ref().get_param_list().to_vec();
		for ann_attr in param_list {
			process_annotation_attr(root, &node, ann_attr, usage_info);
		}
	}
}

/// Java `private static void processAnnotationAttr(ICodeNode node, AnnotationsAttr annAttr, UsageInfo usageInfo)`.
fn process_annotation_attr(
	root: &mut RootNode,
	node: &CodeNodeRef,
	ann_attr: Option<AttrRef<AnnotationsAttr>>,
	usage_info: &mut UsageInfoBuilder,
) {
	let ann_attr = match ann_attr {
		Some(a) => a,
		None => return,
	};
	if ann_attr.get_ref().is_empty() {
		return;
	}
	let list: JList<Shared<dyn IAnnotation>> = ann_attr.get_ref().get_list();
	for ann in list.iter() {
		process_annotation(root, node, ann, usage_info);
	}
}

/// Java `private static void processAnnotation(ICodeNode node, IAnnotation ann, UsageInfo usageInfo)`.
fn process_annotation(root: &mut RootNode, node: &CodeNodeRef, ann: &Shared<dyn IAnnotation>, usage_info: &mut UsageInfoBuilder) {
	let ann_guard = ann.get_ref();
	let ann_type: ArgType = arg_type::parse_string(&ann_guard.get_annotation_class());
	usage_info.cls_use_i_code_node_arg_type(root, node, Some(&ann_type));
	// The annotation is not part of the root, so its guard can stay held while the root mutates.
	for value in ann_guard.get_values().values() {
		process_annotation_value(root, node, value, usage_info);
	}
}

/// Java `@SuppressWarnings("unchecked") private static void processAnnotationValue(ICodeNode node, EncodedValue value, UsageInfo usageInfo)`.
fn process_annotation_value(root: &mut RootNode, node: &CodeNodeRef, value: &EncodedValue, usage_info: &mut UsageInfoBuilder) {
	let obj: &EncodedVal = value.get_value();
	match value.get_type() {
		EncodedType::ENCODED_TYPE => {
			// JAVA: (String) obj
			let type_str: &JStr = match obj {
				EncodedVal::Type(s) | EncodedVal::String(s) => s,
				_ => panic!("ClassCastException: annotation value is not String"),
			};
			let used_type: ArgType = arg_type::parse_string(type_str);
			usage_info.cls_use_i_code_node_arg_type(root, node, Some(&used_type));
		}
		EncodedType::ENCODED_ENUM | EncodedType::ENCODED_FIELD => {
			if let EncodedVal::Field(field_ref) = obj {
				let field_info: FieldInfoId = field_info::from_ref(root, &*field_ref.get());
				usage_info.field_use_i_code_node_field_info(root, node, field_info);
			} else if let EncodedVal::CoreFieldInfo(idx) = obj {
				// JAVA: else if (obj instanceof FieldInfo) { usageInfo.fieldUse(node, (FieldInfo) obj); }
				usage_info.field_use_i_code_node_field_info(root, node, FieldInfoId(*idx));
			} else {
				// JAVA: "Unexpected field type class: " + value.getClass()
				// `value.getClass()` is the `EncodedValue` class.
				let mut msg = JStrBuilder::new();
				msg.append_str("Unexpected field type class: ");
				msg.append(&object::class_to_string("jadx.api.plugins.input.data.annotations.EncodedValue"));
				throw(JavaThrowable::new(&JADX_RUNTIME_EXCEPTION, msg.build()));
			}
		}
		EncodedType::ENCODED_ARRAY => {
			// JAVA: (List<EncodedValue>) obj
			let list: &Vec<EncodedValue> = match obj {
				EncodedVal::Array(list) => list,
				_ => panic!("ClassCastException: annotation value is not List"),
			};
			for encoded_value in list.iter() {
				process_annotation_value(root, node, encoded_value, usage_info);
			}
		}
		EncodedType::ENCODED_ANNOTATION => {
			// JAVA: (IAnnotation) obj
			let ann: &Shared<dyn IAnnotation> = match obj {
				EncodedVal::Annotation(a) => a,
				_ => panic!("ClassCastException: annotation value is not IAnnotation"),
			};
			process_annotation(root, node, ann, usage_info);
		}
		_ => {}
	}
}

/// Java `public static void replaceMethodUsage(MethodNode mergeIntoMth, MethodNode sourceMth)`.
pub fn replace_method_usage(root: &mut RootNode, merge_into_mth: MethodId, source_mth: MethodId) {
	let first: JList<MethodId> = JList::from_slice(&MethodNode::get_use_in(root, merge_into_mth));
	let second: JList<MethodId> = JList::from_slice(&MethodNode::get_use_in(root, source_mth));
	let mut merged_usage: JList<MethodId> = {
		let root_ref: &RootNode = &*root;
		list_utils::distinct_merge_sorted_lists(first, second, |a, b| MethodNode::compare_to(root_ref, *a, *b))
	};
	// JAVA: mergedUsage.remove(sourceMth) — List.remove(Object) by MethodNode.equals
	{
		let root_ref: &RootNode = &*root;
		merged_usage.remove_first(|m| MethodNode::java_equals(root_ref, source_mth, *m));
	}
	MethodNode::set_use_in(root, merge_into_mth, merged_usage.into_items());
	// JAVA: sourceMth.setUseIn(Collections.emptyList());
	MethodNode::set_use_in(root, source_mth, Vec::new());
}


/// Java `@JadxVisitor` annotation on the class (elements as quoted in the class doc above);
/// read by `JadxVisitorsOrderTest` (see jadx_visitor.rs).
pub fn jadx_visitor() -> crate::core::dex::visitors::jadx_visitor::JadxVisitor {
	// JAVA: runAfter = { SignatureProcessor.class, OverrideMethodVisitor.class, RenameVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.SignatureProcessor"),
		crate::java::JClass::of("jadx.core.dex.visitors.OverrideMethodVisitor"),
		crate::java::JClass::of("jadx.core.dex.visitors.rename.RenameVisitor"),
	];
	crate::core::dex::visitors::jadx_visitor::JadxVisitor::new(JStr::from("UsageInfoVisitor"), JStr::from("Scan class and methods to collect usage info and class dependencies"))
		.with_run_after(RUN_AFTER)
}
