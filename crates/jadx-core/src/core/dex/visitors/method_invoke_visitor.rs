// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/MethodInvokeVisitor.java

use crate::core::clsp::clsp_method::ClspMethod;
use crate::core::consts;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg::{self, InsnArg, InsnArgKind};
use crate::core::dex::instructions::args::insn_wrap_arg::InsnWrapArg;
use crate::core::dex::instructions::args::literal_arg::LiteralArg;
use crate::core::dex::instructions::args::register_arg::RegisterArg;
use crate::core::dex::instructions::base_invoke_node::BaseInvokeNode;
use crate::core::dex::instructions::index_insn_node::{IndexInsnNode, InsnIndex};
use crate::core::dex::instructions::insn_type::InsnType;
use crate::core::dex::instructions::mods::constructor_insn::ConstructorInsn;
use crate::core::dex::nodes::block_node::BlockNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_method_details::{self, MethodDetails};
use crate::core::dex::nodes::insn_node::{InsnNode, InsnNodeKind};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::nodes::utils::type_utils::TypeUtils;
use crate::core::dex::visitors::abstract_visitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::methods::mutable_method_details::MutableMethodDetails;
use crate::core::dex::visitors::typeinference::type_compare_enum::TypeCompareEnum;
use crate::core::utils::insn_utils;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{AttrRef, ArgId, BlockId, ClassId, InsnId, MethodId, MethodInfoId};
use crate::java::util::HashMap;
use crate::java::{JList, JResult, JStr};

/// Java:
/// ```java
/// @JadxVisitor(
/// 		name = "MethodInvokeVisitor",
/// 		desc = "Process additional info for method invocation (overload, vararg)",
/// 		runAfter = {
/// 				CodeShrinkVisitor.class,
/// 				ModVisitor.class
/// 		},
/// 		runBefore = {
/// 				SimplifyVisitor.class // run before cast remove and StringBuilder replace
/// 		}
/// )
/// public class MethodInvokeVisitor extends AbstractVisitor
/// ```
///
/// Value class (TYPES.tsv scope `value`, identity equality). The Java field `private RootNode root`
/// is `/*&RootNode param*/` in OWNERSHIP.tsv: it is not stored; every member that read `this.root`
/// reads `cx.root` (or a `root` parameter) instead.
/// `private static final Logger LOG` → `tracing`.
pub struct MethodInvokeVisitor;

crate::java_object!(MethodInvokeVisitor, "jadx.core.dex.visitors.MethodInvokeVisitor");

impl MethodInvokeVisitor {
	/// Implicit default constructor.
	pub fn new() -> MethodInvokeVisitor {
		MethodInvokeVisitor
	}

