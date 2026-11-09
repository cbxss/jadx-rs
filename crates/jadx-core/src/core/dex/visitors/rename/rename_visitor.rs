// Ported from jadx-core/src/main/java/jadx/core/dex/visitors/rename/RenameVisitor.java

use crate::api::data::i_code_data::ICodeData;
use crate::api::deobf::i_alias_provider::IAliasProvider;
use crate::api::jadx_args::JadxArgs;
use crate::core::consts;
use crate::core::deobf::name_mapper;
use crate::core::dex::attributes::a_flag::AFlag;
use crate::core::dex::attributes::a_type;
use crate::core::dex::attributes::i_attribute_node::IAttributeNode;
use crate::core::dex::attributes::nodes::method_override_attr::MethodOverrideAttr;
use crate::core::dex::attributes::nodes::rename_reason_attr::RenameReasonAttr;
use crate::core::dex::info::class_info::ClassInfo;
use crate::core::dex::info::field_info::FieldInfo;
use crate::core::dex::info::method_info::MethodInfo;
use crate::core::dex::nodes::class_node::ClassNode;
use crate::core::dex::nodes::field_node::FieldNode;
use crate::core::dex::nodes::i_code_data_update_listener::ICodeDataUpdateListener;
use crate::core::dex::nodes::method_node::MethodNode;
use crate::core::dex::nodes::package_node::PackageNode;
use crate::core::dex::nodes::root_node::RootNode;
use crate::core::dex::visitors::abstract_visitor;
use crate::core::dex::visitors::i_dex_tree_visitor::IDexTreeVisitor;
use crate::core::dex::visitors::rename::user_renames;
use crate::core::utils::string_utils;
use crate::ir::context::{Attr, Ctx};
use crate::ir::{AttrRef, ClassId, FieldId, MethodId, PackageId, Shared};
use crate::java::lang::Character;
use crate::java::util::HashSet;
use crate::java::{JResult, JStr, JStrBuilder};

/// Java `private static final Pattern ANONYMOUS_CLASS_PATTERN = Pattern.compile("^\\d+$");`
/// used only through `matcher(clsName).matches()`. Without `UNICODE_CHARACTER_CLASS`, Java's `\d`
/// is exactly `[0-9]`, so `^\d+$` with `matches()` is "non-empty and every UTF-16 unit is an ASCII
/// digit". Ported as that predicate (no regex engine in `crate::java`).
fn anonymous_class_pattern_matches(s: &JStr) -> bool {
	// PORTING.md §32 D5: read through the unit view (no widened copy).
	let units = s.units();
	!units.is_empty() && units.iter().all(|c| (b'0' as u16..=b'9' as u16).contains(&c))
}

/// Java `public class RenameVisitor extends AbstractVisitor`. No instance fields.
#[derive(Clone, Default)]
pub struct RenameVisitor;

crate::java_object!(RenameVisitor, "jadx.core.dex.visitors.rename.RenameVisitor");

impl RenameVisitor {
	/// Java implicit default constructor.
	pub fn new() -> RenameVisitor {
		RenameVisitor
	}

	/// Java `AbstractVisitor.toString()`: `return getName();`.
	pub fn to_jstring(&self) -> JStr {
		abstract_visitor::to_jstring(self)
	}

	/// Java `private void process(RootNode root)`.
	fn process(&self, root: &mut RootNode) {
		user_renames::apply(root);
		check_names(root);
	}
}

impl IDexTreeVisitor for RenameVisitor {
	/// Java `@Override public String getName() { return "RenameVisitor"; }`.
	fn get_name(&self) -> JStr {
		JStr::from("RenameVisitor")
	}

	/// Java `@Override public void init(RootNode root)`.
	fn init(&mut self, root: &mut RootNode) -> JResult<()> {
		let input_files_empty = root.get_args().get_input_files().is_empty();
		if input_files_empty {
			return Ok(());
		}
		self.process(root);
		// root.registerCodeDataUpdateListener(codeData -> process(root));
		root.register_code_data_update_listener(Box::new(ProcessListener(self.clone())));
		Ok(())
	}

