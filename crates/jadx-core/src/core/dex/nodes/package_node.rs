// Ported from jadx-core/src/main/java/jadx/core/dex/nodes/PackageNode.java

//! Java `public class PackageNode extends LineAttrNode implements IPackageUpdate, IDexNode,
//! ICodeNodeRef, Comparable<PackageNode>`.
//!
//! TYPES.tsv: scope `root`, Rust type `PackageId` (arena node in `root.arenas.packages`).
//! Members that read only this node's own fields take `&self` / `&mut self`; members that read
//! other nodes or root data take `root` plus `this: PackageId` (PORTING.md calling convention).
//! The Java `root` field is not stored (OWNERSHIP.tsv `/*&RootNode param*/`).
//! `ICodeNodeRef` is the `CodeNodeRef::Pkg(PackageId)` variant (TYPES.tsv `ref-enum`).

use std::cmp::Ordering;

use crate::api::data::i_rename_node::IRenameNode;
use crate::api::java_package::JavaPackage;
use crate::api::metadata::i_code_annotation::AnnType;
use crate::core::dex::attributes::attr_node::forward_attribute_node;
use crate::core::dex::attributes::i_line_attribute_node::ILineAttributeNode;
use crate::core::dex::attributes::nodes::line_attr_node::LineAttrNode;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::package_info::{self, PackageInfo};
use crate::core::dex::instructions::args::arg_type::ArgType;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::i_dex_node::IDexNode;
use crate::core::dex::nodes::i_package_update::IPackageUpdate;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::utils::string_utils::contains_char;
use crate::ir::{ClassId, ClassInfoId, PackageId};
use crate::java::list::ArrayListItr;
use crate::java::util::HashSet;
use crate::java::{JList, JStr, JavaHash};

/// Java `public class PackageNode extends LineAttrNode ...`.
pub struct PackageNode {
	/// Java `extends LineAttrNode` (embedded base).
	pub(crate) line_attr_node: LineAttrNode,
	/// Java `private final PackageInfo pkgInfo;`
	pub(crate) pkg_info: PackageInfo,
	/// Java `private final @Nullable PackageNode parentPkg;`
	pub(crate) parent_pkg: Option<PackageId>,
	/// Java `private final List<PackageNode> subPackages = new ArrayList<>();`
	pub(crate) sub_packages: JList<PackageId>,
	/// Java `private final List<ClassNode> classes = new ArrayList<>();`
	pub(crate) classes: JList<ClassId>,
	/// Java `private PackageInfo aliasPkgInfo;`
	pub(crate) alias_pkg_info: PackageInfo,
	/// Java `private JavaPackage javaNode;` (null until `setJavaNode`).
	pub(crate) java_node: Option<JavaPackage>,
}

/// Java `public static PackageNode getForClass(RootNode root, String fullPkg, ClassNode cls)`.
pub fn get_for_class(root: &mut RootNode, full_pkg: &JStr, cls: ClassId) -> PackageId {
	let pkg = get_or_build(root, full_pkg);
	root.arenas.packages[pkg].get_classes_mut().add(cls);
	pkg
}

/// Java `public static PackageNode getOrBuild(RootNode root, String fullPkg)`.
pub fn get_or_build(root: &mut RootNode, full_pkg: &JStr) -> PackageId {
	let exist_pkg: Option<PackageId> = root.resolve_package_string(full_pkg);
	if let Some(exist_pkg) = exist_pkg {
		return exist_pkg;
	}
	let pgk_info = package_info::from_full_pkg(root, full_pkg);
	let parent_pkg: Option<PackageId> = get_parent_pkg_root_node_package_info(root, &pgk_info);
	let pkg_node = root.arenas.packages.alloc(PackageNode::new(parent_pkg, pgk_info));
	if let Some(parent_pkg) = parent_pkg {
		root.arenas.packages[parent_pkg].get_sub_packages_mut().add(pkg_node);
	}
	root.add_package(pkg_node);
	pkg_node
}

/// Java `private static @Nullable PackageNode getParentPkg(RootNode root, PackageInfo pgkInfo)`.
fn get_parent_pkg_root_node_package_info(root: &mut RootNode, pgk_info: &PackageInfo) -> Option<PackageId> {
	let parent_pkg: Option<PackageInfo> = pgk_info.get_parent_pkg();
	match parent_pkg {
		None => None,
		Some(parent_pkg) => Some(get_or_build(root, &parent_pkg.get_full_name())),
	}
}

/// Java `HashSet<ClassInfo>` element for `getClassesNoDup` (`Collectors.toSet()`): the fields
/// `ClassInfo.equals` / `hashCode` read (`this == obj`, then `type.equals`; hash = `type.hashCode()`).
/// `ClassInfo.type` is final, so the key never changes while held.
struct ClassInfoKey {
	id: ClassInfoId,
	type_: ArgType,
}

