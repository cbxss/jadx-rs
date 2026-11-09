// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/SignatureProcessor.java

use crate::core::deobf::name_mapper;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::parser::signature_parser::SignatureParser;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::nodes::utils::type_utils::TypeUtils;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::typeinference::type_compare_enum::TypeCompareEnum;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{ClassId, FieldId, MethodId, MethodInfoId};
use crate::core::dex::visitors::abstract_visitor;
use crate::java::exceptions::{java_try, EXCEPTION};
use crate::java::fmt::collection_to_string;
use crate::java::util::HashSet;
use crate::java::{JList, JResult, JStr, JStrBuilder};

/// Java `public class SignatureProcessor extends AbstractVisitor`.
///
/// Value class (TYPES.tsv scope `value`, identity equality). The Java field `private RootNode root`
/// is `Option</*&RootNode param*/>` in OWNERSHIP.tsv: it is not stored; every member that read
/// `this.root` receives the root as a parameter instead.
pub struct SignatureProcessor;

crate::java_object!(SignatureProcessor, "jadx.core.dex.visitors.SignatureProcessor");

impl SignatureProcessor {
	/// Implicit default constructor.
	pub fn new() -> SignatureProcessor {
		SignatureProcessor
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		abstract_visitor::to_jstring(self)
	}

