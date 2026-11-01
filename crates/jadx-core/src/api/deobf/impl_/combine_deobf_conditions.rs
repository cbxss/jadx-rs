// Ported from jadx-core/src/main/java/jadx/api/deobf/impl/CombineDeobfConditions.java

use crate::api::deobf::i_deobf_condition::{Action, IDeobfCondition};
use crate::api::deobf::i_rename_condition::IRenameCondition;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::ids::{ClassId, FieldId, MethodId, PackageId};
use crate::ir::Shared;
use crate::java::exceptions::ILLEGAL_ARGUMENT_EXCEPTION;
use crate::java::JList;
use crate::jthrow;

/// Java `public static IRenameCondition combine(List<IDeobfCondition> conditions)`.
pub fn combine_list(conditions: JList<Shared<dyn IDeobfCondition>>) -> Shared<dyn IRenameCondition> {
	Shared::new(CombineDeobfConditions::new(conditions)).upcast(|a| a as _)
}

/// Java `public static IRenameCondition combine(IDeobfCondition... conditions)`.
///
/// Java varargs arrive as an array; `Arrays.asList(conditions)` is a fixed-size list over it,
/// which `JList::from(Vec)` models (the list is only read, never structurally modified).
pub fn combine_i_deobf_condition_varargs(conditions: Vec<Shared<dyn IDeobfCondition>>) -> Shared<dyn IRenameCondition> {
	combine_list(JList::from(conditions))
}

/// Java `public class CombineDeobfConditions implements IRenameCondition`.
///
/// Built only through `combine_list` / `combine_i_deobf_condition_varargs` (private constructor).
/// TYPES.tsv: scope `value`, equality `identity`. Single constructor, so `new`.
pub struct CombineDeobfConditions {
	/// Java `private final List<IDeobfCondition> conditions;`
	conditions: JList<Shared<dyn IDeobfCondition>>,
}

impl CombineDeobfConditions {
	/// Java `private CombineDeobfConditions(List<IDeobfCondition> conditions)`.
	fn new(conditions: JList<Shared<dyn IDeobfCondition>>) -> CombineDeobfConditions {
		// JAVA: conditions == null unreachable — parameter is a non-Option JList (no Java caller passes null)
		if conditions.is_empty() {
			jthrow!(ILLEGAL_ARGUMENT_EXCEPTION, "Conditions list can't be empty");
		}
		CombineDeobfConditions { conditions }
	}

	/// Java `private boolean combineFunc(Function<IDeobfCondition, IDeobfCondition.Action> check)`.
	///
	/// `FnMut` so a caller closure may reborrow a captured `&mut RootNode` per call.
	fn combine_func(&self, mut check: impl FnMut(&dyn IDeobfCondition) -> Action) -> bool {
		for c in self.conditions.iter() {
			let guard = c.get();
			match check(&*guard) {
				Action::NO_ACTION => {
					// ignore
				}
				Action::FORCE_RENAME => return true,
				Action::FORBID_RENAME => return false,
			}
		}
		false
	}
}

impl IRenameCondition for CombineDeobfConditions {
	/// Java `public void init(RootNode root) { conditions.forEach(c -> c.init(root)); }`.
	fn init(&mut self, root: &mut RootNode) {
		for c in self.conditions.iter() {
			c.get().init(root);
		}
	}

	/// Java `public boolean shouldRename(PackageNode pkg) { return combineFunc(c -> c.check(pkg)); }`.
	fn should_rename_package_node(&self, root: &RootNode, pkg: PackageId) -> bool {
		self.combine_func(|c| c.check_package_node(root, pkg))
	}

	/// Java `public boolean shouldRename(ClassNode cls) { return combineFunc(c -> c.check(cls)); }`.
	///
	/// Takes `&mut RootNode` (per the `IRenameCondition` trait) because `IDeobfCondition::check_class_node`
	/// may mutate the class (`ExcludeAndroidRClass` adds `AFlag.ANDROID_R_CLASS`); the `FnMut`
	/// closure reborrows the captured `root` on each call.
	fn should_rename_class_node(&self, root: &mut RootNode, cls: ClassId) -> bool {
		self.combine_func(|c| c.check_class_node(root, cls))
	}

	/// Java `public boolean shouldRename(FieldNode fld) { return combineFunc(c -> c.check(fld)); }`.
	fn should_rename_field_node(&self, root: &RootNode, fld: FieldId) -> bool {
		self.combine_func(|c| c.check_field_node(root, fld))
	}

	/// Java `public boolean shouldRename(MethodNode mth) { return combineFunc(c -> c.check(mth)); }`.
	fn should_rename_method_node(&self, root: &RootNode, mth: MethodId) -> bool {
		self.combine_func(|c| c.check_method_node(root, mth))
	}
}