impl PartialEq for ClassInfoKey {
	fn eq(&self, o: &ClassInfoKey) -> bool {
		if self.id == o.id {
			return true;
		}
		self.type_ == o.type_
	}
}

impl Eq for ClassInfoKey {}

impl JavaHash for ClassInfoKey {
	fn java_hash(&self) -> i32 {
		self.type_.java_hash()
	}
}

impl PackageNode {
	/// Java `private PackageNode(RootNode root, @Nullable PackageNode parentPkg, PackageInfo pkgInfo)`.
	/// The caller allocates the result in `root.arenas.packages` (Java `new`).
	fn new(parent_pkg: Option<PackageId>, pkg_info: PackageInfo) -> PackageNode {
		PackageNode {
			line_attr_node: LineAttrNode::new(),
			parent_pkg,
			alias_pkg_info: pkg_info.clone(),
			pkg_info,
			sub_packages: JList::new(),
			classes: JList::new(),
			java_node: None,
		}
	}

	// rename(String newName): see `impl IRenameNode for PackageNode` below.

	/// Java `public void rename(String newName, boolean runUpdates)`.
	pub fn rename_string_boolean(root: &mut RootNode, this: PackageId, new_name: &JStr, run_updates: bool) {
		let alias: JStr;
		let is_full_alias: bool;
		if contains_char(new_name, '/' as u16) {
			alias = new_name.replace(&JStr::from("/"), &JStr::from("."));
			is_full_alias = true;
		} else if new_name.starts_with(&JStr::from(".")) {
			// treat as full pkg, remove start dot
			alias = new_name.substring_from(1);
			is_full_alias = true;
		} else {
			alias = new_name.clone();
			is_full_alias = contains_char(new_name, '.' as u16);
		}
		if is_full_alias {
			PackageNode::set_full_alias(root, this, &alias, run_updates);
		} else {
			PackageNode::set_leaf_alias(root, this, &alias, run_updates);
		}
	}

	/// Java `public void setLeafAlias(String alias, boolean runUpdates)`.
	pub fn set_leaf_alias(root: &mut RootNode, this: PackageId, alias: &JStr, run_updates: bool) {
		if root.arenas.packages[this].pkg_info.get_name() == *alias {
			let pkg_info = root.arenas.packages[this].pkg_info.clone();
			root.arenas.packages[this].alias_pkg_info = pkg_info;
		} else {
			let parent_alias = PackageNode::get_parent_alias_pkg_info(root, this);
			let new_alias = package_info::from_short_name(root, parent_alias.as_ref(), alias);
			root.arenas.packages[this].alias_pkg_info = new_alias;
		}
		if run_updates {
			PackageNode::update_packages_package_node(root, this, this);
		}
	}

	/// Java `public void setFullAlias(String fullAlias, boolean runUpdates)`.
	pub fn set_full_alias(root: &mut RootNode, this: PackageId, full_alias: &JStr, run_updates: bool) {
		if root.arenas.packages[this].pkg_info.get_full_name() == *full_alias {
			let pkg_info = root.arenas.packages[this].pkg_info.clone();
			root.arenas.packages[this].alias_pkg_info = pkg_info;
		} else {
			let new_alias = package_info::from_full_pkg(root, full_alias);
			root.arenas.packages[this].alias_pkg_info = new_alias;
		}
		if run_updates {
			PackageNode::update_packages_package_node(root, this, this);
		}
	}

	// onParentPackageUpdate(PackageNode): see `impl IPackageUpdate for PackageNode` below.

	/// Java `public void updatePackages()`.
	pub fn update_packages(root: &mut RootNode, this: PackageId) {
		PackageNode::update_packages_package_node(root, this, this);
	}

	/// Java `private void updatePackages(PackageNode updatedPkg)`.
	/// For-each loops: the lists are re-read from the owner each step (`ArrayListItr`), since the
	/// callees take `&mut RootNode`.
	fn update_packages_package_node(root: &mut RootNode, this: PackageId, updated_pkg: PackageId) {
		let mut it = ArrayListItr::new(&root.arenas.packages[this].sub_packages);
		while it.has_next(&root.arenas.packages[this].sub_packages) {
			let sub_package: PackageId = it.next(&root.arenas.packages[this].sub_packages);
			<PackageNode as IPackageUpdate>::on_parent_package_update(root, sub_package, updated_pkg);
		}
		let mut it = ArrayListItr::new(&root.arenas.packages[this].classes);
		while it.has_next(&root.arenas.packages[this].classes) {
			let cls: ClassId = it.next(&root.arenas.packages[this].classes);
			<ClassNode as IPackageUpdate>::on_parent_package_update(root, cls, updated_pkg);
		}
	}

