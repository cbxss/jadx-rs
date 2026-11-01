// Ported from jadx-core/src/main/java/jadx/core/deobf/conditions/ExcludeAndroidRClass.java

//! `public class ExcludeAndroidRClass extends AbstractDeobfCondition`: forbids renaming the
//! top-level Android `R` class (and its resource inner classes).
//!
//! Subclass mechanics (PORTING.md rule 5): the subclass has no fields, so its kind is the unit
//! variant `AbstractDeobfConditionKind::ExcludeAndroidRClass`. `new()` is the implicit no-arg
//! constructor. The override `check(ClassNode)` is an associated function taking the base; the
//! base dispatches to it.
//!
//! `check` takes `root: &mut RootNode` because `isR` flags the class (`cls.add(AFlag)`).

use crate::api::deobf::i_deobf_condition::Action;
use crate::core::deobf::conditions::abstract_deobf_condition::{AbstractDeobfCondition, AbstractDeobfConditionKind};
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::instructions::args::arg_type;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::ClassId;

/// Java `ExcludeAndroidRClass`: no fields, so the payload is the unit kind on the base.
pub struct ExcludeAndroidRClass;

impl ExcludeAndroidRClass {
	/// Implicit `ExcludeAndroidRClass()` constructor: `super()` of this subclass kind.
	pub fn new() -> AbstractDeobfCondition {
		AbstractDeobfCondition::new_kind(AbstractDeobfConditionKind::ExcludeAndroidRClass)
	}

	/// `@Override public Action check(ClassNode cls)`: the override body, dispatched from the base.
	pub fn check_class_node(_this: &AbstractDeobfCondition, root: &mut RootNode, cls: ClassId) -> Action {
		let top_parent = ClassNode::get_top_parent_class(root, cls);
		if is_r(root, top_parent) {
			return Action::FORBID_RENAME;
		}
		Action::NO_ACTION
	}
}

/// `private static boolean isR(ClassNode cls)`
fn is_r(root: &mut RootNode, cls: ClassId) -> bool {
	if root.arenas.classes[cls].contains_a_flag(AFlag::ANDROID_R_CLASS) {
		return true;
	}
	if ClassInfo::get_short_name(root, ClassNode::get_class_info(root, cls)) != "R" {
		return false;
	}
	if !ClassNode::get_methods(root, cls).is_empty() || !ClassNode::get_fields(root, cls).is_empty() {
		return false;
	}
	for &inner in ClassNode::get_inner_classes(root, cls) {
		for &m in ClassNode::get_methods(root, inner) {
			let mth_info = MethodNode::get_method_info(root, m);
			if !MethodInfo::is_constructor(root, mth_info) && !MethodInfo::is_class_init(root, mth_info) {
				return false;
			}
		}
		for &fld in ClassNode::get_fields(root, cls) {
			let type_ = FieldNode::get_type(root, fld);
			// Java `type != ArgType.INT`: reference comparison against the INT singleton.
			// Java `type.getArrayElement() != ArgType.INT`: a null element is `!=` INT.
			if !type_.same(&*arg_type::INT)
				&& (!type_.is_array() || !type_.get_array_element().is_some_and(|e| e.same(&*arg_type::INT)))
			{
				return false;
			}
		}
	}
	root.arenas.classes[cls].add_a_flag(AFlag::ANDROID_R_CLASS);
	true
}