	/// Java `AbstractVisitor.visit(ClassNode)`: no op implementation.
	fn visit_class_node(&self, cx: &mut Ctx<'_>, cls: ClassId) -> JResult<bool> {
		abstract_visitor::visit_class_node(cx, cls)
	}

	/// Java `AbstractVisitor.visit(MethodNode)`: no op implementation.
	fn visit_method_node(&self, cx: &mut Ctx<'_>, mth: MethodId) -> JResult<()> {
		abstract_visitor::visit_method_node(cx, mth)
	}
}

/// The listener object Java creates for the lambda `codeData -> process(root)`.
struct ProcessListener(RenameVisitor);

impl ICodeDataUpdateListener for ProcessListener {
	/// Java lambda `codeData -> process(root)`: the captured `root` is passed in by
	/// `RootNode.notifyCodeDataListeners` (the listener lives inside that `RootNode`).
	fn updated(&mut self, root: &mut RootNode, _code_data: Option<Shared<dyn ICodeData>>) {
		self.0.process(root);
	}
}

/// Java `IAliasProvider.forClass(cls)` through the shared handle (`get()` is the exclusive guard the
/// `&mut self` trait methods need); the guard is dropped before the caller mutates `root`.
/// The Java `forX` methods return a nullable `String`, so these return `Option<JStr>`; callers pass
/// it on where the Java callee accepts null and otherwise unwrap where Java would dereference.
fn alias_for_class(alias_provider: &Shared<dyn IAliasProvider>, root: &mut RootNode, cls: ClassId) -> Option<JStr> {
	alias_provider.get().for_class(root, cls)
}

fn alias_for_package(alias_provider: &Shared<dyn IAliasProvider>, root: &RootNode, pkg: PackageId) -> Option<JStr> {
	alias_provider.get().for_package(root, pkg)
}

fn alias_for_field(alias_provider: &Shared<dyn IAliasProvider>, root: &RootNode, fld: FieldId) -> Option<JStr> {
	alias_provider.get().for_field(root, fld)
}

fn alias_for_method(alias_provider: &Shared<dyn IAliasProvider>, root: &RootNode, mth: MethodId) -> Option<JStr> {
	alias_provider.get().for_method(root, mth)
}

fn add_class_attr(root: &mut RootNode, cls: ClassId, attr: RenameReasonAttr) {
	let attr: AttrRef<dyn Attr> = Shared::new(attr).upcast(|a| a as _);
	root.arenas.classes[cls].add_attr_i_jadx_attribute(attr);
}

fn add_field_attr(root: &mut RootNode, fld: FieldId, attr: RenameReasonAttr) {
	let attr: AttrRef<dyn Attr> = Shared::new(attr).upcast(|a| a as _);
	root.arenas.fields[fld].add_attr_i_jadx_attribute(attr);
}

fn add_method_attr(root: &mut RootNode, mth: MethodId, attr: RenameReasonAttr) {
	let attr: AttrRef<dyn Attr> = Shared::new(attr).upcast(|a| a as _);
	root.arenas.methods[mth].add_attr_i_jadx_attribute(attr);
}

/// Java `new RenameReasonAttr(cls)` (the `AttrNode` base of the class node).
fn class_reason(root: &RootNode, cls: ClassId) -> RenameReasonAttr {
	RenameReasonAttr::new_attr_node(&root.arenas.classes[cls].notification_attr_node.line_attr_node.attr_node)
}

