// Ported from jadx-core/src/main/java/jadx/core/deobf/conditions/BaseDeobfCondition.java

//! `public class BaseDeobfCondition extends AbstractDeobfCondition`: disables deobfuscation for
//! nodes with the `DONT_RENAME` flag, for nodes already renamed (alias set), and for constructors
//! (methods only).
//!
//! Subclass mechanics (PORTING.md rule 5): the subclass declares no fields, so its payload is the
//! empty unit struct `BaseDeobfCondition`, held in the base's
//! `AbstractDeobfConditionKind::BaseDeobfCondition(..)` variant. `new()` is the implicit no-arg
//! constructor. The overrides (`check(PackageNode|ClassNode|MethodNode|FieldNode)`) are associated
//! functions taking the base; they do not read the payload.

use crate::api::deobf::i_deobf_condition::Action;
use crate::core::deobf::conditions::abstract_deobf_condition::{AbstractDeobfCondition, AbstractDeobfConditionKind};
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::package_node::PackageNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::{ClassId, FieldId, MethodId, PackageId};

/// Java `BaseDeobfCondition`: the subclass payload (no fields).
pub struct BaseDeobfCondition;

impl BaseDeobfCondition {
    /// Implicit `BaseDeobfCondition()` constructor: `super()` of this subclass kind.
    pub fn new() -> AbstractDeobfCondition {
        AbstractDeobfCondition::new_kind(AbstractDeobfConditionKind::BaseDeobfCondition(BaseDeobfCondition))
    }

    /// `@Override public Action check(PackageNode pkg)`
    pub fn check_package_node(_this: &AbstractDeobfCondition, root: &RootNode, pkg: PackageId) -> Action {
        if root.arenas.packages[pkg].contains_a_flag(AFlag::DONT_RENAME) || root.arenas.packages[pkg].has_alias() {
            return Action::FORBID_RENAME;
        }
        Action::NO_ACTION
    }

    /// `@Override public Action check(ClassNode cls)`
    pub fn check_class_node(_this: &AbstractDeobfCondition, root: &RootNode, cls: ClassId) -> Action {
        if root.arenas.classes[cls].contains_a_flag(AFlag::DONT_RENAME)
            || ClassInfo::has_alias(root, ClassNode::get_class_info(root, cls))
        {
            return Action::FORBID_RENAME;
        }
        Action::NO_ACTION
    }

    /// `@Override public Action check(MethodNode mth)`
    pub fn check_method_node(_this: &AbstractDeobfCondition, root: &RootNode, mth: MethodId) -> Action {
        if root.arenas.methods[mth].contains_a_flag(AFlag::DONT_RENAME)
            || MethodInfo::has_alias(root, MethodNode::get_method_info(root, mth))
            || MethodNode::is_constructor(root, mth)
        {
            return Action::FORBID_RENAME;
        }
        Action::NO_ACTION
    }

    /// `@Override public Action check(FieldNode fld)`
    pub fn check_field_node(_this: &AbstractDeobfCondition, root: &RootNode, fld: FieldId) -> Action {
        if root.arenas.fields[fld].contains_a_flag(AFlag::DONT_RENAME)
            || FieldInfo::has_alias(root, FieldNode::get_field_info(root, fld))
        {
            return Action::FORBID_RENAME;
        }
        Action::NO_ACTION
    }
}
