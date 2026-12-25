// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/OverrideMethodVisitor.java

use std::sync::Arc;

use crate::core::clsp::clsp_class::ClspClass;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::method_bridge_attr::MethodBridgeAttr;
use crate::core::dex::attributes::nodes::method_override_attr::{self, MethodOverrideAttr};
use crate::core::dex::attributes::nodes::rename_reason_attr::RenameReasonAttr;
use crate::core::dex::info::access_info::AccessInfo;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::{self, MethodInfo};
use crate::core::dex::instructions::args::arg_type::{self, ArgType};
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_method_details::{self, MethodDetails, MethodDetailsKey};
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::nodes::utils::type_utils::TypeUtils;
use crate::core::dex::visitors::abstract_visitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::jadx_visitor::JadxVisitor;
use crate::core::dex::visitors::typeinference::type_compare_enum::TypeCompareEnum;
use crate::core::utils::exceptions::jadx_runtime_exception::JADX_RUNTIME_EXCEPTION;
use crate::core::utils::utils;
use crate::ir::context::{Attr, Ctx, JavaToString};
use crate::ir::{AttrRef, ClassId, ClspMethodId, MethodId, Shared};
use crate::java::fmt::collection_to_string;
use crate::java::util::{HashSet, LinkedHashSet};
use crate::java::{JList, JResult, JStr, JStrBuilder};
use crate::jthrow;

/// Java annotation on the class:
/// `@JadxVisitor(name = "OverrideMethodVisitor", desc = "Mark override methods and revert type
/// erasure", runBefore = { TypeInferenceVisitor.class, RenameVisitor.class })`.
pub fn jadx_visitor() -> JadxVisitor {
	// JAVA: runBefore = { TypeInferenceVisitor.class, RenameVisitor.class }
	const RUN_BEFORE: &[crate::java::JClass] = &[
		crate::java::JClass::of("jadx.core.dex.visitors.typeinference.TypeInferenceVisitor"),
		crate::java::JClass::of("jadx.core.dex.visitors.rename.RenameVisitor"),
	];
	JadxVisitor::new(
		JStr::from("OverrideMethodVisitor"),
		JStr::from("Mark override methods and revert type erasure"),
	)
		.with_run_before(RUN_BEFORE)
}

/// Java:
/// ```java
/// @JadxVisitor(
/// 		name = "OverrideMethodVisitor",
/// 		desc = "Mark override methods and revert type erasure",
/// 		runBefore = {
/// 				TypeInferenceVisitor.class,
/// 				RenameVisitor.class
/// 		}
/// )
/// public class OverrideMethodVisitor extends AbstractVisitor
/// ```
///
/// Value class (TYPES.tsv scope `value`, identity equality), no fields.
pub struct OverrideMethodVisitor;

crate::java_object!(OverrideMethodVisitor, "jadx.core.dex.visitors.OverrideMethodVisitor");

impl Default for OverrideMethodVisitor {
	fn default() -> Self {
		OverrideMethodVisitor::new()
	}
}

impl OverrideMethodVisitor {
	/// Implicit default constructor.
	pub fn new() -> OverrideMethodVisitor {
		OverrideMethodVisitor
	}

	/// Inherited `AbstractVisitor.toString()`: `getName()`.
	pub fn to_jstring(&self) -> JStr {
		abstract_visitor::to_jstring(self)
	}

