// Ported from jadx-core/src/main/java/jadx/api/deobf/IDeobfCondition.java

use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::ids::{ClassId, FieldId, MethodId, PackageId};
use crate::java::util::JavaEnum;

/// Java `public enum Action` nested in `IDeobfCondition`.
///
/// Referenced by sibling ports as `crate::api::deobf::i_deobf_condition::Action`.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
	NO_ACTION,
	FORCE_RENAME,
	FORBID_RENAME,
}

impl JavaEnum for Action {
	const VALUES: &'static [Self] = &[Action::NO_ACTION, Action::FORCE_RENAME, Action::FORBID_RENAME];

	/// Java `Enum.ordinal()`: declaration order.
	fn ordinal(self) -> usize {
		self as usize
	}
}

impl Action {
	/// Java `Enum.name()`: the constant name as declared.
	pub fn name(self) -> &'static str {
		match self {
			Action::NO_ACTION => "NO_ACTION",
			Action::FORCE_RENAME => "FORCE_RENAME",
			Action::FORBID_RENAME => "FORBID_RENAME",
		}
	}
}

/// Java `public interface IDeobfCondition`.
///
/// Utility interface to merge several rename conditions into one `IRenameCondition`
/// (`CombineDeobfConditions::combine`). Interface with open implementors (`AbstractDeobfCondition`
/// and its subclasses in `jadx.core.deobf.conditions`), so it is a `trait` (PORTING.md "interface
/// with open impls -> trait"). TYPES.tsv: scope `value`, equality `identity`.
///
/// The Java `check(PackageNode | ClassNode | FieldNode | MethodNode)` overloads are named by
/// OVERLOADS.tsv (`check_package_node`, `check_class_node`, `check_field_node`,
/// `check_method_node`). The node parameters are arena IDs, so each method takes `root` to read the
/// node (same convention as `IRenameCondition`). The package/field/method conditions only read node
/// data, so the root is taken by shared borrow there. `check(ClassNode)` takes `&mut RootNode`
/// because `ExcludeAndroidRClass.check(ClassNode)` (via `isR`) adds `AFlag.ANDROID_R_CLASS` to the
/// class.
///
/// `init(RootNode root)` lets implementors cache state from the root, so it takes `&mut self` and
/// `&mut RootNode`. The Java interface has no default body; the Java `AbstractDeobfCondition`
/// supplies the empty default, which its Rust port provides in the implementor.
pub trait IDeobfCondition {
	/// Java `void init(RootNode root)`.
	fn init(&mut self, root: &mut RootNode);

	/// Java `Action check(PackageNode pkg)`.
	fn check_package_node(&self, root: &RootNode, pkg: PackageId) -> Action;

	/// Java `Action check(ClassNode cls)`.
	///
	/// `root` is `&mut` because implementors may mutate the class
	/// (`ExcludeAndroidRClass.isR` calls `cls.add(AFlag.ANDROID_R_CLASS)`).
	fn check_class_node(&self, root: &mut RootNode, cls: ClassId) -> Action;

	/// Java `Action check(FieldNode fld)`.
	fn check_field_node(&self, root: &RootNode, fld: FieldId) -> Action;

	/// Java `Action check(MethodNode mth)`.
	fn check_method_node(&self, root: &RootNode, mth: MethodId) -> Action;
}
