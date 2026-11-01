// Ported from jadx-core/src/main/java/jadx/api/JavaPackage.java

use std::cmp::Ordering;

use crate::api::data::i_rename_node::IRenameNode;
use crate::api::java_class::JavaClass;
use crate::api::java_node::JavaNode;
use crate::api::metadata::i_code_annotation::ICodeAnnotation;
use crate::api::metadata::i_code_node_ref::CodeNodeRef;
use crate::core::dex::info::package_info::PackageInfo;
use crate::core::dex::nodes::package_node::PackageNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::ir::{PackageId, Shared};
use crate::java::{JList, JStr};

/// Java `public final class JavaPackage implements JavaNode, Comparable<JavaPackage>`.
///
/// TYPES.tsv: value scope, `java` equality. `pkgNode` is a root arena node (`PackageId`), so
/// every member that reads it takes `root`. `equals` / `hashCode` / `compareTo` / `toString`
/// delegate to `PackageNode` and therefore read the root: they are `java_equals`, `java_hash`,
/// `compare_to` and `to_jstring` taking `root` instead of `PartialEq` / `JavaHash` / `Ord`.
/// `Clone` copies the handle (id + lists of handles); `JadxDecompiler.convertPackageNode` caches
/// and returns clones.
#[derive(Clone)]
pub struct JavaPackage {
	pkg_node: PackageId,
	classes: JList<JavaClass>,
	cls_list_no_dup: JList<JavaClass>,
	sub_pkgs: JList<JavaPackage>,
}

impl JavaPackage {
	/// Java `JavaPackage(PackageNode, List<JavaClass>, List<JavaPackage>)`.
	///
	/// Java passes the same `classes` list for both `classes` and `clsListNoDup`. Neither list is
	/// mutated after construction (JavaPackage exposes no mutator and the only caller,
	/// `JadxDecompiler`, uses the 4-arg constructor), so storing a clone is unobservable.
	pub(crate) fn new_package_node_list_list(
		pkg_node: PackageId,
		classes: JList<JavaClass>,
		sub_pkgs: JList<JavaPackage>,
	) -> JavaPackage {
		let cls_list_no_dup = classes.clone();
		JavaPackage::new_package_node_list_list_list(pkg_node, classes, cls_list_no_dup, sub_pkgs)
	}

	/// Java `JavaPackage(PackageNode, List<JavaClass>, List<JavaClass>, List<JavaPackage>)`.
	pub(crate) fn new_package_node_list_list_list(
		pkg_node: PackageId,
		classes: JList<JavaClass>,
		cls_list_no_dup: JList<JavaClass>,
		sub_pkgs: JList<JavaPackage>,
	) -> JavaPackage {
		JavaPackage { pkg_node, classes, cls_list_no_dup, sub_pkgs }
	}

	// getName / getFullName: see `impl JavaNode for JavaPackage` below.

	/// Java `String getRawName()`.
	pub fn get_raw_name(&self, root: &RootNode) -> JStr {
		root.arenas.packages[self.pkg_node].get_pkg_info().get_name()
	}

	/// Java `String getRawFullName()`.
	pub fn get_raw_full_name(&self, root: &RootNode) -> JStr {
		root.arenas.packages[self.pkg_node].get_pkg_info().get_full_name()
	}

	/// Java `List<JavaPackage> getSubPackages()` (internal list).
	pub fn get_sub_packages(&self) -> &[JavaPackage] {
		&self.sub_pkgs
	}

	/// Java `List<JavaClass> getClasses()` (internal list).
	pub fn get_classes(&self) -> &[JavaClass] {
		&self.classes
	}

	/// Java `List<JavaClass> getClassesNoDup()` (internal list).
	pub fn get_classes_no_dup(&self) -> &[JavaClass] {
		&self.cls_list_no_dup
	}

	/// Java `boolean isRoot()`.
	pub fn is_root(&self, root: &RootNode) -> bool {
		root.arenas.packages[self.pkg_node].is_root()
	}

	/// Java `boolean isLeaf()`.
	pub fn is_leaf(&self, root: &RootNode) -> bool {
		root.arenas.packages[self.pkg_node].is_leaf()
	}

	/// Java `boolean isDefault()`.
	pub fn is_default(&self, root: &RootNode) -> bool {
		self.get_full_name(root).is_empty()
	}

	/// Java `void rename(String alias)`.
	pub fn rename(&self, root: &mut RootNode, alias: &JStr) {
		PackageNode::rename_string(root, self.pkg_node, alias.clone());
	}

	// removeAlias: see `impl JavaNode for JavaPackage` below.

