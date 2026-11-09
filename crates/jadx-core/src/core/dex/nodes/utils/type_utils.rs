// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/utils/TypeUtils.java

//! Java `public class TypeUtils`.
//!
//! TYPES.tsv: scope `value`, equality `identity`. Its only field `root` is the `RootNode`
//! back-reference (OWNERSHIP.tsv `TypeUtils.root`: `/*&RootNode param*/`), so the struct has no
//! fields and every method takes `root` (or `cx` when it reads a method body) as a parameter.
//! Methods that only read `ArgType` values take neither.
//!
//! The struct is `Copy` so a caller holding `root.get_type_utils()` can copy it out before passing
//! `&mut RootNode` to a method (the Java object is stateless apart from `root`).

use crate::core::clsp::clsp_class::ClspClass;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::class_type_vars_attr::ClassTypeVarsAttr;
use crate::core::dex::attributes::nodes::method_type_vars_attr::{self, MethodTypeVarsAttr};
use crate::core::dex::attributes::nodes::notification_attr_node::NotificationAttrNode;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::instructions::args::insn_arg::InsnArg;
use crate::core::dex::instructions::base_invoke_node::BaseInvokeNode;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_method_details::{self, MethodDetails};
use crate::core::dex::nodes::insn_node::InsnNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::utils;
use crate::ir::context::Ctx;
use crate::ir::{ArgId, AttrRef, ClassId, ClspClassId, InsnId, MethodId};
use std::borrow::Cow;

use crate::java::util::{HashMap, HashSet};
use crate::java::{JStr, JStrBuilder};

/// Java `public class TypeUtils`. The `root` field is passed to each method instead.
#[derive(Clone, Copy, Default)]
pub struct TypeUtils {}

impl TypeUtils {
	/// Java `public TypeUtils(RootNode rootNode)`. Java calls `new TypeUtils(this)` inside the
	/// `RootNode` constructor; the root back-reference is a parameter of every method instead.
	pub fn new() -> TypeUtils {
		// JAVA: this.root = rootNode;
		TypeUtils {}
	}

