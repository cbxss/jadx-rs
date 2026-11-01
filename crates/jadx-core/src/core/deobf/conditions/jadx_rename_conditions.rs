// Ported from jadx-core/src/main/java/jadx/core/deobf/conditions/JadxRenameConditions.java

//! `public class JadxRenameConditions`: holds only static methods (no fields, no instances), so
//! its members are free functions in this module (PORTING.md "Java static methods -> free
//! functions in the module").

use crate::api::deobf::i_deobf_condition::IDeobfCondition;
use crate::api::deobf::i_rename_condition::IRenameCondition;
use crate::api::deobf::impl_::combine_deobf_conditions::combine_list;
use crate::core::deobf::conditions::avoid_cls_and_pkg_names_collision::AvoidClsAndPkgNamesCollision;
use crate::core::deobf::conditions::base_deobf_condition::BaseDeobfCondition;
use crate::core::deobf::conditions::deobf_length_condition::DeobfLengthCondition;
use crate::core::deobf::conditions::deobf_whitelist::DeobfWhitelist;
use crate::core::deobf::conditions::exclude_android_r_class::ExcludeAndroidRClass;
use crate::core::deobf::conditions::exclude_package_with_tld_names::ExcludePackageWithTLDNames;
use crate::ir::Shared;
use crate::java::JList;

/// Java `public static List<IDeobfCondition> buildDefaultDeobfConditions()`.
///
/// This method provides a mutable list of default deobfuscation conditions used by jadx.
/// To build `IRenameCondition` use `CombineDeobfConditions::combine(List)` method.
pub fn build_default_deob_conditions() -> JList<Shared<dyn IDeobfCondition>> {
	let mut list: JList<Shared<dyn IDeobfCondition>> = JList::new(); // Java: new ArrayList<>()
	list.add(Shared::new(BaseDeobfCondition::new()).upcast(|a| a as _));
	list.add(Shared::new(DeobfWhitelist::new()).upcast(|a| a as _));
	list.add(Shared::new(ExcludePackageWithTLDNames::new()).upcast(|a| a as _));
	list.add(Shared::new(ExcludeAndroidRClass::new()).upcast(|a| a as _));
	list.add(Shared::new(AvoidClsAndPkgNamesCollision::new()).upcast(|a| a as _));
	list.add(Shared::new(DeobfLengthCondition::new()).upcast(|a| a as _));
	list
}

/// Java `public static IRenameCondition buildDefault()`.
pub fn build_default() -> Shared<dyn IRenameCondition> {
	combine_list(build_default_deob_conditions())
}
