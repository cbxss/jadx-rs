// Ported from jadx-core/src/main/java/jadx/core/deobf/conditions/DeobfLengthCondition.java

//! `public class DeobfLengthCondition implements IDeobfCondition`: forces renaming of any package,
//! class, field or method whose name length is outside `[minLength, maxLength]` (taken from
//! `JadxArgs.deobfuscationMinLength` / `deobfuscationMaxLength` in `init`).
//!
//! Not a subclass of `AbstractDeobfCondition` (the Java class implements the interface directly),
//! so this is a plain value struct implementing the `IDeobfCondition` trait.

use crate::api::deobf::i_deobf_condition::{Action, IDeobfCondition};
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::{ClassId, FieldId, MethodId, PackageId};
use crate::java::JStr;

/// Java `public class DeobfLengthCondition implements IDeobfCondition`.
pub struct DeobfLengthCondition {
	/// Java `private int minLength;` (no initializer: 0 until `init`).
	min_length: i32,
	/// Java `private int maxLength;` (no initializer: 0 until `init`).
	max_length: i32,
}

impl DeobfLengthCondition {
	/// Implicit no-arg constructor: both fields take their Java default `0`.
	pub fn new() -> DeobfLengthCondition {
		DeobfLengthCondition {
			min_length: 0,
			max_length: 0,
		}
	}
}

impl IDeobfCondition for DeobfLengthCondition {
	/// `@Override public void init(RootNode root)`
	fn init(&mut self, root: &RootNode) {
		let args = root.get_args();
		self.min_length = args.get_deobfuscation_min_length();
		self.max_length = args.get_deobfuscation_max_length();
	}
}

impl DeobfLengthCondition {
	/// `private Action checkName(String s)`
	fn check_name(&self, s: &JStr) -> Action {
		let len = s.len_utf16() as i32;
		if len < self.min_length || len > self.max_length {
			return Action::FORCE_RENAME;
		}
		Action::NO_ACTION
	}
}

impl IDeobfCondition for DeobfLengthCondition {
	/// `@Override public Action check(PackageNode pkg)`
	fn check_package_node(&self, root: &RootNode, pkg: PackageId) -> Action {
		self.check_name(&root.arenas.packages[pkg].get_name())
	}

	/// `@Override public Action check(ClassNode cls)`
	fn check_class_node(&self, root: &RootNode, cls: ClassId) -> Action {
		self.check_name(&ClassInfo::get_short_name(root, ClassNode::get_class_info(root, cls)))
	}

	/// `@Override public Action check(FieldNode fld)`
	fn check_field_node(&self, root: &RootNode, fld: FieldId) -> Action {
		self.check_name(&FieldNode::get_name(root, fld))
	}

	/// `@Override public Action check(MethodNode mth)`
	fn check_method_node(&self, root: &RootNode, mth: MethodId) -> Action {
		self.check_name(&MethodNode::get_name(root, mth))
	}
}