	/// Java `public String getName()`.
	pub fn get_name(&self) -> JStr {
		self.pkg_info.get_name()
	}

	/// Java `public String getFullName()`.
	pub fn get_full_name(&self) -> JStr {
		self.pkg_info.get_full_name()
	}

	/// Java `public PackageInfo getPkgInfo()`.
	pub fn get_pkg_info(&self) -> &PackageInfo {
		&self.pkg_info
	}

	/// Java `public PackageInfo getAliasPkgInfo()`.
	pub fn get_alias_pkg_info(&self) -> &PackageInfo {
		&self.alias_pkg_info
	}

	/// Java `public boolean hasAlias()`.
	pub fn has_alias(&self) -> bool {
		if self.pkg_info.ptr_eq(&self.alias_pkg_info) {
			return false;
		}
		!(self.pkg_info.get_name() == self.alias_pkg_info.get_name())
	}

	/// Java `public boolean hasParentAlias()`.
	pub fn has_parent_alias(&self) -> bool {
		if self.pkg_info.ptr_eq(&self.alias_pkg_info) {
			return false;
		}
		// Objects.equals: both null, or PackageInfo.equals
		!(self.pkg_info.get_parent_pkg() == self.alias_pkg_info.get_parent_pkg())
	}

	/// Java `public void removeAlias()`.
	pub fn remove_alias(&mut self) {
		self.alias_pkg_info = self.pkg_info.clone();
	}

	/// Java `public @Nullable PackageNode getParentPkg()`.
	pub fn get_parent_pkg(&self) -> Option<PackageId> {
		self.parent_pkg
	}

	/// Java `public @Nullable PackageInfo getParentAliasPkgInfo()`.
	/// Reads the parent node's `aliasPkgInfo`, so it takes `root` + `this`.
	pub fn get_parent_alias_pkg_info(root: &RootNode, this: PackageId) -> Option<PackageInfo> {
		match root.arenas.packages[this].parent_pkg {
			None => None,
			Some(parent_pkg) => Some(root.arenas.packages[parent_pkg].alias_pkg_info.clone()),
		}
	}

	/// Java `public boolean isRoot()`.
	pub fn is_root(&self) -> bool {
		self.parent_pkg.is_none()
	}

	/// Java `public boolean isLeaf()`.
	pub fn is_leaf(&self) -> bool {
		self.sub_packages.is_empty()
	}

	/// Java `public List<PackageNode> getSubPackages()` (internal list).
	pub fn get_sub_packages(&self) -> &JList<PackageId> {
		&self.sub_packages
	}

	/// Mutating twin of `getSubPackages()` (Java callers `add` to the returned list).
	pub fn get_sub_packages_mut(&mut self) -> &mut JList<PackageId> {
		&mut self.sub_packages
	}

	/// Java `public List<ClassNode> getClasses()` (internal list).
	pub fn get_classes(&self) -> &JList<ClassId> {
		&self.classes
	}

	/// Mutating twin of `getClasses()` (Java callers `add` to the returned list).
	pub fn get_classes_mut(&mut self) -> &mut JList<ClassId> {
		&mut self.classes
	}

	/// Java `public List<ClassNode> getClassesNoDup()`.
	/// `Collectors.toSet()` is a `HashSet<ClassInfo>` (Java iteration order via `java::util::HashSet`),
	/// `Collectors.toList()` an `ArrayList`.
	pub fn get_classes_no_dup(root: &RootNode, this: PackageId) -> JList<ClassId> {
		let mut set: HashSet<ClassInfoKey> = HashSet::new();
		for cls in root.arenas.packages[this].classes.iter() {
			let cls_info: ClassInfoId = ClassNode::get_class_info(root, *cls);
			set.add(ClassInfoKey { id: cls_info, type_: ClassInfo::get_type(root, cls_info) });
		}
		let mut result: JList<ClassId> = JList::new();
		for e in set.iter() {
			// JAVA: root.resolveClass(e) may return null into the list; every class of a package is
			// registered in RootNode.clsMap under its ClassInfo (clsMap.put at RootNode.java:210 and
			// :227), so null is not produced here. The only caller (JadxDecompiler.convertPackageNode)
			// passes each element to convertClassNode, which would NPE on null anyway.
			let cls = root
				.resolve_class_class_info(e.id)
				.expect("NPE: PackageNode.getClassesNoDup: class not in clsMap");
			result.add(cls);
		}
		result
	}

	/// Java `public JavaPackage getJavaNode()` (null until set).
	pub fn get_java_node(&self) -> Option<&JavaPackage> {
		self.java_node.as_ref()
	}