	/// Java `private void parseClassSignature(ClassNode cls)`.
	fn parse_class_signature(&self, root: &mut RootNode, cls: ClassId) {
		let sp: Option<SignatureParser> = SignatureParser::from_node(&root.arenas.classes[cls]);
		let mut sp: SignatureParser = match sp {
			None => return,
			Some(sp) => sp,
		};
		let r: JResult<()> = java_try(|| {
			let mut generics: JList<ArgType> = sp.consume_generic_type_parameters();
			let mut parsed_super: Option<ArgType> = sp.consume_type();
			// PORTING.md §32 D1: the parsed types are new objects; their class names become shared
			// copies before anything else references them (`InfoStorage::dedup_arg_type`).
			root.get_info_storage_mut().dedup_arg_types(generics.elements_in_place());
			if let Some(t) = parsed_super.as_mut() {
				root.get_info_storage_mut().dedup_arg_type(t);
			}
			let super_class: Option<ArgType> = self.process_super_type(root, cls, parsed_super);
			let mut parsed_interfaces: JList<ArgType> = sp.consume_type_list();
			root.get_info_storage_mut().dedup_arg_types(parsed_interfaces.elements_in_place()); // §32 D1
			let interfaces: JList<ArgType> = self.process_interfaces(root, cls, parsed_interfaces);
			let result_generics: JList<ArgType> =
				fix_type_param_declarations(root, cls, generics, super_class.as_ref(), &interfaces);
			ClassNode::update_generic_cls_data(root, cls, result_generics, super_class, interfaces);
			Ok(())
		});
		match r {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Failed to parse class signature: ").append(sp.get_signature());
				ClassNode::add_warn_comment_string_throwable(root, cls, msg.build(), e);
			}
			// not an Exception (an Error): propagate
			Err(e) => e.rethrow::<()>().expect("unreachable: checked throwable from a body without throws"),
		}
	}

	/// Java `private ArgType processSuperType(ClassNode cls, ArgType parsedType)`.
	fn process_super_type(&self, root: &mut RootNode, cls: ClassId, parsed_type: Option<ArgType>) -> Option<ArgType> {
		let super_type: Option<ArgType> = ClassNode::get_super_class(root, cls);
		let parsed_obj: JStr = parsed_type.as_ref().expect("NPE: parsedType.getObject()").get_object();
		let cls_obj: JStr = ClassInfo::get_type(root, ClassNode::get_class_info(root, cls)).get_object();
		// JAVA: Objects.equals(String, String) -- both non-null here
		if parsed_obj == cls_obj {
			ClassNode::add_warn_comment_string(
				root,
				cls,
				JStr::from("Incorrect class signature: super class is equals to this class"),
			);
			return super_type;
		}
		self.best_cls_type(root, cls, parsed_type, super_type)
	}

	/// Parse, validate and update class interfaces types.
	///
	/// Java `private List<ArgType> processInterfaces(ClassNode cls, List<ArgType> parsedTypes)`.
	fn process_interfaces(&self, root: &mut RootNode, cls: ClassId, parsed_types: JList<ArgType>) -> JList<ArgType> {
		// JAVA: the returned list is cls.getInterfaces() itself when unchanged; it is only stored back
		// into the same class (updateGenericClsData), so a copy is equivalent.
		let interfaces: Vec<ArgType> = ClassNode::get_interfaces(root, cls).to_vec();
		if parsed_types.is_empty() {
			return JList::from(interfaces);
		}
		let parsed_count: i32 = parsed_types.len() as i32;
		let interfaces_count: i32 = interfaces.len() as i32;
		let mut result: JList<ArgType> = JList::with_capacity(interfaces_count as usize);
		let count: i32 = std::cmp::min(interfaces_count, parsed_count);
		for i in 0..interfaces_count {
			if i < count {
				let best = self.best_cls_type(
					root,
					cls,
					Some(parsed_types[i as usize].clone()),
					Some(interfaces[i as usize].clone()),
				);
				result.add(best.expect("NPE: list element"));
			} else {
				result.add(interfaces[i as usize].clone());
			}
		}
		if interfaces_count < parsed_count {
			let mut msg = JStrBuilder::new();
			msg.append_str("Unexpected interfaces in signature: ").append(&collection_to_string(
				&parsed_types[interfaces_count as usize..parsed_count as usize],
				|t: &ArgType| t.to_jstring(),
			));
			ClassNode::add_warn_comment_string(root, cls, msg.build());
		}
		result
	}

	/// Java `private ArgType bestClsType(ClassNode cls, ArgType candidateType, ArgType currentType)`.
	fn best_cls_type(
		&self,
		root: &mut RootNode,
		cls: ClassId,
		candidate_type: Option<ArgType>,
		current_type: Option<ArgType>,
	) -> Option<ArgType> {
		if self.validate_cls_type(root, cls, candidate_type.as_ref()) {
			return candidate_type;
		}
		current_type
	}

	/// Java `private boolean validateClsType(ClassNode cls, ArgType candidateType)`.
	fn validate_cls_type(&self, root: &mut RootNode, cls: ClassId, candidate_type: Option<&ArgType>) -> bool {
		let candidate_type: &ArgType = match candidate_type {
			None => return false,
			Some(t) => t,
		};
		if !candidate_type.is_object() {
			let mut msg = JStrBuilder::new();
			msg.append_str("Incorrect class signature, class is not an object: ").append(&candidate_type.to_jstring());
			ClassNode::add_warn_comment_string(root, cls, msg.build());
			return false;
		}
		true
	}

	/// Java `private void parseFieldSignature(FieldNode field)`.
	fn parse_field_signature(&self, root: &mut RootNode, field: FieldId) {
		let sp: Option<SignatureParser> = SignatureParser::from_node(&root.arenas.fields[field]);
		let mut sp: SignatureParser = match sp {
			None => return,
			Some(sp) => sp,
		};
		let cls: ClassId = FieldNode::get_parent_class(root, field);
		let r: JResult<()> = java_try(|| {
			let signature_type: Option<ArgType> = sp.consume_type();
			let mut signature_type: ArgType = match signature_type {
				None => return Ok(()),
				Some(t) => t,
			};
			root.get_info_storage_mut().dedup_arg_type(&mut signature_type); // PORTING.md §32 D1
			if !self.validate_inner_type_arg_type(root, &signature_type) {
				let mut msg = JStrBuilder::new();
				msg.append_str("Incorrect inner types in field signature: ").append(sp.get_signature());
				// JAVA: field.addWarnComment(...)
				root.arenas.fields[field].notification_attr_node.add_warn_comment_string(msg.build());
				return Ok(());
			}
			// JAVA: root.getTypeUtils().expandTypeVariables(cls, signatureType)
			let type_utils: TypeUtils = *root.get_type_utils(); // Copy value: frees the root borrow
			let type_: ArgType = type_utils.expand_type_variables_class_node_arg_type(root, cls, signature_type);
			let field_type: ArgType = FieldNode::get_type(root, field);
			if !self.validate_parsed_type(root, &type_, &field_type) {
				let mut msg = JStrBuilder::new();
				msg.append_str("Incorrect field signature: ").append(sp.get_signature());
				// JAVA: field.addInfoComment(...)
				root.arenas.fields[field].notification_attr_node.add_info_comment(msg.build());
				return Ok(());
			}
			FieldNode::update_type(root, field, type_);
			Ok(())
		});
		match r {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Field signature parse error: ").append(&FieldNode::get_name(root, field));
				ClassNode::add_warn_comment_string_throwable(root, cls, msg.build(), e);
			}
			// not an Exception (an Error): propagate
			Err(e) => e.rethrow::<()>().expect("unreachable: checked throwable from a body without throws"),
		}
	}

	/// Java `private void parseMethodSignature(MethodNode mth)`.
	fn parse_method_signature(&self, root: &mut RootNode, mth: MethodId) {
		let sp: Option<SignatureParser> = SignatureParser::from_node(&root.arenas.methods[mth]);
		let mut sp: SignatureParser = match sp {
			None => return,
			Some(sp) => sp,
		};
		let r: JResult<()> = java_try(|| {
			let mut type_parameters: JList<ArgType> = sp.consume_generic_type_parameters();
			// PORTING.md §32 D1: shared class names in the new parsed type objects.
			root.get_info_storage_mut().dedup_arg_types(type_parameters.elements_in_place());
			let args_count: i32 = MethodInfo::get_args_count(root, MethodNode::get_method_info(root, mth));
			let mut parsed_arg_types: JList<ArgType> = sp.consume_method_args(args_count);
			let mut parsed_ret_type: Option<ArgType> = sp.consume_type();
			root.get_info_storage_mut().dedup_arg_types(parsed_arg_types.elements_in_place()); // §32 D1
			if let Some(t) = parsed_ret_type.as_mut() {
				root.get_info_storage_mut().dedup_arg_type(t); // PORTING.md §32 D1
			}

			// JAVA: validateInnerType(parsedRetType) NPEs on a null parsedRetType (type.getInnerType())
			let parsed_ret_type: ArgType = parsed_ret_type.expect("NPE: type.getInnerType()");
			if !self.validate_inner_type_arg_type(root, &parsed_ret_type)
				|| !self.validate_inner_type_list(root, &parsed_arg_types)
			{
				let mut msg = JStrBuilder::new();
				msg.append_str("Incorrect inner types in method signature: ").append(sp.get_signature());
				MethodNode::add_warn_comment_string(root, mth, msg.build());
				return Ok(());
			}

			MethodNode::update_type_parameters(root, mth, type_parameters); // apply before expand args
			// JAVA: TypeUtils typeUtils = root.getTypeUtils();
			let type_utils: TypeUtils = *root.get_type_utils(); // Copy value: frees the root borrow
			let ret_type: ArgType = type_utils.expand_type_variables_method_node_arg_type(root, mth, parsed_ret_type);
			let root_ref: &mut RootNode = &mut *root;
			let arg_types: JList<ArgType> = utils::collection_map(&parsed_arg_types, |t: &ArgType| {
				type_utils.expand_type_variables_method_node_arg_type(root_ref, mth, t.clone())
			});

			if !self.validate_and_apply_types(root, mth, &sp, ret_type, arg_types) {
				// bad types -> reset typed parameters
				MethodNode::update_type_parameters(root, mth, JList::empty_list());
			}
			Ok(())
		});
		match r {
			Ok(()) => {}
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Failed to parse method signature: ").append(sp.get_signature());
				MethodNode::add_warn_comment_string_throwable(root, mth, msg.build(), e);
			}
			// not an Exception (an Error): propagate
			Err(e) => e.rethrow::<()>().expect("unreachable: checked throwable from a body without throws"),
		}
	}

	/// Java `private boolean validateAndApplyTypes(MethodNode mth, SignatureParser sp, ArgType retType,
	/// List<ArgType> argTypes)`.
	fn validate_and_apply_types(
		&self,
		root: &mut RootNode,
		mth: MethodId,
		sp: &SignatureParser,
		ret_type: ArgType,
		arg_types: JList<ArgType>,
	) -> bool {
		let r: JResult<bool> = java_try(|| {
			let mth_ret_type: ArgType = MethodInfo::get_return_type(root, MethodNode::get_method_info(root, mth));
			if !self.validate_parsed_type(root, &ret_type, &mth_ret_type) {
				let mut msg = JStrBuilder::new();
				msg.append_str("Incorrect return type in method signature: ").append(sp.get_signature());
				MethodNode::add_warn_comment_string(root, mth, msg.build());
				return Ok(false);
			}
			let checked_arg_types: Option<JList<ArgType>> = self.check_arg_types(root, mth, sp, arg_types);
			let checked_arg_types: JList<ArgType> = match checked_arg_types {
				None => return Ok(false),
				Some(l) => l,
			};
			MethodNode::update_types(root, mth, JList::unmodifiable(checked_arg_types.into_items()), ret_type);
			Ok(true)
		});
		match r {
			Ok(v) => v,
			Err(e) if e.is_instance_of(&EXCEPTION) => {
				let mut msg = JStrBuilder::new();
				msg.append_str("Type validation failed for signature: ").append(sp.get_signature());
				MethodNode::add_warn_comment_string_throwable(root, mth, msg.build(), e);
				false
			}
			// not an Exception (an Error): propagate
			Err(e) => e.rethrow::<bool>().expect("unreachable: checked throwable from a body without throws"),
		}
	}

	/// Java `private List<ArgType> checkArgTypes(MethodNode mth, SignatureParser sp,
	/// List<ArgType> parsedArgTypes)`. Java returns `null` for rejected types → `None`.
	fn check_arg_types(
		&self,
		root: &mut RootNode,
		mth: MethodId,
		sp: &SignatureParser,
		parsed_arg_types: JList<ArgType>,
	) -> Option<JList<ArgType>> {
		let mth_info: MethodInfoId = MethodNode::get_method_info(root, mth);
		// JAVA: mthInfo.getArgumentsTypes() -- immutable info list; copied so comments can be added
		let mth_arg_types: Vec<ArgType> = MethodInfo::get_arguments_types(root, mth_info).to_vec();
		let len: i32 = parsed_arg_types.len() as i32;
		if len != mth_arg_types.len() as i32 {
			if ClassNode::get_access_flags(root, MethodNode::get_parent_class(root, mth)).is_enum() {
				// ignore for enums
				return None;
			}
			if MethodInfo::is_constructor(root, mth_info) && !mth_arg_types.is_empty() && !parsed_arg_types.is_empty() {
				// add synthetic arg for outer class (see test TestGeneric8)
				let mut new_arg_types: JList<ArgType> = JList::from(parsed_arg_types.to_vec());
				new_arg_types.insert(0, mth_arg_types[0].clone());
				if new_arg_types.len() == mth_arg_types.len() {
					return Some(new_arg_types);
				}
			}
			let mut msg = JStrBuilder::new();
			msg.append_str("Incorrect args count in method signature: ").append(sp.get_signature());
			MethodNode::add_debug_comment(root, mth, msg.build());
			return None;
		}
		for i in 0..len {
			let parsed_type: &ArgType = &parsed_arg_types[i as usize];
			let mth_arg_type: &ArgType = &mth_arg_types[i as usize];
			if !self.validate_parsed_type(root, parsed_type, mth_arg_type) {
				let mut msg = JStrBuilder::new();
				msg.append_str("Incorrect types in method signature: ").append(sp.get_signature());
				MethodNode::add_warn_comment_string(root, mth, msg.build());
				return None;
			}
		}
		Some(parsed_arg_types)
	}

	/// Java `private boolean validateParsedType(ArgType parsedType, ArgType currentType)`.
	fn validate_parsed_type(&self, root: &RootNode, parsed_type: &ArgType, current_type: &ArgType) -> bool {
		let result: TypeCompareEnum =
			root.get_type_compare().get_ref().compare_types_arg_type_arg_type(root, parsed_type, current_type);
		if result == TypeCompareEnum::UNKNOWN
			&& parsed_type.is_object()
			&& !self.validate_full_cls_name(&parsed_type.get_object())
		{
			// ignore external invalid class names: may be a reserved words or garbage
			return false;
		}
		result != TypeCompareEnum::CONFLICT
	}

	/// Java `private boolean validateFullClsName(String fullClsName)`.
	fn validate_full_cls_name(&self, full_cls_name: &JStr) -> bool {
		if !name_mapper::is_valid_full_identifier(full_cls_name) {
			return false;
		}
		if full_cls_name.index_of_char(b'.' as u16) > 0 {
			for name_part in full_cls_name.split(&JStr::from("\\.")) {
				if !name_mapper::is_valid_identifier(&name_part) {
					return false;
				}
			}
		}
		true
	}

	/// Java `private boolean validateInnerType(List<ArgType> types)`
	/// (OVERLOADS.tsv: `validate_inner_type_list`).
	fn validate_inner_type_list(&self, root: &mut RootNode, types: &[ArgType]) -> bool {
		for type_ in types {
			if !self.validate_inner_type_arg_type(root, type_) {
				return false;
			}
		}
		true
	}

	/// Java `private boolean validateInnerType(ArgType type)`
	/// (OVERLOADS.tsv: `validate_inner_type_arg_type`).
	fn validate_inner_type_arg_type(&self, root: &mut RootNode, type_: &ArgType) -> bool {
		let inner_type: ArgType = match type_.get_inner_type() {
			None => return true,
			Some(t) => t,
		};
		// check in outer type has inner type as inner class
		let outer_type: Option<ArgType> = type_.get_outer_type();
		let outer_cls: Option<ClassId> =
			root.resolve_class_arg_type(&outer_type.expect("NPE: root.resolveClass(outerType)"));
		let outer_cls: ClassId = match outer_cls {
			None => {
				// can't check class not found
				return true;
			}
			Some(c) => c,
		};
		let inner_obj: JStr;
		if let Some(inner_outer_type) = inner_type.get_outer_type() {
			inner_obj = inner_outer_type.get_object();
			// "next" inner type will be processed at end of method
		} else {
			inner_obj = inner_type.get_object();
		}
		if !inner_obj.contains(&JStr::from(".")) {
			// short reference
			for inner_class in ClassNode::get_inner_classes(root, outer_cls).to_vec() {
				if ClassNode::get_short_name(root, inner_class) == inner_obj {
					return true;
				}
			}
			return false;
		}
		// full name
		let inner_cls: Option<ClassId> = root.resolve_class_string(&inner_obj);
		let inner_cls: ClassId = match inner_cls {
			None => return false,
			Some(c) => c,
		};
		if !ClassNode::java_equals(root, ClassNode::get_parent_class(root, inner_cls), outer_cls) {
			// not inner => fixing
			ClassNode::add_inner_class(root, outer_cls, inner_cls);
			let inner_cls_info = ClassNode::get_class_info(root, inner_cls);
			ClassInfo::convert_to_inner(root, inner_cls_info, outer_cls);
		}
		self.validate_inner_type_arg_type(root, &inner_type)
	}
}