	/// Java `public List<ArgType> getClassGenerics(ArgType type)`.
	/// Both sources are internal root-owned lists; `resolveClass` needs `&mut RootNode` (it
	/// interns). PORTING.md 31 b) C2(c): the list is borrowed, not copied (no Java caller mutates
	/// it; both callers only read its size and elements).
	pub fn get_class_generics<'r>(&self, root: &'r mut RootNode, type_: &ArgType) -> &'r [ArgType] {
		let class_node: Option<ClassId> = root.resolve_class_arg_type(type_);
		let root: &'r RootNode = &*root;
		if let Some(class_node) = class_node {
			return ClassNode::get_generic_type_parameters(root, class_node);
		}
		let cls_details: Option<ClspClassId> = root.get_clsp().get_cls_details(type_);
		match cls_details {
			None => &[],
			// JAVA: `generics == null ? Collections.emptyList() : generics` — `generics == null`
			// unreachable — OWNERSHIP.tsv ClspClass.typeParameters non-null (Vec<ArgType>).
			Some(cls_details) => ClspClass::get_type_parameters(root, cls_details),
		}
	}

	/// Java `@Nullable public ClassTypeVarsAttr getClassTypeVars(ArgType type)`.
	pub fn get_class_type_vars(&self, root: &mut RootNode, type_: &ArgType) -> Option<AttrRef<ClassTypeVarsAttr>> {
		let class_node: Option<ClassId> = root.resolve_class_arg_type(type_);
		let class_node = match class_node {
			None => return None,
			Some(class_node) => class_node,
		};
		let type_vars_attr: Option<AttrRef<ClassTypeVarsAttr>> =
			root.arenas.classes[class_node].get::<ClassTypeVarsAttr>(&a_type::CLASS_TYPE_VARS);
		if let Some(type_vars_attr) = type_vars_attr {
			return Some(type_vars_attr);
		}
		Some(self.build_class_type_vars_attr(root, class_node))
	}

	/// Java `public ArgType expandTypeVariables(ClassNode cls, ArgType type)`.
	/// Returns the same `ArgType` object (handle clone keeps identity).
	pub fn expand_type_variables_class_node_arg_type(&self, root: &mut RootNode, cls: ClassId, type_: ArgType) -> ArgType {
		if type_.contains_type_variable() {
			let type_vars: Vec<ArgType> = get_known_type_vars_at_class(&*root, cls);
			self.expand_type_var(&mut root.arenas.classes[cls].notification_attr_node, &type_, &type_vars);
		}
		type_
	}

	/// Java `public ArgType expandTypeVariables(MethodNode mth, ArgType type)`.
	/// Returns the same `ArgType` object (handle clone keeps identity).
	pub fn expand_type_variables_method_node_arg_type(&self, root: &mut RootNode, mth: MethodId, type_: ArgType) -> ArgType {
		if type_.contains_type_variable() {
			// Java passes the `Set<ArgType>` as a `Collection`; iterated in the set's order.
			let type_vars: Vec<ArgType> = self.get_known_type_vars_at_method(root, mth).iter().cloned().collect();
			self.expand_type_var(&mut root.arenas.methods[mth].notification_attr_node, &type_, &type_vars);
		}
		type_
	}

	/// Java `private void expandTypeVar(NotificationAttrNode node, ArgType type, Collection<ArgType> typeVars)`.
	/// `typeVars` is the Java collection in its iteration order.
	fn expand_type_var(&self, node: &mut NotificationAttrNode, type_: &ArgType, type_vars: &[ArgType]) {
		if type_vars.is_empty() {
			return;
		}
		let mut all_extends_empty = true;
		for arg_type in type_vars {
			if utils::not_empty_collection(Some(&*arg_type.get_extend_types())) {
				all_extends_empty = false;
				break;
			}
		}
		if all_extends_empty {
			return;
		}
		type_.visit_types::<()>(&mut |t: &ArgType| {
			if t.is_generic_type() {
				let type_var_name: JStr = t.get_object();
				for type_var in type_vars {
					if type_var.get_object() == type_var_name {
						t.set_extend_types(type_var.get_extend_types());
						return None;
					}
				}
				let mut sb = JStrBuilder::new();
				sb.append_str("Unknown type variable: ");
				sb.append(&type_var_name);
				sb.append_str(" in type: ");
				sb.append(&type_.to_jstring());
				node.add_warn_comment_string(sb.build());
			}
			None
		});
	}

	/// Java `public Set<ArgType> getKnownTypeVarsAtMethod(MethodNode mth)`.
	/// Java returns the attribute's internal set; the set lives inside an `AttrRef`, so a copy is
	/// returned (no Java caller mutates it).
	pub fn get_known_type_vars_at_method(&self, root: &mut RootNode, mth: MethodId) -> HashSet<ArgType> {
		let type_vars_attr: Option<AttrRef<MethodTypeVarsAttr>> =
			root.arenas.methods[mth].get::<MethodTypeVarsAttr>(&a_type::METHOD_TYPE_VARS);
		if let Some(type_vars_attr) = type_vars_attr {
			return type_vars_attr.get_ref().get_type_vars().clone();
		}
		let type_vars: HashSet<ArgType> = collect_known_type_vars_at_method(&*root, mth);
		let vars_attr: AttrRef<MethodTypeVarsAttr> = method_type_vars_attr::build(type_vars);
		root.arenas.methods[mth].add_attr_i_jadx_attribute(vars_attr.clone().upcast(|a| a as _));
		let result = vars_attr.get_ref().get_type_vars().clone();
		result
	}

	/// Search for unknown type vars at current method. Return only first.
	///
	/// Java `@Nullable public ArgType checkForUnknownTypeVars(MethodNode mth, ArgType checkType)`.
	/// Returns unknown type var, `None` if not found.
	pub fn check_for_unknown_type_vars(&self, root: &mut RootNode, mth: MethodId, check_type: &ArgType) -> Option<ArgType> {
		let known_type_vars: HashSet<ArgType> = self.get_known_type_vars_at_method(root, mth);
		check_type.visit_types(&mut |type_: &ArgType| {
			if type_.is_generic_type() && !known_type_vars.contains(type_) {
				return Some(type_.clone());
			}
			None
		})
	}

	/// Java `public boolean containsUnknownTypeVar(MethodNode mth, ArgType type)`.
	pub fn contains_unknown_type_var(&self, root: &mut RootNode, mth: MethodId, type_: &ArgType) -> bool {
		self.check_for_unknown_type_vars(root, mth, type_).is_some()
	}

	/// Replace generic types in `typeWithGeneric` using instance types.
	///
	/// Example:
	/// - `instanceType: Set<String>`
	/// - `typeWithGeneric: Iterator<E>`
	/// - `return: Iterator<String>`
	///
	/// Java `@Nullable public ArgType replaceClassGenerics(ArgType instanceType, ArgType typeWithGeneric)`.
	pub fn replace_class_generics_arg_type_arg_type(
		&self,
		root: &mut RootNode,
		instance_type: &ArgType,
		type_with_generic: &ArgType,
	) -> Option<ArgType> {
		self.replace_class_generics_arg_type_arg_type_arg_type(root, instance_type, instance_type, type_with_generic)
	}

	/// Java `@Nullable public ArgType replaceClassGenerics(ArgType instanceType, ArgType genericSourceType,
	/// ArgType typeWithGeneric)`.
	pub fn replace_class_generics_arg_type_arg_type_arg_type(
		&self,
		root: &mut RootNode,
		instance_type: &ArgType,
		generic_source_type: &ArgType,
		type_with_generic: &ArgType,
	) -> Option<ArgType> {
		// JAVA: `typeWithGeneric == null || genericSourceType == null` -> return null — unreachable:
		// every Java caller passes non-null types (PORTING.md resolved question 3).
		let type_vars: Option<AttrRef<ClassTypeVarsAttr>> = self.get_class_type_vars(root, instance_type);
		// PORTING.md 31 b) C2(c): Java passes the attribute's internal map as `addition` with an
		// empty `base`, so `mergeTypeMaps` returns it unmodified (aliased); it is never mutated
		// afterwards (only ever the `base` of later merges, and `mergeTypeMaps` only mutates
		// `addition`). It is borrowed here instead of copied. The later mappings are computed in
		// the same order as Java (they do not read the attribute) and merged with the same rules.
		let mut additions: Vec<HashMap<ArgType, ArgType>> = Vec::new();
		additions.push(self.get_type_variables_mapping(root, instance_type));
		let mut outer_type: Option<ArgType> = instance_type.get_outer_type();
		while let Some(outer) = outer_type {
			additions.push(self.get_type_variables_mapping(root, &outer));
			outer_type = outer.get_outer_type();
		}
		let attr_ref = type_vars.as_ref().map(|t| t.get_ref());
		// Java `Collections.emptyMap()` when there is no attribute.
		let empty: HashMap<ArgType, ArgType> = HashMap::new();
		let first: &HashMap<ArgType, ArgType> = match &attr_ref {
			Some(attr) => attr.get_type_vars_map_for(generic_source_type),
			None => &empty,
		};
		let mut type_vars_map: Cow<'_, HashMap<ArgType, ArgType>> = Cow::Borrowed(first);
		for addition in additions {
			type_vars_map = merge_type_maps_cow(type_vars_map, addition);
		}
		self.replace_type_variables_using_map(type_with_generic, &type_vars_map)
	}

	/// Java `public Map<ArgType, ArgType> getTypeVariablesMapping(ArgType clsType)`.
	/// Returns a new map (Java's `Collections.emptyMap()` → a new empty map).
	pub fn get_type_variables_mapping(&self, root: &mut RootNode, cls_type: &ArgType) -> HashMap<ArgType, ArgType> {
		if !cls_type.is_generic() {
			return HashMap::new();
		}
		// Java `root.getTypeUtils().getClassGenerics(clsType)`: the handle is copied out first.
		let type_utils: TypeUtils = *root.get_type_utils();
		let type_parameters: &[ArgType] = type_utils.get_class_generics(root, cls_type);
		if type_parameters.is_empty() {
			return HashMap::new();
		}
		let actual_types: Option<&[ArgType]> = cls_type.get_generic_types().map(|l| &l[..]);
		if utils::is_empty_collection(actual_types) {
			return HashMap::new();
		}
		let actual_types: &[ArgType] = actual_types.expect("NPE: actualTypes");
		let generic_params_count = actual_types.len();
		if generic_params_count != type_parameters.len() {
			return HashMap::new();
		}
		let mut replace_map: HashMap<ArgType, ArgType> = HashMap::with_capacity(generic_params_count);
		for i in 0..generic_params_count {
			let actual_type: &ArgType = &actual_types[i];
			let mut type_var: ArgType = type_parameters[i].clone();
			// JAVA: `typeVar.getExtendTypes() != null` — always true: `ArgType::get_extend_types`
			// returns a non-null list (OWNERSHIP.tsv ArgType.GenericType.extendTypes non-null).
			{
				// force short form (only type var name)
				type_var = arg_type::generic_type_string(&type_var.get_object());
			}
			replace_map.insert(type_var, actual_type.clone());
		}
		replace_map
	}

	/// Java `public Map<ArgType, ArgType> getTypeVarMappingForInvoke(BaseInvokeNode invokeInsn)`.
	pub fn get_type_var_mapping_for_invoke(&self, cx: &mut Ctx<'_>, invoke_insn: InsnId) -> HashMap<ArgType, ArgType> {
		// Java `root.getMethodUtils()`: the stateless handle is cloned out so `cx` can be lent mutably.
		let method_utils = cx.root.get_method_utils().clone();
		let mth_details: Option<MethodDetails> = method_utils.get_method_details_base_invoke_node(cx, invoke_insn);
		let mth_details = match mth_details {
			None => return HashMap::new(),
			Some(mth_details) => mth_details,
		};
		let mut map: HashMap<ArgType, ArgType> =
			HashMap::with_capacity(1i32.wrapping_add(InsnNode::get_args_count(cx, invoke_insn)) as usize);
		add_type_var_mapping(
			cx,
			&mut map,
			Some(&i_method_details::get_return_type(&*cx.root, &mth_details)),
			InsnNode::get_result(cx, invoke_insn),
		);
		let arg_count: i32 = std::cmp::min(
			i_method_details::get_arg_types(&*cx.root, &mth_details).len() as i32,
			InsnNode::get_args_count(cx, invoke_insn).wrapping_sub(BaseInvokeNode::get_first_arg_offset(cx, invoke_insn)),
		);
		for i in 0..arg_count {
			let arg_types: Vec<ArgType> = i_method_details::get_arg_types(&*cx.root, &mth_details);
			let arg: ArgId =
				InsnNode::get_arg(cx, invoke_insn, i.wrapping_add(BaseInvokeNode::get_first_arg_offset(cx, invoke_insn)));
			add_type_var_mapping(cx, &mut map, Some(&arg_types[i as usize]), Some(arg));
		}
		map
	}

	/// Java `@Nullable public ArgType replaceMethodGenerics(BaseInvokeNode invokeInsn, IMethodDetails details,
	/// ArgType typeWithGeneric)`.
	pub fn replace_method_generics(
		&self,
		cx: &Ctx<'_>,
		invoke_insn: InsnId,
		details: &MethodDetails,
		type_with_generic: &ArgType,
	) -> Option<ArgType> {
		// JAVA: `typeWithGeneric == null` -> return null — unreachable: no Java caller passes null
		// (PORTING.md resolved question 3).
		let method_arg_types: Vec<ArgType> = i_method_details::get_arg_types(&*cx.root, details);
		if method_arg_types.is_empty() {
			return None;
		}
		let first_arg_offset: i32 = BaseInvokeNode::get_first_arg_offset(cx, invoke_insn);
		let args_count = method_arg_types.len() as i32;
		for i in 0..args_count {
			let method_arg_type: &ArgType = &method_arg_types[i as usize];
			let insn_arg: ArgId = InsnNode::get_arg(cx, invoke_insn, i.wrapping_add(first_arg_offset));
			let insn_type: Option<ArgType> = InsnArg::get_type(cx, insn_arg);
			if method_arg_type == type_with_generic {
				return insn_type;
			}
		}
		// TODO build complete map for type variables
		None
	}

	/// Java `@Nullable public ArgType replaceTypeVariablesUsingMap(ArgType replaceType, Map<ArgType, ArgType> replaceMap)`.
	pub fn replace_type_variables_using_map(
		&self,
		replace_type: &ArgType,
		replace_map: &HashMap<ArgType, ArgType>,
	) -> Option<ArgType> {
		if replace_map.is_empty() {
			return None;
		}
		if replace_type.is_generic_type() {
			return replace_map.get(replace_type).cloned();
		}
		if replace_type.is_array() {
			let replaced: Option<ArgType> = self.replace_type_variables_using_map(
				&replace_type.get_array_element().expect("NPE: ArgType.getArrayElement()"),
				replace_map,
			);
			let replaced = match replaced {
				None => return None,
				Some(replaced) => replaced,
			};
			return Some(arg_type::array_arg_type(&replaced));
		}

		let wildcard_type: Option<ArgType> = replace_type.get_wildcard_type();
		if let Some(wildcard_type) = wildcard_type {
			if wildcard_type.contains_type_variable() {
				let new_wildcard_type: Option<ArgType> = self.replace_type_variables_using_map(&wildcard_type, replace_map);
				let new_wildcard_type = match new_wildcard_type {
					None => return None,
					Some(new_wildcard_type) => new_wildcard_type,
				};
				return Some(arg_type::wildcard_arg_type_wildcard_bound(
					&new_wildcard_type,
					replace_type.get_wildcard_bound().expect("NPE: ArgType.getWildcardBound()"),
				));
			}
		}

		if replace_type.is_generic() {
			let outer_type: Option<ArgType> = replace_type.get_outer_type();
			if let Some(outer_type) = outer_type {
				let replaced_outer: Option<ArgType> = self.replace_type_variables_using_map(&outer_type, replace_map);
				let replaced_outer = match replaced_outer {
					None => return None,
					Some(replaced_outer) => replaced_outer,
				};
				let inner_type: ArgType = replace_type.get_inner_type().expect("NPE: ArgType.getInnerType()");
				let replaced_inner: Option<ArgType> = self.replace_type_variables_using_map(&inner_type, replace_map);
				return Some(arg_type::outer_generic(
					&replaced_outer,
					match &replaced_inner {
						None => &inner_type,
						Some(replaced_inner) => replaced_inner,
					},
				));
			}
			let generic_types: Option<&[ArgType]> = replace_type.get_generic_types().map(|l| &l[..]);
			if utils::not_empty_collection(generic_types) {
				let new_types = utils::collection_map(generic_types.expect("NPE: genericTypes"), |t: &ArgType| {
					let type_: Option<ArgType> = self.replace_type_variables_using_map(t, replace_map);
					match type_ {
						None => t.clone(),
						Some(type_) => type_,
					}
				});
				return Some(arg_type::generic_arg_type_list(replace_type, new_types));
			}
		}
		None
	}

	/// Java `private ClassTypeVarsAttr buildClassTypeVarsAttr(ClassNode cls)`.
	fn build_class_type_vars_attr(&self, root: &mut RootNode, cls: ClassId) -> AttrRef<ClassTypeVarsAttr> {
		let mut map: HashMap<JStr, HashMap<ArgType, ArgType>> = HashMap::new();
		let current_cls_type: ArgType = ClassInfo::get_type(&*root, ClassNode::get_class_info(&*root, cls)).clone();
		let current_mapping: HashMap<ArgType, ArgType> = self.get_type_variables_mapping(root, &current_cls_type);
		map.insert(current_cls_type.get_object(), current_mapping);

		ClassNode::visit_super_types(root, cls, &mut |root: &mut RootNode, parent: &ArgType, type_: &ArgType| {
			let current_vars: Option<&[ArgType]> = type_.get_generic_types().map(|l| &l[..]);
			if utils::is_empty_collection(current_vars) {
				return;
			}
			let current_vars: &[ArgType] = current_vars.expect("NPE: currentVars");
			let vars_count = current_vars.len();
			let source_type_vars: &[ArgType] = self.get_class_generics(root, type_);
			if vars_count == source_type_vars.len() {
				let mut vars_map: HashMap<ArgType, ArgType> = HashMap::with_capacity(vars_count);
				{
					let parent_type_map: Option<&HashMap<ArgType, ArgType>> = map.get(&parent.get_object());
					for i in 0..vars_count {
						let current_type_var: &ArgType = &current_vars[i];
						let result_type: Option<ArgType> = match parent_type_map {
							Some(parent_type_map) => parent_type_map.get(current_type_var).cloned(),
							None => None,
						};
						vars_map.insert(
							source_type_vars[i].clone(),
							match result_type {
								Some(result_type) => result_type,
								None => current_type_var.clone(),
							},
						);
					}
				}
				map.insert(type_.get_object(), vars_map);
			}
		});
		// JAVA: the class's internal generics list is shared with the attribute; copied here (the
		// class replaces, never mutates, its list).
		let current_type_vars: Vec<ArgType> = ClassNode::get_generic_type_parameters(&*root, cls).to_vec();
		let type_vars_attr: AttrRef<ClassTypeVarsAttr> = AttrRef::new(ClassTypeVarsAttr::new(current_type_vars, map));
		root.arenas.classes[cls].add_attr_i_jadx_attribute(type_vars_attr.clone().upcast(|a| a as _));
		type_vars_attr
	}

	/// Java `public void visitSuperTypes(ArgType type, BiConsumer<ArgType, ArgType> consumer)`.
	/// Associated fn (TypeUtils is stateless): `ClassNode::visit_super_types` and this function
	/// recurse into each other; the consumer receives the root (Java's consumers read it).
	pub fn visit_super_types(
		root: &mut RootNode,
		type_: &ArgType,
		consumer: &mut dyn FnMut(&mut RootNode, &ArgType, &ArgType),
	) {
		let cls: Option<ClassId> = root.resolve_class_arg_type(type_);
		if let Some(cls) = cls {
			ClassNode::visit_super_types(root, cls, consumer);
		} else {
			let clsp_class: Option<ClspClassId> = root.get_clsp().get_cls_details(type_);
			if let Some(clsp_class) = clsp_class {
				// The clsp parents list is never mutated during the visit; copied so the consumer
				// and the recursion can take `&mut RootNode`.
				let parents: Vec<ArgType> =
					ClspClass::get_parents(&*root, clsp_class).expect("NPE: ClspClass.parents").to_vec();
				for super_type in &parents {
					if *super_type != *arg_type::OBJECT {
						consumer(root, type_, super_type);
						TypeUtils::visit_super_types(root, super_type, consumer);
					}
				}
			}
		}
	}
}