	/// Java `@Override public boolean visit(ClassNode cls) throws JadxException`
	/// (OVERLOADS.tsv: `visit_class_node`).
	pub fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		let super_data: Option<SuperTypesData> = self.collect_super_types_class_node(&mut *cx.root, cls);
		if let Some(super_data) = super_data {
			// Java for-each over `cls.getMethods()`: the body never adds/removes class methods.
			let methods: Vec<MethodId> = ClassNode::get_methods(&*cx.root, cls).to_vec();
			for mth in methods {
				self.process_mth(cx, mth, &super_data);
			}
		}
		Ok(true)
	}

	/// Java `private void processMth(MethodNode mth, SuperTypesData superData)`.
	fn process_mth(&self, cx: &mut Ctx<'_>, mth: MethodId, super_data: &SuperTypesData) {
		if MethodNode::is_constructor(&*cx.root, mth)
			|| MethodNode::get_access_flags(&*cx.root, mth).is_static()
			|| MethodNode::get_access_flags(&*cx.root, mth).is_private()
		{
			return;
		}
		let attr: Option<AttrRef<MethodOverrideAttr>> = self.process_override_methods(cx, mth, super_data);
		if let Some(attr) = attr {
			if attr.get_ref().get_base_methods().is_empty() {
				let override_list: JStr = override_list_to_string(cx, &attr);
				jthrow!(JADX_RUNTIME_EXCEPTION, "No base methods for override attribute: {}", override_list);
			}
			let as_attr: AttrRef<dyn Attr> = attr.clone().upcast(|a| a as _);
			cx.root.arenas.methods[mth].add_attr_i_jadx_attribute(as_attr);
			let base_methods: Vec<MethodDetails> = attr.get_ref().get_base_methods().iter().map(|k| k.details().clone()).collect();
			let base_mth: Option<MethodDetails> = utils::get_one_collection(Some(base_methods));
			if let Some(base_mth) = base_mth {
				let mut updated: bool = self.fix_method_return_type(cx, mth, &base_mth, super_data);
				updated |= self.fix_method_arg_types(cx, mth, &base_mth, super_data);
				if updated {
					// check if new signature cause method collisions
					let rename_valid: bool = cx.root.get_args().is_rename_valid();
					self.check_method_signature_collisions(cx, mth, rename_valid);
				}
			}
		}
	}

	/// Java `private MethodOverrideAttr processOverrideMethods(MethodNode mth, SuperTypesData superData)`.
	fn process_override_methods(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		super_data: &SuperTypesData,
	) -> Option<AttrRef<MethodOverrideAttr>> {
		let result: Option<AttrRef<MethodOverrideAttr>> =
			cx.root.arenas.methods[mth].get::<MethodOverrideAttr>(&a_type::METHOD_OVERRIDE);
		if result.is_some() {
			return result;
		}
		let cls: ClassId = MethodNode::get_parent_class(&*cx.root, mth);
		let signature: JStr =
			MethodInfo::make_signature_boolean(&*cx.root, MethodNode::get_method_info(&*cx.root, mth), false);
		let mut override_list: Vec<MethodDetails> = Vec::new();
		let mut base_methods: HashSet<MethodDetailsKey> = HashSet::new();
		for super_type in super_data.get_super_types().iter() {
			let class_node: Option<ClassId> = cx.root.resolve_class_arg_type(super_type);
			if let Some(class_node) = class_node {
				let ovrd_mth: Option<MethodId> = self.search_overridden_method(cx, class_node, mth, &signature);
				if let Some(ovrd_mth) = ovrd_mth {
					if self.is_method_visible_in_cls(&*cx.root, ovrd_mth, cls) {
						override_list.push(MethodDetails::Mth(ovrd_mth));
						let attr: Option<AttrRef<MethodOverrideAttr>> =
							cx.root.arenas.methods[ovrd_mth].get::<MethodOverrideAttr>(&a_type::METHOD_OVERRIDE);
						if let Some(attr) = attr {
							self.add_base_method(&*cx.root, super_data, &override_list, &mut base_methods, super_type);
							return self.build_override_attr(cx, mth, override_list, base_methods, Some(attr));
						}
					}
				}
			} else {
				let cls_details = cx.root.get_clsp().get_cls_details(super_type);
				if let Some(cls_details) = cls_details {
					ClspClass::load_methods(&mut *cx.root, cls_details);
					let methods_map = ClspClass::get_methods_map(&*cx.root, cls_details);
					let mut found: Option<ClspMethodId> = None;
					for (mth_short_id, value) in methods_map.iter() {
						// do not check full signature, classpath methods can be trusted
						// i.e. doesn't contain methods with same signature in one class
						if mth_short_id.starts_with(&signature) {
							found = Some(*value);
							break;
						}
					}
					if let Some(found) = found {
						override_list.push(MethodDetails::Clsp(found));
					}
				}
			}
			self.add_base_method(&*cx.root, super_data, &override_list, &mut base_methods, super_type);
		}
		self.build_override_attr(cx, mth, override_list, base_methods, None)
	}

	/// Java `private void addBaseMethod(SuperTypesData superData, List<IMethodDetails> overrideList,
	/// Set<IMethodDetails> baseMethods, ArgType superType)`.
	fn add_base_method(
		&self,
		root: &RootNode,
		super_data: &SuperTypesData,
		override_list: &[MethodDetails],
		base_methods: &mut HashSet<MethodDetailsKey>,
		super_type: &ArgType,
	) {
		if super_data.get_end_types().contains(&super_type.get_object()) {
			let last: Option<&MethodDetails> = utils::last_list(override_list);
			if let Some(last) = last {
				base_methods.add(MethodDetailsKey::new(root, last.clone()));
			}
		}
	}

	/// Java `@Nullable private MethodNode searchOverriddenMethod(ClassNode cls, MethodNode mth,
	/// String signature)`.
	fn search_overridden_method(
		&self,
		cx: &mut Ctx<'_>,
		cls: ClassId,
		mth: MethodId,
		signature: &JStr,
	) -> Option<MethodId> {
		// search by exact full signature (with return value) to fight obfuscation (see test
		// 'TestOverrideWithSameName')
		let short_id: &JStr = MethodInfo::get_short_id(&*cx.root, MethodNode::get_method_info(&*cx.root, mth));
		let methods: Vec<MethodId> = ClassNode::get_methods(&*cx.root, cls).to_vec();
		for &sup_mth in methods.iter() {
			if *MethodInfo::get_short_id(&*cx.root, MethodNode::get_method_info(&*cx.root, sup_mth)) == *short_id
				&& !MethodNode::get_access_flags(&*cx.root, sup_mth).is_static()
			{
				return Some(sup_mth);
			}
		}
		// search by signature without return value and check if return value is wider type
		for &sup_mth in methods.iter() {
			if MethodInfo::get_short_id(&*cx.root, MethodNode::get_method_info(&*cx.root, sup_mth)).starts_with(signature)
				&& !MethodNode::get_access_flags(&*cx.root, sup_mth).is_static()
			{
				let type_compare = cx.root.get_type_compare();
				let sup_ret_type: ArgType =
					MethodInfo::get_return_type(&*cx.root, MethodNode::get_method_info(&*cx.root, sup_mth));
				let mth_ret_type: ArgType =
					MethodInfo::get_return_type(&*cx.root, MethodNode::get_method_info(&*cx.root, mth));
				let res: TypeCompareEnum =
					type_compare.get_ref().compare_types_arg_type_arg_type(&*cx.root, &sup_ret_type, &mth_ret_type);
				if res.is_wider() {
					return Some(sup_mth);
				}
				if res == TypeCompareEnum::UNKNOWN || res == TypeCompareEnum::CONFLICT {
					let mut sb = JStrBuilder::new();
					sb.append_str("Possible override for method ");
					sb.append(&MethodInfo::get_full_id(&*cx.root, MethodNode::get_method_info(&*cx.root, sup_mth)));
					cx.root.arenas.methods[mth].notification_attr_node.add_debug_comment(sb.build());
				}
			}
		}
		None
	}

	/// Java `@Nullable private MethodOverrideAttr buildOverrideAttr(MethodNode mth,
	/// List<IMethodDetails> overrideList, Set<IMethodDetails> baseMethods,
	/// @Nullable MethodOverrideAttr attr)`.
	fn build_override_attr(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		override_list: Vec<MethodDetails>,
		base_methods: HashSet<MethodDetailsKey>,
		attr: Option<AttrRef<MethodOverrideAttr>>,
	) -> Option<AttrRef<MethodOverrideAttr>> {
		if override_list.is_empty() && attr.is_none() {
			return None;
		}
		let attr: AttrRef<MethodOverrideAttr> = match attr {
			None => {
				// traced to base method
				let clean_override_list: Vec<MethodDetails> = distinct(&*cx.root, override_list);
				return Some(self.apply_override_attr(cx, mth, clean_override_list, Arc::new(base_methods), false));
			}
			Some(attr) => attr,
		};
		// trace stopped at already processed method -> start merging
		let attr_override_list: Vec<MethodDetails> = attr.get_ref().get_override_list().to_vec();
		let merged_override_list: Vec<MethodDetails> =
			utils::merge_lists(JList::from(override_list), JList::from(attr_override_list)).into_items();
		let clean_override_list: Vec<MethodDetails> = distinct(&*cx.root, merged_override_list);
		// PORTING.md §32 D4: `Utils.mergeSets` returns one of its arguments when the other is empty,
		// so the attr's own set object is passed on (shared), as in Java; only a real merge builds
		// a new set (same `merge_sets` order).
		let attr_base_methods: Arc<HashSet<MethodDetailsKey>> = attr.get_ref().get_base_methods_shared();
		let merged_base_methods: Arc<HashSet<MethodDetailsKey>> = if base_methods.is_empty() {
			attr_base_methods
		} else if attr_base_methods.is_empty() {
			Arc::new(base_methods)
		} else {
			Arc::new(utils::merge_sets(base_methods, (*attr_base_methods).clone()))
		};
		Some(self.apply_override_attr(cx, mth, clean_override_list, merged_base_methods, true))
	}

	/// Java `private MethodOverrideAttr applyOverrideAttr(MethodNode mth, List<IMethodDetails>
	/// overrideList, Set<IMethodDetails> baseMethods, boolean update)`.
	///
	/// `SortedSet<MethodNode>` is `Shared<Vec<MethodId>>` kept sorted by `MethodNode.compareTo`
	/// (`method_override_attr::sorted_set_add_all`); one handle per Java `new TreeSet`, shared by
	/// every attr built from it, `!=` is `ptr_eq`. Java shares the `baseMethods` set object between
	/// the attrs; it is never mutated afterwards, so the attrs share one `Arc` (PORTING.md §32 D4).
	fn apply_override_attr(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		override_list: Vec<MethodDetails>,
		base_methods: Arc<HashSet<MethodDetailsKey>>,
		update: bool,
	) -> AttrRef<MethodOverrideAttr> {
		// don't rename method if override list contains not resolved method
		let dont_rename: bool = override_list.iter().any(|m| !matches!(m, MethodDetails::Mth(_)));
		let mut related_methods: Option<Shared<Vec<MethodId>>> = None;
		let mth_nodes: Vec<MethodId> = self.get_method_nodes(mth, &override_list);
		let new_tree_set = |root: &RootNode, items: &[MethodId]| -> Shared<Vec<MethodId>> {
			let mut set: Vec<MethodId> = Vec::new();
			method_override_attr::sorted_set_add_all(root, &mut set, items.iter().copied());
			Shared::new(set)
		};
		if update {
			// merge related methods from all override attributes
			for mth_node in mth_nodes.iter() {
				let ovrd_attr = cx.root.arenas.methods[*mth_node].get::<MethodOverrideAttr>(&a_type::METHOD_OVERRIDE);
				if let Some(ovrd_attr) = ovrd_attr {
					// use one of already allocated sets
					related_methods = Some(ovrd_attr.get_ref().get_related_mth_nodes());
					break;
				}
			}
			match &related_methods {
				Some(rm) => {
					let mut set = rm.get();
					method_override_attr::sorted_set_add_all(&*cx.root, &mut set, mth_nodes.iter().copied());
				}
				None => related_methods = Some(new_tree_set(&*cx.root, &mth_nodes)),
			}
			let rm: Shared<Vec<MethodId>> = related_methods.clone().expect("NPE: relatedMethods");
			for mth_node in mth_nodes.iter() {
				let ovrd_attr = cx.root.arenas.methods[*mth_node].get::<MethodOverrideAttr>(&a_type::METHOD_OVERRIDE);
				if let Some(ovrd_attr) = ovrd_attr {
					let set: Shared<Vec<MethodId>> = ovrd_attr.get_ref().get_related_mth_nodes();
					if !rm.ptr_eq(&set) {
						let items: Vec<MethodId> = set.get_ref().clone();
						method_override_attr::sorted_set_add_all(&*cx.root, &mut rm.get(), items);
					}
				}
			}
		} else {
			related_methods = Some(new_tree_set(&*cx.root, &mth_nodes));
		}
		let related_methods: Shared<Vec<MethodId>> = related_methods.expect("NPE: relatedMethods");

		let mut depth: i32 = 0;
		for mth_node in mth_nodes.iter().copied() {
			if dont_rename {
				cx.root.arenas.methods[mth_node].add_a_flag(AFlag::DONT_RENAME);
			}
			if depth == 0 {
				// skip current (first) method
				depth = 1;
				continue;
			}
			if update {
				let ovrd_attr = cx.root.arenas.methods[mth_node].get::<MethodOverrideAttr>(&a_type::METHOD_OVERRIDE);
				if let Some(ovrd_attr) = ovrd_attr {
					ovrd_attr.get().set_related_mth_nodes(related_methods.clone());
					continue;
				}
			}
			let attr: AttrRef<MethodOverrideAttr> = Shared::new(MethodOverrideAttr::new(
				utils::list_tail(&override_list, depth).to_vec(),
				related_methods.clone(),
				base_methods.clone(),
			));
			cx.root.arenas.methods[mth_node].add_attr_i_jadx_attribute(attr.upcast(|a| a as _));
			depth += 1;
		}
		Shared::new(MethodOverrideAttr::new(override_list, related_methods, base_methods))
	}

	/// Java `@NotNull private List<MethodNode> getMethodNodes(MethodNode mth,
	/// List<IMethodDetails> overrideList)`.
	fn get_method_nodes(&self, mth: MethodId, override_list: &[MethodDetails]) -> Vec<MethodId> {
		let mut list: Vec<MethodId> = Vec::with_capacity(1 + override_list.len());
		list.push(mth);
		for md in override_list.iter() {
			if let MethodDetails::Mth(m) = md {
				list.push(*m);
			}
		}
		list
	}

	/// NOTE: Simplified version of method from ModVisitor.isFieldVisibleInMethod
	///
	/// Java `private boolean isMethodVisibleInCls(MethodNode superMth, ClassNode cls)`.
	fn is_method_visible_in_cls(&self, root: &RootNode, super_mth: MethodId, cls: ClassId) -> bool {
		let access_flags: AccessInfo = MethodNode::get_access_flags(root, super_mth);
		if access_flags.is_private() {
			return false;
		}
		if access_flags.is_public() || access_flags.is_protected() {
			return true;
		}
		// package-private
		ClassNode::get_package(root, MethodNode::get_parent_class(root, super_mth)) == ClassNode::get_package(root, cls)
	}

	/// Java `@Nullable private SuperTypesData collectSuperTypes(ClassNode cls)`
	/// (OVERLOADS.tsv: `collect_super_types_class_node`).
	fn collect_super_types_class_node(&self, root: &mut RootNode, cls: ClassId) -> Option<SuperTypesData> {
		let mut super_types: LinkedHashSet<ArgType> = LinkedHashSet::default();
		let mut end_types: HashSet<JStr> = HashSet::new();
		self.collect_super_types_class_node_set_set(root, cls, &mut super_types, &mut end_types);
		if super_types.is_empty() {
			return None;
		}
		if end_types.is_empty() {
			let cls_str: JStr = ClassNode::to_jstring(&*root, cls);
			jthrow!(JADX_RUNTIME_EXCEPTION, "No end types in class hierarchy: {}", cls_str);
		}
		Some(SuperTypesData::new(super_types.into_iter().collect(), end_types))
	}

	/// Java `private void collectSuperTypes(ClassNode cls, Set<ArgType> superTypes,
	/// Set<String> endTypes)` (OVERLOADS.tsv: `collect_super_types_class_node_set_set`).
	fn collect_super_types_class_node_set_set(
		&self,
		root: &mut RootNode,
		cls: ClassId,
		super_types: &mut LinkedHashSet<ArgType>,
		end_types: &mut HashSet<JStr>,
	) {
		let mut k: i32 = 0;
		let super_class: Option<ArgType> = ClassNode::get_super_class(&*root, cls);
		if let Some(super_class) = super_class {
			k = k.wrapping_add(self.add_super_type(root, super_types, end_types, &super_class));
		}
		let interfaces: Vec<ArgType> = ClassNode::get_interfaces(&*root, cls).to_vec();
		for iface in interfaces.iter() {
			k = k.wrapping_add(self.add_super_type(root, super_types, end_types, iface));
		}
		if k == 0 {
			end_types.add(ClassNode::get_type(&*root, cls).get_object());
		}
	}

	/// Java `private int addSuperType(RootNode root, Set<ArgType> superTypes, Set<String> endTypes,
	/// ArgType superType)`.
	fn add_super_type(
		&self,
		root: &mut RootNode,
		super_types: &mut LinkedHashSet<ArgType>,
		end_types: &mut HashSet<JStr>,
		super_type: &ArgType,
	) -> i32 {
		// Java `Objects.equals(superType, ArgType.OBJECT)`
		if *super_type == *arg_type::OBJECT {
			return 0;
		}
		if !super_types.insert(super_type.clone()) {
			// found 'super' loop, stop processing
			return 0;
		}
		let class_node: Option<ClassId> = root.resolve_class_arg_type(super_type);
		if let Some(class_node) = class_node {
			self.collect_super_types_class_node_set_set(root, class_node, super_types, end_types);
			return 1;
		}
		let cls_details = root.get_clsp().get_cls_details(super_type);
		if let Some(cls_details) = cls_details {
			let mut k: i32 = 0;
			// Java for-each over `clsDetails.getParents()` (an array; NPE if null)
			let parents: Vec<ArgType> = ClspClass::get_parents(&*root, cls_details)
				.expect("NPE: ClspClass.parents")
				.to_vec();
			for parent_type in parents.iter() {
				k = k.wrapping_add(self.add_super_type(root, super_types, end_types, parent_type));
			}
			if k == 0 {
				end_types.add(super_type.get_object());
			}
			return 1;
		}
		// no info found => treat as hierarchy end
		end_types.add(super_type.get_object());
		1
	}

	/// Java `private boolean fixMethodReturnType(MethodNode mth, IMethodDetails baseMth,
	/// SuperTypesData superData)`.
	fn fix_method_return_type(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		base_mth: &MethodDetails,
		super_data: &SuperTypesData,
	) -> bool {
		let return_type: ArgType = MethodNode::get_return_type(&*cx.root, mth);
		// Java `returnType == ArgType.VOID` (identity)
		if return_type.same(&arg_type::VOID) {
			return false;
		}
		let updated: bool = self.update_return_type(cx, mth, base_mth, super_data);
		if updated {
			let mut sb = JStrBuilder::new();
			sb.append_str("Return type fixed from '");
			sb.append(&return_type.to_jstring());
			sb.append_str("' to match base method");
			cx.root.arenas.methods[mth].notification_attr_node.add_debug_comment(sb.build());
		}
		updated
	}

	/// Java `private boolean updateReturnType(MethodNode mth, IMethodDetails baseMth,
	/// SuperTypesData superData)`.
	fn update_return_type(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		base_mth: &MethodDetails,
		super_data: &SuperTypesData,
	) -> bool {
		let base_return_type: ArgType = i_method_details::get_return_type(&*cx.root, base_mth);
		if MethodNode::get_return_type(&*cx.root, mth) == base_return_type {
			return false;
		}
		if !base_return_type.contains_type_variable() {
			return false;
		}
		let type_compare = cx.root.get_type_update().get_type_compare();
		let base_cls: ArgType = ClassInfo::get_type(
			&*cx.root,
			MethodInfo::get_decl_class(&*cx.root, i_method_details::get_method_info(&*cx.root, base_mth)),
		)
		.clone();
		for super_type in super_data.get_super_types().iter() {
			let compare_result: TypeCompareEnum =
				type_compare.get_ref().compare_types_arg_type_arg_type(&*cx.root, super_type, &base_cls);
			if compare_result == TypeCompareEnum::NARROW_BY_GENERIC {
				// TypeUtils is Copy: copy it out to free the root borrow
				let type_utils: TypeUtils = *cx.root.get_type_utils();
				let target_ret_type: Option<ArgType> =
					type_utils.replace_class_generics_arg_type_arg_type(&mut *cx.root, super_type, &base_return_type);
				if let Some(target_ret_type) = target_ret_type {
					if !target_ret_type.contains_type_variable()
						&& target_ret_type != MethodNode::get_return_type(&*cx.root, mth)
					{
						MethodNode::update_return_type(&mut *cx.root, mth, target_ret_type);
						return true;
					}
				}
			}
		}
		false
	}

	/// Java `private boolean fixMethodArgTypes(MethodNode mth, IMethodDetails baseMth,
	/// SuperTypesData superData)`.
	fn fix_method_arg_types(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		base_mth: &MethodDetails,
		super_data: &SuperTypesData,
	) -> bool {
		let mth_arg_types: Vec<ArgType> = MethodNode::get_arg_types(&*cx.root, mth).to_vec();
		let base_arg_types: Vec<ArgType> = i_method_details::get_arg_types(&*cx.root, base_mth);
		if mth_arg_types == base_arg_types {
			return false;
		}
		let arg_count: usize = mth_arg_types.len();
		if arg_count != base_arg_types.len() {
			return false;
		}
		let mut changed: bool = false;
		let mut new_arg_types: JList<ArgType> = JList::with_capacity(arg_count);
		for arg_num in 0..arg_count {
			let new_type: Option<ArgType> = self.update_arg_type(cx, mth, base_mth, super_data, arg_num as i32);
			if let Some(new_type) = new_type {
				changed = true;
				new_arg_types.add(new_type);
			} else {
				new_arg_types.add(mth_arg_types[arg_num].clone());
			}
		}
		if changed {
			MethodNode::update_arg_types(
				cx,
				mth,
				new_arg_types,
				&JStr::from("Method arguments types fixed to match base method"),
			);
		}
		changed
	}

	/// Java `private ArgType updateArgType(MethodNode mth, IMethodDetails baseMth,
	/// SuperTypesData superData, int argNum)`.
	fn update_arg_type(
		&self,
		cx: &mut Ctx<'_>,
		mth: MethodId,
		base_mth: &MethodDetails,
		super_data: &SuperTypesData,
		arg_num: i32,
	) -> Option<ArgType> {
		let arg: ArgType = MethodNode::get_arg_types(&*cx.root, mth)[arg_num as usize].clone();
		let base_arg: ArgType = i_method_details::get_arg_types(&*cx.root, base_mth)[arg_num as usize].clone();
		if arg == base_arg {
			return None;
		}
		if !base_arg.contains_type_variable() {
			return None;
		}
		let type_compare = cx.root.get_type_update().get_type_compare();
		let base_cls: ArgType = ClassInfo::get_type(
			&*cx.root,
			MethodInfo::get_decl_class(&*cx.root, i_method_details::get_method_info(&*cx.root, base_mth)),
		)
		.clone();
		for super_type in super_data.get_super_types().iter() {
			let compare_result: TypeCompareEnum =
				type_compare.get_ref().compare_types_arg_type_arg_type(&*cx.root, super_type, &base_cls);
			if compare_result == TypeCompareEnum::NARROW_BY_GENERIC {
				// TypeUtils is Copy: copy it out to free the root borrow
				let type_utils: TypeUtils = *cx.root.get_type_utils();
				let target_arg_type: Option<ArgType> =
					type_utils.replace_class_generics_arg_type_arg_type(&mut *cx.root, super_type, &base_arg);
				if let Some(target_arg_type) = target_arg_type {
					if !target_arg_type.contains_type_variable() && target_arg_type != arg {
						return Some(target_arg_type);
					}
				}
			}
		}
		None
	}

	/// Java `private void checkMethodSignatureCollisions(MethodNode mth, boolean rename)`.
	fn check_method_signature_collisions(&self, cx: &mut Ctx<'_>, mth: MethodId, rename: bool) {
		let mth_name: JStr = MethodInfo::get_alias(&*cx.root, MethodNode::get_method_info(&*cx.root, mth));
		let new_signature: JStr =
			method_info::make_short_id(&mth_name, MethodNode::get_arg_types(&*cx.root, mth), None);
		let parent_class: ClassId = MethodNode::get_parent_class(&*cx.root, mth);
		let methods: Vec<MethodId> = ClassNode::get_methods(&*cx.root, parent_class).to_vec();
		for other_mth in methods {
			let other_mth_name: JStr = MethodNode::get_alias(&*cx.root, other_mth);
			if other_mth_name == mth_name && other_mth != mth {
				let other_signature: JStr = MethodInfo::make_signature_boolean_boolean(
					&*cx.root,
					MethodNode::get_method_info(&*cx.root, other_mth),
					true,
					false,
				);
				if other_signature == new_signature {
					if rename {
						if cx.root.arenas.methods[other_mth].contains_a_flag(AFlag::DONT_RENAME)
							|| cx.root.arenas.methods[other_mth].contains_i_jadx_attr_type(&a_type::METHOD_OVERRIDE)
						{
							cx.root.arenas.methods[other_mth]
								.notification_attr_node
								.add_warn_comment_string(JStr::from("Can't rename method to resolve collision"));
						} else {
							let new_alias: JStr = make_new_alias(&*cx.root, other_mth);
							let other_info = MethodNode::get_method_info(&*cx.root, other_mth);
							MethodInfo::set_alias(&mut *cx.root, other_info, new_alias);
							let reason: AttrRef<RenameReasonAttr> = Shared::new(RenameReasonAttr::new_string(
								JStr::from("avoid collision after fix types in other method"),
							));
							cx.root.arenas.methods[other_mth].add_attr_i_jadx_attribute(reason.upcast(|a| a as _));
						}
					}
					let bridge: AttrRef<MethodBridgeAttr> = Shared::new(MethodBridgeAttr::new(mth));
					cx.root.arenas.methods[other_mth].add_attr_i_jadx_attribute(bridge.upcast(|a| a as _));
					return;
				}
			}
		}
	}

	/// Java `@Override public String getName()`.
	pub fn get_name(&self) -> JStr {
		JStr::from("OverrideMethodVisitor")
	}
}