	/// Java `@Override public void init(RootNode root)`: `this.root = root;`.
	pub fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// JAVA: this.root = root; -- root is passed explicitly (OWNERSHIP.tsv `/*&RootNode param*/`)
		Ok(())
	}

	/// Java `@Override public void visit(MethodNode mth)` (OVERLOADS.tsv: `visit_method_node`).
	pub fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		let cx = &mut cx.for_mth(mth);
		if MethodNode::is_no_code(&*cx.root, mth) {
			return Ok(());
		}
		// Snapshot iteration: this visitor never changes the block list or the blocks'
		// instruction lists (it only replaces args of invoke insns), so it equals Java's for-each.
		let blocks: Vec<BlockId> = MethodNode::get_basic_blocks(cx, mth).expect("NPE: mth.getBasicBlocks()").to_vec();
		for block in blocks {
			if cx.body().blocks[block].contains_a_flag(AFlag::DONT_GENERATE) {
				continue;
			}
			let insns: Vec<InsnId> = BlockNode::get_instructions(cx, block).to_vec();
			for insn in insns {
				if cx.body().insns[insn].contains_a_flag(AFlag::DONT_GENERATE) {
					continue;
				}
				let this: &Self = self;
				InsnNode::visit_insns_consumer(cx, insn, &mut |cx: &mut Ctx<'_>, in_: InsnId| {
					// JAVA: in instanceof BaseInvokeNode
					if matches!(
						cx.body().insns[in_].kind,
						InsnNodeKind::InvokeNode(_)
							| InsnNodeKind::ConstructorInsn(_)
							| InsnNodeKind::InvokeCustomNode(_)
							| InsnNodeKind::InvokeCustomRawNode(_)
							| InsnNodeKind::InvokePolymorphicNode(_)
					) {
						this.process_invoke(cx, mth, in_);
					}
				});
			}
		}
		Ok(())
	}

	/// Java `private void processInvoke(MethodNode parentMth, BaseInvokeNode invokeInsn)`.
	fn process_invoke(&self, cx: &mut Ctx<'_>, parent_mth: MethodId, invoke_insn: InsnId) {
		let call_mth: MethodInfoId = BaseInvokeNode::get_call_mth(cx, invoke_insn);
		if MethodInfo::get_args_count(&*cx.root, call_mth) == 0 {
			return;
		}
		let method_utils = cx.root.get_method_utils().clone();
		let mth_details: Option<MethodDetails> = method_utils.get_method_details_base_invoke_node(cx, invoke_insn);
		match mth_details {
			None => {
				if consts::DEBUG {
					// JAVA: parentMth.addDebugComment("Method info not found: " + callMth);
					unreachable!("DEBUG-only (DEBUG = false): MethodInvokeVisitor.java:88");
				}
				self.process_unknown(cx, invoke_insn);
			}
			Some(mth_details) => {
				if i_method_details::is_var_arg(&*cx.root, &mth_details) {
					let arg_types: Vec<ArgType> = i_method_details::get_arg_types(&*cx.root, &mth_details);
					let last: Option<&ArgType> = utils::last_list(&arg_types);
					if let Some(last) = last {
						if last.is_array() {
							cx.body_mut().insns[invoke_insn].add_a_flag(AFlag::VARARG_CALL);
						}
					}
				}
				self.process_overloaded(cx, parent_mth, invoke_insn, &mth_details);
			}
		}
	}

	/// Java `private void processOverloaded(MethodNode parentMth, BaseInvokeNode invokeInsn,
	/// IMethodDetails mthDetails)`.
	fn process_overloaded(&self, cx: &mut Ctx<'_>, parent_mth: MethodId, invoke_insn: InsnId, mth_details: &MethodDetails) {
		let call_mth: MethodInfoId = BaseInvokeNode::get_call_mth(cx, invoke_insn);
		let call_cls: Option<ArgType> = self.get_call_class_from_invoke(cx, parent_mth, invoke_insn, call_mth);
		let method_utils = cx.root.get_method_utils().clone();
		let overload_methods: JList<MethodDetails> =
			method_utils.collect_overloaded_methods(&mut *cx.root, call_cls.as_ref(), call_mth);
		if overload_methods.is_empty() {
			// not overloaded
			return;
		}

		// resolve generic type variables
		let type_vars_mapping: HashMap<ArgType, ArgType> = self.get_type_vars_mapping(cx, invoke_insn);
		let effective_mth_details: MethodDetails = self.resolve_type_vars(&*cx.root, mth_details, &type_vars_mapping);
		let mut effective_overload_methods: JList<MethodDetails> = JList::with_capacity(overload_methods.len() + 1);
		for overload_method in overload_methods.iter() {
			effective_overload_methods.add(self.resolve_type_vars(&*cx.root, overload_method, &type_vars_mapping));
		}
		effective_overload_methods.add(effective_mth_details.clone());

		// search cast types to resolve overloading
		let args_offset: i32 = BaseInvokeNode::get_first_arg_offset(cx, invoke_insn);
		let compiler_var_types: JList<ArgType> = self.collect_compiler_var_types(cx, invoke_insn, args_offset);
		let cast_types: JList<ArgType> =
			self.search_cast_types(cx, parent_mth, &effective_mth_details, &effective_overload_methods, &compiler_var_types);
		let result_cast_types: JList<ArgType> = self.expand_types(&*cx.root, parent_mth, &effective_mth_details, &cast_types);
		self.apply_args_cast(cx, invoke_insn, args_offset, &compiler_var_types, &result_cast_types);
	}

	/// Method details not found => add cast for 'null' args
	///
	/// Java `private void processUnknown(BaseInvokeNode invokeInsn)`.
	fn process_unknown(&self, cx: &mut Ctx<'_>, invoke_insn: InsnId) {
		let args_offset: i32 = BaseInvokeNode::get_first_arg_offset(cx, invoke_insn);
		let compiler_var_types: JList<ArgType> = self.collect_compiler_var_types(cx, invoke_insn, args_offset);
		let mut cast_types: JList<ArgType> = JList::from(compiler_var_types.to_vec());
		let call_mth: MethodInfoId = BaseInvokeNode::get_call_mth(cx, invoke_insn);
		let mth_arg_types: Vec<ArgType> = MethodInfo::get_arguments_types(&*cx.root, call_mth).to_vec();
		if self.replace_unknown_types(&mut cast_types, &mth_arg_types) {
			self.apply_args_cast(cx, invoke_insn, args_offset, &compiler_var_types, &cast_types);
		}
	}

	/// Java `private ArgType getCallClassFromInvoke(MethodNode parentMth, BaseInvokeNode invokeInsn,
	/// MethodInfo callMth)`. `Option`: the super class and the instance arg type can be null in
	/// Java, and `MethodUtils.collectOverloadedMethods` checks `startCls == null`.
	fn get_call_class_from_invoke(
		&self,
		cx: &Ctx<'_>,
		parent_mth: MethodId,
		invoke_insn: InsnId,
		call_mth: MethodInfoId,
	) -> Option<ArgType> {
		if matches!(cx.body().insns[invoke_insn].kind, InsnNodeKind::ConstructorInsn(..)) {
			let constr_insn = invoke_insn;
			if ConstructorInsn::is_super(cx, constr_insn) {
				let parent_cls: ClassId = MethodNode::get_parent_class(&*cx.root, parent_mth);
				return ClassNode::get_super_class(&*cx.root, parent_cls);
			}
		}
		let instance_arg: Option<ArgId> = BaseInvokeNode::get_instance_arg(cx, invoke_insn);
		if let Some(instance_arg) = instance_arg {
			return InsnArg::get_type(cx, instance_arg);
		}
		// static call
		let decl_class = MethodInfo::get_decl_class(&*cx.root, call_mth);
		Some(ClassInfo::get_type(&*cx.root, decl_class).clone())
	}

	/// Java `private Map<ArgType, ArgType> getTypeVarsMapping(BaseInvokeNode invokeInsn)`.
	fn get_type_vars_mapping(&self, cx: &mut Ctx<'_>, invoke_insn: InsnId) -> HashMap<ArgType, ArgType> {
		let call_mth_info: MethodInfoId = BaseInvokeNode::get_call_mth(cx, invoke_insn);
		let decl_class = MethodInfo::get_decl_class(&*cx.root, call_mth_info);
		let decl_cls_type: ArgType = ClassInfo::get_type(&*cx.root, decl_class).clone();
		let call_cls_type: ArgType = self.get_cls_call_type(cx, invoke_insn, decl_cls_type);

		// Java `root.getTypeUtils()`: the stateless handle is copied out so `root` can be lent mutably.
		let type_utils: TypeUtils = *cx.root.get_type_utils();
		let cls_type_vars: HashMap<ArgType, ArgType> = type_utils.get_type_variables_mapping(&mut *cx.root, &call_cls_type);
		let mth_type_vars: HashMap<ArgType, ArgType> = type_utils.get_type_var_mapping_for_invoke(cx, invoke_insn);
		utils::merge_maps(cls_type_vars, mth_type_vars)
	}

	/// Java `private ArgType getClsCallType(BaseInvokeNode invokeInsn, ArgType declClsType)`.
	fn get_cls_call_type(&self, cx: &Ctx<'_>, invoke_insn: InsnId, decl_cls_type: ArgType) -> ArgType {
		let instance_arg: Option<ArgId> = BaseInvokeNode::get_instance_arg(cx, invoke_insn);
		if let Some(instance_arg) = instance_arg {
			// Java returns a possibly-null type that `getTypeVariablesMapping` dereferences
			// (`clsType.isGeneric()`): NPE there.
			return InsnArg::get_type(cx, instance_arg).expect("NPE: instanceArg.getType()");
		}
		if InsnNode::get_type(cx, invoke_insn) == InsnType::CONSTRUCTOR {
			if let Some(result) = InsnNode::get_result(cx, invoke_insn) {
				return RegisterArg::get_type(cx, result);
			}
		}
		decl_cls_type
	}

	/// Java `private void applyArgsCast(BaseInvokeNode invokeInsn, int argsOffset,
	/// List<ArgType> compilerVarTypes, List<ArgType> castTypes)`.
	///
	/// `castTypes` elements are never null in Rust (every producer stores non-null types), so the
	/// Java `castType != null` check is always true.
	fn apply_args_cast(
		&self,
		cx: &mut Ctx<'_>,
		invoke_insn: InsnId,
		args_offset: i32,
		compiler_var_types: &[ArgType],
		cast_types: &[ArgType],
	) {
		let args_count: i32 = InsnNode::get_args_count(cx, invoke_insn);
		let mut i = args_offset;
		while i < args_count {
			let arg: ArgId = InsnNode::get_arg(cx, invoke_insn, i);
			let orig_pos = (i - args_offset) as usize;
			let compiler_type: ArgType = compiler_var_types[orig_pos].clone();
			let cast_type: ArgType = cast_types[orig_pos].clone();
			// JAVA: castType != null — always true here (see doc comment)
			{
				if cast_type != compiler_type {
					if InsnArg::is_literal(cx, arg) && compiler_type.is_primitive() && cast_type.is_primitive() {
						InsnArg::set_type(cx, arg, Some(cast_type.clone()));
						cx.body_mut().args[arg].add_a_flag(AFlag::EXPLICIT_PRIMITIVE_TYPE);
					} else if insn_utils::is_wrapped(cx, arg, InsnType::CHECK_CAST) {
						// Java `(IndexInsnNode) ((InsnWrapArg) arg).getWrapInsn()`
						let wrap_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, arg);
						if !matches!(cx.body().insns[wrap_insn].kind, InsnNodeKind::IndexInsnNode(..)) {
							panic!("ClassCastException: InsnNode cannot be cast to IndexInsnNode");
						}
						IndexInsnNode::update_index(cx, wrap_insn, InsnIndex::Type(cast_type.clone()));
					} else {
						if consts::DEBUG_TYPE_INFERENCE {
							// JAVA: LOG.info("Insert cast for invoke insn arg: {}, insn: {}", arg, invokeInsn);
							unreachable!("DEBUG-only (DEBUG_TYPE_INFERENCE = false): MethodInvokeVisitor.java:194");
						}
						let cast_insn: InsnId = IndexInsnNode::new(cx, InsnType::CAST, InsnIndex::Type(cast_type.clone()), 1);
						InsnNode::add_arg(cx, cast_insn, arg);
						cx.body_mut().insns[cast_insn].add_a_flag(AFlag::EXPLICIT_CAST);
						let wrap_cast: ArgId = insn_arg::wrap_arg(cx, cast_insn);
						InsnArg::set_type(cx, wrap_cast, Some(cast_type.clone()));
						InsnNode::set_arg(cx, invoke_insn, i, wrap_cast);
					}
				} else {
					// protect already existed cast
					if InsnArg::is_insn_wrap(cx, arg) {
						let wrap_insn: InsnId = InsnWrapArg::get_wrap_insn(cx, arg);
						if InsnNode::get_type(cx, wrap_insn) == InsnType::CHECK_CAST {
							cx.body_mut().insns[wrap_insn].add_a_flag(AFlag::EXPLICIT_CAST);
						}
					}
				}
			}
			i += 1;
		}
	}

	/// Java `private IMethodDetails resolveTypeVars(IMethodDetails mthDetails,
	/// Map<ArgType, ArgType> typeVarsMapping)`.
	fn resolve_type_vars(
		&self,
		root: &RootNode,
		mth_details: &MethodDetails,
		type_vars_mapping: &HashMap<ArgType, ArgType>,
	) -> MethodDetails {
		let arg_types: Vec<ArgType> = i_method_details::get_arg_types(root, mth_details);
		let args_count = arg_types.len();
		let mut fixed = false;
		let mut fixed_arg_types: JList<ArgType> = JList::with_capacity(args_count);
		for arg_num in 0..args_count {
			let arg_type: &ArgType = &arg_types[arg_num];
			// JAVA: argType == null -> throw new JadxRuntimeException("Null arg type in " + mthDetails
			// + " at: " + argNum + " in: " + argTypes) unreachable — list elements are non-null ArgType
			if arg_type.contains_type_variable() {
				let mut resolved_type: Option<ArgType> =
					root.get_type_utils().replace_type_variables_using_map(arg_type, type_vars_mapping);
				if resolved_type.is_none() || resolved_type.as_ref() == Some(arg_type) {
					// type variables erased from method info by compiler
					let mth_info = i_method_details::get_method_info(root, mth_details);
					resolved_type = Some(MethodInfo::get_arguments_types(root, mth_info)[arg_num].clone());
				}
				fixed_arg_types.add(resolved_type.expect("resolved type assigned above"));
				fixed = true;
			} else {
				fixed_arg_types.add(arg_type.clone());
			}
		}
		let mut return_type: ArgType = i_method_details::get_return_type(root, mth_details);
		if return_type.contains_type_variable() {
			let resolved_type: Option<ArgType> =
				root.get_type_utils().replace_type_variables_using_map(&return_type, type_vars_mapping);
			if resolved_type.is_none() || resolved_type.as_ref().is_some_and(|t| t.contains_type_variable()) {
				let mth_info = i_method_details::get_method_info(root, mth_details);
				return_type = MethodInfo::get_return_type(root, mth_info);
				fixed = true;
			}
		}

		if !fixed {
			return mth_details.clone();
		}
		let mut mutable_method_details = MutableMethodDetails::new(root, mth_details);
		mutable_method_details.set_arg_types(fixed_arg_types);
		mutable_method_details.set_ret_type(return_type);
		MethodDetails::Mutable(AttrRef::new(mutable_method_details))
	}

	/// Java `private List<ArgType> searchCastTypes(MethodNode parentMth, IMethodDetails mthDetails,
	/// List<IMethodDetails> overloadedMethods, List<ArgType> compilerVarTypes)`.
	/// Returns a new list (Java may return `compilerVarTypes` or `mthDetails.getArgTypes()` itself;
	/// the caller only reads the result).
	fn search_cast_types(
		&self,
		cx: &mut Ctx<'_>,
		parent_mth: MethodId,
		mth_details: &MethodDetails,
		overloaded_methods: &[MethodDetails],
		compiler_var_types: &JList<ArgType>,
	) -> JList<ArgType> {
		// try compiler types
		if self.is_overload_resolved(&*cx.root, mth_details, overloaded_methods, compiler_var_types) {
			return JList::from(compiler_var_types.to_vec());
		}
		let args_count = compiler_var_types.len();
		let mut cast_types: JList<ArgType> = JList::from(compiler_var_types.to_vec());

		// replace unknown types
		let mth_arg_types: Vec<ArgType> = i_method_details::get_arg_types(&*cx.root, mth_details);
		let mut changed = self.replace_unknown_types(&mut cast_types, &mth_arg_types);
		if changed && self.is_overload_resolved(&*cx.root, mth_details, overloaded_methods, &cast_types) {
			return cast_types;
		}

		// replace generic types
		changed = false;
		for i in 0..args_count {
			let cast_type: ArgType = cast_types[i].clone();
			let mth_type: ArgType = i_method_details::get_arg_types(&*cx.root, mth_details)[i].clone();
			if !cast_type.is_generic() && mth_type.is_generic() {
				cast_types.set(i, mth_type);
				changed = true;
			}
		}
		if changed && self.is_overload_resolved(&*cx.root, mth_details, overloaded_methods, &cast_types) {
			return cast_types;
		}

		// if just one arg => cast will resolve
		if args_count == 1 {
			return JList::from(i_method_details::get_arg_types(&*cx.root, mth_details));
		}
		if consts::DEBUG_OVERLOADED_CASTS {
			// TODO: try to minimize casts count
			// JAVA: parentMth.addDebugComment("Failed to find minimal casts for resolve overloaded methods, cast all args instead"
			// JAVA: 		+ "\n method: " + mthDetails
			// JAVA: 		+ "\n arg types: " + compilerVarTypes
			// JAVA: 		+ "\n candidates:"
			// JAVA: 		+ "\n  " + Utils.listToString(overloadedMethods, "\n  "));
			unreachable!("DEBUG-only (DEBUG_OVERLOADED_CASTS = false): MethodInvokeVisitor.java:291");
		}
		// not resolved -> cast all args
		JList::from(i_method_details::get_arg_types(&*cx.root, mth_details))
	}

	/// Java `private boolean replaceUnknownTypes(List<ArgType> castTypes, List<ArgType> mthArgTypes)`.
	fn replace_unknown_types(&self, cast_types: &mut JList<ArgType>, mth_arg_types: &[ArgType]) -> bool {
		let args_count = cast_types.len();
		let mut changed = false;
		for i in 0..args_count {
			let cast_type: &ArgType = &cast_types[i];
			if !cast_type.is_type_known() {
				let mth_type: ArgType = mth_arg_types[i].clone();
				cast_types.set(i, mth_type);
				changed = true;
			}
		}
		changed
	}

	/// Use generified types if available
	///
	/// Java `private List<ArgType> expandTypes(MethodNode parentMth, IMethodDetails methodDetails,
	/// List<ArgType> castTypes)`.
	fn expand_types(
		&self,
		root: &RootNode,
		parent_mth: MethodId,
		method_details: &MethodDetails,
		cast_types: &[ArgType],
	) -> JList<ArgType> {
		let mth_root: &RootNode = MethodNode::root(root, parent_mth);
		let type_compare = mth_root.get_type_compare();
		let tc = type_compare.get_ref();
		let mth_arg_types: Vec<ArgType> = i_method_details::get_arg_types(root, method_details);
		let args_count = cast_types.len();
		let mut list: JList<ArgType> = JList::with_capacity(args_count);
		for i in 0..args_count {
			let mth_type: &ArgType = &mth_arg_types[i];
			let cast_type: &ArgType = &cast_types[i];
			let result: TypeCompareEnum = tc.compare_types_arg_type_arg_type(mth_root, mth_type, cast_type);
			if result == TypeCompareEnum::NARROW_BY_GENERIC {
				list.add(mth_type.clone());
			} else {
				list.add(cast_type.clone());
			}
		}
		list
	}

	/// Java `private boolean isOverloadResolved(IMethodDetails expectedMthDetails,
	/// List<IMethodDetails> overloadedMethods, List<ArgType> castTypes)`.
	fn is_overload_resolved(
		&self,
		root: &RootNode,
		expected_mth_details: &MethodDetails,
		overloaded_methods: &[MethodDetails],
		cast_types: &[ArgType],
	) -> bool {
		if overloaded_methods.is_empty() {
			return false;
		}
		// TODO: search closest method, instead filtering
		let strict_methods: JList<MethodDetails> =
			self.filter_applicable_methods(root, overloaded_methods, cast_types, is_strict_types);
		if strict_methods.len() == 1 {
			return method_details_equals(root, &strict_methods[0], expected_mth_details);
		}
		let resolved_methods: JList<MethodDetails> =
			self.filter_applicable_methods(root, overloaded_methods, cast_types, is_type_applicable);
		if resolved_methods.len() == 1 {
			return method_details_equals(root, &resolved_methods[0], expected_mth_details);
		}
		false
	}

	/// Java `private List<IMethodDetails> filterApplicableMethods(List<IMethodDetails> methods,
	/// List<ArgType> types, Function<TypeCompareEnum, Boolean> acceptFunction)`.
	fn filter_applicable_methods(
		&self,
		root: &RootNode,
		methods: &[MethodDetails],
		types: &[ArgType],
		accept_function: fn(TypeCompareEnum) -> bool,
	) -> JList<MethodDetails> {
		let mut list: JList<MethodDetails> = JList::with_capacity(methods.len());
		for m in methods.iter() {
			if self.is_method_acceptable(root, m, types, accept_function) {
				list.add(m.clone());
			}
		}
		list
	}

	/// Java `private boolean isMethodAcceptable(IMethodDetails methodDetails, List<ArgType> types,
	/// Function<TypeCompareEnum, Boolean> acceptFunction)`.
	fn is_method_acceptable(
		&self,
		root: &RootNode,
		method_details: &MethodDetails,
		types: &[ArgType],
		accept_function: fn(TypeCompareEnum) -> bool,
	) -> bool {
		let mth_types: Vec<ArgType> = i_method_details::get_arg_types(root, method_details);
		let arg_count = mth_types.len();
		if arg_count != types.len() {
			return false;
		}
		let type_compare = root.get_type_update().get_type_compare();
		let tc = type_compare.get_ref();
		for i in 0..arg_count {
			let mth_type: &ArgType = &mth_types[i];
			let arg_type: &ArgType = &types[i];
			let result: TypeCompareEnum = tc.compare_types_arg_type_arg_type(root, arg_type, mth_type);
			if !accept_function(result) {
				return false;
			}
		}
		true
	}

	/// Java `private List<ArgType> collectCompilerVarTypes(BaseInvokeNode insn, int argOffset)`.
	fn collect_compiler_var_types(&self, cx: &Ctx<'_>, insn: InsnId, arg_offset: i32) -> JList<ArgType> {
		let args_count: i32 = InsnNode::get_args_count(cx, insn);
		let mut result: JList<ArgType> = JList::with_capacity(args_count.max(0) as usize);
		let mut i = arg_offset;
		while i < args_count {
			let arg: ArgId = InsnNode::get_arg(cx, insn, i);
			result.add(self.get_compiler_var_type(cx, arg));
			i += 1;
		}
		result
	}

	/// Return type as seen by compiler
	///
	/// Java `private ArgType getCompilerVarType(InsnArg arg)`.
	fn get_compiler_var_type(&self, cx: &Ctx<'_>, arg: ArgId) -> ArgType {
		match &cx.body().args[arg].kind {
			InsnArgKind::LiteralArg(..) => {
				let literal_arg = arg;
				let type_: ArgType = InsnArg::get_type(cx, literal_arg).expect("NPE: literalArg.getType()");
				if LiteralArg::get_literal(cx, literal_arg) == 0 {
					if type_.is_object() || type_.is_array() {
						// null
						return arg_type::UNKNOWN_OBJECT.clone();
					}
				}
				if type_.is_primitive() && !cx.body().args[arg].contains_a_flag(AFlag::EXPLICIT_PRIMITIVE_TYPE) {
					return arg_type::INT.clone();
				}
				InsnArg::get_type(cx, arg).expect("NPE: arg.getType()")
			}
			InsnArgKind::RegisterArg(..) => RegisterArg::get_type(cx, arg),
			InsnArgKind::InsnWrapArg(..) => {
				let wrap_arg = arg;
				get_insn_compiler_type(cx, arg, InsnWrapArg::get_wrap_insn(cx, wrap_arg))
			}
			_ => {
				let msg: JStr = InsnArg::to_jstring(cx, arg);
				crate::jthrow!(
					crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION,
					"Unknown var type for: {}",
					msg
				)
			}
		}
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		abstract_visitor::to_jstring(self)
	}
}