/// Java `private static Collection<ArgType> getKnownTypeVarsAtClass(ClassNode cls)`.
/// The returned collection is materialized in Java's iteration order (a `HashSet` for inner
/// classes, otherwise the class's generics list).
fn get_known_type_vars_at_class(root: &RootNode, cls: ClassId) -> Vec<ArgType> {
	if ClassNode::is_inner(root, cls) {
		// Java `new HashSet<>(Collection c)` (JDK 19+): `HashMap.newHashMap(Math.max(c.size(), 12))`
		// = initial capacity `ceil(n / 0.75)`, then `addAll(c)` (the capacity decides iteration order).
		let generics: &[ArgType] = ClassNode::get_generic_type_parameters(root, cls);
		let num_mappings = std::cmp::max(generics.len(), 12);
		let mut type_vars: HashSet<ArgType> = HashSet::with_capacity((num_mappings as f64 / 0.75f64).ceil() as usize);
		for t in generics {
			type_vars.add(t.clone());
		}
		ClassNode::visit_parent_classes(root, cls, &mut |root: &RootNode, parent: ClassId| {
			for t in ClassNode::get_generic_type_parameters(root, parent) {
				type_vars.add(t.clone());
			}
		});
		return type_vars.iter().cloned().collect();
	}
	ClassNode::get_generic_type_parameters(root, cls).to_vec()
}