/// Java `private static void checkNames(RootNode root)`.
///
/// Java holds `JadxArgs args = root.getArgs()`; since callees mutate `root`, the flags are re-read
/// from `root.get_args()` at each use (same object, same values).
fn check_names(root: &mut RootNode) {
	if root.get_args().get_rename_flags().is_empty() {
		return;
	}

	let alias_provider: Shared<dyn IAliasProvider> = root.get_args().get_alias_provider();

	// List<ClassNode> classes = root.getClasses(true); (the live list; no class is added or removed
	// below, so a snapshot of the IDs iterates the same elements)
	let classes: Vec<ClassId> = root.get_classes_boolean(true).to_vec();
	for &cls in classes.iter() {
		check_class_name(&alias_provider, root, cls);
		check_fields(&alias_provider, root, cls);
		check_methods(&alias_provider, root, cls);
	}
	let mut pkg_updated = false;
	// root.getPackages() is not structurally changed by setLeafAlias/setFullAlias(.., false).
	let packages: Vec<PackageId> = root.get_packages().to_vec();
	for &pkg in packages.iter() {
		pkg_updated |= check_package(root, &alias_provider, pkg);
	}
	if !root.get_args().is_fs_case_sensitive() && root.get_args().is_rename_case_sensitive() {
		// check for package directory conflicts on case insensitive filesystems
		let mut pkg_paths: HashSet<JStr> = HashSet::new();
		let packages: Vec<PackageId> = root.get_packages().to_vec();
		for &pkg in packages.iter() {
			let pkg_path = root.arenas.packages[pkg].get_alias_pkg_info().get_full_name().to_lower_case();
			if !pkg_paths.add(pkg_path) {
				let alias = alias_for_package(&alias_provider, root, pkg)
					.expect("NPE: RenameVisitor.java:73: pkg.setLeafAlias(aliasProvider.forPackage(pkg), false)");
				PackageNode::set_leaf_alias(root, pkg, &alias, false);
				pkg_updated = true;
				// verify the new name also doesn't conflict
				if !pkg_paths.add(root.arenas.packages[pkg].get_alias_pkg_info().get_full_name().to_lower_case()) {
					let alias = alias_for_package(&alias_provider, root, pkg)
						.expect("NPE: RenameVisitor.java:77: pkg.setLeafAlias(aliasProvider.forPackage(pkg), false)");
					PackageNode::set_leaf_alias(root, pkg, &alias, false);
				}
			}
		}
	}
	if pkg_updated {
		root.run_packages_update();
	}
	if !root.get_args().is_fs_case_sensitive() && root.get_args().is_rename_case_sensitive() {
		// check for class file conflicts on case insensitive filesystems (run after package rename)
		let mut cls_full_paths: HashSet<JStr> = HashSet::with_capacity(classes.len());
		for &cls in classes.iter() {
			let cls_info = ClassNode::get_class_info(root, cls);
			if !cls_full_paths.add(ClassInfo::get_alias_full_path(root, cls_info).to_lower_case()) {
				let alias = alias_for_class(&alias_provider, root, cls);
				ClassInfo::change_short_name(root, cls_info, alias.as_ref());
				let mut attr = class_reason(root, cls);
				attr.append(&JStr::from("case insensitive filesystem"));
				add_class_attr(root, cls, attr);
				// verify the new name also doesn't conflict
				if !cls_full_paths.add(ClassInfo::get_alias_full_path(root, cls_info).to_lower_case()) {
					let alias = alias_for_class(&alias_provider, root, cls);
					ClassInfo::change_short_name(root, cls_info, alias.as_ref());
				}
			}
		}
	}
	process_root_packages(&alias_provider, root, &classes);
}