impl IDexTreeVisitor for OverrideMethodVisitor {
	fn get_name(&self) -> JStr {
		OverrideMethodVisitor::get_name(self)
	}

	/// Inherited `AbstractVisitor.init(RootNode)`: no op implementation.
	fn init(&mut self, _root: &mut RootNode) -> JResult<()> {
		// no op implementation
		Ok(())
	}

	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		OverrideMethodVisitor::visit_class_node(self, cx, cls)
	}

	/// Inherited `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&self, _cx: &mut Ctx<'_>, _mth: MethodId) -> JResult<()> {
		// no op implementation
		Ok(())
	}
}

/// Java `private static final class SuperTypesData` (TYPES.tsv scope `value`, identity).
struct SuperTypesData {
	super_types: Vec<ArgType>,
	end_types: HashSet<JStr>,
}

impl SuperTypesData {
	/// Java `private SuperTypesData(List<ArgType> superTypes, Set<String> endTypes)`.
	fn new(super_types: Vec<ArgType>, end_types: HashSet<JStr>) -> SuperTypesData {
		SuperTypesData { super_types, end_types }
	}

	/// Java `public List<ArgType> getSuperTypes()`.
	fn get_super_types(&self) -> &[ArgType] {
		&self.super_types
	}

	/// Java `public Set<String> getEndTypes()`.
	fn get_end_types(&self) -> &HashSet<JStr> {
		&self.end_types
	}
}

