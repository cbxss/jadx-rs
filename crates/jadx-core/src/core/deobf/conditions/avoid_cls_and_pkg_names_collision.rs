// Ported from jadx-core/src/main/java/jadx/core/deobf/conditions/AvoidClsAndPkgNamesCollision.java

//! `public class AvoidClsAndPkgNamesCollision extends AbstractDeobfCondition`: forces a rename of a
//! class whose alias equals the name of a root package, so class and package names never collide.
//!
//! Subclass mechanics (PORTING.md rule 5): the subclass has one field (`avoidClsNames`), so its
//! payload is this file's `AvoidClsAndPkgNamesCollision` struct, held in the base's
//! `AbstractDeobfConditionKind::AvoidClsAndPkgNamesCollision(..)` variant. `new()` is the implicit
//! no-arg constructor. The overrides (`init`, `check(ClassNode)`) are associated functions taking
//! the base; they reach the payload through `data` / `data_mut`.

use crate::api::deobf::i_deobf_condition::Action;
use crate::core::deobf::conditions::abstract_deobf_condition::{AbstractDeobfCondition, AbstractDeobfConditionKind};
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::ClassId;
use crate::java::util::HashSet;
use crate::java::JStr;

/// Java `AvoidClsAndPkgNamesCollision`: the subclass payload.
pub struct AvoidClsAndPkgNamesCollision {
	/// Java `private final Set<String> avoidClsNames = new HashSet<>()`.
	avoid_cls_names: HashSet<JStr>,
}

impl AvoidClsAndPkgNamesCollision {
	/// Implicit `AvoidClsAndPkgNamesCollision()` constructor: `super()` of this subclass kind, then
	/// the field initializer `new HashSet<>()`.
	pub fn new() -> AbstractDeobfCondition {
		AbstractDeobfCondition::new_kind(AbstractDeobfConditionKind::AvoidClsAndPkgNamesCollision(
			AvoidClsAndPkgNamesCollision { avoid_cls_names: HashSet::new() },
		))
	}

	/// Payload of a base value whose kind is this subclass (Java `this` as `AvoidClsAndPkgNamesCollision`).
	fn data(this: &AbstractDeobfCondition) -> &AvoidClsAndPkgNamesCollision {
		match &this.kind {
			AbstractDeobfConditionKind::AvoidClsAndPkgNamesCollision(data) => data,
			_ => panic!("ClassCastException: not an AvoidClsAndPkgNamesCollision"),
		}
	}

	/// Mutable payload of a base value whose kind is this subclass.
	fn data_mut(this: &mut AbstractDeobfCondition) -> &mut AvoidClsAndPkgNamesCollision {
		match &mut this.kind {
			AbstractDeobfConditionKind::AvoidClsAndPkgNamesCollision(data) => data,
			_ => panic!("ClassCastException: not an AvoidClsAndPkgNamesCollision"),
		}
	}

	/// `@Override public void init(RootNode root)`
	pub fn init(this: &mut AbstractDeobfCondition, root: &RootNode) {
		let data = Self::data_mut(this);
		data.avoid_cls_names.clear();
		for &pkg in root.get_packages().iter() {
			data.avoid_cls_names.add(root.arenas.packages[pkg].get_name());
		}
	}

	/// `@Override public Action check(ClassNode cls)`
	pub fn check_class_node(this: &AbstractDeobfCondition, root: &RootNode, cls: ClassId) -> Action {
		let data = Self::data(this);
		if data.avoid_cls_names.contains(&ClassNode::get_alias(root, cls)) {
			return Action::FORCE_RENAME;
		}
		Action::NO_ACTION
	}
}