impl Default for SignatureProcessor {
	fn default() -> Self {
		Self::new()
	}
}

impl IDexTreeVisitor for SignatureProcessor {
	/// Java `@Override public String getName()`.
	fn get_name(&self) -> JStr {
		JStr::from("SignatureProcessor")
	}

	/// Java `@Override public void init(RootNode root)`: `this.root = root;`.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// JAVA: this.root = root; -- root is passed explicitly (OWNERSHIP.tsv `/*&RootNode param*/`)
		Ok(())
	}

	/// Java `@Override public boolean visit(ClassNode cls) throws JadxException`
	/// (OVERLOADS.tsv: `visit_class_node`).
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		let root: &mut RootNode = &mut *cx.root;
		self.parse_class_signature(root, cls);
		// JAVA: for-each over cls.getFields() / cls.getMethods(); the bodies never change these lists
		// (only innerClasses / parentClass), so snapshots are equivalent.
		for field in ClassNode::get_fields(root, cls).to_vec() {
			self.parse_field_signature(root, field);
		}
		for mth in ClassNode::get_methods(root, cls).to_vec() {
			self.parse_method_signature(root, mth);
		}
		Ok(true)
	}

	/// Inherited `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		abstract_visitor::visit_method_node(cx, mth)
	}
}

/// Add missing type parameters from super type and interfaces to make code compilable
///
/// Java `private static List<ArgType> fixTypeParamDeclarations(ClassNode cls, List<ArgType> generics,
/// ArgType superClass, List<ArgType> interfaces)`.
fn fix_type_param_declarations(
	root: &mut RootNode,
	cls: ClassId,
	generics: JList<ArgType>,
	super_class: Option<&ArgType>,
	interfaces: &[ArgType],
) -> JList<ArgType> {
	if interfaces.is_empty() && *super_class.expect("NPE: superClass.equals(ArgType.OBJECT)") == *arg_type::OBJECT {
		return generics;
	}
	let mut type_params: HashSet<JStr> = HashSet::new();
	super_class
		.expect("NPE: superClass.visitTypes(..)")
		.visit_types(&mut |t: &ArgType| add_generic_type(&mut type_params, t));
	for i in interfaces {
		i.visit_types(&mut |t: &ArgType| add_generic_type(&mut type_params, t));
	}
	if type_params.is_empty() {
		return generics;
	}
	let known_type_params: Vec<ArgType>;
	if ClassNode::is_inner(root, cls) {
		let mut known: Vec<ArgType> = generics.to_vec();
		let r: &RootNode = &*root;
		ClassNode::visit_parent_classes(r, cls, &mut |r: &RootNode, p: ClassId| {
			known.extend(ClassNode::get_generic_type_parameters(r, p).iter().cloned());
		});
		known_type_params = known;
	} else {
		// JAVA: knownTypeParams = generics (read-only alias)
		known_type_params = generics.to_vec();
	}
	for decl_type_param in &known_type_params {
		type_params.remove(&decl_type_param.get_object());
	}
	if type_params.is_empty() {
		return generics;
	}
	let mut msg = JStrBuilder::new();
	msg.append_str("Add missing generic type declarations: ")
		.append(&collection_to_string(type_params.iter(), |s: &JStr| s.clone()));
	ClassNode::add_info_comment(root, cls, msg.build());
	let mut fixed_generics: JList<ArgType> = JList::with_capacity(generics.len() + type_params.len());
	fixed_generics.add_all(generics.into_iter());
	// JAVA: typeParams.stream().sorted() -- String natural order
	let mut sorted: Vec<JStr> = type_params.iter().cloned().collect();
	sorted.sort_by(|a, b| a.java_cmp(b));
	for s in sorted {
		fixed_generics.add(arg_type::generic_type_string(&s));
	}
	fixed_generics
}

/// Java `private static @Nullable Object addGenericType(Set<String> usedTypeParameters, ArgType t)`.
/// Always returns `null` (`None`) so `visitTypes` keeps visiting.
fn add_generic_type(used_type_parameters: &mut HashSet<JStr>, t: &ArgType) -> Option<()> {
	if t.is_generic_type() {
		used_type_parameters.add(t.get_object());
	}
	None
}