/// Java `private static void checkClassName(IAliasProvider aliasProvider, ClassNode cls, JadxArgs args)`.
/// `args` is `root.get_args()` (see `check_names`).
fn check_class_name(alias_provider: &Shared<dyn IAliasProvider>, root: &mut RootNode, cls: ClassId) {
	if root.arenas.classes[cls].contains_a_flag(AFlag::DONT_RENAME) {
		return;
	}
	let class_info = ClassNode::get_class_info(root, cls);
	let cls_name = ClassInfo::get_alias_short_name(root, class_info);

	let new_short_name = fix_cls_short_name(&root.get_args(), &cls_name);
	let Some(new_short_name) = new_short_name else {
		// rename failed, use deobfuscator
		let alias = alias_for_class(alias_provider, root, cls)
			.expect("NPE: RenameVisitor.java:111: cls.rename(aliasProvider.forClass(cls))");
		ClassNode::rename(root, cls, alias);
		let mut attr = class_reason(root, cls);
		attr.not_printable();
		add_class_attr(root, cls, attr);
		return;
	};
	if new_short_name != cls_name {
		ClassInfo::change_short_name(root, class_info, Some(&new_short_name));
		let mut attr = class_reason(root, cls);
		attr.append(&JStr::from("invalid class name"));
		add_class_attr(root, cls, attr);
	}
	if ClassInfo::is_inner(root, class_info) && root.get_args().is_rename_valid() {
		// check inner classes names
		let mut parent_class = ClassInfo::get_parent_class(root, class_info);
		while let Some(parent) = parent_class {
			if ClassInfo::get_alias_short_name(root, parent) == new_short_name {
				let alias = alias_for_class(alias_provider, root, cls)
					.expect("NPE: RenameVisitor.java:124: cls.rename(aliasProvider.forClass(cls))");
				ClassNode::rename(root, cls, alias);
				let mut attr = class_reason(root, cls);
				attr.append(&JStr::from("collision with other inner class name"));
				add_class_attr(root, cls, attr);
				break;
			}
			parent_class = ClassInfo::get_parent_class(root, parent);
		}
	}
}

/// Java `private static boolean checkPackage(JadxArgs args, IAliasProvider aliasProvider, PackageNode pkg)`.
/// `args` is `root.get_args()` (see `check_names`).
fn check_package(root: &mut RootNode, alias_provider: &Shared<dyn IAliasProvider>, pkg: PackageId) -> bool {
	if root.get_args().is_rename_valid() && root.arenas.packages[pkg].get_alias_pkg_info().is_default_pkg() {
		PackageNode::set_full_alias(root, pkg, &JStr::from(consts::DEFAULT_PACKAGE_NAME), false);
		return true;
	}
	let pkg_name = root.arenas.packages[pkg].get_alias_pkg_info().get_name();
	let not_valid = root.get_args().is_rename_valid() && !name_mapper::is_valid_identifier(&pkg_name);
	let not_printable = root.get_args().is_rename_printable() && !name_mapper::is_all_chars_printable(&pkg_name);
	if not_valid || not_printable {
		let alias = alias_for_package(alias_provider, root, pkg)
			.expect("NPE: RenameVisitor.java:146: pkg.setLeafAlias(aliasProvider.forPackage(pkg), false)");
		PackageNode::set_leaf_alias(root, pkg, &alias, false);
		return true;
	}
	false
}

/// Java `@Nullable private static String fixClsShortName(JadxArgs args, String clsName)`.
fn fix_cls_short_name(args: &JadxArgs, cls_name: &JStr) -> Option<JStr> {
	if string_utils::is_empty(Some(cls_name)) {
		return None;
	}
	let rename_valid = args.is_rename_valid();
	if rename_valid {
		if anonymous_class_pattern_matches(cls_name) {
			// Consts.ANONYMOUS_CLASS_PREFIX + NameMapper.removeInvalidCharsMiddle(clsName)
			let mut sb = JStrBuilder::new();
			sb.append_str(consts::ANONYMOUS_CLASS_PREFIX)
				.append(&name_mapper::remove_invalid_chars_middle(cls_name));
			return Some(sb.build());
		}

		let first_char = cls_name.char_at(0);
		if first_char == b'$' as u16 || Character::is_digit(first_char as i32) {
			// 'C' + NameMapper.removeInvalidCharsMiddle(clsName)
			let mut sb = JStrBuilder::new();
			sb.append_char(b'C' as u16).append(&name_mapper::remove_invalid_chars_middle(cls_name));
			return Some(sb.build());
		}
	}
	let mut clean_cls_name: JStr = if args.is_rename_printable() {
		name_mapper::remove_non_printable_characters(cls_name)
	} else {
		cls_name.clone()
	};
	if clean_cls_name.is_empty() {
		return None;
	}
	if rename_valid {
		clean_cls_name = name_mapper::remove_invalid_chars(cls_name, &JStr::from("C"));
		if !name_mapper::is_valid_identifier(&clean_cls_name) {
			// 'C' + cleanClsName
			let mut sb = JStrBuilder::new();
			sb.append_char(b'C' as u16).append(&clean_cls_name);
			return Some(sb.build());
		}
	}
	Some(clean_cls_name)
}

