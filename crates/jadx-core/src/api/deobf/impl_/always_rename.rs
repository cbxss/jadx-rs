// Ported from jadx-core/src/main/java/jadx/api/deobf/impl/AlwaysRename.java

use crate::api::deobf::i_rename_condition::IRenameCondition;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::ids::{ClassId, FieldId, MethodId, PackageId};

/// Java `public class AlwaysRename implements IRenameCondition`.
///
/// Stateless rename condition: every `shouldRename` returns `true` and `init` does nothing.
/// Java's `public static final IRenameCondition INSTANCE` is the only way to obtain the object
/// (the constructor is private), so it is `instance()`. The object has no fields, so each call
/// returns an equal value (PORTING.md "static singleton on a value type").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AlwaysRename;

impl AlwaysRename {
	/// Java `public static final IRenameCondition INSTANCE = new AlwaysRename();`.
	pub fn instance() -> AlwaysRename {
		AlwaysRename::new()
	}

	/// Java `private AlwaysRename() { }`.
	fn new() -> AlwaysRename {
		AlwaysRename
	}
}

impl IRenameCondition for AlwaysRename {
	/// Java `public void init(RootNode root) { }`.
	fn init(&mut self, _root: &mut RootNode) {}

	/// Java `public boolean shouldRename(PackageNode pkg) { return true; }`.
	fn should_rename_package_node(&self, _root: &RootNode, _pkg: PackageId) -> bool {
		true
	}

	/// Java `public boolean shouldRename(ClassNode cls) { return true; }`.
	fn should_rename_class_node(&self, _root: &mut RootNode, _cls: ClassId) -> bool {
		true
	}

	/// Java `public boolean shouldRename(FieldNode fld) { return true; }`.
	fn should_rename_field_node(&self, _root: &RootNode, _fld: FieldId) -> bool {
		true
	}

	/// Java `public boolean shouldRename(MethodNode mth) { return true; }`.
	fn should_rename_method_node(&self, _root: &RootNode, _mth: MethodId) -> bool {
		true
	}
}