/// Java `IMethodDetails.equals(Object)` as dispatched on the receiver's class:
/// `MethodNode.equals` (same class + `mthInfo.equals`), `ClspMethod.equals` (`instanceof
/// ClspMethod` + `methodInfo.equals`), identity for `SimpleMethodDetails` / `MutableMethodDetails`
/// (no `equals` override).
fn method_details_equals(root: &RootNode, a: &MethodDetails, b: &MethodDetails) -> bool {
	match (a, b) {
		(MethodDetails::Mth(x), MethodDetails::Mth(y)) => MethodNode::java_equals(root, *x, *y),
		(MethodDetails::Mth(_), _) => false,
		(MethodDetails::Clsp(x), MethodDetails::Clsp(y)) => ClspMethod::java_equals(root, *x, *y),
		(MethodDetails::Clsp(_), _) => false,
		(MethodDetails::Simple(x), MethodDetails::Simple(y)) => x.ptr_eq(y),
		(MethodDetails::Simple(_), _) => false,
		(MethodDetails::Mutable(x), MethodDetails::Mutable(y)) => x.ptr_eq(y),
		(MethodDetails::Mutable(_), _) => false,
	}
}

/// Java `private static boolean isStrictTypes(TypeCompareEnum result)`.
fn is_strict_types(result: TypeCompareEnum) -> bool {
	result.is_equal()
}