/// `NameMapper.isValidIdentifier(str)` with a nullable `str`: `notEmpty(null)` is false.
fn is_valid_identifier_nullable(str: Option<&JStr>) -> bool {
	str.is_some_and(name_mapper::is_valid_identifier)
}

/// `NameMapper.isAllCharsPrintable(str)` with a nullable `str`: `str.length()` throws on null.
fn is_all_chars_printable_nullable(str: Option<&JStr>) -> bool {
	name_mapper::is_all_chars_printable(str.expect("NPE: NameMapper.isAllCharsPrintable(null)"))
}

/// Java `private static void checkFields(IAliasProvider aliasProvider, ClassNode cls, JadxArgs args)`.
/// `args` is `root.get_args()` (see `check_names`).
fn check_fields(alias_provider: &Shared<dyn IAliasProvider>, root: &mut RootNode, cls: ClassId) {
	// JAVA: `Set<String>`; the alias is null after a `UserRenames` rename with a null new name.
	let mut names: HashSet<Option<JStr>> = HashSet::new();
	// cls.getFields() is not structurally changed by renames/attrs.
	let fields: Vec<FieldId> = ClassNode::get_fields(root, cls).to_vec();
	for &field in fields.iter() {
		let field_info = FieldNode::get_field_info(root, field);
		let field_name: Option<JStr> = FieldInfo::get_alias_nullable(root, field_info);
		let not_unique = !names.add(field_name.clone());
		let not_valid = root.get_args().is_rename_valid() && !is_valid_identifier_nullable(field_name.as_ref());
		let not_printable =
			root.get_args().is_rename_printable() && !is_all_chars_printable_nullable(field_name.as_ref());
		if not_unique || not_valid || not_printable {
			// JAVA: a null alias from the provider is stored as is (PORTING.md 28 j).
			let alias = alias_for_field(alias_provider, root, field);
			FieldNode::rename(root, field, alias);
			let attr = RenameReasonAttr::new_attr_node_boolean_boolean(
				&root.arenas.fields[field].notification_attr_node.line_attr_node.attr_node,
				not_valid,
				not_printable,
			);
			add_field_attr(root, field, attr);
			if not_unique {
				let mut attr = RenameReasonAttr::new_attr_node(
					&root.arenas.fields[field].notification_attr_node.line_attr_node.attr_node,
				);
				attr.append(&JStr::from("collision with other field name"));
				add_field_attr(root, field, attr);
			}
		}
	}
}