/// Java `private static Set<ArgType> collectKnownTypeVarsAtMethod(MethodNode mth)`.
fn collect_known_type_vars_at_method(root: &RootNode, mth: MethodId) -> HashSet<ArgType> {
	let mut type_vars: HashSet<ArgType> = HashSet::new();
	for t in get_known_type_vars_at_class(root, MethodNode::get_parent_class(root, mth)) {
		type_vars.add(t);
	}
	for t in MethodNode::get_type_parameters(root, mth) {
		type_vars.add(t.clone());
	}
	// JAVA: `typeVars.isEmpty() ? Collections.emptySet() : typeVars` — the empty set is a new
	// empty set here (the caller only passes it to `MethodTypeVarsAttr.build`, which returns EMPTY).
	if type_vars.is_empty() {
		HashSet::new()
	} else {
		type_vars
	}
}

/// PORTING.md 31 b) C2(c): `mergeTypeMaps` with a possibly borrowed `base` (same rules: an empty
/// `base` returns `addition`, an empty `addition` returns `base`, else a new map of `base` with
/// values remapped through `addition`, then all of `addition`).
fn merge_type_maps_cow<'a>(
	base: Cow<'a, HashMap<ArgType, ArgType>>,
	mut addition: HashMap<ArgType, ArgType>,
) -> Cow<'a, HashMap<ArgType, ArgType>> {
	if base.is_empty() {
		return Cow::Owned(addition);
	}
	if addition.is_empty() {
		return base;
	}
	let mut map: HashMap<ArgType, ArgType> = HashMap::with_capacity(base.len() + addition.len());
	for (key, value) in base.iter() {
		let type_: Option<ArgType> = addition.remove(value);
		if let Some(type_) = type_ {
			map.insert(key.clone(), type_);
		} else {
			map.insert(key.clone(), value.clone());
		}
	}
	// Java `map.putAll(addition)`.
	for (key, value) in addition.iter() {
		map.insert(key.clone(), value.clone());
	}
	Cow::Owned(map)
}

/// Java `private static void addTypeVarMapping(Map<ArgType, ArgType> map, ArgType typeVar, InsnArg arg)`.
fn add_type_var_mapping(cx: &Ctx<'_>, map: &mut HashMap<ArgType, ArgType>, type_var: Option<&ArgType>, arg: Option<ArgId>) {
	let (type_var, arg) = match (type_var, arg) {
		(Some(type_var), Some(arg)) if type_var.is_type_known() => (type_var, arg),
		_ => return,
	};
	if type_var.is_generic_type() {
		// `arg.getType()` is never null here: RegisterArg falls back to UNKNOWN, InsnWrapArg sets
		// the result type or UNKNOWN, LiteralArg/NamedArg are typed in their constructors.
		map.insert(type_var.clone(), InsnArg::get_type(cx, arg).expect("NPE: TypeUtils.java:257: arg.getType()"));
	}
	// TODO: resolve inner type vars: 'List<T> -> List<String>' to 'T -> String'
}