/// TODO: at this point deobfuscator is not available and map file already saved
///
/// Java `private static String makeNewAlias(MethodNode mth)`.
fn make_new_alias(root: &RootNode, mth: MethodId) -> JStr {
	let cls: ClassId = MethodNode::get_parent_class(root, mth);
	let base_name: JStr = MethodNode::get_alias(root, mth);
	let mut k: i32 = 2;
	loop {
		let mut sb = JStrBuilder::new();
		sb.append(&base_name);
		sb.append_str(&k.to_string());
		let alias: JStr = sb.build();
		let method_node: Option<MethodId> = ClassNode::search_method_by_short_name(root, cls, &alias);
		if method_node.is_none() {
			return alias;
		}
		k = k.wrapping_add(1);
	}
}

/// `" + attr.getOverrideList()`: `AbstractCollection.toString()` of `List<IMethodDetails>`, each
/// element rendered with its Java `toString()` (`JavaToString` on `MethodDetails`).
fn override_list_to_string(cx: &Ctx<'_>, attr: &AttrRef<MethodOverrideAttr>) -> JStr {
	let guard = attr.get_ref();
	collection_to_string(guard.get_override_list().iter(), |m| m.java_to_string(cx))
}

/// Java `list.stream().distinct().collect(Collectors.toList())` on `List<IMethodDetails>`: keeps
/// the first occurrence by Java `equals` (`i_method_details::java_equals`, owned by the
/// `IMethodDetails` file).
fn distinct(root: &RootNode, list: Vec<MethodDetails>) -> Vec<MethodDetails> {
	let mut result: Vec<MethodDetails> = Vec::with_capacity(list.len());
	for m in list {
		if !result.iter().any(|r| i_method_details::java_equals(root, r, &m)) {
			result.push(m);
		}
	}
	result
}
