// Ported from jadx-core/src/main/java/jadx/core/deobf/conditions/AbstractDeobfCondition.java

//! `public abstract class AbstractDeobfCondition implements IDeobfCondition`: the empty defaults
//! (`init` does nothing, every `check` returns `NO_ACTION`) that the subclasses override.
//!
//! Subclass mechanics (PORTING.md rule 5): the base struct holds `kind: AbstractDeobfConditionKind`,
//! one variant per concrete subclass. The base's trait methods match on the kind and delegate to the
//! subclass function (an override body exists in exactly one place). Variants whose subclass does
//! not override a method return the Java default. The abstract class has no variant of its own.

use crate::api::deobf::i_deobf_condition::{Action, IDeobfCondition};
use crate::core::deobf::conditions::avoid_cls_and_pkg_names_collision::AvoidClsAndPkgNamesCollision;
use crate::core::deobf::conditions::base_deobf_condition::BaseDeobfCondition;
use crate::core::deobf::conditions::deobf_whitelist::DeobfWhitelist;
use crate::core::deobf::conditions::exclude_android_r_class::ExcludeAndroidRClass;
use crate::core::deobf::conditions::exclude_package_with_tld_names::ExcludePackageWithTLDNames;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::{ClassId, FieldId, MethodId, PackageId};

/// Java `AbstractDeobfCondition`: the base value. `kind` is the concrete subclass (Java's dynamic
/// class), and the subclass payload lives inside the kind.
pub struct AbstractDeobfCondition {
	pub(crate) kind: AbstractDeobfConditionKind,
}

/// The concrete subclasses of `AbstractDeobfCondition` (closed set in `jadx.core.deobf.conditions`).
pub enum AbstractDeobfConditionKind {
	AvoidClsAndPkgNamesCollision(AvoidClsAndPkgNamesCollision),
	BaseDeobfCondition(BaseDeobfCondition),
	DeobfWhitelist(DeobfWhitelist),
	ExcludeAndroidRClass,
	ExcludePackageWithTLDNames,
}

impl AbstractDeobfCondition {
	/// `super()` of a subclass constructor: builds the base value holding the subclass kind.
	pub(crate) fn new_kind(kind: AbstractDeobfConditionKind) -> AbstractDeobfCondition {
		AbstractDeobfCondition { kind }
	}
}

impl IDeobfCondition for AbstractDeobfCondition {
	/// `@Override public void init(RootNode root) {}` (base default, no-op).
	fn init(&mut self, root: &mut RootNode) {
		match self.kind {
			AbstractDeobfConditionKind::AvoidClsAndPkgNamesCollision(_) => AvoidClsAndPkgNamesCollision::init(self, root),
			AbstractDeobfConditionKind::BaseDeobfCondition(_) => {}
			AbstractDeobfConditionKind::DeobfWhitelist(_) => DeobfWhitelist::init(self, root),
			AbstractDeobfConditionKind::ExcludeAndroidRClass => {}
			AbstractDeobfConditionKind::ExcludePackageWithTLDNames => {}
		}
	}

	/// `@Override public Action check(PackageNode pkg) { return Action.NO_ACTION; }`
	fn check_package_node(&self, root: &RootNode, pkg: PackageId) -> Action {
		match self.kind {
			AbstractDeobfConditionKind::AvoidClsAndPkgNamesCollision(_) => Action::NO_ACTION,
			AbstractDeobfConditionKind::BaseDeobfCondition(_) => BaseDeobfCondition::check_package_node(self, root, pkg),
			AbstractDeobfConditionKind::DeobfWhitelist(_) => DeobfWhitelist::check_package_node(self, root, pkg),
			AbstractDeobfConditionKind::ExcludeAndroidRClass => Action::NO_ACTION,
			AbstractDeobfConditionKind::ExcludePackageWithTLDNames => {
				ExcludePackageWithTLDNames::check_package_node(self, root, pkg)
			}
		}
	}

	/// `@Override public Action check(ClassNode cls) { return Action.NO_ACTION; }`
	fn check_class_node(&self, root: &RootNode, cls: ClassId) -> Action {
		match self.kind {
			AbstractDeobfConditionKind::AvoidClsAndPkgNamesCollision(_) => {
				AvoidClsAndPkgNamesCollision::check_class_node(self, root, cls)
			}
			AbstractDeobfConditionKind::BaseDeobfCondition(_) => BaseDeobfCondition::check_class_node(self, root, cls),
			AbstractDeobfConditionKind::DeobfWhitelist(_) => DeobfWhitelist::check_class_node(self, root, cls),
			// JAVA: AbstractDeobfCondition.java:22 `ExcludeAndroidRClass.check(ClassNode)` is dispatched here, but
			// `ExcludeAndroidRClass::check_class_node` takes `&mut RootNode` (its `is_r` mutates the root) and the
			// `IDeobfCondition::check_class_node` signature gives `&RootNode`.
			AbstractDeobfConditionKind::ExcludeAndroidRClass => {
				todo!(
					"AbstractDeobfCondition.java:22: ExcludeAndroidRClass.check(ClassNode) needs &mut RootNode, \
					 IDeobfCondition::check_class_node gives &RootNode; resolve in the trait or the sibling"
				)
			}
			AbstractDeobfConditionKind::ExcludePackageWithTLDNames => Action::NO_ACTION,
		}
	}

	/// `@Override public Action check(FieldNode fld) { return Action.NO_ACTION; }`
	fn check_field_node(&self, root: &RootNode, fld: FieldId) -> Action {
		match self.kind {
			AbstractDeobfConditionKind::AvoidClsAndPkgNamesCollision(_) => Action::NO_ACTION,
			AbstractDeobfConditionKind::BaseDeobfCondition(_) => BaseDeobfCondition::check_field_node(self, root, fld),
			AbstractDeobfConditionKind::DeobfWhitelist(_) => Action::NO_ACTION,
			AbstractDeobfConditionKind::ExcludeAndroidRClass => Action::NO_ACTION,
			AbstractDeobfConditionKind::ExcludePackageWithTLDNames => Action::NO_ACTION,
		}
	}

	/// `@Override public Action check(MethodNode mth) { return Action.NO_ACTION; }`
	fn check_method_node(&self, root: &RootNode, mth: MethodId) -> Action {
		match self.kind {
			AbstractDeobfConditionKind::AvoidClsAndPkgNamesCollision(_) => Action::NO_ACTION,
			AbstractDeobfConditionKind::BaseDeobfCondition(_) => BaseDeobfCondition::check_method_node(self, root, mth),
			AbstractDeobfConditionKind::DeobfWhitelist(_) => Action::NO_ACTION,
			AbstractDeobfConditionKind::ExcludeAndroidRClass => Action::NO_ACTION,
			AbstractDeobfConditionKind::ExcludePackageWithTLDNames => Action::NO_ACTION,
		}
	}
}