/// Java `private static boolean isTypeApplicable(TypeCompareEnum result)`.
fn is_type_applicable(result: TypeCompareEnum) -> bool {
	result.is_narrow_or_equal() || result == TypeCompareEnum::WIDER_BY_GENERIC
}

/// Java `private static ArgType getInsnCompilerType(InsnArg arg, InsnNode insn)`.
fn get_insn_compiler_type(cx: &Ctx<'_>, arg: ArgId, insn: InsnId) -> ArgType {
	match InsnNode::get_type(cx, insn) {
		InsnType::CAST | InsnType::CHECK_CAST => {
			// Java `((IndexInsnNode) insn).getIndexAsType()`
			if !matches!(cx.body().insns[insn].kind, InsnNodeKind::IndexInsnNode(..)) {
				panic!("ClassCastException: InsnNode cannot be cast to IndexInsnNode");
			}
			IndexInsnNode::get_index_as_type(cx, insn)
		}

		_ => {
			if let Some(result) = InsnNode::get_result(cx, insn) {
				return RegisterArg::get_type(cx, result);
			}
			// Java may return null here; every caller dereferences the element later
			// (`isTypeKnown()` / type compare), so the NPE is taken at this point.
			InsnArg::get_type(cx, arg).expect("NPE: arg.getType()")
		}
	}
}

