// Ported from jadx-core/src/main/java/jadx/core/deobf/conditions/DeobfWhitelist.java

//! `public class DeobfWhitelist extends AbstractDeobfCondition`: forbids renaming of the packages
//! and classes listed in the deobfuscation whitelist (`JadxArgs.deobfuscationWhitelist`), and
//! holds the default whitelist (`DEFAULT_LIST` / `DEFAULT_STR`).
//!
//! Subclass mechanics (PORTING.md rule 5): the subclass has two fields (`packages`, `classes`), so
//! its payload is this file's `DeobfWhitelist` struct, held in the base's
//! `AbstractDeobfConditionKind::DeobfWhitelist(..)` variant. `new()` is the implicit no-arg
//! constructor. The overrides (`init`, `check(PackageNode)`, `check(ClassNode)`) are associated
//! functions taking the base; they reach the payload through `data` / `data_mut`.

use std::sync::LazyLock;

use crate::api::deobf::i_deobf_condition::Action;
use crate::core::deobf::conditions::abstract_deobf_condition::{AbstractDeobfCondition, AbstractDeobfConditionKind};
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::utils::list_to_string_iterable_string_function;
use crate::ir::{ClassId, PackageId};
use crate::java::util::HashSet;
use crate::java::{JList, JStr};

/// Java `public static final List<String> DEFAULT_LIST = Arrays.asList(...)`.
// JAVA: Arrays.asList is fixed-size (add/remove throw UOE, set allowed); crate::java::JList has
// no fixed-size kind, and no caller mutates DEFAULT_LIST.
pub static DEFAULT_LIST: LazyLock<JList<JStr>> = LazyLock::new(|| {
	JList::from(vec![
		JStr::from("android.support.v4.*"),
		JStr::from("android.support.v7.*"),
		JStr::from("android.support.v4.os.*"),
		JStr::from("android.support.annotation.Px"),
		JStr::from("androidx.core.os.*"),
		JStr::from("androidx.annotation.Px"),
	])
});

/// Java `public static final String DEFAULT_STR = Utils.listToString(DEFAULT_LIST, " ")`.
pub static DEFAULT_STR: LazyLock<JStr> = LazyLock::new(|| {
	list_to_string_iterable_string_function(DEFAULT_LIST.iter(), &JStr::from(" "), |s: &JStr| s.clone())
});

/// Java `public class DeobfWhitelist`: the subclass payload.
pub struct DeobfWhitelist {
	/// Java `private final Set<String> packages = new HashSet<>()`.
	packages: HashSet<JStr>,
	/// Java `private final Set<String> classes = new HashSet<>()`.
	classes: HashSet<JStr>,
}

impl DeobfWhitelist {
	/// Implicit `DeobfWhitelist()` constructor: `super()` of this subclass kind, then the field
	/// initializers `new HashSet<>()`.
	pub fn new() -> AbstractDeobfCondition {
		AbstractDeobfCondition::new_kind(AbstractDeobfConditionKind::DeobfWhitelist(DeobfWhitelist {
			packages: HashSet::new(),
			classes: HashSet::new(),
		}))
	}

	/// Payload of a base value whose kind is this subclass (Java `this` as `DeobfWhitelist`).
	fn data(this: &AbstractDeobfCondition) -> &DeobfWhitelist {
		match &this.kind {
			AbstractDeobfConditionKind::DeobfWhitelist(data) => data,
			_ => panic!("ClassCastException: not a DeobfWhitelist"),
		}
	}

	/// Mutable payload of a base value whose kind is this subclass.
	fn data_mut(this: &mut AbstractDeobfCondition) -> &mut DeobfWhitelist {
		match &mut this.kind {
			AbstractDeobfConditionKind::DeobfWhitelist(data) => data,
			_ => panic!("ClassCastException: not a DeobfWhitelist"),
		}
	}

	/// `@Override public void init(RootNode root)`
	pub fn init(this: &mut AbstractDeobfCondition, root: &RootNode) {
		let data = Self::data_mut(this);
		data.packages.clear();
		data.classes.clear();
		for whitelist_item in root.get_args().get_deobfuscation_whitelist().iter() {
			if !whitelist_item.is_empty() {
				if whitelist_item.ends_with(&JStr::from(".*")) {
					let len = whitelist_item.len_utf16() as i32;
					data.packages.add(whitelist_item.substring(0, len.wrapping_sub(2)));
				} else {
					data.classes.add(whitelist_item.clone());
				}
			}
		}
	}

	/// `@Override public Action check(PackageNode pkg)`
	pub fn check_package_node(this: &AbstractDeobfCondition, root: &RootNode, pkg: PackageId) -> Action {
		let data = Self::data(this);
		if data.packages.contains(&root.arenas.packages[pkg].get_pkg_info().get_full_name()) {
			return Action::FORBID_RENAME;
		}
		Action::NO_ACTION
	}

	/// `@Override public Action check(ClassNode cls)`
	pub fn check_class_node(this: &AbstractDeobfCondition, root: &RootNode, cls: ClassId) -> Action {
		let data = Self::data(this);
		let cls_info = ClassNode::get_class_info(root, cls);
		if data.classes.contains(&ClassInfo::get_full_name(root, cls_info)) {
			return Action::FORBID_RENAME;
		}
		Action::NO_ACTION
	}
}