	/// Java `boolean isParentRenamed()`.
	pub fn is_parent_renamed(&self, root: &RootNode) -> bool {
		let pkg_node = &root.arenas.packages[self.pkg_node];
		let parent: Option<PackageInfo> = pkg_node.get_pkg_info().get_parent_pkg();
		let alias_parent: Option<PackageInfo> = pkg_node.get_alias_pkg_info().get_parent_pkg();
		// Objects.equals(parent, aliasParent): both null, or PackageInfo.equals
		!(parent == alias_parent)
	}

	/// Java `boolean isDescendantOf(JavaPackage ancestor)`.
	pub fn is_descendant_of<'a>(&'a self, root: &'a RootNode, ancestor: &JavaPackage) -> bool {
		let mut current: Option<&'a JavaPackage> = Some(self);
		while let Some(cur) = current {
			if ancestor.java_equals(root, cur) {
				return true;
			}

			match root.arenas.packages[cur.get_pkg_node()].get_parent_pkg() {
				None => {
					current = None;
				}
				Some(parent) => {
					current = root.arenas.packages[parent].get_java_node();
				}
			}
		}
		false
	}

	// getCodeNodeRef: see `impl JavaNode for JavaPackage` below.

	/// Java `@Internal PackageNode getPkgNode()`.
	pub fn get_pkg_node(&self) -> PackageId {
		self.pkg_node
	}

	// getDeclaringClass / getTopParentClass / getDefPos / getUseIn: see
	// `impl JavaNode for JavaPackage` below.

	/// Java `void addUseIn(List<JavaNode> list)`.
	/// Owned node handles (`JavaClass` clones alias the same Java object), matching
	/// `JavaNode::get_use_in`.
	pub fn add_use_in(&self, list: &mut JList<Box<dyn JavaNode>>) {
		list.add_all(self.classes.iter().map(|c| Box::new(c.clone()) as Box<dyn JavaNode>));
		for sub_pkg in self.sub_pkgs.iter() {
			sub_pkg.add_use_in(list);
		}
	}

	// isOwnCodeAnnotation: see `impl JavaNode for JavaPackage` below.

	/// Java `int compareTo(@NotNull JavaPackage o)`.
	pub fn compare_to(&self, root: &RootNode, o: &JavaPackage) -> Ordering {
		PackageNode::compare_to(root, self.pkg_node, o.pkg_node)
	}

	/// Java `boolean equals(Object o)`. The `getClass() != o.getClass()` check is the parameter
	/// type (`JavaPackage` is final); `null` is never passed by a Java caller.
	pub fn java_equals(&self, root: &RootNode, o: &JavaPackage) -> bool {
		if std::ptr::eq(self, o) {
			return true;
		}
		PackageNode::java_equals(root, self.pkg_node, o.pkg_node)
	}

	/// Java `int hashCode()`.
	pub fn java_hash(&self, root: &RootNode) -> i32 {
		PackageNode::java_hash(root, self.pkg_node)
	}

	/// Java `String toString()`.
	pub fn to_jstring(&self, root: &RootNode) -> JStr {
		PackageNode::to_jstring(root, self.pkg_node)
	}
}

impl JavaNode for JavaPackage {
	/// Java `ICodeNodeRef getCodeNodeRef()`.
	fn get_code_node_ref(&self) -> CodeNodeRef {
		CodeNodeRef::Pkg(self.pkg_node)
	}

	/// Java `String getName()`. Never null for a package.
	fn get_name(&self, root: &RootNode) -> Option<JStr> {
		Some(root.arenas.packages[self.pkg_node].get_alias_pkg_info().get_name())
	}

	/// Java `String getFullName()`.
	fn get_full_name(&self, root: &RootNode) -> JStr {
		root.arenas.packages[self.pkg_node].get_alias_pkg_info().get_full_name()
	}

	/// Java `JavaClass getDeclaringClass()`.
	fn get_declaring_class(&self) -> Option<&JavaClass> {
		None
	}

	/// Java `JavaClass getTopParentClass()`.
	fn get_top_parent_class(&self, _root: &mut RootNode) -> Option<JavaClass> {
		None
	}

	/// Java `int getDefPos()`.
	fn get_def_pos(&self, _root: &RootNode) -> i32 {
		0
	}

	/// Java `List<JavaNode> getUseIn()`.
	fn get_use_in(&self, _root: &mut RootNode) -> JList<Box<dyn JavaNode>> {
		let mut list: JList<Box<dyn JavaNode>> = JList::new();
		self.add_use_in(&mut list);
		list
	}

	/// Java `void removeAlias()`.
	fn remove_alias(&self, root: &mut RootNode) {
		root.arenas.packages[self.pkg_node].remove_alias();
	}

	/// Java `boolean isOwnCodeAnnotation(ICodeAnnotation ann)`.
	fn is_own_code_annotation(&self, _root: &RootNode, _ann: &Shared<dyn ICodeAnnotation>) -> bool {
		false
	}
}