impl IDexTreeVisitor for MethodInvokeVisitor {
	/// Inherited `AbstractVisitor.getName()`: `this.getClass().getSimpleName()`.
	fn get_name(&self) -> JStr {
		JStr::from("MethodInvokeVisitor")
	}

	/// Java `init(RootNode)` override: delegates to the inherent method.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		MethodInvokeVisitor::init(self, root)
	}

	/// Inherited `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, _cx: &mut Ctx<'_>, _cls: ClassId) -> JResult<bool> {
		// no op implementation
		Ok(true)
	}

	/// Java `visit(MethodNode)` override: delegates to the inherent method.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		MethodInvokeVisitor::visit_method_node(self, cx, mth)
	}
}

impl Default for MethodInvokeVisitor {
	fn default() -> Self {
		MethodInvokeVisitor::new()
	}
}

/// Java `@JadxVisitor` annotation on the class (elements as quoted in the class doc above);
/// read by `JadxVisitorsOrderTest` (see jadx_visitor.rs).
pub fn jadx_visitor() -> crate::core::dex::visitors::jadx_visitor::JadxVisitor {
	// JAVA: runAfter = { CodeShrinkVisitor.class, ModVisitor.class }
	const RUN_AFTER: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.shrink.CodeShrinkVisitor"),
		crate::java::JClass::of("jadx.core.dex.visitors.ModVisitor"),
	];
	// JAVA: runBefore = { SimplifyVisitor.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.SimplifyVisitor"),
	];
	crate::core::dex::visitors::jadx_visitor::JadxVisitor::new(JStr::from("MethodInvokeVisitor"), JStr::from("Process additional info for method invocation (overload, vararg)"))
		.with_run_after(RUN_AFTER)
		.with_run_before(RUN_BEFORE)
}