/// Java `private static void checkMethods(IAliasProvider aliasProvider, ClassNode cls, JadxArgs args)`.
/// `args` is `root.get_args()` (see `check_names`).
fn check_methods(alias_provider: &Shared<dyn IAliasProvider>, root: &mut RootNode, cls: ClassId) {
	let cls_methods: Vec<MethodId> = ClassNode::get_methods(root, cls).to_vec();
	let mut methods: Vec<MethodId> = Vec::with_capacity(cls_methods.len());
	for &method in cls_methods.iter() {
		if !MethodNode::get_access_flags(root, method).is_constructor() {
			methods.push(method);
		}
	}
	for &mth in methods.iter() {
		let alias: Option<JStr> = MethodNode::get_alias_nullable(root, mth);
		let not_valid = root.get_args().is_rename_valid() && !is_valid_identifier_nullable(alias.as_ref());
		let not_printable = root.get_args().is_rename_printable() && !is_all_chars_printable_nullable(alias.as_ref());
		if not_valid || not_printable {
			// JAVA: a null alias from the provider is stored as is (PORTING.md 28 j).
			let new_alias = alias_for_method(alias_provider, root, mth);
			MethodNode::rename(root, mth, new_alias);
			let attr = RenameReasonAttr::new_attr_node_boolean_boolean(
				&root.arenas.methods[mth].notification_attr_node.line_attr_node.attr_node,
				not_valid,
				not_printable,
			);
			add_method_attr(root, mth, attr);
		}
	}
	// Rename methods with same signature
	if root.get_args().is_rename_valid() {
		let mut names: HashSet<JStr> = HashSet::with_capacity(methods.len());
		for &mth in methods.iter() {
			let signature =
				MethodInfo::make_signature_boolean_boolean(root, MethodNode::get_method_info(root, mth), true, false);
			if !names.add(signature) && can_rename(root, mth) {
				// JAVA: a null alias from the provider is stored as is (PORTING.md 28 j).
				let new_alias = alias_for_method(alias_provider, root, mth);
				MethodNode::rename(root, mth, new_alias);
				add_method_attr(
					root,
					mth,
					RenameReasonAttr::new_string(JStr::from("collision with other method in class")),
				);
			}
		}
	}
}

/// Java `private static boolean canRename(MethodNode mth)`.
fn can_rename(root: &RootNode, mth: MethodId) -> bool {
	if root.arenas.methods[mth].contains_a_flag(AFlag::DONT_RENAME) {
		return false;
	}
	let override_attr: Option<AttrRef<MethodOverrideAttr>> =
		root.arenas.methods[mth].get::<MethodOverrideAttr>(&a_type::METHOD_OVERRIDE);
	if let Some(override_attr) = override_attr {
		let related_nodes = override_attr.get_ref().get_related_mth_nodes();
		// PORTING.md 31 b) C7: the set is iterated in place (nothing in the loop mutates it; `root`
		// is read-only here) instead of being copied into a Vec first, and the loop-invariant
		// `mth.getParentClass()` is read once. `ClassNode.equals` keeps its identity short-cut.
		let mth_cls: ClassId = MethodNode::get_parent_class(root, mth);
		let related_ref = related_nodes.get_ref();
		for &related_mth in related_ref.iter() {
			if related_mth != mth && ClassNode::java_equals(root, mth_cls, MethodNode::get_parent_class(root, related_mth)) {
				// ignore rename if exists related method from same class (bridge method in most cases)
				// such rename will also rename current method and will not help to resolve name collision
				return false;
			}
		}
	}
	true
}

/// Java `private static void processRootPackages(IAliasProvider aliasProvider, RootNode root, List<ClassNode> classes)`.
fn process_root_packages(alias_provider: &Shared<dyn IAliasProvider>, root: &mut RootNode, classes: &[ClassId]) {
	let root_pkgs: HashSet<JStr> = collect_root_pkgs(root);
	// root.getCacheStorage().setRootPkgs(rootPkgs); neither side mutates the set afterwards.
	root.get_cache_storage_mut().set_root_pkgs(root_pkgs.clone());

	if root.get_args().is_rename_valid() {
		// rename field if collide with any root package
		for &cls in classes.iter() {
			let fields: Vec<FieldId> = ClassNode::get_fields(root, cls).to_vec();
			for &field in fields.iter() {
				// JAVA: `rootPkgs.contains(null)` is false (the set has no null).
				if FieldNode::get_alias_nullable(root, field).is_some_and(|alias| root_pkgs.contains(&alias)) {
					// JAVA: a null alias from the provider is stored as is (PORTING.md 28 j).
					let alias = alias_for_field(alias_provider, root, field);
					FieldNode::rename(root, field, alias);
					add_field_attr(
						root,
						field,
						RenameReasonAttr::new_string(JStr::from("collision with root package name")),
					);
				}
			}
		}
	}
}