	/// Java `public void setJavaNode(JavaPackage javaNode)`.
	pub fn set_java_node(&mut self, java_node: JavaPackage) {
		self.java_node = Some(java_node);
	}

	/// Java `public boolean isEmpty()`.
	pub fn is_empty(&self) -> bool {
		self.classes.is_empty() && self.sub_packages.is_empty()
	}

	/// Java `@Override public String typeName()`.
	pub fn type_name(_root: &RootNode, _this: PackageId) -> JStr {
		JStr::from("package")
	}

	/// Java `@Override public AnnType getAnnType()` (the `CodeNodeRef::Pkg` arm returns the same).
	pub fn get_ann_type(&self) -> AnnType {
		AnnType::PKG
	}

	/// Java `@Override public RootNode root()`: the single root the caller holds.
	pub fn root<'a>(root: &'a RootNode, _this: PackageId) -> &'a RootNode {
		root
	}

	/// Java `@Override public String getInputFileName()`: `""`, never null.
	pub fn get_input_file_name(_root: &RootNode, _this: PackageId) -> Option<JStr> {
		Some(JStr::from(""))
	}

	/// Java `@Override public boolean equals(Object o)`. `o instanceof PackageNode` is the
	/// parameter type; no Java caller passes null.
	pub fn java_equals(root: &RootNode, this: PackageId, o: PackageId) -> bool {
		if this == o {
			return true;
		}
		root.arenas.packages[this].pkg_info == root.arenas.packages[o].pkg_info
	}

	/// Java `@Override public int hashCode()`.
	pub fn java_hash(root: &RootNode, this: PackageId) -> i32 {
		root.arenas.packages[this].pkg_info.java_hash()
	}

	/// Java `@Override public int compareTo(@NotNull PackageNode other)`.
	pub fn compare_to(root: &RootNode, this: PackageId, other: PackageId) -> Ordering {
		root.arenas.packages[this]
			.get_pkg_info()
			.get_full_name()
			.java_cmp(&root.arenas.packages[other].get_pkg_info().get_full_name())
	}

	/// Java `@Override public String toString()`.
	pub fn to_jstring(root: &RootNode, this: PackageId) -> JStr {
		root.arenas.packages[this].get_pkg_info().get_full_name()
	}
}

/// Java `@Override public void rename(String newName)`.
impl IRenameNode for PackageNode {
	type Id = PackageId;

	fn rename_string(root: &mut RootNode, this: PackageId, new_name: JStr) {
		PackageNode::rename_string_boolean(root, this, &new_name, true);
	}
}

/// Java `@Override public void onParentPackageUpdate(PackageNode updatedPkg)`.
impl IPackageUpdate for PackageNode {
	type Id = PackageId;

	fn on_parent_package_update(root: &mut RootNode, this: PackageId, updated_pkg: PackageId) {
		let parent_alias = PackageNode::get_parent_alias_pkg_info(root, this);
		let name = root.arenas.packages[this].alias_pkg_info.get_name();
		let new_alias = package_info::from_short_name(root, parent_alias.as_ref(), &name);
		root.arenas.packages[this].alias_pkg_info = new_alias;
		PackageNode::update_packages_package_node(root, this, updated_pkg);
	}
}

/// Java `IDexNode` overrides; each delegates to the inherent function of the same name above.
impl IDexNode for PackageNode {
	type Id = PackageId;

	fn type_name(root: &RootNode, this: PackageId) -> JStr {
		PackageNode::type_name(root, this)
	}

	fn root<'a>(root: &'a RootNode, this: PackageId) -> &'a RootNode {
		PackageNode::root(root, this)
	}

	fn get_input_file_name(root: &RootNode, this: PackageId) -> Option<JStr> {
		PackageNode::get_input_file_name(root, this)
	}

	fn to_jstring(root: &RootNode, this: PackageId) -> JStr {
		PackageNode::to_jstring(root, this)
	}
}

/// Inherited from `LineAttrNode` (`getSourceLine`, `setSourceLine`, `getDefPosition`,
/// `setDefPosition`).
impl ILineAttributeNode for PackageNode {
	fn get_source_line(&self) -> i32 {
		self.line_attr_node.get_source_line()
	}

	fn set_source_line(&mut self, source_line: i32) {
		self.line_attr_node.set_source_line(source_line);
	}

	fn get_def_position(&self) -> i32 {
		self.line_attr_node.get_def_position()
	}

	fn set_def_position(&mut self, pos: i32) {
		self.line_attr_node.set_def_position(pos);
	}
}

// PackageNode extends LineAttrNode extends AttrNode: inherits AttrNode's IAttributeNode.
forward_attribute_node!(PackageNode, line_attr_node, attr_node);