/// Java `private static Set<String> collectRootPkgs(RootNode root)`.
fn collect_root_pkgs(root: &RootNode) -> HashSet<JStr> {
	let mut root_pkgs: HashSet<JStr> = HashSet::new();
	for &pkg in root.get_packages().iter() {
		if root.arenas.packages[pkg].is_root() {
			root_pkgs.add(root.arenas.packages[pkg].get_pkg_info().get_name());
		}
	}
	root_pkgs
}

#[cfg(test)]
mod c7_tests {
	//! PORTING.md 31 c (review of 31 b C7): `canRename` iterating the related set in place with
	//! the parent class read once answers as the copy-then-loop it replaced.
	use super::*;
	use crate::core::dex::instructions::args::arg_type;
	use crate::core::process_class::tests::{cls, mth};

	/// The loop before C7: the related set copied into a Vec, both parent classes read each time.
	fn can_rename_old(root: &RootNode, mth: MethodId) -> bool {
		if root.arenas.methods[mth].contains_a_flag(AFlag::DONT_RENAME) {
			return false;
		}
		let override_attr: Option<AttrRef<MethodOverrideAttr>> =
			root.arenas.methods[mth].get::<MethodOverrideAttr>(&a_type::METHOD_OVERRIDE);
		if let Some(override_attr) = override_attr {
			let related_nodes = override_attr.get_ref().get_related_mth_nodes();
			let related: Vec<MethodId> = related_nodes.get_ref().iter().copied().collect();
			for related_mth in related {
				if related_mth != mth
					&& ClassNode::java_equals(
						root,
						MethodNode::get_parent_class(root, mth),
						MethodNode::get_parent_class(root, related_mth),
					) {
					return false;
				}
			}
		}
		true
	}

	#[test]
	#[allow(deprecated)]
	fn c7_can_rename_same_as_copy_loop() {
		let mut root = RootNode::new_jadx_args(JadxArgs::new());
		let a = cls(&mut root, "p.A", None);
		let b = cls(&mut root, "p.B", None);
		let c = cls(&mut root, "p.C", None);
		let owners = [a, b, c];
		let mut rng: u64 = 0x9e37_79b9_7f4a_7c15;
		let mut next = |n: u64| {
			rng ^= rng << 13;
			rng ^= rng >> 7;
			rng ^= rng << 17;
			rng % n
		};
		let mut all: Vec<MethodId> = Vec::new();
		for i in 0..60 {
			let owner = owners[next(3) as usize];
			all.push(mth(&mut root, owner, &format!("m{i}"), arg_type::VOID.clone()));
		}
		let (mut yes, mut no) = (0, 0);
		for (i, &m) in all.iter().enumerate() {
			match i % 6 {
				0 => {} // no override attribute
				1 => root.arenas.methods[m].add_a_flag(AFlag::DONT_RENAME),
				_ => {
					// related set: the method itself (most of the time) and 0-4 others
					let mut related: Vec<MethodId> = Vec::new();
					if next(4) != 0 {
						related.push(m);
					}
					for _ in 0..next(5) {
						related.push(all[next(all.len() as u64) as usize]);
					}
					let attr = MethodOverrideAttr::new(Vec::new(), Shared::new(related), std::sync::Arc::new(HashSet::new()));
					root.arenas.methods[m].add_attr_i_jadx_attribute(AttrRef::new(attr).upcast(|x| x as _));
				}
			}
			let expected = can_rename_old(&root, m);
			assert_eq!(can_rename(&root, m), expected, "method {i}");
			if expected { yes += 1 } else { no += 1 }
		}
		assert!(yes > 5 && no > 5, "{yes} {no}");
	}
}
